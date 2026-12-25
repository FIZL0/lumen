//! The phone Stream screen's keyboard toolbar: one full-width row, on top of the soft keyboard while it is
//! shown and docked at the bottom of the safe area (above the home indicator) while it is hidden, with the
//! extra-keys row ([`ExtraKey::ROW`], latched Ctrl/Shift/Alt/Super in blue) and the ⋯ button, which scroll
//! sideways under a finger, and at the right end, always in reach, the button that opens or hides the
//! keyboard. ⋯ opens a second row of the same kind above it, the More keys: the person's Host key combos,
//! their Key combo buttons, Home to PrintScreen and F1 to F12 ([`more_keys`]).
//! The rows look like iOS 5's keyboard, so they read as part of the soft keyboard under them.
//!
//! The rows go up and down with the soft keyboard ([`crate::soft_keyboard::height`]). egui's built-in fonts
//! have no arrow, ellipsis or keyboard symbols, so those buttons are drawn as shapes.

use lumen_input::Bindings;

use crate::host_combos::HostCombo;
use crate::mobile_keys::{ExtraKey, MobileKeys, MoreKey, more_keys};
use crate::permissions::Refused;
use crate::shell::ui::look::ios5;
use crate::soft_keyboard::toolbar_bottom;

/// What a tap on the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tap {
    /// The soft keyboard button: open or hide the keyboard.
    Toggle,
    /// A button of the extra-keys row.
    Key(ExtraKey),
    /// The ⋯ button: open or close the panel.
    More,
    /// A button of the ⋯ panel.
    MoreKey(MoreKey),
    /// The person's Host key combo with this number, in the ⋯ panel.
    HostCombo(usize),
}

/// A row's height and a button's least width: big enough for a finger.
const ROW_HEIGHT: f32 = 44.0;
/// How much smaller than its place a button is drawn, on each side. It takes taps over the whole place, so no
/// tap falls between two buttons.
const INSET: egui::Vec2 = egui::vec2(2.0, 4.0);
/// Between a button's drawn edge and its text.
const PADDING: f32 = 8.0;
/// How long the More keys row takes to slide up out of the toolbar, or back down into it, in seconds.
const MORE_SLIDE_TIME: f32 = 0.2;

/// How far open the More keys row is, from 0 (hidden behind the extra-keys row) to 1 (wholly shown), eased:
/// quick at first and settling at the end, both ways. Changes over [`MORE_SLIDE_TIME`] after ⋯ is tapped; the
/// first frame shows it as it is.
fn more_opened(ctx: &egui::Context, shown: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(
        egui::Id::unique("lumen-more-keys-opened"),
        shown,
        MORE_SLIDE_TIME,
        egui::emath::easing::cubic_out,
    )
}

/// How far below its open place the More keys row is drawn when it is `opened` that far: a whole row (hidden
/// behind the extra-keys row) when closed, none when open.
fn more_offset(opened: f32) -> f32 {
    (1.0 - opened.clamp(0.0, 1.0)) * ROW_HEIGHT
}

/// Draws the toolbar on top of a soft keyboard `height` points high now, or docked at the bottom of the safe
/// area once the soft keyboard is hidden and gone: the button tapped in this frame, if any, and the drawn rect
/// (in points), for the shell to keep touches that start on it from the Host. A More key whose action the Host
/// refuses is grey and takes no tap.
pub fn show(
    ctx: &egui::Context,
    keys: &MobileKeys,
    bindings: &Bindings,
    combos: &[HostCombo],
    height: f32,
    refused: &Refused,
) -> (Option<Tap>, egui::Rect) {
    let (tap, _, rect) = show_buttons(ctx, keys, bindings, combos, height, refused);
    (tap, rect)
}

