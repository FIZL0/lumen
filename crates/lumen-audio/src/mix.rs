//! Fitting the stream's channels to the output device's: surround to stereo or mono downmix, and
//! placing stereo on the front pair of a surround device.

/// -3 dB, the usual weight for centre and surround channels in a stereo downmix.
const M3DB: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Converts interleaved `src` with `src_ch` channels into interleaved `dst` with `dst_ch`
/// channels. Both hold the same number of frames (`dst` may be shorter; extra frames are ignored).
/// Channel order is [`crate::CHANNEL_ORDER`].
pub fn remix(src: &[f32], src_ch: usize, dst: &mut [f32], dst_ch: usize) {
    if src_ch == dst_ch {
        let n = src.len().min(dst.len());
        dst[..n].copy_from_slice(&src[..n]);
        return;
    }
    for (s, d) in src.chunks_exact(src_ch).zip(dst.chunks_exact_mut(dst_ch)) {
        let (l, r) = to_stereo(s);
        match dst_ch {
            1 => d[0] = 0.5 * (l + r),
            2 => {
                d[0] = l;
                d[1] = r;
            }
            _ => {
                d.fill(0.0);
                if src_ch <= 2 {
                    d[0] = l;
                    d[1] = r;
                } else {
                    let n = src_ch.min(dst_ch);
                    d[..n].copy_from_slice(&s[..n]);
                }
            }
        }
    }
}

/// One frame to (left, right). LFE is left out, as in the common ITU downmix; the result is scaled
/// so a full-scale signal in every channel cannot clip.
fn to_stereo(s: &[f32]) -> (f32, f32) {
    match s.len() {
        1 => (s[0], s[0]),
        2 => (s[0], s[1]),
        n => {
            let c = s[2] * M3DB;
            let (mut l, mut r) = (s[0] + c, s[1] + c);
            let mut weight = 1.0 + M3DB;
            if n >= 6 {
                l += s[4] * M3DB;
                r += s[5] * M3DB;
                weight += M3DB;
            }
            if n >= 8 {
                l += s[6] * M3DB;
                r += s[7] * M3DB;
                weight += M3DB;
            }
            (l / weight, r / weight)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_layout_copies() {
        let mut d = [0.0; 4];
        remix(&[0.1, 0.2, 0.3, 0.4], 2, &mut d, 2);
        assert_eq!(d, [0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn surround_to_stereo_keeps_sides_apart_and_drops_lfe() {
        // FL only -> left only; LFE only -> silence; C -> both equally.
        let mut d = [0.0; 2];
        remix(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 6, &mut d, 2);
        assert!(d[0] > 0.0 && d[1] == 0.0);
        remix(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0], 6, &mut d, 2);
        assert_eq!(d, [0.0, 0.0]);
        remix(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 8, &mut d, 2);
        assert!(d[0] > 0.0 && (d[0] - d[1]).abs() < 1e-6);
    }

    #[test]
    fn full_scale_does_not_clip() {
        let mut d = [0.0; 2];
        remix(&[1.0; 8], 8, &mut d, 2);
        assert!(d[0] <= 1.0 + 1e-6 && d[1] <= 1.0 + 1e-6);
    }

    #[test]
    fn stereo_on_surround_device_uses_front_pair() {
        let mut d = [9.0; 6];
        remix(&[0.5, -0.5], 2, &mut d, 6);
        assert_eq!(d, [0.5, -0.5, 0.0, 0.0, 0.0, 0.0]);
    }
}
