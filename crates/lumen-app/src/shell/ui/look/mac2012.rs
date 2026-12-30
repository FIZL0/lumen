//! The desktop's look: Mac OS X 10.8's (concept K4, option A), beside the phone's iOS 5 in [`super::ios5`]. A
//! gradient toolbar, a source list, Aqua buttons, pop-up buttons and checkboxes, sized for a mouse. It keeps the
//! kit's font, its blue and its light and dark (Gunmetal), so the phone and the desktop look like one app.

use egui::{
    Align, Align2, Color32, Id, Layout, Rect, Response, Sense, Shape, Stroke, TextStyle, Ui, UiBuilder, Vec2, pos2,
    vec2,
};

use super::ios5::{self, black, edge, font, gradient, rgb, rounded, white};
use super::{Icon, Mark, paint_icon};

/// The toolbar's height. Sheets drop from under it.
pub const TOOLBAR: f32 = 44.0;
/// The status bar's height.
pub const STATUS: f32 = 26.0;
/// The source list's width beside the pane, and its least one: it narrows before the pane does.
pub const SIDE: f32 = 220.0;
const SIDE_LEAST: f32 = 160.0;
/// The least width of the pane beside the source list. With less, the two take turns.
const PANE_LEAST: f32 = 480.0;
/// A row of the source list.
pub const SIDE_ROW: f32 = 24.0;
/// A button's height, and the least height of a line of a form.
pub const CONTROL: f32 = 22.0;
/// The space between the pane's edge and what is on it.
pub const PANE_PAD: f32 = 28.0;
/// That space where the pane is narrow, and the least width of what is on it: in less it scrolls sideways.
pub const PANE_PAD_NARROW: f32 = 14.0;
pub const PANE_CONTENT: f32 = 360.0;
/// The widest search field, and the narrowest one worth showing.
const SEARCH: f32 = 190.0;
const SEARCH_LEAST: f32 = 60.0;
/// Where the controls of a form start, past their names.
const NAMES: f32 = 150.0;
/// The size of all text but titles.
const TEXT: f32 = 13.0;

/// Whether lumen's screens take the desktop's look: on a computer, however small its window is. A screen with a safe
/// area is a phone's.
pub fn fits(ctx: &egui::Context) -> bool {
    let (screen, safe) = (ctx.viewport_rect(), ctx.content_rect());
    let insets = (screen.size() - safe.size()).abs();
    !crate::shell::phone_layout() && insets.max_elem() < 0.5
}

/// The width of the source list beside the pane in a window `width` points wide. None: there is room for only one
/// of the two.
pub fn side_width(width: f32) -> Option<f32> {
    let side = (width - PANE_LEAST).min(SIDE).round();
    (side >= SIDE_LEAST).then_some(side)
}

/// The width of the search field where `room` points are left for it. None: there is no room.
pub fn search_width(room: f32) -> Option<f32> {
    (room >= SEARCH_LEAST).then_some(room.min(SEARCH))
}

// ---- Colours ----

/// What differs between light and dark.
pub struct Palette {
    bar: [(f32, Color32); 2],
    bar_edge: Color32,
    bar_shine: Color32,
    pub bar_text: Color32,
    side: Color32,
    side_edge: Color32,
    side_head: Color32,
    pane: Color32,
    text: Color32,
    weak: Color32,
    rule: Color32,
    button: [(f32, Color32); 4],
    button_held: [(f32, Color32); 2],
    button_edge: Color32,
    /// The colour of the emboss under dark text, or over light text.
    emboss: (f32, Color32),
    field: Color32,
    field_edge: Color32,
    badge: Color32,
    placeholder: Color32,
    sheet: Color32,
    danger: Color32,
}

