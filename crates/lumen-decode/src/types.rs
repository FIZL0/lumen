//! What goes into a decoder and what comes out.

/// The video codec of the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}

/// Chroma subsampling of the decoded picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChromaFormat {
    /// 4:2:0: chroma at half width and half height.
    Yuv420,
    /// 4:4:4: chroma at full size.
    Yuv444,
}

/// The colour matrix the stream says it uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ColorSpace {
    Bt601,
    Bt709,
    Bt2020,
    /// The stream does not say; BT.709 is the usual guess for HD desktop streams.
    #[default]
    Unspecified,
}

/// Size and sample format of a decoded picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameFormat {
    pub width: u32,
    pub height: u32,
    pub chroma: ChromaFormat,
    /// 8 or 10.
    pub bit_depth: u8,
    pub color_space: ColorSpace,
    /// True for full ("PC") range, false for limited ("TV") range.
    pub full_range: bool,
}

/// One encoded picture: an Annex B access unit (start codes included), as the stream carries it.
#[derive(Clone, Copy, Debug)]
pub struct EncodedFrame<'a> {
    pub data: &'a [u8],
    /// Presentation timestamp, passed through to the decoded frame.
    pub pts: i64,
}

/// How a CPU frame's planes are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CpuLayout {
    /// 4:2:0, 8 bit, three planes Y, Cb, Cr.
    I420,
    /// 4:2:0, 10 bit in 16-bit little-endian words (low bits), three planes.
    I420P10,
    /// 4:2:0, 8 bit, Y plane then interleaved CbCr.
    Nv12,
    /// 4:2:0, 10 bit in the high bits of 16-bit little-endian words, Y then interleaved CbCr.
    P010,
    /// 4:4:4, 8 bit, three planes.
    I444,
    /// 4:4:4, 10 bit in 16-bit little-endian words (low bits), three planes.
    I444P10,
}

impl CpuLayout {
    /// Bytes per stored sample.
    pub fn bytes_per_sample(self) -> usize {
        match self {
            CpuLayout::I420 | CpuLayout::Nv12 | CpuLayout::I444 => 1,
            CpuLayout::I420P10 | CpuLayout::P010 | CpuLayout::I444P10 => 2,
        }
    }

    /// True when Cb and Cr share one interleaved plane.
    pub fn is_semi_planar(self) -> bool {
        matches!(self, CpuLayout::Nv12 | CpuLayout::P010)
    }
}

/// One plane of a CPU frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuPlane {
    pub data: Vec<u8>,
    /// Bytes from one row to the next.
    pub stride: usize,
    /// Size of the plane in samples (for an interleaved CbCr plane, in CbCr pairs).
    pub width: u32,
    pub height: u32,
}

/// A decoded picture in CPU memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuFrame {
    pub format: FrameFormat,
    pub layout: CpuLayout,
    pub planes: Vec<CpuPlane>,
    pub pts: Option<i64>,
}

impl CpuFrame {
    /// The value of component `component` (0 = Y, 1 = Cb, 2 = Cr) at plane position (`x`, `y`),
    /// in plane coordinates (half size for 4:2:0 chroma), shifted down to its bit depth.
    pub fn sample(&self, component: usize, x: u32, y: u32) -> u16 {
        let (plane, index) = match (self.layout.is_semi_planar(), component) {
            (_, 0) => (0, 0),
            (true, c) => (1, c - 1),
            (false, c) => (c, 0),
        };
        let p = &self.planes[plane];
        let per = if self.layout.is_semi_planar() && plane == 1 {
            2
        } else {
            1
        };
        let bps = self.layout.bytes_per_sample();
        let off = y as usize * p.stride + (x as usize * per + index) * bps;
        match bps {
            1 => u16::from(p.data[off]),
            _ => {
                let v = u16::from_le_bytes([p.data[off], p.data[off + 1]]);
                if self.layout == CpuLayout::P010 {
                    v >> 6
                } else {
                    v
                }
            }
        }
    }
}

