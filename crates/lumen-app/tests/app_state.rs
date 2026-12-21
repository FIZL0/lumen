//! The app's state that outlives a run: the saved Host list and settings in the config dir, and how the Stream
//! resolution follows the window. Offline, no window, no Host.

use std::time::{Duration, Instant};

use lumen_app::config::{AppConfig, CodecChoice, ConfigStore, SavedHost, Settings};
use lumen_app::frame_rate::FrameRateChoice;
use lumen_app::hosts::{HostRow, join_address, merge_hosts};
use lumen_app::resolution::{
    Limits, MIN_SIDE, ResizeTracker, ResolutionChoice, SETTLE, auto_bitrate_kbps,
    restart_needs_relaunch, stream_size,
};
use lumen_app::session::{SCM_HEVC, choose_codec};
use lumen_proto::rtsp::VideoCodec;

fn host(name: &str, id: &str, address: &str, paired: bool) -> SavedHost {
    SavedHost {
        name: name.into(),
        unique_id: id.into(),
        addresses: vec![address.into()],
        paired,
        mac: None,
    }
}

// --- Host list persistence ------------------------------------------------------------------------------

#[test]
fn missing_config_gives_defaults_with_a_client_id() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let config = store.load().unwrap();
    assert!(config.hosts.is_empty());
    assert_eq!(config.settings, Settings::default());
    assert!(
        lumen_proto::UniqueId::parse(&config.client_id).is_some(),
        "a fresh config gets a client id"
    );
}

#[test]
fn hosts_and_settings_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path().join("lumen"));
    let mut config = store.load().unwrap();
    config.upsert_host(host("desk", "AAAA-1111", "192.168.1.20:47989", true));
    config.upsert_host(host("", "", "100.64.0.7:47989", false));
    config.settings.resolution = ResolutionChoice::Fixed {
        width: 2560,
        height: 1440,
    };
    config.settings.codec = CodecChoice::Hevc;
    config.settings.bitrate_kbps = 30_000;
    store.save(&config).unwrap();

    let again = ConfigStore::at(dir.path().join("lumen")).load().unwrap();
    assert_eq!(again, config);
    assert_eq!(again.client_id, config.client_id, "the client id is kept");
    assert_eq!(again.host("AAAA-1111").unwrap().name, "desk");
    // No temporary file is left behind.
    let names: Vec<_> = std::fs::read_dir(store.root())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec!["lumen.toml".to_string()]);
}

#[test]
fn config_file_is_readable_toml() {
    let mut config = AppConfig {
        client_id: "0123456789ABCDEF".into(),
        ..AppConfig::default()
    };
    config.upsert_host(host("desk", "AAAA-1111", "[fd7a::1]:47989", true));
    let text = config.to_toml();
    assert!(text.contains("resolution = \"follow-window\""), "{text}");
    assert!(text.contains("[[hosts]]"), "{text}");
    assert_eq!(AppConfig::from_toml(&text).unwrap(), config);

    // A hand-written file with only some fields fills in the rest.
    let hand = "[settings]\nresolution = \"1920x1080\"\n\n[[hosts]]\nname = \"box\"\naddresses = [\"box.lan\"]\n";
    let parsed = AppConfig::from_toml(hand).unwrap();
    assert_eq!(
        parsed.settings.resolution,
        ResolutionChoice::Fixed {
            width: 1920,
            height: 1080
        }
    );
    assert_eq!(parsed.settings.fps, FrameRateChoice::Fixed(60));
    assert_eq!(parsed.hosts[0].unique_id, "");
    assert!(!parsed.hosts[0].paired);

    assert!(AppConfig::from_toml("[settings]\nresolution = \"huge\"\n").is_err());
    assert!(AppConfig::from_toml("[settings]\nresolution = \"10x10\"\n").is_err());
}

#[test]
fn bad_config_is_an_error_not_a_reset() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lumen.toml"), "hosts = 3").unwrap();
    let err = ConfigStore::at(dir.path()).load().unwrap_err();
    assert!(err.to_string().contains("lumen.toml"), "{err}");
}

#[test]
fn upsert_merges_by_unique_id_and_address() {
    let mut config = AppConfig::default();
    // Added by hand, before it ever answered.
    let i = config.upsert_host(host("", "", "10.0.0.5:47989", false));
    // Discovery learns its id and name at the same address: same entry.
    let j = config.upsert_host(host("desk", "ID-1", "10.0.0.5:47989", false));
    assert_eq!(i, j);
    // Paired later over Tailscale: same id, new address goes after the known one.
    let k = config.upsert_host(host("desk", "ID-1", "100.64.0.9:47989", true));
    assert_eq!(i, k);
    assert_eq!(config.hosts.len(), 1);
    assert_eq!(
        config.hosts[0].addresses,
        vec!["10.0.0.5:47989", "100.64.0.9:47989"]
    );
    assert!(config.hosts[0].paired);
    // Pairing never gets forgotten by a later unpaired sighting.
    config.upsert_host(host("desk", "ID-1", "10.0.0.5:47989", false));
    assert!(config.hosts[0].paired);
    // Another Host at another address is its own entry; one with another id at a known address too.
    config.upsert_host(host("laptop", "ID-2", "10.0.0.6:47989", false));
    config.upsert_host(host("vm", "ID-3", "10.0.0.5:47989", false));
    assert_eq!(config.hosts.len(), 3);

    assert!(config.remove_host("ID-2"));
    assert!(!config.remove_host("ID-2"));
    assert_eq!(config.hosts.len(), 2);
}

