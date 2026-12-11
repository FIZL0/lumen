//! The stats overlay: one line in the top-left corner (fps · ping · drops · decode ms · latency).

use crate::stats::StreamStats;

pub fn show(ctx: &egui::Context, stats: Option<&StreamStats>, status: &str) {
    egui::Area::new(egui::Id::unique("lumen-stats"))
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(170))
                .corner_radius(4.0)
                .inner_margin(6.0)
                .show(ui, |ui| {
                    let line = match stats {
                        Some(s) => format!("{} · {status}", s.one_line()),
                        None => status.to_string(),
                    };
                    ui.label(
                        egui::RichText::new(line)
                            .monospace()
                            .color(egui::Color32::WHITE),
                    );
                });
        });
}
