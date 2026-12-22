//! Windows: embeds lumen's app icon (`assets/icon/lumen.ico`) in `lumen.exe`, so Explorer, the Start menu and
//! shortcuts show it. Every other target builds nothing here. The window's own icon is set at run time
//! (`src/shell/window_icon.rs`).

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let ico = manifest.join("../../assets/icon/lumen.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    // The resource script names the icon by its full path; forward slashes, as a backslash escapes in an .rc string.
    let ico = ico
        .canonicalize()
        .expect("assets/icon/lumen.ico is committed");
    let ico = ico
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let rc = out.join("lumen.rc");
    // ID 1 is the icon Windows takes for the exe.
    fs::write(&rc, format!("1 ICON \"{ico}\"\n")).expect("write lumen.rc");
    // Only the `lumen` binary gets the icon, not the library builds (rlib, cdylib, staticlib).
    // A missing resource compiler (rc.exe, or MinGW's windres) fails the build rather than ship an exe without it.
    embed_resource::compile_for(&rc, ["lumen"], embed_resource::NONE)
        .manifest_required()
        .unwrap_or_else(|e| panic!("lumen.exe's icon: {e}"));
}
