//! Opus decoding (stereo and multistream surround) with packet loss concealment.

use opus1::SampleRate;
use opus1::multistream::MultistreamDecoder;

use crate::{AudioError, OpusConfig};

/// The longest Opus packet: 120 ms at 48 kHz.
const MAX_PACKET_SAMPLES: usize = 5760;

/// Decodes a stream's Opus packets to interleaved `f32` samples in [`crate::CHANNEL_ORDER`].
pub struct OpusDecoder {
    inner: MultistreamDecoder,
    config: OpusConfig,
    pcm: Vec<f32>,
}

impl OpusDecoder {
    pub fn new(config: OpusConfig) -> Result<Self, AudioError> {
        let inner = MultistreamDecoder::new(
            SampleRate::Hz48000,
            usize::from(config.channels),
            usize::from(config.streams),
            usize::from(config.coupled_streams),
            config.mapping(),
        )
        .map_err(|e| AudioError::Opus(e.to_string()))?;
        Ok(OpusDecoder {
            inner,
            config,
            pcm: vec![0.0; MAX_PACKET_SAMPLES * usize::from(config.channels)],
        })
    }

    pub fn config(&self) -> OpusConfig {
        self.config
    }

    /// Decodes one packet; returns its interleaved samples.
    pub fn decode(&mut self, packet: &[u8]) -> Result<&[f32], AudioError> {
        if packet.is_empty() {
            return self.conceal();
        }
        let n = self
            .inner
            .decode(packet, MAX_PACKET_SAMPLES, &mut self.pcm)
            .map_err(|e| AudioError::Opus(e.to_string()))?;
        Ok(&self.pcm[..n * usize::from(self.config.channels)])
    }

    /// Makes up one packet's worth of audio for a lost packet (Opus packet loss concealment).
    pub fn conceal(&mut self) -> Result<&[f32], AudioError> {
        let frame = self.config.frame_samples as usize;
        let n = self
            .inner
            .decode(&[], frame, &mut self.pcm)
            .map_err(|e| AudioError::Opus(e.to_string()))?;
        Ok(&self.pcm[..n * usize::from(self.config.channels)])
    }

    /// Forgets decoder state (stream restart).
    pub fn reset(&mut self) {
        self.inner.reset_state();
    }
}
