//! Feeding encoded frames into a video decoder: one step of the Stream's decode thread, apart from the thread so
//! it can be tested with a fake decoder.
//!
//! A frame the decoder never took breaks the predicted frames after it, so the step then drops predicted frames
//! and asks the Host for an IDR frame. A decoder that stays full (it answers `Full` even after its output was
//! taken) loses one frame the first time; only when that happens again on the next frame it tries is it reset
//! (flushed). A flush on the first stuck frame made a slow decoder (Android's emulator) flush every few frames
//! and never show a picture (R20).

use lumen_decode::{DecodeError, DecodedFrame, EncodedFrame, VideoDecoder};
use lumen_proto::video::{FrameKind, VideoFrame};

/// What feeding one frame did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fed {
    /// At least one decoded frame came out.
    pub decoded: bool,
    /// The frame did not reach the decoder.
    pub dropped: bool,
    /// The decoder lost its reference frames: ask the Host for an IDR frame.
    pub request_idr: bool,
    /// The decoder was reset (flushed).
    pub reset: bool,
}

/// The decode thread's state between frames.
#[derive(Debug, Default)]
pub struct DecodeFeed {
    pts: i64,
    /// A frame was lost: predicted frames cannot be decoded until an IDR frame comes.
    waiting_for_idr: bool,
    /// The last frame the decoder was given stayed `Full` after its output was taken.
    stuck: bool,
}

impl DecodeFeed {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hands `frame` to `decoder` and gives each decoded frame to `out`.
    pub fn feed(
        &mut self,
        decoder: &mut dyn VideoDecoder,
        frame: &VideoFrame,
        out: &mut dyn FnMut(DecodedFrame),
    ) -> Fed {
        let mut fed = Fed::default();
        if self.waiting_for_idr {
            if frame.kind != FrameKind::Idr {
                fed.dropped = true;
                return fed;
            }
            self.waiting_for_idr = false;
        }
        self.pts += 1;
        let encoded = EncodedFrame {
            data: &frame.data,
            pts: self.pts,
        };
        let mut sent = decoder.send(&encoded);
        if matches!(sent, Err(DecodeError::Full)) {
            // Take what the decoder holds, then hand the frame over again.
            while let Ok(Some(f)) = decoder.receive() {
                fed.decoded = true;
                out(f);
            }
            sent = decoder.send(&encoded);
        }
        match sent {
            Ok(()) => self.stuck = false,
            Err(DecodeError::Full) if !self.stuck => {
                // Lose this frame and wait for an IDR frame; the decoder may catch up meanwhile.
                tracing::debug!("decode: still full; frame {} dropped", frame.index);
                self.stuck = true;
                return self.lost(fed);
            }
            Err(e) => {
                tracing::debug!("decode: {e}; resetting the decoder");
                decoder.reset();
                self.stuck = false;
                fed.reset = true;
                return self.lost(fed);
            }
        }
        loop {
            match decoder.receive() {
                Ok(Some(f)) => {
                    fed.decoded = true;
                    out(f);
                }
                Ok(None) => break,
                Err(e) => {
                    tracing::debug!("decode: {e}");
                    break;
                }
            }
        }
        fed
    }

    fn lost(&mut self, mut fed: Fed) -> Fed {
        fed.dropped = true;
        fed.request_idr = true;
        self.waiting_for_idr = true;
        fed
    }
}
