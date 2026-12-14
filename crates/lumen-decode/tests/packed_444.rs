//! The packed 4:4:4 layouts hardware decoders hand back (VA-API XYUV/Y410, D3D11 AYUV/Y410, downloaded by
//! FFmpeg as vuyx, vuya and xv30le) unpack into planar 4:4:4 that lumen-render draws.

use lumen_decode::packed::Packed444;
use lumen_decode::{ChromaFormat, ColorSpace, CpuFrame, CpuLayout, FrameFormat};

/// A frame around unpacked planes, to read them back with `CpuFrame::sample`.
fn frame(layout: CpuLayout, planes: Vec<lumen_decode::CpuPlane>, w: u32, h: u32) -> CpuFrame {
    CpuFrame {
        format: FrameFormat {
            width: w,
            height: h,
            chroma: ChromaFormat::Yuv444,
            bit_depth: if layout == CpuLayout::I444 { 8 } else { 10 },
            color_space: ColorSpace::Bt709,
            full_range: false,
        },
        layout,
        planes,
        pts: None,
    }
}

#[test]
fn ffmpeg_names_map_to_the_packed_layouts() {
    assert_eq!(Packed444::from_ffmpeg_name("vuyx"), Some(Packed444::Vuyx));
    assert_eq!(Packed444::from_ffmpeg_name("vuya"), Some(Packed444::Vuyx));
    assert_eq!(Packed444::from_ffmpeg_name("xv30le"), Some(Packed444::Xv30));
    assert_eq!(Packed444::from_ffmpeg_name("nv12"), None);
    assert_eq!(Packed444::from_ffmpeg_name("yuv444p"), None);
    assert_eq!(Packed444::Vuyx.cpu_layout(), CpuLayout::I444);
    assert_eq!(Packed444::Xv30.cpu_layout(), CpuLayout::I444P10);
}

/// 8 bit: VA-API XYUV and D3D11 AYUV, bytes V, U, Y, A. Rows carry padding past the last pixel, and the
/// last row ends right after it.
#[test]
fn vuyx_unpacks_into_i444() {
    let (w, h, stride) = (3u32, 2u32, 16usize);
    let mut data = vec![0xEEu8; stride + w as usize * 4];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let n = (y * 3 + x) as u8;
            let o = y * stride + x * 4;
            // V, U, Y, alpha (or padding, which is dropped).
            data[o..o + 4].copy_from_slice(&[200 + n, 100 + n, 10 + n, 0xFF]);
        }
    }
    let planes = Packed444::Vuyx.unpack(&data, stride, w, h);
    assert_eq!(planes.len(), 3);
    for p in &planes {
        assert_eq!((p.width, p.height, p.stride), (w, h, w as usize));
    }
    let f = frame(CpuLayout::I444, planes, w, h);
    for y in 0..h {
        for x in 0..w {
            let n = (y * 3 + x) as u16;
            assert_eq!(f.sample(0, x, y), 10 + n, "Y at {x},{y}");
            assert_eq!(f.sample(1, x, y), 100 + n, "Cb at {x},{y}");
            assert_eq!(f.sample(2, x, y), 200 + n, "Cr at {x},{y}");
        }
    }
}

/// 10 bit: VA-API and D3D11 Y410, one little-endian word per pixel, U in bits 0-9, Y in 10-19, V in
/// 20-29, the top two bits padding (set here, and dropped).
#[test]
fn xv30_unpacks_into_i444p10() {
    let (w, h, stride) = (2u32, 2u32, 12usize);
    let mut data = vec![0u8; stride + w as usize * 4];
    let pixel = |x: u32, y: u32| (64 + x + 2 * y, 512 + x * 3 + y, 1023 - x - y * 4);
    for y in 0..h {
        for x in 0..w {
            let (yy, u, v) = pixel(x, y);
            let word = 0b11 << 30 | v << 20 | yy << 10 | u;
            let o = y as usize * stride + x as usize * 4;
            data[o..o + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
    let planes = Packed444::Xv30.unpack(&data, stride, w, h);
    for p in &planes {
        assert_eq!((p.width, p.height, p.stride), (w, h, w as usize * 2));
    }
    let f = frame(CpuLayout::I444P10, planes, w, h);
    for y in 0..h {
        for x in 0..w {
            let (yy, u, v) = pixel(x, y);
            assert_eq!(u32::from(f.sample(0, x, y)), yy, "Y at {x},{y}");
            assert_eq!(u32::from(f.sample(1, x, y)), u, "Cb at {x},{y}");
            assert_eq!(u32::from(f.sample(2, x, y)), v, "Cr at {x},{y}");
        }
    }
}
