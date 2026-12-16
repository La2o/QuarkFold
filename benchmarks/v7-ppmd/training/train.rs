use ppmd_turbo::{Params, SevenZDecoder, SevenZEncoder, SevenZStatus};
use std::{env, fs};

fn main() {
    let make = match env::args().nth(1).as_deref() {
        Some("make") => true,
        Some("train") => false,
        _ => panic!("expected make or train"),
    };
    for (i, (order, memory)) in [(5, 8), (7, 8), (8, 16), (5, 8), (8, 16)]
        .into_iter()
        .enumerate()
    {
        let source = fs::read(format!("training/{i}.src")).unwrap();
        let n = source.len();
        assert!((10000..=4 << 20).contains(&n));
        let params = Params::new(order, memory << 20).unwrap();
        let path = format!("training/{i}.ppm");
        if make {
            let mut encoder = SevenZEncoder::new(params).unwrap();
            let mut buf = vec![0; n * 2 + 1024];
            let step = encoder.encode(&source, &mut buf).unwrap();
            assert_eq!(step.consumed, n);
            let end = encoder.finish(&mut buf[step.produced..], false).unwrap();
            assert!(end.done);
            fs::write(&path, &buf[..step.produced + end.produced]).unwrap();
        }
        let packed = fs::read(path).unwrap();
        let mut out = vec![0; n];
        let mut decoder = SevenZDecoder::new(params, Some(n as u64)).unwrap();
        decoder.set_finish_stream(true);
        let step = decoder.decode(&packed, true, &mut out).unwrap();
        assert_eq!(step.produced, n);
        assert_eq!(step.consumed, packed.len());
        assert_eq!(step.status, SevenZStatus::ReachedSize);
        assert_eq!(out, source);
    }
}
