//! Phone entry points. Each starts the same shell as the desktop `lumen` binary ([`super::run`]), with what
//! its platform hands over:
//!
//! * Android: `android_main`, which the GameActivity (`android.app.lib_name` = `lumen_app`) calls on its
//!   own thread once `liblumen_app.so` is loaded. The event loop is bound to that activity, and the config
//!   lives in the app's internal data dir.
//! * iOS: `lumen_main`, a C function the Swift host's `main` calls. winit then runs `UIApplicationMain`
//!   itself and never returns.
//!
//! Both are compiled only for their own platform; desktop builds have neither.

/// The log level a `LUMEN_LOG` value names (`error`, `warn`, `info`, `debug`, `trace`, any case), or `None`
/// for an empty or unknown value.
#[cfg(any(target_os = "android", target_os = "ios", test))]
fn parse_level(value: &str) -> Option<tracing::Level> {
    match value.trim().to_ascii_lowercase().as_str() {
        "error" => Some(tracing::Level::ERROR),
        "warn" => Some(tracing::Level::WARN),
        "info" => Some(tracing::Level::INFO),
        "debug" => Some(tracing::Level::DEBUG),
        "trace" => Some(tracing::Level::TRACE),
        _ => None,
    }
}

/// The log level to use: `LUMEN_LOG` from the process environment, else (Android only) the system property
/// `debug.lumen.log`, else warn. An app cannot get an environment variable on a phone without root, but
/// `adb shell setprop debug.lumen.log debug` needs none; the property is read once, at start.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn log_level() -> tracing::Level {
    let from_env = std::env::var("LUMEN_LOG").ok();
    #[cfg(target_os = "android")]
    let from_prop = android_property(c"debug.lumen.log");
    #[cfg(not(target_os = "android"))]
    let from_prop: Option<String> = None;
    [from_env, from_prop]
        .iter()
        .flatten()
        .find_map(|v| parse_level(v))
        .unwrap_or(tracing::Level::WARN)
}

/// An Android system property's value, or `None` when it is unset or empty. bionic's
/// `__system_property_get` is in libc, which every Android process links.
#[cfg(target_os = "android")]
fn android_property(name: &std::ffi::CStr) -> Option<String> {
    use std::ffi::{c_char, c_int};
    // PROP_VALUE_MAX in <sys/system_properties.h>: the most a value holds, with its closing NUL.
    const PROP_VALUE_MAX: usize = 92;
    unsafe extern "C" {
        fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
    }
    let mut buf = [0u8; PROP_VALUE_MAX];
    // SAFETY: `name` is NUL-terminated, and `buf` holds PROP_VALUE_MAX bytes, the most bionic writes.
    let len = unsafe { __system_property_get(name.as_ptr(), buf.as_mut_ptr().cast()) };
    let len = usize::try_from(len)
        .ok()
        .filter(|&n| n > 0)?
        .min(PROP_VALUE_MAX);
    Some(String::from_utf8_lossy(&buf[..len]).into_owned())
}

/// Log lines to logcat (tag `lumen`): Android drops an app's stderr. The desktop binary sets up its own
/// logging in `main.rs`.
#[cfg(target_os = "android")]
fn init_logging() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    // Err only means a subscriber is already set, e.g. when Android starts the activity a second time in the
    // same process.
    let _ = tracing_subscriber::registry()
        .with(paranoid_android::layer("lumen"))
        .with(tracing_subscriber::filter::LevelFilter::from_level(
            log_level(),
        ))
        .try_init();
}

/// Log lines on stderr, which Xcode's console and `simctl launch --console-pty` show, and to the device's
/// log through `syslog(3)`, which a real iPhone keeps and `ios syslog` (go-ios) streams over USB: on a
/// phone, stderr goes nowhere without Xcode attached.
#[cfg(target_os = "ios")]
fn init_logging() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(log_level())
        .with_ansi(false)
        .with_writer(|| IosLogWriter)
        .try_init();
}

