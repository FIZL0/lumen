//! The iOS 5 kit's paint: its colours (light: iFizBox's iOS 5 Classic; dark: its iOS 5 dark, gunmetal), the
//! vertex-coloured meshes its gradients are made of, its font, and the pieces the screens had no use for yet
//! (segmented control, dark button, alert, action sheet, skeleton row, large spinner). [`super`] draws the pieces
//! every screen shares with it.

// Some pieces wait for their screens: the Host list (F64b), Settings and pairing (F64c), connecting (F64d) and the
// Edge menu (F64e). Until then only the kit's own pictures and tests use them.
#![cfg_attr(not(test), allow(dead_code))]

use std::sync::Arc;

use egui::epaint::{Mesh, PathShape};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Galley, Id,
    Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};

use super::motion;
use crate::shell::ui::transition::Enter;

pub(super) const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub(super) const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

pub(super) const fn black(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(0, 0, 0, alpha)
}

/// A gradient: colours at fractions of the way from top to bottom. Two at the same fraction are a hard line.
type Stops = [(f32, Color32)];
type Split = [(f32, Color32); 4];
type Plain = [(f32, Color32); 2];

/// iOS 5's gloss: `a` to `b` over the top half, a hard line, `c` to `d` below it.
const fn split(a: Color32, b: Color32, c: Color32, d: Color32) -> Split {
    [(0.0, a), (0.5, b), (0.5, c), (1.0, d)]
}

const fn plain(a: Color32, b: Color32) -> Plain {
    [(0.0, a), (1.0, b)]
}

// ---- Colours ----

/// What differs between light and dark.
pub struct Palette {
    dark: bool,
    pub text: Color32,
    pub subtitle: Color32,
    /// Dimmed text on the ground, and a field's hint.
    pub weak: Color32,
    pub detail: Color32,
    /// Headings and notes on the ground, and the colour of the emboss 1 point under (or over) them.
    pub head: Color32,
    pub emboss: (f32, Color32),
    pub table: Color32,
    pub table_edge: Color32,
    /// The faint line inside a table's top edge.
    pub table_inset: Color32,
    pub divider: Color32,
    pub divider_light: Color32,
    pub field: Color32,
    pub field_edge: Color32,
    pub danger: Color32,
    pub chevron: Color32,
    /// A slider's knob.
    pub knob: Color32,
    /// The pinstripes: a colour and its width in points, over and over.
    stripes: &'static [(f32, Color32)],
    placeholder: Color32,
    sheen: Color32,
    /// A message's fill, edge and text.
    pub message: (Color32, Color32, Color32),
}

static LIGHT: Palette = Palette {
    dark: false,
    text: Color32::BLACK,
    subtitle: rgb(0x7f7f7f),
    weak: rgb(0x5f6a80),
    detail: rgb(0x385487),
    head: rgb(0x4c566c),
    emboss: (1.0, white(191)),
    table: rgb(0xf7f7f7),
    table_edge: rgb(0xb7b9bd),
    table_inset: black(26),
    divider: rgb(0xc9c9c9),
    divider_light: Color32::WHITE,
    field: Color32::WHITE,
    field_edge: rgb(0xb7b9bd),
    danger: rgb(0xb5322c),
    chevron: rgb(0x7f7f7f),
    knob: rgb(0xeeeeee),
    stripes: &[
        (4.0, rgb(0xc5ccd4)),
        (1.0, rgb(0xc6cdd3)),
        (2.0, rgb(0xcbd2d8)),
    ],
    placeholder: rgb(0xd5d8de),
    sheen: white(170),
    message: (rgb(0xfdf5c4), rgb(0xd9c35a), rgb(0x4a3d00)),
};

static DARK: Palette = Palette {
    dark: true,
    text: Color32::WHITE,
    subtitle: rgb(0xc3c8d0),
    weak: rgb(0x9aa3b2),
    detail: rgb(0xa9c4f2),
    head: rgb(0xe4e8ef),
    emboss: (-1.0, black(204)),
    table: rgb(0x3b3f46),
    table_edge: rgb(0x15171a),
    table_inset: white(10),
    divider: rgb(0x202226),
    divider_light: white(20),
    field: rgb(0x2b2e33),
    field_edge: rgb(0x15171a),
    danger: rgb(0xff7b6b),
    chevron: rgb(0xc3c8d0),
    knob: rgb(0x6a6f78),
    stripes: &[(2.5, rgb(0x2b2e33)), (5.5, rgb(0x303338))],
    placeholder: rgb(0x535861),
    sheen: white(30),
    message: (rgb(0x4a4115), rgb(0x8a7a2a), rgb(0xfff3b0)),
};

impl Palette {
    /// The ground's main colour, without its stripes.
    pub fn ground(&self) -> Color32 {
        self.stripes[self.stripes.len() - 1].1
    }
}

/// The colours for `ui`: egui follows the device's light or dark setting.
pub fn palette(ui: &Ui) -> &'static Palette {
    of(ui.visuals().dark_mode)
}

