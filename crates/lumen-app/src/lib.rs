//! lumen application: the Host list, pairing, Streams, and the app window on every platform.
//!
//! * [`app_choice`]: which app a Host streams: the person's choice in Host details, else Desktop.
//! * [`background`]: a Stream while the phone shows another app, and starting it again on the way back.
//! * [`catch_up`]: the frames waiting for the decoder, and catching up after it fell behind.
//! * [`clipboard`]: clipboard sync with Apollo's Host clipboard, and Paste as typing for any Host.
//! * [`config`]: settings, saved Hosts and the paired identity in the platform config dir.
//! * [`resolution`]: which Stream size to ask for, and when a window resize asks for a new one.
//! * [`scroll`]: a mouse wheel or touchpad scroll as packets for the Host, each axis with the Host's sign.
//! * [`frame_rate`]: which frame rate to ask for: a fixed one, or the screen's.
//! * [`frame_times`]: where each frame's time goes, from its first packet to the window.
//! * [`frozen_host`]: whether a Host that stopped answering was frozen, which costs Apollo its Virtual display.
//! * [`more_settings`]: the choices under More: Scaling mode, Input grab, touch mode, Key combo prefix.
//! * [`permissions`]: what an Apollo Host refuses this Client (keyboard, mouse, touch, clipboard).
//! * [`portrait`]: Portrait mode: the turned Stream size, or a turned picture on Hosts that cannot.
//! * [`remote`]: whether a Host is reached over a tunnel or the internet, which needs smaller packets.
//! * [`hardware_keys`]: which keys of an iPad's hardware keyboard go to the Host as key presses, not text.
//! * [`host_combos`]: the person's own Host key combos (Super+D, Alt+F4), sent from a button or a digit.
//! * [`hosts`]: the Host list, discovery, pairing and the pinned HTTPS client.
//! * [`session`]: one Stream: launch, RTSP, control, video, audio and input.
//! * [`leave`]: the ways out of a Stream: End Stream, and Disconnect, which keeps the Host's app open.
//! * [`launch_or_resume`]: whether a Stream starts the app on the Host or resumes the running one.
//! * [`grab`]: the system-key grab (Super, Alt+Tab, … go to the Host while input grab is on).
//! * [`keymap`], [`stats`]: key packets with modifiers, and the Stream's statistics.
//! * [`mobile_keys`]: the phone Stream screen's soft keyboard toggle and extra-keys row.
//! * [`live_check`]: the headless check behind `scripts/live-check.sh`.
//! * [`snapshot`]: one decoded frame as RGB, a blank-picture test, and a PNG file (for the live check).
//! * [`soft_keyboard`]: what a phone's soft keyboard types, and showing or hiding it.
//! * [`shell`]: the winit + wgpu window with its egui screens, shared by desktop and phones, and the phone
//!   entry points (`android_main` for Android, `lumen_main` for iOS).

pub mod app_choice;
pub mod background;
pub mod black_bars;
pub mod catch_up;
pub mod clipboard;
pub mod config;
pub mod console;
pub mod decode_feed;
pub mod failed_connect;
pub mod frame_rate;
pub mod frame_times;
pub mod frozen_host;
pub mod grab;
pub mod grab_mouse;
pub mod hardware_keys;
pub mod held_session;
pub mod host_combos;
pub mod host_displays;
pub mod host_stop;
pub mod hosts;
pub mod keymap;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub mod lab;
pub mod launch_or_resume;
pub mod leave;
pub mod live_check;
pub mod mobile_keys;
pub mod more_settings;
pub mod permissions;
pub mod portrait;
pub mod remote;
pub mod resolution;
pub mod scroll;
pub mod server_commands;
pub mod session;
pub mod shell;
pub mod slow_link;
pub mod snapshot;
pub mod soft_keyboard;
pub mod stats;
pub mod uncovered;

/// Install rustls's process-wide crypto provider (ring). Call once at start-up, before any
/// `lumen_proto::HostClient` is built: lumen-proto picks no crypto backend itself.
///
/// Returns true when a provider is installed afterwards (by this call or an earlier one). On iOS ring is
/// linked only with the `ios-tls` feature, which the Xcode build turns on (`ios/build-rust.sh`): ring's C
/// needs the Apple SDK, which the iOS cross-check on Linux lacks. Without it this returns false there.
pub fn install_tls_provider() -> bool {
    #[cfg(any(not(target_os = "ios"), feature = "ios-tls"))]
    {
        // Err only means a provider is already installed, which is just as good. rustls marks ring's
        // provider deprecated (no post-quantum key exchange); aws-lc-rs has that but needs cmake and more C.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        true
    }
    #[cfg(all(target_os = "ios", not(feature = "ios-tls")))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-app");
    }

    #[test]
    fn host_client_builds_after_provider_install() {
        assert!(super::install_tls_provider());
        // A second call is harmless.
        assert!(super::install_tls_provider());
        let client =
            lumen_proto::HostClient::new("127.0.0.1", 47989, lumen_proto::UniqueId::random());
        assert!(client.is_ok(), "HostClient::new failed: {:?}", client.err());
    }
}
