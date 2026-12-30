use crate::*;
use flate2::{Decompress, FlushDecompress};

/// Always the same numbers.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

/// Words, numbers, copies from near and far, runs and noise.
fn mixture(size: usize, seed: u64) -> Vec<u8> {
    let mut r = Random(seed | 1);
    let words: Vec<Vec<u8>> = (0..300)
        .map(|_| {
            (0..2 + r.below(9))
                .map(|_| b'a' + r.below(26) as u8)
                .collect()
        })
        .collect();
    let mut data = Vec::with_capacity(size + 1000);
    while data.len() < size {
        match r.below(40) {
            0 => {
                let n = r.below(700);
                data.extend(r.bytes(n));
            }
            1 => data.extend(std::iter::repeat_n(r.next() as u8, 1 + r.below(900))),
            2 if data.len() > 10 => {
                let from = data.len() - 1 - r.below(data.len().min(40_000) - 1);
                for i in from..from + r.below(600) {
                    data.push(data[i]);
                }
            }
            3..6 => data.extend(format!("{};", r.next() % 100_000).bytes()),
            _ => {
                let i = r.below(300).min(r.below(300));
                data.extend(&words[i]);
                data.push(b' ');
            }
        }
    }
    data.truncate(size);
    data
}

fn samples() -> Vec<Vec<u8>> {
    let mut samples: Vec<_> = (0..40).map(|n| mixture(n, 7 + n as u64)).collect();
    samples.extend([
        vec![0; 100_000],
        b"ab".repeat(40_000),
        Random(3).bytes(100_000),
        (0..=255).collect(),
        mixture(5_000, 1),
        mixture(70_000, 2),
        mixture(900_000, 3),
        [
            Random(5).bytes(70_000),
            mixture(70_000, 4),
            Random(5).bytes(33_000),
        ]
        .concat(),
    ]);
    samples
}

fn pack(level: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    Encoder::new(level).compress(data, 0, true, &mut out);
    out
}

/// The result of zlib-rs for data with at most `room` bytes: the bytes and how
/// much of the input they took, or nothing for invalid data or missing input.
fn independent(packed: &[u8], room: usize) -> Option<(Vec<u8>, usize)> {
    let mut out = vec![0; room];
    let mut z = Decompress::new(false);
    let status = z
        .decompress(packed, &mut out, FlushDecompress::Finish)
        .ok()?;
    out.truncate(z.total_out() as usize);
    (status == flate2::Status::StreamEnd).then_some((out, z.total_in() as usize))
}

fn unpack(packed: &[u8], room: usize) -> Option<(Vec<u8>, usize)> {
    let mut out = vec![0; room];
    let (mut used, mut filled) = (0, 0);
    let status = Decoder::new()
        .decode(packed, &mut used, &mut out, &mut filled)
        .ok()?;
    out.truncate(filled);
    (status == Status::Done).then_some((out, used))
}

#[test]
fn both_directions_agree_with_an_independent_coder() {
    for level in 1..=9 {
        for data in samples() {
            let packed = pack(level, &data);
            let expected = Some((data.clone(), packed.len()));
            // One byte more, so that its end is not that of the output.
            assert!(
                independent(&packed, data.len() + 1) == expected,
                "level {level}, {}",
                data.len()
            );
            assert!(
                unpack(&packed, data.len()) == expected,
                "level {level}, {}",
                data.len()
            );
        }
    }
    for data in samples() {
        for level in [0, 1, 6, 9] {
            let mut packed = Vec::with_capacity(data.len() * 2 + 1000);
            let mut z = flate2::Compress::new(flate2::Compression::new(level), false);
            z.compress_vec(&data, &mut packed, flate2::FlushCompress::Finish)
                .unwrap();
            assert!(unpack(&packed, data.len()) == Some((data.clone(), packed.len())));
        }
    }
}

#[test]
fn higher_levels_are_smaller() {
    // Records whose fields depend on each other, as in tables and logs.
    let mut r = Random(11);
    let mut data = Vec::new();
    for i in 0..12_000 {
        let user = r.below(40) * r.below(40);
        let line = format!(
            "2031-0{}-{:02} {:06} user{user:04} {} /files/{}/{}.txt {}\n",
            1 + i / 2_000,
            1 + i / 70 % 28,
            i * 17,
            ["GET", "PUT", "GET", "DELETE"][r.below(4)],
            user % 23,
            r.below(3_000),
            200 + user % 7,
        );
        data.extend(line.bytes());
    }
    let sizes: Vec<_> = (1..=9).map(|level| pack(level, &data).len()).collect();
    assert!(sizes.windows(2).all(|s| s[1] <= s[0]), "{sizes:?}");
    // The best level of another coder needs more than our level 6.
    let mut zlib = Vec::with_capacity(data.len());
    let mut z = flate2::Compress::new(flate2::Compression::best(), false);
    z.compress_vec(&data, &mut zlib, flate2::FlushCompress::Finish)
        .unwrap();
    assert!(sizes[5] < zlib.len(), "{sizes:?} {}", zlib.len());
}

