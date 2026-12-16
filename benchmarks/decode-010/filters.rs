//! Synthetic 3 MiB blocks matching the frame size and shuffle stride in Silesia.
//! Build from the checkout with rustc --edition=2024 -O benchmarks/decode-010/filters.rs
#![allow(dead_code)]

#[path = "../../crates/engine/src/qf/delta.rs"]
mod delta;
#[path = "../../crates/engine/src/qf/shuffle.rs"]
mod shuffle;

use std::hint::black_box;
use std::time::Instant;

// Scalar references from daa9634, including allocation of the low plane.
fn previous_delta(data: &mut [u8]) {
    let pairs = data.len() / 2;
    let low = data[..pairs].to_vec();
    let mut prev = 0u16;
    for (i, l) in low.into_iter().enumerate() {
        let code = u16::from_le_bytes([l, data[pairs + i]]);
        let delta = (code >> 1) ^ 0u16.wrapping_sub(code & 1);
        prev = prev.wrapping_add(delta);
        [data[2 * i], data[2 * i + 1]] = prev.to_le_bytes();
    }
}

fn previous_shuffle(raw: &[u8], stride: usize) -> Vec<u8> {
    let mut out = vec![0; raw.len()];
    let mut src = raw.iter();
    for i in 0..stride {
        for dest in out[i..].iter_mut().step_by(stride) {
            *dest = *src.next().unwrap();
        }
    }
    out
}

fn main() {
    let input: Vec<u8> = (0usize..3 << 20)
        .map(|i| (i.wrapping_mul(137123949) >> 18) as u8)
        .collect();
    let stride = 28;
    let mut scratch = Vec::with_capacity(input.len() / 2);
    let mut data = [input.clone(), input.clone(), input.clone()];
    let names = [
        "delta-old",
        "delta-new",
        "delta-reuse",
        "shuffle-old",
        "shuffle-new",
    ];
    assert_eq!(
        previous_shuffle(&input, stride),
        shuffle::inverse(&input, stride)
    );
    println!("round,position,method,ns_per_block");
    for round in 0..=15 {
        for position in 0..5 {
            let idx = (position + round) % 5;
            let start = Instant::now();
            for _ in 0..20 {
                match idx {
                    0 => previous_delta(black_box(&mut data[0])),
                    1 => delta::inverse(black_box(&mut data[1])),
                    2 => delta::inverse_with_scratch(
                        black_box(&mut data[2]),
                        black_box(&mut scratch),
                    ),
                    3 => {
                        black_box(previous_shuffle(black_box(&input), black_box(stride)));
                    }
                    _ => {
                        black_box(shuffle::inverse(black_box(&input), black_box(stride)));
                    }
                }
            }
            let ns = start.elapsed().as_nanos() / 20;
            println!("{round},{},{},{ns}", position + 1, names[idx]);
        }
        assert_eq!(data[0], data[1]);
        assert_eq!(data[0], data[2]);
    }
}