fn of(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// The blue of a row under the finger.
pub const PRESSED_ROW: Plain = plain(rgb(0x85a7e9), rgb(0x2765db));

/// The dark theme's gloss, laid over its own smooth gradients.
const DARK_GLOSS: Split = split(white(71), white(26), black(77), black(26));
const DARK_GLOSS_PRESSED: Split = split(white(15), white(5), black(71), black(31));

// ---- Meshes ----

/// The outline of `rect` with rounded corners, clockwise from the top left.
pub fn rounded(rect: Rect, radius: f32) -> Vec<Pos2> {
    rounded_ends(rect, radius, radius)
}

/// [`rounded`] with one radius for the two top corners and one for the two bottom ones.
pub fn rounded_ends(rect: Rect, top: f32, bottom: f32) -> Vec<Pos2> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let most = rect.width().min(rect.height()) / 2.0;
    let (t, b) = (top.min(most), bottom.min(most));
    let corners = [
        (pos2(rect.left() + t, rect.top() + t), t, PI),
        (pos2(rect.right() - t, rect.top() + t), t, PI + FRAC_PI_2),
        (pos2(rect.right() - b, rect.bottom() - b), b, 0.0),
        (pos2(rect.left() + b, rect.bottom() - b), b, FRAC_PI_2),
    ];
    let mut points = Vec::with_capacity(36);
    for (centre, r, from) in corners {
        let steps = if r > 0.0 { 8 } else { 0 };
        for i in 0..=steps {
            let a = from + FRAC_PI_2 * i as f32 / 8.0;
            points.push(centre + vec2(a.cos(), a.sin()) * r);
        }
    }
    points
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| egui::lerp(f32::from(x)..=f32::from(y), t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

/// The convex shape `points` filled with bands of colour, top to bottom or (`across`) left to right. `stops` are
/// points on the screen, in order; two at the same place are a hard line. Outside them their end colours go on.
fn bands(points: &[Pos2], across: bool, stops: &Stops) -> Mesh {
    const NEAR: f32 = 1e-3;
    let mut mesh = Mesh::default();
    if points.len() < 3 || stops.is_empty() {
        return mesh;
    }
    // Along the gradient, and across it.
    let at = |p: Pos2| if across { (p.x, p.y) } else { (p.y, p.x) };
    let place = |along: f32, side: f32| {
        if across {
            pos2(along, side)
        } else {
            pos2(side, along)
        }
    };
    let (mut first, mut last) = (f32::INFINITY, f32::NEG_INFINITY);
    for &p in points {
        first = first.min(at(p).0);
        last = last.max(at(p).0);
    }
    let mut cuts: Vec<f32> = points.iter().map(|&p| at(p).0).collect();
    cuts.extend(stops.iter().map(|s| s.0).filter(|&s| s > first && s < last));
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < NEAR);
    // Where the shape starts and ends at `along`.
    let span = |along: f32| {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..points.len() {
            let (a, b) = (at(points[i]), at(points[(i + 1) % points.len()]));
            if along < a.0.min(b.0) - NEAR || along > a.0.max(b.0) + NEAR {
                continue;
            }
            let sides = if (a.0 - b.0).abs() < NEAR {
                [a.1, b.1]
            } else {
                let t = ((along - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
                [egui::lerp(a.1..=b.1, t); 2]
            };
            lo = lo.min(sides[0]).min(sides[1]);
            hi = hi.max(sides[0]).max(sides[1]);
        }
        (lo, hi)
    };
    let mut next = 0; // the first stop after the band
    for band in cuts.windows(2) {
        let middle = (band[0] + band[1]) / 2.0;
        while next < stops.len() && stops[next].0 <= middle {
            next += 1;
        }
        let colour = |along: f32| match (next.checked_sub(1), stops.get(next)) {
            (None, _) => stops[0].1,
            (Some(before), None) => stops[before].1,
            (Some(before), Some(after)) => {
                let before = stops[before];
                let t = (along - before.0) / (after.0 - before.0);
                mix(before.1, after.1, t.clamp(0.0, 1.0))
            }
        };
        let at = mesh.vertices.len() as u32;
        for &along in band {
            let (lo, hi) = span(along);
            mesh.colored_vertex(place(along, lo), colour(along));
            mesh.colored_vertex(place(along, hi), colour(along));
        }
        mesh.add_triangle(at, at + 1, at + 2);
        mesh.add_triangle(at + 1, at + 2, at + 3);
    }
    mesh
}

/// `points` filled with a top-to-bottom gradient, its stops fractions of the shape's height.
pub fn gradient(points: &[Pos2], stops: &Stops) -> Mesh {
    let bounds = Rect::from_points(points);
    let stops: Vec<(f32, Color32)> = stops
        .iter()
        .map(|&(t, c)| {
            (
                egui::lerp(bounds.y_range().min..=bounds.y_range().max, t),
                c,
            )
        })
        .collect();
    bands(points, false, &stops)
}

/// Fills `points` with the pinstripes. They start at x = 0, so every stretch of ground lines up.
pub fn pinstripes(points: &[Pos2], p: &Palette) -> Mesh {
    let bounds = Rect::from_points(points);
    let period: f32 = p.stripes.iter().map(|s| s.0).sum();
    let mut x = (bounds.left() / period).floor() * period;
    let mut stops = Vec::new();
    while x < bounds.right() {
        for &(width, colour) in p.stripes {
            stops.push((x, colour));
            x += width;
            stops.push((x, colour));
        }
    }
    bands(points, true, &stops)
}

/// A line around `points`.
pub fn edge(points: Vec<Pos2>, colour: Color32) -> Shape {
    Shape::Path(PathShape::closed_line(points, Stroke::new(1.0, colour)))
}

/// How a button or bar is painted.
struct Plate {
    /// Gradients, the first at the bottom.
    layers: &'static [&'static Stops],
    edge: Color32,
    /// The top edge is a line of its own.
    edge_top: Color32,
    /// A light line inside the top edge.
    shine: Color32,
    /// A light line under the bottom edge.
    under: Color32,
}

impl Plate {
    /// Paints the plate as `outline`, whose top edge runs from `top.0` to `top.1`.
    fn paint(&self, painter: &Painter, outline: Vec<Pos2>, top: (f32, f32)) {
        let y = Rect::from_points(&outline).top();
        let under = outline.iter().map(|&p| p + vec2(0.0, 1.0)).collect();
        painter.add(edge(under, self.under));
        for layer in self.layers {
            painter.add(gradient(&outline, layer));
        }
        painter.hline(top.0..=top.1, y + 1.0, Stroke::new(1.0, self.shine));
        painter.add(edge(outline, self.edge));
        painter.hline(top.0..=top.1, y, Stroke::new(1.0, self.edge_top));
    }

    fn paint_rounded(&self, painter: &Painter, rect: Rect, radius: f32) {
        // The edge's line is centred on the outline: half a point in, it stays inside `rect`.
        let rect = rect.shrink(0.5);
        let top = (rect.left() + radius, rect.right() - radius);
        self.paint(painter, rounded(rect, radius), top);
    }
}

// ---- Font ----

const REGULAR: &str = "lumen-sans";
const BOLD: &str = "lumen-sans-bold";

/// Hands egui the kit's font (Liberation Sans, whose letters are as wide as Helvetica's), with egui's own fonts
/// behind it for what it lacks. egui takes it from the next pass on.
pub fn install_font(ctx: &Context) {
    if font_ready(ctx) {
        return;
    }
    let mut fonts: FontDefinitions = ctx.fonts(|f| f.definitions().clone());
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let faces: [(&str, &'static [u8]); 2] = [
        (REGULAR, include_bytes!("fonts/LiberationSans-Regular.ttf")),
        (BOLD, include_bytes!("fonts/LiberationSans-Bold.ttf")),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut family = vec![name.to_string()];
        family.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);
    ctx.request_repaint();
}

fn font_ready(ctx: &Context) -> bool {
    let bold = FontFamily::Name(BOLD.into());
    ctx.fonts(|f| f.definitions().families.contains_key(&bold))
}

/// The kit's font at `size`, or egui's own on the very first pass, before it is there.
pub fn font(ctx: &Context, size: f32, bold: bool) -> FontId {
    if font_ready(ctx) {
        let name = if bold { BOLD } else { REGULAR };
        FontId::new(size, FontFamily::Name(name.into()))
    } else {
        FontId::proportional(size)
    }
}

/// One line of bold text at most `width` wide: smaller when it does not fit (UIKit's way), then cut with an "…".
pub fn fitted(painter: &Painter, text: &str, size: f32, width: f32) -> Arc<Galley> {
    let line = |size: f32| {
        let format = TextFormat::simple(font(painter.ctx(), size, true), Color32::PLACEHOLDER);
        let mut job = LayoutJob::single_section(text.to_string(), format);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        painter.layout_job(job)
    };
    let mut size = size;
    let least = size * 0.7;
    loop {
        let galley = line(size);
        if !galley.elided || size <= least {
            return galley;
        }
        size -= 0.5;
    }
}

/// Paints `galley` centred on `centre` in `colour`, over a copy of itself `emboss` lower.
pub fn embossed(
    painter: &Painter,
    centre: Pos2,
    galley: Arc<Galley>,
    colour: Color32,
    emboss: (f32, Color32),
) {
    let at = Align2::CENTER_CENTER.anchor_size(centre, galley.size()).min;
    let below = at + vec2(0.0, emboss.0);
    painter.galley_with_override_text_color(below, galley.clone(), emboss.1);
    painter.galley_with_override_text_color(at, galley, colour);
}

/// White text's dark line over it.
const DARK_EMBOSS: (f32, Color32) = (-1.0, black(115));

/// A paragraph with an emboss, `align`ed in the width left in `ui`.
pub fn paragraph(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    colour: Color32,
    emboss: (f32, Color32),
    align: Align,
) -> Response {
    let width = ui.available_width();
    let mut job = LayoutJob::simple(text.to_string(), font, Color32::PLACEHOLDER, width);
    job.halign = align;
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let at = Align2([align, Align::Min]).pos_in_rect(&rect);
    let below = at + vec2(0.0, emboss.0);
    ui.painter()
        .galley_with_override_text_color(below, galley.clone(), emboss.1);
    ui.painter()
        .galley_with_override_text_color(at, galley, colour);
    response
}

// ---- Bars ----

/// The nav bar's height.
pub const BAR: f32 = 44.0;

const NAV_LIGHT: Split = split(rgb(0xb5c0ce), rgb(0x899cb3), rgb(0x7f94b0), rgb(0x6d83a1));
const NAV_DARK: Split = split(rgb(0x5f656f), rgb(0x3b4048), rgb(0x30343b), rgb(0x23262b));
const NAV_DARK_GLOSS: Split = split(white(38), white(13), black(46), black(13));

/// `ui`'s painter, free to draw anywhere in `clip`, outside `ui`'s own clip rectangle too.
fn beyond(ui: &Ui, clip: Rect) -> Painter {
    let mut painter = ui.painter().clone();
    painter.set_clip_rect(clip);
    painter
}

/// The ground of a whole screen: pinstripes to every edge, and the strip behind the system's status bar.
pub fn ground(ui: &Ui) {
    let ctx = ui.ctx();
    let p = palette(ui);
    let screen = ctx.viewport_rect();
    let painter = beyond(ui, screen);
    painter.add(pinstripes(&rounded(screen, 0.0), p));
    let mut strip = screen;
    strip.max.y = ctx.content_rect().top();
    if strip.height() <= 0.0 {
        return;
    }
    if p.dark {
        painter.rect_filled(strip, 0.0, Color32::BLACK);
    } else {
        let silver = plain(rgb(0xeff7fa), rgb(0xbfc6ca));
        painter.add(gradient(&rounded(strip, 0.0), &silver));
        for (up, colour) in [(1.5, rgb(0x8d9499)), (0.5, rgb(0x5d6369))] {
            painter.hline(
                strip.x_range(),
                strip.bottom() - up,
                Stroke::new(1.0, colour),
            );
        }
    }
}

/// Paints a nav bar across the whole window at the height of `bar`.
pub fn paint_nav_bar(ui: &Ui, bar: Rect) {
    let p = palette(ui);
    let screen = ui.ctx().viewport_rect();
    let mut clip = ui.clip_rect();
    clip.min.x = screen.left();
    clip.max.x = screen.right();
    let painter = beyond(ui, clip);
    let rect = Rect::from_x_y_ranges(screen.x_range(), bar.y_range());
    paint_bar(&painter, p, rect, 0.0);
}

/// The nav bar across the top of a sheet, in `rect`: its top corners follow the sheet's.
pub fn paint_sheet_bar(ui: &Ui, rect: Rect) {
    paint_bar(ui.painter(), palette(ui), rect, 9.0);
}

/// A nav bar filling `rect`, its top corners rounded by `radius`.
fn paint_bar(painter: &Painter, p: &Palette, rect: Rect, radius: f32) {
    let outline = rounded_ends(rect, radius, 0.0);
    let (layers, shine, base): (&[&Stops], _, _) = if p.dark {
        (&[&NAV_DARK], rgb(0x7a808a), rgb(0x0b0c0e))
    } else {
        (&[&NAV_LIGHT], rgb(0xe6e6e6), rgb(0x2d3033))
    };
    for layer in layers {
        painter.add(gradient(&outline, layer));
    }
    let line = |x: egui::Rangef, y: f32, colour| painter.hline(x, y, Stroke::new(1.0, colour));
    line(rect.x_range().shrink(radius), rect.top() + 0.5, shine);
    line(rect.x_range(), rect.bottom() - 0.5, base);
    if p.dark {
        painter.add(gradient(&outline, &NAV_DARK_GLOSS));
    }
    let mut shadow = rect;
    shadow.min.y = rect.bottom();
    shadow.max.y = rect.bottom() + 2.5;
    let deep = if p.dark { black(128) } else { black(46) };
    painter.add(gradient(
        &rounded(shadow, 0.0),
        &plain(deep, Color32::TRANSPARENT),
    ));
}

/// The nav bar's title, centred on `bar` and at most `width` wide.
pub fn nav_title(ui: &Ui, bar: Rect, title: &str, width: f32) {
    let galley = fitted(ui.painter(), title, 20.0, width);
    let emboss = (-1.0, black(128));
    embossed(ui.painter(), bar.center(), galley, Color32::WHITE, emboss);
}

const BAR_BUTTON: Split = split(rgb(0x89a0be), rgb(0x5978a3), rgb(0x476999), rgb(0x4a6c9b));
const BAR_BUTTON_PRESSED: Split = split(rgb(0x6f84a6), rgb(0x3f5a85), rgb(0x2c4a7a), rgb(0x2f4d7c));
const DARK_BUTTON: Plain = plain(rgb(0x4a4f58), rgb(0x24272c));
const DARK_BUTTON_PRESSED: Plain = plain(rgb(0x2a2d32), rgb(0x121316));

fn bar_plate(dark: bool, pressed: bool) -> Plate {
    let (layers, edge, edge_top): (&'static [&'static Stops], _, _) = match (dark, pressed) {
        (false, false) => (&[&BAR_BUTTON], rgb(0x485a70), rgb(0x2f3740)),
        (false, true) => (&[&BAR_BUTTON_PRESSED], rgb(0x1c2c4f), rgb(0x30343c)),
        (true, false) => (&[&DARK_BUTTON, &DARK_GLOSS], rgb(0x111111), rgb(0x111111)),
        (true, true) => (
            &[&DARK_BUTTON_PRESSED, &DARK_GLOSS_PRESSED],
            rgb(0x111111),
            rgb(0x111111),
        ),
    };
    Plate {
        layers,
        edge,
        edge_top,
        shine: white(56),
        under: white(if dark { 40 } else { 77 }),
    }
}

/// How high a bar button is drawn, inside its 44-point target.
const BAR_BUTTON_HEIGHT: f32 = 30.0;

/// A bar button's look, in the middle of `target`: text or an icon goes on it. Returns where it is drawn.
pub fn paint_bar_button(ui: &Ui, target: Rect, pressed: bool) -> Rect {
    let size = vec2(target.width(), BAR_BUTTON_HEIGHT);
    let rect = Rect::from_center_size(target.center(), size);
    bar_plate(ui.visuals().dark_mode, pressed).paint_rounded(ui.painter(), rect, 5.0);
    rect
}

/// A bar button with a word on it ("Edit", "Cancel"), for a nav bar.
pub fn bar_button(ui: &mut Ui, text: &str) -> Response {
    let galley = fitted(ui.painter(), text, 12.0, 160.0);
    let size = vec2((galley.size().x + 20.0).max(50.0), super::TARGET);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let rect = paint_bar_button(ui, rect, response.is_pointer_button_down_on());
    embossed(
        ui.painter(),
        rect.center(),
        galley,
        Color32::WHITE,
        DARK_EMBOSS,
    );
    response
}

/// The pointed back button with `text` on it.
pub fn back_button(ui: &mut Ui, text: &str) -> Response {
    /// How far the point reaches out.
    const POINT: f32 = 10.0;
    let galley = fitted(ui.painter(), text, 12.0, 120.0);
    let size = vec2((galley.size().x + POINT + 14.0).max(50.0), super::TARGET);
    let (target, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let rect = Rect::from_center_size(target.center(), vec2(size.x, BAR_BUTTON_HEIGHT)).shrink(0.5);
    let (l, c) = (rect.left(), rect.center().y);
    // The slopes end in a small curve, so the top edge does not start with a hard corner.
    let mut outline = vec![
        pos2(l, c),
        pos2(l + POINT * 0.86, rect.top() + 1.2),
        pos2(l + POINT * 1.2, rect.top()),
    ];
    outline.extend_from_slice(&rounded(rect, 5.0)[9..27]);
    outline.push(pos2(l + POINT * 1.2, rect.bottom()));
    outline.push(pos2(l + POINT * 0.86, rect.bottom() - 1.2));
    let top = (l + POINT * 1.2, rect.right() - 5.0);
    bar_plate(ui.visuals().dark_mode, response.is_pointer_button_down_on()).paint(
        ui.painter(),
        outline,
        top,
    );
    let centre = pos2((l + POINT * 0.7 + rect.right()) / 2.0, c);
    embossed(ui.painter(), centre, galley, Color32::WHITE, DARK_EMBOSS);
    response
}

// ---- Buttons ----

/// The colours of the large glossy buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gloss {
    Light,
    Blue,
    Red,
    Dark,
    /// A light button that cannot be used now: grey text, and it takes no tap.
    Off,
}

const GLOSS_LIGHT: Split = split(rgb(0xf5f5f5), rgb(0xd1d3d5), rgb(0xbfc1c3), rgb(0xbfc1c3));
const GLOSS_BLUE: Split = split(rgb(0x7397e9), rgb(0x396fdf), rgb(0x215fdd), rgb(0x2363dd));
const GLOSS_RED: Split = split(rgb(0xf07f88), rgb(0xe83946), rgb(0xe10111), rgb(0xec1213));
const GLOSS_DARK: Split = split(rgb(0x6a7076), rgb(0x2b323b), rgb(0x2c333c), rgb(0x434952));
const GLOSS_BLUE_PRESSED: Split = split(rgb(0x5d7fd0), rgb(0x2f56b4), rgb(0x1f45a8), rgb(0x2a52b5));
const GLOSS_RED_PRESSED: Split = split(rgb(0xb86168), rgb(0xa01a22), rgb(0x8f0008), rgb(0xa30c0c));
const GLOSS_DARK_PRESSED: Split = split(rgb(0x484c51), rgb(0x1d2329), rgb(0x151a21), rgb(0x2b3036));

/// The text of a light button that cannot be used now.
pub const OFF_TEXT: Color32 = rgb(0x8a8d91);

/// A full-width glossy button, 44 points high.
pub fn glossy(ui: &mut Ui, text: &str, gloss: Gloss) -> Response {
    let size = vec2(ui.available_width(), super::TARGET);
    let off = gloss == Gloss::Off;
    let sense = if off { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let enabled = ui.is_enabled() && !off;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let pressed = !off && response.is_pointer_button_down_on();
    let layers: &'static [&'static Stops] = match (gloss, pressed) {
        (Gloss::Light, false) | (Gloss::Off, _) => &[&GLOSS_LIGHT],
        (Gloss::Blue, false) => &[&GLOSS_BLUE],
        (Gloss::Red, false) => &[&GLOSS_RED],
        (Gloss::Dark, false) => &[&GLOSS_DARK],
        // A light button turns blue under the finger.
        (Gloss::Light | Gloss::Blue, true) => &[&GLOSS_BLUE_PRESSED],
        (Gloss::Red, true) => &[&GLOSS_RED_PRESSED],
        (Gloss::Dark, true) => &[&GLOSS_DARK_PRESSED],
    };
    let light = off || (gloss == Gloss::Light && !pressed);
    let plate = Plate {
        layers,
        edge: Color32::BLACK,
        edge_top: Color32::BLACK,
        shine: white(if light { 115 } else { 77 }),
        under: white(46),
    };
    plate.paint_rounded(ui.painter(), rect, 8.0);
    let galley = fitted(ui.painter(), text, 18.0, rect.width() - 20.0);
    let mut painter = ui.painter().clone();
    let (colour, emboss) = if gloss == Gloss::Blue && !enabled {
        // The blue is pale now: white words would be lost on it in light mode. They fade less than the blue.
        let words = super::mac2012::GREYED_WORDS / ui.visuals().disabled_alpha();
        painter.set_opacity(painter.opacity() * words);
        let p = palette(ui);
        (p.text, p.emboss)
    } else if light {
        let text = if off { OFF_TEXT } else { Color32::BLACK };
        (text, (1.0, white(153)))
    } else {
        (Color32::WHITE, (-1.0, black(102)))
    };
    embossed(&painter, rect.center(), galley, colour, emboss);
    response
}

/// An empty box for one digit, sunk into the ground.
pub fn paint_digit_box(ui: &Ui, rect: Rect) {
    let p = palette(ui);
    let outline = rounded(rect.shrink(0.5), 7.0);
    let under = outline.iter().map(|&q| q + vec2(0.0, 1.0)).collect();
    let painter = ui.painter();
    painter.add(edge(under, white(if p.dark { 26 } else { 150 })));
    painter.add(PathShape::convex_polygon(
        outline.clone(),
        p.field,
        Stroke::NONE,
    ));
    // The shadow its top edge throws inside it.
    let deep = black(if p.dark { 110 } else { 48 });
    let shadow = [
        (0.0, deep),
        (0.1, Color32::TRANSPARENT),
        (1.0, Color32::TRANSPARENT),
    ];
    painter.add(gradient(&outline, &shadow));
    let line = if p.dark { rgb(0x111111) } else { rgb(0x8a919c) };
    painter.add(edge(outline, line));
}

/// Glossy buttons in `columns` equal columns, row by row, 11 points under each row: the one tapped.
pub fn glossy_grid(ui: &mut Ui, columns: usize, buttons: &[(&str, Gloss)]) -> Option<usize> {
    const GAP: f32 = 11.0;
    let columns = columns.max(1);
    let width = (ui.available_width() - GAP * (columns - 1) as f32) / columns as f32;
    let mut tapped = None;
    for (r, row) in buttons.chunks(columns).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (c, (text, gloss)) in row.iter().enumerate() {
                let size = vec2(width, super::TARGET);
                let button = ui.allocate_ui(size, |ui| glossy(ui, text, *gloss)).inner;
                if button.clicked() {
                    tapped = Some(r * columns + c);
                }
            }
        });
        ui.add_space(GAP);
    }
    tapped
}

