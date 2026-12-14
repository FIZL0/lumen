//! Decodes the committed H.264 sample (tests/fixtures/video/) through MediaCodec and checks size and
//! pixels. Android only: build with `cargo test --no-run --target x86_64-linux-android`, push the
//! binary and the fixture to an emulator or phone, and run it there with LUMEN_FIXTURES pointing at
//! the folder that holds `quadrants-420.h264` (scripts/mediacodec-emulator-check.sh does all that).
//! The sample holds four quadrants: luma 40 left / 200 right, Cb 90 top / 160 bottom, Cr 200 left /
//! 60 right (see tests/fixtures/video/make.sh).
#![cfg(target_os = "android")]

use lumen_decode::{
    Acceleration, ChromaFormat, Codec, CpuFrame, DecodedFrame, DecoderConfig, EncodedFrame,
    VideoDecoder,
};

fn fixture(name: &str) -> Vec<u8> {
    let dir = std::env::var("LUMEN_FIXTURES").unwrap_or_else(|_| {
        format!("{}/../../tests/fixtures/video", env!("CARGO_MANIFEST_DIR"))
    });
    let path = format!("{dir}/{name}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// Sends the sample as one access unit, then drains, and returns the one frame it holds.
fn decode_one(decoder: &mut dyn VideoDecoder, data: &[u8]) -> CpuFrame {
    decoder.send(&EncodedFrame { data, pts: 7 }).expect("send");
    if let Some(DecodedFrame::Cpu(f)) = decoder.receive().expect("receive") {
        return f;
    }
    decoder.flush().expect("flush");
    for _ in 0..20 {
        if let Some(frame) = decoder.receive().expect("receive after flush") {
            return frame.into_cpu().expect("cpu frame");
        }
    }
    panic!("no frame after flush");
}

fn assert_near(got: u16, want: u16, what: &str) {
    assert!(got.abs_diff(want) <= 2, "{what}: got {got}, want {want}");
}

fn check(frame: &CpuFrame) {
    eprintln!("decoded {:?} {:?}", frame.layout, frame.format);
    assert_eq!((frame.format.width, frame.format.height), (64, 64));
    assert_eq!(frame.format.chroma, ChromaFormat::Yuv420);
    assert_eq!(frame.format.bit_depth, 8);
    assert_eq!(frame.pts, Some(7));
    assert_near(frame.sample(0, 16, 16), 40, "Y top-left");
    assert_near(frame.sample(0, 48, 48), 200, "Y bottom-right");
    assert_near(frame.sample(1, 8, 8), 90, "Cb top-left");
    assert_near(frame.sample(1, 24, 24), 160, "Cb bottom-right");
    assert_near(frame.sample(2, 8, 24), 200, "Cr bottom-left");
    assert_near(frame.sample(2, 24, 8), 60, "Cr top-right");
}

fn decode_with(acceleration: Acceleration) -> (Box<dyn VideoDecoder>, CpuFrame) {
    let mut decoder = lumen_decode::open(DecoderConfig {
        codec: Codec::H264,
        acceleration,
    })
    .expect("open");
    assert_eq!(decoder.backend(), "mediacodec");
    let frame = decode_one(decoder.as_mut(), &fixture("quadrants-420.h264"));
    (decoder, frame)
}

#[test]
fn h264_decodes_with_the_default_decoder() {
    let (_, frame) = decode_with(Acceleration::Auto);
    check(&frame);
}

#[test]
fn h264_decodes_with_the_software_decoder() {
    let (decoder, frame) = decode_with(Acceleration::Software);
    assert!(!decoder.is_hardware());
    check(&frame);
}

#[test]
fn decoder_takes_a_new_stream_after_reset() {
    let (mut decoder, _) = decode_with(Acceleration::Auto);
    decoder.reset();
    let frame = decode_one(decoder.as_mut(), &fixture("quadrants-420.h264"));
    check(&frame);
}

#[test]
fn garbage_is_an_error_or_no_frame() {
    let mut decoder = lumen_decode::open(DecoderConfig {
        codec: Codec::H264,
        acceleration: Acceleration::Auto,
    })
    .expect("open");
    let junk = [0u8, 0, 0, 1, 0x65, 0xff, 0x00, 0x13];
    if decoder.send(&EncodedFrame { data: &junk, pts: 0 }).is_ok() {
        let got = decoder.receive();
        assert!(matches!(got, Ok(None) | Err(_)), "junk decoded to a frame");
    }
}
