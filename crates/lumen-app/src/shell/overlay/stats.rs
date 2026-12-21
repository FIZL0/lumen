//! The stats overlay in the top-left corner: off, one line, or full (`crate::stats::overlay_lines`).

use crate::shell::ui::look::ios5;
use crate::stats::{StatsLevel, StreamStats, overlay_lines, with_notice};

/// The status says that lumen is at work (setting up, resizing, reconnecting): those end in "…".
fn working(status: &str) -> bool {
    status.ends_with('…')
}

/// `notice` is a [`crate::stats::StatusNotice`] still showing, drawn on top whatever the level.
/// While lumen is at work on the Stream, a spinner turns beside the lines.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &egui::Context,
    level: StatsLevel,
    stats: Option<&StreamStats>,
    status: &str,
    codec: &str,
    bitrate_kbps: u32,
    started: bool,
    notice: Option<&str>,
) {
    let lines = with_notice(
        overlay_lines(level, stats, status, codec, bitrate_kbps, started),
        notice,
    );
    if lines.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("lumen-stats"))
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // As far from the right edge as from the left one.
            ui.set_max_width(ctx.content_rect().width() - 16.0);
            super::hud::show(ui, 8, |ui| {
                ui.horizontal_top(|ui| {
                    if working(status) {
                        ios5::spinner(ui, false);
                    }
                    ui.vertical(|ui| {
                        for line in lines {
                            ui.label(egui::RichText::new(line).size(13.0));
                        }
                    });
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::StatusNotice;

    #[test]
    fn a_spinner_only_while_lumen_is_at_work() {
        for notice in [StatusNotice::busy_restart(), StatusNotice::link_restart()] {
            assert!(working(notice.text()));
        }
        assert!(working("Resizing to 1280x800…"));
        assert!(!working("1920x1080 HEVC (vaapi)"));
        assert!(!working("The Host has only one display"));
    }
}
