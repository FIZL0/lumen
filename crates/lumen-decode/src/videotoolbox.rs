//! VideoToolbox backend for macOS and iOS: a stub until it is written. [`crate::open`] falls back to
//! FFmpeg on macOS; on iOS there is no decoder yet.

use crate::{DecodeError, DecodedFrame, DecoderConfig, EncodedFrame, VideoDecoder};

/// Will decode through VideoToolbox into `CVPixelBuffer`s; not written yet.
pub struct VideoToolboxDecoder {
    _config: DecoderConfig,
}

impl VideoToolboxDecoder {
    pub fn open(config: DecoderConfig) -> Result<Self, DecodeError> {
        let _ = VideoToolboxDecoder { _config: config };
        Err(DecodeError::Unsupported(
            "the VideoToolbox decoder is not written yet".into(),
        ))
    }
}

impl VideoDecoder for VideoToolboxDecoder {
    fn backend(&self) -> &'static str {
        "videotoolbox"
    }
    fn is_hardware(&self) -> bool {
        true
    }
    fn send(&mut self, _frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        Err(DecodeError::Unsupported(
            "the VideoToolbox decoder is not written yet".into(),
        ))
    }
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        Ok(None)
    }
    fn flush(&mut self) -> Result<(), DecodeError> {
        Ok(())
    }
    fn reset(&mut self) {}
}
