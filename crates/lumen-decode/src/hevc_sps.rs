//! The sample format an HEVC sequence parameter set announces: chroma subsampling and bit depth.
//!
//! VideoToolbox converts to whatever pixel format it is asked for, so it must be asked for the one the stream
//! holds: a 4:4:4 stream decoded into a 4:2:0 buffer loses half its colour detail without an error (B106).
//!
//! Pure, with no platform code, so it is unit-tested offline on every host.

use crate::Codec;
use crate::annexb::{hevc, nal_type};
use crate::av1c::BitReader;

/// What an HEVC SPS says about the samples of its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HevcSampleFormat {
    /// `chroma_format_idc`: 0 = no chroma, 1 = 4:2:0, 2 = 4:2:2, 3 = 4:4:4.
    pub chroma_format_idc: u32,
    /// Bits per luma sample.
    pub bit_depth: u32,
}

impl HevcSampleFormat {
    pub fn is_444(self) -> bool {
        self.chroma_format_idc == 3
    }

    /// Reads it from a whole SPS NAL unit (header included), or `None` when the unit is not an SPS, is cut
    /// short or holds values HEVC does not allow. Fields as in H.265, 7.3.2.2.
    pub fn parse(sps: &[u8]) -> Option<Self> {
        if nal_type(Codec::Hevc, sps) != Some(hevc::SPS) {
            return None;
        }
        let payload = without_emulation_prevention(sps.get(2..)?);
        let mut r = BitReader::new(&payload);
        r.skip(4).ok()?; // sps_video_parameter_set_id
        let sub_layers = r.bits(3).ok()?; // sps_max_sub_layers_minus1
        r.skip(1).ok()?; // sps_temporal_id_nesting_flag
        skip_profile_tier_level(&mut r, sub_layers)?;
        r.uvlc().ok()?; // sps_seq_parameter_set_id
        let chroma_format_idc = r.uvlc().ok()?;
        if chroma_format_idc == 3 {
            r.skip(1).ok()?; // separate_colour_plane_flag
        }
        r.uvlc().ok()?; // pic_width_in_luma_samples
        r.uvlc().ok()?; // pic_height_in_luma_samples
        if r.flag().ok()? {
            // The four conformance window offsets.
            for _ in 0..4 {
                r.uvlc().ok()?;
            }
        }
        let depth_minus8 = r.uvlc().ok()?;
        (chroma_format_idc <= 3 && depth_minus8 <= 8).then_some(HevcSampleFormat {
            chroma_format_idc,
            bit_depth: 8 + depth_minus8,
        })
    }
}

/// Skips `profile_tier_level(1, sub_layers)` (H.265, 7.3.3).
fn skip_profile_tier_level(r: &mut BitReader<'_>, sub_layers: u32) -> Option<()> {
    /// Profile space, tier, profile and constraint flags.
    const PROFILE_BITS: u32 = 88;
    const LEVEL_BITS: u32 = 8;
    r.skip(PROFILE_BITS + LEVEL_BITS).ok()?;
    if sub_layers == 0 {
        return Some(());
    }
    // Two flags for each of the 8 possible sub-layers, the unused ones reserved.
    let mut skip = 0;
    for layer in 0..8 {
        let profile_present = r.flag().ok()?;
        let level_present = r.flag().ok()?;
        if layer < sub_layers {
            skip += u32::from(profile_present) * PROFILE_BITS;
            skip += u32::from(level_present) * LEVEL_BITS;
        }
    }
    r.skip(skip).ok()
}

/// The payload with each emulation prevention byte (the 03 in 00 00 03) taken out.
fn without_emulation_prevention(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut zeros = 0;
    for &byte in data {
        if zeros >= 2 && byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        out.push(byte);
    }
    out
}
