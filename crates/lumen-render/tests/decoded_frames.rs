//! Feeds frames from lumen-decode's FFmpeg software decoder straight into the presenter, planes and
//! strides as FFmpeg gives them (no repacking), and checks the rendered colours. The fixtures in
//! tests/fixtures/ (see make.sh there) are lossless one-frame streams of four solid 40x24 blocks.
//! Needs a GPU adapter; without one each test prints why and passes (set `LUMEN_REQUIRE_GPU` to fail
//! instead).
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use lumen_decode::{
    Acceleration, Codec, ColorSpace, CpuFrame, CpuLayout, DecodedFrame, DecoderConfig, EncodedFrame,
};
use lumen_render::{ColorMatrix, ColorRange, PixelLayout, Plane, Presenter, YuvFrame};

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const W: u32 = 80;
const H: u32 = 48;

/// The source colour at (x, y), as make.sh draws it (8-bit RGB).
fn colour_at(x: u32, y: u32) -> [u8; 3] {
    match (x < W / 2, y < H / 2) {
        (true, true) => [255, 0, 0],
        (false, true) => [0, 255, 0],
        (true, false) => [0, 0, 255],
        (false, false) => [128, 64, 191],
    }
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        {
            Ok(a) => a,
            Err(e) => return skip(&format!("no wgpu adapter on this machine ({e})")),
        };
    match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) {
        Ok((device, queue)) => Some(Gpu { device, queue }),
        Err(e) => skip(&format!("the wgpu adapter gave no device ({e})")),
    }
}

fn skip(why: &str) -> Option<Gpu> {
    if std::env::var_os("LUMEN_REQUIRE_GPU").is_some() {
        panic!("LUMEN_REQUIRE_GPU is set but {why}");
    }
    eprintln!("SKIP: {why}; decoded frames were not presented");
    None
}

