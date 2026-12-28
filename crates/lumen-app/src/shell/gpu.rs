//! The window's GPU side: the wgpu surface, lumen-render's presenter for the Stream and egui's renderer for
//! the screens and overlays drawn over it.

use std::sync::Arc;

use lumen_decode::{ColorSpace, CpuFrame, CpuLayout};
use lumen_render::{ColorMatrix, ColorRange, PixelLayout, Plane, Presenter, YuvFrame};
use winit::window::Window;

pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    /// None while the window is gone (Android, between `suspended` and `resumed`): see [`Gpu::close_surface`].
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pub presenter: Presenter,
    egui: egui_wgpu::Renderer,
    /// Take a picture of the next frame drawn, for [`Gpu::take_picture`] (the UI lab's prompt box files it).
    pub capture_next: bool,
    picture: Option<crate::snapshot::RgbPicture>,
}

impl Gpu {
    pub fn new(window: Arc<Window>) -> Result<Gpu, String> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("wgpu surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
        // Says which GPU, or software renderer such as WARP, lumen draws with.
        let info = adapter.get_info();
        tracing::info!("GPU adapter: {} ({:?}, {:?})", info.name, info.backend, info.device_type);
        // wgpu's default limits, lowered to what the adapter has: some GPUs (the iOS Simulator's Metal, older
        // phones) fall short of a default (e.g. 15 inter-stage shader variables, not 16), and the presenter
        // and egui need far less.
        let descriptor = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::default().or_worse_values_from(&adapter.limits()),
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(|e| format!("GPU device: {e}"))?;
        let caps = surface.get_capabilities(&adapter);
        let format = surface_format(&caps.formats).ok_or("the surface has no format")?;
        // Mailbox shows the newest frame without tearing or a queue of old ones; Fifo is always there.
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            desired_maximum_frame_latency: frame_latency(present_mode),
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        #[cfg(target_os = "ios")]
        super::screen_time::watch(&surface);
        let presenter = Presenter::new(&device, &queue);
        let egui = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        Ok(Gpu {
            instance,
            adapter,
            surface: Some(surface),
            device,
            queue,
            config,
            presenter,
            egui,
            capture_next: false,
            picture: None,
        })
    }

