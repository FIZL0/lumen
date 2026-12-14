//! The Host list screen: saved and discovered Hosts, adding an address, and the four settings up front.

use crate::config::{ChromaChoice, CodecChoice, Settings};
use crate::hosts::{HostRow, WAKE_LAN_ONLY};
use crate::more_settings::{GrabChoice, PrefixChoice, ScalingChoice, TouchChoice};
use crate::portrait::PortraitChoice;
use crate::resolution::ResolutionChoice;
use crate::shell::soft_keys::PHONE;

/// What the person asked for on the Host list.
#[derive(Clone, Debug, PartialEq)]
pub enum HostsAction {
    Refresh,
    /// Pair with the Host at this address (a row's first address or a typed one).
    Pair(String),
    /// Save a typed address without pairing yet.
    Add(String),
    Connect(String),
    Forget(String),
    /// Send Wake to the offline Host of this row (its `uniqueid`, else its first address).
    Wake(String),
    SettingsChanged,
}

/// State the screen keeps between frames.
#[derive(Default)]
pub struct HostsScreen {
    pub address: String,
    pub searching: bool,
    pub message: Option<String>,
}

const FIXED_SIZES: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];

/// Below this width (points) the Host list takes its narrow, phone-portrait layout.
const NARROW_WIDTH: f32 = 560.0;

impl HostsScreen {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[HostRow],
        settings: &mut Settings,
    ) -> Option<HostsAction> {
        let mut action = None;
        let narrow = ui.available_width() < NARROW_WIDTH;
        let margin = if narrow { 12.0 } else { 24.0 };
        // A phone screen is short as well as narrow: the list scrolls.
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading("lumen");
                    ui.add_space(12.0);
                    if ui
                        .add_enabled(!self.searching, egui::Button::new("Refresh"))
                        .clicked()
                    {
                        action = Some(HostsAction::Refresh);
                    }
                    if self.searching {
                        ui.spinner();
                        ui.label("Looking for Hosts (LAN, Tailscale, added addresses)…");
                    }
                });
                if let Some(m) = &self.message {
                    ui.colored_label(egui::Color32::from_rgb(230, 160, 90), m);
                }
                ui.add_space(12.0);

                if rows.is_empty() && !self.searching {
                    ui.label(
                    "No Host found yet. Add one by its address (a LAN or Tailscale address works).",
                );
                }
                for row in rows {
                    let mut detail = format!(
                        "{} · {}",
                        row.route,
                        row.addresses.first().map(String::as_str).unwrap_or("?")
                    );
                    // Wide, the Wake note ends the detail line; narrow, it gets a line of its own.
                    if row.offers_wake() && !narrow {
                        detail.push_str(" · offline · ");
                        detail.push_str(WAKE_LAN_ONLY);
                    } else if !row.online {
                        detail.push_str(" · offline");
                    } else if row.busy {
                        detail.push_str(" · streaming");
                    }
                    ui.horizontal(|ui| {
                        let dot = if row.online {
                            egui::Color32::from_rgb(90, 200, 120)
                        } else {
                            egui::Color32::GRAY
                        };
                        let (spot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(spot.center(), 4.0, dot);
                        // The buttons go in first, from the right edge, so a long name is cut short instead.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let key = if row.unique_id.is_empty() {
                                row.addresses.first().cloned().unwrap_or_default()
                            } else {
                                row.unique_id.clone()
                            };
                            if row.saved && ui.small_button("Forget").clicked() {
                                action = Some(HostsAction::Forget(key.clone()));
                            }
                            if row.offers_wake() {
                                // Offline, so Connect could not work: Wake takes its place.
                                if ui.button("Wake").on_hover_text(WAKE_LAN_ONLY).clicked() {
                                    action = Some(HostsAction::Wake(key));
                                }
                            } else if row.paired {
                                if ui
                                    .add_enabled(row.online, egui::Button::new("Connect"))
                                    .clicked()
                                {
                                    action = Some(HostsAction::Connect(key));
                                }
                            } else if let Some(address) = row.addresses.first()
                                && ui
                                    .add_enabled(row.online, egui::Button::new("Pair"))
                                    .clicked()
                            {
                                action = Some(HostsAction::Pair(address.clone()));
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(&row.name).strong())
                                            .truncate(),
                                    );
                                    if !narrow {
                                        ui.add(
                                            egui::Label::new(egui::RichText::new(&detail).weak())
                                                .truncate(),
                                        );
                                    }
                                },
                            );
                        });
                    });
                    // On a narrow screen the route and address get a line of their own, under the name.
                    if narrow {
                        ui.horizontal(|ui| {
                            ui.add_space(ui.spacing().item_spacing.x + 10.0);
                            ui.add(
                                egui::Label::new(egui::RichText::new(&detail).weak()).truncate(),
                            );
                        });
                        if row.offers_wake() {
                            ui.horizontal(|ui| {
                                ui.add_space(ui.spacing().item_spacing.x + 10.0);
                                ui.add(
                                    egui::Label::new(egui::RichText::new(WAKE_LAN_ONLY).weak())
                                        .truncate(),
                                );
                            });
                        }
                    }
                    ui.separator();
                }

                ui.add_space(8.0);
                let hint = "host, host:port or [v6]:port";
                if narrow {
                    // The typed address gets the whole width, and its buttons a line under it.
                    ui.label("Address");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.address)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    );
                }
                ui.horizontal(|ui| {
                    if !narrow {
                        ui.label("Address");
                        ui.add(egui::TextEdit::singleline(&mut self.address).hint_text(hint));
                    }
                    let typed = !self.address.trim().is_empty();
                    if ui.add_enabled(typed, egui::Button::new("Pair")).clicked() {
                        action = Some(HostsAction::Pair(self.address.trim().to_string()));
                    }
                    if ui.add_enabled(typed, egui::Button::new("Add")).clicked() {
                        action = Some(HostsAction::Add(self.address.trim().to_string()));
                    }
                });

                ui.add_space(16.0);
                egui::CollapsingHeader::new("Settings")
                    .default_open(false)
                    .show(ui, |ui| {
                        if settings_ui(ui, settings, rows, narrow) {
                            action = Some(HostsAction::SettingsChanged);
                        }
                    });
            });
        });
        action
    }
}