/// Long matches almost everywhere: the best place for the next one is often
/// inside the one before.
#[test]
fn runs_and_few_values_are_small() {
    let mut r = Random(13);
    let (mut numbers, mut rows) = (Vec::new(), Vec::new());
    while numbers.len() < 600_000 {
        // Four values with four bytes each, and a picture in two colors.
        let number = (r.below(4) as u32).to_le_bytes();
        numbers.extend(number.repeat(1 + r.below(30)));
        rows.resize(rows.len() + 1 + r.below(200), 0);
        rows.resize(rows.len() + 1 + r.below(60), 255);
    }
    for data in [numbers, rows] {
        let mut zlib = Vec::with_capacity(data.len());
        let mut z = flate2::Compress::new(flate2::Compression::new(6), false);
        z.compress_vec(&data, &mut zlib, flate2::FlushCompress::Finish)
            .unwrap();
        let sizes: Vec<_> = (1..=9).map(|level| pack(level, &data).len()).collect();
        assert!(
            sizes[5..].iter().all(|&s| s < zlib.len()),
            "{sizes:?} {}",
            zlib.len()
        );
    }
}

#[test]
fn an_encoder_stops_soon_when_told_to() {
    let data = mixture(3_000_000, 61);
    for level in [1, 6, 9] {
        let mut encoder = Encoder::new(level);
        let mut out = Vec::new();
        let mut asked = 0;
        let mut go_on = || {
            asked += 1;
            true
        };
        assert!(encoder.compress_while(&data, 0, true, &mut out, &mut go_on));
        assert!(asked >= data.len() / 400_000, "level {level}: {asked}");
        for stop in [1, asked / 2, asked] {
            let (mut part, mut again) = (Vec::new(), 0);
            let mut go_on = || {
                again += 1;
                again < stop
            };
            assert!(!encoder.compress_while(&data, 0, true, &mut part, &mut go_on));
            assert!(again == stop && part.len() < out.len());
        }
        // The next output is not affected.
        let mut next = Vec::new();
        encoder.compress(&data, 0, true, &mut next);
        assert!(next == out);
    }
}

#[test]
fn an_encoder_forgets_what_it_did_before() {
    for level in 1..=9 {
        let mut encoder = Encoder::new(level);
        for data in samples() {
            let mut out = Vec::new();
            encoder.compress(&data, 0, true, &mut out);
            assert!(out == pack(level, &data), "level {level}, {}", data.len());
        }
    }
}

#[test]
fn pieces_join_and_use_what_came_before() {
    let data = mixture(400_000, 21);
    for level in [1, 3, 4, 6, 9] {
        let (mut joined, mut alone) = (Vec::new(), Vec::new());
        let cuts = [0, 1, 20_000, 20_000, 150_000, 399_999, 400_000];
        for (i, cut) in cuts.windows(2).enumerate() {
            let last = i == cuts.len() - 2;
            let start = joined.len();
            Encoder::new(level).compress(&data[..cut[1]], cut[0], last, &mut joined);
            assert!(last || joined[start..].ends_with(&[0, 0, 255, 255]));
            Encoder::new(level).compress(&data[cut[0]..cut[1]], 0, last, &mut alone);
            // Each piece can be decoded alone with its history.
            let mut out = data[..cut[1]].to_vec();
            out[cut[0]..].fill(0);
            let (mut used, mut filled) = (start, cut[0]);
            let status = Decoder::new()
                .decode(&joined, &mut used, &mut out, &mut filled)
                .unwrap();
            // The piece ends with an empty block: more input is expected.
            assert_eq!(
                status,
                if last {
                    Status::Done
                } else {
                    Status::NeedsInput
                }
            );
            assert!(used == joined.len() && filled == cut[1] && out == data[..cut[1]]);
        }
        assert!(unpack(&joined, data.len()) == Some((data.clone(), joined.len())));
        assert!(unpack(&alone, data.len()) == Some((data.clone(), alone.len())));
        assert!(joined.len() < alone.len());
    }
}

/// The numbers of literal and offset codes with a length, for each block that
/// describes its codes. Follows the stream with the help of the decoder.
fn described(packed: &[u8]) -> Vec<(usize, usize)> {
    let mut decoder = Decoder::new();
    let (mut used, mut filled, mut out) = (0, 0, vec![0; 2 << 20]);
    let mut found = Vec::new();
    let mut before = None;
    // One more byte of input at a time shows every header.
    for end in 0..=packed.len() {
        decoder
            .decode(&packed[..end], &mut used, &mut out, &mut filled)
            .unwrap();
        let codes = decoder.described();
        if codes != before {
            found.extend(codes);
            before = codes;
        }
    }
    found
}