// ---- Keyboard ----

/// The ground of iOS 5's keyboard, the same in light and dark: a row of keys lies on it.
pub fn paint_keyboard_ground(painter: &Painter, rect: Rect) {
    let ground = plain(rgb(0x848c98), rgb(0x4c5664));
    painter.add(gradient(&rounded(rect, 0.0), &ground));
    let line = |y: f32, colour| painter.hline(rect.x_range(), y, Stroke::new(1.0, colour));
    line(rect.top() + 0.5, rgb(0x2f3640));
    line(rect.top() + 1.5, white(77));
}

/// A key on the keyboard's ground: light and glossy, or `blue` while pressed or latched. Returns the colour of
/// what is written on it, and its emboss.
pub fn paint_key(painter: &Painter, rect: Rect, blue: bool) -> (Color32, (f32, Color32)) {
    let edge = if blue { rgb(0x14275c) } else { rgb(0x3b434f) };
    let plate = Plate {
        layers: if blue {
            &[&GLOSS_BLUE_PRESSED]
        } else {
            &[&GLOSS_LIGHT]
        },
        edge,
        edge_top: edge,
        shine: white(if blue { 56 } else { 170 }),
        under: black(90),
    };
    plate.paint_rounded(painter, rect, 6.0);
    if blue {
        (Color32::WHITE, DARK_EMBOSS)
    } else {
        (Color32::BLACK, (1.0, white(153)))
    }
}

