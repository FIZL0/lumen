//! The Host's Reed-Solomon forward error correction (FEC) for video and audio packets.
//!
//! Sunshine and Apollo protect each video FEC block and each group of four audio packets with Reed-Solomon
//! parity over GF(2^8) (field polynomial 0x11D, as in the `nanors` library the Host uses). Video uses a Cauchy
//! parity matrix whose entry for parity row `j` and data column `i` is `1 / ((parity + i) XOR j)`; audio uses a
//! fixed 2×4 matrix that the Host hard-codes. The code is systematic: data shards are sent as they are, parity
//! shards follow, and any `data` of the `data + parity` shards rebuild the rest.

use thiserror::Error;

/// At most this many data and parity shards together in one FEC block (an 8-bit field).
pub const MAX_SHARDS: usize = 255;

/// Data shards per audio FEC block.
pub const AUDIO_DATA_SHARDS: usize = 4;
/// Parity shards per audio FEC block.
pub const AUDIO_PARITY_SHARDS: usize = 2;
/// The Host's fixed audio parity matrix (row-major, 2 rows of 4).
const AUDIO_PARITY_MATRIX: [u8; 8] = [0x77, 0x40, 0x38, 0x0e, 0xc7, 0xa7, 0x0d, 0x6c];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FecError {
    #[error("invalid FEC shape: {data} data + {parity} parity shards")]
    BadShape { data: usize, parity: usize },
    #[error("expected {expected} shards, got {got}")]
    ShardCount { expected: usize, got: usize },
    #[error("shards differ in length")]
    ShardLength,
    #[error("too few shards to recover: {have} of {need}")]
    TooFewShards { have: usize, need: usize },
}

const fn gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        exp[i] = x as u8;
        exp[i + 255] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11D;
        }
        i += 1;
    }
    (exp, log)
}

const TABLES: ([u8; 512], [u8; 256]) = gf_tables();
const EXP: [u8; 512] = TABLES.0;
const LOG: [u8; 256] = TABLES.1;

fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        EXP[LOG[a as usize] as usize + LOG[b as usize] as usize]
    }
}

fn inv(a: u8) -> u8 {
    debug_assert!(a != 0);
    EXP[255 - LOG[a as usize] as usize]
}

/// `dst ^= c * src`, byte by byte.
fn mul_add(dst: &mut [u8], src: &[u8], c: u8) {
    match c {
        0 => {}
        1 => dst.iter_mut().zip(src).for_each(|(d, s)| *d ^= s),
        _ => {
            let lc = LOG[c as usize] as usize;
            for (d, &s) in dst.iter_mut().zip(src) {
                if s != 0 {
                    *d ^= EXP[lc + LOG[s as usize] as usize];
                }
            }
        }
    }
}

/// A Reed-Solomon code for one FEC block shape.
#[derive(Clone, Debug)]
pub struct ReedSolomon {
    data: usize,
    parity: usize,
    /// `parity` rows of `data` coefficients.
    matrix: Vec<u8>,
}

impl ReedSolomon {
    /// The code the Host uses for a video FEC block of `data` data and `parity` parity shards.
    pub fn new(data: usize, parity: usize) -> Result<Self, FecError> {
        if data == 0 || parity == 0 || data + parity > MAX_SHARDS {
            return Err(FecError::BadShape { data, parity });
        }
        let mut matrix = Vec::with_capacity(data * parity);
        for j in 0..parity {
            for i in 0..data {
                matrix.push(inv(((parity + i) ^ j) as u8));
            }
        }
        Ok(Self {
            data,
            parity,
            matrix,
        })
    }

    /// The code the Host uses for audio: 4 data and 2 parity shards with its fixed matrix.
    pub fn audio() -> Self {
        Self {
            data: AUDIO_DATA_SHARDS,
            parity: AUDIO_PARITY_SHARDS,
            matrix: AUDIO_PARITY_MATRIX.to_vec(),
        }
    }

    pub fn data_shards(&self) -> usize {
        self.data
    }

    pub fn parity_shards(&self) -> usize {
        self.parity
    }

