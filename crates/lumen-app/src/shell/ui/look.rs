//! The look of lumen's own screens (the Host list, the pairing sheet, the Settings screen): iOS 5's, after iFizBox's
//! Theme > Style > iOS 5. A nav bar over a pinstripe ground, grouped tables, glossy buttons, 44-point touch
//! targets, and sheets that slide over a screen. Light and dark follow the device. The colours and the drawing are
//! in [`ios5`]; [`motion`] says when nothing should move. A computer's window has a look of its own, [`mac2012`]:
//! a [`sheet`] takes it by itself.

pub mod icons;
pub mod ios5;
pub mod mac2012;
pub mod motion;

use egui::{
    Align, Align2, Color32, Id, Layout, Order, Pos2, Rect, Response, Sense, Shape, Stroke,
    TextStyle, Ui, UiBuilder, UiKind, UiStackInfo, Vec2, pos2, vec2,
};

use super::transition::{self, Enter};
use ios5::{Gloss, palette};

/// The smallest touch target, in points (Apple's and Android's guidance).
pub const TARGET: f32 = 44.0;
/// The content column's widest, so a desktop window does not stretch the rows across a wide screen.
const COLUMN: f32 = 620.0;
/// How high a row with a line under its title is.
pub const ROW_WITH_DETAIL: f32 = 60.0;
/// A sheet's widest.
const SHEET: f32 = 520.0;
/// Below this width (points) a sheet hangs from the bottom edge; at or above it, it is a centred dialog.
pub const NARROW_WIDTH: f32 = 560.0;

/// The space the screens leave above [`back_bar`]; the bar covers it.
const ABOVE_BAR: f32 = 4.0;
/// The space between a group's edge and its rows' content.
const ROW_PAD: f32 = 10.0;

/// The kit's type, colours and 44-point targets for `ui` and its children, and the pinstripe ground of the whole
/// screen behind them. A screen calls it first.
pub fn apply(ui: &mut Ui) {
    style(ui);
    ios5::ground(ui);
}

/// [`apply`] without the ground, for what lies over a screen.
pub(super) fn style(ui: &mut Ui) {
    ios5::install_font(ui.ctx());
    let regular = |size| ios5::font(ui.ctx(), size, false);
    let styles = [
        (TextStyle::Heading, ios5::font(ui.ctx(), 20.0, true)),
        (TextStyle::Body, regular(17.0)),
        (TextStyle::Button, regular(17.0)),
        (TextStyle::Small, regular(14.0)),
        (TextStyle::Monospace, egui::FontId::monospace(15.0)),
    ];
    let p = palette(ui);
    let s = ui.style_mut();
    s.text_styles.extend(styles);
    s.spacing.interact_size.y = TARGET;
    s.spacing.button_padding = vec2(12.0, 6.0);
    s.spacing.item_spacing = vec2(8.0, 6.0);
    // Rows end at a scroll area's edge, as iOS 5's do: egui's fade would hide the pinstripes there.
    s.spacing.scroll.fade.strength = 0.0;
    // A tap on a row's text is a tap on the row, not the start of a text selection.
    s.interaction.selectable_labels = false;
    let v = &mut s.visuals;
    v.weak_text_color = Some(p.weak);
    v.hyperlink_color = p.detail;
    v.error_fg_color = p.danger;
    v.text_edit_bg_color = Some(p.field);
    v.panel_fill = p.ground();
    v.window_fill = p.table;
    v.window_stroke = Stroke::new(1.0, p.table_edge);
    v.selection.bg_fill = Color32::from_rgb(0x2f, 0x6f, 0xdd);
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
        state.corner_radius = 6.into();
        state.weak_bg_fill = p.field;
        state.expansion = 0.0;
    }
}

/// The dot of a Host that answered the last search.
pub const ONLINE: Color32 = Color32::from_rgb(90, 200, 120);

/// The dot of a Host that is on but no longer knows this Client.
pub const FORGOT_US: Color32 = Color32::from_rgb(230, 150, 50);