/// A small glossy label on a row's right: blue, or (`quiet`) the slate of a bar button. The row is the target.
pub fn row_button(ui: &mut Ui, text: &str, quiet: bool) {
    let galley = fitted(ui.painter(), text, 14.0, 120.0);
    let size = vec2(galley.size().x + 20.0, 27.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let plate = if quiet {
        bar_plate(ui.visuals().dark_mode, false)
    } else {
        Plate {
            layers: &[&GLOSS_BLUE],
            edge: rgb(0x81858b),
            edge_top: rgb(0x81858b),
            shine: white(56),
            under: Color32::TRANSPARENT,
        }
    };
    plate.paint_rounded(ui.painter(), rect, 4.0);
    embossed(
        ui.painter(),
        rect.center(),
        galley,
        Color32::WHITE,
        DARK_EMBOSS,
    );
}

// ---- Switch and segmented control ----

/// The switch's size.
pub const SWITCH: Vec2 = vec2(77.0, 27.0);

const SWITCH_OFF: [(f32, Color32); 5] = [
    (0.0, rgb(0xdbdbdb)),
    (0.16, rgb(0xeeeeee)),
    (0.48, rgb(0xeeeeee)),
    (0.48, rgb(0xfafafa)),
    (1.0, rgb(0xfefefe)),
];
const SWITCH_ON: [(f32, Color32); 6] = [
    (0.0, rgb(0x0065bb)),
    (0.08, rgb(0x0079df)),
    (0.16, rgb(0x007fea)),
    (0.48, rgb(0x007fea)),
    (0.48, rgb(0x218fec)),
    (1.0, rgb(0x74b3e9)),
];

/// The ON/OFF switch in `rect` ([`SWITCH`] in size), its knob `on` of the way to the right.
pub fn paint_switch(ui: &Ui, rect: Rect, on: f32, held: bool) {
    let dark = ui.visuals().dark_mode;
    let painter = ui
        .painter()
        .with_clip_rect(ui.clip_rect().intersect(rect.expand(1.0)));
    let track = rect.shrink(0.5);
    let r = track.height() / 2.0;
    let x = track.left() + on * (track.width() - track.height());
    let outline = rounded(track, r);
    let off_fill = if dark {
        gradient(&outline, &plain(rgb(0x2b2e33), rgb(0x3c4047)))
    } else {
        gradient(&outline, &SWITCH_OFF)
    };
    painter.add(off_fill);
    // The blue ends under the knob.
    let mut blue = track;
    blue.set_right(x + track.height());
    let blue = rounded(blue, r);
    painter.add(if dark {
        gradient(&blue, &plain(rgb(0x0b4fb0), rgb(0x3d8cf0)))
    } else {
        gradient(&blue, &SWITCH_ON)
    });
    // The words slide with the knob, and are cut off at the track's ends.
    let words =
        painter.with_clip_rect(painter.clip_rect().intersect(track.shrink2(vec2(2.0, 0.0))));
    let c = track.center().y;
    let word = |text: &str| fitted(&words, text, 16.0, 60.0);
    let off_text = if dark { rgb(0x9aa0a8) } else { rgb(0x808080) };
    let none = (0.0, Color32::TRANSPARENT);
    embossed(&words, pos2(x + 51.0, c), word("OFF"), off_text, none);
    let emboss = (-1.0, black(89));
    embossed(
        &words,
        pos2(x - 24.0, c),
        word("ON"),
        Color32::WHITE,
        emboss,
    );
    let rim = match (dark, on > 0.5) {
        (true, _) => rgb(0x111111),
        (false, true) => rgb(0x306591),
        (false, false) => rgb(0xb4b4b4),
    };
    painter.add(edge(outline, rim));
    let knob = Rect::from_min_size(pos2(x, track.top()), Vec2::splat(track.height()));
    let knob = rounded(knob, r);
    let (top, bottom) = match (dark, held) {
        (false, false) => (rgb(0xd1d1d1), rgb(0xfdfdfd)),
        (false, true) => (rgb(0xbcbcbc), rgb(0xe6e6e6)),
        (true, false) => (rgb(0x6a6f78), rgb(0x3c4047)),
        (true, true) => (rgb(0x55595f), rgb(0x2e3136)),
    };
    painter.add(gradient(&knob, &plain(top, bottom)));
    painter.add(edge(knob, if dark { rgb(0x111111) } else { rgb(0x747474) }));
}

const SEGMENT: Split = split(rgb(0x7e94b0), rgb(0x7e94b0), rgb(0x7f93b0), rgb(0x9dacbe));
const SEGMENT_PRESSED: Split = split(rgb(0x6b82a0), rgb(0x6b82a0), rgb(0x6c7f9d), rgb(0x8a9ab0));
const SEGMENT_CHOSEN: Split = split(rgb(0x4a6b99), rgb(0x4a6b99), rgb(0x476999), rgb(0x889fbd));
const DARK_SEGMENT: [(f32, Color32); 3] = [
    (0.0, rgb(0x5a5f68)),
    (0.9, rgb(0x3c4047)),
    (1.0, rgb(0x33363c)),
];
const DARK_SEGMENT_PRESSED: Plain = plain(rgb(0x45494f), rgb(0x2b2e33));
/// iOS 6's chosen segment, which iFizBox's dark theme keeps.
const DARK_SEGMENT_CHOSEN: [(f32, Color32); 8] = [
    (0.0, rgb(0x22488c)),
    (0.05, rgb(0x2e5fb5)),
    (0.14, rgb(0x3d7adf)),
    (0.23, rgb(0x407ee6)),
    (0.41, rgb(0x407ee6)),
    (0.88, rgb(0x6ea4f9)),
    (0.96, rgb(0x487bcc)),
    (1.0, rgb(0x4a85d6)),
];

/// A segmented control as wide as `ui`: the `choices` side by side, `value` the chosen one. True when the person
/// chose another. Each segment is a 44-point target; the control is drawn 30 points high.
pub fn segmented<T: PartialEq + Clone>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) -> bool {
    if choices.is_empty() {
        return false;
    }
    let dark = ui.visuals().dark_mode;
    let size = vec2(ui.available_width(), super::TARGET);
    let (target, response) = ui.allocate_exact_size(size, Sense::hover());
    let rect = Rect::from_center_size(target.center(), vec2(size.x, 30.0)).shrink(0.5);
    // iOS 5's light one has square corners; the dark one is iOS 6's.
    let outline = rounded(rect, if dark { 5.0 } else { 0.0 });
    let part = |i: usize| {
        egui::lerp(
            rect.x_range().min..=rect.x_range().max,
            i as f32 / choices.len() as f32,
        )
    };
    let under = outline.iter().map(|&p| p + vec2(0.0, 1.0)).collect();
    ui.painter()
        .add(edge(under, white(if dark { 20 } else { 77 })));
    let mut changed = false;
    for (i, (choice, text)) in choices.iter().enumerate() {
        let (left, right) = (part(i), part(i + 1));
        let area = Rect::from_x_y_ranges(left..=right, target.y_range());
        let segment = ui.interact(area, response.id.with(i), Sense::click());
        if segment.clicked() && *value != *choice {
            *value = choice.clone();
            changed = true;
        }
        let chosen = *value == *choice;
        segment.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), chosen, *text)
        });
        let layers: &[&Stops] = match (dark, chosen, segment.is_pointer_button_down_on()) {
            (false, true, _) => &[&SEGMENT_CHOSEN],
            (false, false, false) => &[&SEGMENT],
            (false, false, true) => &[&SEGMENT_PRESSED],
            (true, true, _) => &[&DARK_SEGMENT_CHOSEN],
            (true, false, false) => &[&DARK_SEGMENT, &DARK_GLOSS],
            (true, false, true) => &[&DARK_SEGMENT_PRESSED, &DARK_GLOSS_PRESSED],
        };
        // The segment's stretch of the whole control's outline, so the end ones get its corners.
        let shape: Vec<Pos2> = outline
            .iter()
            .map(|p| pos2(p.x.clamp(left, right), p.y))
            .collect();
        for layer in layers {
            ui.painter().add(gradient(&shape, layer));
        }
        if i > 0 {
            let line = if dark { rgb(0x111111) } else { rgb(0x4a5567) };
            ui.painter()
                .vline(left, rect.y_range(), Stroke::new(1.0, line));
        }
        let galley = fitted(ui.painter(), text, 13.0, right - left - 8.0);
        let (colour, emboss) = match (dark, chosen) {
            (false, _) => (Color32::WHITE, (1.0, black(153))),
            (true, true) => (Color32::WHITE, (-1.0, black(102))),
            (true, false) => (DARK.head, DARK.emboss),
        };
        embossed(
            ui.painter(),
            pos2(area.center().x, rect.center().y),
            galley,
            colour,
            emboss,
        );
    }
    let line = if dark { rgb(0x111111) } else { rgb(0x5d6877) };
    ui.painter().add(edge(outline, line));
    changed
}

