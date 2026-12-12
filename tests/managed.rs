#![cfg(unix)]
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn run(root: &Path, user: &str, args: &[&str], ok: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_furnish"))
        .args(args)
        .env("HOME", root)
        .env("FURNISH_DATA_DIR", root.join(user))
        .env("FURNISH_SYSTEM_DIR", root.join("system"))
        .env("FURNISH_POLICY_FILE", root.join("policy"))
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.success(), ok, "{args:?} {text}");
    text
}

fn setup(root: &Path) -> Value {
    let repo = root.join("git");
    fs::create_dir_all(repo.join("apps")).unwrap();
    for app in ["vpn", "tool", "shared", "other"] {
        let marker = root.join(app);
        let deps = if app == "tool" || app == "other" {
            json!([{"app":"shared","required":true}])
        } else {
            json!([])
        };
        let doc = json!({"metadata":{"furnish":{"perUser":true,"dependencies":deps,"healthChecks":{"step":{"intervalMinutes":1}}}},
        "resources":[{"name":"step","type":"Furnish/Command","properties":{
            "test":{"command":["test","-f",marker]},
            "set":["touch",marker],
            "remove":["/bin/sh","-c","test ! -f \"$1\" && rm -f \"$2\"","sh",root.join("fail"),marker]
        }}]});
        fs::write(repo.join(format!("apps/{app}.dsc.yaml")), doc.to_string()).unwrap();
    }
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec!["commit", "-qm", "apps"],
    ] {
        assert!(
            Command::new("git")
                .current_dir(&repo)
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.org",
                    "-c",
                    "commit.gpgsign=false"
                ])
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    json!({"collections":{"preset":[{"name":"org","url":repo}]},"settings":{"reporting":{"value":"all","locked":true},"selfUpdate":{"value":"off"}}})
}