/// One formatted log line, as `syslog(3)` takes it: without its closing newline, and with no NUL inside
/// (a NUL would end the C string early, so it becomes U+FFFD). `None` for a line with nothing in it.
#[cfg(any(target_os = "ios", test))]
fn syslog_line(buf: &[u8]) -> Option<std::ffi::CString> {
    let text = String::from_utf8_lossy(buf);
    let text = text.trim_end_matches(['\n', '\r']);
    if text.is_empty() {
        return None;
    }
    std::ffi::CString::new(text.replace('\0', "\u{fffd}")).ok()
}

/// Each line `fmt` writes, to stderr and to the device log. `fmt` hands over a whole line in one write.
#[cfg(target_os = "ios")]
struct IosLogWriter;

#[cfg(target_os = "ios")]
impl std::io::Write for IosLogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        use std::ffi::{c_char, c_int};
        // <syslog.h>: LOG_USER | LOG_NOTICE. Notice is the "default" level of Apple's unified log, the lowest
        // one the device's syslog stream carries without a logging profile, so every line goes at it and the
        // line's own text names its tracing level.
        const PRIORITY: c_int = (1 << 3) | 5;
        unsafe extern "C" {
            fn syslog(priority: c_int, format: *const c_char, ...);
        }
        let _ = std::io::stderr().write_all(buf);
        if let Some(line) = syslog_line(buf) {
            // SAFETY: both strings are NUL-terminated, and "%s" reads exactly the one argument given.
            unsafe { syslog(PRIORITY, c"%s".as_ptr(), line.as_ptr()) };
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stderr().flush()
    }
}

/// The Android entry point, called by the GameActivity with its `AndroidApp`.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    init_logging();
    crate::install_tls_provider();
    let Some(data_dir) = app.internal_data_path() else {
        tracing::error!("lumen: Android gave no internal data dir; cannot keep the config");
        return;
    };
    let store = crate::config::ConfigStore::at(data_dir);
    super::game_activity::set_app(&app);
    let mut builder = winit::event_loop::EventLoop::<super::UserEvent>::with_user_event();
    builder.with_android_app(app);
    if let Err(e) = super::run_in(builder, store, None) {
        tracing::error!("lumen: {e}");
    }
    // The event loop has ended (it could not open a window, or it was asked to exit). winit cannot build a
    // second one in this process, so the next activity Android starts here would stay black: end the process
    // instead, and Android starts a fresh one the next time lumen is opened. (When Android destroys the
    // activity, MainActivity.onDestroy ends the process the same way.)
    std::process::exit(0);
}

/// The iOS entry point, called from the Swift host's `main`. Does not return while the app runs.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_main() {
    init_logging();
    crate::install_tls_provider();
    if let Err(e) = super::run(None) {
        tracing::error!("lumen: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_level, syslog_line};
    use tracing::Level;

    #[test]
    fn syslog_line_drops_the_newline() {
        let line = syslog_line(b"  DEBUG lumen_app::touch: begin finger 1\n").unwrap();
        assert_eq!(
            line.to_str().unwrap(),
            "  DEBUG lumen_app::touch: begin finger 1"
        );
    }

    #[test]
    fn syslog_line_keeps_text_after_a_nul() {
        let line = syslog_line(b"a\0b\r\n").unwrap();
        assert_eq!(line.to_str().unwrap(), "a\u{fffd}b");
    }

    #[test]
    fn syslog_line_skips_an_empty_line() {
        assert_eq!(syslog_line(b"\n"), None);
        assert_eq!(syslog_line(b""), None);
    }

    #[test]
    fn each_level_name_parses() {
        assert_eq!(parse_level("error"), Some(Level::ERROR));
        assert_eq!(parse_level("warn"), Some(Level::WARN));
        assert_eq!(parse_level("info"), Some(Level::INFO));
        assert_eq!(parse_level("debug"), Some(Level::DEBUG));
        assert_eq!(parse_level("trace"), Some(Level::TRACE));
    }

    #[test]
    fn case_and_spaces_do_not_matter() {
        assert_eq!(parse_level("DEBUG"), Some(Level::DEBUG));
        assert_eq!(parse_level(" Info\n"), Some(Level::INFO));
    }

    #[test]
    fn empty_or_unknown_gives_none() {
        assert_eq!(parse_level(""), None);
        assert_eq!(parse_level("verbose"), None);
        assert_eq!(parse_level("lumen_app=debug"), None);
    }
}