/// Which hardware surface a GPU frame lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    Vaapi,
    D3d11,
    VideoToolbox,
    MediaCodec,
}

/// A raw handle to a hardware surface, for zero-copy import by a renderer. Valid while the
/// [`GpuFrame`] it came from is alive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawSurface {
    /// A `VASurfaceID`.
    Vaapi { surface_id: u32 },
    /// An `ID3D11Texture2D*` and the array slice the picture is in.
    D3d11 {
        texture: *mut std::ffi::c_void,
        array_index: usize,
    },
    /// A `CVPixelBufferRef` (VideoToolbox, macOS and iOS), not retained for the caller.
    CvPixelBuffer(*mut std::ffi::c_void),
}

/// A decoded picture that stays in a hardware surface.
pub trait HardwareFrame: Send {
    fn kind(&self) -> SurfaceKind;
    /// The surface handle, when the backend exposes one.
    fn raw_surface(&self) -> Option<RawSurface>;
    /// Copies the picture to CPU memory.
    fn download(&self) -> Result<CpuFrame, crate::DecodeError>;
}

/// A decoded picture on the GPU.
pub struct GpuFrame {
    pub format: FrameFormat,
    pub pts: Option<i64>,
    pub surface: Box<dyn HardwareFrame>,
}

impl std::fmt::Debug for GpuFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuFrame")
            .field("format", &self.format)
            .field("pts", &self.pts)
            .field("kind", &self.surface.kind())
            .finish()
    }
}

/// What a decoder gives back: a picture in CPU memory or in a GPU surface.
#[derive(Debug)]
pub enum DecodedFrame {
    Cpu(CpuFrame),
    Gpu(GpuFrame),
}

impl DecodedFrame {
    pub fn format(&self) -> FrameFormat {
        match self {
            DecodedFrame::Cpu(f) => f.format,
            DecodedFrame::Gpu(f) => f.format,
        }
    }

    /// The picture in CPU memory, downloading it from the GPU if needed.
    pub fn into_cpu(self) -> Result<CpuFrame, crate::DecodeError> {
        match self {
            DecodedFrame::Cpu(f) => Ok(f),
            DecodedFrame::Gpu(f) => f.surface.download(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(layout: CpuLayout, planes: Vec<CpuPlane>) -> CpuFrame {
        CpuFrame {
            format: FrameFormat {
                width: 2,
                height: 2,
                chroma: ChromaFormat::Yuv420,
                bit_depth: 10,
                color_space: ColorSpace::Bt709,
                full_range: false,
            },
            layout,
            planes,
            pts: None,
        }
    }

    #[test]
    fn sample_reads_p010_interleaved_chroma() {
        let y = CpuPlane {
            data: vec![0; 8],
            stride: 4,
            width: 2,
            height: 2,
        };
        let uv = CpuPlane {
            data: [(100u16 << 6).to_le_bytes(), (900u16 << 6).to_le_bytes()].concat(),
            stride: 4,
            width: 1,
            height: 1,
        };
        let f = frame(CpuLayout::P010, vec![y, uv]);
        assert_eq!(f.sample(1, 0, 0), 100);
        assert_eq!(f.sample(2, 0, 0), 900);
    }

    #[test]
    fn sample_reads_planar_with_stride() {
        let y = CpuPlane {
            data: vec![1, 2, 0, 0, 3, 4, 0, 0],
            stride: 4,
            width: 2,
            height: 2,
        };
        let u = CpuPlane {
            data: vec![5],
            stride: 1,
            width: 1,
            height: 1,
        };
        let v = CpuPlane {
            data: vec![6],
            stride: 1,
            width: 1,
            height: 1,
        };
        let f = frame(CpuLayout::I420, vec![y, u, v]);
        assert_eq!(f.sample(0, 1, 1), 4);
        assert_eq!(f.sample(2, 0, 0), 6);
    }
}
