//! A release `lumen.exe` is a windowed program whose commands still print in a terminal (B90).
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

#[test]
#[ignore = "cross-builds a release lumen.exe and runs it under Wine: minutes, and needs MinGW-w64 and Wine"]
fn objdump_subsystem_gui() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = Command::new("scripts/windows-console-check.sh")
        .current_dir(root)
        .status()
        .unwrap();
    assert!(run.success());
}
