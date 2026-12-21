//! A Stream the hardware cannot decode (here HEVC 4:4:4, which VA-API on AMD GPUs and many others does not
//! take) falls back to software quietly: that is expected, not a fault, so lumen-decode logs it at info and
//! never as a warning (B23). On a machine with no hardware decoder there is no fallback and the test passes
//! trivially.
#![cfg(all(feature = "ffmpeg", not(any(target_os = "ios", target_os = "android"))))]

use std::sync::{Arc, Mutex};

use lumen_decode::{Acceleration, Codec, DecoderConfig, EncodedFrame};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// Keeps every event at `WARN` or above, with its message.
#[derive(Default, Clone)]
struct Warnings(Arc<Mutex<Vec<String>>>);

struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

impl Subscriber for Warnings {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        if *event.metadata().level() <= Level::WARN {
            let mut m = Message(String::new());
            event.record(&mut m);
            self.0.lock().unwrap().push(m.0);
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

fn fixture(name: &str) -> Vec<u8> {
    // Cargo sets this at run time too; the compiled path may be a checkout that is gone (T92).
    let root = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_owned());
    let path = format!("{root}/../../tests/fixtures/video/{name}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
}

#[test]
fn a_stream_the_hardware_cannot_decode_falls_back_without_a_warning() {
    let warnings = Warnings::default();
    let seen = warnings.0.clone();
    tracing::subscriber::with_default(warnings, || {
        let mut decoder = lumen_decode::open(DecoderConfig {
            codec: Codec::Hevc,
            acceleration: Acceleration::Auto,
        })
        .expect("open");
        let data = fixture("quadrants-444.hevc");
        decoder
            .send(&EncodedFrame {
                data: &data,
                pts: 1,
            })
            .expect("send");
        let frame = match decoder.receive().expect("receive") {
            Some(f) => f,
            None => {
                decoder.flush().expect("flush");
                decoder.receive().expect("receive").expect("a frame")
            }
        };
        eprintln!("decoded by {}", decoder.backend());
        frame.into_cpu().expect("download");
    });
    let seen = seen.lock().unwrap();
    assert!(seen.is_empty(), "lumen-decode warned: {seen:?}");
}