static LIGHT: Palette = Palette {
    bar: [(0.0, rgb(0xe8e8e8)), (1.0, rgb(0xc2c2c2))],
    bar_edge: rgb(0x8e8e8e),
    bar_shine: white(150),
    bar_text: rgb(0x333333),
    side: rgb(0xdee4ea),
    side_edge: rgb(0xa0a6ad),
    side_head: rgb(0x5f6e7d),
    pane: Color32::WHITE,
    text: rgb(0x222222),
    weak: rgb(0x6b6b6b),
    rule: rgb(0xe2e2e2),
    button: [
        (0.0, rgb(0xfdfdfd)),
        (0.5, rgb(0xe8e8e8)),
        (0.5, rgb(0xdcdcdc)),
        (1.0, rgb(0xededed)),
    ],
    button_held: [(0.0, rgb(0xa8a8a8)), (1.0, rgb(0xc4c4c4))],
    button_edge: rgb(0x7b7b7b),
    emboss: (1.0, white(170)),
    field: Color32::WHITE,
    field_edge: rgb(0x8a8a8a),
    badge: rgb(0x7b8b9f),
    placeholder: rgb(0xc3cbd3),
    sheet: rgb(0xececec),
    danger: rgb(0xb5322c),
};

static DARK: Palette = Palette {
    bar: [(0.0, rgb(0x5b6069)), (1.0, rgb(0x383c43))],
    bar_edge: rgb(0x15171a),
    bar_shine: white(38),
    bar_text: rgb(0xe4e8ef),
    side: rgb(0x2b2e33),
    side_edge: rgb(0x15171a),
    side_head: rgb(0x9aa3b2),
    pane: rgb(0x3b3f46),
    text: rgb(0xf2f4f7),
    weak: rgb(0xb4bac4),
    rule: rgb(0x53585f),
    button: [
        (0.0, rgb(0x747a84)),
        (0.5, rgb(0x5c616a)),
        (0.5, rgb(0x51565e)),
        (1.0, rgb(0x5e636c)),
    ],
    button_held: [(0.0, rgb(0x2a2d32)), (1.0, rgb(0x3b3f46))],
    button_edge: rgb(0x15171a),
    emboss: (-1.0, black(130)),
    field: rgb(0x24272b),
    field_edge: rgb(0x15171a),
    badge: rgb(0x6a7485),
    placeholder: rgb(0x4b5058),
    sheet: rgb(0x43474e),
    danger: rgb(0xff8f80),
};

/// The colours for `ui`: egui follows the device's light or dark setting.
pub fn palette(ui: &Ui) -> &'static Palette {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

/// The chosen row of the source list.
const CHOSEN: [(f32, Color32); 2] = [(0.0, rgb(0x6ea2dc)), (1.0, rgb(0x3f7bc8))];
/// The button Return would press.
const AQUA: [(f32, Color32); 4] = [
    (0.0, rgb(0x8fbaf0)),
    (0.5, rgb(0x4d8ce0)),
    (0.5, rgb(0x2a72d8)),
    (1.0, rgb(0x5ea6f2)),
];
const AQUA_HELD: [(f32, Color32); 2] = [(0.0, rgb(0x2f62b0)), (1.0, rgb(0x4482d0))];
const AQUA_EDGE: Color32 = rgb(0x2a5ea5);
/// White text's dark line over it.
const ON_BLUE: (f32, Color32) = (-1.0, black(90));
/// How opaque the words of a greyed-out blue button are, here and in the phone's look.
pub(super) const GREYED_WORDS: f32 = 0.75;

/// The desktop's type, colours and control sizes for `ui` and its children.
pub fn style(ui: &mut Ui) {
    ios5::install_font(ui.ctx());
    let regular = |size| font(ui.ctx(), size, false);
    let styles = [
        (TextStyle::Heading, font(ui.ctx(), 20.0, true)),
        (TextStyle::Body, regular(TEXT)),
        (TextStyle::Button, regular(TEXT)),
        (TextStyle::Small, regular(11.0)),
        (TextStyle::Monospace, egui::FontId::monospace(TEXT)),
    ];
    let p = palette(ui);
    let s = ui.style_mut();
    s.text_styles.extend(styles);
    s.spacing.interact_size.y = CONTROL;
    s.spacing.button_padding = vec2(8.0, 2.0);
    s.spacing.item_spacing = vec2(8.0, 6.0);
    s.spacing.scroll.fade.strength = 0.0;
    s.interaction.selectable_labels = false;
    let v = &mut s.visuals;
    v.weak_text_color = Some(p.weak);
    v.error_fg_color = p.danger;
    v.text_edit_bg_color = Some(p.field);
    v.panel_fill = p.pane;
    v.window_fill = p.sheet;
    v.selection.bg_fill = rgb(0x3f7bc8);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.slider_trailing_fill = true;
    let w = &mut v.widgets;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.fg_stroke.color = p.text;
        state.bg_stroke = Stroke::new(1.0, p.field_edge);
        state.corner_radius = 4.into();
        state.weak_bg_fill = p.field;
        state.expansion = 0.0;
    }
}