    /// The picture of the frame drawn after [`Gpu::capture_next`] was set, once it is there.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub fn take_picture(&mut self) -> Option<crate::snapshot::RgbPicture> {
        self.picture.take()
    }

    /// Lets the surface go with the window it was made for (Android takes the native window away in the
    /// background). Everything else stays: egui's textures (its font atlas is sent once, so a new renderer would
    /// draw nothing but the background, B74) and the presenter with its picture, rotation and zoom.
    pub fn close_surface(&mut self) {
        self.surface = None;
    }

    /// Makes a surface for `window` (the one Android gives back after [`Gpu::close_surface`]), with the same
    /// format, so the kept renderers fit it. An error when the new surface cannot take that format: then the
    /// caller makes a whole new [`Gpu`].
    pub fn reopen(&mut self, window: Arc<Window>) -> Result<(), String> {
        let size = window.inner_size();
        let surface = self
            .instance
            .create_surface(window)
            .map_err(|e| format!("wgpu surface: {e}"))?;
        let caps = surface.get_capabilities(&self.adapter);
        if !caps.formats.contains(&self.config.format) {
            return Err(format!(
                "the new surface has no {:?} format",
                self.config.format
            ));
        }
        if !caps.present_modes.contains(&self.config.present_mode) {
            self.config.present_mode = wgpu::PresentMode::Fifo;
            self.config.desired_maximum_frame_latency = frame_latency(wgpu::PresentMode::Fifo);
        }
        if !caps.alpha_modes.contains(&self.config.alpha_mode) {
            self.config.alpha_mode = caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        }
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        surface.configure(&self.device, &self.config);
        #[cfg(target_os = "ios")]
        super::screen_time::watch(&surface);
        self.surface = Some(surface);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Uploads a decoded frame for the next [`Gpu::render`].
    pub fn upload(&mut self, frame: &CpuFrame) -> Result<(), String> {
        let planes: Vec<Plane> = frame
            .planes
            .iter()
            .map(|p| Plane {
                data: &p.data,
                stride: p.stride as u32,
            })
            .collect();
        let yuv = YuvFrame {
            width: frame.format.width,
            height: frame.format.height,
            layout: pixel_layout(frame.layout),
            matrix: match frame.format.color_space {
                ColorSpace::Bt601 => ColorMatrix::Bt601,
                _ => ColorMatrix::Bt709,
            },
            range: if frame.format.full_range {
                ColorRange::Full
            } else {
                ColorRange::Limited
            },
            planes: &planes,
        };
        self.presenter.upload(&yuv).map_err(|e| e.to_string())
    }

    /// Draws the Stream picture (when `stream` is true and a frame was uploaded, else black) and egui's output
    /// over it, and presents. `false` when no surface texture came, so nothing was presented.
    pub fn render(
        &mut self,
        stream: bool,
        egui_ctx: &egui::Context,
        mut output: egui::FullOutput,
        pixels_per_point: f32,
    ) -> bool {
        // egui's texture changes apply even when no surface texture comes this time (they must never be dropped).
        let mut textures = std::mem::take(&mut output.textures_delta);
        for (id, deltas) in textures.set.drain() {
            for delta in &deltas {
                self.egui
                    .update_texture(&self.device, &self.queue, id, delta);
            }
        }
        let presented = self.draw(stream, egui_ctx, output.shapes, pixels_per_point);
        for id in textures.free.drain() {
            self.egui.free_texture(&id);
        }
        presented
    }

    fn draw(
        &mut self,
        stream: bool,
        egui_ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        pixels_per_point: f32,
    ) -> bool {
        let Some(surface) = &self.surface else {
            return false;
        };
        let texture = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.config);
                return false;
            }
            other => {
                tracing::debug!("surface texture: {other:?}");
                return false;
            }
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumen frame"),
            });
        let size = self.size();
        if stream {
            self.presenter
                .render(&mut encoder, &view, self.config.format, size);
        }

        let jobs = egui_ctx.tessellate(shapes, pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point,
        };
        let extra =
            self.egui
                .update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen);
        self.egui_pass(&mut encoder, &view, stream, &jobs, &screen);
        // A surface format with no known pixel layout gives no picture.
        let capture = (std::mem::take(&mut self.capture_next) && pixel_bytes(self.config.format).is_some())
            .then(|| self.capture(&mut encoder, stream, &jobs, &screen));
        self.queue
            .submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
        self.queue.present(texture);
        if let Some((buffer, row)) = capture {
            self.picture = read_picture(&self.device, &buffer, row, size, self.config.format);
        }
        true
    }

    /// egui's shapes over what `view` holds (the Stream picture when `stream`, else it is cleared first).
    fn egui_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        stream: bool,
        jobs: &[egui::ClippedPrimitive],
        screen: &egui_wgpu::ScreenDescriptor,
    ) {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if stream {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.07,
                            g: 0.07,
                            b: 0.08,
                            a: 1.0,
                        })
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut pass = pass.forget_lifetime();
        self.egui.render(&mut pass, jobs, screen);
    }

    /// Draws the same frame again into a texture of its own and copies it to a buffer to read: (buffer, bytes a row).
    fn capture(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        stream: bool,
        jobs: &[egui::ClippedPrimitive],
        screen: &egui_wgpu::ScreenDescriptor,
    ) -> (wgpu::Buffer, u32) {
        let size = self.size();
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("window picture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        if stream {
            self.presenter.render(encoder, &view, self.config.format, size);
        }
        self.egui_pass(encoder, &view, stream, jobs, screen);
        let bytes = pixel_bytes(self.config.format).unwrap_or(4);
        let row = (size.0 * bytes).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("window picture readback"),
            size: u64::from(row * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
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
            extent,
        );
        (buffer, row)
    }
}

