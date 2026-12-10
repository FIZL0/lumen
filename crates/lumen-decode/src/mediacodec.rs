//! MediaCodec backend for Android: a stub until it is written.

use crate::{DecodeError, DecodedFrame, DecoderConfig, EncodedFrame, VideoDecoder};

/// Will decode through MediaCodec into `AHardwareBuffer`s; not written yet.
pub struct MediaCodecDecoder {
    _config: DecoderConfig,
}

impl MediaCodecDecoder {
    pub fn open(config: DecoderConfig) -> Result<Self, DecodeError> {
        let _ = MediaCodecDecoder { _config: config };
        Err(DecodeError::Unsupported(
            "the MediaCodec decoder is not written yet".into(),
        ))
    }
}

impl VideoDecoder for MediaCodecDecoder {
    fn backend(&self) -> &'static str {
        "mediacodec"
    }
    fn is_hardware(&self) -> bool {
        true
    }
    fn send(&mut self, _frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        Err(DecodeError::Unsupported(
            "the MediaCodec decoder is not written yet".into(),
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
