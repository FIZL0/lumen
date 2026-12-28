//! Splitting VideoToolbox's 4:4:4 layout (Y, then full-size CbCr pairs) into three planes, on synthetic data.

use lumen_decode::CpuPlane;
use lumen_decode::semi_planar::{luma_10_to_low_bits, split_cbcr_8, split_cbcr_10};

fn high_bits(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| (v << 6).to_le_bytes()).collect()
}

fn low_bits(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn eight_bit_pairs_become_two_planes() {
    // Two rows of two pairs, each row padded to 6 bytes.
    let plane = CpuPlane {
        data: vec![1, 11, 2, 12, 0xee, 0xee, 3, 13, 4, 14, 0xee, 0xee],
        stride: 6,
        width: 2,
        height: 2,
    };
    let [cb, cr] = split_cbcr_8((&plane).into());
    assert_eq!((cb.stride, cb.width, cb.height), (2, 2, 2));
    assert_eq!((cr.stride, cr.width, cr.height), (2, 2, 2));
    assert_eq!(cb.data, [1, 2, 3, 4]);
    assert_eq!(cr.data, [11, 12, 13, 14]);
}

#[test]
fn ten_bit_values_move_to_the_low_bits() {
    let chroma = CpuPlane {
        data: high_bits(&[1, 1023, 512, 7]),
        stride: 8,
        width: 2,
        height: 1,
    };
    let [cb, cr] = split_cbcr_10((&chroma).into());
    assert_eq!(cb.stride, 4);
    assert_eq!(cb.data, low_bits(&[1, 512]));
    assert_eq!(cr.data, low_bits(&[1023, 7]));

    // Two rows of one sample, each padded to 4 bytes.
    let luma = CpuPlane {
        data: high_bits(&[64, 999, 940, 999]),
        stride: 4,
        width: 1,
        height: 2,
    };
    let y = luma_10_to_low_bits((&luma).into());
    assert_eq!((y.stride, y.width, y.height), (2, 1, 2));
    assert_eq!(y.data, low_bits(&[64, 940]));
}

/// Rows wider than a vector register and not a multiple of one, so both the vector loop and its tail run.
#[test]
fn wide_padded_rows_keep_every_sample() {
    let (width, height, padding) = (77usize, 3usize, 6usize);
    let count = width * height;
    let plane = |row_bytes: usize, packed: Vec<u8>| CpuPlane {
        data: packed
            .chunks_exact(row_bytes)
            .flat_map(|row| row.iter().copied().chain(vec![0xee; padding]))
            .collect(),
        stride: row_bytes + padding,
        width: width as u32,
        height: height as u32,
    };

    let samples: Vec<u8> = (0..count * 2).map(|i| (i % 251) as u8).collect();
    let [cb, cr] = split_cbcr_8((&plane(width * 2, samples.clone())).into());
    let every_other = |from: usize| samples.iter().copied().skip(from).step_by(2);
    assert_eq!(cb.data, every_other(0).collect::<Vec<_>>());
    assert_eq!(cr.data, every_other(1).collect::<Vec<_>>());

    let samples: Vec<u16> = (0..count * 2).map(|i| (i * 7 % 1024) as u16).collect();
    let [cb, cr] = split_cbcr_10((&plane(width * 4, high_bits(&samples))).into());
    let every_other = |from: usize| samples.iter().copied().skip(from).step_by(2);
    assert_eq!(cb.data, low_bits(&every_other(0).collect::<Vec<_>>()));
    assert_eq!(cr.data, low_bits(&every_other(1).collect::<Vec<_>>()));

    let luma = luma_10_to_low_bits((&plane(width * 2, high_bits(&samples[..count]))).into());
    assert_eq!(luma.data, low_bits(&samples[..count]));
}

/// Not a check: prints how long one 4:4:4 picture's chroma takes at the iPhone 15 Pro's Full size.
/// `cargo test --release -p lumen-decode --test semi_planar -- --ignored --nocapture`
#[test]
#[ignore = "a timing to read, not a check"]
fn time_split_at_2556x1438() {
    let (width, height) = (2556u32, 1438u32);
    let best_ms = |stride: usize, split: &dyn Fn(&CpuPlane) -> [CpuPlane; 2]| {
        let plane = CpuPlane {
            data: (0..stride * height as usize).map(|i| i as u8).collect(),
            stride,
            width,
            height,
        };
        let runs = (0..50).map(|_| {
            let start = std::time::Instant::now();
            std::hint::black_box(split(std::hint::black_box(&plane)));
            start.elapsed().as_secs_f64() * 1000.0
        });
        runs.fold(f64::INFINITY, f64::min)
    };
    println!(
        "8 bit: {:.2} ms",
        best_ms(5120, &|plane| split_cbcr_8(plane.into()))
    );
    println!(
        "10 bit: {:.2} ms",
        best_ms(10240, &|plane| split_cbcr_10(plane.into()))
    );
}