fn queue(root: &Path, user: &str) -> Vec<Value> {
    fs::read_to_string(root.join(user).join("reports/queue.ndjson"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn managed_identity_is_shared_and_existing_events_keep_their_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    for user in ["alice", "bob"] {
        fs::create_dir_all(root.join(user)).unwrap();
        fs::write(
            root.join(user).join("settings.json"),
            r#"{"reportingDeviceId":"spoofed"}"#,
        )
        .unwrap();
        for (i, id) in [
            json!(null),
            json!("fleet-42"),
            json!("bad id"),
            json!("fleet-43"),
            json!(123),
        ]
        .into_iter()
        .enumerate()
        {
            policy["reportingDeviceId"] = id;
            fs::write(root.join("policy"), policy.to_string()).unwrap();
            run(
                root,
                user,
                &[if i % 2 == 0 { "install" } else { "uninstall" }, "vpn"],
                true,
            );
        }
        let reports = queue(root, user);
        let ids: Vec<_> = reports
            .iter()
            .filter(|e| e["app"] == "org/vpn")
            .map(|e| e["device"].as_str().unwrap())
            .collect();
        let fallback = fs::read_to_string(root.join(user).join("reports/device-id")).unwrap();
        assert_eq!(
            ids,
            [&fallback, "fleet-42", &fallback, "fleet-43", &fallback]
        );
        fs::remove_file(root.join("vpn")).unwrap();
    }
    assert_ne!(
        queue(root, "alice")[0]["device"],
        queue(root, "bob")[0]["device"]
    );
}

#[test]
fn revoke_offline_with_trusted_snapshot_and_persistent_retry() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    let save = |policy: &Value| fs::write(root.join("policy"), policy.to_string()).unwrap();
    let invoke = |args: &[&str]| run(root, "alice", args, true);
    save(&policy);
    invoke(&["install", "vpn"]);
    let data = root.join("alice");
    let file = data.join("collections/org/apps/vpn.dsc.yaml");
    let original = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    fs::rename(root.join("git"), root.join("offline")).unwrap();
    invoke(&["health-check"]);
    assert!(root.join("vpn").exists());
    policy["revokedApps"] = json!({"org/vpn":"withdrawn","org/absent":"gone"});
    save(&policy);
    fs::write(root.join("fail"), "").unwrap();
    let lock = fs::File::open(data.join("operations.lock")).unwrap();
    lock.lock().unwrap();
    invoke(&["health-check"]);
    drop(lock);
    assert!(
        !queue(root, "alice")
            .iter()
            .any(|e| e["event"] == "revocation")
    );
    assert!(invoke(&["health-check"]).contains("attempt 1"));
    fs::remove_file(root.join("fail")).unwrap();
    invoke(&["health-check"]);
    assert!(root.join("vpn").exists());
    let dir = fs::read_dir(data.join("managed-apps"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let path = dir.join("status.json");
    let due = || {
        let mut status: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        status["next"] = json!(0);
        fs::write(&path, status.to_string()).unwrap();
    };
    let receipt: Value =
        serde_json::from_slice(&fs::read(dir.join("receipt.json")).unwrap()).unwrap();
    let snapshot = dir
        .join(receipt["snapshot"].as_str().unwrap())
        .join("apps/vpn.dsc.yaml");
    let clean = fs::read(&snapshot).unwrap();
    fs::write(&snapshot, "changed").unwrap();
    due();
    assert!(invoke(&["health-check"]).contains("snapshot changed"));
    assert!(root.join("vpn").exists());
    fs::write(&snapshot, clean).unwrap();
    due();
    assert!(invoke(&["health-check"]).contains("removed"));
    invoke(&["health-check"]);
    assert!(!root.join("vpn").exists());
    let events: Vec<_> = queue(root, "alice")
        .into_iter()
        .filter(|e| e["event"] == "revocation")
        .map(|e| e["outcome"].clone())
        .collect();
    assert_eq!(
        events,
        vec![json!("failed"), json!("failed"), json!("succeeded")]
    );
    fs::write(file, original).unwrap();
    assert!(run(root, "alice", &["install", "vpn"], false).contains("withdrawn"));
    policy["revokedApps"] = json!({});
    save(&policy);
    invoke(&["health-check"]);
    assert!(!root.join("vpn").exists());
    invoke(&["install", "vpn"]);
}

#[test]
fn revoking_one_app_preserves_dependents_and_unowned_programs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    for app in ["tool", "other"] {
        run(root, "alice", &["install", app], true);
    }
    fs::write(root.join("vpn"), "external").unwrap();
    policy["revokedApps"] =
        json!({"org/tool":"withdrawn","org/shared":"withdrawn","org/vpn":"withdrawn"});
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    let result = run(root, "alice", &["health-check"], true);
    assert!(result.contains("required by"), "{result}");
    assert!(result.contains("external or unrecorded"), "{result}");
    assert!(
        queue(root, "alice")
            .iter()
            .any(|e| e["event"] == "revocation"
                && e["app"] == "org/vpn"
                && e["outcome"] == "failed")
    );
    assert!(!root.join("tool").exists());
    for name in ["shared", "other", "vpn"] {
        assert!(root.join(name).exists());
    }
}

#[test]
fn invalid_policy_cannot_trigger_removal_and_failed_attempts_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    let save = |policy: &Value| fs::write(root.join("policy"), policy.to_string()).unwrap();
    let tick = || run(root, "alice", &["health-check"], true);
    save(&policy);
    run(root, "alice", &["install", "vpn"], true);
    for invalid in [
        json!(false),
        json!(" "),
        json!(null),
        json!({"remove":true}),
    ] {
        policy["revokedApps"] = json!({"org/vpn":invalid});
        save(&policy);
        tick();
        assert!(root.join("vpn").exists());
    }
    policy["revokedApps"] = json!({"org/vpn":"retired"});
    fs::write(root.join("fail"), "").unwrap();
    save(&policy);
    fs::remove_file(root.join("vpn")).unwrap();
    let status = fs::read_dir(root.join("alice/managed-apps"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("status.json");
    for i in 1..=3 {
        assert!(tick().contains(&format!("attempt {i} of 3")));
        assert!(!root.join("vpn").exists(), "repair ran while revoked");
        let mut state: Value = serde_json::from_slice(&fs::read(&status).unwrap()).unwrap();
        state["next"] = json!(0);
        fs::write(&status, state.to_string()).unwrap();
    }
    fs::remove_file(root.join("fail")).unwrap();
    assert!(tick().contains("attempt 3 of 3"));
    assert_eq!(
        queue(root, "alice")
            .iter()
            .filter(|e| e["event"] == "revocation")
            .count(),
        3
    );
}

#[test]
fn updates_only_inherit_ownership_of_unchanged_resources() {
    for case in ["added", "retargeted", "owned"] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut policy = setup(root);
        fs::write(root.join("policy"), policy.to_string()).unwrap();
        let invoke = |args: &[&str]| run(root, "alice", args, true);
        let external = root.join("external");
        fs::write(&external, "pre-existing").unwrap();
        invoke(&["install", "vpn"]);

        let repo = root.join("git");
        let file = repo.join("apps/vpn.dsc.yaml");
        let mut doc: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let step = |name: &str, path: &Path| {
            json!({
                "name": name, "type": "Furnish/Command",
                "properties": {
                    "test": {"command": ["test", "-f", path]},
                    "set": ["touch", path],
                    "remove": ["rm", "-f", path]
                }
            })
        };
        let resources = doc["resources"].as_array_mut().unwrap();
        match case {
            "added" => resources.push(step("existing", &external)),
            "retargeted" => resources[0] = step("step", &external),
            _ => (),
        }
        let new = root.join("new");
        resources.push(step("new", &new));
        fs::write(&file, doc.to_string()).unwrap();
        assert!(
            Command::new("git")
                .current_dir(&repo)
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@example.org",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-qam",
                    "update"
                ])
                .status()
                .unwrap()
                .success()
        );
        invoke(&["collection", "update", "org"]);
        invoke(&["install", "vpn"]);
        assert!(new.exists());
        policy["revokedApps"] = json!({"org/vpn": "retired"});
        fs::write(root.join("policy"), policy.to_string()).unwrap();
        let status = invoke(&["health-check"]);
        assert_eq!(
            fs::read_to_string(&external).unwrap(),
            "pre-existing",
            "{case}"
        );
        if case == "owned" {
            assert!(status.contains("removed"), "{status}");
            assert!(!root.join("vpn").exists() && !new.exists());
        } else {
            assert!(status.contains("removal blocked"), "{case}: {status}");
            assert!(root.join("vpn").exists() && new.exists());
        }
    }
}

