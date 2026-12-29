//! The Key combo cheat sheet, shown while the prefix is held (option A of docs/ux.md: nothing else is drawn over
//! the desktop).

use std::time::Duration;

use lumen_input::{Action, Bindings, Modifier};

use crate::host_combos::{HostCombo, chord_keys};
use crate::permissions::Refused;
use crate::server_commands::HostCommands;

/// A Key combo the Host refuses, and what it refuses: grey, still readable on the dark HUD.
const GREY: egui::Color32 = egui::Color32::from_gray(140);

/// How long the prefix must be held before the sheet shows.
pub const HOLD: Duration = Duration::from_millis(500);

fn describe(action: Action) -> &'static str {
    match action {
        Action::ToggleGrab => "Input grab on/off",
        Action::ToggleFullscreen => "Fullscreen",
        Action::Quit => "End the Stream",
        Action::Disconnect => "Disconnect (the app stays open)",
        Action::NextDisplay => "Next Host display",
        Action::ToggleStats => "Stats overlay",
        Action::PasteAsTyping => "Type the clipboard",
        Action::SendCtrlAltDel => "Send Ctrl+Alt+Del",
        Action::TogglePortrait => "Portrait mode",
        Action::FitPicture => "Fit picture (undo zoom)",
    }
}

/// The prefix as text, such as `Ctrl+Alt+Shift`.
pub fn prefix_text(bindings: &Bindings) -> String {
    Modifier::ALL
        .iter()
        .filter(|m| bindings.prefix().contains(m))
        .map(|m| m.name())
        .collect::<Vec<_>>()
        .join("+")
}

/// Draws the sheet: the Key combos (grey when the Host refuses what they do), what the Host refuses, the
/// person's Host key combos with their digit, then the Host's commands with theirs (Apollo).
pub fn show(
    ctx: &egui::Context,
    bindings: &Bindings,
    combos: &[HostCombo],
    host_commands: &HostCommands,
    refused: &Refused,
) {
    egui::Area::new(egui::Id::unique("lumen-combo-sheet"))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            super::hud::show(ui, 14, |ui| {
                ui.heading(format!("{} +", prefix_text(bindings)));
                ui.add_space(8.0);
                egui::Grid::new("combos")
                    .num_columns(2)
                    .spacing([24.0, 3.0])
                    .show(ui, |ui| {
                        for action in Action::ALL {
                            if let Some(key) = bindings.key_for(action) {
                                let mut name = egui::RichText::new(key.name()).monospace().strong();
                                let mut what = egui::RichText::new(describe(action));
                                if refused.refuses(action) {
                                    (name, what) = (name.color(GREY), what.color(GREY));
                                }
                                ui.label(name);
                                ui.label(what);
                                ui.end_row();
                            }
                        }
                    });
                if let Some(line) = refused.line() {
                    ui.add_space(8.0);
                    // As wide as the combos, not one long line.
                    ui.set_max_width(ui.min_rect().width().max(260.0));
                    ui.label(egui::RichText::new(line).size(13.0));
                }
                combo_rows(ui, bindings, combos, host_commands);
                host_commands.sheet(ui);
            });
        });
}

/// The person's Host key combos, each with the digit that sends it (nothing when there are none).
fn combo_rows(
    ui: &mut egui::Ui,
    bindings: &Bindings,
    combos: &[HostCombo],
    host_commands: &HostCommands,
) {
    if combos.is_empty() {
        return;
    }
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Host key combos").strong());
    ui.add_space(4.0);
    let digits = chord_keys(combos.len(), bindings, host_commands);
    egui::Grid::new("host-key-combos")
        .num_columns(2)
        .spacing([24.0, 3.0])
        .show(ui, |ui| {
            for (combo, digit) in combos.iter().zip(digits) {
                let digit = digit.map_or("", lumen_input::Key::name);
                ui.label(egui::RichText::new(digit).monospace().strong());
                ui.label(if combo.name.is_empty() {
                    combo.keys_text()
                } else {
                    format!("{} ({})", combo.name, combo.keys_text())
                });
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_input::Key;

    #[test]
    fn lists_the_host_key_combos_with_their_digits() {
        let combo = |name: &str, modifier, key| HostCombo {
            name: name.to_string(),
            modifiers: [modifier].into(),
            key: Some(key),
        };
        let combos = [
            combo("Show desktop", Modifier::Super, Key::D),
            combo("", Modifier::Alt, Key::F4),
        ];
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                show(
                    ui.ctx(),
                    &Bindings::default(),
                    &combos,
                    &HostCommands::default(),
                    &Refused::default(),
                );
            });
            texts = crate::shell::phone_shots::painted(&out);
            out.textures_delta.clear();
        }
        let texts: Vec<&str> = texts.iter().map(|(t, _)| t.as_str()).collect();
        let want = [
            "Host key combos",
            "0",
            "Show desktop (Super+D)",
            "9",
            "Alt+F4",
        ];
        assert!(texts.windows(5).any(|w| w == want), "{texts:?}");
    }
}
