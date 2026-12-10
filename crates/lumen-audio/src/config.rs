//! The Opus layout of a stream: channels, streams and channel mapping, as the host advertises it.

use crate::AudioError;

/// Opus in a stream always runs at 48 kHz.
pub const SAMPLE_RATE: u32 = 48_000;

/// Channel order of decoded audio, as Sunshine and Apollo lay it out: front left, front right,
/// centre, LFE, back left, back right, side left, side right (stereo uses the first two, 5.1 the
/// first six).
pub const CHANNEL_ORDER: [&str; 8] = ["FL", "FR", "C", "LFE", "BL", "BR", "SL", "SR"];

/// An Opus multistream layout and packet duration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpusConfig {
    /// Output channels: 2, 6 or 8.
    pub channels: u8,
    /// Opus streams in each packet.
    pub streams: u8,
    /// How many of the streams are coupled (stereo).
    pub coupled_streams: u8,
    /// For each output channel, the decoded stream channel it takes (only the first `channels`
    /// entries are used).
    pub mapping: [u8; 8],
    /// Samples per channel in one packet: 240 for 5 ms, 480 for 10 ms.
    pub frame_samples: u32,
}

impl OpusConfig {
    /// A layout from its parts (as parsed from the host's `surround-params`).
    pub fn new(
        channels: u8,
        streams: u8,
        coupled_streams: u8,
        mapping: &[u8],
        frame_samples: u32,
    ) -> Result<Self, AudioError> {
        let bad = |why: &str| Err(AudioError::Config(why.to_string()));
        if !(1..=8).contains(&channels) {
            return bad("channels must be 1 to 8");
        }
        if streams == 0
            || coupled_streams > streams
            || usize::from(streams) + usize::from(coupled_streams) > 255
        {
            return bad("bad stream counts");
        }
        if mapping.len() != usize::from(channels) {
            return bad("mapping length differs from the channel count");
        }
        let decoded = streams + coupled_streams;
        if mapping.iter().any(|&m| m != 255 && m >= decoded) {
            return bad("mapping names a stream channel that does not exist");
        }
        // Opus frames are 2.5, 5, 10, 20, 40 or 60 ms.
        if ![120, 240, 480, 960, 1920, 2880].contains(&frame_samples) {
            return bad("frame length must be an Opus frame size (2.5 to 60 ms)");
        }
        let mut m = [0u8; 8];
        m[..mapping.len()].copy_from_slice(mapping);
        Ok(OpusConfig {
            channels,
            streams,
            coupled_streams,
            mapping: m,
            frame_samples,
        })
    }

    /// Stereo: one coupled stream.
    pub fn stereo(frame_samples: u32) -> Result<Self, AudioError> {
        Self::new(2, 1, 1, &[0, 1], frame_samples)
    }

    /// 5.1 as Sunshine sends it: 4 streams with 2 coupled, or 6 uncoupled in high quality.
    pub fn surround51(frame_samples: u32, high_quality: bool) -> Result<Self, AudioError> {
        let (streams, coupled) = if high_quality { (6, 0) } else { (4, 2) };
        Self::new(6, streams, coupled, &[0, 1, 2, 3, 4, 5], frame_samples)
    }

    /// 7.1 as Sunshine sends it: 5 streams with 3 coupled, or 8 uncoupled in high quality.
    pub fn surround71(frame_samples: u32, high_quality: bool) -> Result<Self, AudioError> {
        let (streams, coupled) = if high_quality { (8, 0) } else { (5, 3) };
        Self::new(
            8,
            streams,
            coupled,
            &[0, 1, 2, 3, 4, 5, 6, 7],
            frame_samples,
        )
    }

    /// The used part of the mapping.
    pub fn mapping(&self) -> &[u8] {
        &self.mapping[..usize::from(self.channels)]
    }

    /// Length of one packet in milliseconds.
    pub fn frame_ms(&self) -> f32 {
        self.frame_samples as f32 * 1000.0 / SAMPLE_RATE as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid() {
        assert_eq!(OpusConfig::stereo(240).unwrap().mapping(), &[0, 1]);
        assert_eq!(OpusConfig::surround51(240, false).unwrap().streams, 4);
        assert_eq!(
            OpusConfig::surround71(480, true).unwrap().coupled_streams,
            0
        );
        assert_eq!(OpusConfig::stereo(240).unwrap().frame_ms(), 5.0);
    }

    #[test]
    fn rejects_bad_layouts() {
        assert!(OpusConfig::new(2, 1, 1, &[0], 240).is_err());
        assert!(OpusConfig::new(2, 1, 1, &[0, 2], 240).is_err());
        assert!(OpusConfig::new(2, 1, 2, &[0, 1], 240).is_err());
        assert!(OpusConfig::new(2, 1, 1, &[0, 1], 250).is_err());
    }
}
