//! Greyed-out blue buttons can be read: their words against the blue behind them, in light and dark. The phone's
//! look measures its own with [`least_contrast`] too.

use egui::{Color32, Rect, Shape, Ui, vec2};

use super::{DARK, Kind, LIGHT, button_at_least};
use crate::shell::ui::shots::input_with;

/// The least contrast between a greyed-out button's words and its blue.
pub(in super::super) const LEAST: f32 = 3.0;

/// `top` painted over `under`, blended as the window's surface does (it is not sRGB).
fn over(top: Color32, under: Color32) -> Color32 {
    let left = 1.0 - f32::from(top.a()) / 255.0;
    let mix = |t: u8, u: u8| (f32::from(t) + f32::from(u) * left).round().min(255.0) as u8;
    Color32::from_rgb(mix(top.r(), under.r()), mix(top.g(), under.g()), mix(top.b(), under.b()))
}

/// WCAG's contrast between two opaque colours, from 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    let light = |c: Color32| {
        let c = egui::Rgba::from(c);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
    };
    light(a).max(light(b)) / light(a).min(light(b))
}

/// What a greyed-out button paints: its fill's colours by height, and its words' colour and where their ink is.
fn greyed_out(
    theme: egui::Theme,
    button: impl Fn(&mut Ui),
) -> (Vec<(f32, Color32)>, Color32, Rect) {
    let ctx = egui::Context::default();
    ctx.set_theme(theme);
    let mut shapes = Vec::new();
    for time in 0..2 {
        let raw = input_with(vec2(700.0, 420.0), None, f64::from(time), vec![]);
        let mut out = ctx.run_ui(raw, |ui| {
            ui.add_enabled_ui(false, &button);
        });
        std::mem::take(&mut out.textures_delta).clear();
        shapes = out.shapes;
    }
    let (mut fill, mut words) = (Vec::new(), None);
    for clipped in shapes {
        match clipped.shape {
            Shape::Mesh(mesh) => fill.extend(mesh.vertices.iter().map(|v| (v.pos.y, v.color))),
            // The emboss comes first, the words last.
            Shape::Text(text) => {
                let colour = text.override_text_color.expect("the words' colour");
                let ink = text.galley.mesh_bounds.translate(text.pos.to_vec2());
                words = Some((colour.gamma_multiply(text.opacity_factor), ink));
            }
            _ => {}
        }
    }
    fill.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (colour, ink) = words.expect("the button's words");
    (fill, colour, ink)
}

/// The colour of `fill` at the height `y`.
fn at(fill: &[(f32, Color32)], y: f32) -> Color32 {
    let next = fill.partition_point(|stop| stop.0 <= y);
    let ((y0, c0), (y1, c1)) = (fill[next - 1], fill[next]);
    c0.lerp_to_gamma(c1, (y - y0) / (y1 - y0))
}

/// The least contrast, over the height of its words, of what `button` draws greyed out on `ground`.
pub(in super::super) fn least_contrast(
    theme: egui::Theme,
    ground: Color32,
    button: impl Fn(&mut Ui),
) -> f32 {
    let (fill, words, ink) = greyed_out(theme, button);
    let steps = (ink.height() * 2.0) as usize;
    (0..=steps)
        .map(|i| {
            let behind = over(at(&fill, ink.top() + i as f32 / 2.0), ground);
            contrast(over(words, behind), behind)
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn a_greyed_out_blue_button_can_be_read_in_light_and_dark() {
    let mut pale = Vec::new();
    for (theme, p) in [(egui::Theme::Light, &LIGHT), (egui::Theme::Dark, &DARK)] {
        // Connect is on the pane, Pair on a sheet.
        for (kind, ground) in [(Kind::Round, p.pane), (Kind::Aqua, p.sheet)] {
            let least = least_contrast(theme, ground, |ui| {
                button_at_least(ui, "Connect", kind, 96.0);
            });
            eprintln!("{theme:?} {kind:?}: {least:.2}:1");
            if least < LEAST {
                pale.push(format!("{theme:?} {kind:?} {least:.2}:1"));
            }
        }
    }
    assert!(pale.is_empty(), "less than {LEAST}:1: {pale:?}");
}
