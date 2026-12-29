//! `scripts/iphone-check.sh` opens a WebDriverAgent session when there is none: one started again in mid-run has none (T200).
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn executable(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs `script` with the check's helpers sourced and `curl` stubbed, and returns the paths it asked for, in order,
/// with "up" where the phone driver was told to start WebDriverAgent. `status` is the shell that answers /status.
fn calls(status: &str, script: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("calls");
    let ui = dir.path().join("ui.sh");
    executable(&ui, r#"echo "$2" >>"$CALLS""#);
    executable(
        &dir.path().join("curl"),
        &format!(
            r#"for a in "$@"; do case "$a" in http://*) path="/${{a#http://*/}}" ;; esac; done
echo "$path" >>"$CALLS"
case "$path" in
  /status) {status} ;;
  /session) echo '{{"sessionId":"NEW","value":{{}}}}' ;;
  */alert/text) echo '{{"value":"Allow lumen to find devices on local networks?"}}' ;;
  *) echo '{{"value":null}}' ;;
esac"#
        ),
    );
    let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap());
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(". scripts/iphone-check.sh; set -euo pipefail; {script}"))
        .current_dir(root)
        .env("PATH", path)
        .env("CALLS", &log)
        .env("IPHONE_UI", &ui)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let log = std::fs::read_to_string(&log).unwrap();
    log.lines().map(str::to_owned).collect()
}

const NO_SESSION: &str = r#"echo '{"value":{"ready":true},"sessionId":null}'"#;

#[test]
fn a_tap_opens_a_session_when_there_is_none() {
    assert_eq!(calls(NO_SESSION, "tap 300 600"), ["/status", "/session", "/session/NEW/actions"]);
}

#[test]
fn accepting_an_alert_opens_a_session_when_there_is_none() {
    assert_eq!(calls(NO_SESSION, "alert_accept"), ["/status", "/session", "/session/NEW/alert/accept"]);
    let prompt = calls(NO_SESSION, "local_network_accept");
    assert_eq!(prompt[..3], ["/status", "/session", "/session/NEW/alert/text"]);
}

#[test]
fn a_tap_uses_the_session_there_is() {
    let has_one = r#"echo '{"sessionId":"OLD"}'"#;
    assert_eq!(calls(has_one, "tap 300 600"), ["/status", "/session/OLD/actions"]);
}

#[test]
fn a_tap_starts_web_driver_agent_when_it_does_not_answer() {
    let down = r#"grep -qx up "$CALLS" || exit 7; echo '{"value":{}}'"#;
    assert_eq!(
        calls(down, "tap 300 600"),
        ["/status", "up", "/status", "/session", "/session/NEW/actions"]
    );
}