// ---- Things that move ----

/// One full turn of the spinner, in seconds.
const TURN: f64 = 0.96;
/// The spokes' alphas, clockwise from 12 o'clock: the brightest at 9 o'clock, its tail behind it.
const SPOKES_DARK: [u8; 12] = [31, 31, 31, 31, 42, 53, 64, 75, 86, 98, 31, 31];
const SPOKES_WHITE: [u8; 12] = [69, 69, 69, 69, 94, 118, 143, 168, 192, 217, 69, 69];

/// How many spokes the spinner has turned at `time`: it jumps a spoke at a time.
fn spokes_turned(time: f64) -> usize {
    (time / (TURN / 12.0)).rem_euclid(12.0) as usize % 12
}

/// The 12-spoke spinner: 20 points, or (`large`) 37 as on a dark HUD.
pub fn spinner(ui: &mut Ui, large: bool) {
    let (size, width, from, to) = if large {
        (37.0, 3.0, 10.0, 16.0)
    } else {
        (20.0, 2.0, 6.0, 9.0)
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, "Working"));
    let on_dark = large || ui.visuals().dark_mode;
    paint_spinner(ui, rect.center(), (width, from, to), on_dark);
}

/// The spinner's spokes around `centre`, `(width, from, to)` points wide and that far from it, white when they lie
/// `on_dark`.
pub fn paint_spinner(ui: &Ui, centre: Pos2, spokes: (f32, f32, f32), on_dark: bool) {
    let (width, from, to) = spokes;
    if !ui.is_rect_visible(Rect::from_center_size(centre, Vec2::splat(2.0 * to))) {
        return;
    }
    let turned = if motion::reduced(ui.ctx()) {
        0
    } else {
        ui.ctx().request_repaint();
        spokes_turned(ui.input(|i| i.time))
    };
    // Half a cap of the round end each way.
    let bar = Rect::from_min_max(
        pos2(-width / 2.0, -to - width / 2.0),
        pos2(width / 2.0, -from + width / 2.0),
    );
    let spoke = rounded(bar, width / 2.0);
    for k in 0..12 {
        let colour = if on_dark {
            white(SPOKES_WHITE[k])
        } else {
            black(SPOKES_DARK[k])
        };
        let turn =
            egui::emath::Rot2::from_angle(std::f32::consts::TAU / 12.0 * (k + turned) as f32);
        let points = spoke
            .iter()
            .map(|p| centre + turn * p.to_vec2())
            .collect();
        ui.painter()
            .add(PathShape::convex_polygon(points, colour, Stroke::NONE));
    }
}