/// A column of at most [`COLUMN`] points, centred in `ui`.
pub fn column<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let space = ui.available_rect_before_wrap();
    if space.width() <= COLUMN {
        return body(ui);
    }
    let rect = Rect::from_min_size(
        pos2(space.center().x - COLUMN / 2.0, space.top()),
        vec2(COLUMN, space.height()),
    );
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.set_width(COLUMN);
        body(ui)
    })
    .inner
}

/// A group's heading: bold slate, above the group.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    let p = palette(ui);
    let font = ios5::font(ui.ctx(), 17.0, true);
    inset(ui, |ui| {
        ios5::paragraph(ui, title, font, p.head, p.emboss, Align::Min);
    });
}

/// A note under a group, centred.
pub fn note(ui: &mut Ui, text: &str) {
    let p = palette(ui);
    let font = ios5::font(ui.ctx(), 15.0, false);
    inset(ui, |ui| {
        ios5::paragraph(ui, text, font, p.head, p.emboss, Align::Center);
    });
}

/// Runs `add` in the width of `ui`, 9 points in from both sides.
fn inset(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let space = ui.available_rect_before_wrap().shrink2(vec2(9.0, 0.0));
    ui.scope_builder(UiBuilder::new().max_rect(space), add);
}

/// What sits before the line under a row's title, in the same space, so the line stays put when it changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Dot(Color32),
    /// Not known yet.
    Spinner,
}

/// Rows drawn inside one grouped table, with a line between them.
pub struct Group<'a> {
    pub ui: &'a mut Ui,
    rows: usize,
    /// The row under the finger or the pointer: where its fill goes, its rectangle and its number.
    lit: Option<Lit>,
}

struct Lit {
    under: egui::layers::ShapeIdx,
    rect: Rect,
    row: usize,
    pressed: bool,
}

/// Draws a group of rows.
pub fn group<R>(ui: &mut Ui, body: impl FnOnce(&mut Group<'_>) -> R) -> R {
    /// The table's corners.
    const RADIUS: f32 = 9.5;
    let p = palette(ui);
    let table = ui.painter().add(Shape::Noop);
    let shown = egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(ROW_PAD as i8, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.visuals_mut().weak_text_color = Some(p.subtitle);
            let mut group = Group {
                ui,
                rows: 0,
                lit: None,
            };
            let out = body(&mut group);
            (out, group.rows, group.lit)
        });
    let (out, rows, lit) = shown.inner;
    let rect = shown.response.rect.shrink(0.5);
    let outline = ios5::rounded(rect, RADIUS);
    let fill = egui::epaint::PathShape::convex_polygon(outline.clone(), p.table, Stroke::NONE);
    ui.painter().set(table, fill);
    if let Some(lit) = lit {
        // The first and last rows' fills follow the table's corners.
        let top = if lit.row == 1 { RADIUS } else { 0.0 };
        let bottom = if lit.row == rows { RADIUS } else { 0.0 };
        let area = Rect::from_x_y_ranges(rect.x_range(), lit.rect.y_range()).intersect(rect);
        let shape = ios5::rounded_ends(area, top, bottom);
        let fill: Shape = if lit.pressed {
            ios5::gradient(&shape, &ios5::PRESSED_ROW).into()
        } else {
            let faint = Color32::from_rgb(0x27, 0x65, 0xdb).gamma_multiply(0.10);
            egui::epaint::PathShape::convex_polygon(shape, faint, Stroke::NONE).into()
        };
        ui.painter().set(lit.under, fill);
    }
    let top = rect.left() + RADIUS..=rect.right() - RADIUS;
    let inset = Stroke::new(1.0, p.table_inset);
    ui.painter().hline(top, rect.top() + 1.0, inset);
    ui.painter().add(ios5::edge(outline, p.table_edge));
    out
}

