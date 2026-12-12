//! Admin policy, read from the operating system's native place for managed settings, which
//! ordinary users can't write:
//!
//! - Linux: `/etc/furnish/policy.json`
//! - macOS: managed preferences for `io.github.furnish-self-service.furnish` (deployed by MDM
//!   configuration profiles): `/Library/Managed Preferences/<user>/<id>.plist`, then
//!   `/Library/Managed Preferences/<id>.plist`
//! - Windows: `HKLM\SOFTWARE\Policies\furnish`, string value `Policy` holding the JSON (Group
//!   Policy / Intune)
//!
//! The structure is the same everywhere (JSON, or the equivalent plist dictionary):
//!
//! ```json
//! { "settings": { "updateIntervalMinutes": { "value": 60, "locked": true } },
//!   "collections": { "preset": [{ "name": "acme-it", "url": "git@…" }], "usersCanAdd": false },
//!   "service": { "allowedGroup": "staff" },
//!   "osSpecific": { "nixos": { "configuration": { "value": "/etc/fleet", "locked": true } } },
//!   "allowedResourceTypes": ["Microsoft.Windows/Registry"] }
//! ```
//!
//! FURNISH_POLICY_FILE supplies a test fixture only when no native policy exists.

use std::{collections::BTreeMap, sync::{Arc, Mutex}};

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::Value;

/// Identifier for macOS managed preferences.
pub const ID: &str = "io.github.furnish-self-service.furnish";

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Policy {
    /// Setting name (as in settings.json) → value and whether users may change it.
    pub settings: BTreeMap<String, Entry>,
    // Machine-only inputs. Decode separately so an invalid value can't discard other locks.
    #[serde(default, deserialize_with = "present_value")]
    pub nix: Option<Value>,
    pub reporting_device_id: Value,
    #[serde(deserialize_with = "revocations")]
    pub revoked_apps: BTreeMap<String, String>,
    pub collections: Collections,
    /// Option values (see `options`) by collection or `collection/app`: defaults or locked.
    pub parameters: BTreeMap<String, BTreeMap<String, Entry>>,
    /// Per collection: values for the settings in `settings::PER_COLLECTION`, defaults or locked.
    pub collection_settings: BTreeMap<String, BTreeMap<String, Entry>>,
    /// Settings for one operating system (`settings::OS_SPECIFIC`), by system and name: each a
    /// plain value (a default) or `{ "value": …, "locked": true }`, checked one by one.
    pub os_specific: BTreeMap<String, BTreeMap<String, Value>>,
    /// Present: the furnish service installs the preset collections' apps (see `service`).
    pub service: Option<Service>,
    /// The desktop app under the organization's name, logo and colors.
    pub branding: Branding,
    /// The organization's furnish addresses (see `endpoint`): their collections are preset.
    pub endpoints: Vec<String>,
    /// Apps (`collection/app`) installed on first launch, e.g. a VPN client.
    pub auto_install: Vec<String>,
    /// Set: apps may use only these DSC resource types (ignoring case), besides furnish's own.
    pub allowed_resource_types: Option<Vec<String>>,
    /// Not part of the policy: endpoint settings `with_endpoints` left out, and why.
    #[serde(skip)]
    pub warnings: Vec<crate::settings::Warning>,
    /// Derived from descriptions, keyed by both name and URL to retain the endpoint's scope.
    #[serde(skip)]
    pub endpoint_tracking: BTreeMap<(String, String), crate::settings::Tracking>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Branding {
    /// Shown instead of "furnish": window title, sidebar, texts.
    pub name: Option<String>,
    /// SVG, PNG, JPEG or WebP: an absolute path, or `<preset collection>/<path>` inside a
    /// collection the policy presets (so it ships with the collection).
    pub logo: Option<String>,
    /// A one-color tray icon (black on transparent), given like `logo`. macOS uses it as a
    /// template image; on Windows and Linux furnish colors it black or white to suit the taskbar.
    pub tray_icon: Option<String>,
    /// Brand color (`#rrggbb`); the app derives its accent shades from it.
    pub accent: Option<String>,
    /// Brand color for the dark theme; defaults to a lighter `accent`.
    pub accent_dark: Option<String>,
    /// Any theme color by name (`canvas`, `sidebar`, `ink`, `highlight`, …), per theme.
    pub theme: Theme,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub light: BTreeMap<String, String>,
    pub dark: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Service {
    /// Members of this group may install without a password. Others need what polkit allows
    /// (`io.github.furnish.install`, by default an administrator password).
    pub allowed_group: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub value: Value,
    /// Users can't change a locked setting; otherwise the value is only the default.
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Collections {
    /// Collections every user gets; users can't remove them.
    pub preset: Vec<Preset>,
    /// Whether users may add their own collections. If not, collections they added are ignored.
    pub users_can_add: bool,
    /// Optional whole-URL allowlist for repositories from personal collections and endpoints.
    /// A malformed allowlist blocks personal additions while all other policy still applies.
    #[serde(deserialize_with = "read_url_allowlist")]
    allowed_url_patterns: Option<Arc<UrlAllowlist>>,
    /// SSH public keys (`ssh-ed25519 AAAA…`): preset collections only use commits signed by one.
    pub trusted_keys: Vec<String>,
}

impl Default for Collections {
    fn default() -> Self {
        Self { preset: Vec::new(), users_can_add: true, allowed_url_patterns: None, trusted_keys: Vec::new() }
    }
}

#[derive(Debug)]
enum UrlAllowlist {
    Restricted { patterns: Vec<String>, matcher: regex::RegexSet },
    Invalid(String),
}

impl PartialEq for UrlAllowlist {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Restricted { patterns: a, .. }, Self::Restricted { patterns: b, .. }) => a == b,
            (Self::Invalid(a), Self::Invalid(b)) => a == b,
            _ => false,
        }
    }
}