// ---- The window's parts ----

/// The toolbar or the status bar: a gradient, with a line on the side the pane is on.
pub fn paint_bar(ui: &Ui, rect: Rect, line_below: bool) {
    let p = palette(ui);
    let painter = ui.painter();
    painter.add(gradient(&rounded(rect, 0.0), &p.bar));
    let line = |y, colour| painter.hline(rect.x_range(), y, Stroke::new(1.0, colour));
    if line_below {
        line(rect.bottom() - 0.5, p.bar_edge);
    } else {
        line(rect.top() + 0.5, p.bar_edge);
        line(rect.top() + 1.5, p.bar_shine);
    }
}

/// The ground of the source list and of the pane beside it, or of the one that shows.
pub fn paint_split(ui: &Ui, side: Option<Rect>, pane: Option<Rect>) {
    let p = palette(ui);
    if let Some(side) = side {
        ui.painter().rect_filled(side, 0.0, p.side);
    }
    if let Some(pane) = pane {
        ui.painter().rect_filled(pane, 0.0, p.pane);
    }
    if let (Some(side), Some(_)) = (side, pane) {
        let line = Stroke::new(1.0, p.side_edge);
        ui.painter().vline(side.right() - 0.5, side.y_range(), line);
    }
}

/// A sheet's ground: square where it comes out from under the toolbar.
pub fn sheet_ground(ui: &Ui, rect: Rect) -> Shape {
    let p = palette(ui);
    let outline = ios5::rounded_ends(rect.shrink(0.5), 0.0, 5.0);
    let shadow = egui::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(130),
    };
    Shape::Vec(vec![
        shadow.as_shape(rect, 5.0).into(),
        egui::epaint::PathShape::convex_polygon(outline.clone(), p.sheet, Stroke::NONE).into(),
        edge(outline, Color32::from_black_alpha(110)),
    ])
}

/// A thin line across the pane.
pub fn rule(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let line = Stroke::new(1.0, palette(ui).rule);
    ui.painter().hline(rect.x_range(), rect.center().y, line);
}

/// One line of text at `at`, its `align` corner, side or middle there, cut with an "…" at `width`.
fn line_at(ui: &Ui, at: egui::Pos2, align: Align2, text: &str, width: f32, ink: Ink) {
    let format = egui::text::TextFormat::simple(font(ui.ctx(), ink.size, ink.bold), Color32::PLACEHOLDER);
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = ui.painter().layout_job(job);
    let centre = align.anchor_size(at, galley.size()).center();
    ios5::embossed(ui.painter(), centre, galley, ink.colour, ink.emboss);
}

/// How a line of text is painted.
#[derive(Clone, Copy)]
struct Ink {
    size: f32,
    bold: bool,
    colour: Color32,
    emboss: (f32, Color32),
}

/// The toolbar's title, in the middle of `bar`, unless that is outside `free`, the part with no buttons on it.
pub fn bar_title(ui: &Ui, bar: Rect, free: egui::Rangef, title: &str) {
    /// Half of what a short title takes, and the space beside it.
    const HALF: f32 = 32.0;
    let middle = bar.center().x;
    if middle - HALF < free.min || middle + HALF > free.max {
        return;
    }
    let p = palette(ui);
    let ink = Ink {
        size: TEXT,
        bold: true,
        colour: p.bar_text,
        emboss: p.emboss,
    };
    line_at(ui, bar.center(), Align2::CENTER_CENTER, title, bar.width() / 3.0, ink);
}

