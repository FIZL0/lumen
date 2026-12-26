//! The chroma and bit depth read from an HEVC SPS, on SPS units libx265 wrote and hand-made ones.

use lumen_decode::Codec;
use lumen_decode::annexb::parameter_sets;
use lumen_decode::hevc_sps::HevcSampleFormat;

/// 64x64 Main profile (4:2:0, 8 bit).
const MAIN: &[u8] = &[
    0x42, 0x01, 0x01, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03,
    0x00, 0x1e, 0xa0, 0x20, 0x81, 0x05, 0x96, 0x56, 0x69, 0x24, 0xca, 0xf0, 0x16, 0x80, 0x80, 0x00,
    0x00, 0x03, 0x00, 0x80, 0x00, 0x00, 0x03, 0x00, 0x84,
];

fn format(chroma_format_idc: u32, bit_depth: u32) -> Option<HevcSampleFormat> {
    Some(HevcSampleFormat {
        chroma_format_idc,
        bit_depth,
    })
}

fn of_sample(access_unit: &[u8]) -> Option<HevcSampleFormat> {
    HevcSampleFormat::parse(parameter_sets(Codec::Hevc, access_unit).sps[0])
}

/// Writes bits most significant first.
#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        self.0
            .extend((0..count).rev().map(|i| (value >> i) & 1 == 1));
    }

    fn ue(&mut self, value: u32) {
        let len = (value + 1).ilog2();
        self.put(0, len);
        self.put(value + 1, len + 1);
    }

    fn bytes(&self) -> Vec<u8> {
        let byte = |bits: &[bool]| {
            bits.iter()
                .enumerate()
                .fold(0, |b, (i, &bit)| b | u8::from(bit) << (7 - i))
        };
        self.0.chunks(8).map(byte).collect()
    }
}

#[test]
fn the_444_samples_say_444_and_their_depth() {
    let eight = of_sample(include_bytes!(
        "../../../tests/fixtures/video/quadrants-444.hevc"
    ));
    assert_eq!(eight, format(3, 8));
    assert!(eight.unwrap().is_444());
    let ten = of_sample(include_bytes!(
        "../../../tests/fixtures/video/quadrants-444-10.hevc"
    ));
    assert_eq!(ten, format(3, 10));
}

#[test]
fn main_profile_is_420() {
    let got = HevcSampleFormat::parse(MAIN);
    assert_eq!(got, format(1, 8));
    assert!(!got.unwrap().is_444());
}

/// Sub-layer profiles and levels sit before the fields read here, and a conformance window (1080 lines in a
/// 1088-line picture) between them.
#[test]
fn sub_layers_and_a_conformance_window_are_skipped() {
    let mut b = Bits::default();
    b.put(0x4201, 16); // NAL unit header: SPS
    b.put(0, 4);
    b.put(2, 3); // two sub-layers besides the highest
    b.put(1, 1);
    let filler = |b: &mut Bits, count: u32| (0..count).for_each(|_| b.put(0xff, 8));
    filler(&mut b, 12); // general profile and level
    b.put(0b11, 2); // sub-layer 0: profile and level
    b.put(0b01, 2); // sub-layer 1: level only
    b.put(0, 12); // reserved
    filler(&mut b, 12 + 1);
    b.ue(0);
    b.ue(3); // 4:4:4
    b.put(0, 1);
    b.ue(1920);
    b.ue(1088);
    b.put(1, 1);
    for offset in [0, 0, 0, 8] {
        b.ue(offset);
    }
    b.ue(2); // 10 bit
    b.ue(2);
    assert_eq!(HevcSampleFormat::parse(&b.bytes()), format(3, 10));
}

#[test]
fn a_cut_short_or_other_unit_gives_nothing() {
    // The bit depth, the last field read, ends in the 22nd byte.
    for len in 0..22 {
        assert_eq!(HevcSampleFormat::parse(&MAIN[..len]), None, "{len} bytes");
    }
    let mut vps = MAIN.to_vec();
    vps[0] = 0x40;
    assert_eq!(HevcSampleFormat::parse(&vps), None);
}
