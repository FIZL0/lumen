//! The pairing screen: the PIN lumen chose, shown big, for the person to type on the Host. When nobody sits at
//! the Host, Apollo's one-time PIN can be typed here instead (docs/ux.md, "Pairing").

/// What the person did on the pairing screen.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Cancel,
    /// Pair with Apollo's one-time PIN and the passphrase set with it, instead of the PIN shown.
    UseOneTimePin {
        pin: String,
        passphrase: String,
    },
}

/// The one-time PIN form, kept in egui's memory while the screen shows. Never logged.
#[derive(Clone, Default)]
struct OneTimePinForm {
    pin: String,
    passphrase: String,
    error: Option<&'static str>,
}

/// Why a one-time PIN and passphrase cannot be sent, in words for the person.
fn check_one_time_pin(pin: &str, passphrase: &str) -> Result<(), &'static str> {
    if pin.len() != 4 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err("The one-time PIN is 4 digits.");
    }
    if passphrase.chars().count() < lumen_proto::pair_otp::MIN_PASSPHRASE_LEN {
        return Err("The passphrase is at least 4 characters.");
    }
    Ok(())
}

/// Draws the screen. `pin` is the PIN lumen chose; `None` while pairing with a one-time PIN.
pub fn show(ui: &mut egui::Ui, host: &str, pin: Option<&str>) -> Action {
    let mut action = Action::None;
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.15);
        ui.heading(format!("Pairing with {host}"));
        ui.add_space(12.0);
        let Some(pin) = pin else {
            ui.spinner();
            ui.label("Pairing with the one-time PIN…");
            ui.add_space(16.0);
            if ui.button("Cancel").clicked() {
                action = Action::Cancel;
            }
            return;
        };
        ui.label("On the Host, open its web page (Sunshine or Apollo), go to PIN and type:");
        ui.add_space(16.0);
        ui.label(egui::RichText::new(pin).size(96.0).monospace().strong());
        ui.add_space(16.0);
        ui.spinner();
        ui.label("Waiting for the Host…");
        ui.add_space(16.0);
        if ui.button("Cancel").clicked() {
            action = Action::Cancel;
        }
        ui.add_space(24.0);
        // The one-time PIN section: a column of at most 440 points, centred like the rest.
        let width = ui.available_width().min(440.0);
        ui.allocate_ui_with_layout(
            egui::vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(width);
                egui::CollapsingHeader::new("Nobody at the Host? Use Apollo's one-time PIN")
                    .id_salt("one-time-pin")
                    .show(ui, |ui| {
                        if let Some(a) = one_time_pin_form(ui) {
                            action = a;
                        }
                    });
            },
        );
    });
    action
}

fn one_time_pin_form(ui: &mut egui::Ui) -> Option<Action> {
    let id = ui.scope_id().with("one-time-pin-form");
    let mut form: OneTimePinForm = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    ui.label(
        "On Apollo's web page, open PIN, then OTP Pairing: type a passphrase and press Generate PIN. \
         Type both here within 3 minutes.",
    );
    ui.add_space(8.0);
    egui::Grid::new("one-time-pin-grid")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("One-time PIN");
            ui.add(
                egui::TextEdit::singleline(&mut form.pin)
                    .char_limit(4)
                    .desired_width(80.0),
            );
            ui.end_row();
            ui.label("Passphrase");
            ui.add(
                egui::TextEdit::singleline(&mut form.passphrase)
                    .password(true)
                    .desired_width(160.0),
            );
            ui.end_row();
        });
    if let Some(error) = form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let mut action = None;
    if ui.button("Pair").clicked() {
        match check_one_time_pin(form.pin.trim(), &form.passphrase) {
            Ok(()) => {
                action = Some(Action::UseOneTimePin {
                    pin: form.pin.trim().to_string(),
                    passphrase: std::mem::take(&mut form.passphrase),
                });
                form = OneTimePinForm::default();
            }
            Err(e) => form.error = Some(e),
        }
    }
    ui.data_mut(|d| d.insert_temp(id, form));
    action
}

#[cfg(test)]
mod tests {
    use super::check_one_time_pin;

    #[test]
    fn one_time_pin_is_four_digits_and_passphrase_four_characters() {
        assert!(check_one_time_pin("4821", "abcd").is_ok());
        assert!(check_one_time_pin("482", "abcd").is_err());
        assert!(check_one_time_pin("48a1", "abcd").is_err());
        assert!(check_one_time_pin("48210", "abcd").is_err());
        assert!(check_one_time_pin("4821", "abc").is_err());
    }
}

/// Pictures of the pairing screen, drawn offscreen with egui-wgpu, for a look check by eye:
/// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib pair_screen_pictures -- --ignored`.
/// Ignored in the gate: it needs a GPU.
#[cfg(test)]
mod shot {
    use super::{Action, show};
    use crate::snapshot::{RgbPicture, is_blank, write_png};

    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    struct Gpu {
        device: wgpu::Device,
        queue: wgpu::Queue,
    }

    fn gpu() -> Gpu {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("a wgpu device");
        Gpu { device, queue }
    }

    /// Runs the screen for `frames` inputs (one frame each) and draws the last one.
    fn draw(
        gpu: &Gpu,
        (w, h): (u32, u32),
        pin: Option<&str>,
        frames: &[Vec<egui::Event>],
    ) -> RgbPicture {
        let ctx = egui::Context::default();
        let mut output: Option<egui::FullOutput> = None;
        let mut textures = Vec::new();
        for (i, events) in frames.iter().enumerate() {
            let raw = egui::RawInput {
                // A second a frame, so the fold-out's opening animation is over by the last one.
                time: Some(i as f64),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w as f32, h as f32),
                )),
                events: events.clone(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                assert_eq!(show(ui, "Desk PC", pin), Action::None);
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
        let jobs = ctx.tessellate(output.shapes, 1.0);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [w, h],
            pixels_per_point: 1.0,
        };
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pair shot"),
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
            label: Some("pair shot readback"),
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
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.07,
                            g: 0.07,
                            b: 0.08,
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

    fn key(key: egui::Key) -> Vec<egui::Event> {
        let press = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        vec![press(true), press(false)]
    }

    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn pair_screen_pictures() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("LUMEN_SHOT_DIR").unwrap_or_else(|| "target/pair-shots".into()),
        );
        let gpu = gpu();
        // Tab to Cancel, Tab to the one-time PIN header, Enter opens it.
        let open = [
            vec![],
            key(egui::Key::Tab),
            key(egui::Key::Tab),
            key(egui::Key::Enter),
            vec![],
            vec![],
        ];
        for (name, size) in [("desktop", (1000, 700)), ("phone", (390, 844))] {
            let shots = [
                ("pin", draw(&gpu, size, Some("4821"), &[vec![], vec![]])),
                ("one-time-pin-form", draw(&gpu, size, Some("4821"), &open)),
                (
                    "one-time-pin-pairing",
                    draw(&gpu, size, None, &[vec![], vec![]]),
                ),
            ];
            for (what, picture) in shots {
                assert!(!is_blank(&picture), "{name} {what} is blank");
                let path = dir.join(format!("{name}-{what}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
