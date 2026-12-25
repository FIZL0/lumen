//! The stats overlay's three steps (docs/ux.md option A): off, one line, and full.

use std::time::Duration;

use lumen_app::frame_times::StageStats;
use lumen_app::stats::{StatsLevel, StreamStats, overlay_lines};

fn sample() -> StreamStats {
    StreamStats {
        window: Duration::from_secs(1),
        frames_received: 61,
        frames_decoded: 60,
        frames_dropped: 1,
        idr_requests: 2,
        idr_requests_for_loss: 2,
        rtt: Duration::from_millis(12),
        host_latency: Duration::from_micros(4500),
        decode_time: Duration::from_micros(2500),
        audio_lost: 3,
        stages: StageStats {
            median: [400, 100, 2100, 900, 3000, 500, 1200]
                .map(|us| Some(Duration::from_micros(us))),
            replaced: 4,
        },
    }
}

const STATUS: &str = "1920x1080 HEVC (vaapi)";
const STAGES: &str = "packets 0.4 · queue 0.1 · decode 2.1 · copy 0.9 · redraw 3.0 · upload 0.5 · present 1.2 ms · 4 replaced";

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
    assert!(overlay_lines(StatsLevel::Off, Some(&s), STATUS, STATUS, 20_000, true).is_empty());
    assert!(overlay_lines(StatsLevel::Off, None, STATUS, STATUS, 20_000, true).is_empty());
}

#[test]
fn status_shows_before_the_stream_starts_whatever_the_level() {
    let setting_up = "Setting up 1920x1080…";
    for level in [StatsLevel::Off, StatsLevel::OneLine, StatsLevel::Full] {
        let lines = overlay_lines(level, None, setting_up, "", 0, false);
        assert_eq!(lines, vec![setting_up.to_string()]);
    }
}

#[test]
fn one_line_is_a_single_line_with_fps_ping_drops_and_decode() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::OneLine, Some(&s), STATUS, STATUS, 20_000, true);
    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert!(
        line.starts_with("60 fps · 12 ms ping · 1 dropped · 2.5 ms decode"),
        "{line}"
    );
    assert!(line.ends_with(STATUS), "{line}");
    assert!(
        !line.contains("Mbps"),
        "bitrate is for the full step: {line}"
    );
}

#[test]
fn full_adds_codec_bitrate_and_host_ms() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, STATUS, 20_000, true);
    assert_eq!(
        lines,
        vec![
            s.one_line(),
            "1920x1080 HEVC (vaapi) · 20.0 Mbps · 4.5 ms Host".to_string(),
            "61 fps received · 2 IDR asked · 3 audio lost".to_string(),
            STAGES.to_string(),
        ]
    );
    let drops = lines.iter().filter(|l| l.contains("dropped")).count();
    assert_eq!(drops, 1, "drops show once: {lines:?}");
}

#[test]
fn full_adds_received_fps_idr_asked_and_audio_lost() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, STATUS, 20_000, true);
    assert_eq!(lines[2], "61 fps received · 2 IDR asked · 3 audio lost");
    let one = overlay_lines(StatsLevel::OneLine, Some(&s), STATUS, STATUS, 20_000, true);
    assert!(
        !one[0].contains("IDR") && !one[0].contains("audio lost"),
        "the extra line is for the full step: {one:?}"
    );
}

#[test]
fn full_adds_where_a_frames_time_goes() {
    let mut s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, STATUS, 20_000, true);
    assert_eq!(lines[3], STAGES);
    let one = overlay_lines(StatsLevel::OneLine, Some(&s), STATUS, STATUS, 20_000, true);
    assert!(
        !one[0].contains("replaced"),
        "for the full step only: {one:?}"
    );
    // Nothing shown in this window: the stages say so, not 0 ms.
    s.stages = StageStats::default();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, STATUS, 20_000, true);
    assert_eq!(
        lines[3],
        "packets – · queue – · decode – · copy – · redraw – · upload – · present – ms · 0 replaced"
    );
}

#[test]
fn full_keeps_the_codec_when_the_status_says_something_else() {
    let s = sample();
    let lines = overlay_lines(
        StatsLevel::Full,
        Some(&s),
        "Ending the Stream…",
        STATUS,
        20_000,
        true,
    );
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[1], "1920x1080 HEVC (vaapi) · 20.0 Mbps · 4.5 ms Host");
    assert_eq!(lines[4], "Ending the Stream…");
}

#[test]
fn full_leaves_out_an_unknown_bitrate() {
    let s = sample();
    let lines = overlay_lines(StatsLevel::Full, Some(&s), STATUS, STATUS, 0, true);
    assert_eq!(lines[1], "1920x1080 HEVC (vaapi) · 4.5 ms Host");
}

#[test]
fn without_stats_yet_a_shown_overlay_has_what_is_known() {
    assert_eq!(
        overlay_lines(StatsLevel::OneLine, None, STATUS, STATUS, 20_000, true),
        vec![STATUS.to_string()]
    );
    assert_eq!(
        overlay_lines(StatsLevel::Full, None, STATUS, STATUS, 20_000, true),
        vec!["1920x1080 HEVC (vaapi) · 20.0 Mbps".to_string()]
    );
}