impl Group<'_> {
    /// Starts a row: a line above every row but the first, dark over light.
    fn next(&mut self) {
        if self.rows > 0 {
            let p = palette(self.ui);
            let (rect, _) = self
                .ui
                .allocate_exact_size(vec2(self.ui.available_width(), 1.0), Sense::hover());
            let across = rect.expand2(vec2(ROW_PAD - 1.0, 0.0)).x_range();
            let y = rect.center().y;
            let painter = self.ui.painter();
            painter.hline(across, y, Stroke::new(1.0, p.divider));
            painter.hline(across, y + 1.0, Stroke::new(1.0, p.divider_light));
        }
        self.rows += 1;
    }

    /// A setting: its name on the left, its control (`add`) on the right.
    pub fn setting(&mut self, name: &str, add: impl FnOnce(&mut Ui)) {
        self.next();
        let width = self.ui.available_width();
        let label = egui::RichText::new(name).font(ios5::font(self.ui.ctx(), 17.0, true));
        self.ui.allocate_ui_with_layout(
            vec2(width, TARGET),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_size(vec2(width, TARGET));
                ui.add(egui::Label::new(label).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    value_style(ui);
                    add(ui)
                });
            },
        );
    }

    /// A setting with an on/off switch; true when the person flipped it.
    pub fn toggle(&mut self, name: &str, on: &mut bool) -> bool {
        let mut changed = false;
        self.setting(name, |ui| changed = toggle(ui, on, name).changed());
        changed
    }

    /// A row still being looked for: grey bars where an icon, a title and a line will be, as high as such a row.
    pub fn skeleton(&mut self) {
        self.next();
        let size = vec2(self.ui.available_width(), ROW_WITH_DETAIL);
        let (rect, response) = self.ui.allocate_exact_size(size, Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Loading"));
        ios5::paint_skeleton(self.ui, rect);
    }

    /// Anything else as a row of its own (a slider, a spinner and a line of text), at least [`TARGET`] high.
    pub fn custom<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.next();
        let width = self.ui.available_width();
        self.ui
            .allocate_ui_with_layout(
                vec2(width, TARGET),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_size(vec2(width, TARGET));
                    add(ui)
                },
            )
            .inner
    }

    /// A row that is one tap target: an optional icon, a title, an optional dimmed line under it, and what
    /// sits on its right (`trailing`, drawn from the right edge). `label` names it for screen readers.
    pub fn tap_row(
        &mut self,
        icon: Option<Icon>,
        title: &str,
        detail: Option<(&str, Option<Color32>)>,
        trailing: impl FnOnce(&mut Ui),
    ) -> Response {
        let detail = detail.map(|(text, dot)| (text, dot.map(Mark::Dot)));
        self.marked_row(icon, title, detail, trailing)
    }

    /// [`Group::tap_row`] with a dot or a small spinner before the line under its title.
    pub fn marked_row(
        &mut self,
        icon: Option<Icon>,
        title: &str,
        detail: Option<(&str, Option<Mark>)>,
        trailing: impl FnOnce(&mut Ui),
    ) -> Response {
        self.next();
        let height = if detail.is_some() {
            ROW_WITH_DETAIL
        } else {
            TARGET
        };
        let width = self.ui.available_width();
        let (rect, response) = self
            .ui
            .allocate_exact_size(vec2(width, height), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
        let pressed = response.is_pointer_button_down_on();
        if pressed || response.hovered() {
            self.lit = Some(Lit {
                under: self.ui.painter().add(Shape::Noop),
                rect,
                row: self.rows,
                pressed,
            });
        }
        let mut row = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if pressed {
            // White on the blue, what the caller draws too.
            let v = row.visuals_mut();
            v.override_text_color = Some(Color32::WHITE);
            v.weak_text_color = Some(Color32::WHITE);
        }
        if let Some(icon) = icon {
            let (spot, _) = row.allocate_exact_size(Vec2::splat(29.0), Sense::hover());
            let tile = Color32::from_rgb(0x8c, 0x99, 0xb3);
            row.painter().rect_filled(spot, 6.0, tile);
            paint_icon(row.painter(), spot.shrink(5.0), icon, Color32::WHITE);
            row.add_space(1.0);
        }
        row.with_layout(Layout::right_to_left(Align::Center), |ui| {
            trailing(ui);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                // Lines of text, not 44-point targets: the row is the target.
                ui.spacing_mut().interact_size.y = 16.0;
                // Centre the one or two lines in the row.
                let lines = if detail.is_some() { 36.0 } else { 20.0 };
                ui.add_space(((height - lines) / 2.0).max(0.0));
                let bold = ios5::font(ui.ctx(), 17.0, true);
                ui.add(egui::Label::new(egui::RichText::new(title).font(bold)).truncate());
                if let Some((text, mark)) = detail {
                    ui.horizontal(|ui| {
                        if let Some(mark) = mark {
                            let (spot, seen) =
                                ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                            match mark {
                                Mark::Dot(colour) => {
                                    ui.painter().circle_filled(spot.center(), 3.5, colour);
                                }
                                Mark::Spinner => {
                                    seen.widget_info(|| {
                                        let role = egui::Role::ProgressIndicator;
                                        egui::WidgetInfo::labeled(role, true, "Working")
                                    });
                                    let on_dark = pressed || ui.visuals().dark_mode;
                                    let spokes = (1.3, 2.8, 6.0);
                                    ios5::paint_spinner(ui, spot.center(), spokes, on_dark);
                                }
                            }
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(text)
                                    .text_style(TextStyle::Small)
                                    .color(ui.visuals().weak_text_color()),
                            )
                            .truncate(),
                        );
                    });
                }
            });
        });
        response
    }
}

