//! Test helpers for lumen's own screens: lay a screen out on a phone-sized screen and get every widget's
//! rectangle, and draw it offscreen with egui-wgpu into a picture for a look check by eye.

use egui::epaint::MarginF32;

use crate::snapshot::RgbPicture;

use super::look::motion;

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

pub fn input_with(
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

/// Not sRGB, as the window's surface (shell/gpu.rs): see-through colours blend as they do in the app.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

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
    add: impl FnMut(&mut egui::Ui),
) -> RgbPicture {
    draw_as(gpu, size, insets, egui::Theme::Dark, 1.0, frames, add)
}

/// [`draw_in`] in the light or dark `theme`, at `scale` pixels a point.
pub fn draw_as(
    gpu: &Gpu,
    size: egui::Vec2,
    insets: Option<MarginF32>,
    theme: egui::Theme,
    scale: f32,
    frames: &[Vec<egui::Event>],
    mut add: impl FnMut(&mut egui::Ui),
) -> RgbPicture {
    let ctx = egui::Context::default();
    motion::set_reduced(&ctx, false);
    ctx.set_theme(theme);
    let mut output: Option<egui::FullOutput> = None;
    let mut textures = Vec::new();
    for (i, events) in frames.iter().enumerate() {
        let mut raw = input_with(size, insets, i as f64, events.clone());
        if let Some(viewport) = raw.viewports.get_mut(&raw.viewport_id) {
            viewport.native_pixels_per_point = Some(scale);
        }
        let mut out = ctx.run_ui(raw, |ui| {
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

/// The kit's own pages: every piece of the iOS 5 look (`look.rs`, `look/ios5.rs`), and how it behaves.
#[cfg(test)]
mod kit {
    use super::*;
    use crate::shell::ui::look::ios5::{self, ActionSheet, AlertButton, Gloss};
    use crate::shell::ui::look::{self, Icon, motion};
    use crate::snapshot::{is_blank, write_png};

    /// What the page's controls hold.
    struct State {
        on: bool,
        off: bool,
        segment: u8,
        address: String,
    }

    impl Default for State {
        fn default() -> Self {
            State {
                on: true,
                off: false,
                segment: 0,
                address: String::new(),
            }
        }
    }

    /// One page with every piece that lies on a screen.
    fn page(ui: &mut egui::Ui, s: &mut State) {
        look::apply(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        look::nav_bar(
            ui,
            "Kit",
            |ui| ios5::back_button(ui, "Computers"),
            |ui| {
                ios5::bar_button(ui, "Edit");
                look::icon_button(ui, Icon::Gear, "Settings");
                look::icon_button(ui, Icon::Plus, "Add");
            },
        );
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                look::banner(ui, "Paired with omarchy-desktop");
                look::section(ui, "My computers");
                ui.add_space(7.0);
                look::group(ui, |g| {
                    let dot = Some(look::ONLINE);
                    for (name, detail) in [
                        ("omarchy-desktop", "Tailscale"),
                        ("work-laptop", "Local network"),
                    ] {
                        g.tap_row(Some(Icon::Computer), name, Some((detail, dot)), |ui| {
                            look::icon_button(ui, Icon::More, "Details");
                            look::chevron(ui);
                        });
                    }
                    g.tap_row(
                        Some(Icon::Computer),
                        "tv",
                        Some(("Found nearby", dot)),
                        |ui| {
                            look::pill(ui, "Pair", true);
                            look::pill(ui, "Wake", false);
                        },
                    );
                    g.skeleton();
                    g.custom(|ui| {
                        look::spinner(ui);
                        ui.label("Looking for computers…");
                    });
                });
                look::section(ui, "Settings");
                ui.add_space(7.0);
                look::group(ui, |g| {
                    g.toggle("Play sound", &mut s.on);
                    g.toggle("Clipboard sync", &mut s.off);
                    g.setting("Resolution", |ui| {
                        ui.label("1920 × 1080");
                    });
                    g.custom(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.address)
                                .hint_text("Name or address")
                                .min_size(egui::vec2(0.0, 34.0))
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
                ui.add_space(7.0);
                look::note(ui, "A note under a group, centred on the pinstripes.");
                ios5::segmented(
                    ui,
                    &mut s.segment,
                    &[(0, "Auto"), (1, "Portrait"), (2, "Landscape")],
                );
                for gloss in [Gloss::Light, Gloss::Blue, Gloss::Red, Gloss::Dark] {
                    ios5::glossy(ui, &format!("{gloss:?}"), gloss);
                    ui.add_space(8.0);
                }
                look::primary(ui, "Blue, disabled", false);
                ui.add_space(8.0);
                // The large spinner, on the dark box it is for.
                ui.vertical_centered(|ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_black_alpha(180))
                        .corner_radius(10.0)
                        .inner_margin(16.0)
                        .show(ui, |ui| ios5::spinner(ui, true));
                });
            });
    }

    /// Lays `add` out on a phone for one frame per entry of `frames`, a second apart.
    fn run(
        ctx: &egui::Context,
        frames: &[Vec<egui::Event>],
        mut add: impl FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        let mut last = None;
        for (i, events) in frames.iter().enumerate() {
            let mut out = ctx.run_ui(input(PHONE, i as f64, events.clone()), |ui| {
                crate::shell::safe_area::inside(ui, |ui| add(ui));
            });
            std::mem::take(&mut out.textures_delta).clear();
            last = Some(out);
        }
        last.expect("one frame at least")
    }

    fn wants_repaint(out: &egui::FullOutput) -> bool {
        out.viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero())
    }

    #[test]
    fn every_control_is_a_touch_target_inside_the_safe_area() {
        let ctx = egui::Context::default();
        let mut state = State::default();
        run(&ctx, &[vec![], vec![], vec![]], |ui| page(ui, &mut state));
        let taps: Vec<egui::Rect> = ctx.viewport(|v| {
            v.prev_pass
                .widgets
                .layers()
                .flat_map(|(_, w)| w.iter())
                .filter(|w| w.sense.senses_click() && w.id != egui::ViewportId::ROOT.root_ui_id())
                .map(|w| w.rect)
                .collect()
        });
        assert!(taps.len() >= 18, "{} controls", taps.len());
        let safe = ctx.content_rect();
        for r in taps {
            // The text field is drawn 34 high in its 44-point row.
            assert!(
                r.height() >= 33.5 && r.width() >= look::TARGET - 0.5,
                "{r:?}"
            );
            assert!(
                r.height() >= look::TARGET - 0.5 || r.width() > 300.0,
                "{r:?}"
            );
            assert!(
                r.left() >= safe.left() && r.right() <= safe.right(),
                "{r:?}"
            );
            assert!(r.top() >= safe.top(), "{r:?}");
        }
    }

    #[test]
    fn a_tap_chooses_a_segment_and_flips_a_switch() {
        let ctx = egui::Context::default();
        let (mut segment, mut on, mut changes) = (0, false, 0);
        // The segmented control is the first 44 points of the safe area, the switch the next.
        let y = PHONE_INSETS.top + 22.0;
        let frames = [
            vec![],
            vec![],
            tap(egui::pos2(PHONE.x - 20.0, y)),
            tap(egui::pos2(20.0, y + 44.0)),
            vec![],
        ];
        run(&ctx, &frames, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let choices = [(0, "One"), (1, "Two"), (2, "Three")];
            changes += usize::from(ios5::segmented(ui, &mut segment, &choices));
            look::toggle(ui, &mut on, "Play sound");
        });
        assert_eq!((segment, on, changes), (2, true, 1));
    }

    #[test]
    fn motion_stops_when_the_system_asks_for_less() {
        let still = |reduced: bool, add: fn(&mut egui::Ui)| {
            let ctx = egui::Context::default();
            motion::set_reduced(&ctx, reduced);
            !wants_repaint(&run(&ctx, &vec![vec![]; 5], add))
        };
        let spinner: fn(&mut egui::Ui) = look::spinner;
        let skeleton: fn(&mut egui::Ui) = |ui| look::group(ui, |g| g.skeleton());
        for add in [spinner, skeleton] {
            assert!(!still(false, add), "it moves");
            assert!(still(true, add), "it stands still, and asks for no frames");
        }
    }

    #[test]
    fn a_switch_jumps_when_the_system_asks_for_less_motion() {
        // The frame after the tap: still sliding, or already there with nothing more to draw.
        let slides = |reduced: bool| {
            let ctx = egui::Context::default();
            motion::set_reduced(&ctx, reduced);
            let mut on = false;
            let at = egui::pos2(20.0, PHONE_INSETS.top + 22.0);
            let mut frame = |time: f64, events| {
                let mut out = ctx.run_ui(input(PHONE, time, events), |ui| {
                    crate::shell::safe_area::inside(ui, |ui| {
                        look::toggle(ui, &mut on, "Play sound");
                    });
                });
                std::mem::take(&mut out.textures_delta).clear();
                wants_repaint(&out)
            };
            for i in 0..4 {
                frame(f64::from(i), vec![]);
            }
            frame(4.0, tap(at));
            // A pointer event asks for a frame or two of its own.
            frame(4.01, vec![]);
            frame(4.02, vec![]);
            let moving = frame(4.03, vec![]);
            assert!(on, "the tap flipped it");
            moving
        };
        assert!(slides(false));
        assert!(!slides(true));
    }

    fn escape() -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    }

    const ALERT: [(&str, AlertButton); 2] = [
        ("Cancel", AlertButton::Cancel),
        ("Try Again", AlertButton::Plain),
    ];

    fn alert(ui: &egui::Ui, safe: egui::Rect) -> Option<usize> {
        let id = egui::Id::unique("kit-alert");
        ios5::alert(
            ui,
            id,
            safe,
            "Cannot Connect",
            "omarchy-desktop did not answer. It may be asleep or off the network.",
            &ALERT,
        )
    }

    fn actions(ui: &egui::Ui, safe: egui::Rect) -> ActionSheet {
        let id = egui::Id::unique("kit-actions");
        let choices = [
            ("Forget", Gloss::Red),
            ("Rename", Gloss::Light),
            ("Connect", Gloss::Blue),
        ];
        ios5::action_sheet(ui, id, safe, "omarchy-desktop", &choices)
    }

    #[test]
    fn an_alert_answers_its_buttons_and_escape_only() {
        let answer = |events: Vec<egui::Event>| {
            let ctx = egui::Context::default();
            let mut got = None;
            run(&ctx, &[vec![], vec![], vec![], events], |ui| {
                got = alert(ui, ui.max_rect());
            });
            got
        };
        // A tap beside it is no answer.
        assert_eq!(answer(tap(egui::pos2(200.0, 80.0))), None);
        assert_eq!(answer(escape()), Some(0));
        // Its buttons, side by side: found by trying down the screen's middle.
        let column = |x: f32| {
            (300..600)
                .step_by(10)
                .find_map(|y| answer(tap(egui::pos2(x, y as f32))))
        };
        assert_eq!(column(100.0), Some(0));
        assert_eq!(column(290.0), Some(1));
    }

    #[test]
    fn an_action_sheet_gives_its_choice_or_is_cancelled() {
        let answer = |events: Vec<egui::Event>| {
            let ctx = egui::Context::default();
            let mut got = ActionSheet::Open;
            run(&ctx, &[vec![], vec![], vec![], events], |ui| {
                got = actions(ui, ui.max_rect());
            });
            got
        };
        assert_eq!(answer(vec![]), ActionSheet::Open);
        assert_eq!(answer(escape()), ActionSheet::Cancelled);
        assert_eq!(answer(tap(egui::pos2(200.0, 80.0))), ActionSheet::Cancelled);
        // From the bottom up: Cancel, then the choices, last to first.
        let mut seen = Vec::new();
        for y in (400..810).rev().step_by(10) {
            let got = answer(tap(egui::pos2(196.0, y as f32)));
            if got != ActionSheet::Open && seen.last() != Some(&got) {
                seen.push(got);
            }
        }
        use ActionSheet::{Cancelled, Chose};
        assert_eq!(
            seen,
            [Cancelled, Chose(2), Chose(1), Chose(0), Cancelled],
            "and the dimmed screen above it"
        );
    }

    /// Pictures of the kit, light and dark:
    /// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib kit_pictures -- --ignored`.
    #[test]
    #[ignore = "needs a GPU; a look check by eye"]
    fn kit_pictures() {
        let gpu = gpu();
        let dir = shot_dir();
        let tall = egui::vec2(PHONE.x, 1110.0);
        // A finger on the second row.
        let mut held = tap(egui::pos2(120.0, 262.0));
        held.pop();
        let frames = [vec![], vec![], vec![], held];
        let still = vec![vec![]; 4];
        for (name, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            type Draw = fn(&mut egui::Ui, &mut State);
            let pages: [(&str, egui::Vec2, &[Vec<egui::Event>], Draw); 3] = [
                ("page", tall, &frames, page),
                ("alert", PHONE, &still, |ui, s| {
                    let safe = ui.max_rect();
                    page(ui, s);
                    alert(ui, safe);
                }),
                ("actions", PHONE, &still, |ui, s| {
                    let safe = ui.max_rect();
                    page(ui, s);
                    actions(ui, safe);
                }),
            ];
            for (what, size, frames, add) in pages {
                let mut state = State::default();
                let picture = draw_as(&gpu, size, Some(PHONE_INSETS), theme, 2.0, frames, |ui| {
                    add(ui, &mut state)
                });
                assert!(!is_blank(&picture), "{name} {what} is blank");
                let path = dir.join(format!("kit-{what}-{name}.png"));
                write_png(&picture, &path).unwrap();
                eprintln!("wrote {}", path.display());
            }
        }
    }
}
