//! The encoded frames waiting for the decode thread, and how it catches up when it fell behind.
//!
//! Predicted frames need the ones before them, so a late decoder cannot leave frames out. It can leave out the
//! work after decoding: a picture with a newer frame already waiting is decoded but not copied or shown.
//! So a decoder that fell behind for a moment is soon back at the newest frame, not some frames late for long.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use lumen_proto::video::VideoFrame;

/// At most this many pictures in a row are left out, so a decoder that is always too slow still shows some.
pub const MOST_LEFT_OUT: usize = 3;

/// A queue of at most `limit` frames to the decode thread.
pub fn frame_queue(limit: usize) -> (FrameSender, FrameReceiver) {
    let (tx, rx) = sync_channel(limit);
    let waiting = Arc::new(AtomicUsize::new(0));
    (
        FrameSender {
            tx,
            waiting: waiting.clone(),
        },
        FrameReceiver {
            rx,
            waiting,
            left_out: 0,
        },
    )
}

pub struct FrameSender {
    tx: SyncSender<VideoFrame>,
    waiting: Arc<AtomicUsize>,
}

impl FrameSender {
    /// Queues `frame`, or gives it back when the queue is full or the decode thread is gone.
    pub fn try_send(&self, frame: VideoFrame) -> Result<(), TrySendError<VideoFrame>> {
        // Counted first: the decode thread may take the frame before `try_send` returns.
        self.waiting.fetch_add(1, Ordering::AcqRel);
        self.tx.try_send(frame).inspect_err(|_| {
            self.waiting.fetch_sub(1, Ordering::AcqRel);
        })
    }

    /// The frames the decode thread has not taken yet.
    pub fn waiting(&self) -> usize {
        self.waiting.load(Ordering::Acquire)
    }
}

pub struct FrameReceiver {
    rx: Receiver<VideoFrame>,
    waiting: Arc<AtomicUsize>,
    /// Pictures left out since the last one to show.
    left_out: usize,
}

impl FrameReceiver {
    /// Waits for the next frame to decode, and whether to show its picture. `None` when the Stream is over.
    pub fn next_frame(&mut self) -> Option<(VideoFrame, bool)> {
        let frame = self.rx.recv().ok()?;
        let behind = self.waiting.fetch_sub(1, Ordering::AcqRel) > 1;
        let show = !behind || self.left_out >= MOST_LEFT_OUT;
        self.left_out = if show { 0 } else { self.left_out + 1 };
        Some((frame, show))
    }
}
