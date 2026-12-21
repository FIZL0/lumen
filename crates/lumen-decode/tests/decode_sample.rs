//! Decodes the committed one-frame samples in tests/fixtures/video/ and checks size and pixels.
//! The samples hold four quadrants: luma 40 left / 200 right, Cb 90 top / 160 bottom, Cr 200 left /
//! 60 right (see tests/fixtures/video/make.sh).
#![cfg(all(feature = "ffmpeg", not(any(target_os = "ios", target_os = "android"))))]

use lumen_decode::{
    Acceleration, ChromaFormat, Codec, CpuFrame, CpuLayout, DecodedFrame, DecoderConfig,
    EncodedFrame, VideoDecoder,
};

fn fixture(name: &str) -> Vec<u8> {
    // Cargo sets this at run time too; the compiled path may be a checkout that is gone (T92).
    let root = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    let path = format!("{root}/../../tests/fixtures/video/{name}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// Sends the whole sample as one access unit and returns the one frame it holds.
fn decode_one(decoder: &mut dyn VideoDecoder, data: &[u8]) -> DecodedFrame {
    decoder.send(&EncodedFrame { data, pts: 7 }).expect("send");
    if let Some(frame) = decoder.receive().expect("receive") {
        return frame;
    }
    decoder.flush().expect("flush");
    decoder
        .receive()
        .expect("receive after flush")
        .expect("a frame")
}

fn assert_near(got: u16, want: u16, what: &str) {
    assert!(got.abs_diff(want) <= 2, "{what}: got {got}, want {want}");
}

/// Checks the quadrant values. `cs` is the chroma subsampling factor (1 or 2).
fn check_quadrants(frame: &CpuFrame, cs: u32) {
    assert_near(frame.sample(0, 16, 16), 40, "Y top-left");
    assert_near(frame.sample(0, 48, 48), 200, "Y bottom-right");
    assert_near(frame.sample(1, 16 / cs, 16 / cs), 90, "Cb top-left");
    assert_near(frame.sample(1, 48 / cs, 48 / cs), 160, "Cb bottom-right");
    assert_near(frame.sample(2, 16 / cs, 48 / cs), 200, "Cr bottom-left");
    assert_near(frame.sample(2, 48 / cs, 16 / cs), 60, "Cr top-right");
}

fn software(codec: Codec) -> Box<dyn VideoDecoder> {
    let d = lumen_decode::open(DecoderConfig {
        codec,
        acceleration: Acceleration::Software,
    })
    .expect("open");
    assert!(!d.is_hardware());
    d
}

#[test]
fn hevc_444_decodes_in_software() {
    let mut decoder = software(Codec::Hevc);
    let DecodedFrame::Cpu(frame) = decode_one(decoder.as_mut(), &fixture("quadrants-444.hevc"))
    else {
        panic!("software decode gave a GPU frame");
    };
    assert_eq!((frame.format.width, frame.format.height), (64, 64));
    assert_eq!(frame.format.chroma, ChromaFormat::Yuv444);
    assert_eq!(frame.format.bit_depth, 8);
    assert_eq!(frame.layout, CpuLayout::I444);
    assert_eq!(frame.planes.len(), 3);
    assert_eq!((frame.planes[1].width, frame.planes[1].height), (64, 64));
    assert!(!frame.format.full_range);
    assert_eq!(frame.pts, Some(7));
    check_quadrants(&frame, 1);
}

/// A 4:4:4 Stream's decoder (Acceleration::Auto): hardware where the device decodes 4:4:4, its packed
/// download unpacked to planar 4:4:4, software otherwise. Either way the picture comes out the same.
#[test]
fn hevc_444_decodes_with_the_best_decoder() {
    let mut decoder = lumen_decode::open(DecoderConfig {
        codec: Codec::Hevc,
        acceleration: Acceleration::Auto,
    })
    .expect("open");
    let frame = decode_one(decoder.as_mut(), &fixture("quadrants-444.hevc"));
    eprintln!("decoded by {}", decoder.backend());
    let frame = frame.into_cpu().expect("download");
    assert_eq!((frame.format.width, frame.format.height), (64, 64));
    assert_eq!(frame.format.chroma, ChromaFormat::Yuv444);
    assert_eq!(frame.layout, CpuLayout::I444);
    check_quadrants(&frame, 1);
}

#[test]
fn h264_420_decodes_in_software() {
    let mut decoder = software(Codec::H264);
    let DecodedFrame::Cpu(frame) = decode_one(decoder.as_mut(), &fixture("quadrants-420.h264"))
    else {
        panic!("software decode gave a GPU frame");
    };
    assert_eq!((frame.format.width, frame.format.height), (64, 64));
    assert_eq!(frame.format.chroma, ChromaFormat::Yuv420);
    assert_eq!(frame.format.bit_depth, 8);
    assert_eq!(frame.layout, CpuLayout::I420);
    assert_eq!((frame.planes[1].width, frame.planes[1].height), (32, 32));
    check_quadrants(&frame, 2);
}

#[test]
fn garbage_is_an_error_or_no_frame() {
    let mut decoder = software(Codec::H264);
    let junk = [0u8, 0, 0, 1, 0x65, 0xff, 0x00, 0x13];
    let sent = decoder.send(&EncodedFrame {
        data: &junk,
        pts: 0,
    });
    if sent.is_ok() {
        let got = decoder.receive();
        assert!(matches!(got, Ok(None) | Err(_)), "junk decoded to a frame");
    }
}

/// Hardware decode, when this machine has it (VA-API on Linux, D3D11VA on Windows). Skips with a
/// message otherwise; set LUMEN_REQUIRE_HWDEC=1 to make a missing device fail instead.
#[test]
fn h264_decodes_in_hardware_when_available() {
    let decoder = lumen_decode::open(DecoderConfig {
        codec: Codec::H264,
        acceleration: Acceleration::Hardware,
    });
    let mut decoder = match decoder {
        Ok(d) => d,
        Err(e) => {
            assert!(
                std::env::var_os("LUMEN_REQUIRE_HWDEC").is_none(),
                "LUMEN_REQUIRE_HWDEC is set but: {e}"
            );
            eprintln!("SKIP: no hardware decoder here ({e})");
            return;
        }
    };
    assert!(decoder.is_hardware());
    let frame = decode_one(decoder.as_mut(), &fixture("quadrants-420.h264"));
    let (w, h) = (frame.format().width, frame.format().height);
    assert_eq!((w, h), (64, 64));
    if let DecodedFrame::Gpu(g) = &frame {
        assert!(g.surface.raw_surface().is_some());
    }
    let cpu = frame.into_cpu().expect("download");
    let cs = if cpu.format.chroma == ChromaFormat::Yuv420 {
        2
    } else {
        1
    };
    check_quadrants(&cpu, cs);
}