#[test]
fn host_certificates_are_kept_per_host_inside_the_dir() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    store.save_host_cert("ID-1", b"cert one").unwrap();
    assert_eq!(store.load_host_cert("ID-1").unwrap(), b"cert one");
    // A Host cannot name a path outside the dir.
    let odd = store.host_cert_path("../../etc/passwd");
    assert!(
        odd.starts_with(dir.path().join("hosts")),
        "{}",
        odd.display()
    );
    assert_eq!(odd.parent().unwrap(), dir.path().join("hosts"));
    store.remove_host_cert("ID-1").unwrap();
    store.remove_host_cert("ID-1").unwrap();
    assert!(store.load_host_cert("ID-1").is_err());
}

#[test]
fn identity_is_made_once_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    // A small key keeps the debug-build test fast; the app makes a 2048-bit one on first use.
    let made = lumen_crypto::ClientIdentity::generate_with(
        &mut rand_core::OsRng,
        1024,
        "NVIDIA GameStream Client",
    )
    .unwrap();
    made.save(&store.identity_dir()).unwrap();
    let first = store.identity().unwrap();
    let second = store.identity().unwrap();
    assert_eq!(
        first.cert_der(),
        made.cert_der(),
        "the saved identity is used, not replaced"
    );
    assert_eq!(second.cert_der(), made.cert_der());
}

#[test]
fn host_list_merges_saved_and_discovered() {
    let mut config = AppConfig::default();
    config.upsert_host(host("desk", "ID-1", "10.0.0.5:47989", true));
    config.upsert_host(host("", "", "box.lan:47989", false));
    // Nothing discovered: saved Hosts show offline, in saved order.
    let rows: Vec<HostRow> = merge_hosts(&config, &[]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "desk");
    assert!(rows[0].paired && !rows[0].online);
    assert_eq!(
        rows[1].name, "box.lan:47989",
        "an unnamed Host shows its address"
    );
    assert_eq!(join_address("fd7a::1", 47989), "[fd7a::1]:47989");
}

#[test]
fn discovery_searches_saved_addresses_and_follows_the_settings() {
    use lumen_proto::discover::TailscaleSource;
    let mut config = AppConfig::default();
    config.upsert_host(host("desk", "ID-1", "10.0.0.5:47989", true));
    config.upsert_host(host("desk", "ID-1", "100.64.0.9:47989", true));
    let d = lumen_app::hosts::discover_config(&config);
    assert_eq!(d.manual, vec!["10.0.0.5:47989", "100.64.0.9:47989"]);
    assert!(d.mdns.is_some());
    assert!(matches!(d.tailscale, TailscaleSource::Auto));

    config.settings.discover_lan = false;
    config.settings.discover_tailscale = false;
    let d = lumen_app::hosts::discover_config(&config);
    assert!(d.mdns.is_none());
    assert!(matches!(d.tailscale, TailscaleSource::Off));
    assert_eq!(d.manual.len(), 2, "saved addresses are always probed");
}

// --- Resolution negotiation -----------------------------------------------------------------------------

#[test]
fn follow_window_streams_the_window_size() {
    let choice = ResolutionChoice::FollowWindow;
    assert_eq!(
        stream_size(choice, (1920, 1080), Limits::DEFAULT),
        (1920, 1080)
    );
    // Odd sides round down to even (4:2:0 needs even sides).
    assert_eq!(
        stream_size(choice, (1365, 767), Limits::DEFAULT),
        (1364, 766)
    );
    // Portrait windows ask for a portrait Stream.
    assert_eq!(
        stream_size(choice, (1080, 1920), Limits::DEFAULT),
        (1080, 1920)
    );
    // Tiny windows ask for at least the smallest size encoders take.
    assert_eq!(
        stream_size(choice, (100, 50), Limits::DEFAULT),
        (MIN_SIDE, MIN_SIDE)
    );
}

#[test]
fn big_windows_scale_down_keeping_the_shape() {
    let limits = Limits {
        max_width: 3840,
        max_height: 2160,
    };
    assert_eq!(
        stream_size(ResolutionChoice::FollowWindow, (7680, 4320), limits),
        (3840, 2160)
    );
    // Ultrawide: width-bound, height follows.
    assert_eq!(
        stream_size(ResolutionChoice::FollowWindow, (7680, 2160), limits),
        (3840, 1080)
    );
}

