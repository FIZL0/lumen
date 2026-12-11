//! The Host list screen: saved and discovered Hosts, adding an address, and the four settings up front.

use crate::config::{CodecChoice, Settings};
use crate::hosts::HostRow;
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

impl HostsScreen {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[HostRow],
        settings: &mut Settings,
    ) -> Option<HostsAction> {
        let mut action = None;
        egui::Frame::new().inner_margin(24.0).show(ui, |ui| {
            ui.horizontal(|ui| {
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
                ui.horizontal(|ui| {
                    let dot = if row.online {
                        egui::Color32::from_rgb(90, 200, 120)
                    } else {
                        egui::Color32::GRAY
                    };
                    let (spot, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(spot.center(), 4.0, dot);
                    ui.label(egui::RichText::new(&row.name).strong());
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
                    ui.weak(detail);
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
                    });
                });
                ui.separator();
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Address");
                ui.add(
                    egui::TextEdit::singleline(&mut self.address)
                        .hint_text("host, host:port or [v6]:port"),
                );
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
                    if settings_ui(ui, settings) {
                        action = Some(HostsAction::SettingsChanged);
                    }
                });
        });
        action
    }
}

/// The four settings up front: resolution, fps, codec and bitrate (plus virtual display and audio). True when one
/// changed.
fn settings_ui(ui: &mut egui::Ui, s: &mut Settings) -> bool {
    let before = s.clone();
    egui::Grid::new("settings")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            ui.label("Resolution");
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
            ui.end_row();

            ui.label("Frame rate");
            ui.horizontal(|ui| {
                for fps in [30, 60, 120] {
                    ui.selectable_value(&mut s.fps, fps, format!("{fps}"));
                }
            });
            ui.end_row();

            ui.label("Codec");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut s.codec, CodecChoice::Auto, "Auto");
                ui.selectable_value(&mut s.codec, CodecChoice::H264, "H.264");
                ui.selectable_value(&mut s.codec, CodecChoice::Hevc, "HEVC");
                ui.selectable_value(&mut s.codec, CodecChoice::Av1, "AV1");
            });
            ui.end_row();

            ui.label("Bitrate");
            ui.horizontal(|ui| {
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
            ui.end_row();

            ui.label("Virtual display");
            ui.checkbox(
                &mut s.virtual_display,
                "Ask Apollo for one sized to the Stream",
            );
            ui.end_row();

            // Phones follow the way the device is held instead.
            if !crate::portrait::follows_device() {
                ui.label("Portrait");
                ui.checkbox(&mut s.portrait, "Ask for a tall Stream");
                ui.end_row();
            }

            ui.label("Audio");
            ui.checkbox(&mut s.audio, "Play the Host's sound here");
            ui.end_row();

            ui.label("Find Hosts");
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.discover_lan, "On the LAN");
                ui.checkbox(&mut s.discover_tailscale, "Among Tailscale peers");
            });
            ui.end_row();
        });
    *s != before
}
