//! Annex B splitting and parameter-set extraction on synthetic H.264 and HEVC access units.

use lumen_decode::Codec;
use lumen_decode::annexb::{hevc, nal_type, parameter_sets, split_nals};

const H264_SPS: &[u8] = &[0x67, 0x64, 0x00, 0x1f, 0xac, 0xd9, 0x40, 0x50];
const H264_PPS: &[u8] = &[0x68, 0xeb, 0xe3, 0xcb, 0x22, 0xc0];
const H264_IDR: &[u8] = &[0x65, 0x88, 0x84, 0x00, 0x03, 0x21, 0x7f];
const H264_SLICE: &[u8] = &[0x41, 0x9a, 0x02, 0x04];

const HEVC_VPS: &[u8] = &[0x40, 0x01, 0x0c, 0x01, 0xff, 0xff];
const HEVC_SPS: &[u8] = &[0x42, 0x01, 0x01, 0x01, 0x60, 0x80];
const HEVC_PPS: &[u8] = &[0x44, 0x01, 0xc1, 0x72, 0xb4];
const HEVC_IDR: &[u8] = &[0x26, 0x01, 0xaf, 0x0e, 0x40];
const HEVC_AUD: &[u8] = &[0x46, 0x01, 0x50];

/// Joins NAL units into an access unit, with the given start code before each.
fn access_unit(nals: &[(&[u8], &[u8])]) -> Vec<u8> {
    nals.iter().flat_map(|(code, nal)| code.iter().chain(nal.iter()).copied()).collect()
}

const LONG: &[u8] = &[0, 0, 0, 1];
const SHORT: &[u8] = &[0, 0, 1];

#[test]
fn splits_mixed_start_codes() {
    let au = access_unit(&[(LONG, H264_SPS), (SHORT, H264_PPS), (LONG, H264_IDR)]);
    let nals: Vec<_> = split_nals(&au).collect();
    assert_eq!(nals, [H264_SPS, H264_PPS, H264_IDR]);
}

#[test]
fn skips_leading_garbage_and_trailing_zeros() {
    let mut au = vec![0xde, 0xad];
    au.extend(access_unit(&[(LONG, H264_SPS)]));
    au.extend([0, 0]); // trailing_zero_8bits before the next start code
    au.extend(access_unit(&[(LONG, H264_SLICE)]));
    au.extend([0, 0, 0]);
    let nals: Vec<_> = split_nals(&au).collect();
    assert_eq!(nals, [H264_SPS, H264_SLICE]);
}

#[test]
fn keeps_emulation_prevention_bytes() {
    // 00 00 03 01 inside a NAL unit is not a start code.
    let nal: &[u8] = &[0x65, 0x00, 0x00, 0x03, 0x01, 0x42];
    let au = access_unit(&[(LONG, nal)]);
    assert_eq!(split_nals(&au).collect::<Vec<_>>(), [nal]);
}

#[test]
fn empty_and_codeless_input_give_nothing() {
    assert_eq!(split_nals(&[]).count(), 0);
    assert_eq!(split_nals(&[0x65, 0x88, 0x84]).count(), 0);
    assert_eq!(split_nals(&[0, 0, 1, 0, 0, 1, 0, 0, 0, 1]).count(), 0);
}

#[test]
fn reads_nal_types() {
    assert_eq!(nal_type(Codec::H264, H264_IDR), Some(5));
    assert_eq!(nal_type(Codec::Hevc, HEVC_VPS), Some(hevc::VPS));
    assert_eq!(nal_type(Codec::Hevc, HEVC_IDR), Some(19));
    assert_eq!(nal_type(Codec::Av1, H264_IDR), None);
    assert_eq!(nal_type(Codec::H264, &[]), None);
}

#[test]
fn h264_key_frame_parameter_sets() {
    let au = access_unit(&[(LONG, H264_SPS), (LONG, H264_PPS), (LONG, H264_IDR)]);
    let sets = parameter_sets(Codec::H264, &au);
    assert!(sets.vps.is_empty());
    assert_eq!(sets.sps, [H264_SPS]);
    assert_eq!(sets.pps, [H264_PPS]);
    assert!(sets.is_complete(Codec::H264));
    assert_eq!(sets.ordered(), [H264_SPS, H264_PPS]);
}

#[test]
fn h264_delta_frame_has_none() {
    let au = access_unit(&[(LONG, H264_SLICE)]);
    let sets = parameter_sets(Codec::H264, &au);
    assert_eq!(sets, Default::default());
    assert!(!sets.is_complete(Codec::H264));
}

#[test]
fn hevc_key_frame_parameter_sets() {
    let au = access_unit(&[
        (LONG, HEVC_AUD),
        (LONG, HEVC_VPS),
        (LONG, HEVC_SPS),
        (SHORT, HEVC_PPS),
        (SHORT, HEVC_IDR),
    ]);
    assert_eq!(split_nals(&au).count(), 5);
    let sets = parameter_sets(Codec::Hevc, &au);
    assert_eq!(sets.vps, [HEVC_VPS]);
    assert_eq!(sets.sps, [HEVC_SPS]);
    assert_eq!(sets.pps, [HEVC_PPS]);
    assert!(sets.is_complete(Codec::Hevc));
    assert_eq!(sets.ordered(), [HEVC_VPS, HEVC_SPS, HEVC_PPS]);
}

#[test]
fn hevc_without_vps_is_incomplete() {
    let au = access_unit(&[(LONG, HEVC_SPS), (LONG, HEVC_PPS), (LONG, HEVC_IDR)]);
    assert!(!parameter_sets(Codec::Hevc, &au).is_complete(Codec::Hevc));
}

#[test]
fn hevc_stream_read_as_h264_finds_other_types() {
    // The codec decides how the header is read: an HEVC VPS header (0x40) is H.264 type 0.
    let au = access_unit(&[(LONG, HEVC_VPS), (LONG, HEVC_SPS), (LONG, HEVC_PPS)]);
    assert_eq!(parameter_sets(Codec::H264, &au), Default::default());
}

#[test]
fn av1_has_no_parameter_sets() {
    let au = access_unit(&[(LONG, H264_SPS), (LONG, H264_PPS)]);
    let sets = parameter_sets(Codec::Av1, &au);
    assert_eq!(sets, Default::default());
    assert!(!sets.is_complete(Codec::Av1));
}

#[test]
fn several_sps_and_pps_keep_order() {
    let sps2: &[u8] = &[0x67, 0x42, 0x00, 0x1e];
    let pps2: &[u8] = &[0x68, 0xce, 0x38, 0x80];
    let au = access_unit(&[(LONG, H264_SPS), (LONG, sps2), (LONG, H264_PPS), (LONG, pps2)]);
    let sets = parameter_sets(Codec::H264, &au);
    assert_eq!(sets.sps, [H264_SPS, sps2]);
    assert_eq!(sets.pps, [H264_PPS, pps2]);
}