// ---- Buttons ----

/// Which button it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// What the person most likely wants: blue.
    Aqua,
    /// [`Kind::Aqua`] with round ends: the pane's Connect.
    Round,
    /// It takes something away: red words.
    Danger,
}

/// The ring around what has the keyboard.
fn focus_ring(ui: &Ui, rect: Rect, radius: f32) {
    let stroke = Stroke::new(3.0, rgb(0x5b9bf0).gamma_multiply(0.7));
    ui.painter()
        .rect_stroke(rect, radius, stroke, egui::StrokeKind::Outside);
}

/// Paints a button in `rect`; what is on it comes after.
fn paint_button(ui: &Ui, rect: Rect, radius: f32, aqua: bool, held: bool) {
    let p = palette(ui);
    let outline = rounded(rect.shrink(0.5), radius);
    let fill = match (aqua, held) {
        (true, false) => gradient(&outline, &AQUA),
        (true, true) => gradient(&outline, &AQUA_HELD),
        (false, false) => gradient(&outline, &p.button),
        (false, true) => gradient(&outline, &p.button_held),
    };
    ui.painter().add(fill);
    let line = if aqua { AQUA_EDGE } else { p.button_edge };
    ui.painter().add(edge(outline, line));
}

/// A button as wide as its words, and at least `least` points.
pub fn button_at_least(ui: &mut Ui, text: &str, kind: Kind, least: f32) -> Response {
    let words = font(ui.ctx(), TEXT, false);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), words, Color32::PLACEHOLDER);
    let size = vec2((galley.size().x + 24.0).max(least), CONTROL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    let held = response.is_pointer_button_down_on();
    let aqua = matches!(kind, Kind::Aqua | Kind::Round);
    let radius = if kind == Kind::Round { CONTROL / 2.0 - 1.0 } else { 4.0 };
    paint_button(ui, rect, radius, aqua, held);
    let p = palette(ui);
    let mut painter = ui.painter().clone();
    let (colour, emboss) = match kind {
        Kind::Aqua | Kind::Round if !ui.is_enabled() => {
            // The blue is pale now: white words would be lost on it in light mode. They fade less than the blue.
            painter.set_opacity(painter.opacity() * GREYED_WORDS / ui.visuals().disabled_alpha());
            (p.text, p.emboss)
        }
        Kind::Aqua | Kind::Round => (Color32::WHITE, ON_BLUE),
        Kind::Danger => (p.danger, p.emboss),
        Kind::Plain => (p.text, p.emboss),
    };
    ios5::embossed(&painter, rect.center(), galley, colour, emboss);
    if response.has_focus() {
        focus_ring(ui, rect, radius);
    }
    response
}

/// A button as wide as its words.
pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    button_at_least(ui, text, kind, 0.0)
}

/// What a button with a picture shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Kit(Icon),
    Minus,
}

/// A small button with a picture; `label` names it for screen readers and on hover.
pub fn picture_button(ui: &mut Ui, picture: Picture, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, CONTROL), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    paint_button(ui, rect, 4.0, false, response.is_pointer_button_down_on());
    let colour = palette(ui).text;
    match picture {
        Picture::Kit(icon) => {
            let side = if icon == Icon::Gear { 15.0 } else { 11.0 };
            let spot = Rect::from_center_size(rect.center(), Vec2::splat(side));
            paint_icon(ui.painter(), spot, icon, colour);
        }
        Picture::Minus => {
            let c = rect.center();
            ui.painter().hline(c.x - 5.5..=c.x + 5.5, c.y, Stroke::new(2.0, colour));
        }
    }
    if response.has_focus() {
        focus_ring(ui, rect, 4.0);
    }
    response.on_hover_text(label)
}

// ---- Fields and controls ----

