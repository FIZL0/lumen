//! The stats overlay's three steps (docs/ux.md option A): off, one line, full; and the text of each.

use std::time::Duration;

use lumen_app::stats::{StatsView, StreamInfo, StreamStats};

fn sample() -> StreamStats {
    StreamStats {
        window: Duration::from_secs(1),
        frames_received: 60,
        frames_decoded: 57,
        frames_dropped: 3,
        idr_requests: 1,
        rtt: Duration::from_millis(12),
        host_latency: Duration::from_micros(4_500),
        decode_time: Duration::from_micros(2_300),
        audio_lost: 0,
    }
}

fn info() -> StreamInfo {
    StreamInfo {
        codec: "HEVC".into(),
        bitrate_kbps: 20_000,
    }
}

#[test]
fn steps_cycle_off_one_line_full_off() {
    assert_eq!(StatsView::default(), StatsView::Off);
    let mut view = StatsView::default();
    let mut seen = Vec::new();
    for _ in 0..6 {
        view = view.next();
        seen.push(view);
    }
    assert_eq!(
        seen,
        [
            StatsView::OneLine,
            StatsView::Full,
            StatsView::Off,
            StatsView::OneLine,
            StatsView::Full,
            StatsView::Off,
        ]
    );
}

#[test]
fn off_has_no_text() {
    assert_eq!(StatsView::Off.text(&sample(), &info()), None);
}

#[test]
fn one_line_text() {
    assert_eq!(
        StatsView::OneLine.text(&sample(), &info()).unwrap(),
        "57 fps · 12 ms ping · 5.0% loss · 2.3 ms decode"
    );
}

#[test]
fn full_text() {
    assert_eq!(
        StatsView::Full.text(&sample(), &info()).unwrap(),
        "57 fps · 12 ms ping · 5.0% loss · 2.3 ms decode\n\
         HEVC · 20.0 Mbps · 4.5 ms Host · 3 dropped"
    );
}

#[test]
fn loss_with_no_frames_is_zero() {
    let quiet = StreamStats::default();
    assert_eq!(quiet.loss_percent(), 0.0);
    assert_eq!(
        quiet.one_line(),
        "0 fps · 0 ms ping · 0.0% loss · 0.0 ms decode"
    );
}