/// One settings row: its name and its controls. Wide: a grid row. Narrow: the name on a line of its own with
/// the controls under it.
fn settings_row(ui: &mut egui::Ui, narrow: bool, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    if narrow {
        ui.label(egui::RichText::new(name).strong());
        ui.horizontal_wrapped(add);
        ui.add_space(6.0);
    } else {
        ui.label(name);
        ui.horizontal(add);
        ui.end_row();
    }
}

/// A group of settings rows: a two-column grid when wide, a plain column when narrow.
fn settings_rows(ui: &mut egui::Ui, id: &str, narrow: bool, body: impl FnOnce(&mut egui::Ui)) {
    if narrow {
        ui.vertical(body);
    } else {
        egui::Grid::new(id)
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, body);
    }
}

/// The settings (docs/ux.md): the four rows up front (Resolution, Portrait, Codec, Bitrate) and the rest
/// under More (frame rate, Scaling mode, Virtual display per Host, Input grab, touch mode, audio, the Key combo
/// prefix, clipboard, finding Hosts). `hosts` gives the paired Hosts their own Virtual display row. True when
/// one changed.
fn settings_ui(ui: &mut egui::Ui, s: &mut Settings, hosts: &[HostRow], narrow: bool) -> bool {
    settings_ui_more(ui, s, hosts, narrow, None)
}

/// A paired Host's own Virtual display choice: Default (the switch above), On or Off.
fn virtual_display_host_ui(ui: &mut egui::Ui, s: &mut Settings, host: &HostRow) {
    let mut own = s.virtual_display_hosts.get(&host.unique_id).copied();
    let default = format!("Default ({})", if s.virtual_display { "on" } else { "off" });
    let text = match own {
        None => default.clone(),
        Some(true) => "On".to_string(),
        Some(false) => "Off".to_string(),
    };
    egui::ComboBox::from_id_salt(("virtual-display-host", &host.unique_id))
        .selected_text(text)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut own, None, default);
            ui.selectable_value(&mut own, Some(true), "On");
            ui.selectable_value(&mut own, Some(false), "Off");
        });
    if own != s.virtual_display_hosts.get(&host.unique_id).copied() {
        s.set_virtual_display_for(&host.unique_id, own);
    }
}

