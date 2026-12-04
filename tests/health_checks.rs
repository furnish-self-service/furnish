//! Exercise real native DSC test/set, the persisted repair state and the existing reports queue.
#![cfg(unix)]
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

#[test]
fn repairs_only_the_declared_step_and_never_retries_a_persistent_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let data = root.join("data");
    let repo = data.join("collections/test");
    fs::create_dir_all(repo.join("apps")).unwrap();
    fs::write(root.join("policy.json"), "{}").unwrap();
    let settings = |reporting: &str| fs::write(data.join("settings.json"), json!({"reporting": reporting, "selfUpdate":"off"}).to_string()).unwrap();
    settings("all");
    let marker = root.join("marker");
    let other = root.join("other");
    let attempts = root.join("attempts");
    let fail = root.join("fail");
    let command = |name: &str, path: &Path, set: Value| json!({
        "name": name, "type": "Furnish/Command", "properties": {
            "test": {"command": ["/usr/bin/test", "-f", path.to_str().unwrap()]},
            "set": set, "remove": ["/bin/rm", "-f", path.to_str().unwrap()]
        }
    });
    let doc = json!({
        "metadata": {"furnish": {"perUser": true, "healthChecks": {"vpn": {"intervalMinutes": 1, "repairIntervalMinutes": 5}}}},
        "resources": [
            command("vpn", &marker, json!(["/bin/sh", "-c", "printf x >> \"$1\"; if [ -f \"$2\" ]; then echo SECRET_FROM_COMMAND >&2; exit 1; fi; touch \"$3\"", "sh", attempts, fail, marker])),
            command("other", &other, json!(["/usr/bin/touch", other]))
        ]
    });
    fs::write(repo.join("apps/vpn.dsc.yaml"), doc.to_string()).unwrap();
    for args in [vec!["init", "-q"], vec!["add", "apps"], vec!["commit", "-qm", "collection"]] {
        assert!(Command::new("git").current_dir(&repo).args(["-c", "user.name=Test", "-c", "user.email=test@example.test", "-c", "commit.gpgsign=false"]).args(args).status().unwrap().success());
    }
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_furnish")).args(args).current_dir(root)
            .env("HOME", root).env("FURNISH_DATA_DIR", &data).env("FURNISH_SYSTEM_DIR", root.join("system"))
            .env("FURNISH_POLICY_FILE", root.join("policy.json")).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    };
    let count = || fs::read(&attempts).unwrap().len();
    let reports = || {
        let raw = fs::read_to_string(data.join("reports/queue.ndjson")).unwrap_or_default();
        assert!(!raw.contains("SECRET_FROM_COMMAND"));
        raw.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()).filter(|r| r["event"] == "check").collect::<Vec<_>>()
    };
    // Do not install an app just because it has a health declaration.
    run(&["health-check"]);
    assert!(!marker.exists() && !attempts.exists());
    run(&["install", "test/vpn"]);
    assert_eq!(count(), 1);
    fs::remove_file(&marker).unwrap();
    fs::remove_file(&other).unwrap();
    run(&["health-check"]);
    assert!(marker.exists());
    assert!(!other.exists(), "unmarked resources must not be repaired");
    assert_eq!(count(), 2);
    let first = reports();
    assert_eq!(first.iter().map(|r| r["outcome"].as_str().unwrap()).collect::<Vec<_>>(), ["failed", "repaired"]);
    assert!(first.iter().all(|r| r["step"] == "vpn" && r["app"] == "test/vpn"));
    let state_path = fs::read_dir(data.join("health")).unwrap().next().unwrap().unwrap().path();
    // Advance the persisted clock deterministically, without sleeping or deleting the latch.
    let due = |expire_cooldown: bool| {
        let mut state: Value = serde_json::from_slice(&fs::read(&state_path).unwrap()).unwrap();
        state["lastCheck"] = json!(0);
        if expire_cooldown { state["lastRepair"] = json!(0); }
        fs::write(&state_path, state.to_string()).unwrap();
    };
    fs::remove_file(&marker).unwrap();
    run(&["health-check"]); // not due
    assert_eq!(count(), 2);
    due(false);
    run(&["health-check"]); // due, but cooldown
    assert_eq!(count(), 2);
    fs::write(&fail, "").unwrap();
    due(true);
    run(&["health-check"]);
    assert_eq!(count(), 3);
    assert!(!marker.exists());
    assert_eq!(reports().last().unwrap()["outcome"], "repairFailed");
    run(&["settings", "--no-auto-repair", "test/vpn"]);
    due(true);
    run(&["health-check"]);
    assert_eq!(count(), 3);
    run(&["settings", "--auto-repair", "test/vpn"]);
    due(true);
    run(&["health-check"]); // a separate process, still latched even after toggling
    assert_eq!(count(), 3);
    fs::write(&marker, "").unwrap();
    due(true);
    run(&["health-check"]); // observe actual recovery, not just elapsed time
    fs::remove_file(&marker).unwrap();
    fs::remove_file(&fail).unwrap();
    let before = reports().len();
    settings("off");
    due(true);
    run(&["health-check"]);
    assert_eq!(count(), 4);
    assert!(marker.exists());
    assert_eq!(reports().len(), before);

    // Both switches leave tests and reporting running, without consuming a repair attempt.
    settings("all");
    fs::remove_file(&marker).unwrap();
    run(&["settings", "--no-auto-repair", "test/vpn"]);
    due(true);
    run(&["health-check"]);
    assert_eq!(count(), 4);
    assert_eq!(reports().last().unwrap()["outcome"], "failed");
    let disabled_state: Value = serde_json::from_slice(&fs::read(&state_path).unwrap()).unwrap();
    assert_eq!(disabled_state["lastRepair"], 0);
    run(&["settings", "--disable-auto-repair", "true"]);
    run(&["settings", "--auto-repair", "test/vpn"]);
    due(false);
    run(&["health-check"]);
    assert_eq!(count(), 4, "global opt-out overrides the app setting");
    assert_eq!(reports().last().unwrap()["outcome"], "failed");
    run(&["settings", "--no-auto-repair", "test/vpn"]);
    run(&["settings", "--disable-auto-repair", "false"]);
    due(false);
    run(&["health-check"]);
    assert_eq!(count(), 4, "turning off the global opt-out preserves app exclusions");
    run(&["settings", "--auto-repair", "test/vpn"]);
    due(false);
    run(&["health-check"]);
    assert_eq!(count(), 5);
    assert!(marker.exists());
    assert_eq!(reports().last().unwrap()["outcome"], "repaired");
    run(&["uninstall", "test/vpn"]);
    assert!(!marker.exists(), "uninstall must remove the remaining resource");
    let records: Value = serde_json::from_slice(&fs::read(data.join("installed.json")).unwrap()).unwrap();
    assert!(records.get("test/vpn").is_none(), "uninstall must clear the installation record");
    due(true);
    run(&["health-check"]);
    assert!(!marker.exists());
    assert_eq!(count(), 5);
    // The same partial state without an installation record is not ours to remove.
    fs::write(&marker, "").unwrap();
    run(&["uninstall", "test/vpn"]);
    assert!(marker.exists());
}
