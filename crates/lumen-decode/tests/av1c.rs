//! The av1C builder: OBU splitting, sequence header reading and the record, checked against
//! records FFmpeg wrote and against synthetic sequence headers.
//!
//! `fixtures/av1_8bit.obu` and `fixtures/av1_10bit.obu` are one key frame each, made with
//! `ffmpeg -f lavfi -i testsrc ... -f obu` (320x240 8-bit limited range, BT.709 matrix, through
//! libsvtav1; 1920x1080 10-bit full range, BT.2020 matrix, through libaom; neither encoder wrote
//! primaries or transfer, as ffprobe also shows). The expected records are the `av1C` boxes
//! FFmpeg wrote when it remuxed the same frames to MP4. The 8-bit sequence header gives an
//! initial display delay, which the record leaves out, as FFmpeg does.

use lumen_decode::av1c::{
    Av1Config, Av1cError, OBU_SEQUENCE_HEADER, SequenceHeader, av1c_record, find_sequence_header,
    leb128, split_obus, write_leb128,
};

const KEY_8BIT: &[u8] = include_bytes!("fixtures/av1_8bit.obu");
const KEY_10BIT: &[u8] = include_bytes!("fixtures/av1_10bit.obu");

/// The `av1C` payload FFmpeg wrote for `KEY_8BIT`.
const AV1C_8BIT: &[u8] = &[
    0x81, 0x00, 0x0c, 0x00, 0x0a, 0x0e, 0x02, 0x00, 0x00, 0x05, 0x61, 0xe7, 0xfd, 0xe3, 0x57, 0xcc,
    0x81, 0x01, 0x00, 0x82,
];
/// The `av1C` payload FFmpeg wrote for `KEY_10BIT`.
const AV1C_10BIT: &[u8] = &[
    0x81, 0x08, 0x4c, 0x00, 0x0a, 0x0e, 0x00, 0x00, 0x00, 0x42, 0xab, 0xbf, 0xc3, 0x73, 0x2b, 0xe5,
    0x40, 0x80, 0x82, 0x61,
];

#[test]
fn record_matches_ffmpeg_8bit() {
    let config = Av1Config::from_temporal_unit(KEY_8BIT).unwrap().unwrap();
    assert_eq!(config.record, AV1C_8BIT);
    let h = config.header;
    assert_eq!((h.max_width, h.max_height), (320, 240));
    assert_eq!(h.profile, 0);
    assert_eq!(h.bit_depth, 8);
    assert!(h.is_420());
    assert!(!h.full_range);
    assert_eq!(
        (
            h.color_primaries,
            h.transfer_characteristics,
            h.matrix_coefficients
        ),
        (2, 2, 1)
    );
    // Kept as it came: header byte, size, payload.
    assert_eq!(config.sequence_header, &AV1C_8BIT[4..]);
}

#[test]
fn record_matches_ffmpeg_10bit() {
    let config = Av1Config::from_temporal_unit(KEY_10BIT).unwrap().unwrap();
    assert_eq!(config.record, AV1C_10BIT);
    let h = config.header;
    assert_eq!((h.max_width, h.max_height), (1920, 1080));
    assert_eq!(h.bit_depth, 10);
    assert_eq!(h.level, 8);
    assert!(h.is_420());
    assert!(h.full_range);
    assert_eq!(
        (
            h.color_primaries,
            h.transfer_characteristics,
            h.matrix_coefficients
        ),
        (2, 2, 9)
    );
}

#[test]
fn temporal_unit_splits_into_whole_obus() {
    let obus: Vec<_> = split_obus(KEY_8BIT).collect();
    // Temporal delimiter, sequence header, then the frame.
    assert_eq!(obus[0].kind, 2);
    assert!(obus[0].payload.is_empty());
    assert_eq!(obus[1].kind, OBU_SEQUENCE_HEADER);
    let total: usize = obus.iter().map(|o| o.bytes.len()).sum();
    assert_eq!(total, KEY_8BIT.len());
}

#[test]
fn frame_without_sequence_header_gives_none() {
    // A temporal delimiter and a small frame OBU (type 6) only.
    let unit = [0x12, 0x00, 0x32, 0x03, 0xaa, 0xbb, 0xcc];
    assert!(find_sequence_header(&unit).is_none());
    assert!(Av1Config::from_temporal_unit(&unit).is_none());
    assert_eq!(split_obus(&unit).count(), 2);
}

#[test]
fn truncated_obu_stops_splitting() {
    // Says 9 payload bytes, has 2.
    let unit = [0x12, 0x00, 0x0a, 0x09, 0x00, 0x00];
    let kinds: Vec<_> = split_obus(&unit).map(|o| o.kind).collect();
    assert_eq!(kinds, [2]);
}

