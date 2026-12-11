//! Annex B byte streams: splitting an access unit into NAL units and picking out its parameter sets.
//!
//! H.264 and HEVC streams carry each NAL unit after a start code (`00 00 01` or `00 00 00 01`).
//! MediaCodec takes the access unit as it is; VideoToolbox needs the parameter sets on their own
//! (SPS/PPS for H.264, VPS/SPS/PPS for HEVC) to build its format description. Everything here is
//! pure and works on borrowed bytes; emulation prevention bytes are left in place, as both
//! platform APIs expect.

use crate::Codec;

/// The NAL units of an Annex B access unit, start codes removed, in stream order.
///
/// Bytes before the first start code are skipped, as are empty NAL units. Zero bytes that end a
/// NAL unit belong to the next start code (`trailing_zero_8bits`) and are dropped, so each item
/// starts with its NAL header and ends with its last non-zero byte. A well-formed NAL unit never
/// ends in a zero byte (its payload ends with `rbsp_trailing_bits`), so nothing of it is lost.
pub fn split_nals(data: &[u8]) -> NalUnits<'_> {
    NalUnits { rest: after_start_code(data, 0).map_or(&[][..], |at| &data[at..]) }
}

/// Iterator returned by [`split_nals`].
#[derive(Clone, Debug)]
pub struct NalUnits<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for NalUnits<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        while !self.rest.is_empty() {
            let data = self.rest;
            let (end, next) = match find_start_code(data, 0) {
                Some(at) => (at, at + 3),
                None => (data.len(), data.len()),
            };
            self.rest = &data[next..];
            let mut nal = &data[..end];
            while let [head @ .., 0] = nal {
                nal = head;
            }
            if !nal.is_empty() {
                return Some(nal);
            }
        }
        None
    }
}

/// Offset of the first `00 00 01` at or after `from`.
fn find_start_code(data: &[u8], from: usize) -> Option<usize> {
    data.get(from..)?.windows(3).position(|w| w == [0, 0, 1]).map(|at| from + at)
}

/// Offset just past the first start code at or after `from`.
fn after_start_code(data: &[u8], from: usize) -> Option<usize> {
    find_start_code(data, from).map(|at| at + 3)
}

/// The NAL unit type from a NAL unit's header, or `None` for AV1 (which has no NAL units) or an
/// empty unit.
pub fn nal_type(codec: Codec, nal: &[u8]) -> Option<u8> {
    let first = *nal.first()?;
    match codec {
        Codec::H264 => Some(first & 0x1f),
        Codec::Hevc => Some((first >> 1) & 0x3f),
        Codec::Av1 => None,
    }
}

/// H.264 NAL unit types used here (ITU-T H.264 table 7-1).
pub mod h264 {
    /// Sequence parameter set.
    pub const SPS: u8 = 7;
    /// Picture parameter set.
    pub const PPS: u8 = 8;
}

/// HEVC NAL unit types used here (ITU-T H.265 table 7-1).
pub mod hevc {
    /// Video parameter set.
    pub const VPS: u8 = 32;
    /// Sequence parameter set.
    pub const SPS: u8 = 33;
    /// Picture parameter set.
    pub const PPS: u8 = 34;
}

/// The parameter sets of one access unit, each a whole NAL unit (header included, no start code),
/// in stream order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParameterSets<'a> {
    /// Video parameter sets (HEVC only).
    pub vps: Vec<&'a [u8]>,
    /// Sequence parameter sets.
    pub sps: Vec<&'a [u8]>,
    /// Picture parameter sets.
    pub pps: Vec<&'a [u8]>,
}

impl<'a> ParameterSets<'a> {
    /// True when the access unit holds every set a decoder needs to start: SPS and PPS, and VPS
    /// too for HEVC. Always false for AV1.
    pub fn is_complete(&self, codec: Codec) -> bool {
        match codec {
            Codec::H264 => !self.sps.is_empty() && !self.pps.is_empty(),
            Codec::Hevc => !self.vps.is_empty() && !self.sps.is_empty() && !self.pps.is_empty(),
            Codec::Av1 => false,
        }
    }

    /// The sets in the order a format description takes them: VPS, SPS, PPS (H.264 has no VPS).
    pub fn ordered(&self) -> Vec<&'a [u8]> {
        self.vps.iter().chain(&self.sps).chain(&self.pps).copied().collect()
    }
}

/// Picks the parameter sets out of an Annex B access unit. AV1 has none, so it gives an empty set.
///
/// Only the sets a format description takes are picked: H.264 SPS (7) and PPS (8), HEVC VPS, SPS
/// and PPS. H.264 SPS extensions (13) and subset SPS (15, SVC/MVC) are ignored; hosts do not send
/// them.
pub fn parameter_sets(codec: Codec, access_unit: &[u8]) -> ParameterSets<'_> {
    let mut sets = ParameterSets::default();
    if codec == Codec::Av1 {
        return sets;
    }
    for nal in split_nals(access_unit) {
        let list = match (codec, nal_type(codec, nal)) {
            (Codec::H264, Some(h264::SPS)) | (Codec::Hevc, Some(hevc::SPS)) => &mut sets.sps,
            (Codec::H264, Some(h264::PPS)) | (Codec::Hevc, Some(hevc::PPS)) => &mut sets.pps,
            (Codec::Hevc, Some(hevc::VPS)) => &mut sets.vps,
            _ => continue,
        };
        list.push(nal);
    }
    sets
}
