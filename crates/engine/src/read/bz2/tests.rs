use super::*;
use std::{cell::Cell, io::Write};

thread_local! {
    /// Parallel readers that this thread started.
    pub(super) static OPENED: Cell<usize> = const { Cell::new(0) };
}

fn pack(data: &[u8], level: u32) -> Vec<u8> {
    let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level));
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// Text-like bytes that do not compress to nothing.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            b'a' + (x % 19) as u8
        })
        .collect()
}

fn whole(mut reader: impl Read) -> Result<Vec<u8>, (io::ErrorKind, String)> {
    let mut out = Vec::new();
    match reader.read_to_end(&mut out) {
        Ok(_) => Ok(out),
        Err(e) => Err((e.kind(), e.to_string())),
    }
}

fn parallel(packed: &[u8], threads: usize) -> Parallel<Cursor<&[u8]>> {
    Parallel::new(Cursor::new(packed), threads).unwrap()
}

/// Decodes every block while it is read, as if all were long.
struct Alone<'a>(Parallel<Cursor<&'a [u8]>>);
impl Read for Alone<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.largest = 1 << 30;
        self.0.read(buf)
    }
}

#[track_caller]
fn same_as_one_thread(packed: &[u8]) {
    let ordinary = whole(bzip2::read::MultiBzDecoder::new(Cursor::new(packed)));
    for threads in [2, 7] {
        assert_eq!(whole(parallel(packed, threads)), ordinary);
    }
    assert_eq!(whole(Alone(parallel(packed, 2))), ordinary);
}

#[test]
fn many_blocks_and_streams_need_no_second_reader() {
    // As from pbzip2: streams of different levels, an empty one among them,
    // and blocks that unpack to much more than they hold.
    let parts = [
        pack(&noise(1_300_000, 1), 1),
        pack(b"", 9),
        pack(&vec![0; 30 << 20], 9),
        pack(&noise(2_000_000, 2), 9),
        pack(b"x", 5),
    ];
    let packed = parts.concat();
    same_as_one_thread(&packed);
    let mut reader = parallel(&packed, 4);
    let mut out = Vec::new();
    reader.read_to_end(&mut out).unwrap();
    assert_eq!(out.len(), 1_300_000 + (30 << 20) + 2_000_000 + 1);
    assert!(reader.ordinary.is_none());
}

#[test]
fn a_mark_inside_a_block_does_not_refuse_a_good_file() {
    // A block lists the byte values it uses as 16 bits for each group of 16.
    // These values put the mark of a block or of an end there.
    for mark in [BLOCK, END] {
        let values: Vec<u8> = (0..48)
            .filter(|i| mark >> (47 - i) & 1 != 0)
            .map(|i| i as u8)
            .collect();
        // No two equal bytes in a row, so that no run length joins them.
        let mut last = 0;
        let data: Vec<u8> = noise(250_000, 3)
            .iter()
            .map(|&b| {
                last = (last + 1 + usize::from(b - b'a') % (values.len() - 1)) % values.len();
                values[last]
            })
            .collect();
        let packed = [pack(&noise(150_000, 4), 1), pack(&data, 1)].concat();
        let found = (0..packed.len() * 8 - 48)
            .filter(|&at| bits(&packed, at, 48) == mark)
            .count();
        assert!(found > 2, "no mark inside the blocks");
        same_as_one_thread(&packed);
        let mut reader = parallel(&packed, 4);
        let mut out = Vec::new();
        reader.read_to_end(&mut out).unwrap();
        assert_eq!(out[150_000..], data);
        assert!(
            reader.ordinary.is_some(),
            "mark {mark:x}, {found} in the file"
        );
        let mut reader = Alone(parallel(&packed, 4));
        let mut out = Vec::new();
        reader.read_to_end(&mut out).unwrap();
        assert_eq!(out[150_000..], data);
        assert!(reader.0.ordinary.is_some());
    }
}

#[test]
fn damaged_and_cut_files_end_as_with_one_thread() {
    let packed = [pack(&noise(250_000, 5), 1), pack(&noise(120_000, 6), 1)].concat();
    same_as_one_thread(&packed);
    for len in (0..packed.len())
        .step_by(packed.len() / 61)
        .chain(packed.len() - 14..packed.len())
    {
        same_as_one_thread(&packed[..len]);
    }
    for at in (0..packed.len())
        .step_by(packed.len() / 97)
        .chain(packed.len() - 8..packed.len())
        .chain(0..16)
    {
        let mut bad = packed.clone();
        bad[at] ^= 1 << (at % 8);
        same_as_one_thread(&bad);
    }
    for tail in [&b"\0"[..], b"BZh", b"BZh9", b"BZh0rest", b"more"] {
        same_as_one_thread(&[&packed[..], tail].concat());
    }
}

#[test]
fn input_without_a_block_end_is_not_kept_in_memory() {
    let mut packed = pack(&noise(1000, 7), 9)[..10].to_vec();
    packed.resize(40 << 20, 0);
    let mut reader = parallel(&packed, 4);
    reader.fill().unwrap();
    assert!(matches!(reader.next, Next::Ordinary));
    assert!(reader.data.len() <= LONGEST + reader.batch * PIECE);
    same_as_one_thread(&packed);
}

/// Runs of `len` equal bytes.
fn runs(total: usize, len: usize) -> Vec<u8> {
    noise(total / len, 8)
        .iter()
        .flat_map(|&b| std::iter::repeat_n(b, len))
        .collect()
}

