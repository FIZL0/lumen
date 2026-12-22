//! The dark, see-through HUD of iOS 5, which the lines and hints over the Stream are drawn on. It is dark whatever
//! the device's theme: the Host's desktop behind it can be any colour.

use egui::{Color32, Stroke, TextStyle, Ui};

use crate::shell::ui::look::ios5;

/// Dark enough for white text over a white desktop.
const FILL: Color32 = Color32::from_black_alpha(190);
/// The line around it, which shows where it ends over a black desktop.
const RIM: Color32 = Color32::from_rgba_premultiplied(70, 70, 70, 70);

/// A rounded HUD around `body`, `margin` points inside its edge: white text in the kit's font.
pub fn show<R>(ui: &mut Ui, margin: i8, body: impl FnOnce(&mut Ui) -> R) -> R {
    ios5::install_font(ui.ctx());
    egui::Frame::new()
        .fill(FILL)
        .stroke(Stroke::new(1.0, RIM))
        .corner_radius(10.0)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.style_mut().visuals = egui::Visuals::dark();
            ui.visuals_mut().override_text_color = Some(Color32::WHITE);
            let font = |size, bold| ios5::font(ui.ctx(), size, bold);
            let styles = [
                (TextStyle::Heading, font(18.0, true)),
                (TextStyle::Body, font(15.0, false)),
                // Key names: bold, not a typewriter's.
                (TextStyle::Monospace, font(15.0, true)),
            ];
            ui.style_mut().text_styles.extend(styles);
            body(ui)
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG's contrast of white with the grey `level` (0 to 1, sRGB).
    fn white_on(level: f32) -> f32 {
        let linear = if level <= 0.04045 {
            level / 12.92
        } else {
            ((level + 0.055) / 1.055).powf(2.4)
        };
        1.05 / (linear + 0.05)
    }

    #[test]
    fn white_text_is_readable_over_a_white_and_a_black_desktop() {
        for desktop in [1.0, 0.0] {
            let through = desktop * (1.0 - f32::from(FILL.a()) / 255.0);
            assert!(white_on(through) >= 7.0, "over {desktop}");
        }
    }
}