/// The captured frame in `buffer` as RGB, the channel order taken from the surface format (BGRA or RGBA).
fn read_picture(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    row: u32,
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
) -> Option<crate::snapshot::RgbPicture> {
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
    let bytes = slice.get_mapped_range().ok()?;
    use wgpu::TextureFormat as F;
    let size = pixel_bytes(format)?;
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let o = (y * row + x * size) as usize;
            let p = &bytes[o..o + size as usize];
            let rgb = match format {
                F::Bgra8Unorm | F::Bgra8UnormSrgb => [p[2], p[1], p[0]],
                F::Rgba8Unorm | F::Rgba8UnormSrgb => [p[0], p[1], p[2]],
                F::Rgb10a2Unorm => {
                    let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                    [(v >> 2) as u8, (v >> 12) as u8, (v >> 22) as u8]
                }
                F::Rgba16Float => {
                    // The presenter and egui write encoded (sRGB) values into every target (Gpu::new), a half-float
                    // one too, so they only need scaling.
                    let c = |i: usize| {
                        let v = half_to_f32(u16::from_le_bytes([p[i], p[i + 1]]));
                        (v * 255.0).round().clamp(0.0, 255.0) as u8
                    };
                    [c(0), c(2), c(4)]
                }
                _ => return None,
            };
            data.extend_from_slice(&rgb);
        }
    }
    Some(crate::snapshot::RgbPicture { width: w, height: h, data })
}

/// Bytes a pixel of the surface formats a window picture can be read from.
fn pixel_bytes(format: wgpu::TextureFormat) -> Option<u32> {
    use wgpu::TextureFormat as F;
    match format {
        F::Bgra8Unorm | F::Bgra8UnormSrgb | F::Rgba8Unorm | F::Rgba8UnormSrgb | F::Rgb10a2Unorm => Some(4),
        F::Rgba16Float => Some(8),
        _ => None,
    }
}

/// An IEEE half-precision float.
fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((h >> 10) & 0x1f);
    let frac = f32::from(h & 0x3ff);
    sign * match exp {
        0 => frac * 2f32.powi(-24),
        31 => f32::INFINITY,
        e => (1.0 + frac / 1024.0) * 2f32.powi(e - 15),
    }
}


/// The surface format to draw in. The presenter writes encoded (sRGB) values and egui expects the same, so it must
/// be a non-sRGB format that is shown as it is. A float surface is not: wgpu gives it a linear colour space, and
/// everything on it comes out washed out (B129). HDR Wayland desktops list one first.
fn surface_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat as F;
    let first = |ok: fn(&F) -> bool| formats.iter().copied().find(ok);
    first(|f| matches!(f, F::Bgra8Unorm | F::Rgba8Unorm))
        .or_else(|| first(|f| !f.is_srgb() && *f != F::Rgba16Float))
        .or_else(|| first(|_| true))
}

/// How many frames may be on their way to the screen. With Fifo one is not enough: on an iPhone each redraw then
/// waited about 29 ms for the frame before it to leave the screen, so a 60 fps Stream showed 30 (B38b). Mailbox
/// never waits.
fn frame_latency(mode: wgpu::PresentMode) -> u32 {
    if mode == wgpu::PresentMode::Mailbox {
        1
    } else {
        2
    }
}

fn pixel_layout(layout: CpuLayout) -> PixelLayout {
    match layout {
        CpuLayout::I420 => PixelLayout::I420,
        CpuLayout::I420P10 => PixelLayout::I420P10,
        CpuLayout::Nv12 => PixelLayout::Nv12,
        CpuLayout::P010 => PixelLayout::P010,
        CpuLayout::I444 => PixelLayout::Yuv444,
        CpuLayout::I444P10 => PixelLayout::Yuv444P10,
    }
}

#[cfg(test)]
mod tests {
    use super::surface_format;
    use wgpu::TextureFormat as F;

    #[test]
    fn a_float_surface_format_is_the_last_choice() {
        // The order an HDR Hyprland desktop lists them in.
        let hdr = [F::Rgba16Float, F::Rgba16Unorm, F::Rgb10a2Unorm, F::Bgra8UnormSrgb, F::Bgra8Unorm];
        assert_eq!(surface_format(&hdr), Some(F::Bgra8Unorm));
        assert_eq!(surface_format(&[F::Bgra8UnormSrgb, F::Rgba8Unorm]), Some(F::Rgba8Unorm));
        assert_eq!(surface_format(&[F::Rgba16Float, F::Rgb10a2Unorm]), Some(F::Rgb10a2Unorm));
        assert_eq!(surface_format(&[F::Rgba16Float]), Some(F::Rgba16Float));
        assert_eq!(surface_format(&[]), None);
    }
}