/// A search field, `width` points wide and round at its ends.
pub fn search_field(ui: &mut Ui, id: Id, text: &mut String, hint: &str, width: f32) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL), Sense::hover());
    let p = palette(ui);
    let line = Stroke::new(1.0, p.field_edge);
    ui.painter()
        .rect(rect, CONTROL / 2.0, p.field, line, egui::StrokeKind::Inside);
    // The magnifying glass.
    let glass = pos2(rect.left() + 12.0, rect.center().y - 1.0);
    let line = Stroke::new(1.5, p.weak);
    ui.painter().circle_stroke(glass, 3.8, line);
    ui.painter()
        .line_segment([glass + vec2(2.8, 2.8), glass + vec2(6.0, 6.0)], line);
    let inside = Rect::from_min_max(pos2(rect.left() + 23.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom()));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .hint_text(hint)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER)
        .min_size(inside.size())
        .desired_width(inside.width());
    let mut words = ui.new_child(UiBuilder::new().max_rect(inside));
    // The round box above is its ground.
    words.visuals_mut().text_edit_bg_color = Some(Color32::TRANSPARENT);
    let field = words.put(inside, edit);
    field.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::TextInput, ui.is_enabled(), hint);
        info.current_text_value = Some(text.clone());
        info
    });
    if field.has_focus() {
        focus_ring(ui, rect, CONTROL / 2.0);
    }
    field
}

/// A text field in a box as wide as what is left.
pub fn text_field(ui: &mut Ui, edit: egui::TextEdit<'_>) -> Response {
    let field = ui.add(
        edit.align(Align2::LEFT_CENTER)
            .min_size(vec2(0.0, CONTROL + 2.0))
            .desired_width(f32::INFINITY),
    );
    if field.has_focus() {
        focus_ring(ui, field.rect, 4.0);
    }
    field
}

/// A line of a form: its name, right-aligned, and its control beside it.
pub fn form_row<R>(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(vec2(width, CONTROL), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_height(CONTROL);
        ui.allocate_ui_with_layout(vec2(NAMES, CONTROL), Layout::right_to_left(Align::Center), |ui| {
            ui.set_min_size(vec2(NAMES, CONTROL));
            if !name.is_empty() {
                ui.label(format!("{name}:"));
            }
        });
        add(ui)
    })
    .inner
}

/// A heading over a form.
pub fn form_head(ui: &mut Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(title).font(font(ui.ctx(), TEXT, true)));
}

/// A dimmed note under a form's controls, lined up with them.
pub fn form_note(ui: &mut Ui, text: &str) {
    form_row(ui, "", |ui| {
        let text = egui::RichText::new(text)
            .text_style(TextStyle::Small)
            .color(ui.visuals().weak_text_color());
        ui.add(egui::Label::new(text).wrap());
    });
}

/// A pop-up button: the chosen one of `choices`, and a menu of them all.
pub fn popup<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    value: &mut T,
    choices: &[T],
    text: impl Fn(T) -> String,
) {
    const WIDTH: f32 = 200.0;
    let under = ui.painter().add(Shape::Noop);
    let p = palette(ui);
    let shown = ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            state.weak_bg_fill = Color32::TRANSPARENT;
            state.bg_stroke = Stroke::NONE;
        }
        egui::ComboBox::from_id_salt(("mac-popup", name))
            .width(WIDTH)
            .selected_text(text(*value))
            .icon(|ui, rect, visuals, _| {
                let (c, colour) = (rect.center(), visuals.fg_stroke.color);
                for up in [-1.0, 1.0] {
                    let base = c.y + 1.5 * up;
                    let points = vec![
                        pos2(c.x - 3.0, base),
                        pos2(c.x + 3.0, base),
                        pos2(c.x, base + 4.0 * up),
                    ];
                    ui.painter()
                        .add(Shape::convex_polygon(points, colour, Stroke::NONE));
                }
            })
            .show_ui(ui, |ui| {
                style(ui);
                for &choice in choices {
                    ui.selectable_value(value, choice, text(choice));
                }
            })
            .response
    });
    let response = shown.inner;
    let outline = rounded(response.rect.shrink(0.5), 4.0);
    ui.painter().set(
        under,
        Shape::Vec(vec![
            gradient(&outline, &p.button).into(),
            edge(outline, p.button_edge),
        ]),
    );
    if response.has_focus() {
        focus_ring(ui, response.rect, 4.0);
    }
}

