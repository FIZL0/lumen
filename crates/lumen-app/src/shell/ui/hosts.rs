//! The Host list screen: saved and discovered Hosts, adding an address, and the four settings up front.

use crate::config::{CodecChoice, Settings};
use crate::hosts::HostRow;
use crate::portrait::PortraitChoice;
use crate::resolution::ResolutionChoice;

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
                    if !row.online {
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
                            if row.paired {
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
                        if settings_ui(ui, settings, narrow) {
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
/// under More (frame rate, virtual display, audio, clipboard, finding Hosts). True when one changed.
fn settings_ui(ui: &mut egui::Ui, s: &mut Settings, narrow: bool) -> bool {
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

        settings_row(ui, narrow, "Codec", |ui| {
            ui.selectable_value(&mut s.codec, CodecChoice::Auto, "Auto");
            ui.selectable_value(&mut s.codec, CodecChoice::H264, "H.264");
            ui.selectable_value(&mut s.codec, CodecChoice::Hevc, "HEVC");
            ui.selectable_value(&mut s.codec, CodecChoice::Av1, "AV1");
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
        .show(ui, |ui| {
            settings_rows(ui, "settings-more", narrow, |ui| {
                settings_row(ui, narrow, "Frame rate", |ui| {
                    for fps in [30, 60, 120] {
                        ui.selectable_value(&mut s.fps, fps, format!("{fps}"));
                    }
                });

                settings_row(ui, narrow, "Virtual display", |ui| {
                    ui.checkbox(
                        &mut s.virtual_display,
                        "Ask Apollo for one sized to the Stream",
                    );
                });

                settings_row(ui, narrow, "Audio", |ui| {
                    ui.checkbox(&mut s.audio, "Play the Host's sound here");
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
        let (rects, safe) = lay_out(|ui| {
            egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
                settings_ui(ui, &mut settings, true);
            });
        });
        assert_inside(&rects, safe);
    }
}
