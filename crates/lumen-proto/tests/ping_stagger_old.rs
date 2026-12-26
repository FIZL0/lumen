//! The first video ping and the first audio ping must not reach the Host together.
//!
//! Apollo 0.4.6 receives video and audio pings into one shared peer address. When both first pings arrive at
//! once, it records one socket's port for both streams, and the Stream gets only video or only audio for its
//! whole length. Apollo reads only the first ping of each stream for the peer, so the Client sends its first
//! audio ping well after its first video ping, and keeps pinging each port every [`PING_INTERVAL`].
//!
//! The test runs on paused time, so the times it measures are exact and do not depend on the machine's load.

use std::time::Duration;

use lumen_proto::audio::receive_audio;
use lumen_proto::video::{PING_INTERVAL, VideoConfig, receive_video_with_key};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::Instant;

/// The least time between the first video ping and the first audio ping that keeps them apart at the Host.
const MIN_GAP: Duration = Duration::from_millis(100);

/// A Host socket and a Client socket connected to it.
async fn pair() -> (UdpSocket, UdpSocket) {
    let host = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client.connect(host.local_addr().unwrap()).await.unwrap();
    (host, client)
}

/// The arrival times of the next `n` pings on `host`.
async fn ping_times(host: &UdpSocket, n: usize) -> Vec<Instant> {
    let mut buf = [0u8; 64];
    let mut times = Vec::new();
    while times.len() < n {
        let len = host.recv(&mut buf).await.unwrap();
        assert_eq!(len, 20, "a ping is the 16-byte payload and a 4-byte counter");
        times.push(Instant::now());
    }
    times
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn first_audio_ping_leaves_well_after_first_video_ping() {
    let (video_host, video_client) = pair().await;
    let (audio_host, audio_client) = pair().await;
    let (video_tx, _video_rx) = mpsc::channel(8);
    let (audio_tx, _audio_rx) = mpsc::channel(8);
    let payload = Some([7u8; 16]);

    // The Stream starts both receivers at the same instant, as lumen-app and the live examples do.
    let start = Instant::now();
    let video = tokio::spawn(receive_video_with_key(
        video_client,
        VideoConfig { packet_size: 1024 },
        None,
        payload,
        video_tx,
    ));
    let audio = tokio::spawn(receive_audio(audio_client, None, payload, audio_tx));

    let (video_times, audio_times) = tokio::join!(ping_times(&video_host, 3), ping_times(&audio_host, 3));
    video.abort();
    audio.abort();

    let video_first = video_times[0] - start;
    let audio_first = audio_times[0] - start;
    assert!(
        audio_first >= video_first + MIN_GAP,
        "first audio ping at {audio_first:?}, first video ping at {video_first:?}: less than {MIN_GAP:?} apart"
    );
    // The audio ping also stays clear of the second video ping.
    assert!(
        audio_first + MIN_GAP <= video_times[1] - start,
        "first audio ping at {audio_first:?} is too close to the second video ping at {:?}",
        video_times[1] - start
    );
    // Both streams keep the 500 ms ping interval.
    for times in [&video_times, &audio_times] {
        for w in times.windows(2) {
            assert_eq!(w[1] - w[0], PING_INTERVAL);
        }
    }
}
