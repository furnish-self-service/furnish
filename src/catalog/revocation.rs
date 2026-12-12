//! Revocation is positive machine policy, never inferred from discovery, checkout
//! or network state. The installation owner alone saves and runs the removal recipe.
use super::{App, Collection, cache_key, data_dir, system_dir};
use crate::{engine, options, service, versions};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn directory(owner: &Path, key: &str) -> PathBuf {
    owner.join("managed-apps").join(cache_key(key.as_bytes()))
}

fn save(path: &Path, value: &impl Serialize, public: bool) -> Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(temp.as_file(), value)?;
    #[cfg(unix)]
    if public && service::in_service() {
        use std::os::unix::fs::PermissionsExt;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(not(unix))]
    let _ = public;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    revision: String,
    scope: String,
    snapshot: String,
    digest: String,
    // Required: older app-level receipts cannot prove which steps were owned.
    resources: BTreeSet<String>,
    dependencies: Vec<String>,
    service: bool,
}

// Check all files, including command sources and collection scripts. The trust
// boundary is the owner's protected directory, not a hash supplied over IPC.
fn digest(dir: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    let mut hash = Sha256::new();
    for entry in entries {
        let kind = entry.file_type()?;
        ensure!(
            kind.is_file() || kind.is_dir(),
            "unexpected link in removal snapshot"
        );
        hash.update(entry.file_name().as_encoded_bytes());
        hash.update([0, kind.is_dir() as u8]);
        if kind.is_dir() {
            hash.update(digest(&entry.path())?);
        } else {
            let mut file = fs::File::open(entry.path())?;
            let mut file_hash = Sha256::new();
            use std::io::Read;
            let mut buffer = [0u8; 8192];
            loop {
                let n = file.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                file_hash.update(&buffer[..n]);
            }
            hash.update(file_hash.finalize());
        }
    }
    Ok(cache_key(&hash.finalize()))
}

fn receipt(key: &str) -> Result<Receipt> {
    let record: Receipt =
        serde_json::from_slice(&fs::read(directory(&data_dir(), key).join("receipt.json"))?)?;
    let installed = versions::get(&data_dir(), key);
    ensure!(
        installed.good.as_ref() == Some(&record.revision)
            && installed.removal_snapshot.as_ref() == Some(&record.snapshot),
        "stale removal receipt"
    );
    Ok(record)
}

/// Script resources are normally restricted to preset checkouts and held
/// revisions. Permit only the exact, verified snapshot for a pending withdrawal.
pub(crate) fn script_snapshot(collection: &str, path: &Path) -> bool {
    crate::policy::load_native().revoked_apps.keys().any(|key| {
        if !key.split_once('/').is_some_and(|(c, _)| c == collection) {
            return false;
        }
        let Ok(r) = receipt(key) else { return false };
        let snapshot = directory(&data_dir(), key).join(&r.snapshot);
        super::check_name(&r.snapshot).is_ok()
            && snapshot.canonicalize().is_ok_and(|p| p == path)
            && r.scope == crate::package_receipts::scope(collection, true)
            && digest(path).is_ok_and(|actual| actual == r.digest)
    })
}