#[test]
fn fixed_resolution_ignores_the_window() {
    let choice = ResolutionChoice::Fixed {
        width: 1920,
        height: 1080,
    };
    assert_eq!(
        stream_size(choice, (800, 600), Limits::DEFAULT),
        (1920, 1080)
    );
    let mut tracker = ResizeTracker::new(choice, Limits::DEFAULT);
    let t0 = Instant::now();
    tracker.stream_started(tracker.initial((800, 600)));
    tracker.window_resized((1000, 700), t0);
    assert_eq!(tracker.deadline(), None);
    assert_eq!(tracker.poll(t0 + SETTLE * 2), None);
}

#[test]
fn resize_asks_once_the_window_settles() {
    let mut tracker = ResizeTracker::new(ResolutionChoice::FollowWindow, Limits::DEFAULT);
    let t0 = Instant::now();
    let start = tracker.initial((1280, 800));
    assert_eq!(start, (1280, 800));
    tracker.stream_started(start);

    // A drag: many sizes in a row. Nothing is asked while it goes on.
    for (i, w) in (1300..1400).step_by(10).enumerate() {
        let at = t0 + Duration::from_millis(16 * i as u64);
        tracker.window_resized((w, 800), at);
        assert_eq!(tracker.poll(at), None);
    }
    let last = t0 + Duration::from_millis(16 * 9);
    assert_eq!(tracker.deadline(), Some(last + SETTLE));
    assert_eq!(tracker.poll(last + SETTLE - Duration::from_millis(1)), None);
    // Settled: ask for the last size, once.
    assert_eq!(tracker.poll(last + SETTLE), Some((1390, 800)));
    assert_eq!(tracker.poll(last + SETTLE * 2), None);
    tracker.stream_started((1390, 800));
    assert_eq!(tracker.current(), Some((1390, 800)));
}

#[test]
fn resize_back_to_the_stream_size_asks_nothing() {
    let mut tracker = ResizeTracker::new(ResolutionChoice::FollowWindow, Limits::DEFAULT);
    let t0 = Instant::now();
    tracker.stream_started((1280, 800));
    tracker.window_resized((1600, 900), t0);
    tracker.window_resized((1280, 800), t0 + Duration::from_millis(100));
    assert_eq!(tracker.deadline(), None);
    assert_eq!(tracker.poll(t0 + SETTLE * 2), None);
    // A one-pixel change that rounds to the same even size asks nothing either.
    tracker.window_resized((1281, 801), t0 + Duration::from_millis(200));
    assert_eq!(tracker.poll(t0 + SETTLE * 3), None);
}

#[test]
fn fullscreen_and_minimise() {
    let mut tracker = ResizeTracker::new(ResolutionChoice::FollowWindow, Limits::DEFAULT)
        .with_settle(Duration::ZERO);
    let t0 = Instant::now();
    tracker.stream_started((1280, 800));
    // Minimised windows report 0x0: keep the Stream as it is.
    tracker.window_resized((0, 0), t0);
    assert_eq!(tracker.poll(t0), None);
    // Fullscreen on a 4K display: ask for 4K.
    tracker.window_resized((3840, 2160), t0);
    assert_eq!(tracker.poll(t0), Some((3840, 2160)));
}

#[test]
fn resize_relaunches_only_for_apollo_virtual_displays() {
    use lumen_proto::http::HostKind;
    // Apollo sizes its virtual display at app start: a new size needs a new launch.
    assert!(restart_needs_relaunch(HostKind::Apollo, true));
    // Sunshine, and Apollo on its physical display, take the new mode on /resume.
    assert!(!restart_needs_relaunch(HostKind::Apollo, false));
    assert!(!restart_needs_relaunch(HostKind::Sunshine, true));
}

#[test]
fn auto_bitrate_follows_pixels_per_second() {
    assert_eq!(auto_bitrate_kbps(1920, 1080, 60), 20_000);
    assert_eq!(auto_bitrate_kbps(3840, 2160, 60), 80_000);
    assert_eq!(auto_bitrate_kbps(1280, 720, 30), 4_444);
    assert_eq!(auto_bitrate_kbps(256, 256, 30), 2_000, "floor");
    assert_eq!(auto_bitrate_kbps(7680, 4320, 120), 150_000, "ceiling");
}

#[test]
fn codec_auto_prefers_hevc_when_offered() {
    assert_eq!(choose_codec(CodecChoice::Auto, 0x1), VideoCodec::H264);
    assert_eq!(
        choose_codec(CodecChoice::Auto, 0x1 | SCM_HEVC),
        VideoCodec::Hevc
    );
    assert_eq!(choose_codec(CodecChoice::H264, SCM_HEVC), VideoCodec::H264);
    assert_eq!(choose_codec(CodecChoice::Av1, 0), VideoCodec::Av1);
}
