//! The phone Stream screen's keyboard toolbar. While the soft keyboard is hidden, only the keyboard handle
//! (`overlay::handle`) is drawn. While it is shown: the extra-keys row ([`ExtraKey::ROW`]) with latched
//! Ctrl/Alt/Super highlighted, the ⋯ button, and the button that hides the keyboard; ⋯ opens a panel under
//! them with the person's Key combo buttons and F1 to F12 ([`more_keys`]).
//!
//! It sits at the top right of the screen, where the soft keyboard (which comes up from the bottom) never
//! covers it, and wraps onto more lines when a phone held upright is too narrow for one. egui's built-in
//! fonts have no arrow, ellipsis or keyboard symbols, so those buttons are drawn as shapes.

use lumen_input::Bindings;

use super::handle::{self, HandleTap};
use crate::mobile_keys::{ExtraKey, KeyboardHandle, MobileKeys, MoreKey, more_keys};

/// What a tap on the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tap {
    /// The soft keyboard button, or a tap on the keyboard handle.
    Toggle,
    /// A button of the extra-keys row.
    Key(ExtraKey),
    /// The ⋯ button: open or close the panel.
    More,
    /// A button of the ⋯ panel.
    MoreKey(MoreKey),
    /// The keyboard handle was dragged or let go: where it is now.
    Handle(KeyboardHandle),
}

/// Big enough for a finger.
const BUTTON: egui::Vec2 = egui::vec2(44.0, 36.0);

/// Draws the toolbar (or the keyboard handle while the soft keyboard is hidden): the button tapped in this
/// frame, if any, and the drawn rect (in points), for the shell to keep touches that start on it from the
/// Host.
pub fn show(
    ctx: &egui::Context,
    keys: &MobileKeys,
    bindings: &Bindings,
) -> (Option<Tap>, egui::Rect) {
    if !keys.soft_keyboard_shown() {
        let (tap, rect) = handle::show(ctx, keys.handle());
        let tap = tap.map(|t| match t {
            HandleTap::Open => Tap::Toggle,
            HandleTap::Moved(h) => Tap::Handle(h),
        });
        return (tap, rect);
    }
    let (tap, _, rect) = show_buttons(ctx, keys, bindings);
    (tap, rect)
}

/// The toolbar while the soft keyboard is shown, and where each button went.
fn show_buttons(
    ctx: &egui::Context,
    keys: &MobileKeys,
    bindings: &Bindings,
) -> (Option<Tap>, Vec<(Tap, egui::Rect)>, egui::Rect) {
    let mut tap = None;
    let mut buttons = Vec::new();
    let width = (ctx.content_rect().width() - 24.0).max(BUTTON.x);
    let area = egui::Area::new(egui::Id::unique("lumen-extra-keys"))
        .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // Dark whatever the phone's theme, to stand out over the Host's desktop.
            ui.style_mut().visuals = egui::Visuals::dark();
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(170))
                .corner_radius(6.0)
                .inner_margin(4.0)
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.horizontal_wrapped(|ui| {
                        let shown = keys.soft_keyboard_shown();
                        let mut add = |ui: &mut egui::Ui, which: Tap, selected: bool| {
                            let label = match which {
                                Tap::Key(key) if !is_arrow(key) => key.label().to_string(),
                                Tap::MoreKey(key) => key.label(),
                                _ => String::new(),
                            };
                            let mut text = egui::RichText::new(label).size(16.0);
                            if selected {
                                text = text.strong();
                            }
                            let response =
                                ui.add(egui::Button::new(text).selected(selected).min_size(BUTTON));
                            let colour = ui
                                .style()
                                .interact_selectable(&response, selected)
                                .fg_stroke
                                .color;
                            match which {
                                Tap::Toggle => paint_keyboard(ui.painter(), response.rect, colour),
                                Tap::Key(key) if is_arrow(key) => {
                                    paint_arrow(ui.painter(), response.rect, key, colour)
                                }
                                Tap::More => paint_dots(ui.painter(), response.rect, colour),
                                _ => {}
                            }
                            if response.clicked() {
                                tap = Some(which);
                            }
                            buttons.push((which, response.rect));
                        };
                        if shown {
                            for key in ExtraKey::ROW {
                                add(ui, Tap::Key(key), keys.is_latched(key));
                            }
                            add(ui, Tap::More, keys.more_shown());
                        }
                        add(ui, Tap::Toggle, shown);
                        if shown && keys.more_shown() {
                            ui.end_row();
                            for key in more_keys(bindings) {
                                add(ui, Tap::MoreKey(key), false);
                            }
                        }
                    });
                });
        });
    (tap, buttons, area.response.rect)
}

