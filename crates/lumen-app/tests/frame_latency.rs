//! A decoder that falls behind for a moment must get back to the newest frame, not stay some frames late.
//! Time is counted here, not waited for, so the test is the same on a busy computer.

use lumen_app::catch_up::{FrameReceiver, FrameSender, MOST_LEFT_OUT, frame_queue};
use lumen_proto::video::{FrameKind, VideoFrame};

/// Milliseconds between frames (60 fps), to decode one, and to copy and hand over its picture: the decoder
/// keeps up, with little time to spare.
const INTERVAL: u32 = 16;
const DECODE: u32 = 8;
const SHOW: u32 = 7;
/// The decode queue of a Stream (session.rs).
const LIMIT: usize = 4;

fn frame(index: u32) -> VideoFrame {
    VideoFrame {
        index,
        kind: FrameKind::Predicted,
        rtp_timestamp: 0,
        host_latency: 0,
        data: Vec::new(),
        received: None,
    }
}

/// A decode thread and the frames that reach it, on a clock of its own.
struct Stream {
    tx: FrameSender,
    rx: FrameReceiver,
    now: u32,
    arrived: u32,
    refused: usize,
}

impl Stream {
    fn new() -> Self {
        let (tx, rx) = frame_queue(LIMIT);
        let mut stream = Stream {
            tx,
            rx,
            now: 0,
            arrived: 0,
            refused: 0,
        };
        stream.pass(0);
        stream
    }

    /// `ms` pass, and the frames due by then arrive.
    fn pass(&mut self, ms: u32) {
        self.now += ms;
        while self.arrived * INTERVAL <= self.now {
            self.refused += usize::from(self.tx.try_send(frame(self.arrived)).is_err());
            self.arrived += 1;
        }
    }

    /// The decode thread's turn: one frame, waited for when none is there. Returns the frame and if it showed.
    fn decode_one(&mut self, decode: u32) -> (u32, bool) {
        if self.tx.waiting() == 0 {
            self.pass(self.arrived * INTERVAL - self.now);
        }
        let (frame, show) = self.rx.next_frame().expect("a frame waits");
        self.pass(decode + if show { SHOW } else { 0 });
        (frame.index, show)
    }
}

#[test]
fn a_decoder_that_fell_behind_is_soon_back_to_at_most_one_waiting_frame() {
    let mut stream = Stream::new();
    for _ in 0..10 {
        assert!(
            stream.decode_one(DECODE).1,
            "it keeps up: every picture shows"
        );
    }
    // One frame takes far longer (the phone was busy).
    stream.decode_one(DECODE + 3 * INTERVAL);
    assert!(stream.tx.waiting() >= 3, "it fell behind");

    let mut last = 0;
    for _ in 0..LIMIT + 1 {
        last = stream.decode_one(DECODE).0;
    }
    assert!(
        stream.tx.waiting() <= 1,
        "{} frames still wait",
        stream.tx.waiting()
    );
    assert_eq!(stream.refused, 0, "no frame was lost on the way");
    // Every frame was decoded, in order: predicted frames need the ones before them.
    assert_eq!(last, 15);
    // Caught up, every picture shows again.
    for _ in 0..10 {
        assert!(stream.decode_one(DECODE).1);
        assert!(stream.tx.waiting() <= 1);
    }
}

#[test]
fn a_decoder_that_is_always_too_slow_still_shows_pictures() {
    let mut stream = Stream::new();
    let shown: Vec<bool> = (0..40).map(|_| stream.decode_one(INTERVAL + 4).1).collect();
    let longest = shown
        .split(|show| *show)
        .map(<[bool]>::len)
        .max()
        .unwrap_or(0);
    assert!(
        longest <= MOST_LEFT_OUT,
        "{longest} pictures in a row left out"
    );
}

#[test]
fn a_refused_frame_is_not_counted_as_waiting_and_the_queue_ends_with_the_stream() {
    let (tx, mut rx) = frame_queue(LIMIT);
    for i in 0..LIMIT as u32 {
        assert!(tx.try_send(frame(i)).is_ok());
    }
    assert!(tx.try_send(frame(9)).is_err());
    assert_eq!(tx.waiting(), LIMIT);
    drop(tx);
    let taken: Vec<u32> = std::iter::from_fn(|| rx.next_frame().map(|(f, _)| f.index)).collect();
    assert_eq!(taken, [0, 1, 2, 3]);
}