/// The ZIP reader in Windows Explorer leaves out a file without any message if
/// one of its blocks describes no code for offsets.
#[test]
fn every_block_describes_two_offset_codes() {
    // All bytes are different from the three before, so there is no match, but
    // few bytes are used often enough for codes of their own.
    let mut r = Random(9);
    let mut no_match = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut last = [0; 2];
    while no_match.len() < 3_000 {
        let byte = (r.below(60).min(r.below(60)).min(r.below(60))) as u8;
        if seen.insert([last[0], last[1], byte]) {
            no_match.push(byte);
            last = [last[1], byte];
        } else {
            last = [last[1], 60 + r.below(8) as u8];
            no_match.push(last[1]);
        }
    }
    // One match only: one code would do.
    let mut one_match = no_match.clone();
    one_match.extend_from_within(100..160);
    for level in 1..=9 {
        for data in [&no_match, &one_match] {
            let found = described(&pack(level, data));
            assert!(
                !found.is_empty(),
                "no block with its own codes at level {level}"
            );
            assert!(
                found
                    .iter()
                    .all(|&(literals, offsets)| literals >= 2 && offsets >= 2),
                "{found:?}"
            );
        }
    }
}

#[test]
fn any_split_of_input_and_output_gives_the_same() {
    let mut r = Random(77);
    let text = mixture(60_000, 31);
    let mut packed = pack(6, &text);
    // Stored and fixed blocks, too.
    let noise = Random(4).bytes(3_000);
    for data in [&text[..], &noise, b"hello hello hello", b""] {
        let mut out = Vec::new();
        Encoder::new(6).compress(data, 0, true, &mut out);
        packed = if data.len() == text.len() {
            packed
        } else {
            out
        };
        for round in 0..60 {
            let most = [1, 7, 300, 40_000][round % 4];
            // A window that moves, as for a large member.
            let mut window = vec![0; WINDOW + 259 + r.below(5_000)];
            let mut decoder = Decoder::new();
            let (mut end, mut used, mut filled, mut start) = (0, 0, 0, 0);
            let mut result = Vec::new();
            loop {
                let status = decoder
                    .decode(&packed[..end], &mut used, &mut window, &mut filled)
                    .unwrap();
                result.extend_from_slice(&window[start..filled]);
                start = filled;
                match status {
                    Status::Done => break,
                    Status::NeedsInput => {
                        assert!(used == end && end < packed.len());
                        end = (end + 1 + r.below(most)).min(packed.len());
                    }
                    Status::NeedsOutput => {
                        window.copy_within(filled - WINDOW..filled, 0);
                        (start, filled) = (WINDOW, WINDOW);
                    }
                }
            }
            assert!(result == data && used == packed.len());
        }
    }
}

/// Damaged data must give the result of the other decoder: the same bytes, or
/// an error in both. It must never panic or run without end.
#[test]
fn damaged_data_gives_what_an_independent_coder_says() {
    let mut r = Random(123);
    let (mut valid, mut invalid) = (0, 0);
    let sources = [
        pack(6, &mixture(3_000, 41)),
        pack(1, &mixture(20_000, 42)),
        pack(9, &b"abcabcd".repeat(30)),
    ];
    for round in 0..60_000 {
        let mut packed = match round % 5 {
            0 => {
                // A dynamic block with random contents from the start.
                let n = 20 + r.below(300);
                let mut bytes = r.bytes(n);
                bytes[0] = bytes[0] & !7 | 5;
                bytes
            }
            1 => r.bytes(40),
            _ => {
                let mut bytes = sources[r.below(sources.len())].clone();
                for _ in 0..1 + r.below(3) {
                    // Headers are at the start.
                    let most = if r.below(2) == 0 {
                        bytes.len().min(90)
                    } else {
                        bytes.len()
                    };
                    let i = r.below(most);
                    bytes[i] ^= 1 << r.below(8);
                }
                bytes
            }
        };
        if r.below(4) == 0 {
            packed.truncate(r.below(packed.len() + 1));
        }
        let expected = independent(&packed, 50_000);
        let result = unpack(&packed, 50_000);
        assert!(result == expected, "round {round}: {:?}", packed);
        // The careful loop alone, with the same result.
        let mut out = vec![0; 50_000];
        let (mut used, mut filled, mut end) = (0, 0, 0);
        let mut decoder = Decoder::new();
        let slow = loop {
            match decoder.decode(&packed[..end], &mut used, &mut out, &mut filled) {
                Ok(Status::NeedsInput) if end < packed.len() => end += 1,
                Ok(Status::Done) => break Some((out[..filled].to_vec(), used)),
                _ => break None,
            }
        };
        assert!(
            slow == expected,
            "round {round}, byte by byte: {:?}",
            packed
        );
        if expected.is_some() {
            valid += 1
        } else {
            invalid += 1
        }
    }
    assert!(valid > 1_000 && invalid > 10_000, "{valid} {invalid}");
}

#[test]
fn a_decoder_starts_again_after_an_error_or_in_the_middle() {
    let data = mixture(5_000, 51);
    let packed = pack(6, &data);
    let mut decoder = Decoder::new();
    for bad in [&[7, 1, 2, 3][..], &packed[..packed.len() / 2]] {
        let mut out = vec![0; 5_000];
        let _ = decoder.decode(bad, &mut 0, &mut out, &mut 0);
        decoder.reset();
        let (mut used, mut filled) = (0, 0);
        assert_eq!(
            decoder.decode(&packed, &mut used, &mut out, &mut filled),
            Ok(Status::Done)
        );
        assert!(out == data && used == packed.len());
        decoder.reset();
    }
}