fn is_arrow(key: ExtraKey) -> bool {
    matches!(
        key,
        ExtraKey::Left | ExtraKey::Up | ExtraKey::Down | ExtraKey::Right
    )
}

/// A filled triangle pointing the arrow key's way.
fn paint_arrow(painter: &egui::Painter, rect: egui::Rect, key: ExtraKey, colour: egui::Color32) {
    let c = rect.center();
    let r = 7.0;
    let (tip, a, b) = match key {
        ExtraKey::Left => (egui::vec2(-r, 0.0), egui::vec2(r, -r), egui::vec2(r, r)),
        ExtraKey::Right => (egui::vec2(r, 0.0), egui::vec2(-r, r), egui::vec2(-r, -r)),
        ExtraKey::Up => (egui::vec2(0.0, -r), egui::vec2(r, r), egui::vec2(-r, r)),
        _ => (egui::vec2(0.0, r), egui::vec2(-r, -r), egui::vec2(r, -r)),
    };
    painter.add(egui::Shape::convex_polygon(
        vec![c + tip, c + a, c + b],
        colour,
        egui::Stroke::NONE,
    ));
}

/// Three dots in a row: the ⋯ button.
fn paint_dots(painter: &egui::Painter, rect: egui::Rect, colour: egui::Color32) {
    for dx in [-7.0, 0.0, 7.0] {
        painter.circle_filled(rect.center() + egui::vec2(dx, 0.0), 2.2, colour);
    }
}

