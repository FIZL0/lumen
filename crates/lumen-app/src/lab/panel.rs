//! The Lab window's panel: the layout switch, the fake Hosts (on or off, slow link, the PIN typed at the Host while
//! pairing, Apollo's one-time PIN, remove), Add fake Host, and the prompt box that files a task.

use std::collections::HashMap;

use super::prompt::TaskKind;
use super::{HostKind, Lab, Layout, NewHost};

/// What the person did in the panel; the shell carries it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelAction {
    Layout(Layout),
    Add(NewHost),
    Remove(String),
    Online(String, bool),
    Slow(String, bool),
    /// Type this PIN at the fake Host, for the pairing that waits.
    TypePin(String, String),
    /// Make an Apollo one-time PIN with this passphrase.
    OneTimePin(String, String),
    /// Forget every Client the fake Host paired with.
    UnpairAll(String),
    /// File the prompt as a task of this kind.
    File(TaskKind, String),
}

/// What the panel keeps between frames.
#[derive(Default)]
pub struct Panel {
    pub new_host: NewHost,
    /// The PIN being typed at each fake Host.
    pins: HashMap<String, String>,
    passphrases: HashMap<String, String>,
    pub prompt: String,
    pub kind: TaskKind,
    /// The last thing to tell the person (a task filed, an error).
    pub status: Option<String>,
    /// A prompt is being filed.
    pub filing: bool,
}

/// Draws the panel. `app_pin` is the PIN the app shows while it pairs, which "Type lumen's PIN" types.
pub fn show(ui: &mut egui::Ui, panel: &mut Panel, lab: &Lab, layout: Layout, app_pin: Option<&str>) -> Vec<PanelAction> {
    let mut actions = Vec::new();
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("lumen UI lab");
        ui.label("Fake Hosts run inside lumen; nothing here touches your own lumen settings.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Layout:");
            for l in [Layout::Phone, Layout::Desktop] {
                let name = match l {
                    Layout::Phone => "Phone",
                    Layout::Desktop => "Desktop",
                };
                if ui.selectable_label(layout == l, name).clicked() && layout != l {
                    actions.push(PanelAction::Layout(l));
                }
            }
        });
        ui.separator();
        ui.heading("Fake Hosts");
        if lab.hosts().is_empty() {
            ui.label("None yet: add one below.");
        }
        for h in lab.hosts() {
            let id = h.unique_id.clone();
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong(&h.name);
                    ui.label(format!("{} · 127.0.0.1:{}", h.kind.label(), h.http_port));
                });
                ui.horizontal(|ui| {
                    let mut online = h.online;
                    if ui.checkbox(&mut online, "On").changed() {
                        actions.push(PanelAction::Online(id.clone(), online));
                    }
                    let mut slow = h.slow;
                    if ui.checkbox(&mut slow, "Slow link").changed() {
                        actions.push(PanelAction::Slow(id.clone(), slow));
                    }
                    if ui.button("Unpair all").on_hover_text("As Unpair all on the Host's own page").clicked() {
                        actions.push(PanelAction::UnpairAll(id.clone()));
                    }
                    if ui.button("Remove").clicked() {
                        actions.push(PanelAction::Remove(id.clone()));
                    }
                });
                if let Some(e) = lab.errors.get(&id) {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                let Some(fake) = lab.fake(&id) else {
                    if h.online {
                        ui.label("Not running.");
                    }
                    return;
                };
                let paired = fake.paired_clients().len();
                let mut state = format!("Paired Clients: {paired}");
                if let Some(app) = fake.running_app() {
                    state.push_str(&format!(" · app {app} runs · {} frames sent", fake.frames_sent()));
                }
                ui.label(state);
                if fake.waiting_for_pin() {
                    ui.colored_label(ui.visuals().warn_fg_color, "Pairing waits: type the PIN at this Host");
                    ui.horizontal(|ui| {
                        let pin = panel.pins.entry(id.clone()).or_default();
                        ui.add(egui::TextEdit::singleline(pin).hint_text("PIN").desired_width(60.0));
                        if ui.button("Type").clicked() {
                            actions.push(PanelAction::TypePin(id.clone(), std::mem::take(pin)));
                        }
                        if let Some(app_pin) = app_pin
                            && ui.button("Type lumen's PIN").clicked()
                        {
                            actions.push(PanelAction::TypePin(id.clone(), app_pin.to_string()));
                        }
                    });
                }
                if h.kind == HostKind::Apollo {
                    match fake.current_one_time_pin() {
                        Some((pin, pass)) => {
                            ui.label(format!("One-time PIN {pin}, passphrase {pass} (3 minutes)"));
                        }
                        None => {
                            ui.horizontal(|ui| {
                                let pass = panel.passphrases.entry(id.clone()).or_default();
                                ui.add(
                                    egui::TextEdit::singleline(pass)
                                        .hint_text("passphrase")
                                        .desired_width(100.0),
                                );
                                let ok = pass.chars().count() >= lumen_proto::pair_otp::MIN_PASSPHRASE_LEN;
                                if ui.add_enabled(ok, egui::Button::new("Make one-time PIN")).clicked() {
                                    actions.push(PanelAction::OneTimePin(id.clone(), pass.clone()));
                                }
                            });
                        }
                    }
                }
            });
        }
        ui.separator();
        ui.heading("Add fake Host");
        let new = &mut panel.new_host;
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut new.name).hint_text("e.g. studio-pc").desired_width(160.0));
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut new.kind, HostKind::Sunshine, "Sunshine");
            ui.radio_value(&mut new.kind, HostKind::Apollo, "Apollo");
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut new.online, "On");
            ui.checkbox(&mut new.paired, "Paired already");
            ui.checkbox(&mut new.slow, "Slow link");
        });
        if ui.button("Add fake Host").clicked() {
            actions.push(PanelAction::Add(new.clone()));
            new.name.clear();
        }
        ui.separator();
        ui.heading("File a task");
        ui.label("Say what is wrong or what you want; it is filed with a picture of the lumen window.");
        ui.horizontal(|ui| {
            for k in TaskKind::ALL {
                ui.radio_value(&mut panel.kind, k, k.label());
            }
        });
        ui.add(
            egui::TextEdit::multiline(&mut panel.prompt)
                .hint_text("The Settings sheet hides its last row behind the home indicator…")
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        let can_file = !panel.filing && !panel.prompt.trim().is_empty();
        if ui.add_enabled(can_file, egui::Button::new("File task")).clicked() {
            actions.push(PanelAction::File(panel.kind, panel.prompt.trim().to_string()));
        }
        if panel.filing {
            ui.label("Filing…");
        }
        if let Some(s) = &panel.status {
            ui.label(s);
        }
    });
    actions
}