/// [`settings_ui`], with More opened (`Some(true)`) or closed (`Some(false)`) by the caller instead of the
/// person (layout tests and screenshots).
fn settings_ui_more(
    ui: &mut egui::Ui,
    s: &mut Settings,
    hosts: &[HostRow],
    narrow: bool,
    more_open: Option<bool>,
) -> bool {
    let before = s.clone();
    settings_rows(ui, "settings", narrow, |ui| {
        settings_row(ui, narrow, "Resolution", |ui| {
            egui::ComboBox::from_id_salt("resolution")
                .selected_text(match s.resolution {
                    ResolutionChoice::FollowWindow => "Follow window".to_string(),
                    fixed => fixed.to_string(),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut s.resolution,
                        ResolutionChoice::FollowWindow,
                        "Follow window",
                    );
                    for (width, height) in FIXED_SIZES {
                        ui.selectable_value(
                            &mut s.resolution,
                            ResolutionChoice::Fixed { width, height },
                            format!("{width}x{height}"),
                        );
                    }
                });
        });

        settings_row(ui, narrow, "Portrait", |ui| {
            for choice in PortraitChoice::ALL {
                ui.selectable_value(&mut s.portrait, choice, choice.label());
            }
        });

        settings_row(ui, narrow, "Codec · chroma", |ui| {
            ui.selectable_value(&mut s.codec, CodecChoice::Auto, "Auto");
            ui.selectable_value(&mut s.codec, CodecChoice::H264, "H.264");
            ui.selectable_value(&mut s.codec, CodecChoice::Hevc, "HEVC");
            ui.selectable_value(&mut s.codec, CodecChoice::Av1, "AV1");
            // Narrow: the chroma pair gets a line of its own instead of wrapping apart.
            if narrow {
                ui.end_row();
            } else {
                ui.separator();
            }
            ui.selectable_value(&mut s.chroma, ChromaChoice::Auto, "4:4:4 when able")
                .on_hover_text(
                    "4:4:4 when the Host and this device can (sharper coloured text), else 4:2:0",
                );
            ui.selectable_value(&mut s.chroma, ChromaChoice::Yuv420, "4:2:0 only")
                .on_hover_text("Always 4:2:0: less bitrate");
        });

        settings_row(ui, narrow, "Bitrate", |ui| {
            let mut auto = s.bitrate_kbps == 0;
            if ui.checkbox(&mut auto, "Auto").changed() {
                s.bitrate_kbps = if auto { 0 } else { 20_000 };
            }
            if !auto {
                ui.add(
                    egui::Slider::new(&mut s.bitrate_kbps, 2_000..=150_000)
                        .suffix(" kbps")
                        .logarithmic(true),
                );
            }
        });
    });

    egui::CollapsingHeader::new("More")
        .id_salt("settings-more")
        .default_open(false)
        .open(more_open)
        .show(ui, |ui| {
            settings_rows(ui, "settings-more", narrow, |ui| {
                settings_row(ui, narrow, "Frame rate", |ui| {
                    for fps in [30, 60, 120] {
                        ui.selectable_value(&mut s.fps, fps, format!("{fps}"));
                    }
                });

                settings_row(ui, narrow, "Scaling", |ui| {
                    for choice in ScalingChoice::ALL {
                        ui.selectable_value(&mut s.scaling, choice, choice.label());
                    }
                });

                settings_row(ui, narrow, "Virtual display", |ui| {
                    ui.checkbox(
                        &mut s.virtual_display,
                        "Ask Apollo for one sized to the Stream",
                    );
                });
                // Each paired Host can keep its own choice; the switch above is the default.
                for host in hosts.iter().filter(|h| h.paired && !h.unique_id.is_empty()) {
                    settings_row(ui, narrow, &format!("  {}", host.name), |ui| {
                        virtual_display_host_ui(ui, s, host);
                    });
                }

                // Phones have no Input grab: the keyboard and touch already go to the Stream.
                if !PHONE {
                    settings_row(ui, narrow, "Input grab", |ui| {
                        for choice in GrabChoice::ALL {
                            ui.selectable_value(&mut s.input_grab, choice, choice.label());
                        }
                    });
                }

                settings_row(ui, narrow, "Touch", |ui| {
                    for choice in TouchChoice::ALL {
                        ui.selectable_value(&mut s.touch, choice, choice.label());
                    }
                });

                settings_row(ui, narrow, "Audio", |ui| {
                    ui.checkbox(&mut s.audio, "Play the Host's sound here");
                });

                settings_row(ui, narrow, "Key combo prefix", |ui| {
                    egui::ComboBox::from_id_salt("combo-prefix")
                        .selected_text(match s.combo_prefix {
                            None => "As in input.toml".to_string(),
                            Some(p) => p.label(),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.combo_prefix, None, "As in input.toml");
                            for choice in PrefixChoice::ALL {
                                ui.selectable_value(
                                    &mut s.combo_prefix,
                                    Some(choice),
                                    choice.label(),
                                );
                            }
                        });
                });

                settings_row(ui, narrow, "Clipboard", |ui| {
                    ui.checkbox(&mut s.clipboard_sync, "Sync copied text with Apollo");
                });

                settings_row(ui, narrow, "Find Hosts", |ui| {
                    ui.checkbox(&mut s.discover_lan, "On the LAN");
                    ui.checkbox(&mut s.discover_tailscale, "Among Tailscale peers");
                });
            });
        });
    *s != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::MarginF32;

    /// An iPhone 16-sized screen in portrait (points), with its status bar and Dynamic Island inset.
    const PHONE: egui::Vec2 = egui::vec2(393.0, 852.0);
    const PHONE_INSETS: MarginF32 = MarginF32 {
        top: 59.0,
        left: 0.0,
        right: 0.0,
        bottom: 34.0,
    };

    fn row(name: &str, paired: bool) -> HostRow {
        HostRow {
            name: name.into(),
            unique_id: format!("id-{name}"),
            addresses: vec!["100.101.102.103:47989".into()],
            route: "Tailscale",
            saved: true,
            paired,
            online: true,
            busy: false,
            mac: None,
        }
    }

    /// Runs `ui` for two passes on a phone screen inside its safe area, and returns every widget's rectangle
    /// from the last one, and the safe area.
    fn lay_out(mut add: impl FnMut(&mut egui::Ui)) -> (Vec<egui::Rect>, egui::Rect) {
        let ctx = egui::Context::default();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, PHONE)),
            safe_area_insets: Some(egui::SafeAreaInsets(PHONE_INSETS)),
            ..Default::default()
        };
        for _ in 0..2 {
            ctx.run_ui(input(), |ui| {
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

    fn assert_inside(rects: &[egui::Rect], safe: egui::Rect) {
        assert!(!rects.is_empty());
        for r in rects {
            assert!(
                safe.expand(0.5).contains_rect(*r),
                "{r:?} is outside the safe area {safe:?}"
            );
        }
    }

    #[test]
    fn host_list_fits_a_portrait_phone() {
        let mut screen = HostsScreen {
            address: "my-desktop.tailnet-name.ts.net:47989".into(),
            searching: true,
            message: Some("Pairing failed: the Host did not answer in time".into()),
        };
        let rows = vec![
            row("a-desktop-with-a-very-long-hostname-indeed", false),
            row("laptop", true),
            HostRow {
                online: false,
                mac: "16:00:18:77:44:06".parse().ok(),
                ..row("sleeping-desktop", true)
            },
        ];
        let mut settings = Settings::default();
        let (rects, safe) = lay_out(|ui| {
            screen.show(ui, &rows, &mut settings);
        });
        assert_eq!(safe.top(), 59.0);
        assert_inside(&rects, safe);
    }

    #[test]
    fn settings_fit_a_portrait_phone() {
        let mut settings = Settings {
            bitrate_kbps: 20_000,
            ..Settings::default()
        };
        let hosts = [row("laptop", true)];
        let (rects, safe) = lay_out(|ui| {
            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                settings_ui(ui, &mut settings, &hosts, true);
            });
        });
        assert_inside(&rects, safe);
    }

    #[test]
    fn settings_with_more_open_fit_a_portrait_phone() {
        let mut settings = Settings {
            bitrate_kbps: 20_000,
            ..Settings::default()
        };
        // A paired Host with a long name gets its own Virtual display row; an unpaired one does not.
        let hosts = [
            row("a-desktop-with-a-very-long-hostname-indeed", true),
            row("laptop", false),
        ];
        let (folded, _) = lay_out(|ui| {
            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                settings_ui(ui, &mut settings, &hosts, true);
            });
        });
        let (rects, safe) = lay_out(|ui| {
            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                settings_ui_more(ui, &mut settings, &hosts, true, Some(true));
            });
        });
        // Opening More shows the rest of the rows: more widgets, all still inside the safe area's width and
        // below its top. With More open the rows are taller than a phone screen: the Host list scrolls there.
        assert!(
            rects.len() > folded.len() + 5,
            "{} vs {}",
            rects.len(),
            folded.len()
        );
        let below_top = egui::Rect::from_min_max(safe.min, egui::pos2(safe.max.x, f32::INFINITY));
        assert_inside(&rects, below_top);
    }

    /// Draws the settings (More folded and open) on a computer-sized and a phone-sized screen with the real
    /// egui renderer and writes PNGs to `LUMEN_SHOT_DIR`, for a person (or an agent) to look at. Needs a GPU,
    /// so it is ignored by default: `LUMEN_SHOT_DIR=/some/dir cargo test -p lumen-app settings_screenshots
    /// -- --ignored`.
    #[test]
    #[ignore = "needs a GPU and LUMEN_SHOT_DIR"]
    fn settings_screenshots() {
        let Some(dir) = std::env::var_os("LUMEN_SHOT_DIR") else {
            eprintln!("SKIP: set LUMEN_SHOT_DIR");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("a wgpu device");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let shots = [
            ("desktop-folded", egui::vec2(720.0, 360.0), false, false),
            ("desktop-more", egui::vec2(720.0, 520.0), false, true),
            ("phone-folded", PHONE, true, false),
            ("phone-more", PHONE, true, true),
            // The Host list itself, with an offline Host that offers Wake.
            ("hosts-desktop", egui::vec2(720.0, 360.0), false, false),
            ("hosts-phone", PHONE, true, false),
        ];
        let hosts = [row("desktop", true)];
        let list = [
            row("desktop", true),
            HostRow {
                online: false,
                mac: "16:00:18:77:44:06".parse().ok(),
                ..row("sleeping-desktop", true)
            },
            HostRow {
                online: false,
                ..row("old-laptop", true)
            },
        ];
        for (name, size, narrow, more) in shots {
            let mut settings = Settings::default();
            let ctx = egui::Context::default();
            let input = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                safe_area_insets: narrow.then_some(egui::SafeAreaInsets(PHONE_INSETS)),
                ..Default::default()
            };
            let mut renderer =
                egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
            let mut output = None;
            for _ in 0..3 {
                let mut out = ctx.run_ui(input(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        crate::shell::safe_area::inside(ui, |ui| {
                            if name.starts_with("hosts-") {
                                HostsScreen::default().show(ui, &list, &mut settings);
                                return;
                            }
                            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                                settings_ui_more(ui, &mut settings, &hosts, narrow, Some(more));
                            });
                        });
                    });
                });
                let mut textures = std::mem::take(&mut out.textures_delta);
                for (id, deltas) in &textures.set {
                    for delta in deltas {
                        renderer.update_texture(&device, &queue, *id, delta);
                    }
                }
                textures.clear();
                output = Some(out);
            }
            let output = output.unwrap();
            let (w, h) = (size.x as u32, size.y as u32);
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("settings shot"),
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
            let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
            let screen = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [w, h],
                pixels_per_point: output.pixels_per_point,
            };
            let mut encoder = device.create_command_encoder(&Default::default());
            let extra = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
            {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("settings shot"),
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
            let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("settings shot readback"),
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
            queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
            let slice = buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            let bytes = slice.get_mapped_range().expect("mapped readback");
            let mut pixels = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                let start = (y * row) as usize;
                pixels.extend_from_slice(&bytes[start..start + (w * 4) as usize]);
            }
            let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&pixels)
                .unwrap();
        }
    }
}