/// How long the sheen takes to cross a skeleton row and come back, in seconds.
const SHEEN: f64 = 2.4;

/// A row's bars before its text is known: an icon's tile, a title and a line under it, grey, with a slow sheen
/// moving over them. `rect` is the row.
pub fn paint_skeleton(ui: &Ui, rect: Rect) {
    let c = rect.center().y;
    let left = rect.left() + 38.0;
    let room = rect.right() - left;
    let tile = Rect::from_center_size(pos2(rect.left() + 14.5, c), Vec2::splat(29.0));
    let title = Rect::from_min_size(pos2(left, c - 15.0), vec2(room * 0.5, 13.0));
    let detail = Rect::from_min_size(pos2(left, c + 5.0), vec2(room * 0.72, 10.0));
    paint_placeholders(ui, rect, &[(tile, 6.0), (title, 3.0), (detail, 3.0)]);
}

/// Grey `parts` (each with its corners' radius) where something will be, with a slow sheen moving across `rect`.
pub fn paint_placeholders(ui: &Ui, rect: Rect, parts: &[(Rect, f32)]) {
    let p = palette(ui);
    let sheen = (!motion::reduced(ui.ctx())).then(|| {
        ui.ctx().request_repaint();
        let t = (ui.input(|i| i.time) / SHEEN).rem_euclid(1.0) as f32;
        const HALF: f32 = 70.0;
        // Off the row at both ends, so it does not jump back in sight.
        let x = egui::lerp(rect.left() - HALF..=rect.right() + HALF * 3.0, t);
        [
            (x - HALF, Color32::TRANSPARENT),
            (x, p.sheen),
            (x + HALF, Color32::TRANSPARENT),
        ]
    });
    for &(part, radius) in parts {
        let shape = rounded(part, radius);
        ui.painter().add(PathShape::convex_polygon(
            shape.clone(),
            p.placeholder,
            Stroke::NONE,
        ));
        if let Some(sheen) = &sheen {
            ui.painter().add(bands(&shape, true, sheen));
        }
    }
}

