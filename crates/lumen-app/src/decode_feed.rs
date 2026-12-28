//! Feeding encoded frames into a video decoder: one step of the Stream's decode thread, apart from the thread so
//! it can be tested with a fake decoder.
//!
//! A frame the decoder never took breaks the predicted frames after it, so the step then drops predicted frames
//! and asks the Host for an IDR frame. A decoder that stays full (it answers `Full` even after its output was
//! taken) loses one frame the first time; only when that happens again on the next frame it tries is it reset
//! (flushed). A flush on the first stuck frame made a slow decoder (Android's emulator) flush every few frames
//! and never show a picture (R20).
//!
//! A decoder can also take a frame and fail to decode it, and say so only where the picture should come out
//! (VideoToolbox does). That frame is lost in the same way, with no reset (B76). Only when it was an IDR frame,
//! which needs no other frame, is the decoder itself at fault, and then it is reset (B77).
//!
//! A reset cannot bring back a decoder whose codec service died (Android kills or restarts
//! `media.c2` services): its flush fails too, and every frame after it failed again. So when the decoder fails
//! again before it gave any picture since its reset, the step asks for a new decoder instead (B20);
//! [`DecodeFeed::feed_reopening`] makes it.
//!
//! A decoder that fails again after its reset and has never given a picture cannot decode this Stream at all, as
//! when VideoToolbox refuses 4:4:4: [`Fed::refused`] says so, and the session asks for 4:2:0 instead (B120).

use std::collections::VecDeque;

use lumen_decode::{DecodeError, DecodedFrame, EncodedFrame, VideoDecoder};
use lumen_proto::video::{FrameKind, VideoFrame};

/// How many errors are taken out of the decoder for one frame. A dead decoder may give nothing else.
const MAX_ERRORS: usize = 16;

/// How many frames inside the decoder are remembered, for a decoder that takes frames and gives nothing back.
const MAX_INSIDE: usize = 64;

/// What feeding one frame did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fed {
    /// At least one decoded frame came out.
    pub decoded: bool,
    /// The frame was lost: it did not reach the decoder, or an error came out in place of a picture.
    pub dropped: bool,
    /// The decoder lost its reference frames: ask the Host for an IDR frame.
    pub request_idr: bool,
    /// The decoder was reset (flushed).
    pub reset: bool,
    /// The decoder failed again after its reset: it cannot recover, make a new one.
    pub reopen: bool,
    /// The decoder failed again after its reset, and no picture ever came out: it cannot decode this Stream.
    pub refused: bool,
}

/// The decode thread's state between frames.
#[derive(Debug, Default)]
pub struct DecodeFeed {
    pts: i64,
    /// A frame was lost: predicted frames cannot be decoded until an IDR frame comes.
    waiting_for_idr: bool,
    /// The last frame the decoder was given stayed `Full` after its output was taken.
    stuck: bool,
    /// The decoder was reset and has given no picture since. That it takes a frame does not prove it works.
    after_reset: bool,
    /// A picture came out since the Stream started, from this decoder or one before it.
    ever_decoded: bool,
    /// The frames the decoder took whose picture or error has not come out: timestamp and kind, oldest first.
    /// An error carries no timestamp, so it is taken for the oldest one's.
    inside: VecDeque<(i64, FrameKind)>,
    /// An IDR frame's error came out while pictures were last taken, and no picture after it.
    idr_failed: bool,
}

impl DecodeFeed {
    pub fn new() -> Self {
        Self::default()
    }

