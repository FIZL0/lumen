//! The live check's saved frame: YUV to RGB, the blank-picture test, and the PNG file.

use lumen_app::snapshot::{BLANK_SPREAD, is_blank, luma_spread, to_rgb, write_png};
use lumen_decode::{ChromaFormat, ColorSpace, CpuFrame, CpuLayout, CpuPlane, FrameFormat};

/// A limited-range BT.709 I420 frame, black with a white square in the top-left quarter.
fn frame(width: u32, height: u32, square: bool) -> CpuFrame {
    let mut y = vec![16u8; (width * height) as usize];
    if square {
        for row in 0..height / 2 {
            for col in 0..width / 2 {
                y[(row * width + col) as usize] = 235;
            }
        }
    }
    let chroma = |_| CpuPlane {
        data: vec![128u8; (width / 2 * height / 2) as usize],
        stride: (width / 2) as usize,
        width: width / 2,
        height: height / 2,
    };
    CpuFrame {
        format: FrameFormat {
            width,
            height,
            chroma: ChromaFormat::Yuv420,
            bit_depth: 8,
            color_space: ColorSpace::Bt709,
            full_range: false,
        },
        layout: CpuLayout::I420,
        planes: vec![
            CpuPlane {
                data: y,
                stride: width as usize,
                width,
                height,
            },
            chroma(1),
            chroma(2),
        ],
        pts: None,
    }
}

#[test]
fn converts_black_and_white() {
    let rgb = to_rgb(&frame(8, 4, true));
    assert_eq!((rgb.width, rgb.height, rgb.data.len()), (8, 4, 8 * 4 * 3));
    assert_eq!(rgb.pixel(0, 0), [255, 255, 255]);
    assert_eq!(rgb.pixel(7, 3), [0, 0, 0]);
}

#[test]
fn a_flat_picture_is_blank() {
    let flat = to_rgb(&frame(16, 16, false));
    assert_eq!(luma_spread(&flat), 0.0);
    assert!(is_blank(&flat));
    let desktop = to_rgb(&frame(16, 16, true));
    assert!(luma_spread(&desktop) > BLANK_SPREAD);
    assert!(!is_blank(&desktop));
}

#[test]
fn writes_a_png_that_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("frame.png");
    let rgb = to_rgb(&frame(8, 4, true));
    write_png(&rgb, &path).unwrap();
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!((info.width, info.height), (8, 4));
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(&buf[..info.buffer_size()], rgb.data.as_slice());
}