#[test]
fn reinstalling_a_held_app_keeps_ownership_of_its_bundled_file() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    let repo = root.join("git");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&repo)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.org",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    let target = root.join("prefs");
    for source in ["old", "new"] {
        fs::write(repo.join(source), source).unwrap();
        let doc = json!({"metadata":{"furnish":{"perUser":true}},
        "resources":[{"name":"prefs","type":"Furnish/File","properties":{"source":source,"path":target}}]});
        fs::write(repo.join("apps/vpn.dsc.yaml"), doc.to_string()).unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", source]);
    }
    let old = git(&["rev-parse", "HEAD~1"]);
    let invoke = |args: &[&str]| run(root, "alice", args, true);
    invoke(&["install", "vpn", "--version", &old]);
    assert_eq!(fs::read_to_string(&target).unwrap(), "old");
    fs::remove_file(&target).unwrap();
    invoke(&["install", "vpn"]);
    assert_eq!(fs::read_to_string(&target).unwrap(), "old");
    policy["revokedApps"] = json!({"org/vpn": "retired"});
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    let status = invoke(&["health-check"]);
    assert!(status.contains("removed"), "{status}");
    assert!(!target.exists());
}

#[test]
fn inaccessible_receipt_does_not_fail_install_or_reauthorize_old_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut policy = setup(root);
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    let invoke = |args: &[&str]| run(root, "alice", args, true);
    invoke(&["install", "vpn"]);
    let receipts = root.join("alice/managed-apps");
    let saved = root.join("saved");
    fs::rename(&receipts, &saved).unwrap();
    // Force ENOTDIR even when the tests run as root.
    fs::write(&receipts, "unavailable").unwrap();
    fs::remove_file(root.join("vpn")).unwrap();
    invoke(&["install", "vpn"]);
    assert!(root.join("vpn").exists());
    let record: Value =
        serde_json::from_slice(&fs::read(root.join("alice/versions.json")).unwrap()).unwrap();
    assert!(record["org/vpn"]["good"].is_string());
    assert!(record["org/vpn"]["failed"].is_null());
    fs::remove_file(&receipts).unwrap();
    fs::rename(&saved, &receipts).unwrap();
    policy["revokedApps"] = json!({"org/vpn": "retired"});
    fs::write(root.join("policy"), policy.to_string()).unwrap();
    let status = invoke(&["health-check"]);
    assert!(status.contains("removal blocked"), "{status}");
    assert!(root.join("vpn").exists());
}
