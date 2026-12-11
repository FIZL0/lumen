//! Reading decoded audio at a speed a fraction away from 1, to follow clock drift without
//! skipping or repeating whole packets. Linear interpolation: at the tiny changes used (well under
//! 1 %) it is inaudible, and at exactly 1 it copies samples unchanged.

use std::collections::VecDeque;

/// A read position into interleaved samples, in frames, that moves `rate` frames per frame out.
#[derive(Debug, Default)]
pub struct RateReader {
    /// Fraction of a frame past the front of the queue.
    pos: f64,
}

impl RateReader {
    /// Frames of `queue` the next `out_frames` frames at `rate` need.
    pub fn needed(&self, out_frames: usize, rate: f64) -> usize {
        if out_frames == 0 {
            return 0;
        }
        let last = self.pos + (out_frames - 1) as f64 * rate;
        last.floor() as usize + 1 + usize::from(last.fract() > 0.0)
    }

    /// Frames of `queue` still to be played, counting the part already passed.
    pub fn remaining(&self, queued_frames: usize) -> f64 {
        queued_frames as f64 - self.pos
    }

    /// Writes frames from `queue` (with `ch` channels) into `out` at `rate`, consuming what has been
    /// passed. Stops early when the queue runs out; returns the samples written.
    pub fn read(
        &mut self,
        queue: &mut VecDeque<f32>,
        ch: usize,
        out: &mut [f32],
        rate: f64,
    ) -> usize {
        let frames = queue.len() / ch;
        let mut written = 0;
        for o in out.chunks_exact_mut(ch) {
            let i = self.pos.floor() as usize;
            if i >= frames {
                break;
            }
            let frac = (self.pos - i as f64) as f32;
            let j = if frac > 0.0 && i + 1 < frames {
                i + 1
            } else {
                i
            };
            for (c, v) in o.iter_mut().enumerate() {
                let a = queue[i * ch + c];
                let b = queue[j * ch + c];
                *v = a + (b - a) * frac;
            }
            written += ch;
            self.pos += rate;
        }
        let used = (self.pos.floor() as usize).min(frames);
        queue.drain(..used * ch);
        self.pos -= used as f64;
        written
    }

    pub fn reset(&mut self) {
        self.pos = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_one_copies() {
        let mut q: VecDeque<f32> = (0..8).map(|v| v as f32).collect();
        let mut r = RateReader::default();
        assert_eq!(r.needed(3, 1.0), 3);
        let mut out = [0.0; 6];
        assert_eq!(r.read(&mut q, 2, &mut out, 1.0), 6);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn faster_rate_consumes_more() {
        let mut q: VecDeque<f32> = (0..2000).map(|v| v as f32).collect();
        let mut r = RateReader::default();
        let mut out = vec![0.0; 1000];
        r.read(&mut q, 1, &mut out, 1.01);
        // 1000 frames out at 1.01 pass 1010 frames (give or take rounding of the sum).
        assert!((990..=991).contains(&q.len()), "{}", q.len());
        assert!((out[500] - 505.0).abs() < 1e-3, "{}", out[500]);
    }
}
