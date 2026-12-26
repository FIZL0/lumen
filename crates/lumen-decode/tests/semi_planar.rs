//! Splitting VideoToolbox's 4:4:4 layout (Y, then full-size CbCr pairs) into three planes, on synthetic data.

use lumen_decode::CpuPlane;
use lumen_decode::semi_planar::{luma_10_to_low_bits, split_cbcr_8, split_cbcr_10};

fn high_bits(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| (v << 6).to_le_bytes()).collect()
}

fn low_bits(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn eight_bit_pairs_become_two_planes() {
    // Two rows of two pairs, each row padded to 6 bytes.
    let plane = CpuPlane {
        data: vec![1, 11, 2, 12, 0xee, 0xee, 3, 13, 4, 14, 0xee, 0xee],
        stride: 6,
        width: 2,
        height: 2,
    };
    let [cb, cr] = split_cbcr_8(&plane);
    assert_eq!((cb.stride, cb.width, cb.height), (2, 2, 2));
    assert_eq!((cr.stride, cr.width, cr.height), (2, 2, 2));
    assert_eq!(cb.data, [1, 2, 3, 4]);
    assert_eq!(cr.data, [11, 12, 13, 14]);
}

#[test]
fn ten_bit_values_move_to_the_low_bits() {
    let chroma = CpuPlane {
        data: high_bits(&[1, 1023, 512, 7]),
        stride: 8,
        width: 2,
        height: 1,
    };
    let [cb, cr] = split_cbcr_10(&chroma);
    assert_eq!(cb.stride, 4);
    assert_eq!(cb.data, low_bits(&[1, 512]));
    assert_eq!(cr.data, low_bits(&[1023, 7]));

    // Two rows of one sample, each padded to 4 bytes.
    let luma = CpuPlane {
        data: high_bits(&[64, 999, 940, 999]),
        stride: 4,
        width: 1,
        height: 2,
    };
    let y = luma_10_to_low_bits(&luma);
    assert_eq!((y.stride, y.width, y.height), (2, 1, 2));
    assert_eq!(y.data, low_bits(&[64, 940]));
}
