use super::*;

fn noise(n: usize) -> Vec<u8> {
    let mut state = 891_233_u32;
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect()
}

fn cycle(raw: &[u8], adaptive: bool) -> (Vec<u8>, Counts) {
    let mut frame = Vec::new();
    let plan = Plan::new(64).unwrap();
    let counts = encode(raw, raw.len() as u64, &mut frame, &plan, adaptive).unwrap();
    let mut restored = Vec::new();
    decode(frame.as_slice(), &mut restored, &plan).unwrap();
    assert_eq!(restored, raw);
    (frame, counts)
}

#[test]
fn arbitrary_inputs_round_trip_on_both_encoders() {
    for raw in [
        vec![],
        vec![0xe8],
        noise(513),
        noise(MIN - 1),
        noise(MIN + 1),
        noise(MIB + 1),
    ] {
        for adaptive in [true, false] {
            cycle(&raw, adaptive);
        }
    }
}

#[test]
fn filters_reverse_prefix_tail_and_wraparound() {
    for length in [4, 5, 9, 511, 512, 8195, MIN + 17] {
        let mut raw = noise(length);
        raw[..4].copy_from_slice(&[0xe9, 0xff, 0xff, 0xff]);
        for kind in PAGE..=LAST {
            let mut applied = raw.clone();
            apply(kind, &mut applied, false).unwrap();
            apply(kind, &mut applied, true).unwrap();
            assert_eq!(raw, applied);
        }
    }
}

#[test]
fn dictionary_and_integer_prediction_really_encode() {
    let dict = noise(64 << 10);
    let mut series = noise(64 << 10);
    series.extend(noise(16 << 10));
    let (kind, data) = encode_block(&series, &dict, true).unwrap();
    assert_eq!(kind, SHARED);
    let block = Record {
        kind,
        len: series.len(),
        crc: crc32fast::hash(&series),
        data,
    };
    assert_eq!(decode_block(block, &dict).unwrap().data, series);
    let ramp: Vec<_> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
    let (_, counts) = cycle(&ramp, true);
    assert!(counts[DELTA as usize] + counts[DELTA as usize + 1] > 0);
}

#[test]
fn references_across_groups_are_bounded_and_verified() {
    let (_, counts) = cycle(&vec![42; 6 * MIB], true);
    assert!(counts[REPEAT as usize] >= 2);
    let mut h = History::default();
    h.push(0, Arc::new(vec![1; 4]), 6);
    assert_eq!(h.distance(0, &[2; 4]), None);
    h.push(0, Arc::new(vec![2; 4]), 6);
    assert_eq!(h.distance(0, &[1; 4]), None);
    assert_eq!(h.distance(0, &[2; 4]), Some(1));
    h.push(0, Arc::new(0xec30a437u32.to_le_bytes().to_vec()), 6);
    assert!(h.dictionary().is_empty());
}

#[test]
fn reject_corrupted_truncated_and_concatenated_frames() {
    let (mut frame, _) = cycle(b"test 12345", true);
    let plan = Plan::new(64).unwrap();
    let ok = |buf: &[u8]| decode(buf, std::io::sink(), &plan).is_ok();
    for n in 0..frame.len() {
        assert!(!ok(&frame[..n]));
        frame[n] ^= 1;
        assert!(!ok(&frame));
        frame[n] ^= 1;
    }
    frame.extend_from_within(..);
    assert!(!ok(&frame));
}

#[test]
fn reject_bad_bounds_and_backreferences_before_footer() {
    assert!(Plan::new(63).is_err());
    assert!(Plan::new(1025).is_err());
    let plan = Plan::new(64).unwrap();
    let mut frame = Vec::new();
    encode(&[0; 4][..], 4, &mut frame, &Plan::new(128).unwrap(), true).unwrap();
    assert!(decode(frame.as_slice(), std::io::sink(), &plan).is_err());
    frame[16..20].copy_from_slice(&64u32.to_le_bytes());
    frame[21] = REPEAT;
    for distance in [0u32, 1, u32::MAX] {
        frame[34..38].copy_from_slice(&distance.to_le_bytes());
        let err = decode(frame.as_slice(), std::io::sink(), &plan).unwrap_err();
        assert!(err.to_string().contains("Missing reference"));
    }
    frame[26..30].copy_from_slice(&u32::MAX.to_le_bytes());
    let err = decode(frame.as_slice(), std::io::sink(), &plan).unwrap_err();
    assert!(err.to_string().contains("Invalid payload size"));
}