/// Text and drop-downs at the right of a setting: its value, in the detail blue, with no box around it.
pub fn value_style(ui: &mut Ui) {
    let detail = palette(ui).detail;
    let w = &mut ui.visuals_mut().widgets;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.fg_stroke.color = detail;
        state.weak_bg_fill = Color32::TRANSPARENT;
        state.bg_stroke = Stroke::NONE;
    }
}

/// An ON/OFF switch, 77 by 27 points inside a 44-point target.
pub fn toggle(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let size = vec2(ios5::SWITCH.x, TARGET);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, name));
    let along = if motion::reduced(ui.ctx()) {
        f32::from(u8::from(*on))
    } else {
        ui.ctx().animate_bool_responsive(response.id, *on)
    };
    let track = Rect::from_center_size(rect.center(), ios5::SWITCH);
    ios5::paint_switch(ui, track, along, response.is_pointer_button_down_on());
    response
}

/// A small glossy label on the right of a row ("Pair", "Wake"): blue when `filled`, else slate. Not a button of
/// its own: the row is.
pub fn pill(ui: &mut Ui, text: &str, filled: bool) {
    ios5::row_button(ui, text, !filled);
}

/// A full-width primary button, glossy blue.
pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    ui.add_enabled_ui(enabled, |ui| ios5::glossy(ui, text, Gloss::Blue))
        .inner
}

/// The small spinner: 12 spokes, turning a spoke at a time.
pub fn spinner(ui: &mut Ui) {
    ios5::spinner(ui, false);
}

/// A full-width plain button, glossy light grey; `danger` draws it in red (Forget).
pub fn secondary(ui: &mut Ui, text: &str, danger: bool) -> Response {
    let gloss = if danger { Gloss::Red } else { Gloss::Light };
    ios5::glossy(ui, text, gloss)
}

/// [`secondary`] while what it started still runs: a spinner beside its words, and it takes no taps.
pub fn secondary_working(ui: &mut Ui, text: &str) {
    let button = ui
        .add_enabled_ui(false, |ui| secondary(ui, text, false))
        .inner;
    let words = ios5::fitted(ui.painter(), text, 18.0, button.rect.width() - 20.0);
    let centre = button.rect.center() - vec2(words.size().x / 2.0 + 20.0, 0.0);
    ios5::paint_spinner(ui, centre, (2.0, 6.0, 9.0), false);
}

/// The icons lumen draws itself, so they look the same with any font.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Gear,
    Plus,
    Chevron,
    More,
    Computer,
}

/// An icon button with a 44-point target: a bar button in a nav bar, the bare icon anywhere else. `label` names it
/// for screen readers and on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TARGET), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let pressed = response.is_pointer_button_down_on();
    let spot = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    if in_nav_bar(ui) {
        ios5::paint_bar_button(ui, rect, pressed);
        // The glyph's dark line above it, as the words on bar buttons have.
        let above = spot.translate(vec2(0.0, -1.0));
        paint_icon(ui.painter(), above, icon, Color32::from_black_alpha(115));
        paint_icon(ui.painter(), spot, icon, Color32::WHITE);
    } else {
        let colour = ui.visuals().weak_text_color();
        if response.hovered() || pressed {
            ui.painter()
                .circle_filled(rect.center(), 20.0, colour.gamma_multiply(0.2));
        }
        paint_icon(ui.painter(), spot.expand(2.0), icon, colour);
    }
    response.on_hover_text(label)
}

