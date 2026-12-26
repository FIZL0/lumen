//! The fake Hosts' Stream picture: a test pattern coded as H.264 with no encoder at all.
//!
//! Every frame is an IDR frame whose macroblocks are all I_PCM: the raw 8-bit samples written straight into the
//! bitstream (H.264 section 7.3.5), so any H.264 decoder shows them exactly. Constrained Baseline, CAVLC, one
//! slice per frame. The picture is colour bars with a white bar that sweeps across them and a row of blocks that
//! counts the frames, so a person sees the Stream is live.

/// The pattern's size in pixels: whole macroblocks, 16:9.
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 288;

const MB_COLUMNS: u32 = WIDTH / 16;
const MB_ROWS: u32 = HEIGHT / 16;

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

fn sps() -> Vec<u8> {
    let mut b = Bits::default();
    b.bits(66, 8); // profile_idc: Baseline
    b.bits(0b1100_0000, 8); // constraint_set0 and set1: Constrained Baseline
    b.bits(42, 8); // level_idc 4.2: I_PCM frames are big
    b.ue(0); // seq_parameter_set_id
    b.ue(0); // log2_max_frame_num_minus4
    b.ue(2); // pic_order_cnt_type: output order is decode order
    b.ue(1); // max_num_ref_frames
    b.bit(false); // gaps_in_frame_num_value_allowed_flag
    b.ue(MB_COLUMNS - 1);
    b.ue(MB_ROWS - 1);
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

/// A picture in 8-bit YUV 4:2:0, limited range.
pub struct Yuv {
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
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

/// The colour of pixel (`x`, `y`) in frame `frame`.
pub fn pixel(frame: u32, x: u32, y: u32) -> [u8; 3] {
    // The sweeping bar: 16 pixels wide, 4 pixels a frame, so it crosses in about 2 s at 60 fps.
    let sweep = (frame * 4) % WIDTH;
    if y < HEIGHT * 3 / 4 && x >= sweep && x < sweep + 16 {
        return [255, 255, 255];
    }
    if y >= HEIGHT * 3 / 4 {
        // The counter: 16 blocks of the frame number in binary, white for a one.
        let bit = x * 16 / WIDTH;
        let on = frame >> (15 - bit) & 1 != 0;
        let edge = x % (WIDTH / 16) < 2;
        return if edge {
            [16, 16, 16]
        } else if on {
            [235, 235, 235]
        } else {
            [40, 40, 48]
        };
    }
    BARS[(x * BARS.len() as u32 / WIDTH) as usize]
}

/// Frame `frame` of the pattern.
pub fn picture(frame: u32) -> Yuv {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let mut out = Yuv {
        y: vec![0; w * h],
        u: vec![0; w * h / 4],
        v: vec![0; w * h / 4],
    };
    // The pattern has two kinds of rows, the bars' and the counter's: each is worked out once.
    let row = |y: usize| -> Vec<(u8, u8, u8)> { (0..w).map(|x| to_yuv(pixel(frame, x as u32, y as u32))).collect() };
    let (bars, counter) = (row(0), row(h - 1));
    for y in 0..h {
        let r = if y < h * 3 / 4 { &bars } else { &counter };
        for (x, &(luma, u, v)) in r.iter().enumerate() {
            out.y[y * w + x] = luma;
            if x % 2 == 0 && y % 2 == 0 {
                out.u[(y / 2) * (w / 2) + x / 2] = u;
                out.v[(y / 2) * (w / 2) + x / 2] = v;
            }
        }
    }
    out
}

/// Frame `frame` as one Annex B access unit: SPS, PPS and an IDR slice of I_PCM macroblocks.
pub fn frame(frame: u32) -> Vec<u8> {
    let picture = picture(frame);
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
    let w = WIDTH as usize;
    for mby in 0..MB_ROWS as usize {
        for mbx in 0..MB_COLUMNS as usize {
            b.ue(25); // mb_type: I_PCM
            b.align_zero(); // pcm_alignment_zero_bit
            for row in 0..16 {
                let at = (mby * 16 + row) * w + mbx * 16;
                b.bytes(&picture.y[at..at + 16]);
            }
            for plane in [&picture.u, &picture.v] {
                for row in 0..8 {
                    let at = (mby * 8 + row) * (w / 2) + mbx * 8;
                    b.bytes(&plane[at..at + 8]);
                }
            }
        }
    }
    let slice = b.trailing();
    let mut out = Vec::with_capacity(slice.len() + 64);
    nal(&mut out, 0x67, &sps());
    nal(&mut out, 0x68, &pps());
    nal(&mut out, 0x65, &slice);
    out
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
        let f = frame(3);
        assert!(f.starts_with(&[0, 0, 0, 1, 0x67, 66]));
        let types: Vec<u8> = f.windows(4).filter(|w| w[..3] == [0, 0, 1]).map(|w| w[3] & 0x1f).collect();
        assert_eq!(types, vec![7, 8, 5]);
        // Raw samples: about 1.5 bytes a pixel.
        assert!(f.len() > (WIDTH * HEIGHT * 3 / 2) as usize);
    }
}
