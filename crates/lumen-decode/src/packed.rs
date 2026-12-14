//! Packed 4:4:4 layouts that hardware decoders hand back, unpacked into the planar layouts lumen-render
//! draws.
//!
//! VA-API returns 4:4:4 surfaces as XYUV (8 bit) or Y410 (10 bit), D3D11 as AYUV or Y410. FFmpeg downloads
//! them as `vuyx` (or `vuya`) and `xv30le`. Each pixel holds all three components in one 32-bit word, so
//! the frame is split into three planes: [`CpuLayout::I444`] for 8 bit, [`CpuLayout::I444P10`] for 10 bit.
//! The alpha or padding bits are dropped.

use crate::{CpuLayout, CpuPlane};

/// A packed 4:4:4 layout, one 32-bit word per pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Packed444 {
    /// 8 bit, bytes V, U, Y, A (or padding) in memory: FFmpeg's `vuyx` and `vuya`, VA-API's XYUV,
    /// D3D11's AYUV.
    Vuyx,
    /// 10 bit, a little-endian word with U in bits 0-9, Y in 10-19, V in 20-29 and 2 padding bits:
    /// FFmpeg's `xv30le`, VA-API's and D3D11's Y410.
    Xv30,
}

impl Packed444 {
    /// The packed layout FFmpeg names `name` (as `av_get_pix_fmt_name` gives it), if it is one.
    pub fn from_ffmpeg_name(name: &str) -> Option<Self> {
        match name {
            "vuyx" | "vuya" => Some(Packed444::Vuyx),
            "xv30le" => Some(Packed444::Xv30),
            _ => None,
        }
    }

    /// The planar layout [`unpack`](Self::unpack) gives.
    pub fn cpu_layout(self) -> CpuLayout {
        match self {
            Packed444::Vuyx => CpuLayout::I444,
            Packed444::Xv30 => CpuLayout::I444P10,
        }
    }

    /// Splits a packed `width` x `height` picture, rows `stride` bytes apart, into Y, Cb and Cr planes
    /// of [`cpu_layout`](Self::cpu_layout). The last row may end right after its last pixel.
    ///
    /// # Panics
    /// When `data` is shorter than the picture.
    pub fn unpack(self, data: &[u8], stride: usize, width: u32, height: u32) -> Vec<CpuPlane> {
        let (w, h) = (width as usize, height as usize);
        let bps = self.cpu_layout().bytes_per_sample();
        let plane_stride = w * bps;
        let mut planes: Vec<Vec<u8>> = (0..3).map(|_| vec![0u8; plane_stride * h]).collect();
        for row in 0..h {
            let src = &data[row * stride..row * stride + w * 4];
            let at = row * plane_stride;
            for (x, px) in src.as_chunks::<4>().0.iter().enumerate() {
                match self {
                    Packed444::Vuyx => {
                        // Bytes V, U, Y, A.
                        planes[0][at + x] = px[2];
                        planes[1][at + x] = px[1];
                        planes[2][at + x] = px[0];
                    }
                    Packed444::Xv30 => {
                        let word = u32::from_le_bytes(*px);
                        let u = (word & 0x3ff) as u16;
                        let y = ((word >> 10) & 0x3ff) as u16;
                        let v = ((word >> 20) & 0x3ff) as u16;
                        let o = at + x * 2;
                        planes[0][o..o + 2].copy_from_slice(&y.to_le_bytes());
                        planes[1][o..o + 2].copy_from_slice(&u.to_le_bytes());
                        planes[2][o..o + 2].copy_from_slice(&v.to_le_bytes());
                    }
                }
            }
        }
        planes
            .into_iter()
            .map(|data| CpuPlane {
                data,
                stride: plane_stride,
                width,
                height,
            })
            .collect()
    }
}