/// A checkbox with its words beside it. True when the person changed it.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str) -> bool {
    const BOX: f32 = 14.0;
    let words = font(ui.ctx(), TEXT, false);
    let p = palette(ui);
    let galley = ui.painter().layout_no_wrap(text.to_string(), words, p.text);
    let size = vec2(BOX + 6.0 + galley.size().x, CONTROL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, text));
    let square = Rect::from_center_size(pos2(rect.left() + BOX / 2.0, rect.center().y), Vec2::splat(BOX));
    paint_button(ui, square, 3.0, *on, response.is_pointer_button_down_on());
    if *on {
        let at = |x: f32, y: f32| square.min + square.size() * vec2(x, y);
        ui.painter().add(egui::epaint::PathShape::line(
            vec![at(0.22, 0.52), at(0.43, 0.76), at(0.8, 0.22)],
            Stroke::new(2.0, Color32::WHITE),
        ));
    }
    let left = pos2(square.right() + 6.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(left, galley, p.text);
    if response.has_focus() {
        focus_ring(ui, square, 3.0);
    }
    response.clicked()
}

/// A segmented control: a few short choices side by side, the chosen one pressed in.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, choices: &[(T, &str)]) {
    let p = palette(ui);
    ui.spacing_mut().item_spacing.x = 0.0;
    for (i, &(choice, text)) in choices.iter().enumerate() {
        let words = font(ui.ctx(), TEXT, false);
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_string(), words, Color32::PLACEHOLDER);
        let size = vec2(galley.size().x + 22.0, CONTROL);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        if response.clicked() {
            *value = choice;
        }
        let chosen = *value == choice;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), chosen, text));
        // The edges of two neighbours are one line.
        let mut plate = rect;
        plate.max.x += if i + 1 < choices.len() { 1.0 } else { 0.0 };
        paint_button(ui, plate, 0.0, chosen, response.is_pointer_button_down_on());
        let (colour, emboss) = if chosen { (Color32::WHITE, ON_BLUE) } else { (p.text, p.emboss) };
        ios5::embossed(ui.painter(), rect.center(), galley, colour, emboss);
        if response.has_focus() {
            focus_ring(ui, rect, 0.0);
        }
    }
}

// ---- The source list ----

/// A heading of the source list.
pub fn side_head(ui: &mut Ui, title: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    let p = palette(ui);
    let ink = Ink {
        size: 11.0,
        bold: true,
        colour: p.side_head,
        emboss: p.emboss,
    };
    let at = pos2(rect.left() + 12.0, rect.bottom() - 4.0);
    line_at(ui, at, Align2::LEFT_BOTTOM, title, rect.width() - 20.0, ink);
}

/// A row of the source list: a dot or a spinner, its name, and a badge ("Pair", "Wake") on its right.
pub fn side_row(ui: &mut Ui, mark: Option<Mark>, name: &str, badge: Option<&str>, chosen: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SIDE_ROW), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), chosen, name));
    let p = palette(ui);
    let (y, mut right) = (rect.center().y, rect.right() - 10.0);
    if chosen {
        ui.painter().add(gradient(&rounded(rect, 0.0), &CHOSEN));
        let top = Stroke::new(1.0, rgb(0x5b90cf));
        ui.painter().hline(rect.x_range(), rect.top() + 0.5, top);
    }
    let spot = pos2(rect.left() + 18.0, y);
    match mark {
        Some(Mark::Dot(colour)) => {
            ui.painter()
                .circle(spot, 4.0, colour, Stroke::new(1.0, black(70)));
        }
        Some(Mark::Spinner) => {
            let on_dark = chosen || ui.visuals().dark_mode;
            ios5::paint_spinner(ui, spot, (1.3, 2.8, 6.0), on_dark);
        }
        None => {}
    }
    if let Some(badge) = badge {
        let galley = ios5::fitted(ui.painter(), badge, 10.0, 60.0);
        let size = vec2(galley.size().x + 12.0, 15.0);
        let pill = Rect::from_min_size(pos2(right - size.x, y - size.y / 2.0), size);
        let (fill, ink) = if chosen { (Color32::WHITE, rgb(0x3f7bc8)) } else { (p.badge, Color32::WHITE) };
        ui.painter().rect_filled(pill, size.y / 2.0, fill);
        let none = (0.0, Color32::TRANSPARENT);
        ios5::embossed(ui.painter(), pill.center(), galley, ink, none);
        right = pill.left() - 6.0;
    }
    let left = rect.left() + 30.0;
    let ink = Ink {
        size: TEXT,
        bold: chosen,
        colour: if chosen { Color32::WHITE } else { p.text },
        emboss: if chosen { ON_BLUE } else { (0.0, Color32::TRANSPARENT) },
    };
    line_at(ui, pos2(left, y), Align2::LEFT_CENTER, name, right - left, ink);
    if response.has_focus() {
        focus_ring(ui, rect.shrink(3.0), 3.0);
    }
    response
}

