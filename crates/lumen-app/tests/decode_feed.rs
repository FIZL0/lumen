//! The decode thread's step against a fake decoder: a decoder that stays full loses its reference frames, so
//! the Stream must drop predicted frames and ask the Host for an IDR frame, and flush only when that does not help.

use std::cell::Cell;
use std::collections::VecDeque;

use lumen_app::decode_feed::{DecodeFeed, Fed};
use lumen_decode::{
    ChromaFormat, ColorSpace, CpuFrame, CpuLayout, DecodeError, DecodedFrame, EncodedFrame,
    FrameFormat, VideoDecoder,
};
use lumen_proto::video::{FrameKind, VideoFrame};

/// Answers each `send` from a script (`Ok` once the script is empty) and records what went in.
#[derive(Default)]
struct FakeDecoder {
    answers: VecDeque<Result<(), DecodeError>>,
    /// What each `receive` answers: an error, or no picture yet (also once the script is empty).
    outputs: VecDeque<Option<DecodeError>>,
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
        match self.outputs.pop_front().flatten() {
            Some(e) => Err(e),
            None => Ok(None),
        }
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
        received: None,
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

/// A decoder whose codec service died: every `send` fails and `reset` does not bring it back (B20).
#[derive(Default)]
struct DeadDecoder {
    resets: usize,
}

impl VideoDecoder for DeadDecoder {
    fn backend(&self) -> &'static str {
        "dead"
    }
    fn is_hardware(&self) -> bool {
        false
    }
    fn send(&mut self, _frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        Err(DecodeError::Backend(
            "MediaCodec dequeue input: ErrorUnknown".into(),
        ))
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

#[test]
fn a_decoder_that_fails_again_after_its_reset_is_not_reset_for_ever() {
    let mut decoder = DeadDecoder::default();
    let mut feeder = DecodeFeed::new();
    for index in 0..40u8 {
        feeder.feed(&mut decoder, &frame(index, Idr), &mut |_| {});
    }
    assert!(
        decoder.resets <= 1,
        "a reset that did not help must not be tried again on every frame ({} resets)",
        decoder.resets
    );
}

#[test]
fn a_dead_decoder_is_replaced_by_a_new_one_that_starts_at_an_idr_frame() {
    let mut decoder: Box<dyn VideoDecoder> = Box::new(DeadDecoder::default());
    let opened = Cell::new(0);
    let mut open = || -> Result<Box<dyn VideoDecoder>, DecodeError> {
        opened.set(opened.get() + 1);
        Ok(Box::new(FakeDecoder::default()))
    };
    let mut feeder = DecodeFeed::new();
    let step =
        |feeder: &mut DecodeFeed,
         decoder: &mut Box<dyn VideoDecoder>,
         open: &mut Opener,
         index,
         kind| { feeder.feed_reopening(decoder, open, &frame(index, kind), &mut |_| {}) };

    let first = step(&mut feeder, &mut decoder, &mut open, 1, Predicted);
    assert!(
        first.reset && first.request_idr && !first.reopen,
        "first failure: reset"
    );
    assert!(step(&mut feeder, &mut decoder, &mut open, 2, Predicted).dropped);
    let again = step(&mut feeder, &mut decoder, &mut open, 3, Idr);
    assert!(
        again.reopen,
        "failed again after the reset: make a new decoder"
    );
    assert!(!again.reset, "the dead decoder is not flushed again");
    assert!(
        again.dropped && again.request_idr,
        "the new decoder needs an IDR frame"
    );
    assert_eq!(decoder.backend(), "fake", "the dead decoder was replaced");

    assert!(step(&mut feeder, &mut decoder, &mut open, 4, Predicted).dropped);
    let idr = step(&mut feeder, &mut decoder, &mut open, 5, Idr);
    assert!(!idr.dropped && !idr.reset && !idr.reopen);
    assert!(!step(&mut feeder, &mut decoder, &mut open, 6, Predicted).dropped);
    assert_eq!(opened.get(), 1);
}

type Opener<'a> = dyn FnMut() -> Result<Box<dyn VideoDecoder>, DecodeError> + 'a;

#[test]
fn a_decoder_that_cannot_be_made_again_is_tried_again_on_the_next_failure() {
    let mut decoder: Box<dyn VideoDecoder> = Box::new(DeadDecoder::default());
    let tries = Cell::new(0);
    let mut open = || -> Result<Box<dyn VideoDecoder>, DecodeError> {
        tries.set(tries.get() + 1);
        if tries.get() == 1 {
            Err(DecodeError::Backend("codec service still starting".into()))
        } else {
            Ok(Box::new(FakeDecoder::default()))
        }
    };
    let mut feeder = DecodeFeed::new();
    for index in 1..=3u8 {
        feeder.feed_reopening(&mut decoder, &mut open, &frame(index, Idr), &mut |_| {});
    }
    assert_eq!(
        tries.get(),
        2,
        "reset on frame 1, open fails on 2, open works on 3"
    );
    assert_eq!(decoder.backend(), "fake");
    let fed = feeder.feed_reopening(&mut decoder, &mut open, &frame(4, Idr), &mut |_| {});
    assert!(!fed.dropped);
}

#[test]
fn a_decoder_that_works_after_its_reset_is_kept() {
    use Step::{Picture, Refused};
    let mut decoder = PictureDecoder::new(&[Refused, Picture, Refused], Picture);
    let mut feeder = DecodeFeed::new();
    assert!(feed_pictures(&mut feeder, &mut decoder, 1, Idr).reset);
    assert!(feed_pictures(&mut feeder, &mut decoder, 2, Idr).decoded);
    let later = feed_pictures(&mut feeder, &mut decoder, 3, Predicted);
    assert!(
        later.reset && !later.reopen,
        "a picture came out since the reset: reset, not remade"
    );
}

#[test]
fn a_decoder_that_only_takes_frames_after_its_reset_is_replaced() {
    use Step::{LatePicture, Refused};
    let mut decoder = PictureDecoder::new(&[Refused, LatePicture, Refused], Refused);
    let mut feeder = DecodeFeed::new();
    assert!(feed_pictures(&mut feeder, &mut decoder, 1, Idr).reset);
    assert!(!feed_pictures(&mut feeder, &mut decoder, 2, Idr).dropped);
    let later = feed_pictures(&mut feeder, &mut decoder, 3, Predicted);
    assert!(
        later.reopen && !later.reset,
        "it took a frame but gave no picture"
    );
}

/// A decode that failed in the decoder's output, as VideoToolbox reports it.
fn failed_picture() -> Option<DecodeError> {
    Some(DecodeError::Backend("VideoToolbox decode failed".into()))
}

#[test]
fn an_error_instead_of_a_picture_asks_once_for_an_idr_frame_and_waits_for_it() {
    // Frame 1 is fine; frame 2 goes in, and its picture is an error.
    let mut decoder = FakeDecoder {
        outputs: vec![None, failed_picture()].into(),
        ..FakeDecoder::default()
    };
    let mut feeder = DecodeFeed::new();

    assert!(!feed(&mut feeder, &mut decoder, 1, Idr).dropped);
    let failed = feed(&mut feeder, &mut decoder, 2, Predicted);
    assert!(
        failed.request_idr,
        "a picture that failed breaks the next ones: ask for an IDR frame"
    );
    assert!(failed.dropped);

    for index in 3..=5 {
        let fed = feed(&mut feeder, &mut decoder, index, Predicted);
        assert!(
            fed.dropped,
            "predicted frame {index} must wait for the IDR frame"
        );
        assert!(!fed.request_idr, "one IDR request is enough");
    }
    assert_eq!(feed(&mut feeder, &mut decoder, 6, Idr), Fed::default());
    assert_eq!(
        feed(&mut feeder, &mut decoder, 7, Predicted),
        Fed::default()
    );
    assert_eq!(decoder.taken, vec![1, 2, 6, 7]);
}

#[test]
fn an_idr_frame_whose_picture_failed_is_asked_for_again() {
    let mut decoder = FakeDecoder {
        outputs: vec![failed_picture(), None, failed_picture()].into(),
        ..FakeDecoder::default()
    };
    let mut feeder = DecodeFeed::new();
    assert!(feed(&mut feeder, &mut decoder, 1, Predicted).request_idr);
    assert!(feed(&mut feeder, &mut decoder, 2, Idr).request_idr);
    assert!(feed(&mut feeder, &mut decoder, 3, Predicted).dropped);
    assert_eq!(feed(&mut feeder, &mut decoder, 4, Idr), Fed::default());
}

#[test]
fn an_error_while_a_full_decoder_is_emptied_loses_a_predicted_frame_but_not_an_idr_frame() {
    let full_with_a_failed_picture = || FakeDecoder {
        answers: vec![Err(DecodeError::Full)].into(),
        outputs: vec![failed_picture()].into(),
        ..FakeDecoder::default()
    };

    let mut decoder = full_with_a_failed_picture();
    let mut feeder = DecodeFeed::new();
    let failed = feed(&mut feeder, &mut decoder, 1, Predicted);
    assert!(failed.dropped && failed.request_idr);
    assert!(decoder.taken.is_empty(), "its reference frame failed");

    // The error is an earlier frame's: an IDR frame does not need that one.
    let mut decoder = full_with_a_failed_picture();
    let mut feeder = DecodeFeed::new();
    assert_eq!(feed(&mut feeder, &mut decoder, 1, Idr), Fed::default());
    assert_eq!(decoder.taken, vec![1]);
}

#[test]
fn errors_left_in_the_decoder_are_not_taken_for_the_next_idr_frames() {
    let mut decoder = FakeDecoder {
        outputs: vec![failed_picture(), failed_picture()].into(),
        ..FakeDecoder::default()
    };
    let mut feeder = DecodeFeed::new();
    assert!(feed(&mut feeder, &mut decoder, 1, Predicted).request_idr);
    assert_eq!(feed(&mut feeder, &mut decoder, 2, Idr), Fed::default());
}

#[test]
fn a_decoder_that_only_gives_errors_does_not_hang_the_step() {
    let mut decoder = FakeDecoder {
        outputs: (0..1000).map(|_| failed_picture()).collect(),
        ..FakeDecoder::default()
    };
    let mut feeder = DecodeFeed::new();
    assert!(feed(&mut feeder, &mut decoder, 1, Idr).request_idr);
    assert!(decoder.outputs.len() > 900, "it stops after a few errors");
}

/// What a [`PictureDecoder`] does with one frame it is given.
#[derive(Clone, Copy)]
enum Step {
    /// The picture comes out at once.
    Picture,
    /// An error comes out in place of the picture.
    Failed,
    /// The picture comes out only after the next frame went in, as from a decoder that works in the background.
    LatePicture,
    /// The error comes out only after the next frame went in.
    LateFailed,
    /// `send` itself fails.
    Refused,
}

/// A decoder that gives a picture, or an error in its place, for each frame it takes.
struct PictureDecoder {
    steps: VecDeque<Step>,
    /// What it does once `steps` is empty.
    then: Step,
    ready: VecDeque<Result<i64, ()>>,
    late: VecDeque<Result<i64, ()>>,
    resets: usize,
}

impl PictureDecoder {
    fn new(steps: &[Step], then: Step) -> Self {
        Self {
            steps: steps.iter().copied().collect(),
            then,
            ready: VecDeque::new(),
            late: VecDeque::new(),
            resets: 0,
        }
    }
}

impl VideoDecoder for PictureDecoder {
    fn backend(&self) -> &'static str {
        "pictures"
    }
    fn is_hardware(&self) -> bool {
        false
    }
    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        let step = self.steps.pop_front().unwrap_or(self.then);
        if matches!(step, Step::Refused) {
            return Err(DecodeError::Backend("bad data".into()));
        }
        self.ready.append(&mut self.late);
        match step {
            Step::Picture => self.ready.push_back(Ok(frame.pts)),
            Step::Failed => self.ready.push_back(Err(())),
            Step::LatePicture => self.late.push_back(Ok(frame.pts)),
            Step::LateFailed => self.late.push_back(Err(())),
            Step::Refused => unreachable!(),
        }
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        match self.ready.pop_front() {
            None => Ok(None),
            Some(Ok(pts)) => Ok(Some(DecodedFrame::Cpu(picture(pts)))),
            Some(Err(())) => Err(DecodeError::Backend("decode failed".into())),
        }
    }
    fn flush(&mut self) -> Result<(), DecodeError> {
        Ok(())
    }
    fn reset(&mut self) {
        self.resets += 1;
        self.ready.clear();
        self.late.clear();
    }
}

