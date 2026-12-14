//! The stats overlay in the top-left corner: off, one line, or full (`crate::stats::overlay_lines`).

use crate::stats::{StatsLevel, StreamStats, overlay_lines};

pub fn show(
    ctx: &egui::Context,
    level: StatsLevel,
    stats: Option<&StreamStats>,
    status: &str,
    codec: &str,
    bitrate_kbps: u32,
    started: bool,
) {
    let lines = overlay_lines(level, stats, status, codec, bitrate_kbps, started);
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("lumen-stats"))
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(170))
                .corner_radius(4.0)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    for line in lines {
                        ui.label(
                            egui::RichText::new(line)
                                .monospace()
                                .color(egui::Color32::WHITE),
                        );
                    }
                });
        });
}
