//! Renders known YUV test patterns offscreen and compares the pixels with the colours they were made
//! from, for each layout, matrix and range. Needs a GPU adapter (a software one such as lavapipe or
//! WARP does); without one each test prints why and passes.

use lumen_render::{
    ColorMatrix, ColorRange, PixelLayout, Plane, Presenter, Rotation, ScalingMode, YuvFrame,
};

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The pattern: a 4x2 grid of 16x16 colour blocks.
const BLOCK: u32 = 16;
const COLOURS: [[f64; 3]; 8] = [
    [1.0, 1.0, 1.0],
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 1.0],
    [0.5, 0.25, 0.75],
];
const W: u32 = BLOCK * 4;
const H: u32 = BLOCK * 2;

fn colour_at(x: u32, y: u32) -> [f64; 3] {
    COLOURS[((y / BLOCK) * 4 + x / BLOCK) as usize]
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
            Err(e) => {
                eprintln!(
                    "SKIP: no wgpu adapter on this machine ({e}); the GPU conversion was not tested"
                );
                return None;
            }
        };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("adapter gives a device");
    Some(Gpu { device, queue })
}

/// Forward conversion R'G'B' -> integer YUV codes, written out independently of the crate.
fn encode(rgb: [f64; 3], matrix: ColorMatrix, range: ColorRange, bits: u32) -> [u16; 3] {
    let (kr, kb) = match matrix {
        ColorMatrix::Bt601 => (0.299, 0.114),
        ColorMatrix::Bt709 => (0.2126, 0.0722),
    };
    let kg = 1.0 - kr - kb;
    let y = kr * rgb[0] + kg * rgb[1] + kb * rgb[2];
    let cb = (rgb[2] - y) / (2.0 * (1.0 - kb));
    let cr = (rgb[0] - y) / (2.0 * (1.0 - kr));
    let step = f64::from(1u32 << (bits - 8));
    let max = f64::from((1u32 << bits) - 1);
    let (yc, cbc, crc) = match range {
        ColorRange::Limited => (
            16.0 * step + 219.0 * step * y,
            128.0 * step + 224.0 * step * cb,
            128.0 * step + 224.0 * step * cr,
        ),
        ColorRange::Full => {
            let mid = f64::from(1u32 << (bits - 1));
            (max * y, mid + max * cb, mid + max * cr)
        }
    };
    [yc, cbc, crc].map(|v| v.round().clamp(0.0, max) as u16)
}

/// Builds the planes of the pattern for `layout`.
fn pattern(layout: PixelLayout, matrix: ColorMatrix, range: ColorRange) -> Vec<Vec<u8>> {
    let bits = layout.bit_depth();
    let word = |v: u16| -> Vec<u8> {
        match layout {
            PixelLayout::Nv12 | PixelLayout::Yuv444 => vec![v as u8],
            PixelLayout::P010 => (v << 6).to_le_bytes().to_vec(),
            PixelLayout::Yuv444P10 => v.to_le_bytes().to_vec(),
        }
    };
    let code = |x, y| encode(colour_at(x, y), matrix, range, bits);
    let mut planes = vec![Vec::new(); layout.plane_count()];
    for y in 0..H {
        for x in 0..W {
            planes[0].extend(word(code(x, y)[0]));
        }
    }
    if layout.is_subsampled() {
        for y in (0..H).step_by(2) {
            for x in (0..W).step_by(2) {
                let c = code(x, y);
                planes[1].extend(word(c[1]));
                planes[1].extend(word(c[2]));
            }
        }
    } else {
        for y in 0..H {
            for x in 0..W {
                let c = code(x, y);
                planes[1].extend(word(c[1]));
                planes[2].extend(word(c[2]));
            }
        }
    }
    planes
}