#[test]
fn waiting_blocks_stay_within_the_memory_target() {
    let options = |threads, memory_mib| Options {
        threads,
        memory_mib,
        ..Options::default()
    };
    assert_eq!(threads(&options(8, 0)), 8);
    assert_eq!(threads(&options(64, 0)), 16);
    assert_eq!(threads(&options(8, 32)), 1);
    assert_eq!(threads(&options(8, 64)), 3);
    assert_eq!(threads(&options(2, 128)), 2);
    assert_eq!(threads(&options(1, 128)), 1);

    // Blocks that unpack to almost 4 MB, and one with long blocks among them.
    let small = runs(30_000_000, 21);
    let packed = [
        pack(&small, 9),
        pack(&vec![0; 50 << 20], 9),
        pack(&small, 9),
    ]
    .concat();
    let threads = threads(&options(8, 64));
    let mut reader = parallel(&packed, threads);
    let (mut most, mut out) = (0, Vec::new());
    let mut buf = vec![0; 1 << 20];
    loop {
        let n = reader.read(&mut buf).unwrap();
        out.extend_from_slice(&buf[..n]);
        let kept: usize = reader
            .ready
            .iter()
            .map(|o| match o {
                Out::Bytes(b) => b.capacity(),
                Out::Long(_) => 0,
            })
            .sum();
        most = most.max(kept);
        if n == 0 {
            break;
        }
    }
    assert!(out == [&small[..], &vec![0; 50 << 20], &small].concat());
    assert!(most > 10 << 20, "nothing waited");
    // Less than a small piece of each block can be unused.
    assert!(most <= threads * (ROOM + PIECE), "{most} bytes waited");
    assert!(reader.ordinary.is_none());
}

#[test]
fn long_blocks_are_not_decoded_twice() {
    // Blocks of 45 MB, almost the longest there are.
    let data = runs(250_000_000, 250);
    let packed = pack(&data, 9);
    let mut reader = parallel(&packed, 2);
    let mut buf = vec![0; 100_000];
    let (mut out, mut in_first_batch) = (0, 0);
    loop {
        let n = reader.read(&mut buf).unwrap();
        if out == 0 {
            in_first_batch = reader.ready.len();
        }
        out += n;
        // After the first four there is no attempt to unpack several.
        assert!(reader.ready.len() <= in_first_batch);
        assert!(out < 185_000_000 || reader.ready.len() <= 1);
        if n == 0 {
            break;
        }
    }
    assert_eq!(out, data.len());
    assert_eq!(in_first_batch, 4);
    assert!(reader.ordinary.is_none());
}

#[test]
fn damaged_long_blocks_end_as_with_one_thread() {
    // A block of 5 MB is more than the share of one.
    let packed = [
        pack(&runs(11_000_000, 250), 1),
        pack(&noise(120_000, 10), 1),
    ]
    .concat();
    same_as_one_thread(&packed);
    for at in (20..packed.len()).step_by(packed.len() / 12) {
        let mut bad = packed.clone();
        bad[at] ^= 1 << (at % 8);
        same_as_one_thread(&bad);
        same_as_one_thread(&packed[..at]);
    }
}

#[test]
fn short_streams_do_not_move_the_input_each_time() {
    let one = pack(b"a short stream", 9);
    let packed = one.repeat(2_000);
    let mut reader = parallel(&packed, 2);
    reader.fill().unwrap();
    let before = (reader.data.len(), reader.at);
    reader.fill().unwrap();
    assert_eq!(reader.data.len(), before.0);
    assert!(reader.at > before.1);
    // Nor do they wait for other threads.
    assert!(reader.ready.iter().all(|o| matches!(o, Out::Long(_))));
    same_as_one_thread(&packed);
}

/// A TAR.BZ2 file of 1.5 MB in the folder `dir`.
fn archive(dir: &Path) -> PathBuf {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(1_500_000);
    header.set_mode(0o644);
    let data = noise(1_500_000, 9);
    tar.append_data(&mut header, "a.txt", &data[..]).unwrap();
    let path = dir.join("a.tar.bz2");
    fs::write(&path, pack(&tar.into_inner().unwrap(), 1)).unwrap();
    path
}

#[test]
fn archives_are_read_with_the_allowed_threads() {
    let dir = tempfile::tempdir().unwrap();
    let path = archive(dir.path());
    for (threads, opened) in [(1, 0), (4, 1)] {
        let mut job = Job::default();
        job.options.threads = threads;
        OPENED.set(0);
        assert_eq!(crate::test(&path, &job).unwrap().bytes, 1_500_000);
        assert_eq!(OPENED.get(), opened);
    }
}

#[test]
fn progress_does_not_go_back_when_the_file_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = archive(dir.path());
    let packed = fs::metadata(&path).unwrap().len();
    let mut job = Job::default();
    job.track_items();
    let mut input = StreamInput {
        file: File::open(&path).unwrap(),
        job: &job,
        read: 0,
        seen: 0,
        packed,
    };
    let first = whole(&mut input).unwrap();
    input.seek(SeekFrom::Start(0)).unwrap();
    let mut again = vec![0; 1000];
    input.read_exact(&mut again).unwrap();
    assert_eq!(again, first[..1000]);
    assert_eq!(job.progress().unwrap().stream, Some((packed, packed)));
}
