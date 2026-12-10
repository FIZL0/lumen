//! A decoded YUV frame in CPU memory, as the presenter takes it.

use crate::color::{ColorMatrix, ColorRange};

/// How the frame's samples are laid out in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PixelLayout {
    /// 4:2:0, 8 bit: a Y plane, then one plane of interleaved Cb,Cr pairs at half width and height.
    Nv12,
    /// 4:2:0, 10 bit in 16-bit little-endian words with the value in the high 10 bits (like NV12
    /// otherwise).
    P010,
    /// 4:4:4, 8 bit: three full-size planes Y, Cb, Cr.
    Yuv444,
    /// 4:4:4, 10 bit: three full-size planes of 16-bit little-endian words with the value in the low
    /// 10 bits (FFmpeg's `yuv444p10le`).
    Yuv444P10,
    /// 4:2:0, 8 bit, planar: a Y plane, then a Cb and a Cr plane at half width and height (FFmpeg's
    /// `yuv420p`).
    I420,
    /// 4:2:0, 10 bit, planar like [`PixelLayout::I420`], in 16-bit little-endian words with the value
    /// in the low 10 bits (FFmpeg's `yuv420p10le`).
    I420P10,
}

impl PixelLayout {
    /// Bits per sample value.
    pub fn bit_depth(self) -> u32 {
        match self {
            PixelLayout::Nv12 | PixelLayout::Yuv444 | PixelLayout::I420 => 8,
            PixelLayout::P010 | PixelLayout::Yuv444P10 | PixelLayout::I420P10 => 10,
        }
    }

    /// Bytes per sample (one component).
    pub fn bytes_per_sample(self) -> u32 {
        if self.bit_depth() > 8 { 2 } else { 1 }
    }

    /// True for 4:2:0 (chroma at half width and height).
    pub fn is_subsampled(self) -> bool {
        matches!(
            self,
            PixelLayout::Nv12 | PixelLayout::P010 | PixelLayout::I420 | PixelLayout::I420P10
        )
    }

    /// True when Cb and Cr are interleaved in one plane (NV12, P010).
    pub fn is_interleaved(self) -> bool {
        matches!(self, PixelLayout::Nv12 | PixelLayout::P010)
    }

    /// Number of planes: 2 for NV12/P010, 3 for the planar layouts.
    pub fn plane_count(self) -> usize {
        if self.is_interleaved() { 2 } else { 3 }
    }

    /// Right shift that brings a stored word down to its value.
    pub(crate) fn shift(self) -> u32 {
        match self {
            PixelLayout::P010 => 6,
            _ => 0,
        }
    }

    /// Width, height and components per texel of plane `index` for a `width` x `height` frame.
    pub fn plane_size(self, index: usize, width: u32, height: u32) -> (u32, u32, u32) {
        let comps = if self.is_interleaved() { 2 } else { 1 };
        match (self.is_subsampled(), index) {
            (_, 0) => (width, height, 1),
            (true, _) => (width.div_ceil(2), height.div_ceil(2), comps),
            (false, _) => (width, height, 1),
        }
    }
}

/// One plane: its bytes and the distance in bytes from one row to the next.
#[derive(Clone, Copy, Debug)]
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub stride: u32,
}

/// A frame to present. `planes` holds [`PixelLayout::plane_count`] planes in order (Y, then CbCr or Cb,
/// Cr).
#[derive(Clone, Copy, Debug)]
pub struct YuvFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub layout: PixelLayout,
    pub matrix: ColorMatrix,
    pub range: ColorRange,
    pub planes: &'a [Plane<'a>],
}

/// Why a frame cannot be presented.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FrameError {
    #[error("frame has {got} planes, {layout:?} needs {want}")]
    PlaneCount {
        layout: PixelLayout,
        got: usize,
        want: usize,
    },
    #[error("plane {plane} is too small: {got} bytes, needs {want}")]
    PlaneTooSmall {
        plane: usize,
        got: usize,
        want: usize,
    },
    #[error("plane {plane} stride {stride} is shorter than a row of {row} bytes")]
    StrideTooShort { plane: usize, stride: u32, row: u32 },
    #[error("frame is empty ({width}x{height})")]
    Empty { width: u32, height: u32 },
}

impl YuvFrame<'_> {
    /// Checks that the planes hold enough bytes for the frame's size and layout.
    pub fn validate(&self) -> Result<(), FrameError> {
        if self.width == 0 || self.height == 0 {
            return Err(FrameError::Empty {
                width: self.width,
                height: self.height,
            });
        }
        let want = self.layout.plane_count();
        if self.planes.len() != want {
            return Err(FrameError::PlaneCount {
                layout: self.layout,
                got: self.planes.len(),
                want,
            });
        }
        for (i, plane) in self.planes.iter().enumerate() {
            let (w, h, comps) = self.layout.plane_size(i, self.width, self.height);
            let row = w * comps * self.layout.bytes_per_sample();
            if plane.stride < row {
                return Err(FrameError::StrideTooShort {
                    plane: i,
                    stride: plane.stride,
                    row,
                });
            }
            let need = (h as usize - 1) * plane.stride as usize + row as usize;
            if plane.data.len() < need {
                return Err(FrameError::PlaneTooSmall {
                    plane: i,
                    got: plane.data.len(),
                    want: need,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_catches_short_planes() {
        let y = vec![0u8; 4 * 4];
        let uv = vec![0u8; 4 * 2 - 1];
        let planes = [
            Plane {
                data: &y,
                stride: 4,
            },
            Plane {
                data: &uv,
                stride: 4,
            },
        ];
        let frame = YuvFrame {
            width: 4,
            height: 4,
            layout: PixelLayout::Nv12,
            matrix: ColorMatrix::Bt709,
            range: ColorRange::Limited,
            planes: &planes,
        };
        assert_eq!(
            frame.validate(),
            Err(FrameError::PlaneTooSmall {
                plane: 1,
                got: 7,
                want: 8
            })
        );
    }

    #[test]
    fn odd_sizes_round_chroma_up() {
        assert_eq!(PixelLayout::P010.plane_size(1, 5, 3), (3, 2, 2));
        assert_eq!(PixelLayout::Yuv444.plane_size(2, 5, 3), (5, 3, 1));
        assert_eq!(PixelLayout::I420.plane_size(1, 5, 3), (3, 2, 1));
        assert_eq!(PixelLayout::I420P10.plane_size(2, 5, 3), (3, 2, 1));
    }

    #[test]
    fn planar_420_has_three_planes() {
        for layout in [PixelLayout::I420, PixelLayout::I420P10] {
            assert_eq!(layout.plane_count(), 3);
            assert!(layout.is_subsampled());
            assert!(!layout.is_interleaved());
            assert_eq!(layout.shift(), 0);
        }
        assert_eq!(PixelLayout::I420.bytes_per_sample(), 1);
        assert_eq!(PixelLayout::I420P10.bytes_per_sample(), 2);
        assert_eq!(PixelLayout::I420P10.bit_depth(), 10);
    }
}
