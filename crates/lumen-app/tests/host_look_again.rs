//! B45, B95, B121: a Host lost during a Stream, gone after the person ended it, or found off by a connect, and back
//! again shows online in the Host list with no press of Look again, on desktop as on a phone.
//!
//! Offline: a mock Host on 127.0.0.1 answers `serverinfo`, stops and starts again on the same port. The looks for
//! Hosts are real ones, without mDNS and Tailscale so they reach nothing else; the wait between them is not slept.

use std::time::{Duration, Instant};

use lumen_app::config::{AppConfig, SavedHost};
use lumen_app::hosts::{HostRow, discover_config, merge_hosts};
use lumen_app::session::{SessionEvent, StreamRestarts};
use lumen_app::shell::look_again::{LOOK_AGAIN_AFTER, LookAgain, Next};
use lumen_proto::discover::{Source, TailscaleSource, discover};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const ID: &str = "ID-STUDIO";

struct MockHost {
    port: u16,
    task: JoinHandle<()>,
}

impl MockHost {
    /// `port` 0 for any free one.
    async fn start(port: u16) -> MockHost {
        lumen_app::install_tls_provider();
        let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let task = tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    if stream.read_buf(&mut request).await.unwrap_or(0) == 0 {
                        break;
                    }
                }
                let xml = format!(
                    "<root status_code=\"200\"><hostname>studio</hostname>\
                     <appversion>7.1.431.-1</appversion><uniqueid>{ID}</uniqueid></root>"
                );
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{xml}",
                    xml.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        MockHost { port, task }
    }

    /// Stops it: its port refuses from here.
    async fn stop(self) -> u16 {
        self.task.abort();
        let _ = self.task.await;
        self.port
    }
}

/// A config in which the Host on `port` is paired and can be woken.
fn paired_with(port: u16) -> AppConfig {
    let mut config = AppConfig::default();
    config.upsert_host(SavedHost {
        name: "studio".into(),
        unique_id: ID.into(),
        addresses: vec![format!("127.0.0.1:{port}")],
        paired: true,
        mac: Some("02:00:00:00:00:01".into()),
    });
    config
}

/// One look for Hosts on the Host list, and what follows it.
async fn look(config: &AppConfig, look_again: &mut LookAgain) -> (HostRow, Next) {
    let mut search = discover_config(config);
    search.mdns = None;
    search.tailscale = TailscaleSource::Off;
    let found = discover(&search).await;
    let nearby = found
        .iter()
        .any(|h| h.addresses.iter().any(|a| a.source == Source::Mdns));
    look_again.on_found(&found);
    let next = look_again.on_look_ended(true, nearby);
    (merge_hosts(config, &found).remove(0), next)
}

/// Desktop: no looks of its own after launch.
fn desktop() -> LookAgain {
    LookAgain::new(false)
}

/// The Stream's end: the same two calls the window makes, which decide what follows.
fn stream_ends(look_again: &mut LookAgain, end: Result<(), String>) {
    let after = StreamRestarts::new()
        .after(&SessionEvent::Ended(end), Instant::now())
        .expect("the Stream ended");
    look_again.on_stream_end(ID, &after);
}

#[tokio::test]
async fn a_host_lost_during_a_stream_and_back_again_shows_online_by_itself() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    let mut look_again = desktop();
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online);
    assert_eq!(next, Next::Stop);

    let port = host.stop().await;
    stream_ends(&mut look_again, Err("could not reach the Host".into()));
    // Off for longer than the looks iOS makes after launch.
    for _ in 0..10 {
        let (row, next) = look(&config, &mut look_again).await;
        assert!(row.offers_wake(), "the Host is off");
        assert_eq!(next, Next::Later, "lumen stopped looking for the lost Host");
        assert_eq!(look_again.on_wait_ended(true, false), Next::Now);
    }

    let _host = MockHost::start(port).await;
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online, "the Host is back and its row says Offline");
    assert!(!row.offers_wake(), "a click would send Wake");
    assert_eq!(next, Next::Stop, "nothing is left to look for");
    assert_eq!(LOOK_AGAIN_AFTER, Duration::from_secs(5));
}

