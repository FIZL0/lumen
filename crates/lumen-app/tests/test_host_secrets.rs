//! The Test host's `pin.sh` gives jq the PIN through its environment and curl the request on its stdin, not as
//! arguments, where the process list shows them (B149).
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const PIN: &str = "4821";

/// Runs a copy of `scripts/test-host/pin.sh` beside a made-up `state/`, with jq and curl replaced by stand-ins that
/// write down their arguments. Gives what they wrote, one line a call.
fn calls(args: &[&str]) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/test-host/pin.sh");
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    std::fs::create_dir(at("state")).unwrap();
    // The script reads `state/` beside itself, so a copy never touches the real Test host's.
    std::fs::copy(script, at("pin.sh")).unwrap();
    std::fs::write(
        at("state/credentials.env"),
        "TEST_HOST_USER=made-up-user\nTEST_HOST_PASS=made-up-password\n",
    )
    .unwrap();
    std::fs::write(
        at("state/host.env"),
        "TEST_HOST_ADDR=127.0.0.1\nTEST_HOST_PORT=1\n",
    )
    .unwrap();
    for (name, body) in [
        // Finds one waiting request, 7. Asked to build the request (`-nc`), it answers with the PIN, as the real one
        // does, so a script that then puts that answer on curl's command line is caught too.
        (
            "jq",
            r#"has=
[ "$TEST_HOST_PIN" = "$SECRET_PIN" ] && has=" pin"
echo "jq env:[$has ]" $* >>"$CALLS"
case "$*" in
  -nc*) echo "{\"pin\":\"$SECRET_PIN\"}" ;;
  *.pairings*) echo 7 ;;
esac"#,
        ),
        (
            "curl",
            r#"echo "curl" $* >>"$CALLS"
case "$*" in *@-*) if grep -q "$SECRET_PIN"; then echo "curl got the pin on stdin" >>"$CALLS"; fi ;; esac"#,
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
    let out = Command::new("bash")
        .arg(at("pin.sh"))
        .args(args)
        .env("PATH", path)
        .env("TEST_HOST_PIN_WAIT", "0")
        .env("SECRET_PIN", PIN)
        .env("CALLS", at("calls"))
        .env_remove("TEST_HOST_PIN")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    std::fs::read_to_string(at("calls")).unwrap()
}

#[test]
fn pin_sh_keeps_the_pin_off_every_command_line() {
    for args in [&[PIN][..], &[PIN, "some-client"]] {
        let calls = calls(args);
        assert!(
            !calls.contains(PIN),
            "the PIN is on a command line:\n{calls}"
        );
        assert!(calls.contains("jq env:[ pin ] -nc"), "{calls}");
        assert!(calls.contains("--arg id 7"), "{calls}");
        assert!(calls.contains("curl got the pin on stdin"), "{calls}");
        assert!(calls.contains("/api/pin"), "{calls}");
    }
}