fn picture(pts: i64) -> CpuFrame {
    CpuFrame {
        format: FrameFormat {
            width: 2,
            height: 2,
            chroma: ChromaFormat::Yuv420,
            bit_depth: 8,
            color_space: ColorSpace::Bt709,
            full_range: false,
        },
        layout: CpuLayout::I420,
        planes: Vec::new(),
        pts: Some(pts),
    }
}

fn feed_pictures(
    feeder: &mut DecodeFeed,
    decoder: &mut PictureDecoder,
    index: u8,
    kind: FrameKind,
) -> Fed {
    feeder.feed(decoder, &frame(index, kind), &mut |_| {})
}

#[test]
fn a_decoder_whose_every_picture_fails_is_reset_once_and_then_replaced() {
    let mut decoder: Box<dyn VideoDecoder> = Box::new(PictureDecoder::new(&[], Step::Failed));
    let opened = Cell::new(0);
    let mut open = || -> Result<Box<dyn VideoDecoder>, DecodeError> {
        opened.set(opened.get() + 1);
        Ok(Box::new(PictureDecoder::new(&[], Step::Picture)))
    };
    let mut feeder = DecodeFeed::new();
    let mut step = |index, kind| {
        feeder.feed_reopening(&mut decoder, &mut open, &frame(index, kind), &mut |_| {})
    };

    let first = step(1, Idr);
    assert!(
        first.reset && !first.reopen,
        "the picture of an IDR frame failed: reset the decoder"
    );
    assert!(first.dropped && first.request_idr);
    assert!(step(2, Predicted).dropped);
    let again = step(3, Idr);
    assert!(
        again.reopen && !again.reset,
        "it failed again after the reset: make a new decoder"
    );
    assert!(again.dropped && again.request_idr);

    let idr = step(4, Idr);
    assert!(
        idr.decoded && !idr.dropped,
        "the new decoder gives pictures"
    );
    assert!(step(5, Predicted).decoded);
    assert_eq!(opened.get(), 1);
}