/// Dimmed words where rows of the source list would be.
pub fn side_text(ui: &mut Ui, text: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SIDE_ROW), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let ink = Ink {
        size: TEXT,
        bold: false,
        colour: palette(ui).side_head,
        emboss: (0.0, Color32::TRANSPARENT),
    };
    let at = pos2(rect.left() + 30.0, rect.center().y);
    line_at(ui, at, Align2::LEFT_CENTER, text, rect.width() - 40.0, ink);
}

/// A row still being looked for: a grey bar where its name will be.
pub fn side_skeleton(ui: &mut Ui) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), SIDE_ROW), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Loading"));
    let bar = Rect::from_min_size(pos2(rect.left() + 30.0, rect.center().y - 5.0), vec2(110.0, 10.0));
    ui.painter().rect_filled(bar, 3.0, palette(ui).placeholder);
}

// ---- The pane ----

/// A computer's screen on its foot, 72 points wide: dark while it is off.
pub fn monitor(ui: &mut Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(72.0, 66.0), Sense::hover());
    let screen = Rect::from_min_size(rect.min, vec2(72.0, 54.0));
    let foot = Rect::from_min_max(
        pos2(rect.center().x - 13.0, screen.bottom()),
        pos2(rect.center().x + 13.0, rect.bottom() - 2.0),
    );
    let metal = [(0.0, rgb(0xd6d9dd)), (1.0, rgb(0x9a9ea4))];
    let glass = if on {
        [(0.0, rgb(0x6ea2dc)), (1.0, rgb(0x1d4a94))]
    } else {
        [(0.0, rgb(0x3b4250)), (1.0, rgb(0x151820))]
    };
    let shadow = egui::Shadow {
        offset: [0, 2],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(80),
    };
    let painter = ui.painter();
    painter.add(shadow.as_shape(screen, 5.0));
    painter.add(gradient(&ios5::rounded_ends(foot, 0.0, 3.0), &metal));
    painter.rect_filled(screen, 5.0, rgb(0xc8ccd2));
    painter.add(gradient(&rounded(screen.shrink(3.0), 2.0), &glass));
    painter.rect_stroke(screen, 5.0, Stroke::new(1.0, black(90)), egui::StrokeKind::Inside);
}

/// A `ui` over `rect`, laid out as `layout`, that paints nothing outside it.
pub fn part(ui: &mut Ui, rect: Rect, layout: Layout) -> Ui {
    let mut part = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    part.set_clip_rect(rect.intersect(ui.clip_rect()));
    part
}

/// The end of a sheet: its buttons, from the right in, the first the one the person most likely wants.
pub fn sheet_buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(14.0);
    let size = vec2(ui.available_width(), CONTROL);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), add)
        .inner
}

/// A sheet's title.
pub fn sheet_title(ui: &mut Ui, title: &str) {
    let text = egui::RichText::new(title).font(font(ui.ctx(), 15.0, true));
    let label = ui.add(egui::Label::new(text).truncate());
    label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
}

#[cfg(test)]
pub(super) mod contrast_tests;
