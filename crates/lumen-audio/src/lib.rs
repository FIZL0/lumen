//! Audio decoding and playback for the stream.
//!
//! Opus packets from the stream go into an [`AudioStream`]: a small [`jitter::JitterBuffer`] puts
//! them back in order and conceals losses, an [`OpusDecoder`] turns them into samples (stereo, 5.1
//! or 7.1), and [`AudioOutput`] (feature `playback`) plays them on the default output device,
//! downmixing when the device has fewer channels.
//!
//! For playback make the stream with [`AudioStream::adaptive`]: it sizes the jitter buffer to the
//! device's real callback size and the measured arrival jitter, and follows clock drift between
//! host and device (see [`adaptive`]). [`AudioStream::new`] keeps a fixed size.

pub mod adaptive;
mod config;
mod decoder;
pub mod interruption;
pub mod jitter;
pub mod mix;
#[cfg(feature = "playback")]
mod output;
pub mod recovery;
mod resample;
pub mod ring;
#[cfg(feature = "playback")]
mod session;
mod stream;

pub use adaptive::AdaptiveConfig;
pub use config::{CHANNEL_ORDER, OpusConfig, SAMPLE_RATE};
pub use decoder::OpusDecoder;
pub use jitter::{JitterBuffer, JitterConfig, JitterStats, Playout, PushOutcome};
#[cfg(feature = "playback")]
pub use output::AudioOutput;
pub use stream::AudioStream;

/// Why audio failed.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("bad audio layout: {0}")]
    Config(String),
    #[error("opus: {0}")]
    Opus(String),
    #[error("no audio output device")]
    NoDevice,
    #[error("audio device: {0}")]
    Device(String),
}
