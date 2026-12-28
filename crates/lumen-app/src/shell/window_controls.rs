//! The room an iPad's window controls take: the three dots iPadOS 26 draws over the top left corner of an app's
//! window. The plain safe area leaves them out, so they lay over the Settings button of a window smaller than the
//! screen.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_ui_kit::{UIDevice, UIEdgeInsets, UIUserInterfaceIdiom, UIView};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// UIViewLayoutRegionAdaptivityAxisVertical: make room above the content, not beside it.
const VERTICAL: usize = 2;

/// The safe area with the window controls outside it, as insets (`left`, `top`, `right`, `bottom`) in physical
/// pixels. None on an iPhone and before iPadOS 26, which have no such controls.
pub fn insets(window: &Window) -> Option<(i32, i32, i32, i32)> {
    let mtm = MainThreadMarker::new()?;
    if UIDevice::currentDevice(mtm).userInterfaceIdiom() != UIUserInterfaceIdiom::Pad {
        return None;
    }
    // By name: the class came with iPadOS 26, and lumen runs on older ones.
    let region_class = AnyClass::get(c"UIViewLayoutRegion")?;
    let Ok(RawWindowHandle::UiKit(handle)) = window.window_handle().map(|h| h.as_raw()) else {
        return None;
    };
    // SAFETY: winit's view, alive as long as its window, used on the main thread (`mtm`).
    let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };
    // SAFETY: the signatures of UIViewLayoutRegion.h and UIView.h (iOS 26), which came together.
    let insets: UIEdgeInsets = unsafe {
        let region: Retained<AnyObject> =
            msg_send![region_class, safeAreaLayoutRegionWithCornerAdaptation: VERTICAL];
        msg_send![view, edgeInsetsForLayoutRegion: &*region]
    };
    let px = |points: f64| (points * window.scale_factor()).round() as i32;
    Some((
        px(insets.left),
        px(insets.top),
        px(insets.right),
        px(insets.bottom),
    ))
}
