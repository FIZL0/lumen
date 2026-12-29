//! The small pictures beside the Edge menu's options, drawn as egui shapes (egui's own fonts have no such
//! symbols). Each is one colour, in lines and plain fills like iOS 5's toolbar glyphs, and fits a square: the
//! button that holds it gives the colour and the emboss, as it does for its words.

use egui::epaint::PathShape;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The pictures [`paint`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    /// End Stream: the power symbol.
    Power,
    /// Disconnect: an arrow out of a doorway.
    Leave,
    /// Next display: a monitor on its stand.
    Monitor,
    /// Stats: three bars of a chart.
    Chart,
    /// Paste as typing: a clipboard.
    Clipboard,
    /// Ctrl+Alt+Del: a padlock.
    Lock,
    /// Portrait: a phone in a turning arrow.
    Rotate,
    /// A Host key combo: a keyboard.
    Keyboard,
    /// Fit the picture: the four corners of a frame.
    Fit,
}

#[cfg(test)]
impl Glyph {
    pub const ALL: [Glyph; 9] = [
        Glyph::Power,
        Glyph::Leave,
        Glyph::Monitor,
        Glyph::Chart,
        Glyph::Clipboard,
        Glyph::Lock,
        Glyph::Rotate,
        Glyph::Keyboard,
        Glyph::Fit,
    ];
}

/// The side of the square a glyph is drawn in beside a button's words, in points.
pub const SIZE: f32 = 22.0;