/// The tag a nav bar puts on its [`Ui`], so an [`icon_button`] in it is drawn as a bar button.
const IN_NAV_BAR: &str = "lumen-nav-bar";

fn in_nav_bar(ui: &Ui) -> bool {
    ui.stack().iter().any(|s| s.tags().contains(IN_NAV_BAR))
}

/// The chevron at the end of a row that opens something.
pub fn chevron(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 14.0), Sense::hover());
    let colour = if ui.visuals().override_text_color.is_some() {
        Color32::WHITE // on a pressed row
    } else {
        palette(ui).chevron
    };
    paint_icon(ui.painter(), rect, Icon::Chevron, colour);
}

/// The checkmark at the end of the chosen row of a list of choices.
pub fn checkmark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(15.0, 14.0), Sense::hover());
    let colour = if ui.visuals().override_text_color.is_some() {
        Color32::WHITE // on a pressed row
    } else {
        palette(ui).detail
    };
    let at = |x: f32, y: f32| rect.min + rect.size() * vec2(x, y);
    ui.painter().add(egui::epaint::PathShape::line(
        vec![at(0.08, 0.55), at(0.38, 0.9), at(0.92, 0.08)],
        Stroke::new(2.6, colour),
    ));
}

/// Draws `icon` in `rect` with lines of `colour`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, colour: Color32) {
    let stroke = Stroke::new(2.0, colour);
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    match icon {
        Icon::Plus => {
            let stroke = Stroke::new(r * 0.36, colour);
            painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], stroke);
        }
        Icon::Chevron => {
            // Thick, with a sharp point: 8.75 by 13.2 points at iOS 5's size.
            let h = r * 1.13;
            painter.add(egui::epaint::PathShape::line(
                vec![
                    pos2(c.x - h * 0.6, c.y - h),
                    pos2(c.x + h * 0.4, c.y),
                    pos2(c.x - h * 0.6, c.y + h),
                ],
                Stroke::new(r * 0.62, colour),
            ));
        }
        Icon::More => {
            for dx in [-0.6, 0.0, 0.6] {
                painter.circle_filled(pos2(c.x + dx * r, c.y), 2.2, colour);
            }
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = vec2(a.cos(), a.sin());
                painter.line_segment([c + dir * r * 0.55, c + dir * r], Stroke::new(3.0, colour));
            }
            painter.circle_stroke(c, r * 0.6, stroke);
            painter.circle_stroke(c, r * 0.25, stroke);
        }
        Icon::Computer => {
            let screen = Rect::from_min_max(
                pos2(rect.left(), rect.top() + r * 0.1),
                pos2(rect.right(), rect.top() + r * 1.4),
            );
            painter.rect_stroke(
                screen,
                2.0,
                Stroke::new(1.6, colour),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [pos2(c.x, screen.bottom()), pos2(c.x, rect.bottom() - 1.0)],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x - r * 0.5, rect.bottom() - 1.0),
                    pos2(c.x + r * 0.5, rect.bottom() - 1.0),
                ],
                stroke,
            );
        }
    }
}

/// A nav bar as wide as the window, at the top of the space left in `ui`: `left` and `right` hold its buttons (the
/// right ones are drawn from the edge in), `title` sits in the middle.
pub fn nav_bar<L, R>(
    ui: &mut Ui,
    title: &str,
    left: impl FnOnce(&mut Ui) -> L,
    right: impl FnOnce(&mut Ui) -> R,
) -> (L, R) {
    nav_bar_over(ui, 0.0, title, left, right)
}