/// Uploads a frame and renders it into an RGBA8 target of `size`, returning the target's pixels.
fn render(
    gpu: &Gpu,
    presenter: &mut Presenter,
    layout: PixelLayout,
    matrix: ColorMatrix,
    range: ColorRange,
    size: (u32, u32),
) -> Vec<[u8; 4]> {
    let data = pattern(layout, matrix, range);
    let planes: Vec<Plane> = data
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let (w, _, comps) = layout.plane_size(i, W, H);
            Plane {
                data: d,
                stride: w * comps * layout.bytes_per_sample(),
            }
        })
        .collect();
    let frame = YuvFrame {
        width: W,
        height: H,
        layout,
        matrix,
        range,
        planes: &planes,
    };
    presenter.upload(&frame).expect("valid frame");
    read_back(gpu, presenter, size)
}

fn read_back(gpu: &Gpu, presenter: &mut Presenter, size: (u32, u32)) -> Vec<[u8; 4]> {
    read_back_as(gpu, presenter, size, TARGET_FORMAT)
}

fn read_back_as(
    gpu: &Gpu,
    presenter: &mut Presenter,
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
) -> Vec<[u8; 4]> {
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
        format,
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
    presenter.render(&mut encoder, &view, format, (w, h));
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

fn expect_pixel(got: [u8; 4], want: [f64; 3], tolerance: i32, what: &str) {
    let want8 = want.map(|v| (v * 255.0).round() as i32);
    let diff = (0..3)
        .map(|i| (i32::from(got[i]) - want8[i]).abs())
        .max()
        .unwrap();
    assert!(
        diff <= tolerance,
        "{what}: got {got:?}, want {want8:?} (off by {diff}, tolerance {tolerance})"
    );
}

/// Checks the centre of every block.
fn check_blocks(pixels: &[[u8; 4]], what: &str) {
    for by in 0..2 {
        for bx in 0..4 {
            let (x, y) = (bx * BLOCK + BLOCK / 2, by * BLOCK + BLOCK / 2);
            expect_pixel(
                pixels[(y * W + x) as usize],
                colour_at(x, y),
                3,
                &format!("{what} block ({bx},{by})"),
            );
        }
    }
}

#[test]
fn every_layout_matrix_and_range_converts() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    for layout in [
        PixelLayout::Nv12,
        PixelLayout::P010,
        PixelLayout::Yuv444,
        PixelLayout::Yuv444P10,
    ] {
        for matrix in [ColorMatrix::Bt601, ColorMatrix::Bt709] {
            for range in [ColorRange::Limited, ColorRange::Full] {
                let pixels = render(&gpu, &mut presenter, layout, matrix, range, (W, H));
                check_blocks(&pixels, &format!("{layout:?} {matrix:?} {range:?}"));
            }
        }
    }
}

#[test]
fn wrong_matrix_gives_wrong_colours() {
    // Guards the test itself: decoding BT.601 data as BT.709 must visibly miss.
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    let data = pattern(PixelLayout::Yuv444, ColorMatrix::Bt601, ColorRange::Limited);
    let planes: Vec<Plane> = data.iter().map(|d| Plane { data: d, stride: W }).collect();
    let frame = YuvFrame {
        width: W,
        height: H,
        layout: PixelLayout::Yuv444,
        matrix: ColorMatrix::Bt709,
        range: ColorRange::Limited,
        planes: &planes,
    };
    presenter.upload(&frame).unwrap();
    let pixels = read_back(&gpu, &mut presenter, (W, H));
    let green = pixels[((BLOCK / 2) * W + 3 * BLOCK + BLOCK / 2) as usize];
    assert!(
        (i32::from(green[1]) - 255).abs() > 10 || green[0] > 10 || green[2] > 10,
        "{green:?}"
    );
}

