//! A link that carries less than the Stream's bitrate loses every IDR frame, and the picture stands still (B72). The
//! Stream is then set up again at a lower bitrate; a still desktop, a short loss or a gap in the link (B133) changes
//! nothing.

use std::time::Duration;

use lumen_app::slow_link::{LEAST_KBPS, SLOW_WINDOWS, SLOW_WINDOWS_AFTER_GAP, SlowLink};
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

/// A window in which nothing lumen sent got to the Host for a second or more.
fn gap(frames_decoded: u32, lost: u32) -> StreamStats {
    StreamStats {
        link_gap: true,
        ..window(frames_decoded, lost)
    }
}

/// A Wi-Fi roam: nothing comes for a while, then video comes again but the IDR requests are held for up to 5 s.
#[test]
fn gaps_of_a_few_seconds_leave_the_bitrate_alone() {
    let mut link = SlowLink::default();
    for _ in 0..4 {
        for stats in [window(60, 0), gap(0, 0), gap(0, 1)] {
            assert!(!link.window(&stats, 20_000));
        }
        for second in 1..=5 {
            assert!(!link.window(&window(0, 2), 20_000), "{second} s after");
        }
    }
    // Video goes on arriving while the Host's answers stop: the gap is only known once the picture stands still.
    assert!(!link.window(&window(60, 0), 20_000));
    for stats in [window(0, 2), gap(0, 2), gap(0, 2), window(0, 2)] {
        assert!(!link.window(&stats, 20_000));
    }
    assert_eq!(link.bitrate(20_000), 20_000);
}

#[test]
fn a_link_still_too_slow_long_after_a_gap_halves_the_bitrate() {
    let mut link = SlowLink::default();
    // With gap after gap too: the wait does not start again.
    for _ in 1..SLOW_WINDOWS_AFTER_GAP {
        assert!(!link.window(&gap(0, 2), 20_000));
    }
    assert!(link.window(&gap(0, 2), 20_000));
    assert_eq!(link.bitrate(20_000), 10_000);
}

#[test]
fn a_gap_the_picture_came_back_from_does_not_hide_a_slow_link() {
    let mut link = SlowLink::default();
    for stats in [gap(0, 0), window(0, 2), window(40, 1)] {
        assert!(!link.window(&stats, 20_000));
    }
    for _ in 1..SLOW_WINDOWS {
        assert!(!link.window(&window(0, 2), 20_000));
    }
    assert!(link.window(&window(0, 2), 20_000));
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
