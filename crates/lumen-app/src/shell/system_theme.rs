//! Whether the device is in light or dark mode, which lumen's look follows.
//!
//! winit 0.30 answers this on a computer only: its `Window::theme` is always `None` on iOS and Android, and it sends no
//! `ThemeChanged` there, so lumen stayed dark on a phone in light mode (B70). Here the phones are asked themselves:
//!
//! * iOS: the interface style of the window's view. UIKit says when it changes ([`watch`]).
//! * Android: the night mode in the activity's configuration. winit turns a change of the configuration into a window
//!   event, which asks for a redraw.
//!
//! The shell asks at each frame it draws on a phone, as it does for the safe area.

use winit::window::{Theme, Window};

/// The light or dark mode of the device now; `None` when it does not say.
pub fn of(window: &Window) -> Option<Theme> {
    platform::of(window)
}

/// Calls `changed`, on the main thread, each time the device changes between light and dark while the window is open,
/// where no window event says so (iOS).
pub fn watch(window: &Window, changed: impl Fn() + 'static) {
    platform::watch(window, changed);
}

/// iOS's `UIUserInterfaceStyle`; 0 is unspecified.
#[cfg_attr(not(any(target_os = "ios", test)), allow(dead_code))]
fn from_interface_style(style: i64) -> Option<Theme> {
    match style {
        1 => Some(Theme::Light),
        2 => Some(Theme::Dark),
        _ => None,
    }
}

/// Android's `Configuration.uiMode`: the night mode is in the bits of `UI_MODE_NIGHT_MASK`, beside the device's type.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
fn from_ui_mode(ui_mode: i32) -> Option<Theme> {
    match ui_mode & 0x30 {
        0x10 => Some(Theme::Light),
        0x20 => Some(Theme::Dark),
        _ => None,
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSArray;
    use objc2_ui_kit::{UITraitCollection, UITraitEnvironment, UIView};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::{Theme, Window};

    fn view(window: &Window) -> Option<Retained<UIView>> {
        let RawWindowHandle::UiKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: winit's live view; the shell draws and opens windows on the main thread only.
        unsafe { Retained::retain(handle.ui_view.as_ptr().cast()) }
    }

    pub fn of(window: &Window) -> Option<Theme> {
        let traits = view(window)?.traitCollection();
        // SAFETY: read on the main thread, as `view` says.
        super::from_interface_style(unsafe { traits.userInterfaceStyle() }.0 as i64)
    }

    pub fn watch(window: &Window, changed: impl Fn() + 'static) {
        let Some(view) = view(window) else { return };
        let handler =
            RcBlock::new(move |_: NonNull<AnyObject>, _: *mut UITraitCollection| changed());
        // SAFETY: iOS 17, lumen's oldest. The trait is a class, as the array wants, and the block has the handler's
        // signature: the view and its traits before. UIKit copies the block, and drops it with the view.
        unsafe {
            let style: &AnyObject = class!(UITraitUserInterfaceStyle).as_ref();
            let traits = NSArray::from_slice(&[style]);
            let _: Option<Retained<AnyObject>> =
                msg_send![&*view, registerForTraitChanges: &*traits, withHandler: &*handler];
        }
    }
}

#[cfg(target_os = "android")]
mod platform {
    use winit::window::{Theme, Window};

    pub fn of(_window: &Window) -> Option<Theme> {
        super::from_ui_mode(crate::shell::game_activity::ui_mode()?)
    }

    pub fn watch(_window: &Window, _changed: impl Fn() + 'static) {}
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod platform {
    use winit::window::{Theme, Window};

    pub fn of(window: &Window) -> Option<Theme> {
        window.theme()
    }

    pub fn watch(_window: &Window, _changed: impl Fn() + 'static) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_phones_mode_becomes_light_or_dark() {
        assert_eq!(from_interface_style(1), Some(Theme::Light));
        assert_eq!(from_interface_style(2), Some(Theme::Dark));
        // A normal phone (type 1) by day and by night.
        assert_eq!(from_ui_mode(0x11), Some(Theme::Light));
        assert_eq!(from_ui_mode(0x21), Some(Theme::Dark));
    }

    #[test]
    fn a_phone_that_does_not_say_gives_none() {
        for style in [-1, 0, 3] {
            assert_eq!(from_interface_style(style), None, "{style}");
        }
        assert_eq!(from_ui_mode(0), None);
        assert_eq!(from_ui_mode(0x01), None);
    }
}