/// The toolbar's rows, and where each button went (scrolled out of sight ones too).
fn show_buttons(
    ctx: &egui::Context,
    keys: &MobileKeys,
    bindings: &Bindings,
    combos: &[HostCombo],
    height: f32,
    refused: &Refused,
) -> (Option<Tap>, Vec<(Tap, egui::Rect)>, egui::Rect) {
    // The rows' background goes from edge to edge; their buttons stay clear of a cutout.
    let screen = ctx.viewport_rect();
    let safe = ctx.content_rect();
    let bottom = toolbar_bottom(screen.bottom(), safe.bottom(), height);
    let opened = more_opened(ctx, keys.more_shown());
    let toolbar = egui::Rect::from_min_max(
        egui::pos2(
            screen.left(),
            bottom - (2.0 * ROW_HEIGHT - more_offset(opened)),
        ),
        egui::pos2(screen.right(), bottom),
    );
    let mut buttons = Buttons {
        refused: *refused,
        combos,
        ..Default::default()
    };
    egui::Area::new(egui::Id::unique("lumen-extra-keys"))
        .fixed_pos(toolbar.min)
        .constrain(false)
        .fade_in(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ios5::install_font(ui.ctx());
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_clip_rect(toolbar);
            ui.allocate_rect(toolbar, egui::Sense::hover());
            let row = egui::Rect::from_min_max(
                egui::pos2(safe.left(), bottom - ROW_HEIGHT),
                egui::pos2(safe.right(), bottom),
            );
            // Each row is a bar of iOS 5's keyboard ground, whatever the phone's theme.
            let bar = egui::Rect::from_x_y_ranges(toolbar.x_range(), row.y_range());
            ios5::paint_keyboard_ground(ui.painter(), bar);
            let (scrolled, hide) =
                row.split_left_right_at_x((row.right() - ROW_HEIGHT).max(row.left()));
            scroll_row(ui, "row", scrolled, |ui| {
                for key in ExtraKey::ROW {
                    buttons.add(ui, Tap::Key(key), keys.is_latched(key));
                }
                buttons.add(ui, Tap::More, keys.more_shown());
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(hide), |ui| {
                buttons.add(ui, Tap::Toggle, false);
            });
            if opened > 0.0 {
                // It slides up from behind the extra-keys row and fades in; on its way back down it takes no
                // taps.
                let place = row.translate(egui::vec2(0.0, more_offset(opened) - ROW_HEIGHT));
                let above = egui::Rect::from_x_y_ranges(
                    toolbar.x_range(),
                    egui::Rangef::new(toolbar.top(), row.top()),
                );
                ui.scope(|ui| {
                    ui.multiply_opacity(opened);
                    ui.set_clip_rect(above);
                    let bar = egui::Rect::from_x_y_ranges(toolbar.x_range(), place.y_range());
                    ios5::paint_keyboard_ground(ui.painter(), bar);
                    buttons.inert = !keys.more_shown();
                    scroll_row(ui, "more", place, |ui| {
                        // First: the person made them to have them at hand.
                        for i in 0..combos.len() {
                            buttons.add(ui, Tap::HostCombo(i), false);
                        }
                        for key in more_keys(bindings) {
                            buttons.add(ui, Tap::MoreKey(key), false);
                        }
                    });
                    buttons.inert = false;
                });
            }
        });
    (buttons.tap, buttons.drawn, toolbar)
}

/// One line of buttons in `rect` that a finger scrolls sideways, and that glides on after a flick.
fn scroll_row(ui: &mut egui::Ui, name: &str, rect: egui::Rect, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::ScrollArea::horizontal()
            .id_salt(name)
            .auto_shrink(false)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .scroll_source(egui::scroll_area::ScrollSource::ALL)
            .show(ui, |ui| ui.horizontal(add));
    });
}

/// The buttons drawn so far in this frame, and the one tapped.
#[derive(Default)]
struct Buttons<'a> {
    refused: Refused,
    combos: &'a [HostCombo],
    tap: Option<Tap>,
    /// The buttons added now take no tap: the More keys row on its way down.
    inert: bool,
    drawn: Vec<(Tap, egui::Rect)>,
}

impl Buttons<'_> {
    fn add(&mut self, ui: &mut egui::Ui, which: Tap, selected: bool) {
        let label = match which {
            Tap::Key(key) if !is_arrow(key) => key.label().to_string(),
            Tap::MoreKey(key) => key.label(),
            Tap::HostCombo(i) => self.combos[i].title(),
            _ => String::new(),
        };
        let text = ui.painter().layout_no_wrap(
            label,
            ios5::font(ui.ctx(), 16.0, true),
            egui::Color32::PLACEHOLDER,
        );
        let width = (text.size().x + 2.0 * (PADDING + INSET.x)).max(ROW_HEIGHT);
        let sense = if self.inert {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), sense);
        let off = matches!(which, Tap::MoreKey(MoreKey::Combo(a)) if self.refused.refuses(a));
        let blue = !off && (selected || response.is_pointer_button_down_on());
        let painter = ui.painter();
        let (mut colour, emboss) = ios5::paint_key(painter, rect.shrink2(INSET), blue);
        if off {
            colour = ios5::OFF_TEXT;
        }
        // A drawn symbol gets the emboss text has.
        let below = rect.translate(egui::vec2(0.0, emboss.0));
        for (rect, colour) in [(below, emboss.1), (rect, colour)] {
            match which {
                Tap::Toggle => paint_keyboard(painter, rect, colour),
                Tap::Key(key) if is_arrow(key) => paint_arrow(painter, rect, key, colour),
                Tap::More => paint_dots(painter, rect, colour),
                _ => {}
            }
        }
        ios5::embossed(painter, rect.center(), text, colour, emboss);
        if response.clicked() && !off {
            self.tap = Some(which);
        }
        self.drawn.push((which, rect));
    }
}

fn is_arrow(key: ExtraKey) -> bool {
    matches!(
        key,
        ExtraKey::Left | ExtraKey::Up | ExtraKey::Down | ExtraKey::Right
    )
}

/// A filled triangle pointing the arrow key's way.
fn paint_arrow(painter: &egui::Painter, rect: egui::Rect, key: ExtraKey, colour: egui::Color32) {
    let c = rect.center();
    let r = 7.0;
    let (tip, a, b) = match key {
        ExtraKey::Left => (egui::vec2(-r, 0.0), egui::vec2(r, -r), egui::vec2(r, r)),
        ExtraKey::Right => (egui::vec2(r, 0.0), egui::vec2(-r, r), egui::vec2(-r, -r)),
        ExtraKey::Up => (egui::vec2(0.0, -r), egui::vec2(r, r), egui::vec2(-r, r)),
        _ => (egui::vec2(0.0, r), egui::vec2(-r, -r), egui::vec2(r, -r)),
    };
    painter.add(egui::Shape::convex_polygon(
        vec![c + tip, c + a, c + b],
        colour,
        egui::Stroke::NONE,
    ));
}

