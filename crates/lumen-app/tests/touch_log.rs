//! The touch debug log: each touch update and each tick writes one line under the `touch` target, with the
//! time the shell stamped it, so a person can read from a log whether a finger's Started and Moved came apart.

use std::io::Write;
use std::sync::{Arc, Mutex};

use lumen_app::shell::touch::{TOUCH_LOG_TARGET, TouchTrackpad};
use lumen_input::GestureMap;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

/// Runs `f` with a debug subscriber on this thread and returns what it wrote.
fn capture(level: tracing::Level, f: impl FnOnce()) -> String {
    let out = Captured::default();
    let writer = out.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .without_time()
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, f);
    let bytes = out.0.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn touch_log_has_phase_id_position_and_time_per_touch_and_tick() {
    let log = capture(tracing::Level::DEBUG, || {
        let mut pad = TouchTrackpad::new(GestureMap::default(), 2.0);
        pad.touch_at(&touch(7, TouchPhase::Started, 100.0, 200.0), 1000);
        pad.tick_at(1500);
        pad.touch_at(&touch(7, TouchPhase::Moved, 140.5, 200.0), 1800);
        pad.touch_at(&touch(7, TouchPhase::Ended, 140.5, 200.0), 1850);
    });
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains(&format!("{TOUCH_LOG_TARGET}:")))
        .collect();
    assert_eq!(lines.len(), 4, "{log}");
    assert!(
        lines[0].contains("touch phase=Started id=7 x=100.0 y=200.0 time_ms=1000"),
        "{log}"
    );
    assert!(lines[1].contains("tick time_ms=1500"), "{log}");
    assert!(
        lines[2].contains("touch phase=Moved id=7 x=140.5 y=200.0 time_ms=1800"),
        "{log}"
    );
    assert!(
        lines[3].contains("touch phase=Ended id=7 x=140.5 y=200.0 time_ms=1850"),
        "{log}"
    );
    assert!(lines.iter().all(|l| l.contains("DEBUG")), "{log}");
}

#[test]
fn touch_log_is_quiet_at_the_default_warn_level() {
    let log = capture(tracing::Level::WARN, || {
        let mut pad = TouchTrackpad::new(GestureMap::default(), 2.0);
        pad.touch_at(&touch(1, TouchPhase::Started, 10.0, 10.0), 0);
        pad.tick_at(800);
        pad.touch_at(&touch(1, TouchPhase::Ended, 10.0, 10.0), 900);
    });
    assert!(!log.contains(TOUCH_LOG_TARGET), "{log}");
}
