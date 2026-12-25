//! B29: the reason lumen gives when it starts a Stream again after the Host stopped answering. A Host that
//! restarts (or a link that breaks) while lumen keeps running gets a Host-side reason, never "this computer was
//! too busy"; only a Host that went quiet right after lumen itself did not run for long is blamed on this computer.

use std::time::{Duration, Instant};

use lumen_app::session::{dropped_while_busy, lost_stream_message};
use lumen_app::stats::StatusNotice;
use lumen_proto::link_watch::{LinkState, LinkWatch};

const MS: Duration = Duration::from_millis(1);

/// One poll at `now`, hearing from the Host when `hears` says so.
fn poll(watch: &mut LinkWatch, now: Instant, hears: bool) -> LinkState {
    let state = watch.poll(now);
    watch.heard(hears, now);
    state
}

/// The Host talks for 2 s, then restarts and says nothing. lumen keeps running, but like a phone's control thread
/// it comes round late now and then: a `slow` gap after every `fast` of millisecond polls. Returns the `stalled`
/// the lost Stream is reported with.
fn host_restarts_while_lumen_runs(slow: Duration, fast: Duration) -> Duration {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        assert_eq!(poll(&mut watch, now, true), LinkState::Fine);
    }
    let gone = now;
    while now - gone < Duration::from_secs(30) {
        now += slow;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            return stalled;
        }
        let end = now + fast;
        while now < end {
            now += MS;
            if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
                return stalled;
            }
        }
    }
    panic!("the Host that restarted was never reported");
}

fn assert_host_side(stalled: Duration) {
    assert!(
        !dropped_while_busy(stalled),
        "a Host that restarted while lumen ran is blamed on this computer (stalled {stalled:?})"
    );
    let why = lost_stream_message(stalled);
    assert!(!why.contains("busy"), "{why}");
    assert!(why.contains("restarted"), "{why}");
    let notice = StatusNotice::restart(stalled);
    assert!(!notice.text().contains("busy"), "{}", notice.text());
    assert!(
        notice.text().contains("Host stopped answering"),
        "{}",
        notice.text()
    );
}

/// The late polls add up to over 3 s (60 ms late after every 40 ms of running, for 5 s), then lumen polls on time
/// while the Host stays silent: lumen ran for much of that time, so the Host went away by itself.
#[test]
fn late_polls_then_a_silent_host_is_host_side() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        assert_eq!(poll(&mut watch, now, true), LinkState::Fine);
    }
    let gone = now;
    while now - gone < Duration::from_secs(5) {
        now += Duration::from_millis(60);
        assert_eq!(poll(&mut watch, now, false), LinkState::Fine);
        for _ in 0..40 {
            now += MS;
            assert_eq!(poll(&mut watch, now, false), LinkState::Fine);
        }
    }
    let stalled = loop {
        now += MS;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            break stalled;
        }
    };
    assert_host_side(stalled);
}

/// What B18 is for still holds: lumen not running for 6 s, then a Host that stays quiet, is this computer's.
#[test]
fn a_host_that_goes_quiet_after_a_long_stall_is_this_computers() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        poll(&mut watch, now, true);
    }
    now += Duration::from_secs(6);
    poll(&mut watch, now, false);
    let stalled = loop {
        now += MS;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            break stalled;
        }
    };
    assert!(dropped_while_busy(stalled), "{stalled:?}");
    assert!(lost_stream_message(stalled).contains("too busy"));
    assert!(StatusNotice::restart(stalled).text().contains("too busy"));
}

#[test]
fn a_host_restart_while_lumen_polls_steadily_is_host_side() {
    assert_host_side(host_restarts_while_lumen_runs(
        MS,
        Duration::from_millis(10),
    ));
}

/// What T56 saw on the iPhone: the Host restarted, lumen polled on with some late polls (60 ms here, half the
/// time), and the late polls added up to over 3 s before the Host had been silent for 4 s of lumen's running time.
#[test]
fn a_host_restart_with_late_polls_is_host_side() {
    assert_host_side(host_restarts_while_lumen_runs(
        Duration::from_millis(60),
        Duration::from_millis(60),
    ));
}

// B46: a Host stopped the ordinary way (SIGTERM, as a service restart does) says goodbye with the same message as
// a Host whose app was ended. lumen reconnects after the first only.

use std::cell::Cell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lumen_app::host_stop::{BACK_WITHIN, HostStop, STOPS_WITHIN, end, host_answers, watch};
use lumen_app::session::{AfterStream, MAX_RESTARTS, SessionEvent, StreamRestarts};
use lumen_proto::http::{HostClient, UniqueId};

/// What lumen says of both ends when it does not reconnect.
const GRACEFUL: &str = "the Host ended the Stream: Graceful";