#[test]
fn letterbox_fills_bars_with_black() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    // A 64x32 picture in a 64x64 target: rows 0..16 and 48..64 are black, the picture is 1:1 between.
    let pixels = render(
        &gpu,
        &mut presenter,
        PixelLayout::Yuv444,
        ColorMatrix::Bt709,
        ColorRange::Full,
        (W, 64),
    );
    for x in [0, 20, 63] {
        for y in [0, 15, 48, 63] {
            expect_pixel(
                pixels[(y * W + x) as usize],
                [0.0; 3],
                0,
                &format!("bar at ({x},{y})"),
            );
        }
    }
    for by in 0..2 {
        for bx in 0..4 {
            let (x, y) = (bx * BLOCK + BLOCK / 2, by * BLOCK + BLOCK / 2);
            expect_pixel(
                pixels[((y + 16) * W + x) as usize],
                colour_at(x, y),
                3,
                "letterboxed picture",
            );
        }
    }
}

#[test]
fn one_to_one_keeps_sharp_edges() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    let pixels = render(
        &gpu,
        &mut presenter,
        PixelLayout::Yuv444,
        ColorMatrix::Bt709,
        ColorRange::Full,
        (W, H),
    );
    // The pixels on both sides of the white|black block edge at x = 16 are exact, not blended.
    expect_pixel(
        pixels[(8 * W + 15) as usize],
        [1.0; 3],
        1,
        "last white column",
    );
    expect_pixel(
        pixels[(8 * W + 16) as usize],
        [0.0; 3],
        1,
        "first black column",
    );
}

#[test]
fn integer_scaling_doubles_pixels() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    presenter.scaling = ScalingMode::Integer;
    let (tw, th) = (W * 2 + 10, H * 2 + 6);
    let pixels = render(
        &gpu,
        &mut presenter,
        PixelLayout::Yuv444,
        ColorMatrix::Bt709,
        ColorRange::Full,
        (tw, th),
    );
    // Picture at (5, 3), 128x64; the white|black edge lands between x = 5+31 and 5+32, unblended.
    expect_pixel(
        pixels[(10 * tw + 5 + 31) as usize],
        [1.0; 3],
        1,
        "white before edge",
    );
    expect_pixel(
        pixels[(10 * tw + 5 + 32) as usize],
        [0.0; 3],
        1,
        "black after edge",
    );
    expect_pixel(pixels[(10 * tw + 4) as usize], [0.0; 3], 0, "pillar bar");
}

#[test]
fn quarter_turn_rotates_picture() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    presenter.rotation = Rotation::Cw90;
    // Turned clockwise into a H x W target: the screen's top-left shows the picture's bottom-left
    // block, and the screen's top-right shows the picture's top-left block.
    let pixels = render(
        &gpu,
        &mut presenter,
        PixelLayout::Yuv444,
        ColorMatrix::Bt709,
        ColorRange::Full,
        (H, W),
    );
    expect_pixel(
        pixels[(4 * H + 4) as usize],
        colour_at(4, H - 5),
        3,
        "top-left after turn",
    );
    expect_pixel(
        pixels[(4 * H + H - 5) as usize],
        colour_at(4, 4),
        3,
        "top-right after turn",
    );
    expect_pixel(
        pixels[((W - 5) * H + H - 5) as usize],
        colour_at(W - 5, 4),
        3,
        "bottom-right after turn",
    );
}

#[test]
fn srgb_target_keeps_values() {
    // An sRGB target must show the same encoded values as a plain one, not encode them twice.
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    let data = pattern(PixelLayout::Yuv444, ColorMatrix::Bt709, ColorRange::Full);
    let planes: Vec<Plane> = data.iter().map(|d| Plane { data: d, stride: W }).collect();
    let frame = YuvFrame {
        width: W,
        height: H,
        layout: PixelLayout::Yuv444,
        matrix: ColorMatrix::Bt709,
        range: ColorRange::Full,
        planes: &planes,
    };
    presenter.upload(&frame).unwrap();
    let pixels = read_back_as(
        &gpu,
        &mut presenter,
        (W, H),
        wgpu::TextureFormat::Rgba8UnormSrgb,
    );
    check_blocks(&pixels, "sRGB target");
}