#[test]
fn forbidden_bit_stops_splitting() {
    let unit = [0x92, 0x00];
    assert_eq!(split_obus(&unit).count(), 0);
}

#[test]
fn obu_without_size_field_runs_to_the_end() {
    let unit = [0x08, 0x01, 0x02, 0x03];
    let obu = split_obus(&unit).next().unwrap();
    assert_eq!(obu.kind, OBU_SEQUENCE_HEADER);
    assert_eq!(obu.payload, &[0x01, 0x02, 0x03]);
}

#[test]
fn record_rewrites_extension_and_missing_size_field() {
    let config = Av1Config::from_temporal_unit(KEY_8BIT).unwrap().unwrap();
    let payload = &AV1C_8BIT[6..];
    // Same sequence header with an extension byte and no size field.
    let mut unit = vec![0x0c, 0x00];
    unit.extend_from_slice(payload);
    let again = Av1Config::from_temporal_unit(&unit).unwrap().unwrap();
    assert_eq!(again.record, config.record);
}

#[test]
fn leb128_round_trips() {
    for value in [0u64, 1, 127, 128, 300, 16_383, 16_384, 1 << 35] {
        let mut out = Vec::new();
        write_leb128(&mut out, value);
        assert_eq!(leb128(&out), Some((value, out.len())));
    }
    assert_eq!(leb128(&[0x80, 0x80]), None);
}

#[test]
fn truncated_sequence_header_is_an_error() {
    let payload = &AV1C_10BIT[6..10];
    assert_eq!(SequenceHeader::parse(payload), Err(Av1cError::Truncated));
}

#[test]
fn profile_above_two_is_invalid() {
    assert!(matches!(
        SequenceHeader::parse(&[0xe0, 0, 0, 0]),
        Err(Av1cError::Invalid(_))
    ));
}

/// Writes bits most significant first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    len: usize,
}

impl Bits {
    fn put(&mut self, n: u32, value: u64) -> &mut Self {
        for i in (0..n).rev() {
            if self.len.is_multiple_of(8) {
                self.out.push(0);
            }
            let bit = ((value >> i) & 1) as u8;
            *self.out.last_mut().unwrap() |= bit << (7 - self.len % 8);
            self.len += 1;
        }
        self
    }

    fn finish(&mut self) -> Vec<u8> {
        // trailing_bits(): a one, then zeros to the byte boundary.
        self.put(1, 1);
        std::mem::take(&mut self.out)
    }
}

/// The tools-and-colour part common to the synthetic headers after the frame size: no frame
/// ids, no order hint, screen content tools chosen per frame.
fn tools(b: &mut Bits) {
    b.put(1, 0); // frame_id_numbers_present_flag
    b.put(3, 0); // 128x128, filter intra, intra edge
    b.put(4, 0); // interintra, masked, warped, dual filter
    b.put(1, 0); // enable_order_hint
    b.put(1, 1); // seq_choose_screen_content_tools
    b.put(1, 1); // seq_choose_integer_mv
    b.put(3, 0); // superres, cdef, restoration
}

#[test]
fn reduced_still_picture_header() {
    let mut b = Bits::default();
    b.put(3, 0).put(1, 1).put(1, 1); // profile 0, still picture, reduced header
    b.put(5, 4); // seq_level_idx 4
    b.put(4, 7).put(4, 6); // 8 width bits, 7 height bits
    b.put(8, 99).put(7, 49); // 100x50
    b.put(3, 0); // 128x128, filter intra, intra edge
    b.put(3, 0); // superres, cdef, restoration
    b.put(1, 0).put(1, 0).put(1, 0); // 8-bit, not mono, no colour description
    b.put(1, 1).put(2, 2); // full range, colocated chroma
    b.put(1, 0); // separate_uv_delta_q
    b.put(1, 0); // film grain
    let h = SequenceHeader::parse(&b.finish()).unwrap();
    assert_eq!((h.level, h.tier), (4, 0));
    assert_eq!((h.max_width, h.max_height), (100, 50));
    assert_eq!(h.chroma_sample_position, 2);
    assert_eq!(
        (
            h.color_primaries,
            h.transfer_characteristics,
            h.matrix_coefficients
        ),
        (2, 2, 2)
    );
    assert!(h.full_range);
    assert_eq!(h.initial_display_delay, None);
}

