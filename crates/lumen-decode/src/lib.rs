//! Video decoding behind a backend trait, one backend per platform.
//!
//! [`open`] picks a backend for the platform: FFmpeg (software, VA-API on Linux, D3D11VA on Windows)
//! on desktops, VideoToolbox on Apple platforms and MediaCodec on Android. VideoToolbox decodes
//! H.264, HEVC and (where the hardware has it) AV1; on macOS FFmpeg stands in when it cannot (no
//! hardware decoder, software asked for). MediaCodec copies its byte-buffer output into CPU frames.

mod types;

pub mod annexb;
pub mod av1c;
pub mod avcc;
pub mod hevc_sps;
pub mod packed;
pub mod semi_planar;

#[cfg(all(feature = "ffmpeg", not(any(target_os = "ios", target_os = "android"))))]
pub mod ffmpeg;
// Built for tests on every platform too: its output-format parsing and plane copy are pure.
#[cfg(any(target_os = "android", test))]
pub mod mediacodec;
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod videotoolbox;

pub use types::*;

/// Why decoding failed.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    /// The backend cannot decode this codec or format on this machine.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// The backend failed (bad data, device lost, ...).
    #[error("decoder error: {0}")]
    Backend(String),
    /// The decoder holds decoded frames that must be taken with `receive` before it accepts more
    /// input; send the same frame again afterwards.
    #[error("decoder is full: receive frames first")]
    Full,
}

/// Whether to use a hardware decoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Acceleration {
    /// Hardware when the machine has it, software otherwise.
    #[default]
    Auto,
    /// Software only.
    Software,
    /// Hardware only; opening fails when there is none.
    Hardware,
}

/// What to open a decoder for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DecoderConfig {
    pub codec: Codec,
    pub acceleration: Acceleration,
}

/// A video decoder: encoded frames in, decoded frames out.
///
/// Feed each access unit with [`VideoDecoder::send`], then call [`VideoDecoder::receive`] until it
/// returns `None`. Backends are set up for low latency, so a frame normally comes out right after
/// the access unit that carries it.
pub trait VideoDecoder: Send {
    /// A short name of the backend, for logs ("ffmpeg-software", "ffmpeg-vaapi", ...).
    fn backend(&self) -> &'static str;
    /// True when frames are decoded in hardware.
    fn is_hardware(&self) -> bool;
    /// Hands one encoded frame to the decoder. [`DecodeError::Full`] means: receive first, then
    /// send this frame again.
    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError>;
    /// The next decoded frame, if one is ready. `None` means more input is needed, or, after
    /// [`VideoDecoder::flush`], that the decoder is drained.
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError>;
    /// Tells the decoder no more input comes; [`VideoDecoder::receive`] then drains what is left.
    fn flush(&mut self) -> Result<(), DecodeError>;
    /// Drops all buffered state (after packet loss, before the next key frame).
    fn reset(&mut self);
}

/// Opens the best decoder this platform has for `config`.
pub fn open(config: DecoderConfig) -> Result<Box<dyn VideoDecoder>, DecodeError> {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    if config.acceleration != Acceleration::Software {
        match videotoolbox::VideoToolboxDecoder::open(config) {
            Ok(d) => return Ok(Box::new(d)),
            Err(e) if config.acceleration == Acceleration::Hardware || cfg!(target_os = "ios") => {
                return Err(e);
            }
            Err(e) => tracing::debug!("VideoToolbox unavailable, trying FFmpeg: {e}"),
        }
    }
    #[cfg(target_os = "android")]
    {
        return mediacodec::MediaCodecDecoder::open(config)
            .map(|d| Box::new(d) as Box<dyn VideoDecoder>);
    }
    #[cfg(all(feature = "ffmpeg", not(any(target_os = "ios", target_os = "android"))))]
    {
        return ffmpeg::FfmpegDecoder::open(config).map(|d| Box::new(d) as Box<dyn VideoDecoder>);
    }
    #[allow(unreachable_code)]
    Err(DecodeError::Unsupported(format!(
        "no video decoder backend built for {:?}",
        config.codec
    )))
}
