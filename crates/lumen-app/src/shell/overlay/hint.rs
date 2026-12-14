//! The one-time hint at the first Stream that names the Key combo prefix (option A of docs/ux.md: a new user
//! has to learn the prefix, and nothing else over the desktop tells them). Whether it was shown is kept in the
//! config ([`crate::config::AppConfig::take_prefix_hint`]).

use std::time::Duration;

/// How long the hint stays once the Stream is up (it goes sooner when the prefix is held).
pub const SHOW_FOR: Duration = Duration::from_secs(8);

/// The hint's text for this prefix, such as `Ctrl+Alt+Shift`.
pub fn text(prefix: &str) -> String {
    format!("Hold {prefix} to see the Key combos")
}

pub fn show(ctx: &egui::Context, prefix: &str) {
    egui::Area::new(egui::Id::unique("lumen-prefix-hint"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 16.0])
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(190))
                .corner_radius(6.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(text(prefix))
                            .size(16.0)
                            .color(egui::Color32::WHITE),
                    );
                });
        });
}
