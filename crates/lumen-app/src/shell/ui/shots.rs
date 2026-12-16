//! Test helpers for lumen's own screens: lay a screen out on a phone-sized screen and get every widget's
//! rectangle, and draw it offscreen with egui-wgpu into a picture for a look check by eye.

use egui::epaint::MarginF32;

use crate::snapshot::RgbPicture;

/// An iPhone 16-sized screen in portrait (points).
pub const PHONE: egui::Vec2 = egui::vec2(393.0, 852.0);
/// Its status bar and Dynamic Island inset, and the home indicator.
pub const PHONE_INSETS: MarginF32 = MarginF32 {
    top: 59.0,
    left: 0.0,
    right: 0.0,
    bottom: 34.0,
};

fn input(size: egui::Vec2, time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    input_with(size, default_insets(size), time, events)
}

/// A phone's insets when the screen is narrower than 600 points, else none.
fn default_insets(size: egui::Vec2) -> Option<MarginF32> {
    (size.x < 600.0).then_some(PHONE_INSETS)
}

fn input_with(
    size: egui::Vec2,
    insets: Option<MarginF32>,
    time: f64,
    events: Vec<egui::Event>,
) -> egui::RawInput {
    egui::RawInput {
        time: Some(time),
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        safe_area_insets: insets.map(egui::SafeAreaInsets),
        events,
        ..Default::default()
    }
}

/// Runs `add` for three passes on a `size` screen (a phone's insets when narrower than 600 points) inside its
/// safe area, and returns every widget's rectangle from the last one, and the safe area.
pub fn lay_out(
    size: egui::Vec2,
    mut add: impl FnMut(&mut egui::Ui),
) -> (Vec<egui::Rect>, egui::Rect) {
    let ctx = egui::Context::default();
    for i in 0..3 {
        ctx.run_ui(input(size, f64::from(i), vec![]), |ui| {
            crate::shell::safe_area::inside(ui, |ui| add(ui));
        })
        .drop_without_applying_deltas();
    }
    // The root Ui covers the whole screen, safe area or not; everything drawn is in its children.
    let root = egui::ViewportId::ROOT.root_ui_id();
    let rects = ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, w)| w.iter().filter(|w| w.id != root).map(|w| w.rect))
            .filter(|r| r.width() > 0.0 && r.height() > 0.0)
            .collect()
    });
    (rects, ctx.content_rect())
}

/// Every rectangle lies inside `safe`.
pub fn assert_inside(rects: &[egui::Rect], safe: egui::Rect) {
    assert!(!rects.is_empty());
    for r in rects {
        assert!(
            safe.expand(0.5).contains_rect(*r),
            "{r:?} is outside the safe area {safe:?}"
        );
    }
}

/// A tap at `pos`: press and release, as one frame's events.
pub fn tap(pos: egui::Pos2) -> Vec<egui::Event> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![egui::Event::PointerMoved(pos), button(true), button(false)]
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// A wgpu device for offscreen pictures. Needs a GPU (or a software adapter).
pub fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("a wgpu adapter");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("a wgpu device");
    Gpu { device, queue }
}

impl Gpu {
    /// A device and queue someone else made (the phone layout check's own).
    pub fn from_parts(device: &wgpu::Device, queue: &wgpu::Queue) -> Gpu {
        Gpu {
            device: device.clone(),
            queue: queue.clone(),
        }
    }
}

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Runs `add` for one frame per entry of `frames` (its events; a second a frame, so animations are over) on a
/// `size` screen, inside a CentralPanel and the safe area, and draws the last frame.
pub fn draw(
    gpu: &Gpu,
    size: egui::Vec2,
    frames: &[Vec<egui::Event>],
    add: impl FnMut(&mut egui::Ui),
) -> RgbPicture {
    draw_in(gpu, size, default_insets(size), frames, add)
}

/// [`draw`] with the safe area's `insets` (points) given.
pub fn draw_in(
    gpu: &Gpu,
    size: egui::Vec2,
    insets: Option<MarginF32>,
    frames: &[Vec<egui::Event>],
    mut add: impl FnMut(&mut egui::Ui),
) -> RgbPicture {
    let ctx = egui::Context::default();
    let mut output: Option<egui::FullOutput> = None;
    let mut textures = Vec::new();
    for (i, events) in frames.iter().enumerate() {
        let mut out = ctx.run_ui(input_with(size, insets, i as f64, events.clone()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                crate::shell::safe_area::inside(ui, |ui| add(ui));
            });
        });
        textures.push(std::mem::take(&mut out.textures_delta));
        output = Some(out);
    }
    let output = output.expect("one frame at least");
    let mut renderer =
        egui_wgpu::Renderer::new(&gpu.device, FORMAT, egui_wgpu::RendererOptions::default());
    for mut frame in textures {
        for (id, deltas) in frame.set.drain() {
            for delta in &deltas {
                renderer.update_texture(&gpu.device, &gpu.queue, id, delta);
            }
        }
        frame.clear();
    }
    let ppp = output.pixels_per_point;
    let jobs = ctx.tessellate(output.shapes, ppp);
    let (w, h) = ((size.x * ppp) as u32, (size.y * ppp) as u32);
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [w, h],
        pixels_per_point: ppp,
    };
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui shot"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui shot readback"),
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let extra = renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, &jobs, &screen);
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut pass = pass.forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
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
    gpu.queue
        .submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let bytes = slice.get_mapped_range().expect("mapped readback");
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let o = (y * row + x * 4) as usize;
            data.extend_from_slice(&bytes[o..o + 3]);
        }
    }
    RgbPicture {
        width: w,
        height: h,
        data,
    }
}

/// Where pictures go: `LUMEN_SHOT_DIR`, else `target/ui-shots`.
pub fn shot_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var_os("LUMEN_SHOT_DIR").unwrap_or_else(|| "target/ui-shots".into()),
    )
}
