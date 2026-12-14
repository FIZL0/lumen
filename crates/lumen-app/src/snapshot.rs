//! One decoded frame as a picture: RGB pixels, whether the picture is blank, and a PNG file. The live check
//! saves one so a person (or the check itself) can see the Stream showed the Host's desktop.

use std::path::Path;

use lumen_decode::{ColorSpace, CpuFrame, CpuLayout};
use lumen_render::{ColorMatrix, ColorRange, ConversionMatrix};

/// A picture as 8-bit RGB, row after row, three bytes a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbPicture {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbPicture {
    /// The pixel at (`x`, `y`).
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }
}

/// The frame's pixels in RGB, with the frame's own colour matrix and range.
pub fn to_rgb(frame: &CpuFrame) -> RgbPicture {
    let f = frame.format;
    let matrix = match f.color_space {
        ColorSpace::Bt601 => ColorMatrix::Bt601,
        _ => ColorMatrix::Bt709,
    };
    let range = if f.full_range {
        ColorRange::Full
    } else {
        ColorRange::Limited
    };
    let convert = ConversionMatrix::new(matrix, range, u32::from(f.bit_depth));
    let half = matches!(
        frame.layout,
        CpuLayout::I420 | CpuLayout::I420P10 | CpuLayout::Nv12 | CpuLayout::P010
    );
    let mut data = Vec::with_capacity(f.width as usize * f.height as usize * 3);
    for y in 0..f.height {
        for x in 0..f.width {
            let (cx, cy) = if half { (x / 2, y / 2) } else { (x, y) };
            let rgb = convert.apply(
                frame.sample(0, x, y),
                frame.sample(1, cx, cy),
                frame.sample(2, cx, cy),
            );
            data.extend(rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    RgbPicture {
        width: f.width,
        height: f.height,
        data,
    }
}

/// The spread of brightness in the picture: the standard deviation of the pixels' luma, 0 to 255.
pub fn luma_spread(picture: &RgbPicture) -> f64 {
    let n = (picture.width as usize * picture.height as usize).max(1) as f64;
    let (mut sum, mut sum_sq) = (0.0f64, 0.0f64);
    for px in picture.data.as_chunks::<3>().0 {
        let l = 0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
        sum += l;
        sum_sq += l * l;
    }
    let mean = sum / n;
    (sum_sq / n - mean * mean).max(0.0).sqrt()
}

/// A spread below this is one flat colour (black, green or grey), give or take encoder noise.
pub const BLANK_SPREAD: f64 = 2.0;

/// True when the picture is one flat colour: no desktop, window or text on it.
pub fn is_blank(picture: &RgbPicture) -> bool {
    luma_spread(picture) < BLANK_SPREAD
}

/// Writes the picture as an 8-bit RGB PNG file, making its folder when needed.
pub fn write_png(picture: &RgbPicture, path: &Path) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    }
    let file = std::fs::File::create(path).map_err(|e| fail(&e))?;
    let mut encoder =
        png::Encoder::new(std::io::BufWriter::new(file), picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
    writer
        .write_image_data(&picture.data)
        .map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))
}
