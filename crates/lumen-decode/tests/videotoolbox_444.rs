//! VideoToolbox keeps the chroma of a 4:4:4 HEVC picture (B106: it was asked for 4:2:0 pictures whatever the
//! stream held, and halved the colour detail). Runs where VideoToolbox is: macOS, and the iOS Simulator, so the
//! samples are built in rather than read from the checkout.
#![cfg(any(target_os = "macos", target_os = "ios"))]

use lumen_decode::{
    Acceleration, ChromaFormat, Codec, CpuFrame, CpuLayout, DecoderConfig, EncodedFrame,
};

/// Decodes the one picture in `data` with VideoToolbox, or `None` where it has no HEVC decoder.
fn decode(data: &[u8]) -> Option<CpuFrame> {
    let mut decoder = match lumen_decode::open(DecoderConfig {
        codec: Codec::Hevc,
        acceleration: Acceleration::Hardware,
    }) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("SKIP: no VideoToolbox HEVC decoder here ({e})");
            return None;
        }
    };
    assert_eq!(decoder.backend(), "videotoolbox");
    decoder.send(&EncodedFrame { data, pts: 7 }).expect("send");
    decoder.flush().expect("flush");
    let frame = decoder.receive().expect("receive").expect("a picture");
    // The picture says what it holds before it is copied out too.
    assert_eq!(frame.format().chroma, ChromaFormat::Yuv444);
    Some(frame.into_cpu().expect("download"))
}

/// The four quadrants of tests/fixtures/video/make.sh, each value times `scale`. Also reads each side of the
/// middle, where halved chroma would have mixed the two colours.
fn check(frame: &CpuFrame, scale: u16) {
    assert_eq!((frame.format.width, frame.format.height), (64, 64));
    assert_eq!(frame.format.chroma, ChromaFormat::Yuv444);
    assert_eq!(frame.planes.len(), 3);
    for plane in &frame.planes {
        assert_eq!((plane.width, plane.height), (64, 64));
    }
    for (x, y) in [(16, 16), (48, 16), (16, 48), (48, 48), (31, 31), (32, 32)] {
        let want = [
            if x < 32 { 40 } else { 200 },
            if y < 32 { 90 } else { 160 },
            if x < 32 { 200 } else { 60 },
        ];
        for (component, want) in want.into_iter().enumerate() {
            let got = frame.sample(component, x, y);
            assert!(
                got.abs_diff(want * scale) <= 2 * scale,
                "component {component} at {x},{y}: got {got}, want {}",
                want * scale
            );
        }
    }
}

#[test]
fn an_8_bit_444_picture_keeps_its_chroma() {
    let data = include_bytes!("../../../tests/fixtures/video/quadrants-444.hevc");
    if let Some(frame) = decode(data) {
        assert_eq!(frame.format.bit_depth, 8);
        assert_eq!(frame.layout, CpuLayout::I444);
        check(&frame, 1);
    }
}

#[test]
fn a_10_bit_444_picture_keeps_its_chroma_and_depth() {
    let data = include_bytes!("../../../tests/fixtures/video/quadrants-444-10.hevc");
    if let Some(frame) = decode(data) {
        assert_eq!(frame.format.bit_depth, 10);
        assert_eq!(frame.layout, CpuLayout::I444P10);
        check(&frame, 4);
    }
}
