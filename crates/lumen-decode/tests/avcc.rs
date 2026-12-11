//! Length-prefixed rewrite, HEVC SPS profile peek and row packing, on synthetic data.

use lumen_decode::Codec;
use lumen_decode::avcc::{
    hevc_is_10_bit, hevc_profile_idc, is_parameter_set, length_prefixed, pack_rows,
};

const H264_SPS: &[u8] = &[0x67, 0x64, 0x00, 0x1f, 0xac];
const H264_PPS: &[u8] = &[0x68, 0xeb, 0xe3];
const H264_IDR: &[u8] = &[0x65, 0x88, 0x84, 0x00, 0x03, 0x21];
const H264_SEI: &[u8] = &[0x06, 0x05, 0x10];

/// HEVC SPS, Main profile: header 42 01, then 01, then profile byte 0x01.
const HEVC_SPS_MAIN: &[u8] = &[0x42, 0x01, 0x01, 0x01, 0x60, 0x00];
/// HEVC SPS, Main 10 profile: profile byte 0x02.
const HEVC_SPS_MAIN10: &[u8] = &[0x42, 0x01, 0x01, 0x02, 0x20, 0x00];
const HEVC_VPS: &[u8] = &[0x40, 0x01, 0x0c, 0x01];
const HEVC_PPS: &[u8] = &[0x44, 0x01, 0xc1];
const HEVC_IDR: &[u8] = &[0x26, 0x01, 0xaf, 0x0e];

fn annexb(nals: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, nal) in nals.iter().enumerate() {
        // Mix 4- and 3-byte start codes, as streams do.
        if i == 0 {
            out.extend_from_slice(&[0, 0, 0, 1]);
        } else {
            out.extend_from_slice(&[0, 0, 1]);
        }
        out.extend_from_slice(nal);
    }
    out
}

fn prefixed(nals: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for nal in nals {
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
    out
}

#[test]
fn h264_drops_parameter_sets_and_prefixes_the_rest() {
    let au = annexb(&[H264_SPS, H264_PPS, H264_SEI, H264_IDR]);
    assert_eq!(
        length_prefixed(Codec::H264, &au),
        prefixed(&[H264_SEI, H264_IDR])
    );
}

#[test]
fn hevc_drops_vps_sps_pps() {
    let au = annexb(&[HEVC_VPS, HEVC_SPS_MAIN, HEVC_PPS, HEVC_IDR]);
    assert_eq!(length_prefixed(Codec::Hevc, &au), prefixed(&[HEVC_IDR]));
}

#[test]
fn slice_only_unit_is_kept_whole() {
    let slice: &[u8] = &[0x41, 0x9a, 0x02, 0x04];
    let au = annexb(&[slice]);
    assert_eq!(length_prefixed(Codec::H264, &au), prefixed(&[slice]));
}

#[test]
fn av1_and_empty_give_nothing() {
    assert!(length_prefixed(Codec::Av1, &[0x12, 0x00, 0x0a]).is_empty());
    assert!(length_prefixed(Codec::H264, &[]).is_empty());
}

#[test]
fn parameter_set_detection_depends_on_codec() {
    assert!(is_parameter_set(Codec::H264, H264_SPS));
    assert!(!is_parameter_set(Codec::H264, H264_IDR));
    assert!(is_parameter_set(Codec::Hevc, HEVC_VPS));
    // 0x67 as an HEVC header is type 51, not a parameter set.
    assert!(!is_parameter_set(Codec::Hevc, H264_SPS));
}

#[test]
fn hevc_profile_from_sps() {
    assert_eq!(hevc_profile_idc(HEVC_SPS_MAIN), Some(1));
    assert_eq!(hevc_profile_idc(HEVC_SPS_MAIN10), Some(2));
    assert!(!hevc_is_10_bit(HEVC_SPS_MAIN));
    assert!(hevc_is_10_bit(HEVC_SPS_MAIN10));
    // Not an SPS, or too short.
    assert_eq!(hevc_profile_idc(HEVC_VPS), None);
    assert_eq!(hevc_profile_idc(&[0x42, 0x01, 0x01]), None);
}

#[test]
fn pack_rows_drops_row_padding() {
    // Two rows of 3 bytes, 4 bytes apart.
    let src = [1, 2, 3, 0xee, 4, 5, 6, 0xee];
    assert_eq!(pack_rows(&src, 4, 3, 2), vec![1, 2, 3, 4, 5, 6]);
}

#[test]
fn pack_rows_stops_at_short_source() {
    let src = [1, 2, 3, 0xee, 4, 5];
    assert_eq!(pack_rows(&src, 4, 3, 2), vec![1, 2, 3]);
}