impl UrlAllowlist {
    fn compile(value: &Value) -> Result<Self> {
        let patterns = Vec::<String>::deserialize(value)
            .map_err(|_| anyhow::anyhow!("expected an array of regular expression strings"))?;
        let mut anchored = Vec::with_capacity(patterns.len());
        for (index, pattern) in patterns.iter().enumerate() {
            // Parse before grouping alternatives: even a malformed expression must never
            // escape the anchors. Printing the AST also removes free-spacing comments.
            let ast = regex_syntax::ast::parse::Parser::new().parse(pattern)
                .map_err(|error| anyhow::anyhow!("invalid pattern {}: {}", index + 1, error.kind()))?;
            anchored.push(format!(r"\A(?:{ast})\z"));
        }
        let matcher = regex::RegexSet::new(anchored).context("could not compile URL patterns")?;
        Ok(Self::Restricted { patterns, matcher })
    }
}

fn read_url_allowlist<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<Arc<UrlAllowlist>>, D::Error> {
    // An explicit null is invalid. Only omission leaves URLs unrestricted.
    let value = Value::deserialize(d)?;
    // Policy loads on catalog, settings and authentication calls. Share the last compiled
    // rules across reads, always comparing the current field, including invalid values.
    static LAST: Mutex<Option<(Value, Arc<UrlAllowlist>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((previous, rules)) = &*last && previous == &value {
        return Ok(Some(Arc::clone(rules)));
    }
    let rules = Arc::new(UrlAllowlist::compile(&value).unwrap_or_else(|err| UrlAllowlist::Invalid(err.to_string())));
    *last = Some((value, Arc::clone(&rules)));
    Ok(Some(rules))
}

impl Collections {
    pub fn has_user_url_restriction(&self) -> bool {
        self.allowed_url_patterns.is_some()
    }

    /// Effective expressions for display. An empty list allows no personal collection URLs.
    pub fn user_url_patterns(&self) -> Option<&[String]> {
        match self.allowed_url_patterns.as_deref() {
            None => None,
            Some(UrlAllowlist::Restricted { patterns, .. }) => Some(patterns),
            Some(UrlAllowlist::Invalid(_)) => Some(&[]),
        }
    }

    pub(crate) fn url_patterns_error(&self) -> Option<&str> {
        match self.allowed_url_patterns.as_deref() {
            Some(UrlAllowlist::Invalid(reason)) => Some(reason),
            _ => None,
        }
    }

    /// Apply only the URL restriction. The caller separately checks whether users may add
    /// collections and whether the organization itself supplied the source.
    pub fn check_user_url(&self, url: &str) -> Result<()> {
        match self.allowed_url_patterns.as_deref() {
            None => Ok(()),
            Some(UrlAllowlist::Restricted { matcher, .. }) if matcher.is_match(url) => Ok(()),
            Some(UrlAllowlist::Restricted { .. }) => anyhow::bail!("this URL does not match your organization's collections.allowedUrlPatterns"),
            Some(UrlAllowlist::Invalid(reason)) => anyhow::bail!("invalid collections.allowedUrlPatterns: {reason}; personal collection URLs are blocked"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    pub url: String,
    /// Kept as input until checkout so one invalid selector blocks only its own collection.
    #[serde(default, deserialize_with = "present_value")]
    pub tracking: Option<Value>,
}

// A malformed withdrawal must never authorize removal or disable other policy.
fn revocations<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<BTreeMap<String,String>,D::Error> {
    let raw = Value::deserialize(d)?;
    let mut valid = BTreeMap::new();
    for (key, value) in raw.as_object().into_iter().flatten() {
        if let Some(reason) = value.as_str().filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
            && let Some((collection, id)) = key.split_once('/')
            && crate::catalog::check_name(collection).is_ok() && crate::catalog::check_name(id).is_ok()
        {
            valid.insert(key.clone(), reason.to_owned());
        } else {
            eprintln!("warning: invalid revokedApps entry ignored");
        }
    }
    Ok(valid)
}

fn present_value<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

/// The policy, or none. An unreadable policy is reported and ignored rather than blocking furnish.
// ponytail: fail open on a broken policy; fail closed (refuse to run) if admins prefer that.
pub fn load() -> Policy {
    with_known_endpoints(load_native(), crate::endpoint::known())
}

/// Only what the admin deployed, without the endpoints' defaults.
pub fn load_native() -> Policy {
    match read() {
        Ok(policy) => policy.unwrap_or_default(),
        Err(err) => {
            eprintln!("warning: ignoring the admin policy: {err:#}");
            Policy::default()
        }
    }
}

/// The policy with what these endpoints (the first added first) say; see `with_endpoints`.
pub fn with_known_endpoints(mut policy: Policy, endpoints: Vec<(String, crate::endpoint::Description)>) -> Policy {
    let endpoints = speaking_for_own(&policy, endpoints, local_remote);
    with_endpoints(&mut policy, &endpoints);
    policy
}

impl Policy {
    pub(crate) fn names_endpoint(&self, origin: &str) -> bool {
        self.endpoints.iter().any(|e| crate::endpoint::origin(e).as_deref() == Some(origin))
    }

    /// A named endpoint provides managed collections. For a user-added endpoint the whole
    /// description must be admissible before it can supply credentials, defaults or checkouts.
    pub(crate) fn check_endpoint(&self, origin: &str, collections: &[crate::endpoint::Collection], check_url: fn(&Collections, &str) -> Result<()>) -> Result<()> {
        if self.names_endpoint(origin) {
            return Ok(());
        }
        anyhow::ensure!(self.collections.users_can_add, "your organization manages the collections; adding other furnish addresses isn't allowed");
        for c in collections {
            check_url(&self.collections, &c.url).with_context(|| format!("collection '{}'", c.name))?;
        }
        Ok(())
    }
}

/// The endpoints whose defaults apply, each with only the collections it may speak for. Without
/// `usersCanAdd`, only the endpoints the policy names count. An endpoint the user added doesn't
/// speak for a collection the admin presets (directly or through a named endpoint), nor for one
/// of the user's that comes from elsewhere (`local_url`: a collection's git URL on this computer).
pub fn speaking_for_own(
    policy: &Policy,
    endpoints: Vec<(String, crate::endpoint::Description)>,
    local_url: impl Fn(&str) -> Option<String>,
) -> Vec<(String, crate::endpoint::Description)> {
    let named: Vec<String> = policy.endpoints.iter().filter_map(|e| crate::endpoint::origin(e)).collect();
    let mut admins: Vec<String> = policy.collections.preset.iter().map(|p| p.name.clone()).collect();
    admins.extend(endpoints.iter().filter(|(o, _)| named.contains(o)).flat_map(|(_, d)| d.collections.iter().map(|c| c.name.clone())));
    endpoints
        .into_iter()
        .filter(|(origin, d)| policy.check_endpoint(origin, &d.collections, Collections::check_user_url).is_ok())
        .map(|(origin, mut d)| {
            if !named.contains(&origin) {
                d.collections.retain(|c| !admins.contains(&c.name) && local_url(&c.name).is_none_or(|url| url == c.url));
            }
            (origin, d)
        })
        .collect()
}

/// The known endpoints whose defaults apply now, as `speaking_for_own` leaves them.
pub fn endpoints_in_effect() -> Vec<(String, crate::endpoint::Description)> {
    speaking_for_own(&load_native(), crate::endpoint::known(), local_remote)
}

/// The git URL of a collection the user added, read from its git config (no git process: the
/// policy is loaded often).
pub(crate) fn local_remote(name: &str) -> Option<String> {
    crate::catalog::check_name(name).ok()?;
    let config = std::fs::read_to_string(crate::catalog::data_dir().join("collections").join(name).join(".git").join("config")).ok()?;
    let mut in_origin = false;
    for line in config.lines().map(str::trim) {
        if line.starts_with('[') {
            in_origin = line == r#"[remote "origin"]"#;
        } else if in_origin && let Some((key, value)) = line.split_once('=') && key.trim() == "url" {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// Settings an endpoint may set for everything, as a default: when and how furnish updates,
/// reports, and the languages. Settings in `settings::PER_COLLECTION` apply to its own
/// collections only; others (such as `parameters` or `noAutoUpdate`) aren't an endpoint's to set.
pub const ENDPOINT_SETTINGS: [&str; 8] =
    ["startAtSignIn", "updateOnLaunch", "updateIntervalMinutes", "loadAwareUpdates", "reporting", "reportHostname", "language", "fallbackLanguage"];

/// Add what the organization's endpoints say (as from `speaking_for_own`, the first added first):
/// the collections of endpoints the policy names become presets. Each endpoint's option values,
/// per-collection settings and apps to install apply to its own collections only, and its
/// settings only from `ENDPOINT_SETTINGS`. Branding comes from the first endpoint the policy
/// names that has some, or without such, only from the first endpoint added. All of it fills in
/// what the policy leaves open, as defaults (never locked).
pub fn with_endpoints(policy: &mut Policy, endpoints: &[(String, crate::endpoint::Description)]) {
    let named: Vec<String> = policy.endpoints.iter().filter_map(|e| crate::endpoint::origin(e)).collect();
    let brander = if endpoints.iter().any(|(o, _)| named.contains(o)) {
        named.iter().find_map(|n| endpoints.iter().find(|(o, d)| o == n && d.branding.is_some()))
    } else {
        endpoints.first()
    };
    if policy.branding == Branding::default()
        && let Some((_, d)) = brander
        && let Some(mut b) = d.branding.clone().and_then(|b| serde_json::from_value::<Branding>(b).ok())
    {
        // Images only from inside the endpoint's own collections.
        let own = |file: &Option<String>| file.as_deref().and_then(|l| l.split_once('/')).is_some_and(|(c, _)| d.collections.iter().any(|o| o.name == c));
        for file in [&mut b.logo, &mut b.tray_icon] {
            if !own(file) {
                *file = None;
            }
        }
        policy.branding = b;
    }
    for (origin, d) in endpoints {
        let own: Vec<&str> = d.collections.iter().map(|c| c.name.as_str()).collect();
        let owns = |target: &str| own.contains(&target.split('/').next().unwrap_or_default());
        if named.contains(origin) {
            for c in &d.collections {
                if !policy.collections.preset.iter().any(|p| p.name == c.name) {
                    policy.collections.preset.push(Preset { name: c.name.clone(), url: c.url.clone(), tracking: None });
                }
            }
        }
        for c in &d.collections {
            if let Some(selector) = &c.tracking {
                policy.endpoint_tracking.entry((c.name.clone(), c.url.clone())).or_insert_with(|| selector.clone());
            }
        }
        for (key, value) in &d.settings {
            if key == "tracking" { continue; } // A selector belongs to a specific collection and URL.
            let value = endpoint_setting(value);
            let default = || Entry { value: value.clone(), locked: false };
            let applies = ENDPOINT_SETTINGS.contains(&key.as_str()) || crate::settings::PER_COLLECTION.contains(&key.as_str());
            if applies && let Err(err) = crate::settings::check_value(key, value) {
                policy.warnings.push(crate::settings::Warning::Endpoint {
                    host: crate::endpoint::url_host(origin),
                    key: key.clone(),
                    reason: format!("{err:#}"),
                });
                continue;
            }
            if ENDPOINT_SETTINGS.contains(&key.as_str()) {
                policy.settings.entry(key.clone()).or_insert_with(default);
            } else if crate::settings::PER_COLLECTION.contains(&key.as_str()) {
                for c in &own {
                    policy.collection_settings.entry(c.to_string()).or_default().entry(key.clone()).or_insert_with(default);
                }
            }
        }
        for (target, values) in d.parameters.iter().filter(|(t, _)| owns(t)) {
            let entries = policy.parameters.entry(target.clone()).or_default();
            for (name, value) in values {
                entries.entry(name.clone()).or_insert(Entry { value: value.clone(), locked: false });
            }
        }
        for app in d.auto_install.iter().filter(|a| a.contains('/') && owns(a)) {
            if !policy.auto_install.contains(app) {
                policy.auto_install.push(app.clone());
            }
        }
    }
}

/// An endpoint setting's value: given plainly (`"reporting": "errors"`) or, like in the admin
/// policy, as `{"value": "errors"}`. An endpoint never locks anything, so `locked` is ignored.
fn endpoint_setting(value: &Value) -> &Value {
    match value.as_object() {
        Some(o) if o.contains_key("value") && o.keys().all(|k| k == "value" || k == "locked") => &o["value"],
        _ => value,
    }
}

pub(crate) fn read() -> Result<Option<Policy>> {
    // A real machine policy takes precedence over the test fixture.
    if let Some(policy) = native()? {
        return Ok(Some(policy));
    }
    if let Some(path) = std::env::var_os("FURNISH_POLICY_FILE") {
        return parse_json_file(std::path::Path::new(&path)).map(Some);
    }
    Ok(None)
}

fn parse_json_file(path: &std::path::Path) -> Result<Policy> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn native() -> Result<Option<Policy>> {
    let path = std::path::Path::new("/etc/furnish/policy.json");
    if !path.try_exists()? {
        return Ok(None);
    }
    parse_json_file(path).map(Some)
}

#[cfg(target_os = "macos")]
fn native() -> Result<Option<Policy>> {
    let user = std::env::var("USER").ok()
        .filter(|s| !s.contains('/') && s != "..").unwrap_or_default();
    let base = std::path::Path::new("/Library/Managed Preferences");
    for path in [base.join(&user).join(format!("{ID}.plist")), base.join(format!("{ID}.plist"))] {
        if path.exists() {
            return parse_plist(&path).map(Some);
        }
    }
    Ok(None)
}

/// Managed preferences are plists; the dictionary has the same structure as the JSON.
pub fn parse_plist(path: &std::path::Path) -> Result<Policy> {
    plist::from_file(path).with_context(|| format!("parsing {}", path.display()))
}

#[cfg(windows)]
fn native() -> Result<Option<Policy>> {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Policies\furnish") else {
        return Ok(None);
    };
    let Ok(json) = key.get_value::<String, _>("Policy") else {
        return Ok(None);
    };
    serde_json::from_str(&json).context(r"parsing HKLM\SOFTWARE\Policies\furnish\Policy").map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_and_json_mean_the_same() {
        let json: Policy = serde_json::from_str(
            r#"{"settings":{"updateIntervalMinutes":{"value":60,"locked":true}},
                "collections":{"preset":[{"name":"acme","url":"git@example.com:acme.git","tracking":{"mode":"tag","pattern":"^v","order":"newest"}}],"usersCanAdd":false,"allowedUrlPatterns":["git@corp:.+"]}}"#,
        )
        .unwrap();
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>settings</key><dict>
    <key>updateIntervalMinutes</key><dict><key>value</key><integer>60</integer><key>locked</key><true/></dict>
  </dict>
  <key>collections</key><dict>
    <key>preset</key><array><dict><key>name</key><string>acme</string><key>url</key><string>git@example.com:acme.git</string>
    <key>tracking</key><dict><key>mode</key><string>tag</string><key>pattern</key><string>^v</string><key>order</key><string>newest</string></dict></dict></array>
    <key>usersCanAdd</key><false/>
    <key>allowedUrlPatterns</key><array><string>git@corp:.+</string></array>
  </dict>
</dict></plist>"#;
        let dir = std::env::temp_dir().join(format!("furnish-policy-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("policy.plist");
        std::fs::write(&path, xml).unwrap();
        assert_eq!(parse_plist(&path).unwrap(), json);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn endpoints_fill_in_defaults_but_never_override_or_lock() {
        let mut p: Policy = serde_json::from_str(
            r#"{"endpoints": ["furnish.acme.tld"],
                "settings": {"updateIntervalMinutes": {"value": 60, "locked": true}},
                "branding": {"name": "Admin's"}}"#,
        )
        .unwrap();
        let d: crate::endpoint::Description = serde_json::from_value(serde_json::json!({
            "name": "Acme", "issuer": "https://sso.acme.tld", "clientId": "furnish",
            "collections": [{"name": "acme", "url": "https://furnish.acme.tld/git/acme.git"}],
            "branding": {"name": "Acme Apps"},
            "settings": {"updateIntervalMinutes": 5, "loadAwareUpdates": false, "startAtSignIn": false},
            "parameters": {"acme": {"role": "developer"}},
            "autoInstall": ["acme/vpn"]
        }))
        .unwrap();
        let other = crate::endpoint::Description { collections: vec![], ..d.clone() };
        with_endpoints(&mut p, &[("https://furnish.acme.tld".into(), d), ("https://elsewhere.tld".into(), other)]);
        // Its collections are preset because the policy names it.
        assert_eq!(p.collections.preset, [Preset { name: "acme".into(), url: "https://furnish.acme.tld/git/acme.git".into(), tracking: None }]);
        // The policy's own values win; the endpoint's only fill gaps, unlocked.
        assert_eq!(p.branding.name.as_deref(), Some("Admin's"));
        assert_eq!(p.settings["updateIntervalMinutes"], Entry { value: 60.into(), locked: true });
        assert_eq!(p.settings["loadAwareUpdates"], Entry { value: false.into(), locked: false });
        assert_eq!(p.settings["startAtSignIn"], Entry { value: false.into(), locked: false });
        assert!(!p.parameters["acme"]["role"].locked);
        assert_eq!(p.auto_install, ["acme/vpn"]);
    }

    fn description(v: serde_json::Value) -> crate::endpoint::Description {
        let mut base = serde_json::json!({"name": "X", "issuer": "https://sso.x.tld", "clientId": "furnish", "collections": []});
        base.as_object_mut().unwrap().extend(v.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    #[test]
    fn endpoints_only_set_things_for_their_own_collections() {
        let acme = description(serde_json::json!({
            "collections": [{"name": "acme", "url": "https://furnish.acme.tld/git/acme.git"}],
            "settings": {"reporting": "all", "fallback": "off", "parameters": {"other": {"x": 1}}, "noAutoUpdate": ["other/app"],
                         "collections": {"other": {"fallback": "automatic"}}},
            "parameters": {"acme": {"role": "dev"}, "acme/vpn": {"region": "eu"}, "other": {"role": "admin"}, "other/app": {"x": 1}},
            "autoInstall": ["acme/vpn", "other/app", "acmeevil/app", "acme"]
        }));
        let mut p = Policy::default();
        with_endpoints(&mut p, &[("https://furnish.acme.tld".into(), acme)]);
        assert_eq!(p.auto_install, ["acme/vpn"]);
        assert_eq!(p.parameters.keys().collect::<Vec<_>>(), ["acme", "acme/vpn"]);
        assert_eq!(p.settings.keys().collect::<Vec<_>>(), ["reporting"]);
        // A per-collection setting only for its own collection.
        assert_eq!(p.collection_settings.keys().collect::<Vec<_>>(), ["acme"]);
        assert_eq!(p.collection_settings["acme"]["fallback"], Entry { value: "off".into(), locked: false });
    }

    #[test]
    fn an_invalid_endpoint_setting_is_left_out_and_the_others_apply() {
        let acme = description(serde_json::json!({
            "collections": [{"name": "acme", "url": "https://furnish.acme.tld/git/acme.git"}],
            "settings": {"reporting": {"value": {"value": "off"}}, "updateIntervalMinutes": "often", "fallback": "sometimes",
                         "loadAwareUpdates": false, "language": {"value": "de", "locked": true}, "blobsOnDemand": {"value": false}}
        }));
        let mut p = Policy::default();
        with_endpoints(&mut p, &[("https://furnish.acme.tld".into(), acme)]);
        assert_eq!(p.settings.keys().collect::<Vec<_>>(), ["language", "loadAwareUpdates"]);
        // The form of the admin policy works too, but an endpoint never locks a setting.
        assert_eq!(p.settings["language"], Entry { value: "de".into(), locked: false });
        assert_eq!(p.collection_settings["acme"].keys().collect::<Vec<_>>(), ["blobsOnDemand"]);
        assert_eq!(p.warnings.len(), 3, "{:?}", p.warnings);
        assert!(p.warnings.iter().map(ToString::to_string).any(|w| w.starts_with("furnish.acme.tld: ignoring setting 'reporting'")), "{:?}", p.warnings);
        // What the endpoint sets validly still counts, and saving other settings isn't affected.
        let e = crate::settings::merge(&p, &serde_json::Map::new());
        assert!(!e.settings.load_aware_updates);
        assert_eq!(e.settings.language, crate::settings::Language::De);
        assert_eq!(e.warnings, p.warnings);
    }

    #[test]
    fn added_endpoints_dont_speak_for_others_collections() {
        let p: Policy = serde_json::from_str(r#"{"collections": {"preset": [{"name": "it", "url": "git@x:it.git"}]}}"#).unwrap();
        let mut lookalike = description(serde_json::json!({
            "collections": [{"name": "it", "url": "https://furnish-acme.tld/git/it.git"},
                            {"name": "acme", "url": "https://furnish-acme.tld/git/acme.git"},
                            {"name": "own", "url": "https://furnish-acme.tld/git/own.git"}],
            "parameters": {"it": {"a": 1}, "acme": {"a": 1}, "own": {"a": 1}},
            "autoInstall": ["it/x", "acme/x", "own/x"]
        }));
        for c in &mut lookalike.collections {
            c.tracking = Some(crate::settings::Tracking::Branch { name: "next".into() });
        }
        // The user's collection "acme" comes from the real address.
        let local = |name: &str| (name == "acme").then(|| "https://furnish.acme.tld/git/acme.git".to_string());
        let mut endpoints = speaking_for_own(&p, vec![("https://furnish-acme.tld".into(), lookalike)], local);
        let mut policy = p.clone();
        with_endpoints(&mut policy, &endpoints);
        assert_eq!(policy.auto_install, ["own/x"]);
        assert_eq!(policy.parameters.keys().collect::<Vec<_>>(), ["own"]);
        assert_eq!(policy.endpoint_tracking.keys().collect::<Vec<_>>(), [&("own".to_string(), "https://furnish-acme.tld/git/own.git".to_string())]);
        // Without usersCanAdd, only addresses the policy names count.
        let mut locked_down = p.clone();
        locked_down.collections.users_can_add = false;
        endpoints = speaking_for_own(&locked_down, endpoints, |_| None);
        assert!(endpoints.is_empty());
    }

    #[test]
    fn branding_comes_from_named_or_the_first_added_endpoint() {
        let first = description(serde_json::json!({
            "collections": [{"name": "a", "url": "https://a.tld/git/a.git"}],
            "branding": {"name": "A", "logo": "b/logo.svg", "trayIcon": "b/tray.svg"}}));
        let second = description(serde_json::json!({
            "collections": [{"name": "b", "url": "https://b.tld/git/b.git"}],
            "branding": {"name": "B", "logo": "b/logo.svg", "trayIcon": "b/tray.svg"}}));
        let both = [("https://a.tld".to_string(), first.clone()), ("https://b.tld".to_string(), second.clone())];
        let mut p = Policy::default();
        with_endpoints(&mut p, &both);
        // The first added; its logo points into another address's collection, so no logo.
        assert_eq!((p.branding.name.as_deref(), p.branding.logo, p.branding.tray_icon), (Some("A"), None, None));
        // An endpoint the policy names wins, with a logo from its own collection.
        let mut p: Policy = serde_json::from_str(r#"{"endpoints": ["b.tld"]}"#).unwrap();
        with_endpoints(&mut p, &both);
        assert_eq!((p.branding.name.as_deref(), p.branding.logo.as_deref()), (Some("B"), Some("b/logo.svg")));
        assert_eq!(p.branding.tray_icon.as_deref(), Some("b/tray.svg"));
        // The first added without branding: none, even if a later one has some.
        let plain = description(serde_json::json!({"collections": []}));
        let mut p = Policy::default();
        with_endpoints(&mut p, &[("https://a.tld".into(), plain), ("https://b.tld".into(), second)]);
        assert_eq!(p.branding, Branding::default());
    }

    #[test]
    fn user_url_patterns_match_the_whole_git_url() {
        let patterns = serde_json::json!([
            r"https://git\.example/team/[a-z-]+\.git|git@git\.example:team/[a-z-]+\.git",
            "(?ix) https://secondary [.] example / mirror # trusted mirror",
        ]);
        let p: Policy = serde_json::from_value(serde_json::json!({"collections":{"allowedUrlPatterns":patterns}})).unwrap();
        let c = &p.collections;
        assert!(c.has_user_url_restriction());
        for url in ["https://git.example/team/a.git", "git@git.example:team/b.git", "HTTPS://SECONDARY.EXAMPLE/mirror"] {
            c.check_user_url(url).unwrap();
        }
        for url in ["Xhttps://git.example/team/a.git", "git@git.example:team/b.git/more", "https://git.example.evil/team/a.git", "/tmp/a"] {
            assert!(c.check_user_url(url).is_err(), "{url}");
        }
        let effective = crate::settings::merge(&p, &serde_json::Map::new());
        assert!(effective.warnings.is_empty());
        assert_eq!(serde_json::to_value(effective).unwrap()["allowedCollectionUrlPatterns"], patterns);
    }

    #[test]
    fn malformed_or_empty_url_patterns_deny_personal_sources_without_discarding_policy() {
        for rules in [Value::Null, true.into(), ".*".into(), serde_json::json!([".*", 3]), serde_json::json!([".*", ")|.*|(?:"])] {
            let p: Policy = serde_json::from_value(serde_json::json!({
                "collections": {"allowedUrlPatterns":rules, "preset":[{"name":"acme","url":"git@corp:acme"}]},
                "settings":{"startAtSignIn":{"value":false,"locked":true}}
            })).unwrap();
            let error = p.collections.check_user_url("https://secret@example.test/x").unwrap_err().to_string();
            assert!(error.contains("invalid collections.allowedUrlPatterns") && !error.contains("secret"), "{error}");
            assert_eq!(p.collections.preset[0].name, "acme");
            let effective = crate::settings::merge(&p, &serde_json::Map::new());
            assert!(effective.locked.iter().any(|setting| setting == "startAtSignIn"));
            assert_eq!(effective.allowed_collection_url_patterns, Some(vec![]));
            assert!(matches!(&effective.warnings[..], [crate::settings::Warning::Policy { key, reason }]
                if key == "collections.allowedUrlPatterns" && reason.contains("blocked")));
        }
        let p: Policy = serde_json::from_str(r#"{"collections":{"allowedUrlPatterns":[]}}"#).unwrap();
        assert!(p.collections.check_user_url("anywhere").is_err());
        assert!(p.collections.url_patterns_error().is_none());
        let p = Policy::default();
        p.collections.check_user_url("/anywhere").unwrap();
        assert!(!p.collections.has_user_url_restriction());
        assert!(p.collections.user_url_patterns().is_none());
    }

    #[test]
    fn changing_url_patterns_replaces_the_matcher_for_new_policy_reads() {
        let load = |rule| serde_json::from_value::<Policy>(serde_json::json!({
            "collections": {"allowedUrlPatterns": [rule]}
        })).unwrap().collections;
        let previous = load("git@old:.*");
        let current = load("git@new:.*");
        assert!(previous.check_user_url("git@old:a").is_ok());
        assert!(current.check_user_url("git@old:a").is_err());
        assert!(current.check_user_url("git@new:a").is_ok());
        assert!(load("[").check_user_url("git@new:a").is_err());
        assert!(load("git@old:.*").check_user_url("git@old:a").is_ok());
    }

    #[test]
    fn defaults_allow_adding_collections() {
        let p: Policy = serde_json::from_str("{}").unwrap();
        assert!(p.collections.users_can_add);
        assert!(serde_json::from_str::<Policy>(r#"{"setings":{}}"#).is_err()); // typos are caught
    }
}