/// [`nav_bar`] that also covers the `above` points over the space left in `ui`.
fn nav_bar_over<L, R>(
    ui: &mut Ui,
    above: f32,
    title: &str,
    left: impl FnOnce(&mut Ui) -> L,
    right: impl FnOnce(&mut Ui) -> R,
) -> (L, R) {
    let size = vec2(ui.available_width(), ios5::BAR - above);
    let (mut bar, response) = ui.allocate_exact_size(size, Sense::hover());
    bar.min.y -= above;
    ios5::paint_nav_bar(ui, bar);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    // Its buttons sit 5 points from the edge of a phone's screen, wherever the rows start.
    let out = (bar.left() - ui.ctx().content_rect().left() - 5.0).clamp(-5.0, 7.0);
    let area = bar.expand2(vec2(out, 0.0));
    let mut side = |layout| {
        ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(layout)
                .ui_stack_info(UiStackInfo::new(UiKind::GenericArea).with_tag(IN_NAV_BAR)),
        )
    };
    let mut ui_left = side(Layout::left_to_right(Align::Center));
    let mut ui_right = side(Layout::right_to_left(Align::Center));
    let l = left(&mut ui_left);
    let r = right(&mut ui_right);
    let taken = ui_left.min_rect().width().max(ui_right.min_rect().width());
    let room = (area.width() - 2.0 * (taken + 8.0)).max(0.0);
    ios5::nav_title(ui, bar, title, room);
    (l, r)
}

/// A pushed screen's top bar: a pointed back button and the title. True when Back was tapped.
pub fn back_bar(ui: &mut Ui, title: &str) -> bool {
    let back = |ui: &mut Ui| ios5::back_button(ui, "Back").clicked();
    nav_bar_over(ui, ABOVE_BAR, title, back, |_| {}).0
}

/// Escape, or a Back key (Android's Back button comes through winit as the browser Back key).
pub fn back_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack))
}

/// How a sheet was left this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismiss {
    /// Still open.
    No,
    /// A tap on the dimmed screen around it, or Escape.
    Outside,
}

/// Dims the whole screen under the sheet `id`, status bar too, with black of `alpha`, which comes and goes with
/// the sheet (`enter`). Only `safe` takes taps, the safe area or the part of the screen that should: true when it
/// was tapped.
pub(super) fn veil(ctx: &egui::Context, id: Id, enter: Enter, safe: Rect, alpha: u8) -> bool {
    let alpha = transition::dim(ctx, id, enter, alpha);
    let id = id.with("veil");
    let mut painter = ctx.layer_painter(egui::LayerId::new(Order::Middle, id));
    painter.set_clip_rect(ctx.viewport_rect());
    painter.rect_filled(ctx.viewport_rect(), 0.0, Color32::from_black_alpha(alpha));
    egui::Area::new(id)
        .order(Order::Middle)
        .fixed_pos(safe.min)
        .constrain(false)
        .show(ctx, |ui| {
            // egui clips an Area to the safe area by itself, and `safe` can be more than that.
            ui.set_clip_rect(safe);
            ui.allocate_rect(safe, Sense::click()).clicked()
        })
        .inner
}

/// Draws `body` over the screen, its `at.0` corner, side or middle at the point `at.1`, kept inside `safe`. It
/// comes in, and leaves once it is no longer drawn, as `enter` says.
pub(super) fn over<R>(
    ctx: &egui::Context,
    id: Id,
    enter: Enter,
    safe: Rect,
    at: (Align2, Pos2),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let (align, point) = at;
    let offset = point - align.pos_in_rect(&ctx.content_rect());
    let shown = egui::Area::new(id)
        .order(Order::Foreground)
        .anchor(align, offset)
        .constrain_to(safe)
        .show(ctx, |ui| {
            style(ui);
            ui.multiply_opacity(transition::opacity(ctx, id, enter));
            if enter == Enter::Drop {
                // Its part still under the toolbar does not show.
                let size: Vec2 = ctx.data(|d| d.get_temp(id.with("size"))).unwrap_or_default();
                let clip = transition::below_toolbar(ctx, id, size.y);
                ui.set_clip_rect(clip);
            }
            body(ui)
        });
    transition::place(ctx, id, enter, shown.response.layer_id, shown.response.rect);
    // The Area places itself by last frame's size: when the content grew or shrank (a form opened, the
    // keyboard moved it), draw once more so it sits where it should.
    let size_id = id.with("size");
    let size = shown.response.rect.size();
    if ctx.data(|d| d.get_temp::<Vec2>(size_id)) != Some(size) {
        ctx.data_mut(|d| d.insert_temp(size_id, size));
        ctx.request_repaint();
    }
    shown.inner
}

/// The space between a sheet's edge and its content.
const SHEET_PAD: f32 = 18.0;