/// A small keyboard: an outlined body, two rows of keys and a space bar.
pub(super) fn paint_keyboard(painter: &egui::Painter, rect: egui::Rect, colour: egui::Color32) {
    let body = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 15.0));
    painter.rect_stroke(
        body,
        2.0,
        egui::Stroke::new(1.5, colour),
        egui::StrokeKind::Inside,
    );
    let key = egui::vec2(2.5, 2.5);
    for row in 0..2 {
        for col in 0..5 {
            let at = body.left_top() + egui::vec2(2.75 + col as f32 * 4.0, 3.5 + row as f32 * 3.5);
            painter.rect_filled(egui::Rect::from_min_size(at, key), 0.0, colour);
        }
    }
    let space = egui::Rect::from_min_size(
        body.left_top() + egui::vec2(7.0, 10.5),
        egui::vec2(10.0, 2.0),
    );
    painter.rect_filled(space, 0.0, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::HostKeyboard;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        }
    }

    /// One frame of the toolbar with these events: its tap, its buttons and what it drew.
    fn frame(
        ctx: &egui::Context,
        keys: &MobileKeys,
        events: Vec<egui::Event>,
    ) -> (Option<Tap>, Vec<(Tap, egui::Rect)>, egui::Rect) {
        let mut got = (None, Vec::new(), egui::Rect::NOTHING);
        let bindings = Bindings::default();
        let mut out = ctx.run_ui(input(events), |ui| {
            got = if keys.soft_keyboard_shown() {
                show_buttons(ui.ctx(), keys, &bindings)
            } else {
                let (tap, rect) = show(ui.ctx(), keys, &bindings);
                (tap, vec![(Tap::Toggle, rect)], rect)
            }
        });
        // No renderer takes the font texture here.
        out.textures_delta.clear();
        got
    }

    /// The buttons once laid out (egui sizes an area in its first frame).
    fn buttons(ctx: &egui::Context, keys: &MobileKeys) -> Vec<(Tap, egui::Rect)> {
        frame(ctx, keys, vec![]);
        let (_, buttons, toolbar) = frame(ctx, keys, vec![]);
        // The toolbar's rect, which the shell keeps touches on, holds every button.
        for (which, rect) in &buttons {
            assert!(
                toolbar.contains_rect(*rect),
                "{which:?} outside the toolbar"
            );
        }
        buttons
    }

    /// A finger tap at `pos`: move there, press, release, each in a frame of its own.
    fn tap_at(ctx: &egui::Context, keys: &MobileKeys, pos: egui::Pos2) -> Option<Tap> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut tap = None;
        for events in [
            vec![egui::Event::PointerMoved(pos)],
            vec![button(true)],
            vec![button(false)],
            vec![egui::Event::PointerGone],
        ] {
            tap = tap.or(frame(ctx, keys, events).0);
        }
        tap
    }

    #[test]
    fn toggle_shows_the_row_and_its_buttons_tap() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let shown = buttons(&ctx, &keys);
        assert_eq!(
            shown.iter().map(|b| b.0).collect::<Vec<_>>(),
            [Tap::Toggle],
            "only the keyboard handle while the keyboard is hidden"
        );
        let handle = shown[0].1;
        assert!(
            handle.right() > SCREEN.x - 20.0
                && handle.center().y > SCREEN.y * 0.4
                && handle.center().y < SCREEN.y * 0.7,
            "on the right edge, a little below the middle: {handle:?}"
        );
        assert_eq!(tap_at(&ctx, &keys, handle.center()), Some(Tap::Toggle));

        keys.toggle_soft_keyboard();
        let shown = buttons(&ctx, &keys);
        let mut want: Vec<Tap> = ExtraKey::ROW.iter().map(|&k| Tap::Key(k)).collect();
        want.push(Tap::More);
        want.push(Tap::Toggle);
        assert_eq!(shown.iter().map(|b| b.0).collect::<Vec<_>>(), want);
        let toggle = shown.last().unwrap().1;
        assert!(
            toggle.top() < 120.0,
            "the toolbar is at the top: {toggle:?}"
        );
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN);
        for (which, rect) in &shown {
            assert!(
                screen.contains_rect(*rect),
                "{which:?} is off the screen: {rect:?}"
            );
            assert!(
                rect.width() >= BUTTON.x && rect.height() >= BUTTON.y,
                "{which:?} is small"
            );
        }
        for (which, rect) in &shown {
            assert_eq!(tap_at(&ctx, &keys, rect.center()), Some(*which));
        }
        // A latched modifier stays tappable (to unlatch it).
        keys.press(ExtraKey::Ctrl, &mut kb);
        let ctrl = buttons(&ctx, &keys)
            .into_iter()
            .find(|b| b.0 == Tap::Key(ExtraKey::Ctrl))
            .unwrap()
            .1;
        assert_eq!(
            tap_at(&ctx, &keys, ctrl.center()),
            Some(Tap::Key(ExtraKey::Ctrl))
        );
        // A tap anywhere else is not the toolbar's.
        assert_eq!(tap_at(&ctx, &keys, egui::pos2(100.0, 500.0)), None);
    }

    #[test]
    fn more_opens_the_combo_buttons_and_f_keys_under_the_row() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        let row = buttons(&ctx, &keys);
        let more = row.iter().find(|b| b.0 == Tap::More).unwrap().1;
        assert_eq!(tap_at(&ctx, &keys, more.center()), Some(Tap::More));

        assert!(keys.toggle_more());
        let shown = buttons(&ctx, &keys);
        let want: Vec<Tap> = more_keys(&Bindings::default())
            .into_iter()
            .map(Tap::MoreKey)
            .collect();
        let got: Vec<Tap> = shown
            .iter()
            .map(|b| b.0)
            .filter(|t| matches!(t, Tap::MoreKey(_)))
            .collect();
        assert_eq!(got, want);
        let row_bottom = shown
            .iter()
            .filter(|b| !matches!(b.0, Tap::MoreKey(_)))
            .map(|b| b.1.bottom())
            .fold(0.0, f32::max);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN);
        for (which, rect) in shown.iter().filter(|b| matches!(b.0, Tap::MoreKey(_))) {
            assert!(rect.top() >= row_bottom, "{which:?} is under the row");
            assert!(screen.contains_rect(*rect), "{which:?} is off the screen");
            assert!(rect.height() >= BUTTON.y, "{which:?} is small");
        }
        let f4 = shown
            .iter()
            .find(|b| b.0 == Tap::MoreKey(MoreKey::F(4)))
            .unwrap()
            .1;
        assert_eq!(
            tap_at(&ctx, &keys, f4.center()),
            Some(Tap::MoreKey(MoreKey::F(4)))
        );
    }

    /// Pictures of the toolbar for a person to look at: hidden (the handle), shown, shown with Ctrl latched,
    /// and with the ⋯ panel open, on an
    /// upright phone at 3x. Needs a GPU adapter, so it is left out of the test gate; run it with
    /// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib extra_keys_pictures -- --ignored`.
    #[test]
    #[ignore = "needs a GPU adapter; writes PNG pictures to LUMEN_SHOT_DIR"]
    fn extra_keys_pictures() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("LUMEN_SHOT_DIR").expect("set LUMEN_SHOT_DIR"),
        );
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("a wgpu device");
        // Non-sRGB, as the app's surface (shell/gpu.rs).
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        let ppp = 3.0;
        // The whole screen: the handle sits halfway down, the toolbar at the top.
        let points = SCREEN;
        let (w, h) = ((points.x * ppp) as u32, (points.y * ppp) as u32);

        let mut keys = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let bindings = Bindings::default();
        let ctx = egui::Context::default();
        let mut time = 0.0;
        for name in ["hidden", "shown", "ctrl-latched", "more"] {
            match name {
                "shown" => {
                    keys.toggle_soft_keyboard();
                }
                "ctrl-latched" => {
                    keys.press(ExtraKey::Ctrl, &mut kb);
                }
                "more" => {
                    keys.toggle_more();
                }
                _ => {}
            }
            let mut raw = || egui::RawInput {
                // A second of frames, so the area's fade-in is over.
                time: Some({
                    time += 0.1;
                    time
                }),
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
            let mut out = egui::FullOutput::default();
            for _ in 0..10 {
                let next = ctx.run_ui(raw(), |ui| {
                    show(ui.ctx(), &keys, &bindings);
                });
                out.append(next);
            }
            for (id, deltas) in &out.textures_delta.set {
                for delta in deltas {
                    renderer.update_texture(&device, &queue, *id, delta);
                }
            }
            out.textures_delta.clear();
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("extra keys picture"),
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
                label: Some("extra keys readback"),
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
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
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
            let file = std::fs::File::create(dir.join(format!("extra-keys-{name}.png")))
                .expect("create picture");
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()
                .expect("png header")
                .write_image_data(&rgba)
                .expect("png data");
        }
    }

    #[test]
    fn the_built_in_fonts_have_every_text_label() {
        let ctx = egui::Context::default();
        frame(&ctx, &MobileKeys::new(), vec![]);
        ctx.fonts_mut(|f| {
            for key in ExtraKey::ROW.into_iter().filter(|&k| !is_arrow(k)) {
                assert!(
                    f.has_glyphs(&egui::FontId::proportional(16.0), key.label()),
                    "{key:?}"
                );
            }
            for key in more_keys(&Bindings::default()) {
                assert!(
                    f.has_glyphs(&egui::FontId::proportional(16.0), &key.label()),
                    "{key:?}"
                );
            }
        });
    }
}
