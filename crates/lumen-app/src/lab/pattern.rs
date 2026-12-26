//! The fake Hosts' Stream picture: a test pattern coded as H.264 with no encoder at all, at the size the Client asks
//! for.
//!
//! Every frame is an IDR frame, Constrained Baseline, CAVLC, one slice. The picture is two bands, each the same in
//! every one of its pixel rows, so only the first macroblock row of a band is written as raw samples (I_PCM, H.264
//! section 7.3.5) and the rows below it copy the samples above them (Intra_16x16 vertical prediction, no residual).
//! Any H.264 decoder shows the samples exactly, and a frame stays small enough to send at a desktop's size.
//!
//! The bands are colour bars with a white bar that sweeps across them, and a row of blocks that counts the frames,
//! so a person sees the Stream is live.

/// The longest side the pattern is coded at, in pixels: the most lumen asks a Host for.
const MAX_SIDE: u32 = 8192;

/// Writes bits most significant first, and Exp-Golomb codes.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    /// Bits used in the last byte (0 when it is full or there is none).
    used: u8,
}

impl Bits {
    fn bit(&mut self, on: bool) {
        if self.used == 0 {
            self.bytes.push(0);
        }
        if on {
            *self.bytes.last_mut().unwrap() |= 0x80 >> self.used;
        }
        self.used = (self.used + 1) % 8;
    }

    fn bits(&mut self, value: u32, count: u8) {
        for i in (0..count).rev() {
            self.bit(value >> i & 1 != 0);
        }
    }

    /// ue(v).
    fn ue(&mut self, value: u32) {
        let v = value + 1;
        let len = 32 - v.leading_zeros() as u8;
        self.bits(0, len - 1);
        self.bits(v, len);
    }

    /// se(v).
    fn se(&mut self, value: i32) {
        let mapped = if value > 0 { 2 * value as u32 - 1 } else { (-2 * value) as u32 };
        self.ue(mapped);
    }

    /// Zero bits up to the next byte.
    fn align_zero(&mut self) {
        self.used = 0;
    }

    /// Whole bytes, at a byte boundary.
    fn bytes(&mut self, data: &[u8]) {
        debug_assert_eq!(self.used, 0);
        self.bytes.extend_from_slice(data);
    }

    /// rbsp_trailing_bits: a one, then zeros to the byte.
    fn trailing(mut self) -> Vec<u8> {
        self.bit(true);
        self.align_zero();
        self.bytes
    }
}

/// One NAL unit with its start code, emulation prevention bytes added.
fn nal(out: &mut Vec<u8>, header: u8, rbsp: &[u8]) {
    out.extend_from_slice(&[0, 0, 0, 1, header]);
    let mut zeros = 0;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        out.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
}

/// The first of levels 4.2, 5.1 and 5.2 that allows `columns` x `rows` macroblocks at `fps` (H.264 table A-1), else
/// 6.2, the highest there is.
fn level(columns: u32, rows: u32, fps: u32) -> u32 {
    // level_idc, the most macroblocks a frame and the most a second.
    const LEVELS: [(u32, u32, u32); 3] = [(42, 8_704, 522_240), (51, 36_864, 983_040), (52, 36_864, 2_073_600)];
    let frame = columns * rows;
    LEVELS
        .iter()
        .find(|&&(_, max_frame, max_second)| {
            // A side may be at most sqrt(8 * the most macroblocks a frame).
            frame <= max_frame && frame * fps <= max_second && columns.max(rows).pow(2) <= 8 * max_frame
        })
        .map_or(62, |l| l.0)
}

fn sps(columns: u32, rows: u32, fps: u32) -> Vec<u8> {
    let mut b = Bits::default();
    b.bits(66, 8); // profile_idc: Baseline
    b.bits(0b1100_0000, 8); // constraint_set0 and set1: Constrained Baseline
    b.bits(level(columns, rows, fps), 8); // level_idc
    b.ue(0); // seq_parameter_set_id
    b.ue(0); // log2_max_frame_num_minus4
    b.ue(2); // pic_order_cnt_type: output order is decode order
    b.ue(1); // max_num_ref_frames
    b.bit(false); // gaps_in_frame_num_value_allowed_flag
    b.ue(columns - 1);
    b.ue(rows - 1);
    b.bit(true); // frame_mbs_only_flag
    b.bit(true); // direct_8x8_inference_flag
    b.bit(false); // frame_cropping_flag
    b.bit(false); // vui_parameters_present_flag
    b.trailing()
}