/// Three dots in a row: the ⋯ button.
fn paint_dots(painter: &egui::Painter, rect: egui::Rect, colour: egui::Color32) {
    for dx in [-7.0, 0.0, 7.0] {
        painter.circle_filled(rect.center() + egui::vec2(dx, 0.0), 2.2, colour);
    }
}

/// A small keyboard: an outlined body, two rows of keys and a space bar.
pub(super) fn paint_keyboard(painter: &egui::Painter, rect: egui::Rect, colour: egui::Color32) {
    let body = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 15.0));
    painter.rect_stroke(
        body,
        2.0,
        egui::Stroke::new(1.5, colour),
        egui::StrokeKind::Inside,
    );
    let key = egui::vec2(2.5, 2.5);
    for row in 0..2 {
        for col in 0..5 {
            let at = body.left_top() + egui::vec2(2.75 + col as f32 * 4.0, 3.5 + row as f32 * 3.5);
            painter.rect_filled(egui::Rect::from_min_size(at, key), 0.0, colour);
        }
    }
    let space = egui::Rect::from_min_size(
        body.left_top() + egui::vec2(7.0, 10.5),
        egui::vec2(10.0, 2.0),
    );
    painter.rect_filled(space, 0.0, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::HostKeyboard;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    /// Soft keyboard heights: none (a hardware keyboard), and a phone's without and with its suggestions.
    const HEIGHTS: [f32; 3] = [0.0, 291.0, 336.0];

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        }
    }

    /// One frame of the toolbar with the soft keyboard `height` high and these events: its tap, its buttons and
    /// what it drew.
    fn frame(
        ctx: &egui::Context,
        keys: &MobileKeys,
        height: f32,
        events: Vec<egui::Event>,
    ) -> (Option<Tap>, Vec<(Tap, egui::Rect)>, egui::Rect) {
        frame_in(ctx, keys, height, input(events))
    }

    fn frame_in(
        ctx: &egui::Context,
        keys: &MobileKeys,
        height: f32,
        input: egui::RawInput,
    ) -> (Option<Tap>, Vec<(Tap, egui::Rect)>, egui::Rect) {
        let mut got = (None, Vec::new(), egui::Rect::NOTHING);
        let bindings = Bindings::default();
        let mut out = ctx.run_ui(input, |ui| {
            got = show_buttons(ui.ctx(), keys, &bindings, &[], height, &Refused::default());
        });
        // No renderer takes the font texture here.
        out.textures_delta.clear();
        got
    }

    /// The buttons and the toolbar once laid out (egui sizes an area in its first frame).
    fn laid_out(
        ctx: &egui::Context,
        keys: &MobileKeys,
        height: f32,
    ) -> (Vec<(Tap, egui::Rect)>, egui::Rect) {
        frame(ctx, keys, height, vec![]);
        let (_, buttons, toolbar) = frame(ctx, keys, height, vec![]);
        (buttons, toolbar)
    }

    fn rect_of(buttons: &[(Tap, egui::Rect)], which: Tap) -> egui::Rect {
        buttons
            .iter()
            .find(|b| b.0 == which)
            .unwrap_or_else(|| panic!("no {which:?}"))
            .1
    }

    /// The buttons of the extra-keys row, without the More keys row.
    fn row_of(buttons: &[(Tap, egui::Rect)]) -> Vec<(Tap, egui::Rect)> {
        buttons
            .iter()
            .copied()
            .filter(|b| !matches!(b.0, Tap::MoreKey(_)))
            .collect()
    }

    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// A finger tap at `pos`: move there, press, release, each in a frame of its own.
    fn tap_at(ctx: &egui::Context, keys: &MobileKeys, height: f32, pos: egui::Pos2) -> Option<Tap> {
        let mut tap = None;
        for events in [
            vec![egui::Event::PointerMoved(pos)],
            vec![press(pos, true)],
            vec![press(pos, false)],
            vec![egui::Event::PointerGone],
        ] {
            tap = tap.or(frame(ctx, keys, height, events).0);
        }
        tap
    }

    /// A finger drag from `from` by `dx` in ten steps, then let go: any tap it made. The finger rests before it
    /// lets go unless `flick`.
    fn drag(
        ctx: &egui::Context,
        keys: &MobileKeys,
        height: f32,
        from: egui::Pos2,
        dx: f32,
        flick: bool,
    ) -> Option<Tap> {
        let mut steps = vec![
            vec![egui::Event::PointerMoved(from)],
            vec![press(from, true)],
        ];
        let mut at = from;
        for _ in 0..10 {
            at.x += dx / 10.0;
            steps.push(vec![egui::Event::PointerMoved(at)]);
        }
        if !flick {
            steps.extend(vec![vec![]; 20]);
        }
        steps.push(vec![press(at, false)]);
        steps.push(vec![egui::Event::PointerGone]);
        let mut tap = None;
        for events in steps {
            tap = tap.or(frame(ctx, keys, height, events).0);
        }
        tap
    }

    #[test]
    fn the_row_is_one_line_that_ends_at_the_keyboards_top() {
        for height in HEIGHTS {
            let ctx = egui::Context::default();
            let mut keys = MobileKeys::new();
            keys.toggle_soft_keyboard();
            let (buttons, toolbar) = laid_out(&ctx, &keys, height);
            let mut want: Vec<Tap> = ExtraKey::ROW.iter().map(|&k| Tap::Key(k)).collect();
            want.push(Tap::More);
            want.push(Tap::Toggle);
            assert_eq!(buttons.iter().map(|b| b.0).collect::<Vec<_>>(), want);
            assert_eq!(
                toolbar,
                egui::Rect::from_min_max(
                    egui::pos2(0.0, SCREEN.y - height - 44.0),
                    egui::pos2(SCREEN.x, SCREEN.y - height)
                ),
                "one full-width row on a keyboard {height} high"
            );
            for (which, rect) in &buttons {
                assert_eq!(
                    rect.y_range(),
                    toolbar.y_range(),
                    "{which:?} is not on the row's line with a keyboard {height} high"
                );
                assert!(rect.width() >= 44.0, "{which:?} is small");
            }
            let hide = rect_of(&buttons, Tap::Toggle);
            assert_eq!(hide.right(), SCREEN.x, "hide is at the right end");
        }
    }

    #[test]
    fn a_sideways_drag_scrolls_the_row_and_taps_nothing() {
        for height in HEIGHTS {
            let ctx = egui::Context::default();
            let mut keys = MobileKeys::new();
            keys.toggle_soft_keyboard();
            let (before, _) = laid_out(&ctx, &keys, height);
            let hide = rect_of(&before, Tap::Toggle);
            let more = rect_of(&before, Tap::More);
            assert!(
                more.right() > hide.left(),
                "the row is wider than the phone"
            );

            // From a key in the middle, far to the left.
            let from = rect_of(&before, Tap::Key(ExtraKey::Alt)).center();
            assert_eq!(drag(&ctx, &keys, height, from, -300.0, false), None);
            let (after, _) = laid_out(&ctx, &keys, height);
            assert_eq!(
                rect_of(&after, Tap::Toggle),
                hide,
                "hide stays where it was"
            );
            let more = rect_of(&after, Tap::More);
            assert!(
                more.right() <= hide.left() + 0.5,
                "the last key is clear of the hide button: {more:?}"
            );
            assert_eq!(
                tap_at(&ctx, &keys, height, more.center()),
                Some(Tap::More),
                "the last key can be tapped"
            );
            // And back.
            assert_eq!(drag(&ctx, &keys, height, more.center(), 300.0, false), None);
            let (back, _) = laid_out(&ctx, &keys, height);
            let esc = rect_of(&back, Tap::Key(ExtraKey::Esc));
            assert!(esc.left() >= 0.0, "the first key is back: {esc:?}");
        }
    }

    #[test]
    fn the_more_keys_row_is_a_row_lower_when_closed_and_in_place_when_open() {
        assert_eq!(more_offset(0.0), ROW_HEIGHT);
        assert_eq!(more_offset(0.5), ROW_HEIGHT / 2.0);
        assert_eq!(more_offset(1.0), 0.0);
        assert_eq!(more_offset(1.5), 0.0);
        assert_eq!(more_offset(-0.5), ROW_HEIGHT);
    }

    /// The More keys row's top, and the toolbar's height, in `frames` frames 1/60 s apart, from frame `from` on.
    fn slide(
        ctx: &egui::Context,
        keys: &MobileKeys,
        from: usize,
        frames: usize,
    ) -> Vec<(Option<f32>, f32)> {
        (0..frames)
            .map(|i| {
                let raw = egui::RawInput {
                    time: Some((from + i) as f64 / 60.0),
                    ..input(vec![])
                };
                let (_, buttons, toolbar) = frame_in(ctx, keys, 336.0, raw);
                let more = buttons
                    .iter()
                    .find(|b| matches!(b.0, Tap::MoreKey(_)))
                    .map(|b| b.1.top());
                (more, toolbar.height())
            })
            .collect()
    }

    #[test]
    fn the_more_keys_row_slides_up_eased_and_back_down() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        let bottom = SCREEN.y - 336.0;
        let open_top = bottom - 2.0 * ROW_HEIGHT;
        // Closed: one row, and no More keys.
        let closed = slide(&ctx, &keys, 0, 2);
        assert_eq!(closed, vec![(None, ROW_HEIGHT); 2]);

        // ⋯: 1/60 s later it has come part of the way up, and it is wholly up by 0.2 s and stays.
        assert!(keys.toggle_more());
        let opening = slide(&ctx, &keys, 2, 20);
        let heights: Vec<f32> = opening.iter().map(|f| f.1).collect();
        assert!(
            heights[0] > ROW_HEIGHT && heights[0] < 2.0 * ROW_HEIGHT,
            "{heights:?}"
        );
        assert!(
            heights.windows(2).all(|w| w[1] >= w[0]),
            "only up: {heights:?}"
        );
        // Eased: quick at first, so most of the way is done in the first half of the time.
        let half = heights[6] - ROW_HEIGHT;
        assert!(half > 0.75 * ROW_HEIGHT, "{half} of {ROW_HEIGHT} at 0.1 s");
        let at = |s: f64| (s * 60.0).round() as usize;
        assert!(heights[at(0.1)] < 2.0 * ROW_HEIGHT, "not yet up at 0.1 s");
        for (more, height) in &opening[at(0.2) + 1..] {
            assert_eq!(*height, 2.0 * ROW_HEIGHT);
            assert_eq!(*more, Some(open_top));
        }
        // The row rides up with the toolbar's top (to the nearest pixel), from behind the extra-keys row.
        for (more, height) in &opening {
            let top = more.expect("the More keys are drawn");
            assert!(
                (top - (bottom - height)).abs() <= 0.5,
                "{top} under a toolbar {height} high"
            );
        }

        // ⋯ again: back down the same way, then gone.
        assert!(!keys.toggle_more());
        let closing = slide(&ctx, &keys, 22, 20);
        let down: Vec<f32> = closing.iter().map(|f| f.1).collect();
        assert!(
            down[0] < 2.0 * ROW_HEIGHT && down[0] > ROW_HEIGHT,
            "{down:?}"
        );
        assert!(down.windows(2).all(|w| w[1] <= w[0]), "only down: {down:?}");
        assert!(down[6] - ROW_HEIGHT < 0.25 * ROW_HEIGHT, "{down:?}");
        for frame in &closing[at(0.2) + 1..] {
            assert_eq!(*frame, (None, ROW_HEIGHT));
        }
    }

    #[test]
    fn the_more_keys_row_takes_no_tap_on_its_way_down() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        keys.toggle_more();
        let first = Tap::MoreKey(more_keys(&Bindings::default())[0]);
        let (shown, _) = laid_out(&ctx, &keys, 336.0);
        let open = rect_of(&shown, first).center();
        assert_eq!(tap_at(&ctx, &keys, 336.0, open), Some(first));
        keys.toggle_more();
        // Where it is a frame into its way down: each frame of the tap takes it a few points lower.
        let (closing, _) = laid_out(&ctx, &keys, 336.0);
        let at = rect_of(&closing, first).center();
        assert!(
            at.y < SCREEN.y - 336.0 - ROW_HEIGHT,
            "still above the row: {at:?}"
        );
        assert_eq!(tap_at(&ctx, &keys, 336.0, at), None);
    }

    #[test]
    fn a_flick_keeps_the_more_keys_row_scrolling_after_the_finger_lets_go() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        keys.toggle_more();
        let first = Tap::MoreKey(more_keys(&Bindings::default())[0]);
        let left = |b: &[(Tap, egui::Rect)]| rect_of(b, first).left();
        let (before, _) = laid_out(&ctx, &keys, 336.0);
        let from = rect_of(&before, first).center();
        assert_eq!(drag(&ctx, &keys, 336.0, from, -40.0, true), None);
        let released = left(&frame(&ctx, &keys, 336.0, vec![]).1);
        for _ in 0..10 {
            frame(&ctx, &keys, 336.0, vec![]);
        }
        let later = left(&frame(&ctx, &keys, 336.0, vec![]).1);
        assert!(later < released - 1.0, "{later} after {released}");
    }

    #[test]
    fn a_flick_keeps_scrolling_after_the_finger_lets_go() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        let left = |b: &[(Tap, egui::Rect)]| rect_of(b, Tap::Key(ExtraKey::Esc)).left();
        let (before, _) = laid_out(&ctx, &keys, 336.0);
        let from = rect_of(&before, Tap::Key(ExtraKey::Ctrl)).center();
        assert_eq!(drag(&ctx, &keys, 336.0, from, -40.0, true), None);
        let released = left(&frame(&ctx, &keys, 336.0, vec![]).1);
        for _ in 0..10 {
            frame(&ctx, &keys, 336.0, vec![]);
        }
        let later = left(&frame(&ctx, &keys, 336.0, vec![]).1);
        assert!(later < released - 1.0, "{later} after {released}");
    }

    #[test]
    fn toggle_shows_the_row_and_its_buttons_tap() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        // Hidden: the whole row, docked at the bottom, and its keyboard button opens the keyboard.
        let (docked, _) = laid_out(&ctx, &keys, 0.0);
        assert!(
            docked.len() > 2,
            "the whole row while the keyboard is hidden"
        );
        let open = rect_of(&docked, Tap::Toggle);
        assert_eq!(open.bottom(), SCREEN.y, "{open:?}");
        assert_eq!(tap_at(&ctx, &keys, 0.0, open.center()), Some(Tap::Toggle));
        let esc = rect_of(&docked, Tap::Key(ExtraKey::Esc));
        assert_eq!(
            tap_at(&ctx, &keys, 0.0, esc.center()),
            Some(Tap::Key(ExtraKey::Esc))
        );

        keys.toggle_soft_keyboard();
        let (shown, _) = laid_out(&ctx, &keys, 336.0);
        let hide = rect_of(&shown, Tap::Toggle);
        for (which, rect) in &shown {
            // Those still under the hide button are reached by scrolling.
            if *which == Tap::Toggle || rect.center().x < hide.left() {
                assert_eq!(tap_at(&ctx, &keys, 336.0, rect.center()), Some(*which));
            }
        }
        // A latched modifier stays tappable (to unlatch it).
        keys.press(ExtraKey::Ctrl, &mut kb);
        let (shown, _) = laid_out(&ctx, &keys, 336.0);
        let ctrl = rect_of(&shown, Tap::Key(ExtraKey::Ctrl));
        assert_eq!(
            tap_at(&ctx, &keys, 336.0, ctrl.center()),
            Some(Tap::Key(ExtraKey::Ctrl))
        );
        // A tap anywhere else is not the toolbar's.
        assert_eq!(tap_at(&ctx, &keys, 336.0, egui::pos2(100.0, 300.0)), None);
    }

    #[test]
    fn more_opens_a_second_row_above_that_scrolls_on_its_own() {
        for height in HEIGHTS {
            let ctx = egui::Context::default();
            let mut keys = MobileKeys::new();
            keys.toggle_soft_keyboard();
            assert!(keys.toggle_more());
            let (shown, toolbar) = laid_out(&ctx, &keys, height);
            let want: Vec<Tap> = more_keys(&Bindings::default())
                .into_iter()
                .map(Tap::MoreKey)
                .collect();
            let more: Vec<(Tap, egui::Rect)> = shown
                .iter()
                .copied()
                .filter(|b| matches!(b.0, Tap::MoreKey(_)))
                .collect();
            assert_eq!(more.iter().map(|b| b.0).collect::<Vec<_>>(), want);
            let bottom = SCREEN.y - height;
            assert_eq!(toolbar.y_range(), egui::Rangef::new(bottom - 88.0, bottom));
            for (which, rect) in &more {
                assert_eq!(
                    rect.y_range(),
                    egui::Rangef::new(bottom - 88.0, bottom - 44.0),
                    "{which:?} is on the second row"
                );
            }
            // To its end, a few drags on; the row under it stays.
            let row = row_of(&shown);
            let y = bottom - 66.0;
            let mut seen = Vec::new();
            for _ in 0..16 {
                // Every button is wholly on the screen at some point on the way.
                let (at, _) = laid_out(&ctx, &keys, height);
                let whole = |r: egui::Rect| r.left() >= -0.5 && r.right() <= SCREEN.x + 0.5;
                seen.extend(at.iter().filter(|b| whole(b.1)).map(|b| b.0));
                let from = egui::pos2(370.0, y);
                assert_eq!(drag(&ctx, &keys, height, from, -175.0, false), None);
            }
            for (which, _) in &more {
                assert!(seen.contains(which), "{which:?} never fits the screen");
            }
            let (end, _) = laid_out(&ctx, &keys, height);
            assert_eq!(row_of(&end), row, "the row under it did not move");
            let f12 = rect_of(&end, Tap::MoreKey(MoreKey::F(12)));
            assert!(f12.right() <= SCREEN.x + 0.5, "{f12:?}");
            assert_eq!(
                tap_at(&ctx, &keys, height, f12.center()),
                Some(Tap::MoreKey(MoreKey::F(12)))
            );
        }
    }

    #[test]
    fn host_key_combos_come_first_in_the_more_keys() {
        let combo = |name: &str, key| HostCombo {
            name: name.to_string(),
            modifiers: [lumen_input::Modifier::Super].into(),
            key: Some(key),
        };
        let combos = [
            combo("Show desktop", lumen_input::Key::D),
            combo("", lumen_input::Key::E),
        ];
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        keys.toggle_more();
        let ctx = egui::Context::default();
        let draw = |events| {
            let mut got = (None, Vec::new(), egui::Rect::NOTHING);
            let bindings = Bindings::default();
            let refused = Refused::default();
            let mut out = ctx.run_ui(input(events), |ui| {
                got = show_buttons(ui.ctx(), &keys, &bindings, &combos, 336.0, &refused);
            });
            let texts = crate::shell::phone_shots::painted(&out);
            out.textures_delta.clear();
            (got.0, got.1, texts)
        };
        draw(vec![]);
        let (_, buttons, texts) = draw(vec![]);
        for title in ["Show desktop", "Super+E"] {
            assert!(texts.iter().any(|(t, _)| t == title), "{title}");
        }
        let more = buttons
            .iter()
            .filter(|b| matches!(b.0, Tap::HostCombo(_) | Tap::MoreKey(_)));
        let first: Vec<Tap> = more.map(|b| b.0).take(2).collect();
        assert_eq!(first, [Tap::HostCombo(0), Tap::HostCombo(1)]);
        let at = rect_of(&buttons, Tap::HostCombo(1)).center();
        draw(vec![egui::Event::PointerMoved(at)]);
        draw(vec![press(at, true)]);
        assert_eq!(draw(vec![press(at, false)]).0, Some(Tap::HostCombo(1)));
    }

    #[test]
    fn a_refused_more_key_takes_no_tap() {
        let paste = Tap::MoreKey(MoreKey::Combo(lumen_input::Action::PasteAsTyping));
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        keys.toggle_more();
        for keyboard in [false, true] {
            let refused = Refused {
                keyboard,
                ..Default::default()
            };
            let ctx = egui::Context::default();
            let draw = |events| {
                let mut got = (None, Vec::new(), egui::Rect::NOTHING);
                let mut out = ctx.run_ui(input(events), |ui| {
                    got = show_buttons(ui.ctx(), &keys, &Bindings::default(), &[], 336.0, &refused);
                });
                out.textures_delta.clear();
                got
            };
            draw(vec![]);
            // Its left end: the rest is scrolled off the screen.
            let at = rect_of(&draw(vec![]).1, paste).left_center() + egui::vec2(20.0, 0.0);
            let mut tap = None;
            for events in [
                vec![egui::Event::PointerMoved(at)],
                vec![press(at, true)],
                vec![press(at, false)],
            ] {
                tap = tap.or(draw(events).0);
            }
            assert_eq!(tap, (!keyboard).then_some(paste));
        }
    }

    #[test]
    fn the_row_stays_clear_of_the_safe_area_and_rides_the_keyboard_down() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        // A phone on its side: the cutout on the left and right, the home indicator at the bottom.
        let size = egui::vec2(844.0, 390.0);
        let sideways = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            safe_area_insets: Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
                left: 59.0,
                right: 59.0,
                top: 0.0,
                bottom: 21.0,
            })),
            ..Default::default()
        };
        for (height, bottom) in [(0.0, 369.0), (12.0, 369.0), (209.0, 181.0)] {
            frame_in(&ctx, &keys, height, sideways());
            let (_, buttons, toolbar) = frame_in(&ctx, &keys, height, sideways());
            assert_eq!(toolbar.bottom(), bottom, "a keyboard {height} high");
            assert_eq!(toolbar.x_range(), egui::Rangef::new(0.0, size.x));
            for (which, rect) in &buttons {
                assert!(
                    rect.left() >= 59.0 && rect.right() <= size.x - 59.0,
                    "{which:?} is under the cutout: {rect:?}"
                );
            }
        }
        // Hidden, but still sliding down: the row rides on it, and stays docked at the bottom once it is gone.
        keys.toggle_soft_keyboard();
        let (row, toolbar) = laid_out(&ctx, &keys, 120.0);
        assert!(row.len() > 1);
        assert_eq!(toolbar.bottom(), SCREEN.y - 120.0);
        frame_in(&ctx, &keys, 0.0, sideways());
        let (_, row, toolbar) = frame_in(&ctx, &keys, 0.0, sideways());
        assert!(row.len() > 1);
        assert_eq!(toolbar.bottom(), size.y - 21.0, "above the home indicator");
    }

    /// An upright iPhone: the notch at the top, the home indicator 34 points high at the bottom.
    fn upright() -> egui::RawInput {
        egui::RawInput {
            safe_area_insets: Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
                left: 0.0,
                right: 0.0,
                top: 59.0,
                bottom: 34.0,
            })),
            ..input(vec![])
        }
    }

    #[test]
    fn with_the_keyboard_hidden_the_row_is_docked_above_the_home_indicator() {
        let ctx = egui::Context::default();
        let keys = MobileKeys::new();
        assert!(!keys.soft_keyboard_shown());
        frame_in(&ctx, &keys, 0.0, upright());
        let (_, buttons, toolbar) = frame_in(&ctx, &keys, 0.0, upright());
        let mut want: Vec<Tap> = ExtraKey::ROW.iter().map(|&k| Tap::Key(k)).collect();
        want.push(Tap::More);
        want.push(Tap::Toggle);
        assert_eq!(buttons.iter().map(|b| b.0).collect::<Vec<_>>(), want);
        assert_eq!(
            toolbar,
            egui::Rect::from_min_max(
                egui::pos2(0.0, SCREEN.y - 34.0 - 44.0),
                egui::pos2(SCREEN.x, SCREEN.y - 34.0)
            ),
            "one full-width row on the bottom of the safe area"
        );
        for (which, rect) in &buttons {
            assert_eq!(
                rect.y_range(),
                toolbar.y_range(),
                "{which:?} is off the row"
            );
        }
        // ⋯ opens the More keys row above it, docked too.
        let mut keys = keys;
        keys.toggle_more();
        // Once it has slid up.
        for _ in 0..20 {
            frame_in(&ctx, &keys, 0.0, upright());
        }
        let (_, _, toolbar) = frame_in(&ctx, &keys, 0.0, upright());
        assert_eq!(toolbar.bottom(), SCREEN.y - 34.0);
        assert_eq!(toolbar.height(), 2.0 * 44.0);
    }

    #[test]
    fn with_the_keyboard_shown_the_row_moves_up_onto_it() {
        let ctx = egui::Context::default();
        let mut keys = MobileKeys::new();
        keys.toggle_soft_keyboard();
        // The keyboard covers the home indicator: the row sits on the keyboard's top, through its slide up.
        for height in [20.0, 120.0, 336.0] {
            frame_in(&ctx, &keys, height, upright());
            let (_, buttons, toolbar) = frame_in(&ctx, &keys, height, upright());
            let bottom = (SCREEN.y - height).min(SCREEN.y - 34.0);
            assert_eq!(toolbar.bottom(), bottom, "a keyboard {height} high");
            assert_eq!(toolbar.height(), 44.0);
            assert!(buttons.iter().all(|(_, r)| r.bottom() == bottom));
        }
    }

    /// Pictures of the toolbar for a person to look at: hidden (docked at the bottom), shown, shown with Ctrl latched,
    /// and with the More keys row open (with frames of its slide up and back down), on a phone at 3x, upright and
    /// sideways. A grey block stands in for the
    /// soft keyboard. Needs a GPU adapter, so it is left out of the test gate; run it with
    /// `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib extra_keys_pictures -- --ignored`.
    #[test]
    #[ignore = "needs a GPU adapter; writes PNG pictures to LUMEN_SHOT_DIR"]
    fn extra_keys_pictures() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("LUMEN_SHOT_DIR").expect("set LUMEN_SHOT_DIR"),
        );
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("a wgpu device");
        // Non-sRGB, as the app's surface (shell/gpu.rs).
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
        let ppp = 3.0;
        // Each with the safe area and the soft keyboard height of an iPhone held that way.
        let margins = |left, top, bottom| egui::epaint::MarginF32 {
            left,
            right: left,
            top,
            bottom,
        };
        let held = [
            ("upright", SCREEN, margins(0.0, 59.0, 34.0), 336.0),
            (
                "sideways",
                egui::vec2(SCREEN.y, SCREEN.x),
                margins(59.0, 0.0, 21.0),
                209.0,
            ),
        ];
        for (way, points, insets, keyboard) in held {
            let (w, h) = ((points.x * ppp) as u32, (points.y * ppp) as u32);

            let mut keys = MobileKeys::new();
            let mut kb = HostKeyboard::default();
            let bindings = Bindings::default();
            let ctx = egui::Context::default();
            let mut time = 0.0;
            // The More keys row's slide: one frame each, 40 ms apart, on the way up and on the way down.
            let names = [
                "hidden",
                "shown",
                "ctrl-latched",
                "more-opening-1",
                "more-opening-2",
                "more-opening-3",
                "more",
                "more-closing-1",
                "more-closing-2",
                "more-closing-3",
                "more-closed",
            ];
            for name in names {
                match name {
                    "shown" => {
                        keys.toggle_soft_keyboard();
                    }
                    "ctrl-latched" => {
                        keys.press(ExtraKey::Ctrl, &mut kb);
                    }
                    "more-opening-1" | "more-closing-1" => {
                        keys.toggle_more();
                    }
                    _ => {}
                }
                let sliding = name.contains("-opening-") || name.contains("-closing-");
                let (frames, step) = if sliding { (1, 0.04) } else { (10, 0.1) };
                let mut raw = || egui::RawInput {
                    // A second of frames, so the area's fade-in is over.
                    time: Some({
                        time += step;
                        time
                    }),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
                    safe_area_insets: Some(egui::SafeAreaInsets(insets)),
                    viewports: std::iter::once((
                        egui::ViewportId::ROOT,
                        egui::ViewportInfo {
                            native_pixels_per_point: Some(ppp),
                            ..Default::default()
                        },
                    ))
                    .collect(),
                    ..Default::default()
                };
                let mut out = egui::FullOutput::default();
                for _ in 0..frames {
                    let next = ctx.run_ui(raw(), |ui| {
                        let height = if keys.soft_keyboard_shown() {
                            keyboard
                        } else {
                            0.0
                        };
                        let screen = ui.ctx().viewport_rect();
                        let top = egui::pos2(0.0, screen.bottom() - height);
                        egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), screen)
                            .rect_filled(
                                egui::Rect::from_min_max(top, screen.max),
                                0.0,
                                egui::Color32::GRAY,
                            );
                        show(ui.ctx(), &keys, &bindings, &[], height, &Refused::default());
                    });
                    out.append(next);
                }
                for (id, deltas) in &out.textures_delta.set {
                    for delta in deltas {
                        renderer.update_texture(&device, &queue, *id, delta);
                    }
                }
                out.textures_delta.clear();
                let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
                let target = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("extra keys picture"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = target.create_view(&Default::default());
                let screen = egui_wgpu::ScreenDescriptor {
                    size_in_pixels: [w, h],
                    pixels_per_point: out.pixels_per_point,
                };
                let mut encoder = device.create_command_encoder(&Default::default());
                let extra = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
                {
                    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("egui"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                // A light desktop behind, as a Stream often shows.
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.75,
                                    g: 0.8,
                                    b: 0.85,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    let mut pass = pass.forget_lifetime();
                    renderer.render(&mut pass, &jobs, &screen);
                }
                let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("extra keys readback"),
                    size: u64::from(row * h),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    target.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row),
                            rows_per_image: None,
                        },
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                queue.submit(extra.into_iter().chain([encoder.finish()]));
                let slice = buffer.slice(..);
                slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let bytes = slice.get_mapped_range().expect("mapped readback");
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h {
                    let start = (y * row) as usize;
                    rgba.extend_from_slice(&bytes[start..start + (w * 4) as usize]);
                }
                let file = std::fs::File::create(dir.join(format!("extra-keys-{way}-{name}.png")))
                    .expect("create picture");
                let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
                png.set_color(png::ColorType::Rgba);
                png.set_depth(png::BitDepth::Eight);
                png.write_header()
                    .expect("png header")
                    .write_image_data(&rgba)
                    .expect("png data");
            }
        }
    }

    #[test]
    fn the_built_in_fonts_have_every_text_label() {
        let ctx = egui::Context::default();
        frame(&ctx, &MobileKeys::new(), 0.0, vec![]);
        ctx.fonts_mut(|f| {
            for key in ExtraKey::ROW.into_iter().filter(|&k| !is_arrow(k)) {
                assert!(
                    f.has_glyphs(&egui::FontId::proportional(16.0), key.label()),
                    "{key:?}"
                );
            }
            for key in more_keys(&Bindings::default()) {
                assert!(
                    f.has_glyphs(&egui::FontId::proportional(16.0), &key.label()),
                    "{key:?}"
                );
            }
        });
    }
}
