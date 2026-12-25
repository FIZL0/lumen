//! lumen's app icon on its window, and the app id a Linux desktop matches to `assets/linux/lumen.desktop`.
//!
//! The icon is the 256 px picture rendered from the rounded master (`assets/icon/lumen-256.png`), built into
//! the binary. Windows shows it on the title bar and the taskbar; X11 shows it where its window manager draws
//! window icons. Wayland ignores window icons: there the desktop finds the icon through the app id (`lumen`),
//! which names the desktop file. macOS takes the icon from the app bundle, and phones from the app package.

use winit::window::WindowAttributes;

/// The app icon, 256 by 256, as built into the binary.
#[cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]
pub(crate) const ICON_PNG: &[u8] = include_bytes!("../../../../assets/icon/lumen-256.png");

/// The app id on Wayland and the WM_CLASS on X11: the desktop file's name and its `StartupWMClass`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) const APP_ID: &str = "lumen";

/// The built-in icon decoded to 8-bit RGBA: its pixels, width and height.
#[cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]
pub(crate) fn decode_icon() -> Result<(Vec<u8>, u32, u32), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    // Palette and low bit depths become 8-bit; grey or RGB without alpha is widened below.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| format!("app icon: {e}"))?;
    let size = reader.output_buffer_size().ok_or("app icon: too big")?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("app icon: {e}"))?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("app icon: palette left after expansion".into()),
    };
    Ok((rgba, info.width, info.height))
}

/// The window's attributes with lumen's icon and app id, on the platforms that take them from the window.
pub(super) fn with_app_identity(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let attrs = match decode_icon().and_then(|(rgba, w, h)| {
        winit::window::Icon::from_rgba(rgba, w, h).map_err(|e| e.to_string())
    }) {
        Ok(icon) => {
            // Windows: the window icon is the small one (title bar); the taskbar and Alt+Tab take the big one.
            #[cfg(target_os = "windows")]
            let attrs = {
                use winit::platform::windows::WindowAttributesExtWindows;
                attrs.with_taskbar_icon(Some(icon.clone()))
            };
            attrs.with_window_icon(Some(icon))
        }
        Err(e) => {
            tracing::warn!("{e}: the window has no icon");
            attrs
        }
    };
    #[cfg(target_os = "linux")]
    let attrs = {
        // Both traits have `with_name`; each sets its own platform's field, so both are set.
        use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
        let attrs = WindowAttributesExtWayland::with_name(attrs, APP_ID, APP_ID);
        WindowAttributesExtX11::with_name(attrs, APP_ID, APP_ID)
    };
    attrs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_icon_decodes_to_256_rgba() {
        let (rgba, w, h) = decode_icon().expect("the built-in icon decodes");
        assert_eq!((w, h), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
        // The rounded master is transparent in its corners and opaque in its middle.
        assert_eq!(rgba[3], 0, "top-left corner is transparent");
        let mid = (128 * 256 + 128) * 4;
        assert_eq!(rgba[mid + 3], 255, "the middle is opaque");
        assert!(winit::window::Icon::from_rgba(rgba, w, h).is_ok());
    }

    #[test]
    fn app_id_names_the_desktop_file() {
        let desktop = include_str!("../../../../assets/linux/lumen.desktop");
        assert!(
            desktop
                .lines()
                .any(|l| l == format!("StartupWMClass={APP_ID}"))
        );
        assert!(desktop.lines().any(|l| l == format!("Icon={APP_ID}")));
    }
}