    /// The timestamp the next frame the decoder is given gets, which its picture comes out with.
    pub fn next_pts(&self) -> i64 {
        self.pts + 1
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
            // An error here is an earlier frame's: a predicted frame needs that one, an IDR frame does not.
            if let Err(e) = self.take_pictures(decoder, &mut fed, out)
                && frame.kind != FrameKind::Idr
            {
                return self.picture_failed(decoder, fed, &e);
            }
            sent = decoder.send(&encoded);
        }
        match sent {
            Ok(()) => {
                self.stuck = false;
                if self.inside.len() == MAX_INSIDE {
                    self.inside.pop_front();
                }
                self.inside.push_back((self.pts, frame.kind));
            }
            Err(DecodeError::Full) if !self.stuck => {
                // Lose this frame and wait for an IDR frame; the decoder may catch up meanwhile.
                tracing::debug!("decode: still full; frame {} dropped", frame.index);
                self.stuck = true;
                return self.lost(fed);
            }
            // A slow decoder that stays full is flushed again, not remade (R20): only an error marks it dead.
            Err(e @ DecodeError::Backend(_)) => return self.failed(decoder, fed, &e),
            Err(e) => {
                fed.refused = matches!(e, DecodeError::Unsupported(_)) && self.never_worked();
                return self.reset(decoder, fed, &e);
            }
        }
        if let Err(e) = self.take_pictures(decoder, &mut fed, out) {
            return self.picture_failed(decoder, fed, &e);
        }
        fed
    }

    /// [`DecodeFeed::feed`], and when the decoder cannot recover, replaces it with one from `open`. The frame
    /// that failed is lost and an IDR frame is asked for, so the new decoder starts at a key frame. When `open`
    /// fails the old decoder stays, and the next frame that fails on it tries `open` again.
    pub fn feed_reopening(
        &mut self,
        decoder: &mut Box<dyn VideoDecoder>,
        open: &mut dyn FnMut() -> Result<Box<dyn VideoDecoder>, DecodeError>,
        frame: &VideoFrame,
        out: &mut dyn FnMut(DecodedFrame),
    ) -> Fed {
        let fed = self.feed(decoder.as_mut(), frame, out);
        if fed.reopen {
            match open() {
                Ok(new) => {
                    *decoder = new;
                    self.after_reset = false;
                    self.inside.clear();
                }
                // Still dead: the next failure goes straight to `open` again.
                Err(e) => tracing::warn!("decode: no new decoder: {e}"),
            }
        }
        fed
    }

    /// An error came out in place of a picture. An IDR frame needs no other frame, so when it was an IDR frame's
    /// the decoder failed. Otherwise only a predicted frame is lost.
    fn picture_failed(
        &mut self,
        decoder: &mut dyn VideoDecoder,
        fed: Fed,
        error: &DecodeError,
    ) -> Fed {
        if self.idr_failed {
            self.failed(decoder, fed, error)
        } else {
            self.lost(fed)
        }
    }

    /// The decoder failed: resets it the first time, and asks for a new one when the reset did not help.
    fn failed(&mut self, decoder: &mut dyn VideoDecoder, mut fed: Fed, error: &DecodeError) -> Fed {
        if !self.after_reset {
            return self.reset(decoder, fed, error);
        }
        tracing::warn!("decode: {error} again after a reset; making a new decoder");
        // `after_reset` stays set until a new decoder replaces this one: a dead decoder is never reset again.
        self.stuck = false;
        fed.reopen = true;
        fed.refused = self.never_worked();
        self.lost(fed)
    }

    /// The decoder was reset, and neither before nor after that did a picture come out.
    fn never_worked(&self) -> bool {
        self.after_reset && !self.ever_decoded
    }

    fn reset(&mut self, decoder: &mut dyn VideoDecoder, mut fed: Fed, error: &DecodeError) -> Fed {
        tracing::debug!("decode: {error}; resetting the decoder");
        decoder.reset();
        self.inside.clear();
        self.stuck = false;
        self.after_reset = true;
        fed.reset = true;
        self.lost(fed)
    }

    fn lost(&mut self, mut fed: Fed) -> Fed {
        fed.dropped = true;
        fed.request_idr = true;
        self.waiting_for_idr = true;
        fed
    }

    /// Gives each picture `decoder` holds to `out`, or answers the last error that came out instead of one. It goes
    /// on after an error, so that one left behind is not taken for the next IDR frame's.
    fn take_pictures(
        &mut self,
        decoder: &mut dyn VideoDecoder,
        fed: &mut Fed,
        out: &mut dyn FnMut(DecodedFrame),
    ) -> Result<(), DecodeError> {
        self.idr_failed = false;
        let mut result = Ok(());
        let mut errors = 0;
        while errors < MAX_ERRORS {
            match decoder.receive() {
                Ok(Some(f)) => {
                    fed.decoded = true;
                    self.ever_decoded = true;
                    self.after_reset = false;
                    self.idr_failed = false;
                    // Pictures come out in order: the frames before this one are done too.
                    match pts(&f) {
                        Some(pts) => self.inside.retain(|&(inside, _)| inside > pts),
                        None => drop(self.inside.pop_front()),
                    }
                    out(f);
                }
                Ok(None) => break,
                Err(e) => {
                    tracing::debug!("decode: {e} in place of a picture");
                    errors += 1;
                    if let Some((_, kind)) = self.inside.pop_front() {
                        self.idr_failed |= kind == FrameKind::Idr;
                    }
                    result = Err(e);
                }
            }
        }
        result
    }
}

fn pts(frame: &DecodedFrame) -> Option<i64> {
    match frame {
        DecodedFrame::Cpu(f) => f.pts,
        DecodedFrame::Gpu(f) => f.pts,
    }
}