/// A nav bar across the top of a [`sheet`], the first thing in it: `title` in the middle, and a Cancel button on
/// the left. True when Cancel was tapped.
pub fn sheet_bar(ui: &mut Ui, title: &str) -> bool {
    let size = vec2(ui.available_width(), ios5::BAR - SHEET_PAD);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    // Out over the sheet's padding, to just inside its edge.
    let mut bar = rect.expand2(vec2(SHEET_PAD - 1.0, 0.0));
    bar.min.y -= SHEET_PAD - 1.0;
    ios5::paint_sheet_bar(ui, bar);
    let mut left = ui.new_child(
        UiBuilder::new()
            .max_rect(bar.shrink2(vec2(6.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let cancelled = ios5::bar_button(&mut left, "Cancel").clicked();
    let room = bar.width() - 2.0 * (left.min_rect().width() + 14.0);
    ios5::nav_title(ui, bar, title, room.max(0.0));
    cancelled
}

/// Draws a sheet over the screen: the screen behind is dimmed, and the sheet hangs from the bottom of the safe
/// area on a phone (or from its top while a text field in it has the keyboard, which would cover the bottom),
/// or sits in the middle of a wide window. In the desktop's look ([`mac2012::fits`]) it drops from the toolbar.
/// `safe` is the safe area. `body` draws the sheet's content.
pub fn sheet<R>(ui: &Ui, id: Id, safe: Rect, body: impl FnOnce(&mut Ui) -> R) -> (R, Dismiss) {
    let ctx = ui.ctx().clone();
    let mac = mac2012::fits(&ctx);
    let (enter, dark) = if mac { (Enter::Drop, 60) } else { (Enter::Slide, 125) };
    let tapped = veil(&ctx, id, enter, safe, dark);
    let dismiss = if tapped || back_pressed(&ctx) {
        Dismiss::Outside
    } else {
        Dismiss::No
    };
    let narrow = safe.width() < NARROW_WIDTH;
    let at = if mac {
        let top = ctx.viewport_rect().top() + mac2012::TOOLBAR;
        (Align2::CENTER_TOP, pos2(safe.center().x, top))
    } else if !narrow {
        (Align2::CENTER_CENTER, safe.center())
    } else if ctx.egui_wants_keyboard_input() {
        (Align2::CENTER_TOP, safe.center_top() + vec2(0.0, 8.0))
    } else {
        (Align2::CENTER_BOTTOM, safe.center_bottom() - vec2(0.0, 8.0))
    };
    let width = (safe.width() - 16.0).min(SHEET);
    // The sheet's content is kept short enough for a phone screen: no scroll area, which would shrink to the
    // size the sheet had last frame.
    let out = over(&ctx, id, enter, safe, at, |ui| {
        if mac {
            mac2012::style(ui);
        }
        let under = ui.painter().add(Shape::Noop);
        let shown = egui::Frame::new()
            .inner_margin(egui::Margin::same(SHEET_PAD as i8))
            .show(ui, |ui| {
                ui.set_width(width - 2.0 * SHEET_PAD);
                body(ui)
            });
        let rect = shown.response.rect;
        if mac {
            let ground = mac2012::sheet_ground(ui, rect);
            ui.painter().set(under, ground);
            return shown.inner;
        }
        let outline = ios5::rounded(rect.shrink(0.5), 9.5);
        let shadow = egui::Shadow {
            offset: [0, 4],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(160),
        };
        ui.painter().set(
            under,
            Shape::Vec(vec![
                shadow.as_shape(rect, 10.0).into(),
                ios5::pinstripes(&outline, palette(ui)).into(),
                ios5::edge(outline, Color32::from_black_alpha(200)),
            ]),
        );
        shown.inner
    });
    (out, dismiss)
}

/// A message across the top of a screen (an error, or "Paired with …"), on the pale yellow of a warning row.
pub fn banner(ui: &mut Ui, text: &str) {
    let (fill, edge, colour) = palette(ui).message;
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(9.5)
        .inner_margin(egui::Margin::symmetric(ROW_PAD as i8, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let text = egui::RichText::new(text).size(15.0).color(colour);
            ui.add(egui::Label::new(text).wrap());
        });
}
