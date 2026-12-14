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

/// The log level `LUMEN_LOG` asks for, or warn.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn log_level() -> tracing::Level {
    match std::env::var("LUMEN_LOG").as_deref() {
        Ok("error") => tracing::Level::ERROR,
        Ok("info") => tracing::Level::INFO,
        Ok("debug") => tracing::Level::DEBUG,
        Ok("trace") => tracing::Level::TRACE,
        _ => tracing::Level::WARN,
    }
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

/// Log lines on stderr, which Xcode's console and `simctl launch --console-pty` show.
#[cfg(target_os = "ios")]
fn init_logging() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(log_level())
        .with_writer(std::io::stderr)
        .try_init();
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
