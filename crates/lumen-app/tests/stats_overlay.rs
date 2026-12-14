//! The stats overlay's three steps (docs/ux.md option A): off, one line, and full.

use std::time::Duration;

use lumen_app::stats::{StatsLevel, StreamStats, overlay_lines};

fn sample() -> StreamStats {
    StreamStats {
        window: Duration::from_secs(1),
        frames_received: 61,
        frames_decoded: 60,
        frames_dropped: 1,
        idr_requests: 2,
        rtt: Duration::from_millis(12),
        host_latency: Duration::from_micros(4500),
        decode_time: Duration::from_micros(2500),
        audio_lost: 3,
    }
}

const STATUS: &str = "1920x1080 HEVC (vaapi)";

#[test]
fn toggle_steps_off_one_line_full_and_back() {
    let mut level = StatsLevel::default();
    assert_eq!(level, StatsLevel::Off);
    level = level.next();
    assert_eq!(level, StatsLevel::OneLine);
    level = level.next();
    assert_eq!(level, StatsLevel::Full);
    level = level.next();
    assert_eq!(level, StatsLevel::Off);
}

#[test]
fn off_draws_nothing_once_started() {
    let s = sample();
    assert!(overlay_lines(StatsLevel::Off, Some(&s), STATUS, 20_000, true).is_empty());
    assert!(overlay_lines(StatsLevel::Off, None, STATUS, 20_000, true).is_empty());
}

#[test]
fn status_shows_before_the_stream_starts_whatever_the_level() {
    let lines = overlay_lines(StatsLevel::Off, None, "Setting up 1920x1080…", 0, false);
    assert_eq!(lines, vec!["Setting up 1920x1080…".to_string()]);
    let lines = overlay_lines(StatsLevel::Full, None, "Setting up 1920x1080…", 0, false);
    assert_eq!(lines, vec!["Setting up 1920x1080…".to_string()]);
}

#[test]
fn one_line_is_a_single_line_with_fps_ping_drops_and_decode() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::OneLine, Some(&s), STATUS, 20_000, true);
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert!(line.starts_with("60 fps · 12 ms ping · 1 dropped · 2.5 ms decode"), "{line}");
    assert!(line.ends_with(STATUS), "{line}");
    assert!(!line.contains("Mbps"), "bitrate is for the full step: {line}");
}

#[test]
fn full_adds_codec_bitrate_host_ms_and_drops() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, 20_000, true);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], s.one_line());
    assert_eq!(lines[1], "1920x1080 HEVC (vaapi) · 20.0 Mbps");
    assert_eq!(
        lines[2],
        "4.5 ms Host · 61 fps received · 1 dropped · 2 IDR asked · 3 audio lost"
    );
}

#[test]
fn full_leaves_out_an_unknown_bitrate() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, 0, true);
    assert_eq!(lines[1], STATUS);
}

#[test]
fn without_stats_yet_a_shown_overlay_has_the_status() {
    for level in [StatsLevel::OneLine, StatsLevel::Full] {
        assert_eq!(
            overlay_lines(level, None, STATUS, 20_000, true),
            vec![STATUS.to_string()]
        );
    }
}