/// B95: Sunshine hung on a Stream the person ended, dumped core and was back half a minute later.
#[tokio::test]
async fn a_host_gone_after_the_person_ended_the_stream_shows_online_by_itself_once_back() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    let mut look_again = desktop();
    let port = host.stop().await;
    stream_ends(&mut look_again, Ok(()));
    for _ in 0..10 {
        let (row, next) = look(&config, &mut look_again).await;
        assert!(!row.online, "the Host is off");
        assert_eq!(next, Next::Later, "lumen stopped looking for the Host");
        assert_eq!(look_again.on_wait_ended(true, false), Next::Now);
    }

    let _host = MockHost::start(port).await;
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online, "the Host is back and its row says Offline");
    assert_eq!(next, Next::Stop, "nothing is left to look for");
}

/// T161: the Host was off when lumen opened, so no Stream was lost, and the person pressed Wake.
#[tokio::test]
async fn a_woken_host_shows_online_by_itself_once_started() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    let port = host.stop().await;
    let mut look_again = desktop();
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.offers_wake(), "the Host is off");
    assert_eq!(next, Next::Stop);

    assert_eq!(look_again.on_wake_sent(&row.unique_id), Next::Later);
    for _ in 0..10 {
        assert_eq!(look_again.on_wait_ended(true, false), Next::Now);
        let (row, next) = look(&config, &mut look_again).await;
        assert!(row.offers_wake(), "the Host still starts");
        assert_eq!(next, Next::Later, "lumen stopped looking for the Host");
    }

    let _host = MockHost::start(port).await;
    assert_eq!(look_again.on_wait_ended(true, false), Next::Now);
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online, "the Host started and its row says Offline");
    assert_eq!(next, Next::Stop, "nothing is left to look for");
}

/// B121: the Host went off while its row said online, and the person connected to it.
#[tokio::test]
async fn a_host_a_connect_could_not_reach_shows_offline_and_online_again_by_itself() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    let mut look_again = desktop();
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online);
    assert_eq!(next, Next::Stop);

    let port = host.stop().await;
    assert_eq!(look_again.on_connect_failed(&row.unique_id, false), Next::Now);
    for _ in 0..10 {
        let (row, next) = look(&config, &mut look_again).await;
        assert!(row.offers_wake(), "the Host is off");
        assert_eq!(next, Next::Later, "lumen stopped looking for the Host");
        assert_eq!(look_again.on_wait_ended(true, false), Next::Now);
    }

    let _host = MockHost::start(port).await;
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online, "the Host is back and its row says Offline");
    assert_eq!(next, Next::Stop, "nothing is left to look for");
}

/// B121: a look that asked the Host before it went off ends after the connect failed. Its answer is old.
#[tokio::test]
async fn an_old_answer_does_not_end_the_looks_after_a_failed_connect() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    let mut look_again = desktop();
    assert_eq!(look_again.on_connect_failed(ID, true), Next::Stop, "a look runs already");
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.online, "the old answer");
    assert_eq!(next, Next::Now);

    host.stop().await;
    let (row, next) = look(&config, &mut look_again).await;
    assert!(row.offers_wake(), "the Host is off");
    assert_eq!(next, Next::Later, "lumen stopped looking for the Host");
}

#[tokio::test]
async fn a_host_that_answers_the_first_look_after_a_stream_gets_no_more_looks() {
    let host = MockHost::start(0).await;
    let config = paired_with(host.port);
    for end in [Ok(()), Err("the video stopped".into())] {
        let mut look_again = desktop();
        stream_ends(&mut look_again, end);
        let (row, next) = look(&config, &mut look_again).await;
        assert!(row.online);
        assert_eq!(next, Next::Stop, "a Host that answered is looked for again");
    }
}