fn fixture(name: &str) -> Vec<u8> {
    // Cargo sets this at run time too; the compiled path may be a checkout that is gone (T92).
    let root = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    let path = format!("{root}/tests/fixtures/{name}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

/// Decodes the one frame of a fixture with the FFmpeg software decoder.
fn decode(codec: Codec, name: &str) -> CpuFrame {
    let mut decoder = lumen_decode::open(DecoderConfig {
        codec,
        acceleration: Acceleration::Software,
    })
    .expect("open software decoder");
    let data = fixture(name);
    decoder
        .send(&EncodedFrame {
            data: &data,
            pts: 0,
        })
        .expect("send");
    let frame = match decoder.receive().expect("receive") {
        Some(f) => f,
        None => {
            decoder.flush().expect("flush");
            decoder
                .receive()
                .expect("receive after flush")
                .expect("a frame")
        }
    };
    match frame {
        DecodedFrame::Cpu(f) => f,
        DecodedFrame::Gpu(_) => panic!("software decode gave a GPU frame"),
    }
}

/// The presenter layout for a decoder layout, with no conversion in between.
fn layout_of(layout: CpuLayout) -> PixelLayout {
    match layout {
        CpuLayout::I420 => PixelLayout::I420,
        CpuLayout::I420P10 => PixelLayout::I420P10,
        CpuLayout::Nv12 => PixelLayout::Nv12,
        CpuLayout::P010 => PixelLayout::P010,
        CpuLayout::I444 => PixelLayout::Yuv444,
        CpuLayout::I444P10 => PixelLayout::Yuv444P10,
    }
}

/// Uploads the decoder's planes as they are and renders them 1:1 into an RGBA8 target.
fn present(gpu: &Gpu, frame: &CpuFrame) -> Vec<[u8; 4]> {
    let (w, h) = (frame.format.width, frame.format.height);
    let planes: Vec<Plane> = frame
        .planes
        .iter()
        .map(|p| Plane {
            data: &p.data,
            stride: p.stride as u32,
        })
        .collect();
    let matrix = match frame.format.color_space {
        ColorSpace::Bt601 => ColorMatrix::Bt601,
        other => {
            assert_eq!(other, ColorSpace::Bt709, "fixture is flagged BT.709");
            ColorMatrix::Bt709
        }
    };
    let range = if frame.format.full_range {
        ColorRange::Full
    } else {
        ColorRange::Limited
    };
    let yuv = YuvFrame {
        width: w,
        height: h,
        layout: layout_of(frame.layout),
        matrix,
        range,
        planes: &planes,
    };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    presenter
        .upload(&yuv)
        .expect("decoded frame is accepted as it is");
    read_back(gpu, &mut presenter, (w, h))
}

fn read_back(gpu: &Gpu, presenter: &mut Presenter, (w, h): (u32, u32)) -> Vec<[u8; 4]> {
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test target"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test readback"),
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    presenter.render(&mut encoder, &view, TARGET_FORMAT, (w, h));
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let bytes = slice.get_mapped_range().expect("mapped readback");
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let o = (y * row + x * 4) as usize;
            pixels.push([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        }
    }
    pixels
}

/// Checks every pixel except the 3 on each side of the edge between blocks (chroma blends across
/// it) and the 2 at each picture border.
fn check_blocks(pixels: &[[u8; 4]], what: &str) {
    let near_edge =
        |v: u32, mid: u32, end: u32| v < 2 || v + 2 >= end || (v + 3 >= mid && v < mid + 3);
    let mut checked = 0;
    for y in 0..H {
        for x in 0..W {
            if near_edge(x, W / 2, W) || near_edge(y, H / 2, H) {
                continue;
            }
            let got = pixels[(y * W + x) as usize];
            let want = colour_at(x, y);
            let diff = (0..3).map(|i| got[i].abs_diff(want[i])).max().unwrap();
            assert!(
                diff <= 3,
                "{what} at ({x},{y}): got {got:?}, want {want:?} (off by {diff})"
            );
            assert_eq!(got[3], 255, "{what} at ({x},{y}): alpha");
            checked += 1;
        }
    }
    assert!(checked > 0);
}

/// Asserts the decoder's planes have the shape FFmpeg software decode gives. Whether FFmpeg pads
/// the rows (stride longer than the row) depends on its alignment for the CPU: on x86 the fixtures'
/// rows are padded, on arm64 a 160-byte I420P10 row already fits. Returns whether every plane is
/// padded.
fn check_planes(frame: &CpuFrame, layout: CpuLayout, bytes_per_sample: usize) -> bool {
    assert_eq!(frame.layout, layout);
    assert_eq!((frame.format.width, frame.format.height), (W, H));
    assert!(!frame.format.full_range, "fixture is limited range");
    assert_eq!(frame.planes.len(), 3);
    let sizes = [(W, H), (W / 2, H / 2), (W / 2, H / 2)];
    for (p, (w, h)) in frame.planes.iter().zip(sizes) {
        assert_eq!((p.width, p.height), (w, h));
        assert!(p.stride >= w as usize * bytes_per_sample);
    }
    frame
        .planes
        .iter()
        .all(|p| p.stride > p.width as usize * bytes_per_sample)
}

/// A copy of `frame` whose rows are each followed by 32 bytes of junk, so the presenter must skip
/// over padding even where FFmpeg gave none.
fn with_padded_rows(frame: &CpuFrame, bytes_per_sample: usize) -> CpuFrame {
    let mut padded = frame.clone();
    for p in &mut padded.planes {
        let row = p.width as usize * bytes_per_sample;
        let stride = row + 32;
        let mut data = vec![0xA5; stride * p.height as usize];
        for y in 0..p.height as usize {
            data[y * stride..y * stride + row]
                .copy_from_slice(&p.data[y * p.stride..y * p.stride + row]);
        }
        p.data = data;
        p.stride = stride;
    }
    padded
}

/// Presents `frame` as FFmpeg gave it and checks the colours; when FFmpeg did not pad its rows,
/// also presents a copy with padded rows, so stride handling is tested on every CPU.
fn present_and_check(
    gpu: &Gpu,
    frame: &CpuFrame,
    padded: bool,
    bytes_per_sample: usize,
    what: &str,
) {
    check_blocks(&present(gpu, frame), what);
    if !padded {
        let strides: Vec<usize> = frame.planes.iter().map(|p| p.stride).collect();
        eprintln!("{what}: FFmpeg strides {strides:?} are not padded; also presenting padded rows");
        let copy = with_padded_rows(frame, bytes_per_sample);
        check_blocks(&present(gpu, &copy), &format!("{what} (padded rows)"));
    }
}

#[test]
fn h264_software_decode_presents_as_i420() {
    let Some(gpu) = gpu() else { return };
    let frame = decode(Codec::H264, "blocks-420.h264");
    let padded = check_planes(&frame, CpuLayout::I420, 1);
    present_and_check(&gpu, &frame, padded, 1, "H.264 yuv420p");
}

#[test]
fn hevc_main10_software_decode_presents_as_i420p10() {
    let Some(gpu) = gpu() else { return };
    let frame = decode(Codec::Hevc, "blocks-420p10.hevc");
    let padded = check_planes(&frame, CpuLayout::I420P10, 2);
    assert_eq!(frame.format.bit_depth, 10);
    present_and_check(&gpu, &frame, padded, 2, "HEVC yuv420p10le");
}
