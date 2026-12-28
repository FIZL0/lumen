//! Semi-planar 4:4:4 (a Y plane, then full-size interleaved CbCr), as VideoToolbox hands it back, split into
//! the planar layouts lumen-render draws: [`CpuLayout::I444`](crate::CpuLayout::I444) for 8 bit,
//! [`CpuLayout::I444P10`](crate::CpuLayout::I444P10) for 10 bit.

use crate::CpuPlane;

/// A plane read where it lies (a locked `CVPixelBuffer`, or a [`CpuPlane`]), so it is split without a copy first.
#[derive(Clone, Copy, Debug)]
pub struct PlaneView<'a> {
    pub data: &'a [u8],
    /// Bytes from one row to the next.
    pub stride: usize,
    /// Size of the plane in samples (for an interleaved CbCr plane, in CbCr pairs).
    pub width: u32,
    pub height: u32,
}

impl<'a> From<&'a CpuPlane> for PlaneView<'a> {
    fn from(plane: &'a CpuPlane) -> Self {
        Self {
            data: &plane.data,
            stride: plane.stride,
            width: plane.width,
            height: plane.height,
        }
    }
}

// The loops below write into slices of a known size rather than push: only then does the compiler turn them into
// vector instructions, and a picture has millions of samples.

/// Splits an 8-bit interleaved CbCr plane into Cb and Cr.
pub fn split_cbcr_8(plane: PlaneView) -> [CpuPlane; 2] {
    split(plane, 1, |pairs, cb, cr| {
        for ((&[b, r], cb), cr) in pairs.as_chunks().0.iter().zip(cb).zip(cr) {
            *cb = b;
            *cr = r;
        }
    })
}

/// Splits a 10-bit interleaved CbCr plane into Cb and Cr, moving each value from the high bits of its 16-bit
/// little-endian word to the low ones.
pub fn split_cbcr_10(plane: PlaneView) -> [CpuPlane; 2] {
    split(plane, 2, |pairs, cb, cr| {
        let out = cb.as_chunks_mut().0.iter_mut().zip(cr.as_chunks_mut().0);
        for (&[b0, b1, r0, r1], (cb, cr)) in pairs.as_chunks().0.iter().zip(out) {
            *cb = low_bits([b0, b1]);
            *cr = low_bits([r0, r1]);
        }
    })
}

/// A 10-bit Y plane with each value moved from the high bits of its 16-bit word to the low ones.
pub fn luma_10_to_low_bits(plane: PlaneView) -> CpuPlane {
    let mut out = empty_plane(plane, 2);
    let stride = out.stride;
    for (row, out) in rows(plane, stride).zip(out.data.chunks_exact_mut(stride.max(1))) {
        for (&sample, out) in row.as_chunks().0.iter().zip(out.as_chunks_mut().0) {
            *out = low_bits(sample);
        }
    }
    out
}

fn low_bits(sample: [u8; 2]) -> [u8; 2] {
    (u16::from_le_bytes(sample) >> 6).to_le_bytes()
}

/// Two planes of `bps` bytes a sample, filled by `split_row(CbCr row, Cb row, Cr row)`.
fn split(
    plane: PlaneView,
    bps: usize,
    split_row: impl Fn(&[u8], &mut [u8], &mut [u8]),
) -> [CpuPlane; 2] {
    let mut cb = empty_plane(plane, bps);
    let mut cr = empty_plane(plane, bps);
    let stride = cb.stride;
    let out = cb
        .data
        .chunks_exact_mut(stride.max(1))
        .zip(cr.data.chunks_exact_mut(stride.max(1)));
    for (row, (cb, cr)) in rows(plane, stride * 2).zip(out) {
        split_row(row, cb, cr);
    }
    [cb, cr]
}

/// A zeroed plane of `plane`'s size, `bps` bytes a sample, rows packed tightly.
fn empty_plane(plane: PlaneView, bps: usize) -> CpuPlane {
    let stride = plane.width as usize * bps;
    CpuPlane {
        data: vec![0; stride * plane.height as usize],
        stride,
        width: plane.width,
        height: plane.height,
    }
}

/// The first `row_bytes` of each row.
fn rows(plane: PlaneView<'_>, row_bytes: usize) -> impl Iterator<Item = &[u8]> {
    (0..plane.height as usize).map(move |row| &plane.data[row * plane.stride..][..row_bytes])
}