// ---- Alert and action sheet ----

/// How an alert's button looks: the plain one, the darker Cancel, or the red one of an action that ends something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertButton {
    Plain,
    Cancel,
    Red,
}

const ALERT_PLAIN: [(f32, Color32); 4] = [
    (0.0, rgb(0xb4b9c8)),
    (0.49, rgb(0x5f6882)),
    (0.51, rgb(0x596484)),
    (1.0, rgb(0x4d597a)),
];
const ALERT_CANCEL: Split = split(rgb(0x707a91), rgb(0x283659), rgb(0x0b1b43), rgb(0x182747));
const ALERT_PRESSED: [(f32, Color32); 4] = [
    (0.0, rgb(0x6d7da3)),
    (0.49, rgb(0x3c4e7d)),
    (0.51, rgb(0x22325e)),
    (1.0, rgb(0x2f3f6c)),
];

/// The alert's gloss: white over its top 31 points, that dips in a curve towards the sides.
fn alert_gloss(rect: Rect) -> Mesh {
    const COLUMNS: u32 = 160;
    const DEEP: f32 = 31.0;
    const CORNER: f32 = 8.0;
    let mut mesh = Mesh::default();
    for i in 0..=COLUMNS {
        let x = egui::lerp(
            rect.x_range().min..=rect.x_range().max,
            i as f32 / COLUMNS as f32,
        );
        let away = (x - rect.center().x).abs() / (rect.width() * 1.5);
        // The top follows the rounded corners.
        let into = (CORNER - (x - rect.left()).min(rect.right() - x)).clamp(0.0, CORNER);
        let top = rect.top() + CORNER - (CORNER * CORNER - into * into).sqrt();
        let bottom = rect.top() + DEEP * (1.0 - away * away).sqrt();
        mesh.colored_vertex(pos2(x, top), white((128.0 - 64.0 * away) as u8));
        mesh.colored_vertex(pos2(x, bottom), white(64));
        if i > 0 {
            let v = i * 2;
            mesh.add_triangle(v - 2, v - 1, v);
            mesh.add_triangle(v - 1, v, v + 1);
        }
    }
    mesh
}

fn alert_button(ui: &mut Ui, text: &str, kind: AlertButton, width: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, super::TARGET), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let layers: &'static [&'static Stops] = match kind {
        AlertButton::Red if response.is_pointer_button_down_on() => &[&GLOSS_RED_PRESSED],
        AlertButton::Red => &[&GLOSS_RED],
        _ if response.is_pointer_button_down_on() => &[&ALERT_PRESSED],
        AlertButton::Plain => &[&ALERT_PLAIN],
        AlertButton::Cancel => &[&ALERT_CANCEL],
    };
    let line = Color32::from_rgba_unmultiplied(19, 29, 57, 230);
    let plate = Plate {
        layers,
        edge: line,
        edge_top: line,
        shine: Color32::TRANSPARENT,
        under: Color32::TRANSPARENT,
    };
    plate.paint_rounded(ui.painter(), rect, 5.0);
    let galley = fitted(ui.painter(), text, 18.0, width - 12.0);
    let emboss = (-1.0, black(204));
    embossed(ui.painter(), rect.center(), galley, Color32::WHITE, emboss);
    response
}

/// An alert in the middle of the screen: a bold title, a message and one to three buttons (two sit side by side).
/// `safe` is the safe area. Some(i) when the person tapped button i; Escape or Back taps the Cancel one.
pub fn alert(
    ui: &Ui,
    id: Id,
    safe: Rect,
    title: &str,
    message: &str,
    buttons: &[(&str, AlertButton)],
) -> Option<usize> {
    // A tap beside an alert does nothing.
    alert_or_beside(ui.ctx(), id, safe, title, message, buttons).0
}

/// An [`alert`] that also says whether the person tapped beside it, on the dimmed screen around it.
pub fn alert_or_beside(
    ctx: &egui::Context,
    id: Id,
    safe: Rect,
    title: &str,
    message: &str,
    buttons: &[(&str, AlertButton)],
) -> (Option<usize>, bool) {
    let mut tapped = None;
    let beside = super::veil(ctx, id, Enter::Pop, safe, 110);
    if super::back_pressed(ctx) {
        tapped = buttons.iter().position(|b| b.1 == AlertButton::Cancel);
    }
    let width = 340.0f32.min(safe.width() - 32.0);
    super::over(
        ctx,
        id,
        Enter::Pop,
        safe,
        (Align2::CENTER_CENTER, safe.center()),
        |ui| {
            let (under, gloss) = (ui.painter().add(Shape::Noop), ui.painter().add(Shape::Noop));
            let inner = egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 12,
                    right: 12,
                    top: 16,
                    bottom: 11,
                })
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let emboss = (-1.0, black(204));
                    let centre = Align::Center;
                    let bold = font(ui.ctx(), 18.0, true);
                    paragraph(ui, title, bold, Color32::WHITE, emboss, centre);
                    ui.add_space(6.0);
                    let regular = font(ui.ctx(), 16.0, false);
                    paragraph(ui, message, regular, Color32::WHITE, emboss, centre);
                    ui.add_space(14.0);
                    let room = ui.available_width();
                    if buttons.len() == 2 {
                        ui.horizontal(|ui| {
                            for (i, (text, kind)) in buttons.iter().enumerate() {
                                if i > 0 {
                                    ui.add_space(8.0);
                                }
                                if alert_button(ui, text, *kind, (room - 8.0) / 2.0).clicked() {
                                    tapped = Some(i);
                                }
                            }
                        });
                    } else {
                        for (i, (text, kind)) in buttons.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(9.0);
                            }
                            if alert_button(ui, text, *kind, room).clicked() {
                                tapped = Some(i);
                            }
                        }
                    }
                });
            let rect = inner.response.rect;
            let shadow = egui::Shadow {
                offset: [0, 8],
                blur: 19,
                spread: 0,
                color: black(230),
            };
            let navy = Color32::from_rgba_unmultiplied(11, 27, 67, 240);
            let body = rounded(rect.shrink(1.0), 10.0);
            ui.painter().set(
                under,
                Shape::Vec(vec![
                    shadow.as_shape(rect, 10.0).into(),
                    PathShape::convex_polygon(body.clone(), navy, Stroke::NONE).into(),
                ]),
            );
            ui.painter().set(gloss, alert_gloss(rect.shrink(2.0)));
            let rim = Stroke::new(2.0, rgb(0xb1b7c1));
            ui.painter().add(PathShape::closed_line(body, rim));
        },
    );
    (tapped, beside)
}

