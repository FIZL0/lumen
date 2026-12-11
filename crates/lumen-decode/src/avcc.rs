//! Length-prefixed ("AVCC"/"HVCC") sample data, as VideoToolbox takes it, and a peek at the
//! HEVC SPS for the bit depth to decode into.
//!
//! Pure, with no platform code, so it is unit-tested offline on every host.

use crate::Codec;
use crate::annexb::{h264, hevc, nal_type, split_nals};

/// Bytes of the big-endian length before each NAL unit; matches the `nal_unit_header_length`
/// given to the format description.
pub const NAL_LENGTH_SIZE: usize = 4;

/// Rewrites an Annex B access unit as length-prefixed sample data: each NAL unit after a 4-byte
/// big-endian length instead of a start code.
///
/// Parameter sets are left out (they go to the format description instead), and so are empty
/// units. AV1 has no NAL units and gives an empty buffer.
pub fn length_prefixed(codec: Codec, access_unit: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(access_unit.len() + 16);
    if codec == Codec::Av1 {
        return out;
    }
    for nal in split_nals(access_unit) {
        if is_parameter_set(codec, nal) {
            continue;
        }
        // A NAL unit over 4 GiB cannot occur in a stream; saturate rather than wrap.
        let len = u32::try_from(nal.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(nal);
    }
    out
}

/// True for the NAL units a format description takes: H.264 SPS/PPS, HEVC VPS/SPS/PPS.
pub fn is_parameter_set(codec: Codec, nal: &[u8]) -> bool {
    matches!(
        (codec, nal_type(codec, nal)),
        (Codec::H264, Some(h264::SPS | h264::PPS))
            | (Codec::Hevc, Some(hevc::VPS | hevc::SPS | hevc::PPS))
    )
}

/// The HEVC `general_profile_idc` of a sequence parameter set (a whole NAL unit, header
/// included), or `None` when the unit is too short or not an SPS.
///
/// It sits at a fixed place: two header bytes, one byte of `sps_video_parameter_set_id`,
/// `sps_max_sub_layers_minus1` and `sps_temporal_id_nesting_flag`, then `general_profile_space`
/// (2 bits), `general_tier_flag` (1 bit) and `general_profile_idc` (5 bits). Emulation
/// prevention cannot reach these bytes: an `00 00` pair before them would need a zero header.
pub fn hevc_profile_idc(sps: &[u8]) -> Option<u8> {
    if nal_type(Codec::Hevc, sps) != Some(hevc::SPS) {
        return None;
    }
    sps.get(3).map(|b| b & 0x1f)
}

/// HEVC `general_profile_idc` of the Main 10 profile.
pub const HEVC_PROFILE_MAIN10: u8 = 2;

/// True when an HEVC SPS asks for 10-bit decoding (the Main 10 profile, which is what hosts send
/// for 10-bit streams).
pub fn hevc_is_10_bit(sps: &[u8]) -> bool {
    hevc_profile_idc(sps) == Some(HEVC_PROFILE_MAIN10)
}

/// Copies `rows` rows of `row_bytes` bytes each, `stride` bytes apart in `src`, into one tightly
/// packed buffer. Stops early, at a whole row, if `src` is too short.
pub fn pack_rows(src: &[u8], stride: usize, row_bytes: usize, rows: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(row_bytes * rows);
    for row in 0..rows {
        let start = row * stride;
        match src.get(start..start + row_bytes) {
            Some(line) => out.extend_from_slice(line),
            None => break,
        }
    }
    out
}
