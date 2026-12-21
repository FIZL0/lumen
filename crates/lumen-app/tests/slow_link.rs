//! A link that carries less than the Stream's bitrate loses every IDR frame, and the picture stands still (B72). The
//! Stream is then set up again at a lower bitrate; a still desktop or a short loss changes nothing.

use std::time::Duration;

use lumen_app::slow_link::{LEAST_KBPS, SLOW_WINDOWS, SlowLink};
use lumen_app::stats::{StatsCounter, StreamStats};

fn window(frames_decoded: u32, lost: u32) -> StreamStats {
    StreamStats {
        window: Duration::from_secs(1),
        frames_decoded,
        idr_requests: lost,
        idr_requests_for_loss: lost,
        ..StreamStats::default()
    }
}

#[test]
fn a_picture_that_stands_still_on_a_slow_link_halves_the_bitrate() {
    let mut link = SlowLink::default();
    assert_eq!(link.bitrate(23_400), 23_400);
    for _ in 1..SLOW_WINDOWS {
        assert!(!link.window(&window(0, 2), 23_400));
    }
    assert!(link.window(&window(4, 1), 23_400));
    assert_eq!(link.bitrate(23_400), 11_700);
    // Still too much, after the restart: halved again, but only after as long a wait.
    for _ in 1..SLOW_WINDOWS {
        assert!(!link.window(&window(0, 2), 11_700));
    }
    assert!(link.window(&window(0, 2), 11_700));
    assert_eq!(link.bitrate(23_400), 5_850);
    assert_eq!(link.bitrate(3_000), 3_000, "never above the setting");
}

#[test]
fn a_still_desktop_and_a_short_loss_leave_the_bitrate_alone() {
    let mut link = SlowLink::default();
    for _ in 0..20 {
        assert!(!link.window(&window(1, 0), 20_000), "nothing is lost");
    }
    for _ in 0..20 {
        assert!(!link.window(&window(0, 2), 20_000));
        assert!(!link.window(&window(0, 2), 20_000));
        assert!(
            !link.window(&window(35, 1), 20_000),
            "the picture came back"
        );
    }
    assert_eq!(link.bitrate(20_000), 20_000);
}

#[test]
fn a_decoder_that_fails_is_not_taken_for_a_slow_link() {
    let mut counter = StatsCounter::default();
    let mut link = SlowLink::default();
    for _ in 0..20 {
        counter.idr_requested();
        let stats = counter.take(Duration::from_secs(1), Duration::ZERO);
        assert!(!link.window(&stats, 20_000));
    }
    for _ in 0..SLOW_WINDOWS {
        assert_eq!(link.bitrate(20_000), 20_000);
        counter.idr_requested_for_loss();
        link.window(
            &counter.take(Duration::from_secs(1), Duration::ZERO),
            20_000,
        );
    }
    assert_eq!(link.bitrate(20_000), 10_000);
}

#[test]
fn the_bitrate_stops_at_the_least() {
    let mut link = SlowLink::default();
    let mut kbps = 5_000;
    for _ in 0..40 {
        if link.window(&window(0, 2), kbps) {
            kbps = link.bitrate(kbps);
        }
    }
    assert_eq!(
        kbps, LEAST_KBPS,
        "and the Stream is not started again for ever"
    );
}