fn pps() -> Vec<u8> {
    let mut b = Bits::default();
    b.ue(0); // pic_parameter_set_id
    b.ue(0); // seq_parameter_set_id
    b.bit(false); // entropy_coding_mode_flag: CAVLC
    b.bit(false); // bottom_field_pic_order_in_frame_present_flag
    b.ue(0); // num_slice_groups_minus1
    b.ue(0); // num_ref_idx_l0_default_active_minus1
    b.ue(0); // num_ref_idx_l1_default_active_minus1
    b.bit(false); // weighted_pred_flag
    b.bits(0, 2); // weighted_bipred_idc
    b.se(0); // pic_init_qp_minus26
    b.se(0); // pic_init_qs_minus26
    b.se(0); // chroma_qp_index_offset
    b.bit(true); // deblocking_filter_control_present_flag
    b.bit(false); // constrained_intra_pred_flag
    b.bit(false); // redundant_pic_cnt_present_flag
    b.trailing()
}

/// BT.601 limited range, as an H.264 stream with no colour information is shown.
fn to_yuv([r, g, b]: [u8; 3]) -> (u8, u8, u8) {
    let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
    let y = 16.0 + (65.481 * r + 128.553 * g + 24.966 * b) / 255.0;
    let u = 128.0 + (-37.797 * r - 74.203 * g + 112.0 * b) / 255.0;
    let v = 128.0 + (112.0 * r - 93.786 * g - 18.214 * b) / 255.0;
    let c = |x: f32| x.round().clamp(16.0, 240.0) as u8;
    (c(y), c(u), c(v))
}

/// The colour bars, left to right.
pub const BARS: [[u8; 3]; 7] = [
    [191, 191, 191],
    [191, 191, 0],
    [0, 191, 191],
    [0, 191, 0],
    [191, 0, 191],
    [191, 0, 0],
    [0, 0, 191],
];

/// The test pattern at one size and frame rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pattern {
    width: u32,
    height: u32,
    fps: u32,
}