#[test]
fn a_decoder_whose_every_picture_fails_late_is_reset_once_and_then_replaced() {
    // Each error comes out while the predicted frame after the IDR frame is fed.
    let mut decoder = PictureDecoder::new(&[], Step::LateFailed);
    let mut feeder = DecodeFeed::new();
    assert!(!feed_pictures(&mut feeder, &mut decoder, 1, Idr).dropped);
    let first = feed_pictures(&mut feeder, &mut decoder, 2, Predicted);
    assert!(first.reset && first.request_idr && !first.reopen);
    assert!(!feed_pictures(&mut feeder, &mut decoder, 3, Idr).dropped);
    let again = feed_pictures(&mut feeder, &mut decoder, 4, Predicted);
    assert!(again.reopen && again.request_idr && !again.reset);
    assert_eq!(decoder.resets, 1);
}

#[test]
fn a_predicted_frame_whose_picture_failed_does_not_reset_the_decoder() {
    use Step::{Failed, LateFailed, LatePicture, Picture};
    // The second script is a decoder one frame behind: the IDR frame's own picture comes out before the error.
    for steps in [
        &[Picture, Failed, Picture][..],
        &[LatePicture, LateFailed, Picture, Picture],
    ] {
        let mut decoder = PictureDecoder::new(steps, Picture);
        let mut feeder = DecodeFeed::new();
        feed_pictures(&mut feeder, &mut decoder, 1, Idr);
        let mut requests = 0;
        for index in 2..=4 {
            let fed = feed_pictures(&mut feeder, &mut decoder, index, Predicted);
            assert!(!fed.reset && !fed.reopen, "one failed predicted frame");
            requests += usize::from(fed.request_idr);
        }
        assert_eq!(requests, 1);
        assert!(feed_pictures(&mut feeder, &mut decoder, 5, Idr).decoded);
        assert_eq!(decoder.resets, 0);
    }
}

