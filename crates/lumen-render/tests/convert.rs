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
            Err(e) => return skip(&format!("no wgpu adapter on this machine ({e})")),
        };
    match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) {
        Ok((device, queue)) => Some(Gpu { device, queue }),
        Err(e) => skip(&format!("the wgpu adapter gave no device ({e})")),
    }
}

/// Skips a GPU test with a message (shown with `--nocapture`), or fails it when the
/// `LUMEN_REQUIRE_GPU` environment variable is set, so a machine that must test the GPU path cannot
/// pass by skipping.
fn skip(why: &str) -> Option<Gpu> {
    if std::env::var_os("LUMEN_REQUIRE_GPU").is_some() {
        panic!("LUMEN_REQUIRE_GPU is set but {why}");
    }
    eprintln!("SKIP: {why}; the GPU conversion was not tested");
    None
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
            PixelLayout::Nv12 | PixelLayout::Yuv444 | PixelLayout::I420 => vec![v as u8],
            PixelLayout::P010 => (v << 6).to_le_bytes().to_vec(),
            PixelLayout::Yuv444P10 | PixelLayout::I420P10 => v.to_le_bytes().to_vec(),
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
                // Interleaved Cb,Cr in plane 1 (NV12, P010), or Cb in 1 and Cr in 2 (I420).
                let cr_plane = if layout.is_interleaved() { 1 } else { 2 };
                planes[1].extend(word(c[1]));
                planes[cr_plane].extend(word(c[2]));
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
        PixelLayout::I420,
        PixelLayout::I420P10,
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

/// The picture pixel that a screen pixel shows, for a 1:1 picture turned by `rotation`.
fn source_of(rotation: Rotation, sx: u32, sy: u32) -> (u32, u32) {
    match rotation {
        Rotation::None => (sx, sy),
        Rotation::Cw90 => (sy, H - 1 - sx),
        Rotation::Half => (W - 1 - sx, H - 1 - sy),
        Rotation::Ccw90 => (W - 1 - sy, sx),
    }
}

fn check_rotated(pixels: &[[u8; 4]], rotation: Rotation, (tw, th): (u32, u32)) {
    let near_edge = |v: u32| v % BLOCK < 2 || v % BLOCK >= BLOCK - 2;
    for sy in (0..th).step_by(3) {
        for sx in (0..tw).step_by(3) {
            let (x, y) = source_of(rotation, sx, sy);
            if near_edge(x) || near_edge(y) {
                continue;
            }
            expect_pixel(
                pixels[(sy * tw + sx) as usize],
                colour_at(x, y),
                3,
                &format!("{rotation:?} screen ({sx},{sy}) shows picture ({x},{y})"),
            );
        }
    }
}

#[test]
fn every_rotation_turns_the_picture() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    for rotation in [
        Rotation::None,
        Rotation::Cw90,
        Rotation::Half,
        Rotation::Ccw90,
    ] {
        presenter.rotation = rotation;
        let size = if rotation.is_quarter() {
            (H, W)
        } else {
            (W, H)
        };
        let pixels = render(
            &gpu,
            &mut presenter,
            PixelLayout::Yuv444,
            ColorMatrix::Bt709,
            ColorRange::Full,
            size,
        );
        check_rotated(&pixels, rotation, size);
    }
}

#[test]
fn auto_rotate_turns_landscape_for_a_portrait_window() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    presenter.auto_rotate = true;
    let pixels = render(
        &gpu,
        &mut presenter,
        PixelLayout::Yuv444,
        ColorMatrix::Bt709,
        ColorRange::Full,
        (H, W),
    );
    check_rotated(&pixels, Rotation::Cw90, (H, W));
}

/// 4:2:0 chroma is sited left and vertically between luma rows: the chroma sample (i, j) sits at
/// luma (2i, 2j + 0.5). With Cb stepping from 64 to 192 at chroma column 8 and row 8, the luma pixels
/// around the step must show the interpolated values, which nearest chroma would not give.
#[test]
fn chroma_420_is_interpolated_at_the_right_site() {
    let Some(gpu) = gpu() else { return };
    let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
    let (matrix, range) = (ColorMatrix::Bt709, ColorRange::Full);
    let (cw, ch) = (W / 2, H / 2);
    // Horizontal step in the first picture, vertical step in the second.
    for vertical in [false, true] {
        let y = vec![128u8; (W * H) as usize];
        let mut uv = Vec::new();
        for j in 0..ch {
            for i in 0..cw {
                let k = if vertical { j } else { i };
                uv.push(if k < 8 { 64u8 } else { 192 });
                uv.push(128);
            }
        }
        let planes = [
            Plane {
                data: &y,
                stride: W,
            },
            Plane {
                data: &uv,
                stride: W,
            },
        ];
        let frame = YuvFrame {
            width: W,
            height: H,
            layout: PixelLayout::Nv12,
            matrix,
            range,
            planes: &planes,
        };
        presenter.upload(&frame).unwrap();
        let pixels = read_back(&gpu, &mut presenter, (W, H));
        let expect = |cb: f64| {
            let c = lumen_render::yuv_to_rgb(matrix, range, 8, 128, cb.round() as u16, 128);
            [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
        };
        // Luma position along the step, and the Cb it must show.
        let cases: &[(u32, f64)] = if vertical {
            // Row 15 -> chroma row 7.25, row 16 -> 7.75, row 14 -> 6.75 (still 64), row 18 -> 8.75.
            &[(14, 64.0), (15, 96.0), (16, 160.0), (18, 192.0)]
        } else {
            // Column 14 -> chroma column 7, 15 -> 7.5, 16 -> 8.
            &[(14, 64.0), (15, 128.0), (16, 192.0)]
        };
        for &(pos, cb) in cases {
            let (x, yy) = if vertical { (20, pos) } else { (pos, 20) };
            expect_pixel(
                pixels[(yy * W + x) as usize],
                expect(cb),
                2,
                &format!(
                    "{} step at luma {pos}: Cb {cb}",
                    if vertical { "vertical" } else { "horizontal" }
                ),
            );
        }
    }
}