impl Pattern {
    /// The pattern for a Client that asks for `width` x `height` at `fps`: each side rounded up to whole macroblocks
    /// (16 pixels).
    pub fn new(width: u32, height: u32, fps: u32) -> Pattern {
        let side = |v: u32| v.clamp(16, MAX_SIDE).next_multiple_of(16);
        Pattern {
            width: side(width),
            height: side(height),
            fps: fps.clamp(1, 240),
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Where the counter starts, below the bars: three quarters down, at a macroblock row.
    pub fn counter_top(&self) -> u32 {
        self.height / 16 * 3 / 4 * 16
    }

    /// The colour of pixel (`x`, `y`) in frame `frame`.
    pub fn pixel(&self, frame: u32, x: u32, y: u32) -> [u8; 3] {
        let width = self.width;
        if y >= self.counter_top() {
            // The counter: 16 blocks of the frame number in binary, white for a one.
            let block = width / 16;
            let on = frame >> (15 - x / block) & 1 != 0;
            return if x % block < 2 {
                [16, 16, 16]
            } else if on {
                [235, 235, 235]
            } else {
                [40, 40, 48]
            };
        }
        // The sweeping bar: a 32nd of the width, and it crosses in about 2 s at 60 fps at any size.
        let sweep = (u64::from(frame) * u64::from(width) / 128 % u64::from(width)) as u32;
        if (sweep..sweep + (width / 32).max(2)).contains(&x) {
            return [255, 255, 255];
        }
        BARS[(x * BARS.len() as u32 / width) as usize]
    }

    /// The macroblock row at `y` as raw samples, for a band whose pixel rows are all the same.
    fn pcm_row(&self, b: &mut Bits, frame: u32, y: u32) {
        let row: Vec<(u8, u8, u8)> = (0..self.width).map(|x| to_yuv(self.pixel(frame, x, y))).collect();
        for mb in row.chunks_exact(16) {
            b.ue(25); // mb_type: I_PCM
            b.align_zero(); // pcm_alignment_zero_bit
            let luma: [u8; 16] = std::array::from_fn(|x| mb[x].0);
            let u: [u8; 8] = std::array::from_fn(|x| mb[x * 2].1);
            let v: [u8; 8] = std::array::from_fn(|x| mb[x * 2].2);
            for _ in 0..16 {
                b.bytes(&luma);
            }
            for plane in [u, v] {
                for _ in 0..8 {
                    b.bytes(&plane);
                }
            }
        }
    }

    /// A macroblock row that repeats the pixel row above it. `below_pcm`: the row above is raw samples.
    fn copied_row(&self, b: &mut Bits, below_pcm: bool) {
        for _ in 0..self.width / 16 {
            b.ue(1); // mb_type: I_16x16_0_0_0, vertical prediction and no AC or chroma residual
            b.ue(2); // intra_chroma_pred_mode: vertical
            b.se(0); // mb_qp_delta
            // The luma DC block's coeff_token for no coefficients. Its code depends on the blocks beside it: I_PCM
            // counts as 16 coefficients (nC is 8 or more), a copied macroblock as none (nC is 0).
            if below_pcm {
                b.bits(0b00_0011, 6);
            } else {
                b.bit(true);
            }
        }
    }

    /// Frame `frame` as one Annex B access unit: SPS, PPS and an IDR slice.
    pub fn frame(&self, frame: u32) -> Vec<u8> {
        let (columns, rows) = (self.width / 16, self.height / 16);
        let mut b = Bits::default();
        b.ue(0); // first_mb_in_slice
        b.ue(7); // slice_type: I, and every slice of the picture is
        b.ue(0); // pic_parameter_set_id
        b.bits(0, 4); // frame_num
        b.ue(frame % 2); // idr_pic_id: two IDR frames in a row must differ
        b.bit(false); // no_output_of_prior_pics_flag
        b.bit(false); // long_term_reference_flag
        b.se(0); // slice_qp_delta
        b.ue(1); // disable_deblocking_filter_idc: off
        let counter = self.counter_top() / 16;
        for row in 0..rows {
            if row == 0 || row == counter {
                self.pcm_row(&mut b, frame, row * 16);
            } else {
                self.copied_row(&mut b, row == 1 || row == counter + 1);
            }
        }
        let slice = b.trailing();
        let mut out = Vec::with_capacity(slice.len() + 64);
        nal(&mut out, 0x67, &sps(columns, rows, self.fps));
        nal(&mut out, 0x68, &pps());
        nal(&mut out, 0x65, &slice);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_golomb_codes() {
        let mut b = Bits::default();
        b.ue(0); // 1
        b.ue(1); // 010
        b.ue(4); // 00101
        b.se(-1); // ue(2): 011
        assert_eq!(b.trailing(), vec![0b1010_0010, 0b1011_1000]);
    }

    #[test]
    fn emulation_prevention_breaks_start_codes() {
        let mut out = Vec::new();
        nal(&mut out, 0x65, &[0, 0, 1, 0, 0, 0, 5]);
        assert_eq!(out, vec![0, 0, 0, 1, 0x65, 0, 0, 3, 1, 0, 0, 3, 0, 5]);
    }

    #[test]
    fn a_frame_has_parameter_sets_and_an_idr_slice() {
        let f = Pattern::new(1280, 800, 60).frame(3);
        assert!(f.starts_with(&[0, 0, 0, 1, 0x67, 66]));
        let types: Vec<u8> = f.windows(4).filter(|w| w[..3] == [0, 0, 1]).map(|w| w[3] & 0x1f).collect();
        assert_eq!(types, vec![7, 8, 5]);
        // Two macroblock rows of raw samples, and little else.
        let raw = 2 * 1280 * 16 * 3 / 2;
        assert!((raw..raw * 5 / 4).contains(&f.len()), "{} bytes", f.len());
    }

    #[test]
    fn sides_are_rounded_up_to_whole_macroblocks() {
        let size = |w, h| {
            let p = Pattern::new(w, h, 60);
            (p.width(), p.height())
        };
        assert_eq!(size(392, 852), (400, 864));
        assert_eq!(size(1280, 800), (1280, 800));
        assert_eq!(size(0, u32::MAX), (16, 8192));
    }

    #[test]
    fn the_level_allows_the_size_and_frame_rate() {
        assert_eq!(level(80, 50, 60), 42);
        assert_eq!(level(160, 100, 60), 51);
        assert_eq!(level(160, 100, 120), 52);
        assert_eq!(level(512, 512, 60), 62);
    }
}
