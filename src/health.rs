//! Opt-in periodic checks of resources belonging to a successfully installed app.
//! Repair state belongs to the installation owner, not to the reports queue.
use std::{collections::BTreeMap, fs::{self, File}, io::Write, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Spec {
    interval_minutes: u64,
    repair_interval_minutes: Option<u64>,
}

impl Spec {
    fn interval(self) -> u64 { self.interval_minutes * 60 }
    fn repair_interval(self) -> u64 { self.repair_interval_minutes.unwrap_or(self.interval_minutes) * 60 }
}

/// The map keys are top-level DSC resource names. No separate test or repair commands.
pub(crate) fn specs(doc: &Value) -> Result<BTreeMap<String, Spec>> {
    let Some(raw) = doc.pointer("/metadata/furnish/healthChecks") else { return Ok(BTreeMap::new()) };
    let checks: BTreeMap<String, Spec> = serde_json::from_value(raw.clone()).context("metadata.furnish.healthChecks")?;
    for (name, spec) in &checks {
        ensure!((1..=10080).contains(&spec.interval_minutes), "health check '{name}': intervalMinutes must be between 1 and 10080");
        ensure!((1..=10080).contains(&spec.repair_interval_minutes.unwrap_or(spec.interval_minutes)), "health check '{name}': repairIntervalMinutes must be between 1 and 10080");
        let mut matches = doc["resources"].as_array().into_iter().flatten().filter(|r| r["name"].as_str() == Some(name.as_str()));
        let resource = matches.next().with_context(|| format!("health check '{name}': no such top-level resource"))?;
        ensure!(matches.next().is_none(), "health check '{name}': ambiguous resource name");
        // Start with the native command resource. No adapters, packages or groups, and no
        // file comparison that could report a deliberately unverified state as healthy.
        ensure!(resource["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case("Furnish/Command")), "health check '{name}': only Furnish/Command is supported");
        ensure!(resource["directives"]["requireAdapter"].is_null(), "health check '{name}': adapters are not supported");
        ensure!(resource["properties"]["test"]["file"].is_null(), "health check '{name}': test.file is not supported for health checks");
        ensure!(resource["properties"]["_exist"].as_bool().unwrap_or(true) && resource["properties"]["_exist"].as_str().is_none(), "health check '{name}': removal steps are not supported");
        ensure!(doc["metadata"]["furnish"]["requiresNewSession"] != true, "health check '{name}': an app requiring a new session cannot be repaired silently");
    }
    Ok(checks)
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    last_check: Option<u64>,
    last_repair: Option<u64>,
    blocked: bool,
    in_flight: bool,
}

impl State {
    fn due(&self, now: u64, interval: u64) -> bool {
        self.last_check.is_none_or(|last| now.saturating_sub(last) >= interval)
    }
    fn can_repair(&self, now: u64, interval: u64) -> bool {
        !self.blocked && !self.in_flight && self.last_repair.is_none_or(|last| now.saturating_sub(last) >= interval)
    }
    fn reserve(&mut self, now: u64) {
        self.last_repair = Some(now);
        self.blocked = true;
        self.in_flight = true;
    }
    fn healthy(&mut self) {
        self.blocked = false;
        self.in_flight = false;
    }
}

// A real OS lock, not a time-expiring sentinel. Installation and checks share this lock.
// Keep it outside the collections directory: all collections of this installation owner use it.
fn lock_file(dir: &Path) -> Result<File> {
    fs::create_dir_all(dir)?;
    Ok(crate::auth::open_private(&dir.join("operations.lock"), false)?)
}

pub(crate) fn operation_lock() -> Result<File> {
    let file = lock_file(&crate::catalog::data_dir())?;
    file.lock()?;
    Ok(file)
}

pub(crate) fn try_operation_lock() -> Result<Option<File>> {
    let file = lock_file(&crate::catalog::data_dir())?;
    if file.try_lock().is_ok() { Ok(Some(file)) } else { Ok(None) }
}

// Each resource has one state file; a corrupt file must never be treated as an unused repair budget.
fn state_path(dir: &Path, app: &str, step: &str) -> PathBuf {
    let key = crate::catalog::cache_key(&serde_json::to_vec(&(app, step)).expect("strings serialize"));
    dir.join("health").join(format!("{key}.json"))
}

fn read(path: &Path) -> Result<State> {
    match fs::read(path) {
        Ok(data) => serde_json::from_slice(&data).with_context(|| format!("reading health state {}", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(err) => Err(err.into()),
    }
}

fn save(path: &Path, state: &State) -> Result<()> {
    let dir = path.parent().context("health state has no parent")?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(&serde_json::to_vec(state)?)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Outcome { Failed, Repaired, RepairFailed }

/// Safe IPC data, not a caller-supplied reports::Event or a command's stdout/stderr.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CheckEvent {
    pub(crate) app: String,
    pub(crate) collection: String,
    pub(crate) revision: String,
    pub(crate) step: String,
    pub(crate) outcome: Outcome,
    pub(crate) reason: Option<String>,
}

impl CheckEvent {
    fn record(self) {
        let outcome = match self.outcome { Outcome::Failed => "failed", Outcome::Repaired => "repaired", Outcome::RepairFailed => "repairFailed" };
        crate::reports::record(crate::reports::Event {
            event: "check", outcome, app: Some(self.app), collection: Some(self.collection),
            version: Some(self.revision), step: Some(self.step), trigger: Some("check"), error: self.reason,
            ..Default::default()
        });
    }
}

/// The engine callback reserves a repair while its exclusive lock is held, before any set.
/// The caller owns the installation lock throughout this function.
fn check_one(path: &Path, spec: Spec, clock: impl Fn() -> u64, mut engine: impl FnMut(&mut dyn FnMut() -> Result<bool>) -> Result<crate::engine::HealthResult>) -> Result<Vec<(Outcome, Option<String>)>> {
    use crate::engine::HealthResult;
    let now = clock();
    let mut state = read(path)?;
    if !state.due(now, spec.interval()) { return Ok(vec![]) }
    let mut events = Vec::new();
    if state.in_flight {
        // Crash or interrupted write: do not claim that a repair succeeded. Never retry
        // until a later test actually proves the resource healthy.
        state.in_flight = false;
        state.blocked = true;
        events.push((Outcome::RepairFailed, Some("previous repair was interrupted".into())));
    }
    state.last_check = Some(now);
    save(path, &state)?;
    let result = engine(&mut || {
        let now = clock();
        if !state.can_repair(now, spec.repair_interval()) { return Ok(false) }
        state.reserve(now);
        save(path, &state)?;
        Ok(true)
    });
    match result {
        Ok(HealthResult::Skipped) => {}
        Ok(HealthResult::Healthy) => state.healthy(),
        Ok(HealthResult::Drift) => events.push((Outcome::Failed, None)),
        Ok(HealthResult::TestError) => events.push((Outcome::Failed, Some("could not evaluate health test".into()))),
        Ok(HealthResult::Repaired) => {
            events.push((Outcome::Failed, None));
            events.push((Outcome::Repaired, None));
            state.healthy();
        }
        Ok(HealthResult::RepairFailed) => {
            events.push((Outcome::Failed, None));
            events.push((Outcome::RepairFailed, Some("repair did not establish the desired state".into())));
            state.in_flight = false;
            state.blocked = true;
        }
        Err(err) => return Err(err),
    }
    save(path, &state)?;
    Ok(events)
}

pub(crate) fn any_due(dir: &Path, app: &str, enabled: &BTreeMap<String, Spec>) -> bool {
    let now = now();
    enabled.iter().any(|(step, spec)| match read(&state_path(dir, app, step)) {
        Ok(state) => state.due(now, spec.interval()),
        Err(err) => { eprintln!("warning: health check {app} / {step}: {err:#}"); false }
    })
}

pub(crate) fn run_app(app: &crate::catalog::App, doc: &Value, revision: &str, enabled: &BTreeMap<String, Spec>, allow_repair: bool) -> Result<Vec<CheckEvent>> {
    let dir = crate::catalog::data_dir();
    let key = app.key();
    let mut events = Vec::new();
    for (name, spec) in specs(doc)? {
        // A removed/changed declaration in the current collection revokes the old one.
        if enabled.get(&name) != Some(&spec) { continue }
        let path = state_path(&dir, &key, &name);
        // Tests still run, including when repairs are disabled. Do not spend or clear the
        // persistent repair budget simply because the setting changed. The service must
        // respect both the caller's opt-out and the service owner's effective settings.
        match check_one(&path, spec, now, |reserve| {
            crate::engine::health_step(doc, &name, &mut || {
                if app.revoked().is_some() || !allow_repair || !crate::settings::auto_repair_allowed(&key) { return Ok(false); }
                reserve()
            })
        }) {
            Ok(results) => events.extend(results.into_iter().map(|(outcome, reason)| CheckEvent {
                app: app.key(), collection: app.collection.clone(), revision: revision.into(), step: name.clone(), outcome, reason,
            })),
            Err(err) => eprintln!("warning: health check {} / {name}: {err:#}", app.key()),
        }
    }
    Ok(events)
}

/// Called from a single native desktop worker. No notifications, no full-app install or fallback.
pub fn tick() -> Result<()> {
    crate::catalog::revocation::tick()?;
    for app in crate::catalog::all_apps()? {
        if app.recorded_values().is_none() || specs(&app.doc)?.is_empty() { continue }
        match app.health_check() {
            Ok(events) => events.into_iter().for_each(CheckEvent::record),
            Err(err) => eprintln!("warning: health check {}: {err:#}", app.key()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::HealthResult;
    use serde_json::json;

    fn spec() -> Spec { Spec { interval_minutes: 1, repair_interval_minutes: Some(5) } }
    fn outcomes(events: Vec<(Outcome, Option<String>)>) -> Vec<Outcome> { events.into_iter().map(|e| e.0).collect() }

    #[test]
    fn auto_repair_defaults_and_opt_out_precedence() {
        let mut settings: crate::settings::Settings = serde_json::from_value(json!({})).unwrap();
        assert!(!settings.disable_auto_repair);
        assert!(settings.no_auto_repair.is_empty());
        assert!(settings.auto_repair_allowed("org/vpn"));
        settings.no_auto_repair.push("org/vpn".into());
        assert!(!settings.auto_repair_allowed("org/vpn"));
        assert!(settings.auto_repair_allowed("org/other"));
        settings.disable_auto_repair = true;
        assert!(!settings.auto_repair_allowed("org/vpn"));
        assert!(!settings.auto_repair_allowed("org/other"));
        settings.disable_auto_repair = false;
        assert!(!settings.auto_repair_allowed("org/vpn"));
        assert!(settings.auto_repair_allowed("org/other"));
        let round_trip: crate::settings::Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert_eq!(round_trip, settings);
    }

    #[test]
    fn native_policy_can_lock_the_global_opt_out() {
        let policy: crate::policy::Policy = serde_json::from_value(json!({
            "settings": {"disableAutoRepair": {"value": true, "locked": true}}
        })).unwrap();
        let choices = json!({"disableAutoRepair": false, "noAutoRepair": []});
        let effective = crate::settings::merge(&policy, choices.as_object().unwrap());
        assert!(!effective.settings.auto_repair_allowed("org/vpn"));
        assert!(effective.locked.iter().any(|key| key == "disableAutoRepair"));
    }

    #[test]
    fn older_service_requests_do_not_authorize_repairs() {
        let request: crate::service::Request = serde_json::from_value(json!({
            "checkInstalled": {"app": "org/vpn"}
        })).unwrap();
        assert!(matches!(request, crate::service::Request::CheckInstalled { allow_repair: false, .. }));
    }

    #[test]
    fn repair_is_latched_across_runs_until_healthy_and_cooldown_expires() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("health.json");
        let mut calls = 0;
        let mut broken = |reserve: &mut dyn FnMut() -> Result<bool>| {
            if reserve()? { calls += 1; Ok(HealthResult::RepairFailed) } else { Ok(HealthResult::Drift) }
        };
        assert_eq!(outcomes(check_one(&path, spec(), || 1000, &mut broken).unwrap()), [Outcome::Failed, Outcome::RepairFailed]);
        assert!(check_one(&path, spec(), || 1030, &mut broken).unwrap().is_empty());
        assert_eq!(outcomes(check_one(&path, spec(), || 1060, &mut broken).unwrap()), [Outcome::Failed]);
        assert_eq!(outcomes(check_one(&path, spec(), || 1600, &mut broken).unwrap()), [Outcome::Failed]);
        assert!(check_one(&path, spec(), || 1660, |_| Ok(HealthResult::Healthy)).unwrap().is_empty());
        assert_eq!(outcomes(check_one(&path, spec(), || 1720, &mut broken).unwrap()), [Outcome::Failed, Outcome::RepairFailed]);
        assert_eq!(calls, 2);
    }

    #[test]
    fn successful_repair_keeps_cooldown_and_reports_both_outcomes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("health.json");
        assert_eq!(outcomes(check_one(&path, spec(), || 1000, |reserve| { assert!(reserve()?); Ok(HealthResult::Repaired) }).unwrap()), [Outcome::Failed, Outcome::Repaired]);
        assert_eq!(outcomes(check_one(&path, spec(), || 1060, |reserve| { assert!(!reserve()?); Ok(HealthResult::Drift) }).unwrap()), [Outcome::Failed]);
        assert_eq!(outcomes(check_one(&path, spec(), || 1300, |reserve| { assert!(reserve()?); Ok(HealthResult::Repaired) }).unwrap()), [Outcome::Failed, Outcome::Repaired]);
    }

    #[test]
    fn interrupted_repair_and_corrupt_state_fail_closed() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("health.json");
        assert!(check_one(&path, spec(), || 1000, |reserve| { assert!(reserve()?); anyhow::bail!("interrupted") }).is_err());
        assert_eq!(outcomes(check_one(&path, spec(), || 2000, |reserve| { assert!(!reserve()?); Ok(HealthResult::Drift) }).unwrap()), [Outcome::RepairFailed, Outcome::Failed]);
        fs::write(&path, "{").unwrap();
        assert!(check_one(&path, spec(), || 3000, |_| panic!("corrupt state must not run a test")).is_err());
    }

    #[test]
    fn test_error_never_reserves_a_repair_and_does_not_clear_a_latch() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("health.json");
        check_one(&path, spec(), || 1000, |reserve| { assert!(reserve()?); Ok(HealthResult::RepairFailed) }).unwrap();
        assert_eq!(outcomes(check_one(&path, spec(), || 2000, |_| Ok(HealthResult::TestError)).unwrap()), [Outcome::Failed]);
        assert_eq!(outcomes(check_one(&path, spec(), || 2060, |reserve| { assert!(!reserve()?); Ok(HealthResult::Drift) }).unwrap()), [Outcome::Failed]);
    }

    #[test]
    fn cooldown_starts_when_the_repair_is_reserved_not_when_the_test_starts() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("health.json");
        let time = std::cell::Cell::new(1000);
        check_one(&path, spec(), || time.get(), |reserve| {
            time.set(1400);
            assert!(reserve()?);
            Ok(HealthResult::Repaired)
        }).unwrap();
        assert_eq!(read(&path).unwrap().last_repair, Some(1400));
        assert_eq!(outcomes(check_one(&path, spec(), || 1460, |reserve| {
            assert!(!reserve()?);
            Ok(HealthResult::Drift)
        }).unwrap()), [Outcome::Failed]);
    }

    #[test]
    fn operation_lock_excludes_checks_until_the_installation_releases_it() {
        let dir = tempfile::tempdir().unwrap();
        let install = lock_file(dir.path()).unwrap();
        install.lock().unwrap();
        let check = lock_file(dir.path()).unwrap();
        assert!(check.try_lock().is_err());
        drop(install);
        check.try_lock().unwrap();
    }

    #[test]
    fn validates_opt_in_and_rejects_non_command_resources() {
        let mut doc = json!({"metadata":{"furnish":{"healthChecks":{"vpn":{"intervalMinutes":5}}}},"resources":[{"name":"vpn","type":"Furnish/Command","properties":{}}]});
        assert_eq!(specs(&doc).unwrap().len(), 1);
        doc["resources"][0]["type"] = json!("Furnish/Package");
        assert!(specs(&doc).is_err());
        doc["resources"][0]["type"] = json!("Furnish/Command");
        doc["metadata"]["furnish"]["healthChecks"]["vpn"]["intervalMinutes"] = json!(0);
        assert!(specs(&doc).is_err());
        doc["metadata"]["furnish"].as_object_mut().unwrap().remove("healthChecks");
        assert!(specs(&doc).unwrap().is_empty());
    }
}