    /// Computes the parity shards from the data shards. `shards` holds `data` data shards then `parity`
    /// parity shards, all of one length; the parity shards are overwritten.
    pub fn encode<S: AsRef<[u8]> + AsMut<[u8]>>(&self, shards: &mut [S]) -> Result<(), FecError> {
        let len = self.check_shards(shards.len(), shards.iter().map(|s| s.as_ref().len()))?;
        let (data, parity) = shards.split_at_mut(self.data);
        for (j, out) in parity.iter_mut().enumerate() {
            let out = out.as_mut();
            out[..len].fill(0);
            for (i, d) in data.iter().enumerate() {
                mul_add(out, d.as_ref(), self.matrix[j * self.data + i]);
            }
        }
        Ok(())
    }

    /// Rebuilds the missing (`None`) data shards from the shards present. `shards` holds `data` data shards
    /// then `parity` parity shards; missing parity shards are left as `None`.
    pub fn reconstruct(&self, shards: &mut [Option<Vec<u8>>]) -> Result<(), FecError> {
        let total = self.data + self.parity;
        if shards.len() != total {
            return Err(FecError::ShardCount {
                expected: total,
                got: shards.len(),
            });
        }
        let missing: Vec<usize> = (0..self.data).filter(|&i| shards[i].is_none()).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let present: Vec<usize> = (0..total)
            .filter(|&i| shards[i].is_some())
            .take(self.data)
            .collect();
        if present.len() < self.data {
            return Err(FecError::TooFewShards {
                have: present.len(),
                need: self.data,
            });
        }
        let len = shards[present[0]].as_ref().map_or(0, Vec::len);
        if present
            .iter()
            .any(|&i| shards[i].as_ref().map_or(0, Vec::len) != len)
        {
            return Err(FecError::ShardLength);
        }

        // The rows of the encoding matrix for the shards we have; invert it to map them back to the data.
        let n = self.data;
        let mut m = vec![0u8; n * n];
        for (r, &s) in present.iter().enumerate() {
            if s < n {
                m[r * n + s] = 1;
            } else {
                m[r * n..(r + 1) * n].copy_from_slice(&self.matrix[(s - n) * n..(s - n + 1) * n]);
            }
        }
        let decode = invert(&mut m, n).ok_or(FecError::TooFewShards {
            have: present.len(),
            need: n,
        })?;

        let mut rebuilt = Vec::with_capacity(missing.len());
        for &i in &missing {
            let mut out = vec![0u8; len];
            for (k, &s) in present.iter().enumerate() {
                if let Some(src) = &shards[s] {
                    mul_add(&mut out, src, decode[i * n + k]);
                }
            }
            rebuilt.push(out);
        }
        for (i, out) in missing.into_iter().zip(rebuilt) {
            shards[i] = Some(out);
        }
        Ok(())
    }

    fn check_shards(
        &self,
        count: usize,
        mut lens: impl Iterator<Item = usize>,
    ) -> Result<usize, FecError> {
        let total = self.data + self.parity;
        if count != total {
            return Err(FecError::ShardCount {
                expected: total,
                got: count,
            });
        }
        let len = lens.next().unwrap_or(0);
        if lens.any(|l| l != len) {
            return Err(FecError::ShardLength);
        }
        Ok(len)
    }
}