pub(super) fn forget(key: &str) -> Result<()> {
    let dir = directory(&data_dir(), key);
    if dir.try_exists()? {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

impl App {
    pub fn revoked(&self) -> Option<String> {
        if !self.managed {
            return None;
        }
        crate::policy::load_native()
            .revoked_apps
            .get(&self.key())
            .cloned()
    }

    pub fn require_approved(&self) -> Result<()> {
        if let Some(reason) = self.revoked() {
            anyhow::bail!("{} revoked: {reason}", self.key());
        }
        Ok(())
    }

    /// Bind ownership to the resolved target, not just the step name. Collection
    /// inputs move between the checkout, held versions and private snapshots.
    fn resource_presence(&self, doc: &Value) -> Result<BTreeMap<String, bool>> {
        let dir = self.held_dir.as_ref().unwrap_or(&self.collection_dir);
        let root = super::plain_path(dir.canonicalize()?);
        let mut resources = BTreeMap::new();
        for state in engine::resource_presence(doc)? {
            let mut props = state.desired;
            let source = match state.kind.as_str() {
                super::FILE_TYPE | super::DIRECTORY_TYPE | super::COMMAND_TYPE => Some("source"),
                super::INSTALLER_TYPE => Some("file"),
                _ => None,
            };
            if let Some(key) = source
                && let Some(file) = props[key].as_str()
            {
                props[key] = Path::new(file)
                    .strip_prefix(&root)?
                    .to_string_lossy()
                    .into_owned()
                    .into();
            }
            if let Some(metadata) = props.get_mut("_metadata").and_then(Value::as_object_mut) {
                metadata.remove("furnishDirectoryRoot");
                metadata.remove("furnishFlakeRoot");
                metadata.remove(crate::script_managers::SOURCE);
            }
            props.sort_all_objects();
            let id = cache_key(&serde_json::to_vec(&(state.kind, state.name, props))?);
            ensure!(
                resources.insert(id, state.present).is_none(),
                "ambiguous resource ownership"
            );
        }
        ensure!(!resources.is_empty(), "no applicable resources");
        Ok(resources)
    }

    /// Check every step before changing anything. An update may add new targets
    /// or repurpose an existing name. Only an unchanged target can inherit proof.
    pub(super) fn claimable_resources(&self, doc: &Value) -> Option<BTreeSet<String>> {
        if !self.managed {
            return None;
        }
        let key = self.key();
        let previous = if options::installed_with(&data_dir(), &key).is_some() {
            let r = receipt(&key).ok()?;
            if r.service != service::in_service() || r.scope != self.package_scope {
                return None;
            }
            r.resources
        } else {
            BTreeSet::new()
        };
        let resources = self.resource_presence(doc).ok()?;
        if resources
            .iter()
            .any(|(id, present)| *present && !previous.contains(id))
        {
            return None;
        }
        Some(resources.into_keys().collect())
    }

    pub(super) fn save_removal(
        &self,
        revision: &str,
        values: &Map<String, Value>,
        owned: Option<BTreeSet<String>>,
    ) -> Option<String> {
        if !self.managed {
            return None;
        }
        if let Some(resources) = owned {
            match self.snapshot(revision, values, resources) {
                Ok(snapshot) => return Some(snapshot),
                Err(e) => eprintln!(
                    "warning: {} cannot be automatically removed: {e:#}",
                    self.key()
                ),
            }
        }
        // The successful install is recorded without a snapshot even when
        // cleanup fails. A leftover receipt cannot authorize this installation.
        if let Err(e) = forget(&self.key()) {
            eprintln!(
                "warning: {} could not clear removal snapshot: {e:#}",
                self.key()
            );
        }
        None
    }

    fn snapshot(
        &self,
        revision: &str,
        values: &Map<String, Value>,
        resources: BTreeSet<String>,
    ) -> Result<String> {
        let key = self.key();
        let dir = directory(&data_dir(), &key);
        let collection = self.collection_handle();
        collection.verify(revision)?;
        fs::create_dir_all(&dir)?;
        let tmp = tempfile::Builder::new()
            .prefix("snapshot-")
            .tempdir_in(&dir)?;
        collection.extract(revision, &self.relative_path(), values, tmp.path())?;
        let installed = Collection {
            name: self.collection.clone(),
            managed: true,
            dir: tmp.path().into(),
        }
        .load_app(&tmp.path().join(self.relative_path()))?;
        let record = Receipt {
            scope: self.package_scope.clone(),
            revision: revision.into(),
            service: service::in_service(),
            snapshot: tmp.path().file_name().unwrap().to_string_lossy().into(),
            resources,
            dependencies: installed
                .dependencies_for(values)
                .into_iter()
                .map(|d| format!("{}/{}", self.collection, d.app))
                .collect(),
            digest: digest(tmp.path())?,
        };
        save(&dir.join("receipt.json"), &record, false)?;
        let keep = tmp.keep();
        for entry in fs::read_dir(&dir)?.flatten() {
            if entry.path() != keep && entry.file_name().to_string_lossy().starts_with("snapshot-")
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let _ = fs::remove_file(dir.join("status.json"));
        Ok(record.snapshot)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Status {
    reason: String,
    attempts: u8,
    next: u64,
    message: String,
}

fn read_status(dir: &Path) -> Result<Status> {
    match fs::read(dir.join("status.json")) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Status::default()),
        Err(e) => Err(e.into()),
    }
}

/// Show withdrawn entries even after they disappear from the catalog.
pub fn notices() -> Vec<String> {
    let mut notices = Vec::new();
    for (key, reason) in crate::policy::load_native().revoked_apps {
        let mut outcomes = Vec::new();
        for root in [data_dir(), system_dir()] {
            if root != data_dir() && !service::enabled() {
                continue;
            }
            let status = read_status(&directory(&root, &key)).unwrap_or_default();
            if status.reason == reason && !outcomes.contains(&status.message) {
                outcomes.push(status.message);
            }
        }
        if outcomes.is_empty() {
            outcomes.push("no managed removal recorded".into());
        }
        notices.push(format!("{key} revoked: {reason} ({})", outcomes.join(", ")));
    }
    notices
}

fn remove(key: &str, values: &Map<String, Value>, dir: &Path) -> Result<()> {
    let (name, id) = key.split_once('/').context("invalid app key")?;
    super::check_name(name)?;
    super::check_name(id)?;
    let r = receipt(key).context("no trusted removal receipt")?;
    ensure!(
        r.service == service::in_service(),
        "wrong installation owner"
    );
    ensure!(
        r.scope == crate::package_receipts::scope(name, true),
        "preset origin changed"
    );
    for (other, record) in versions::all(&data_dir()) {
        if other != key
            && record.good.is_some()
            && other.split_once('/').is_some_and(|(c, _)| c == name)
        {
            if let Ok(other_receipt) = receipt(&other) {
                ensure!(
                    !other_receipt.dependencies.iter().any(|d| d == key),
                    "required by {other}"
                );
            } else {
                let app = super::find_app(&other).context("unknown dependency ownership")?;
                ensure!(
                    !app.dependencies_for(&app.installed_values())
                        .iter()
                        .any(|d| d.app == id),
                    "required by {other}"
                );
            }
        }
    }
    super::check_name(&r.snapshot)?;
    let snapshot = dir.join(&r.snapshot);
    ensure!(
        fs::symlink_metadata(&snapshot)?.is_dir() && digest(&snapshot)? == r.digest,
        "removal snapshot changed"
    );
    let app = Collection {
        name: name.into(),
        dir: snapshot.clone(),
        managed: true,
    }
    .load_scoped_app(
        &snapshot.join(format!("apps/{id}.dsc.yaml")),
        super::allowed_resource_types().as_deref(),
        &r.scope,
    )?;
    ensure!(
        app.key() == key && !app.remote(values) && !(service::in_service() && app.per_user(values)),
        "installation scope changed"
    );
    let doc = app.doc_here(values);
    // Conditions and host facts can change after installation. Never run the
    // uninstall recipe for a different set of targets, even from a valid snapshot.
    let resources = app.resource_presence(&doc)?;
    ensure!(
        resources.keys().eq(r.resources.iter()),
        "installation targets changed"
    );
    let check = engine::check(&doc)?;
    ensure!(
        check.external.is_none()
            && check.removable
            && !matches!(
                check.status,
                engine::Status::Blocked | engine::Status::Unavailable
            ),
        "external or unavailable resource"
    );
    // A failed command test may mean drift. Run its idempotent remove even then.
    if resources.values().any(|present| *present)
        || doc["resources"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| r["type"] == "Furnish/Command")
    {
        ensure!(app.revoked().is_some(), "revocation withdrawn");
        app.remove_with(values, |_| {})?;
        ensure!(
            app.resource_presence(&doc)?
                .values()
                .all(|present| !present),
            "resources remain installed"
        );
    }
    crate::package_receipts::forget(&data_dir(), key, &r.scope)?;
    versions::forget(&data_dir(), key)?;
    options::forget(&data_dir(), key)?;
    // The status remains visible, but old payloads are no longer needed.
    let _ = fs::remove_dir_all(snapshot);
    let _ = fs::remove_file(dir.join("receipt.json"));
    Ok(())
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct Event {
    key: String,
    removed: bool,
}

// A client can observe an external installation just as in the catalog.
// Never ask the service to run an uninstalled app's test or any removal code.
fn unowned_installation(key: &str) -> bool {
    if service::in_service() {
        return false;
    }
    let Ok(app) = super::find_app(key) else {
        return false;
    };
    if !app.managed || app.recorded_values().is_some() || app.held.is_some() {
        return false;
    }
    let collection = app.collection_handle();
    let Ok(head) = collection.head() else {
        return false;
    };
    if collection.verify(&head).is_err() {
        return false;
    }
    // Never run a test from a mutable working tree just because HEAD verified.
    let Ok(tmp) = tempfile::tempdir() else {
        return false;
    };
    let relative = app.relative_path();
    if collection
        .extract(&head, &relative, &app.current_values(), tmp.path())
        .is_err()
    {
        return false;
    }
    let verified = Collection {
        name: collection.name,
        managed: true,
        dir: tmp.path().into(),
    };
    let Ok(app) = verified.load_app(&tmp.path().join(relative)) else {
        return false;
    };
    let doc = app.doc_for(&app.current_values());
    engine::check(&doc).is_ok_and(|c| {
        c.external.is_some()
            || matches!(
                c.status,
                engine::Status::Installed | engine::Status::NeedsUpdate
            )
    })
}

fn reconcile_one(key: &str, reason: String) -> Result<Option<bool>> {
    let dir = directory(&data_dir(), key);
    let mut state = read_status(&dir)?;
    if state.reason != reason {
        state = Status {
            reason,
            ..Default::default()
        };
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    if state.attempts >= 3 || now < state.next || state.message == "removed" {
        return Ok(None);
    }
    let path = dir.join("status.json");
    let Some(values) = options::installed_with(&data_dir(), key) else {
        if state.attempts != 0 || !unowned_installation(key) {
            return Ok(None);
        }
        state.attempts = 1;
        state.message = "external or unrecorded installation, removal blocked".into();
        save(&path, &state, true)?;
        return Ok(Some(false));
    };
    state.attempts += 1;
    state.next = now + 300;
    state.message = "removal pending or interrupted".into();
    save(&path, &state, true)?;
    let result = remove(key, &values, &dir);
    state.message = match &result {
        Ok(()) => "removed".into(),
        Err(e) => {
            eprintln!("warning: revocation of {key} blocked: {e:#}");
            format!("removal blocked, attempt {} of 3", state.attempts)
        }
    };
    save(&path, &state, true)?;
    Ok(Some(result.is_ok()))
}

pub(crate) fn reconcile_here() -> Result<Vec<Event>> {
    let Some(_operation) = crate::health::try_operation_lock()? else {
        return Ok(vec![]);
    };
    let mut events = vec![];
    for (key, reason) in crate::policy::load_native().revoked_apps {
        match reconcile_one(&key, reason) {
            Ok(Some(removed)) => events.push(Event { key, removed }),
            Ok(None) => (),
            Err(err) => eprintln!("warning: revocation state for {key}: {err:#}"),
        }
    }
    Ok(events)
}

pub(crate) fn tick() -> Result<()> {
    let policy = crate::policy::load_native();
    if policy.revoked_apps.is_empty() {
        return Ok(());
    }
    for key in policy.revoked_apps.keys() {
        if let Err(e) = crate::endpoint::auto_install_done(key) {
            eprintln!("warning: recording withdrawal for {key}: {e:#}");
        }
    }
    let mut events = reconcile_here()?;
    if service::enabled() {
        match service::revoke() {
            Ok(remote) => events.extend(remote),
            Err(err) => eprintln!("warning: could not check system revocations: {err:#}"),
        }
    }
    for event in events {
        let Some((collection, _)) = event.key.split_once('/') else {
            continue;
        };
        crate::reports::record(crate::reports::Event {
            event: "revocation",
            outcome: if event.removed { "succeeded" } else { "failed" },
            error: (!event.removed).then(|| "managed removal blocked".into()),
            collection: Some(collection.into()),
            app: Some(event.key),
            trigger: Some("check"),
            ..Default::default()
        });
    }
    Ok(())
}
