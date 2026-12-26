//! `scripts/iphone-check.sh` takes the test iPhone's lock so that no other project's session gives it back (B87).
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// Runs `script` with the check's helpers sourced, its phone driver replaced by `driver` (a shell script's body).
fn with_driver(driver: &str, script: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = tempfile::tempdir().unwrap();
    let ui = dir.path().join("ui.sh");
    std::fs::write(&ui, format!("#!/bin/sh\n{driver}\n")).unwrap();
    std::fs::set_permissions(&ui, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(". scripts/iphone-check.sh; {script}"))
        .current_dir(root)
        .env("IPHONE_UI", &ui)
        .env("IPHONE_ME", "T1")
        .env("AGENT_SLOT", "1")
        .output()
        .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// Every project's runner has a slot 1 and may have a task T1, and iFizBox's gives back any phone lock marked with its own slot number or
/// held under its own task's id when a session ends: Home, every app swiped away, screen off, in the middle of lumen's Stream.
#[test]
fn the_phone_lock_names_no_runner_slot() {
    let said = with_driver(r#"echo "$1 $2 slot=[$AGENT_SLOT]""#, "phone_lock");
    assert_eq!(said.trim(), "lock lumen-T1 slot=[]");
}

#[test]
fn a_failure_says_when_the_phone_was_taken_away() {
    let lost = with_driver("echo free", "phone_locked=1; fail 'the Stream is black'");
    assert!(lost.contains("FAIL: the Stream is black"), "{lost}");
    assert!(lost.contains("no longer holds the phone's lock"), "{lost}");

    let held = with_driver("echo lumen-T1; exit 75", "phone_locked=1; fail 'the Stream is black'");
    assert!(!held.contains("no longer holds"), "{held}");
}

#[test]
fn a_refused_phone_command_says_so_too() {
    let lost = with_driver("echo free; exit 1", "phone_locked=1; u home; echo status $?");
    assert!(lost.contains("no longer holds the phone's lock"), "{lost}");
    assert!(lost.contains("status 1"), "{lost}");
}
