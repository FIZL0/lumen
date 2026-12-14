//! The stats overlay in the top-left corner, in three steps (docs/ux.md): off, one line (fps · ping · loss ·
//! decode ms), and full (adds codec, bitrate, Host ms and drops). Until the Stream is up it shows the set-up
//! status instead.

use crate::stats::{StatsView, StreamInfo, StreamStats};

pub fn show(
    ctx: &egui::Context,
    view: StatsView,
    stats: Option<&StreamStats>,
    stream: &StreamInfo,
    status: &str,
) {
    let text = match stats.and_then(|s| view.text(s, stream)) {
        // The full step also names the size and decoder.
        Some(text) if view == StatsView::Full => format!("{text}\n{status}"),
        Some(text) => text,
        None => status.to_string(),
    };
    egui::Area::new(egui::Id::unique("lumen-stats"))
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(170))
                .corner_radius(4.0)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(text)
                            .monospace()
                            .color(egui::Color32::WHITE),
                    );
                });
        });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Pictures of the stats overlay (one line, full) and of the prefix hint over a light desktop, for a
    /// person to look at. Needs a GPU adapter, so it is left out of the test gate; run it with
    /// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib stats_pictures -- --ignored`.
    #[test]
    #[ignore = "needs a GPU adapter; writes PNG pictures to LUMEN_SHOT_DIR"]
    fn stats_pictures() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("LUMEN_SHOT_DIR").expect("set LUMEN_SHOT_DIR"),
        );
        let stats = StreamStats {
            window: Duration::from_secs(1),
            frames_received: 60,
            frames_decoded: 59,
            frames_dropped: 1,
            idr_requests: 1,
            rtt: Duration::from_millis(14),
            host_latency: Duration::from_micros(4_200),
            decode_time: Duration::from_micros(2_100),
            audio_lost: 0,
        };
        let stream = StreamInfo {
            codec: "HEVC".into(),
            bitrate_kbps: 24_000,
        };
        let status = "1920x1080 HEVC (vaapi)";
        type Draw<'a> = &'a dyn Fn(&egui::Context);
        let shots: [(&str, Draw); 3] = [
            ("stats-one-line", &|ctx| {
                show(ctx, StatsView::OneLine, Some(&stats), &stream, status)
            }),
            ("stats-full", &|ctx| {
                show(ctx, StatsView::Full, Some(&stats), &stream, status)
            }),
            ("prefix-hint", &|ctx| {
                super::super::hint::show(ctx, "Ctrl+Alt+Shift")
            }),
        ];
        for (name, draw) in shots {
            let rgba_png = render(draw);
            std::fs::write(dir.join(format!("{name}.png")), rgba_png).expect("write picture");
        }
    }

    /// One 900x160-point picture at 1.5x of what `draw` shows, as PNG bytes.
    fn render(draw: &dyn Fn(&egui::Context)) -> Vec<u8> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("a wgpu device");
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        let ppp = 1.5;
        let points = egui::vec2(900.0, 160.0);
        let (w, h) = ((points.x * ppp) as u32, (points.y * ppp) as u32);
        let ctx = egui::Context::default();
        let mut out = egui::FullOutput::default();
        for i in 0..10 {
            let raw = egui::RawInput {
                time: Some(f64::from(i) * 0.1),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
                viewports: std::iter::once((
                    egui::ViewportId::ROOT,
                    egui::ViewportInfo {
                        native_pixels_per_point: Some(ppp),
                        ..Default::default()
                    },
                ))
                .collect(),
                ..Default::default()
            };
            out.append(ctx.run_ui(raw, |ui| draw(ui.ctx())));
        }
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(&device, &queue, *id, delta);
            }
        }
        out.textures_delta.clear();
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stats picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [w, h],
            pixels_per_point: out.pixels_per_point,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let extra = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // A light desktop behind, as a Stream often shows.
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.75,
                            g: 0.8,
                            b: 0.85,
                            a: 1.0,
                        }),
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
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("stats readback"),
            size: u64::from(row * h),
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
            size,
        );
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let bytes = slice.get_mapped_range().expect("mapped readback");
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let start = (y * row) as usize;
            rgba.extend_from_slice(&bytes[start..start + (w * 4) as usize]);
        }
        let mut file = Vec::new();
        let mut png = png::Encoder::new(&mut file, w, h);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .expect("png header")
            .write_image_data(&rgba)
            .expect("png data");
        file
    }
}
