//! The decode thread's step against a fake decoder: a decoder that stays full loses its reference frames, so
//! the Stream must drop predicted frames and ask the Host for an IDR frame, and flush only when that does not help.

use std::collections::VecDeque;

use lumen_app::decode_feed::{DecodeFeed, Fed};
use lumen_decode::{DecodeError, DecodedFrame, EncodedFrame, VideoDecoder};
use lumen_proto::video::{FrameKind, VideoFrame};

/// Answers each `send` from a script (`Ok` once the script is empty) and records what went in.
#[derive(Default)]
struct FakeDecoder {
    answers: VecDeque<Result<(), DecodeError>>,
    /// The first byte of each frame the decoder took.
    taken: Vec<u8>,
    resets: usize,
}

impl FakeDecoder {
    fn answering(answers: Vec<Result<(), DecodeError>>) -> Self {
        Self {
            answers: answers.into(),
            ..Self::default()
        }
    }
}

impl VideoDecoder for FakeDecoder {
    fn backend(&self) -> &'static str {
        "fake"
    }
    fn is_hardware(&self) -> bool {
        false
    }
    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        let answer = self.answers.pop_front().unwrap_or(Ok(()));
        if answer.is_ok() {
            self.taken.push(frame.data[0]);
        }
        answer
    }
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        Ok(None)
    }
    fn flush(&mut self) -> Result<(), DecodeError> {
        Ok(())
    }
    fn reset(&mut self) {
        self.resets += 1;
    }
}

fn frame(index: u8, kind: FrameKind) -> VideoFrame {
    VideoFrame {
        index: index as u32,
        kind,
        rtp_timestamp: 0,
        host_latency: 0,
        data: vec![index],
    }
}

fn feed(feeder: &mut DecodeFeed, decoder: &mut FakeDecoder, index: u8, kind: FrameKind) -> Fed {
    feeder.feed(decoder, &frame(index, kind), &mut |_| {})
}

use FrameKind::{Idr, Predicted};

#[test]
fn full_twice_asks_for_an_idr_frame_and_drops_predicted_frames_until_it_comes() {
    let mut decoder =
        FakeDecoder::answering(vec![Ok(()), Err(DecodeError::Full), Err(DecodeError::Full)]);
    let mut feeder = DecodeFeed::new();

    assert!(!feed(&mut feeder, &mut decoder, 1, Idr).dropped);
    let stuck = feed(&mut feeder, &mut decoder, 2, Predicted);
    assert!(stuck.dropped);
    assert!(
        stuck.request_idr,
        "a frame the decoder never took breaks the next ones: ask for an IDR frame"
    );
    assert!(
        !stuck.reset,
        "the first repeated Full must not flush the decoder"
    );
    assert_eq!(decoder.resets, 0);

    for index in 3..=5 {
        let fed = feed(&mut feeder, &mut decoder, index, Predicted);
        assert!(
            fed.dropped,
            "predicted frame {index} must wait for the IDR frame"
        );
        assert!(!fed.request_idr, "one IDR request is enough");
    }
    assert!(!feed(&mut feeder, &mut decoder, 6, Idr).dropped);
    assert!(!feed(&mut feeder, &mut decoder, 7, Predicted).dropped);
    assert_eq!(decoder.taken, vec![1, 6, 7]);
    assert_eq!(decoder.resets, 0);
}

#[test]
fn a_second_repeated_full_flushes_and_then_waits_for_an_idr_frame() {
    let full = || Err(DecodeError::Full);
    // Frame 2 cannot go in; nor can the IDR frame that follows.
    let mut decoder = FakeDecoder::answering(vec![Ok(()), full(), full(), full(), full()]);
    let mut feeder = DecodeFeed::new();

    feed(&mut feeder, &mut decoder, 1, Idr);
    assert!(!feed(&mut feeder, &mut decoder, 2, Predicted).reset);
    let flushed = feed(&mut feeder, &mut decoder, 3, Idr);
    assert!(flushed.reset, "the decoder stayed full: flush it");
    assert!(flushed.dropped);
    assert!(flushed.request_idr, "a flushed decoder needs an IDR frame");
    assert_eq!(decoder.resets, 1);

    assert!(feed(&mut feeder, &mut decoder, 4, Predicted).dropped);
    assert!(!feed(&mut feeder, &mut decoder, 5, Idr).dropped);
    assert_eq!(decoder.taken, vec![1, 5]);
    assert_eq!(decoder.resets, 1);
}

#[test]
fn a_decoder_error_flushes_and_waits_for_an_idr_frame() {
    let mut decoder = FakeDecoder::answering(vec![Err(DecodeError::Backend("bad data".into()))]);
    let mut feeder = DecodeFeed::new();

    let failed = feed(&mut feeder, &mut decoder, 1, Predicted);
    assert!(failed.reset && failed.dropped && failed.request_idr);
    assert!(feed(&mut feeder, &mut decoder, 2, Predicted).dropped);
    assert!(!feed(&mut feeder, &mut decoder, 3, Idr).dropped);
    assert_eq!(decoder.taken, vec![3]);
}

#[test]
fn frames_that_go_in_are_not_dropped() {
    let mut decoder = FakeDecoder::answering(vec![Err(DecodeError::Full)]);
    let mut feeder = DecodeFeed::new();
    // Full once, then taken after the drain.
    let fed = feed(&mut feeder, &mut decoder, 1, Predicted);
    assert_eq!(fed, Fed::default());
    assert!(!feed(&mut feeder, &mut decoder, 2, Predicted).dropped);
    assert_eq!(decoder.taken, vec![1, 2]);
}
