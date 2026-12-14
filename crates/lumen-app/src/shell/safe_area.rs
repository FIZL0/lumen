//! The safe area: the part of a phone's screen that the status bar, the Dynamic Island, a camera cutout and the
//! system bars leave free. The egui screens are laid out inside it.
//!
//! * iOS: egui-winit reads `UIWindow.safeAreaInsets` itself whenever the window resizes or comes to the front.
//! * Android: winit 0.30 hands over the activity's content rectangle, which this module turns into insets.
//! * Desktop: no insets.

use egui::SafeAreaInsets;
use egui::epaint::MarginF32;

/// Insets, in egui points, from the window size and the visible content rectangle (`left`, `top`, `right`,
/// `bottom`), both in physical pixels, at `scale` pixels per point. None when the rectangle is empty (not
/// known yet). Only Android reports a content rectangle; the tests use it everywhere.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn from_content_rect(
    window: (u32, u32),
    rect: (i32, i32, i32, i32),
    scale: f64,
) -> Option<SafeAreaInsets> {
    let (left, top, right, bottom) = rect;
    if right <= left || bottom <= top || scale <= 0.0 {
        return None;
    }
    let to_points = |px: i64| (px.max(0) as f64 / scale) as f32;
    Some(SafeAreaInsets(MarginF32 {
        left: to_points(i64::from(left)),
        top: to_points(i64::from(top)),
        right: to_points(i64::from(window.0) - i64::from(right)),
        bottom: to_points(i64::from(window.1) - i64::from(bottom)),
    }))
}

/// The insets this platform reports for the window, when egui-winit does not fill them in itself.
pub fn platform_insets(window: &winit::window::Window) -> Option<SafeAreaInsets> {
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::WindowExtAndroid;
        let size = window.inner_size();
        let r = window.content_rect();
        from_content_rect(
            (size.width, size.height),
            (r.left, r.top, r.right, r.bottom),
            window.scale_factor(),
        )
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = window;
        None
    }
}

/// Runs `add` in a child of `ui` that covers only the safe area.
pub fn inside<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let rect = ui.ctx().content_rect();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add)
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_rect_becomes_insets_in_points() {
        // A 1080x2400 phone at 2.75: a 132 px status bar and a 132 px navigation bar.
        let i = from_content_rect((1080, 2400), (0, 132, 1080, 2268), 2.75).unwrap();
        assert_eq!(i.0.top, 48.0);
        assert_eq!(i.0.bottom, 48.0);
        assert_eq!(i.0.left, 0.0);
        assert_eq!(i.0.right, 0.0);
    }

    #[test]
    fn cutout_on_the_side_in_landscape() {
        let i = from_content_rect((2400, 1080), (110, 0, 2400, 1080), 2.0).unwrap();
        assert_eq!(i.0.left, 55.0);
        assert_eq!(i.0.right, 0.0);
    }

    #[test]
    fn empty_rect_is_unknown() {
        assert!(from_content_rect((1080, 2400), (0, 0, 0, 0), 2.0).is_none());
        // A rectangle bigger than the window gives no negative insets.
        let i = from_content_rect((100, 100), (0, 0, 120, 120), 1.0).unwrap();
        assert_eq!(i.0.right, 0.0);
        assert_eq!(i.0.bottom, 0.0);
    }
}