/// Points along the circle round `c` of radius `r`, from angle `from` to `to` (radians, clockwise from the right,
/// as egui's y goes down).
fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = ((to - from).abs() * r / 2.0).ceil().max(4.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

/// Draws `glyph` in `rect` (a square fits it best) in `colour`.
pub fn paint(painter: &Painter, rect: Rect, glyph: Glyph, colour: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    // A point of the square, `x` and `y` from -1 to 1 across it.
    let at = |x: f32, y: f32| c + vec2(x, y) * s / 2.0;
    let line = Stroke::new((s * 0.09).max(1.5), colour);
    let thin = Stroke::new((s * 0.065).max(1.2), colour);
    let fill = |painter: &Painter, min: Pos2, max: Pos2, round: f32| {
        painter.rect_filled(Rect::from_min_max(min, max), round, colour);
    };
    let outline = |painter: &Painter, min: Pos2, max: Pos2, round: f32, stroke: Stroke| {
        painter.rect_stroke(
            Rect::from_min_max(min, max),
            round,
            stroke,
            StrokeKind::Middle,
        );
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    match glyph {
        Glyph::Power => {
            // A ring open at the top, and the line through the gap.
            let gap = 0.55;
            let ring = arc(c, s * 0.38, -FRAC_PI_2 + gap, 3.0 * FRAC_PI_2 - gap);
            painter.add(PathShape::line(ring, line));
            painter.line_segment([at(0.0, -0.92), at(0.0, -0.1)], line);
        }
        Glyph::Leave => {
            // A doorway open at the right, and an arrow out through it.
            let door = [(0.1, -0.84), (-0.8, -0.84), (-0.8, 0.84), (0.1, 0.84)];
            let door = door.map(|(x, y)| at(x, y)).to_vec();
            painter.add(PathShape::line(door, line));
            painter.line_segment([at(-0.3, 0.0), at(0.5, 0.0)], line);
            painter.add(PathShape::convex_polygon(
                vec![at(0.4, -0.42), at(0.92, 0.0), at(0.4, 0.42)],
                colour,
                Stroke::NONE,
            ));
        }
        Glyph::Monitor => {
            outline(painter, at(-0.9, -0.78), at(0.9, 0.42), s * 0.06, line);
            fill(painter, at(-0.09, 0.42), at(0.09, 0.72), 0.0);
            fill(painter, at(-0.45, 0.68), at(0.45, 0.84), s * 0.04);
        }
        Glyph::Chart => {
            for (x, top) in [(-0.75, 0.2), (-0.2, -0.3), (0.35, -0.8)] {
                fill(painter, at(x, top), at(x + 0.4, 0.8), s * 0.03);
            }
            painter.line_segment([at(-0.92, 0.9), at(0.92, 0.9)], thin);
        }
        Glyph::Clipboard => {
            outline(painter, at(-0.66, -0.7), at(0.66, 0.92), s * 0.08, line);
            // The clip over its top edge.
            fill(painter, at(-0.32, -0.9), at(0.32, -0.56), s * 0.06);
            for y in [-0.2, 0.15, 0.5] {
                painter.line_segment([at(-0.36, y), at(0.36, y)], thin);
            }
        }
        Glyph::Lock => {
            let shackle = arc(at(0.0, -0.3), s * 0.27, PI, 2.0 * PI);
            let (left, right) = (shackle[0], shackle[shackle.len() - 1]);
            let mut path = vec![pos2(left.x, at(0.0, 0.0).y)];
            path.extend(shackle);
            path.push(pos2(right.x, at(0.0, 0.0).y));
            painter.add(PathShape::line(path, line));
            fill(painter, at(-0.72, -0.08), at(0.72, 0.9), s * 0.08);
        }
        Glyph::Rotate => {
            // A phone, and an arrow turning round it.
            outline(painter, at(-0.26, -0.44), at(0.26, 0.44), s * 0.05, thin);
            let r = s * 0.36;
            let (from, to) = (-FRAC_PI_2 + 0.35, PI + 0.2);
            painter.add(PathShape::line(arc(c, r, from, to), line));
            // Its head at the end, pointing on round the circle.
            let end = c + vec2(to.cos(), to.sin()) * r;
            let along = vec2(-to.sin(), to.cos());
            let out = vec2(to.cos(), to.sin());
            let head = s * 0.17;
            painter.add(PathShape::convex_polygon(
                vec![end + along * head * 1.1, end + out * head, end - out * head],
                colour,
                Stroke::NONE,
            ));
        }
        Glyph::Keyboard => {
            outline(painter, at(-0.94, -0.56), at(0.94, 0.56), s * 0.07, thin);
            let key = Vec2::splat(s * 0.1);
            for (row, y) in [-0.26, 0.04].into_iter().enumerate() {
                let keys = if row == 0 { 5 } else { 4 };
                let left = if row == 0 { -0.6 } else { -0.45 };
                for i in 0..keys {
                    let centre = at(left + i as f32 * 0.3, y);
                    painter.rect_filled(Rect::from_center_size(centre, key), 0.5, colour);
                }
            }
            fill(painter, at(-0.42, 0.24), at(0.42, 0.36), 0.5);
        }
        Glyph::Fit => {
            let (a, b) = (0.86, 0.36);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                painter.add(PathShape::line(
                    vec![at(x * a, y * b), at(x * a, y * a), at(x * b, y * a)],
                    line,
                ));
            }
            outline(painter, at(-0.36, -0.28), at(0.36, 0.28), s * 0.04, thin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes painting `glyph` adds, as their painted rectangles.
    fn painted(glyph: Glyph, rect: Rect) -> Vec<Rect> {
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint(ui.painter(), rect, glyph, Color32::BLACK);
        });
        out.textures_delta.clear();
        for clipped in &out.shapes {
            rects.push(clipped.shape.visual_bounding_rect());
        }
        rects
    }

    #[test]
    fn every_glyph_draws_inside_its_square() {
        let square = Rect::from_min_size(pos2(40.0, 60.0), Vec2::splat(SIZE));
        for glyph in Glyph::ALL {
            let shapes = painted(glyph, square);
            assert!(!shapes.is_empty(), "{glyph:?} draws nothing");
            for shape in shapes {
                // The lines' width may reach a little over.
                assert!(
                    square.expand(1.5).contains_rect(shape),
                    "{glyph:?}: {shape:?}"
                );
            }
        }
    }

    #[test]
    fn no_two_glyphs_look_the_same() {
        let square = Rect::from_min_size(Pos2::ZERO, Vec2::splat(SIZE));
        let looks: Vec<_> = Glyph::ALL
            .iter()
            .map(|&g| format!("{:?}", painted(g, square)))
            .collect();
        for (i, a) in looks.iter().enumerate() {
            for b in &looks[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