/// Inverts the `n`×`n` matrix `m` (destroyed) by Gauss-Jordan elimination; `None` when it is singular.
fn invert(m: &mut [u8], n: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; n * n];
    for i in 0..n {
        out[i * n + i] = 1;
    }
    for col in 0..n {
        let pivot = (col..n).find(|&r| m[r * n + col] != 0)?;
        if pivot != col {
            for k in 0..n {
                m.swap(pivot * n + k, col * n + k);
                out.swap(pivot * n + k, col * n + k);
            }
        }
        let p = inv(m[col * n + col]);
        for k in 0..n {
            m[col * n + k] = mul(m[col * n + k], p);
            out[col * n + k] = mul(out[col * n + k], p);
        }
        for r in 0..n {
            let f = m[r * n + col];
            if r != col && f != 0 {
                for k in 0..n {
                    m[r * n + k] ^= mul(f, m[col * n + k]);
                    out[r * n + k] ^= mul(f, out[col * n + k]);
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_matches_nanors_tables() {
        // First entries of nanors' GF2_8_EXP (polynomial 285 = 0x11D).
        assert_eq!(&EXP[..12], &[1, 2, 4, 8, 16, 32, 64, 128, 29, 58, 116, 232]);
        for a in 1..=255u8 {
            assert_eq!(mul(a, inv(a)), 1);
        }
    }

    /// Data shard `i`, byte `b` of the golden inputs below.
    fn golden_data(ds: usize, bs: usize) -> Vec<Vec<u8>> {
        (0..ds)
            .map(|i| (0..bs).map(|b| (i * 37 + b * 11 + 5) as u8).collect())
            .collect()
    }

    fn parity_of(rs: &ReedSolomon, bs: usize) -> Vec<Vec<u8>> {
        let mut shards = golden_data(rs.data, bs);
        shards.resize(rs.data + rs.parity, vec![0; bs]);
        rs.encode(&mut shards).unwrap();
        shards.split_off(rs.data)
    }

    /// Parity bytes printed by the Host's own nanors library (`reed_solomon_encode`, built from
    /// `ref/moonlight-common-c/nanors` with `RS8_USE_GAMESTREAM`, and with Sunshine's audio matrix copied in)
    /// for the same inputs as `golden_data`.
    #[test]
    fn parity_matches_the_hosts_nanors_output() {
        assert_eq!(
            parity_of(&ReedSolomon::new(5, 3).unwrap(), 8),
            [
                [19, 159, 2, 242, 53, 31, 99, 252],
                [122, 7, 92, 128, 138, 197, 45, 139],
                [212, 217, 104, 70, 176, 56, 176, 129],
            ]
        );
        assert_eq!(
            parity_of(&ReedSolomon::new(21, 5).unwrap(), 4),
            [
                [9, 72, 19, 152],
                [39, 177, 54, 29],
                [84, 111, 90, 209],
                [170, 44, 118, 68],
                [216, 133, 231, 28]
            ]
        );
        assert_eq!(
            parity_of(&ReedSolomon::audio(), 8),
            [
                [149, 142, 250, 137, 127, 115, 82, 252],
                [171, 0, 4, 59, 123, 62, 9, 219]
            ]
        );
    }

    #[test]
    fn video_matrix_is_hosts_cauchy_matrix() {
        let rs = ReedSolomon::new(3, 2).unwrap();
        // Row j, column i: 1 / ((parity + i) ^ j).
        assert_eq!(rs.matrix[0], inv(2));
        assert_eq!(rs.matrix[3 + 2], inv(4 ^ 1));
    }

    #[test]
    fn every_erasure_pattern_recovers() {
        let rs = ReedSolomon::new(5, 3).unwrap();
        let mut shards: Vec<Vec<u8>> = (0..8)
            .map(|i| (0..17).map(|b| (i * 31 + b * 7) as u8).collect())
            .collect();
        rs.encode(&mut shards).unwrap();
        for mask in 0u32..256 {
            if mask.count_ones() > 3 {
                continue;
            }
            let mut got: Vec<Option<Vec<u8>>> = shards
                .iter()
                .enumerate()
                .map(|(i, s)| (mask & (1 << i) == 0).then(|| s.clone()))
                .collect();
            rs.reconstruct(&mut got).unwrap();
            for i in 0..5 {
                assert_eq!(
                    got[i].as_ref().unwrap(),
                    &shards[i],
                    "mask {mask:#b} shard {i}"
                );
            }
        }
    }

    #[test]
    fn audio_code_recovers_two_losses() {
        let rs = ReedSolomon::audio();
        let mut shards: Vec<Vec<u8>> = (0..6).map(|i| vec![i as u8 * 40 + 3; 64]).collect();
        rs.encode(&mut shards).unwrap();
        for a in 0..6 {
            for b in a..6 {
                let mut got: Vec<Option<Vec<u8>>> = shards.iter().cloned().map(Some).collect();
                got[a] = None;
                got[b] = None;
                rs.reconstruct(&mut got).unwrap();
                for i in 0..4 {
                    assert_eq!(got[i].as_ref().unwrap(), &shards[i], "lost {a} and {b}");
                }
            }
        }
    }

    #[test]
    fn too_many_losses_is_an_error() {
        let rs = ReedSolomon::new(4, 1).unwrap();
        let mut got: Vec<Option<Vec<u8>>> = vec![
            None,
            None,
            Some(vec![0; 4]),
            Some(vec![0; 4]),
            Some(vec![0; 4]),
        ];
        assert_eq!(
            rs.reconstruct(&mut got),
            Err(FecError::TooFewShards { have: 3, need: 4 })
        );
    }
}
