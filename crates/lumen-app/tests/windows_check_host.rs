//! The Fake Host that `scripts/windows-check.ps1` streams from: lumen's own config gets one paired Host that is on
//! (studio-pc) and one that never answers (sleeping-pc), then the Host runs until the script says stop.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_app::config::{ConfigStore, SavedHost};
use lumen_app::frame_rate::FrameRateChoice;
use lumen_app::lab::{Lab, LabStore, NewHost};

/// Longer than the script takes, so a script that dies does not leave the Host running.
const LIMIT: Duration = Duration::from_secs(600);

#[test]
#[ignore = "run by scripts/windows-check.ps1: it replaces lumen's own config, and runs until told to stop"]
fn fake_host_for_the_windows_check() {
    // The folder it writes `ready` to once the Host answers; the script writes `stop` there.
    let dir = PathBuf::from(std::env::var("LUMEN_CHECK_DIR").expect("LUMEN_CHECK_DIR"));
    assert!(lumen_app::install_tls_provider());
    let app_store = ConfigStore::platform().unwrap();
    assert!(
        !app_store.config_path().exists(),
        "lumen has settings on this computer already: this check would replace them"
    );
    let mut app = app_store.load().unwrap();
    app.settings.fps = FrameRateChoice::MatchScreen;
    app.upsert_host(SavedHost {
        name: "sleeping-pc".into(),
        unique_id: "00000000-0000-0000-0000-000000000002".into(),
        // TEST-NET-1: nothing answers there, so lumen looks for it as long as it looks for any Host.
        addresses: vec!["192.0.2.1:47989".into()],
        paired: true,
        mac: None,
    });
    let mut lab = Lab::open(LabStore::at(dir.join("lab")), Arc::new(|| {})).unwrap();
    let host = NewHost {
        name: "studio-pc".into(),
        online: true,
        paired: true,
        ..NewHost::default()
    };
    let id = lab.add(&host, &app_store, &mut app).unwrap();
    assert!(lab.fake(&id).is_some(), "the Fake Host runs: {:?}", lab.errors);
    std::fs::write(dir.join("ready"), "").unwrap();

    let started = Instant::now();
    while !dir.join("stop").exists() && started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(100));
    }
    let sent = lab.fake(&id).unwrap().frames_sent();
    println!("the Fake Host sent {sent} frames");
    assert!(sent > 0, "no Stream asked for a picture");
}
