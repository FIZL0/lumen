//! The Key combo cheat sheet, shown while the prefix is held (option A of docs/ux.md: nothing else is drawn over
//! the desktop).

use std::time::Duration;

use lumen_input::{Action, Bindings, Modifier};

use crate::server_commands::HostCommands;

/// How long the prefix must be held before the sheet shows.
pub const HOLD: Duration = Duration::from_millis(500);

fn describe(action: Action) -> &'static str {
    match action {
        Action::ToggleGrab => "Input grab on/off",
        Action::ToggleFullscreen => "Fullscreen",
        Action::Quit => "End the Stream",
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

/// Draws the sheet: the Key combos, then the Host's commands with their digit (Apollo).
pub fn show(ctx: &egui::Context, bindings: &Bindings, host_commands: &HostCommands) {
    egui::Area::new(egui::Id::unique("lumen-combo-sheet"))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.heading(format!("{} +", prefix_text(bindings)));
                    ui.add_space(8.0);
                    egui::Grid::new("combos")
                        .num_columns(2)
                        .spacing([24.0, 6.0])
                        .show(ui, |ui| {
                            for action in Action::ALL {
                                if let Some(key) = bindings.key_for(action) {
                                    ui.label(egui::RichText::new(key.name()).monospace().strong());
                                    ui.label(describe(action));
                                    ui.end_row();
                                }
                            }
                        });
                    host_commands.sheet(ui);
                });
        });
}