/// Watches a Host that is up except from `down` to `back` (counted from its goodbye). Returns what became of it,
/// how long that took, and how often the window was told that the Host stopped.
async fn host_away(down: Duration, back: Duration) -> (HostStop, Duration, u32) {
    let start = tokio::time::Instant::now();
    let told = Cell::new(0);
    let stop = watch(
        || {
            let at = start.elapsed();
            async move { at < down || at >= back }
        },
        || told.set(told.get() + 1),
    )
    .await;
    (stop, start.elapsed(), told.get())
}

fn window_answer(stop: HostStop) -> Option<AfterStream> {
    StreamRestarts::new().after(&stop.event(GRACEFUL.into()), Instant::now())
}

#[tokio::test(start_paused = true)]
async fn an_ordinary_host_restart_reconnects() {
    for (down, back) in [(0, 1000), (100, 1000), (0, 6000), (300, 25_000)] {
        let (down, back) = (Duration::from_millis(down), Duration::from_millis(back));
        let (stop, after, told) = host_away(down, back).await;
        assert_eq!(stop, HostStop::Back, "down {down:?}, back {back:?}");
        assert!(
            after < back + Duration::from_secs(1),
            "noticed late: {after:?}"
        );
        assert_eq!(told, 1, "the window shows its Reconnect notice once");
        assert_eq!(window_answer(stop), Some(AfterStream::Restart));
    }
}

#[tokio::test(start_paused = true)]
async fn an_app_ended_on_the_host_ends_the_stream() {
    let never = Duration::from_secs(3600);
    let (stop, after, told) = host_away(never, never).await;
    assert_eq!(stop, HostStop::AppEnded);
    assert!(
        after <= STOPS_WITHIN + Duration::from_millis(200),
        "{after:?}"
    );
    assert_eq!(told, 0);
    assert!(matches!(
        window_answer(stop),
        Some(AfterStream::End(Some(_)))
    ));
}

/// One lost request is not a stopped Host: a reconnect would start the app the person just ended there.
#[tokio::test(start_paused = true)]
async fn one_lost_answer_is_not_a_host_stop() {
    let (stop, _, told) = host_away(Duration::from_millis(250), Duration::from_millis(350)).await;
    assert_eq!((stop, told), (HostStop::AppEnded, 0));
}

#[tokio::test(start_paused = true)]
async fn a_host_gone_for_good_ends_the_stream() {
    let (stop, after, _) = host_away(Duration::ZERO, Duration::from_secs(3600)).await;
    assert_eq!(stop, HostStop::Gone);
    assert!(after < BACK_WITHIN + Duration::from_secs(1), "{after:?}");
    assert!(matches!(
        window_answer(stop),
        Some(AfterStream::End(Some(_)))
    ));
}

/// The person ends the Stream while lumen waits for a Host that would come back 5 s later: no reconnect.
#[tokio::test(start_paused = true)]
async fn a_user_quit_while_the_host_is_away_does_not_reconnect() {
    let start = tokio::time::Instant::now();
    let watch = watch(
        || {
            let up = start.elapsed() >= Duration::from_secs(5);
            async move { up }
        },
        || {},
    );
    let quit = tokio::time::sleep(Duration::from_secs(2));
    let event = end(watch, quit, GRACEFUL.into()).await;
    assert_eq!(event, SessionEvent::Ended(Ok(())));
    assert_eq!(start.elapsed(), Duration::from_secs(2));
    assert_eq!(
        StreamRestarts::new().after(&event, Instant::now()),
        Some(AfterStream::End(None))
    );
}

#[test]
fn a_host_that_keeps_restarting_is_not_followed_for_ever() {
    let mut restarts = StreamRestarts::new();
    let now = Instant::now();
    for _ in 0..MAX_RESTARTS {
        assert_eq!(
            restarts.after(&HostStop::Back.event(GRACEFUL.into()), now),
            Some(AfterStream::Restart)
        );
    }
    assert!(matches!(
        restarts.after(&HostStop::Back.event(GRACEFUL.into()), now),
        Some(AfterStream::End(Some(_)))
    ));
}

/// The question itself, over a socket: a listening Host answers, one with its port closed does not.
#[tokio::test(flavor = "multi_thread")]
async fn a_host_with_its_port_closed_does_not_answer() {
    assert!(lumen_app::install_tls_provider());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let closing = Arc::new(AtomicBool::new(false));
    let host = std::thread::spawn({
        let closing = closing.clone();
        move || {
            for stream in listener.incoming() {
                if closing.load(Ordering::Relaxed) {
                    return;
                }
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let xml =
                    include_str!("../../lumen-proto/tests/fixtures/sunshine-serverinfo-http.xml");
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    xml.len()
                );
                stream.write_all((head + xml).as_bytes()).unwrap();
            }
        }
    });
    let client = HostClient::new("127.0.0.1", port, UniqueId::random()).unwrap();
    assert!(host_answers(&client).await);
    closing.store(true, Ordering::Relaxed);
    drop(std::net::TcpStream::connect(("127.0.0.1", port)));
    host.join().unwrap();
    assert!(!host_answers(&client).await);
}
