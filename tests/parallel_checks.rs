//! Status checks only read the computer, so the engine runs them side by side.
#![cfg(unix)]
use furnish::engine::{self, Status};
use serde_json::json;
use std::{env, path::Path, thread};

#[test]
fn status_checks_run_at_the_same_time() {
    let temp = tempfile::tempdir().unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rendezvous");
    let path = env::join_paths(std::iter::once(fixtures).chain(env::split_paths(&env::var_os("PATH").unwrap()))).unwrap();
    // SAFETY: before any other thread of this test runs.
    unsafe { env::set_var("PATH", path) };
    engine::init(&temp.path().join("resources")).unwrap();

    let (a, b) = (temp.path().join("a"), temp.path().join("b"));
    let doc = |me: &Path, partner: &Path| json!({
        "$schema": "https://aka.ms/dsc/schemas/v3/bundled/config/document.json",
        "resources": [{"name": "meet", "type": "Test.Furnish/Rendezvous", "properties": {"me": me, "partner": partner}}]
    });
    let (first, second) = (doc(&a, &b), doc(&b, &a));
    let (first, second) = thread::scope(|s| {
        let first = s.spawn(|| engine::status(&first));
        let second = s.spawn(|| engine::status(&second));
        (first.join().unwrap().unwrap(), second.join().unwrap().unwrap())
    });
    assert_eq!((first, second), (Status::Installed, Status::Installed));
}
