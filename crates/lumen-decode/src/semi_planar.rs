//! Semi-planar 4:4:4 (a Y plane, then full-size interleaved CbCr), as VideoToolbox hands it back, split into
//! the planar layouts lumen-render draws: [`CpuLayout::I444`](crate::CpuLayout::I444) for 8 bit,
//! [`CpuLayout::I444P10`](crate::CpuLayout::I444P10) for 10 bit.

use crate::CpuPlane;

/// Splits an 8-bit interleaved CbCr plane into Cb and Cr.
pub fn split_cbcr_8(plane: &CpuPlane) -> [CpuPlane; 2] {
    split(plane, 1, |sample, out| out.push(sample[0]))
}

/// Splits a 10-bit interleaved CbCr plane into Cb and Cr, moving each value from the high bits of its 16-bit
/// little-endian word to the low ones.
pub fn split_cbcr_10(plane: &CpuPlane) -> [CpuPlane; 2] {
    split(plane, 2, push_low_bits)
}

/// A 10-bit Y plane with each value moved from the high bits of its 16-bit word to the low ones.
pub fn luma_10_to_low_bits(plane: &CpuPlane) -> CpuPlane {
    let row_bytes = plane.width as usize * 2;
    let mut data = Vec::with_capacity(row_bytes * plane.height as usize);
    for row in rows(plane, row_bytes) {
        for sample in row.chunks_exact(2) {
            push_low_bits(sample, &mut data);
        }
    }
    CpuPlane {
        data,
        stride: row_bytes,
        ..*plane
    }
}

fn push_low_bits(sample: &[u8], out: &mut Vec<u8>) {
    let value = u16::from_le_bytes([sample[0], sample[1]]) >> 6;
    out.extend_from_slice(&value.to_le_bytes());
}

fn split(plane: &CpuPlane, bps: usize, push: impl Fn(&[u8], &mut Vec<u8>)) -> [CpuPlane; 2] {
    let stride = plane.width as usize * bps;
    let size = stride * plane.height as usize;
    let mut cb = Vec::with_capacity(size);
    let mut cr = Vec::with_capacity(size);
    for row in rows(plane, stride * 2) {
        for pair in row.chunks_exact(bps * 2) {
            push(&pair[..bps], &mut cb);
            push(&pair[bps..], &mut cr);
        }
    }
    [cb, cr].map(|data| CpuPlane {
        data,
        stride,
        width: plane.width,
        height: plane.height,
    })
}

/// The first `row_bytes` of each row.
fn rows(plane: &CpuPlane, row_bytes: usize) -> impl Iterator<Item = &[u8]> {
    (0..plane.height as usize).map(move |row| &plane.data[row * plane.stride..][..row_bytes])
}
