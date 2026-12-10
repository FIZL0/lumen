//! YUV to RGB colour conversion: the matrix (BT.601 or BT.709) and the code range (limited or full).
//!
//! The conversion is one affine 3x4 matrix that takes raw integer codes `[Y, Cb, Cr, 1]` straight to
//! non-linear R'G'B' in `0.0..=1.0`. The shader applies it per pixel; [`yuv_to_rgb`] applies the same
//! matrix on the CPU for tests and for anything that needs a reference value.

/// Which colour matrix the host encoded with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ColorMatrix {
    /// ITU-R BT.601 (SD). Sunshine sends it when the client asks for SD colour.
    Bt601,
    /// ITU-R BT.709 (HD). The usual choice for a desktop stream.
    #[default]
    Bt709,
}

impl ColorMatrix {
    /// The luma weights `(Kr, Kb)`; `Kg = 1 - Kr - Kb`.
    pub fn kr_kb(self) -> (f64, f64) {
        match self {
            ColorMatrix::Bt601 => (0.299, 0.114),
            ColorMatrix::Bt709 => (0.2126, 0.0722),
        }
    }
}

/// Whether codes use the whole range or the "studio" range (16..=235 luma, 16..=240 chroma at 8 bit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ColorRange {
    /// Limited (studio, "TV") range.
    #[default]
    Limited,
    /// Full ("PC") range.
    Full,
}

/// An affine 3x4 matrix: `rgb[i] = rows[i][0]*Y + rows[i][1]*Cb + rows[i][2]*Cr + rows[i][3]`, with
/// `Y`, `Cb` and `Cr` the raw integer codes at `bit_depth` bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConversionMatrix {
    /// One row per output channel: R, G, B.
    pub rows: [[f32; 4]; 3],
}

impl ConversionMatrix {
    /// The matrix for codes of `bit_depth` bits (8 or 10 in practice).
    pub fn new(matrix: ColorMatrix, range: ColorRange, bit_depth: u32) -> Self {
        let (kr, kb) = matrix.kr_kb();
        let kg = 1.0 - kr - kb;
        let step = f64::from(1u32 << (bit_depth - 8));
        let max = f64::from((1u32 << bit_depth) - 1);
        // Normalised Y' = (code - y_off) * y_scale, C = (code - c_off) * c_scale (C in -0.5..=0.5).
        let (y_off, y_scale, c_off, c_scale) = match range {
            ColorRange::Limited => (
                16.0 * step,
                1.0 / (219.0 * step),
                128.0 * step,
                1.0 / (224.0 * step),
            ),
            ColorRange::Full => (
                0.0,
                1.0 / max,
                f64::from(1u32 << (bit_depth - 1)),
                1.0 / max,
            ),
        };
        // R = Y + 2(1-Kr) Cr; B = Y + 2(1-Kb) Cb; G = Y - 2Kb(1-Kb)/Kg Cb - 2Kr(1-Kr)/Kg Cr.
        let r_cr = 2.0 * (1.0 - kr);
        let b_cb = 2.0 * (1.0 - kb);
        let g_cb = -2.0 * kb * (1.0 - kb) / kg;
        let g_cr = -2.0 * kr * (1.0 - kr) / kg;
        let row = |cb: f64, cr: f64| {
            let y = y_scale;
            let cbs = cb * c_scale;
            let crs = cr * c_scale;
            [
                y as f32,
                cbs as f32,
                crs as f32,
                (-y_off * y - c_off * cbs - c_off * crs) as f32,
            ]
        };
        ConversionMatrix {
            rows: [row(0.0, r_cr), row(g_cb, g_cr), row(b_cb, 0.0)],
        }
    }

    /// Applies the matrix to one pixel's codes and clamps to `0.0..=1.0`.
    pub fn apply(&self, y: u16, cb: u16, cr: u16) -> [f32; 3] {
        let v = [f32::from(y), f32::from(cb), f32::from(cr)];
        self.rows
            .map(|r| (r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3]).clamp(0.0, 1.0))
    }
}

/// CPU reference conversion of one pixel: non-linear R'G'B' in `0.0..=1.0`.
pub fn yuv_to_rgb(
    matrix: ColorMatrix,
    range: ColorRange,
    bit_depth: u32,
    y: u16,
    cb: u16,
    cr: u16,
) -> [f32; 3] {
    ConversionMatrix::new(matrix, range, bit_depth).apply(y, cb, cr)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.002)
    }

    #[test]
    fn limited_black_and_white() {
        for m in [ColorMatrix::Bt601, ColorMatrix::Bt709] {
            assert!(close(
                yuv_to_rgb(m, ColorRange::Limited, 8, 16, 128, 128),
                [0.0; 3]
            ));
            assert!(close(
                yuv_to_rgb(m, ColorRange::Limited, 8, 235, 128, 128),
                [1.0; 3]
            ));
            assert!(close(
                yuv_to_rgb(m, ColorRange::Limited, 10, 64, 512, 512),
                [0.0; 3]
            ));
            assert!(close(
                yuv_to_rgb(m, ColorRange::Limited, 10, 940, 512, 512),
                [1.0; 3]
            ));
        }
    }

    #[test]
    fn full_black_and_white() {
        for m in [ColorMatrix::Bt601, ColorMatrix::Bt709] {
            assert!(close(
                yuv_to_rgb(m, ColorRange::Full, 8, 0, 128, 128),
                [0.0; 3]
            ));
            assert!(close(
                yuv_to_rgb(m, ColorRange::Full, 8, 255, 128, 128),
                [1.0; 3]
            ));
        }
    }

    #[test]
    fn bt709_limited_red() {
        // BT.709 limited 8-bit red is Y=63, Cb=102, Cr=240.
        let rgb = yuv_to_rgb(ColorMatrix::Bt709, ColorRange::Limited, 8, 63, 102, 240);
        assert!(
            (rgb[0] - 1.0).abs() < 0.01 && rgb[1] < 0.01 && rgb[2] < 0.01,
            "{rgb:?}"
        );
    }

    #[test]
    fn bt601_limited_red() {
        // BT.601 limited 8-bit red is Y=81, Cb=90, Cr=240.
        let rgb = yuv_to_rgb(ColorMatrix::Bt601, ColorRange::Limited, 8, 81, 90, 240);
        assert!(
            (rgb[0] - 1.0).abs() < 0.01 && rgb[1] < 0.01 && rgb[2] < 0.01,
            "{rgb:?}"
        );
    }
}
