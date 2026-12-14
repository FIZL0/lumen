//! The keyboard handle on the phone Stream screen (option A of docs/ux.md): a round button with a keyboard on
//! it, resting on the right or left edge while the soft keyboard is hidden. A tap opens the soft keyboard; a
//! drag moves it along its edge or across to the other one ([`KeyboardHandle`] keeps where it is).

use crate::mobile_keys::KeyboardHandle;

/// What the person did with the handle in this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HandleTap {
    /// Tapped: open the soft keyboard.
    Open,
    /// Dragged or let go: the handle as it is now.
    Moved(KeyboardHandle),
}

/// Draws the handle: what was done with it in this frame, if anything, and its rect (in points), for the shell
/// to keep touches that start on it from the Host.
pub fn show(ctx: &egui::Context, handle: KeyboardHandle) -> (Option<HandleTap>, egui::Rect) {
    let screen = ctx.content_rect();
    let (x, y) = handle.position(screen.width(), screen.height());
    let at = screen.min + egui::vec2(x, y);
    let size = egui::Vec2::splat(KeyboardHandle::SIZE);
    let mut tap = None;
    let area = egui::Area::new(egui::Id::unique("lumen-keyboard-handle"))
        .fixed_pos(at)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.style_mut().visuals = egui::Visuals::dark();
            let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            let visuals = ui.style().interact(&response);
            let painter = ui.painter();
            painter.circle_filled(
                rect.center(),
                rect.width() / 2.0,
                egui::Color32::from_black_alpha(if response.dragged() { 210 } else { 170 }),
            );
            super::extra_keys::paint_keyboard(painter, rect, visuals.fg_stroke.color);
            let mut moved = handle;
            if response.dragged() {
                let d = response.drag_delta();
                if d != egui::Vec2::ZERO {
                    moved.drag(d.x, d.y, screen.width(), screen.height());
                }
            }
            if response.drag_stopped() {
                moved.drop(screen.width(), screen.height());
            }
            if response.clicked() {
                tap = Some(HandleTap::Open);
            } else if moved != handle {
                tap = Some(HandleTap::Moved(moved));
            }
        });
    (tap, area.response.rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobile_keys::HandleSide;

    /// An upright phone, in points.
    const SCREEN: egui::Vec2 = egui::vec2(390.0, 844.0);

    fn frame(
        ctx: &egui::Context,
        handle: KeyboardHandle,
        events: Vec<egui::Event>,
    ) -> (Option<HandleTap>, egui::Rect) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events,
            ..Default::default()
        };
        let mut got = (None, egui::Rect::NOTHING);
        let mut out = ctx.run_ui(raw, |ui| got = show(ui.ctx(), handle));
        out.textures_delta.clear();
        got
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn sits_on_the_right_edge_and_a_tap_opens_the_keyboard() {
        let ctx = egui::Context::default();
        let handle = KeyboardHandle::default();
        frame(&ctx, handle, vec![]);
        let (_, rect) = frame(&ctx, handle, vec![]);
        assert!(
            rect.right() <= SCREEN.x && rect.right() > SCREEN.x - 20.0,
            "{rect:?}"
        );
        assert!(rect.width() >= KeyboardHandle::SIZE, "{rect:?}");
        let mut tap = None;
        for events in [
            vec![egui::Event::PointerMoved(rect.center())],
            vec![button(rect.center(), true)],
            vec![button(rect.center(), false)],
            vec![egui::Event::PointerGone],
        ] {
            tap = tap.or(frame(&ctx, handle, events).0);
        }
        assert_eq!(tap, Some(HandleTap::Open));
    }

    #[test]
    fn a_drag_to_the_left_moves_it_to_the_left_edge() {
        let ctx = egui::Context::default();
        let mut handle = KeyboardHandle::default();
        frame(&ctx, handle, vec![]);
        let (_, rect) = frame(&ctx, handle, vec![]);
        let start = rect.center();
        let mut events = vec![
            vec![egui::Event::PointerMoved(start)],
            vec![button(start, true)],
        ];
        // Across the screen and up, in steps, then let go.
        let mut at = start;
        for _ in 0..10 {
            at += egui::vec2(-30.0, -20.0);
            events.push(vec![egui::Event::PointerMoved(at)]);
        }
        events.push(vec![button(at, false)]);
        events.push(vec![egui::Event::PointerGone]);
        let mut opened = false;
        for e in events {
            match frame(&ctx, handle, e).0 {
                Some(HandleTap::Moved(h)) => handle = h,
                Some(HandleTap::Open) => opened = true,
                None => {}
            }
        }
        assert!(!opened, "a drag is not a tap");
        assert!(!handle.is_dragged());
        assert_eq!(handle.side(), HandleSide::Left);
        let (x, y) = handle.position(SCREEN.x, SCREEN.y);
        assert_eq!(x, KeyboardHandle::MARGIN);
        let (_, y0) = KeyboardHandle::default().position(SCREEN.x, SCREEN.y);
        assert!(y < y0 - 100.0, "moved up: {y} from {y0}");
    }
}