#[test]
fn a_decoder_that_gave_a_picture_since_its_reset_is_reset_again_and_not_replaced() {
    use Step::{Failed, Picture};
    let mut decoder = PictureDecoder::new(&[Failed, Picture, Failed], Picture);
    let mut feeder = DecodeFeed::new();
    assert!(feed_pictures(&mut feeder, &mut decoder, 1, Idr).reset);
    assert!(feed_pictures(&mut feeder, &mut decoder, 2, Idr).decoded);
    let later = feed_pictures(&mut feeder, &mut decoder, 3, Idr);
    assert!(later.reset && !later.reopen);
}

#[test]
fn a_failure_in_send_and_one_in_the_picture_count_together() {
    use Step::{Failed, Refused};
    for steps in [[Refused, Failed], [Failed, Refused]] {
        let mut decoder = PictureDecoder::new(&steps, Step::Picture);
        let mut feeder = DecodeFeed::new();
        assert!(feed_pictures(&mut feeder, &mut decoder, 1, Idr).reset);
        let again = feed_pictures(&mut feeder, &mut decoder, 2, Idr);
        assert!(again.reopen && !again.reset);
    }
}

#[test]
fn a_predicted_frames_late_error_is_not_taken_for_the_next_idr_frames() {
    use Step::{LateFailed, LatePicture, Picture};
    let mut decoder = PictureDecoder::new(&[Picture, LateFailed, LatePicture], Picture);
    let mut feeder = DecodeFeed::new();
    feed_pictures(&mut feeder, &mut decoder, 1, Idr);
    feed_pictures(&mut feeder, &mut decoder, 2, Predicted);
    // Frame 2's error comes out here, before the IDR frame's own picture.
    let fed = feed_pictures(&mut feeder, &mut decoder, 3, Idr);
    assert!(fed.request_idr && !fed.reset && !fed.reopen);
    assert!(feed_pictures(&mut feeder, &mut decoder, 4, Idr).decoded);
    assert_eq!(decoder.resets, 0);
}