#[test]
fn timing_decoder_model_and_display_delay() {
    let mut b = Bits::default();
    b.put(3, 0).put(1, 0).put(1, 0); // profile 0
    b.put(1, 1); // timing_info_present_flag
    b.put(32, 1).put(32, 60).put(1, 1); // display tick, time scale, equal picture interval
    b.put(3, 0b010); // uvlc: one leading zero, the one, then bit 0 => value 1
    b.put(1, 1); // decoder_model_info_present_flag
    b.put(5, 9).put(32, 1).put(5, 0).put(5, 0); // buffer delay length 10
    b.put(1, 1); // initial_display_delay_present_flag
    b.put(5, 1); // two operating points
    // Operating point 0: level 12 (tier read), decoder model, display delay 5.
    b.put(12, 0x101).put(5, 12).put(1, 1);
    b.put(1, 1).put(10, 0).put(10, 0).put(1, 0);
    b.put(1, 1).put(4, 4);
    // Operating point 1: level 3, no model, no delay.
    b.put(12, 0x100).put(5, 3).put(1, 0).put(1, 0);
    b.put(4, 10).put(4, 10).put(11, 1279).put(11, 719); // 1280x720
    tools(&mut b);
    b.put(1, 1).put(1, 0); // high_bitdepth (10-bit), not mono
    b.put(1, 1).put(8, 1).put(8, 1).put(8, 1); // BT.709
    b.put(1, 0).put(2, 1); // limited range, vertical chroma
    b.put(1, 0).put(1, 0);
    let h = SequenceHeader::parse(&b.finish()).unwrap();
    assert_eq!((h.level, h.tier), (12, 1));
    assert_eq!(h.initial_display_delay, Some(5));
    assert_eq!((h.max_width, h.max_height), (1280, 720));
    assert_eq!(h.bit_depth, 10);
    assert_eq!(h.chroma_sample_position, 1);

    // The record's fixed bytes come from the parsed header alone, so any payload does here.
    let obu = [OBU_SEQUENCE_HEADER << 3 | 0x02, 0x03, 0x00, 0x00, 0x00];
    let record = av1c_record(&find_sequence_header(&obu).unwrap(), &h);
    // tier 1, high bit depth, 4:2:0, vertical; no presentation delay.
    assert_eq!(&record[..4], &[0x81, 0x0c, 0xcd, 0x00]);
    assert_eq!(&record[4..], &obu);
}

#[test]
fn professional_12_bit_444() {
    let mut b = Bits::default();
    b.put(3, 2).put(1, 0).put(1, 0); // profile 2
    b.put(1, 0).put(1, 0).put(5, 0); // no timing, no display delay, one op point
    b.put(12, 0).put(5, 5); // level 5
    b.put(4, 3).put(4, 3).put(4, 15).put(4, 15); // 16x16
    tools(&mut b);
    b.put(1, 1).put(1, 1).put(1, 0); // high bit depth, twelve bit, not mono
    b.put(1, 0); // no colour description
    b.put(1, 0).put(1, 0); // limited range, subsampling_x 0 (so 4:4:4)
    b.put(1, 0).put(1, 0);
    let h = SequenceHeader::parse(&b.finish()).unwrap();
    assert_eq!(h.bit_depth, 12);
    assert!(!h.subsampling_x && !h.subsampling_y);
    assert!(!h.is_420());
    let obu = [OBU_SEQUENCE_HEADER << 3 | 0x02, 0x00];
    let record = av1c_record(&find_sequence_header(&obu).unwrap(), &h);
    assert_eq!(&record[..4], &[0x81, 0x45, 0x60, 0x00]);
}

#[test]
fn srgb_identity_is_full_range_444() {
    let mut b = Bits::default();
    b.put(3, 1).put(1, 0).put(1, 0); // profile 1 (no mono flag)
    b.put(1, 0).put(1, 0).put(5, 0);
    b.put(12, 0).put(5, 0);
    b.put(4, 3).put(4, 3).put(4, 15).put(4, 15);
    tools(&mut b);
    b.put(1, 0); // 8-bit
    b.put(1, 1).put(8, 1).put(8, 13).put(8, 0); // BT.709, sRGB, identity
    b.put(1, 0).put(1, 0);
    let h = SequenceHeader::parse(&b.finish()).unwrap();
    assert!(h.full_range);
    assert!(!h.subsampling_x && !h.subsampling_y);
}

#[test]
fn monochrome() {
    let mut b = Bits::default();
    b.put(3, 0).put(1, 0).put(1, 0);
    b.put(1, 0).put(1, 0).put(5, 0);
    b.put(12, 0).put(5, 0);
    b.put(4, 3).put(4, 3).put(4, 15).put(4, 15);
    tools(&mut b);
    b.put(1, 0).put(1, 1); // 8-bit, mono
    b.put(1, 0).put(1, 1); // no colour description, full range
    b.put(1, 0);
    let h = SequenceHeader::parse(&b.finish()).unwrap();
    assert!(h.monochrome);
    assert!(h.full_range);
    assert!(!h.is_420());
}
