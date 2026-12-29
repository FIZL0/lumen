//! The Apollo test host's scripts give jq the login and the PIN through its environment, not as arguments,
//! where the process list shows them (B126).
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const USER: &str = "made-up-user";
const PASS: &str = "made-up-password";
const PIN: &str = "4821";

/// Runs `scripts/apollo-host/<script>` with a made-up login, and jq and curl replaced by stand-ins that write down
/// their arguments. Gives what they wrote: one line a call, jq's with the names of the secrets in its environment.
fn calls(script: &str, args: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    std::fs::write(
        at("credentials.env"),
        format!("APOLLO_USER={USER}\nAPOLLO_PASS={PASS}\n"),
    )
    .unwrap();
    std::fs::write(
        at("host.env"),
        "APOLLO_HOST_ADDR=127.0.0.1\nAPOLLO_HOST_PORT=1\n",
    )
    .unwrap();
    // jq answers `[]` to everything, which both scripts take for an answer from Apollo.
    let jq = format!(
        r#"[ "$APOLLO_PASS" = {PASS} ] && has="$has login"
[ "$APOLLO_PIN" = {PIN} ] && has="$has pin"
echo "jq env:[$has ]" $* >>"$CALLS"
echo '[]'"#
    );
    for (name, body) in [
        ("jq", jq.as_str()),
        // Like the real curl, it reads what jq sends it: else jq can die of a closed pipe, and the script gives up.
        (
            "curl",
            r#"echo "curl" $* >>"$CALLS"
case "$*" in *@-*) cat >/dev/null ;; esac"#,
        ),
    ] {
        std::fs::write(at(name), format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(at(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    Command::new("bash")
        .arg(root.join("scripts/apollo-host").join(script))
        .args(args)
        .env("PATH", path)
        .env("APOLLO_HOST_STATE", dir.path())
        .env("APOLLO_PIN_WAIT", "0")
        .env("CALLS", at("calls"))
        .env_remove("has")
        .output()
        .unwrap();
    std::fs::read_to_string(at("calls")).unwrap()
}

/// No call has a secret among its arguments.
fn assert_hidden(calls: &str) {
    for secret in [USER, PASS, PIN] {
        assert!(
            !calls.contains(secret),
            "{secret} is on a command line:\n{calls}"
        );
    }
}

#[test]
fn pin_sh_keeps_the_login_and_the_pin_off_jqs_command_line() {
    let calls = calls("pin.sh", &[PIN, "some-client"]);
    assert_hidden(&calls);
    assert!(calls.contains("jq env:[ login ]"), "{calls}");
    assert!(calls.contains("jq env:[ pin ]"), "{calls}");
    assert!(calls.contains("/api/pin"), "{calls}");
}

#[test]
fn unpair_sh_keeps_the_login_off_jqs_command_line() {
    let calls = calls("unpair.sh", &["some-client"]);
    assert_hidden(&calls);
    assert!(calls.contains("jq env:[ login ]"), "{calls}");
    assert!(calls.contains("/api/login"), "{calls}");
}