/// What the person did with an action sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionSheet {
    /// Nothing yet.
    Open,
    /// Tapped the choice with this index.
    Chose(usize),
    /// Tapped Cancel or beside the sheet, or pressed Escape or Back.
    Cancelled,
}

/// An action sheet: glossy buttons on a dark panel across the bottom of the screen, under a line of text, with
/// Cancel last. `safe` is the safe area; the panel goes on under it to the screen's edge.
pub fn action_sheet(
    ui: &Ui,
    id: Id,
    safe: Rect,
    title: &str,
    choices: &[(&str, Gloss)],
) -> ActionSheet {
    let mut out = ActionSheet::Open;
    let (beside, ()) = action_panel(ui.ctx(), id, safe, |ui| {
        action_title(ui, title);
        if let Some(i) = glossy_grid(ui, 1, choices) {
            out = ActionSheet::Chose(i);
        }
        ui.add_space(14.0);
        if glossy(ui, "Cancel", Gloss::Dark).clicked() {
            out = ActionSheet::Cancelled;
        }
    });
    if out == ActionSheet::Open && (beside || super::back_pressed(ui.ctx())) {
        out = ActionSheet::Cancelled;
    }
    out
}

/// The line of text over an action sheet's buttons.
pub fn action_title(ui: &mut Ui, title: &str) {
    let small = font(ui.ctx(), 13.0, false);
    let emboss = (-1.0, black(128));
    paragraph(ui, title, small, Color32::WHITE, emboss, Align::Center);
    ui.add_space(10.0);
}

/// The colours of a dark panel `deep` points from its free edge to the screen's: its gradient, as distances from
/// the free edge, and the two lines along that edge, a dark one and a pale one inside it.
fn panel_colours(dark: bool, deep: f32) -> (Vec<(f32, Color32)>, Color32, Color32) {
    let slate = |r, g, b| Color32::from_rgba_unmultiplied(r, g, b, 235);
    if dark {
        let stops = vec![
            (1.5, slate(106, 106, 106)),
            (12.0, slate(81, 81, 81)),
            (24.0, slate(44, 44, 44)),
            (36.0, slate(9, 9, 9)),
            (deep, slate(1, 1, 1)),
        ];
        (stops, rgb(0x232323), white(90))
    } else {
        let stops = vec![
            (1.5, slate(172, 177, 185)),
            (12.0, slate(142, 148, 158)),
            (26.0, slate(107, 113, 123)),
            (33.0, slate(92, 98, 109)),
        ];
        (stops, rgb(0x3f4347), white(150))
    }
}

/// The dark panel of an action sheet with `body` on it, over the dimmed screen: whether the person tapped beside
/// it, and what `body` gave.
pub fn action_panel<R>(
    ctx: &Context,
    id: Id,
    safe: Rect,
    body: impl FnOnce(&mut Ui) -> R,
) -> (bool, R) {
    let beside = super::veil(ctx, id, Enter::Slide, safe, 102);
    let out = super::over(
        ctx,
        id,
        Enter::Slide,
        safe,
        (Align2::CENTER_BOTTOM, safe.center_bottom()),
        |ui| {
            let dark = ui.visuals().dark_mode;
            let panel = ui.painter().add(Shape::Noop);
            // On a wide window the buttons stay a column in the panel's middle.
            let side = ((safe.width() - 480.0) / 2.0).max(21.0);
            let inner = ui.allocate_ui(vec2(safe.width(), 0.0), |ui| {
                ui.set_width(safe.width());
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let column = ui.max_rect().shrink2(vec2(side, 0.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    ui.set_width(column.width());
                    // Clear of the pale gloss at the top, so white text is readable.
                    ui.add_space(22.0);
                    let out = body(ui);
                    ui.add_space(22.0);
                    out
                })
                .inner
            });
            // The panel runs edge to edge, under the home indicator too.
            let screen = ui.ctx().viewport_rect();
            let top = inner.response.rect.top();
            let rect = Rect::from_x_y_ranges(screen.x_range(), top..=screen.bottom());
            let (stops, rim, shine) = panel_colours(dark, rect.height());
            let stops: Vec<_> = stops.iter().map(|&(d, c)| (top + d, c)).collect();
            let line = |y: f32, colour| Shape::hline(rect.x_range(), y, Stroke::new(1.0, colour));
            let wide = beyond(ui, screen);
            wide.set(
                panel,
                Shape::Vec(vec![
                    bands(&rounded(rect, 0.0), false, &stops).into(),
                    line(top + 0.5, rim),
                    line(top + 1.5, shine),
                ]),
            );
            inner.inner
        },
    );
    (beside, out)
}

/// How wide [`left_panel`] is, in points, and the most of the screen's width it takes.
const LEFT_PANEL: (f32, f32) = (300.0, 0.85);

/// An action sheet's dark panel, turned to stand against the screen's left edge from top to bottom, with `body`
/// on it over the dimmed screen: whether the person tapped beside it, and what `body` gave. It comes in from the
/// left. `body` is laid out inside `free`, the part of the screen nothing covers, and is given its height there.
pub fn left_panel<R>(
    ctx: &Context,
    id: Id,
    free: Rect,
    body: impl FnOnce(&mut Ui, f32) -> R,
) -> (bool, R) {
    const SIDE: f32 = 16.0;
    // The pale gloss runs down the right side, so the text needs no room under a gloss at the top.
    const ENDS: f32 = 12.0;
    let screen = ctx.viewport_rect();
    let (width, most) = LEFT_PANEL;
    let right = screen.left() + width.min(screen.width() * most);
    // The dimmed Stream runs to every edge beside the panel, and takes taps there; the panel's own ground outside
    // `free` does not.
    let tapped = super::veil(ctx, id, Enter::FromLeft, screen, 102);
    let beside = tapped && ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| p.x > right));
    let at = (Align2::LEFT_TOP, free.left_top());
    let out = super::over(ctx, id, Enter::FromLeft, free, at, |ui| {
        // All of the panel in `free`, so that a tap between the buttons is not one beside it.
        let size = vec2(right - free.left(), free.height());
        let (rect, _) = ui.allocate_exact_size(size, Sense::click());
        let (stops, rim, shine) = panel_colours(ui.visuals().dark_mode, right - screen.left());
        let stops: Vec<_> = stops.iter().rev().map(|&(d, c)| (right - d, c)).collect();
        let line = |x, colour| Shape::vline(x, screen.y_range(), Stroke::new(1.0, colour));
        // The panel runs edge to edge, under the status bar, the home indicator and the soft keyboard too.
        let panel = Rect::from_x_y_ranges(screen.left()..=right, screen.y_range());
        beyond(ui, screen).add(Shape::Vec(vec![
            bands(&rounded(panel, 0.0), true, &stops).into(),
            line(right - 0.5, rim),
            line(right - 1.5, shine),
        ]));
        let inner = rect.shrink2(vec2(SIDE, ENDS));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.set_width(inner.width());
            body(ui, inner.height())
        })
        .inner
    });
    (beside, out)
}

#[cfg(test)]
mod contrast_tests;
