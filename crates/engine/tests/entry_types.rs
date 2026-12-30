//! Links, devices, folders, duplicates and names in formats of other programs.
use anyhow::Result;
use quarkfold_engine::{
    Edits, Job, LinkPolicy, Summary, create, edit, extract, extract_member, list, test,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};

const DATA: &[u8] = b"content\n";
const UNIX: u8 = 3;
const DOS_FOLDER: u32 = 0x10;
const REPARSE: u32 = 0x400;
const LINK: u32 = 0o120777;
const SPECIAL: [u32; 4] = [0o010644, 0o020644, 0o060644, 0o140755];

#[derive(Clone, Copy)]
struct Item<'a> {
    name: &'a str,
    data: &'a [u8],
    /// The Unix type and permissions.
    mode: Option<u32>,
    /// DOS and Windows attributes.
    attributes: u32,
}

fn file(name: &str) -> Item<'_> {
    Item {
        name,
        data: DATA,
        mode: None,
        attributes: 0x20,
    }
}

fn empty(name: &str) -> Item<'_> {
    Item {
        data: b"",
        ..file(name)
    }
}

fn unix(item: Item<'_>, mode: u32) -> Item<'_> {
    Item {
        mode: Some(mode),
        attributes: 0,
        ..item
    }
}

fn dos(item: Item<'_>, attributes: u32) -> Item<'_> {
    Item { attributes, ..item }
}

/// The ZIP writer refuses most of these archives, so write the records here.
fn zip(items: &[Item<'_>]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for item in items {
        let mut common = Vec::new();
        // Version 2.0, UTF-8 names, no compression, a date in 2023.
        for n in [20u16, 0x800, 0, 0, 0x576f] {
            common.extend(n.to_le_bytes());
        }
        let size = item.data.len() as u32;
        for n in [crc32fast::hash(item.data), size, size] {
            common.extend(n.to_le_bytes());
        }
        common.extend((item.name.len() as u16).to_le_bytes());
        common.extend([0; 2]);
        let offset = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(item.name.as_bytes());
        out.extend(item.data);
        directory.extend(b"PK\x01\x02");
        directory.extend([20, item.mode.map_or(0, |_| UNIX)]);
        directory.extend(&common);
        directory.extend([0; 6]);
        let attributes = item.mode.unwrap_or_default() << 16 | item.attributes;
        directory.extend(attributes.to_le_bytes());
        directory.extend(offset.to_le_bytes());
        directory.extend(item.name.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    for _ in 0..2 {
        out.extend((items.len() as u16).to_le_bytes());
    }
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    out
}

fn seven(items: &[Item<'_>]) -> Vec<u8> {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter};
    let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    for item in items {
        let mut entry = ArchiveEntry::new_file(item.name);
        entry.has_stream = !item.data.is_empty();
        entry.has_windows_attributes = true;
        entry.windows_attributes = match item.mode {
            Some(mode) => mode << 16 | 0x8000,
            None => item.attributes,
        };
        let data = entry.has_stream.then_some(item.data);
        writer.push_archive_entry(entry, data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn number(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out
}

/// A RAR 5 archive of stored files.
fn rar(items: &[Item<'_>]) -> Vec<u8> {
    let block = |fields: &[usize], rest: &[u8], data: &[u8]| {
        let mut body: Vec<u8> = fields.iter().flat_map(|&n| number(n)).collect();
        body.extend(rest);
        let mut header = number(body.len());
        header.extend(body);
        let mut out = crc32fast::hash(&header).to_le_bytes().to_vec();
        out.extend(header);
        out.extend(data);
        out
    };
    let mut out = b"Rar!\x1a\x07\x01\0".to_vec();
    out.extend(block(&[1, 0, 0], b"", b""));
    for item in items {
        let size = item.data.len();
        let attributes = item.mode.unwrap_or(item.attributes) as usize;
        let mut rest = crc32fast::hash(item.data).to_le_bytes().to_vec();
        rest.extend(number(0));
        rest.extend(number(usize::from(item.mode.is_some())));
        rest.extend(number(item.name.len()));
        rest.extend(item.name.as_bytes());
        out.extend(block(&[2, 2, size, 4, size, attributes], &rest, item.data));
    }
    out.extend(block(&[5, 0, 0], b"", b""));
    out
}

/// A RAR 4 archive of stored files from classic Mac OS, which has Unix modes.
fn old_rar(items: &[Item<'_>]) -> Vec<u8> {
    let mut out = b"Rar!\x1a\x07\0".to_vec();
    let mut block = |header: &[u8], data: &[u8]| {
        let sum = crc32fast::hash(header) as u16;
        out.extend(sum.to_le_bytes());
        out.extend(header);
        out.extend(data);
    };
    block(b"\x73\0\0\x0d\0\0\0\0\0\0\0", b"");
    for item in items {
        let mut header = b"\x74\0\x80".to_vec();
        header.extend((32 + item.name.len() as u16).to_le_bytes());
        for _ in 0..2 {
            header.extend((item.data.len() as u32).to_le_bytes());
        }
        header.push(4);
        header.extend(crc32fast::hash(item.data).to_le_bytes());
        header.extend([0, 0, 0x6f, 0x57, 29, 0x30]);
        header.extend((item.name.len() as u16).to_le_bytes());
        header.extend(item.mode.unwrap().to_le_bytes());
        header.extend(item.name.as_bytes());
        block(&header, item.data);
    }
    block(b"\x7b\0\x40\x07\0", b"");
    out
}

fn cab(items: &[Item<'_>]) -> Vec<u8> {
    use cabinet::{CabinetBuilder, WriteCompression};
    let mut builder = CabinetBuilder::new(WriteCompression::None);
    for item in items {
        builder.add_file(item.name, item.data).unwrap();
    }
    let mut out = Cursor::new(Vec::new());
    builder.write(&mut out).unwrap();
    let mut out = out.into_inner();
    // The attributes are in front of each name.
    let mut at = 0;
    for item in items {
        let name = [item.name.as_bytes(), b"\0"].concat();
        at += out[at..]
            .windows(name.len())
            .position(|w| w == name)
            .unwrap();
        out[at - 2] |= item.attributes as u8;
        at += name.len();
    }
    out
}

fn tar(items: &[Item<'_>]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for item in items {
        let mut header = tar::Header::new_gnu();
        header.set_size(item.data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_700_000_000);
        tar.append_data(&mut header, item.name, item.data).unwrap();
    }
    tar.into_inner().unwrap()
}

type Format = (&'static str, fn(&[Item<'_>]) -> Vec<u8>);
const ZIP: Format = ("zip", zip);
const SEVEN: Format = ("7z", seven);
const RAR: Format = ("rar", rar);
const OLD_RAR: Format = ("rar", old_rar);
const CAB: Format = ("cab", cab);
const TAR: Format = ("tar", tar);

struct Sample {
    dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl Sample {
    fn new((extension, build): Format, items: &[Item<'_>]) -> Result<Self> {
        Self::from_bytes(extension, &build(items))
    }

    fn from_bytes(extension: &str, bytes: &[u8]) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(format!("archive.{extension}"));
        fs::write(&path, bytes)?;
        Ok(Self { dir, path })
    }

    fn out(&self) -> std::path::PathBuf {
        self.dir.path().join("out")
    }

    fn names(&self) -> Result<Vec<String>> {
        let entries = list(&self.path, &Job::default())?;
        Ok(entries.into_iter().map(|e| e.name).collect())
    }

    fn edit(&self, changes: &Edits) -> Result<std::path::PathBuf> {
        let extension = self.path.extension().unwrap().to_str().unwrap();
        let output = self.dir.path().join(format!("edited.{extension}"));
        edit(&self.path, &output, changes, &Job::default())?;
        Ok(output)
    }

    /// The operation must fail for this reason and leave nothing behind.
    #[track_caller]
    fn refuses<T>(&self, action: &str, result: Result<T>, reason: &str) {
        let path = self.path.display();
        let Err(error) = result else {
            panic!("{action} accepted {path}, expected: {reason}");
        };
        let error = format!("{error:#}");
        assert!(error.contains(reason), "{action} {path}: {error}");
        assert_eq!(fs::read_dir(self.dir.path()).unwrap().count(), 1);
    }

    #[track_caller]
    fn refuses_all(&self, reason: &str) {
        let job = Job::default();
        self.refuses("list", list(&self.path, &job), reason);
        self.refuses_reading(reason);
    }

    #[track_caller]
    fn refuses_reading(&self, reason: &str) {
        let job = Job::default();
        self.refuses("test", test(&self.path, &job), reason);
        self.refuses("extract", extract(&self.path, &self.out(), &job), reason);
    }
}

fn skip() -> Job {
    let mut job = Job::default();
    job.options.links = LinkPolicy::Skip;
    job
}

fn remove(name: &str) -> Edits {
    Edits {
        remove: vec![name.into()],
        ..Edits::default()
    }
}

fn rename(from: &str, to: &str) -> Edits {
    Edits {
        rename: vec![(from.into(), to.into())],
        ..Edits::default()
    }
}

#[test]
fn zip_with_two_entries_of_one_name_is_refused() -> Result<()> {
    let reason = "Duplicate ZIP member names";
    let link = unix(empty("d/"), LINK);
    for items in [
        [file("a"), file("b"), empty("a")],
        // Only a folder without content can be repeated.
        [file("d/"), file("b"), empty("d/")],
        [empty("d/"), file("b"), file("d/")],
        [link, file("b"), empty("d/")],
        [empty("d/"), file("b"), link],
    ] {
        let sample = Sample::new(ZIP, &items)?;
        sample.refuses_all(reason);
        sample.refuses("edit", sample.edit(&remove("b")), reason);
        let one = extract_member(&sample.path, &sample.out(), "b", 8, &Job::default());
        sample.refuses("select", one, reason);
    }
    Ok(())
}

#[test]
fn zip_with_a_repeated_folder_opens() -> Result<()> {
    for before in [vec![], b"program in front of the archive".to_vec()] {
        // Two programs can store other attributes for the same folder.
        let items = [
            unix(empty("d/"), 0o040777),
            file("d/a"),
            dos(empty("d/"), DOS_FOLDER),
            unix(empty("d/"), 0o040700),
        ];
        let mut bytes = before;
        bytes.extend(zip(&items));
        let sample = Sample::from_bytes("zip", &bytes)?;
        let job = Job::default();
        assert_eq!(sample.names()?, ["d", "d/a"]);
        assert_eq!(test(&sample.path, &job)?.count, 2);
        assert_eq!(extract(&sample.path, &sample.out(), &job)?.count, 2);
        assert_eq!(fs::read(sample.out().join("d/a"))?, DATA);
        let edited = sample.edit(&rename("d/a", "d/b"))?;
        assert_eq!(test(&edited, &job)?.count, 2);
    }
    Ok(())
}

#[test]
fn links_are_refused_or_skipped_in_every_format() -> Result<()> {
    let target = Item {
        data: b"target",
        ..file("dir/alias")
    };
    let link = unix(target, LINK);
    for (format, link) in [
        (ZIP, link),
        (SEVEN, link),
        (SEVEN, dos(target, REPARSE)),
        (RAR, link),
    ] {
        let sample = Sample::new(format, &[file("first"), link, file("last")])?;
        sample.refuses_all("dir/alias");
        // The app offers to skip what is called a link and nothing else.
        let refused = extract(&sample.path, &sample.out(), &Job::default()).unwrap_err();
        let refused = format!("{refused:#}");
        let text = format!("Unsupported {} link ", format.0.to_uppercase());
        let (_, name) = refused.split_once(&text).expect(&refused);
        assert!(!name.starts_with("or "), "{refused}");
        let job = skip();
        assert_eq!(extract(&sample.path, &sample.out(), &job)?.count, 2);
        assert_eq!(job.skipped_links(), [Path::new("dir/alias")]);
        assert!(!sample.out().join("dir").exists());
        for name in ["first", "last"] {
            assert_eq!(fs::read(sample.out().join(name))?, DATA);
        }
    }
    Ok(())
}

#[test]
fn devices_and_pipes_in_zip_7z_and_rar_are_refused() -> Result<()> {
    for mode in SPECIAL {
        for format in [ZIP, SEVEN, RAR, OLD_RAR] {
            let items = [unix(file("first"), 0o100644), unix(empty("dir/pipe"), mode)];
            let sample = Sample::new(format, &items)?;
            sample.refuses_all("dir/pipe");
            let result = extract(&sample.path, &sample.out(), &skip());
            sample.refuses("skip links", result, "dir/pipe");
        }
    }
    Ok(())
}

#[test]
fn files_with_unusual_attributes_stay_ordinary() -> Result<()> {
    // OneDrive marks its files as reparse points and pins them. An integrity
    // stream of ReFS uses the bit that marks a Unix type in 7Z.
    let onedrive = REPARSE | 0x8_0020;
    for (format, item) in [
        (ZIP, dos(file("a"), onedrive)),
        (RAR, dos(file("a"), onedrive)),
        (SEVEN, dos(file("a"), 0x8_8020)),
        (SEVEN, dos(file("a"), 0x2000_0020)),
        (ZIP, unix(file("a"), 0o644)),
        (SEVEN, unix(file("a"), 0o100644)),
        (RAR, unix(file("a"), 0o100644)),
        // A type in the upper half means nothing in a file made by DOS.
        (ZIP, dos(file("a"), LINK << 16)),
    ] {
        let sample = Sample::new(format, &[item])?;
        assert_eq!(sample.names()?, ["a"]);
        assert_eq!(test(&sample.path, &Job::default())?.bytes, 8);
        let job = skip();
        extract(&sample.path, &sample.out(), &job)?;
        assert!(job.skipped_links().is_empty());
        assert_eq!(fs::read(sample.out().join("a"))?, DATA);
    }
    Ok(())
}

#[test]
fn folders_without_a_slash_are_folders() -> Result<()> {
    let folder = dos(empty("folder"), DOS_FOLDER);
    let directory = unix(empty("folder"), 0o040755);
    for (format, folder) in [
        (ZIP, folder),
        (ZIP, directory),
        (RAR, folder),
        (RAR, directory),
        (CAB, folder),
    ] {
        let child = if format.0 == "cab" {
            r"folder\a"
        } else {
            "folder/a"
        };
        let last = Item {
            name: "bare",
            ..folder
        };
        let sample = Sample::new(format, &[folder, file(child), last])?;
        let job = Job::default();
        let entries = list(&sample.path, &job)?;
        let entries: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.dir)).collect();
        let expected = [("folder", true), ("folder/a", false), ("bare", true)];
        assert_eq!(entries, expected);
        assert_eq!(test(&sample.path, &job)?.count, 3);
        assert_eq!(extract(&sample.path, &sample.out(), &job)?.count, 3);
        assert!(sample.out().join("bare").is_dir());
        assert_eq!(fs::read(sample.out().join("folder/a"))?, DATA);
        let one = sample.dir.path().join("one");
        extract_member(&sample.path, &one, "folder/a", 8, &job)?;
        assert_eq!(fs::read(one.join("folder/a"))?, DATA);
        let none = sample.dir.path().join("none");
        assert!(extract_member(&sample.path, &none, "bare", 0, &job).is_err());
        if format.0 == "zip" {
            let edited = sample.edit(&rename("folder", "other"))?;
            let names = list(&edited, &job)?;
            assert!(names.iter().any(|e| e.name == "other" && e.dir));
        }
    }
    // A file keeps its type if its size or its Unix type says so.
    let marked = Item {
        attributes: DOS_FOLDER,
        ..unix(empty("a"), 0o100644)
    };
    for (format, item) in [
        (ZIP, dos(file("a"), DOS_FOLDER)),
        (ZIP, marked),
        // Write access of the group has the same value as the DOS attribute.
        (RAR, unix(empty("a"), 0o100664)),
        (OLD_RAR, unix(empty("a"), 0o100664)),
    ] {
        let sample = Sample::new(format, &[item])?;
        assert!(!list(&sample.path, &Job::default())?[0].dir);
        extract(&sample.path, &sample.out(), &Job::default())?;
        assert!(sample.out().join("a").is_file());
    }
    Ok(())
}

/// A QFold v6 archive in which the file `c/b` became `a/b`. The third file
/// has the given size.
fn conflicting_qfold(size: usize) -> Result<Vec<u8>> {
    let dir = tempfile::tempdir()?;
    let inputs = ["a", "x", "z"].map(|name| dir.path().join(name));
    for input in &inputs {
        fs::write(input, DATA)?;
    }
    // Bytes that do not compress fill several frames.
    let mut seed = 1u32;
    let noise = |_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as u8
    };
    // Another content than "a", so that it is not stored as a copy.
    fs::write(&inputs[1], b"other")?;
    fs::write(&inputs[2], (0..size).map(noise).collect::<Vec<_>>())?;
    let archive = dir.path().join("archive.qfold");
    let edited = dir.path().join("edited.qfold");
    let job = Job::default();
    create(&archive, &inputs, &job)?;
    edit(&archive, &edited, &rename("x", "c/b"), &job)?;
    let bytes = fs::read(edited)?;
    let (body, footer) = bytes.split_at(bytes.len() - 56);
    let size = |at: usize| u64::from_le_bytes(footer[at..at + 8].try_into().unwrap()) as usize;
    let (body, packed) = body.split_at(body.len() - size(0));
    let mut directory = zstd::bulk::decompress(packed, size(8))?;
    let at = directory.windows(3).position(|w| w == b"c/b").unwrap();
    directory[at] = b'a';
    let packed = zstd::bulk::compress(&directory, 5)?;
    Ok([
        body,
        &packed,
        &(packed.len() as u64).to_le_bytes(),
        &footer[8..16],
        &Sha256::digest(&packed),
        &footer[48..],
    ]
    .concat())
}

#[test]
fn a_file_used_as_a_folder_is_named() -> Result<()> {
    let reason = "File used as a directory in ";
    for format in [TAR, ZIP, SEVEN, RAR, CAB] {
        let (child, deep) = if format.0 == "cab" {
            (r"a\b", r"n\a\b\c")
        } else {
            ("a/b", "n/a/b/c")
        };
        for (items, name) in [
            ([file("a"), file(child)], "a/b"),
            ([file(child), file("a")], "a/b"),
        ] {
            let sample = Sample::new(format, &items)?;
            sample.refuses_reading(&format!("{reason}{name}"));
        }
        // Extraction succeeds on drives that tell "A" and "a" apart.
        let sample = Sample::new(format, &[file("A"), file(child)])?;
        let result = test(&sample.path, &Job::default());
        sample.refuses("test", result, &format!("{reason}a/b"));
        let parent = child.replace("a", "n").replace("b", "a");
        for items in [[file(&parent), file(deep)], [file(deep), file(&parent)]] {
            let sample = Sample::new(format, &items)?;
            sample.refuses_reading(&format!("{reason}n/a/b"));
        }
        // Folders that have no entry of their own are fine in any order.
        let other = child.replace("a", "c");
        let items = [file(child), file(&other), file(deep), file("b")];
        let sample = Sample::new(format, &items)?;
        assert_eq!(test(&sample.path, &Job::default())?.count, 4);
        extract(&sample.path, &sample.out(), &Job::default())?;
    }
    // On Windows small files of an archive with several frames have their own
    // way to the disk.
    for size in [0, 12 << 20] {
        let sample = Sample::from_bytes("qfold", &conflicting_qfold(size)?)?;
        sample.refuses_reading(&format!("{reason}a/b"));
    }
    // A link is no folder either.
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    builder.append_link(&mut header, "a", "c")?;
    for name in ["c", "a/b"] {
        let mut header = tar::Header::new_gnu();
        header.set_size(8);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, DATA)?;
    }
    let sample = Sample::from_bytes("tar", &builder.into_inner()?)?;
    let result = test(&sample.path, &Job::default());
    sample.refuses("test", result, "File used as a directory in a/b");
    Ok(())
}

#[test]
fn an_entry_that_cannot_be_created_is_named() -> Result<()> {
    let name = "n".repeat(300);
    for format in [TAR, ZIP, SEVEN, RAR] {
        for name in [name.clone(), format!("{name}/a")] {
            let sample = Sample::new(format, &[file(&name)])?;
            let result = extract(&sample.path, &sample.out(), &Job::default());
            sample.refuses("extract", result, &format!("Restoring {name}"));
        }
    }
    Ok(())
}

#[test]
fn renaming_refuses_a_part_that_no_system_can_create() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("a");
    fs::write(&input, DATA)?;
    let job = Job::default();
    // The last one has 256 UTF-16 units in 128 characters.
    let wide = "\u{1f980}";
    for extension in ["zip", "7z", "qfold"] {
        let archive = dir.path().join(format!("archive.{extension}"));
        create(&archive, std::slice::from_ref(&input), &job)?;
        let run = |name: String| -> Result<Summary> {
            let output = archive.with_extension(format!("new.{extension}"));
            let result = edit(&archive, &output, &rename("a", &name), &job);
            assert_eq!(output.exists(), result.is_ok());
            if output.exists() {
                test(&output, &job)?;
                fs::remove_file(output)?;
            }
            result
        };
        for name in [
            "n".repeat(256),
            format!("{}/a", "n".repeat(256)),
            wide.repeat(128),
        ] {
            let error = format!("{:#}", run(name.clone()).unwrap_err());
            assert!(error.contains("longer than 255"), "{error}");
            assert!(error.contains(&name), "{error}");
        }
        for name in [
            "n".repeat(255),
            format!("{0}/{0}", "n".repeat(255)),
            format!("{}n", wide.repeat(127)),
        ] {
            run(name)?;
        }
    }
    Ok(())
}

#[test]
fn names_fold_letter_by_letter_as_on_windows() -> Result<()> {
    // Lower case of a whole word ends in another sigma than of its letters.
    let sample = Sample::new(ZIP, &[file("ΛΟΓΟΣ"), file("λογοσ")])?;
    sample.refuses_all("Duplicate path: λογοσ");
    let sample = Sample::new(ZIP, &[file("ΛΟΓΟΣ"), file("λογοσ/a")])?;
    let result = test(&sample.path, &Job::default());
    sample.refuses("test", result, "File used as a directory in λογοσ/a");
    let sample = Sample::new(ZIP, &[file("a"), file("b")])?;
    let changes = Edits {
        rename: vec![("a".into(), "ΛΟΓΟΣ".into()), ("b".into(), "λογοσ/a".into())],
        ..Edits::default()
    };
    let result = sample.edit(&changes);
    sample.refuses("edit", result, "File used as a directory in λογοσ/a");
    Ok(())
}

fn lz4(data: &[u8]) -> Vec<u8> {
    use lz4_flex::frame::{FrameEncoder, FrameInfo};
    let info = FrameInfo::new().content_checksum(true);
    let mut encoder = FrameEncoder::with_frame_info(info, Vec::new());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn lz4_reads_every_frame() -> Result<()> {
    let tar = tar(&[file("a"), file("b")]);
    let whole = lz4(&tar);
    let (first, second) = tar.split_at(700);
    let (first, second) = (lz4(first), lz4(second));
    let skippable = b"\x50\x2a\x4d\x18\x04\0\0\0skip".as_slice();
    let last = b"\x5f\x2a\x4d\x18\0\0\0\0".as_slice();
    // An old frame has no end mark. The end of the file ends it.
    let mut old = b"\x02\x21\x4c\x18".to_vec();
    let block = lz4_flex::block::compress(&tar);
    old.extend((block.len() as u32).to_le_bytes());
    old.extend(block);
    // Blocks without content, packed and stored, after the 7 bytes of the
    // header and in front of the end mark and the checksum.
    let empty = b"\x01\0\0\0\0\0\0\0\x80".as_slice();
    let (header, body) = whole.split_at(7);
    let (body, mark) = body.split_at(body.len() - 8);
    let empty_blocks = [header, empty, body, empty, mark].concat();
    for parts in [
        vec![&whole[..]],
        vec![&first, &second],
        vec![skippable, &whole],
        vec![&whole, skippable],
        vec![skippable, last, &first, last, skippable, &second, last],
        vec![&first, &lz4(b""), &second],
        vec![&old],
        vec![&empty_blocks],
        vec![&empty_blocks, &lz4(b"")],
    ] {
        let sample = Sample::from_bytes("tar.lz4", &parts.concat())?;
        let job = Job::default();
        assert_eq!(sample.names()?, ["a", "b"]);
        assert_eq!(test(&sample.path, &job)?.count, 2);
        extract(&sample.path, &sample.out(), &job)?;
        assert_eq!(fs::read(sample.out().join("b"))?, DATA);
    }
    let zeros = lz4(&[0; 512]);
    for (extra, reason) in [
        (b"x".as_slice(), "Unexpected data after an LZ4 frame"),
        (b"trailing data", "Unexpected data after an LZ4 frame"),
        (&[0; 512], "Unexpected data after an LZ4 frame"),
        (&skippable[..10], "Incomplete skippable LZ4 frame"),
        (&skippable[..6], "Incomplete skippable LZ4 frame"),
        (&whole, "Unexpected data after TAR marker"),
        (&whole[..4], "Incomplete LZ4 frame"),
        (&whole[..9], "Incomplete LZ4 frame"),
        (&zeros[..zeros.len() - 8], "Incomplete LZ4 frame"),
    ] {
        let sample = Sample::from_bytes("tar.lz4", &[&whole, extra].concat())?;
        sample.refuses_all(reason);
    }
    // The checksum at the end was cut off.
    for archive in [&whole, &empty_blocks] {
        let sample = Sample::from_bytes("tar.lz4", &archive[..archive.len() - 8])?;
        sample.refuses_all("Incomplete LZ4 frame");
    }
    for next in [&whole, &old, skippable] {
        let sample = Sample::from_bytes("tar.lz4", &[&old, next].concat())?;
        sample.refuses_all("Unsupported LZ4 frame after an old one");
    }
    Ok(())
}

#[test]
fn other_zip_entries_do_not_block_the_selected_file() -> Result<()> {
    let items = [
        unix(file("link"), LINK),
        unix(empty("pipe"), SPECIAL[0]),
        dos(file("cloud"), REPARSE),
        dos(file("folder"), DOS_FOLDER),
        file("a"),
    ];
    let sample = Sample::new(ZIP, &items)?;
    let job = Job::default();
    for (name, size) in [("link", 8), ("pipe", 0), ("cloud", 8), ("folder", 8)] {
        let result = extract_member(&sample.path, &sample.out(), name, size, &job);
        let reason = format!("Unsupported ZIP link or special entry {name:?}");
        sample.refuses("select", result, &reason);
    }
    extract_member(&sample.path, &sample.out(), "a", 8, &job)?;
    assert_eq!(fs::read(sample.out().join("a"))?, DATA);
    // The rules for names still hold for every entry.
    for (other, reason) in [
        (file("../b"), "Unsafe"),
        (file("/b"), "Absolute path"),
        (file("A"), "Duplicate path"),
    ] {
        let sample = Sample::new(ZIP, &[other, file("a")])?;
        let result = extract_member(&sample.path, &sample.out(), "a", 8, &job);
        sample.refuses("select", result, reason);
    }
    Ok(())
}

#[test]
fn a_zip_edit_keeps_unix_permissions() -> Result<()> {
    let items = [
        unix(empty("bin/"), 0o042775),
        unix(file("bin/run.sh"), 0o104775),
        unix(file("bin/shared"), 0o100666),
        unix(file("Größe"), 0o100640),
        unix(file("typeless"), 0o700),
        file("dos"),
        file("gone"),
    ];
    let sample = Sample::new(ZIP, &items)?;
    let added = sample.dir.path().join("added");
    fs::write(&added, DATA)?;
    let changes = Edits {
        add: vec![added.clone()],
        remove: vec!["gone".into()],
        rename: vec![("bin".into(), "tools".into())],
        ..Edits::default()
    };
    let edited = sample.edit(&changes)?;
    // What a new archive stores for the same files.
    let plain = sample.dir.path().join("plain.zip");
    create(&plain, &[added], &Job::default())?;
    let read = |path: &Path| -> Result<Vec<(String, u8, u32)>> {
        let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
        let mut modes = Vec::new();
        for i in 0..zip.len() {
            let item = zip.by_index_raw(i)?;
            let mode = item.external_attributes() >> 16;
            modes.push((item.name()?.into_owned(), u8::from(item.system()), mode));
        }
        modes.sort();
        Ok(modes)
    };
    let own = read(&plain)?.remove(0);
    let modes = read(&edited)?;
    let carried = |name: &str, mode| (name.to_owned(), UNIX, mode);
    let expected = [
        carried("Größe", 0o100640),
        own.clone(),
        carried("tools/", 0o040775),
        carried("tools/run.sh", 0o100775),
        carried("tools/shared", 0o100666),
        carried("typeless", 0o100700),
    ];
    let (dos, others): (Vec<_>, Vec<_>) = modes.into_iter().partition(|m| m.0 == "dos");
    assert_eq!(others, expected);
    // On Windows an entry without a Unix mode is written like a new file.
    #[cfg(windows)]
    assert_eq!((dos[0].1, dos[0].2), (own.1, own.2));
    assert_eq!(dos.len(), 1);
    // Extraction still removes the write access of others.
    let out = sample.out();
    extract(&edited, &out, &Job::default())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |name| out.join(name).metadata().unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode("tools/run.sh"), 0o755);
        assert_eq!(mode("tools/shared"), 0o644);
    }
    assert_eq!(fs::read(out.join("tools/run.sh"))?, DATA);
    Ok(())
}

#[test]
fn old_lz4_frames_can_follow_other_frames() -> Result<()> {
    let tar = tar(&[file("a"), file("b")]);
    let (first, second) = tar.split_at(700);
    let old = |data: &[u8]| {
        let block = lz4_flex::block::compress(data);
        let size = (block.len() as u32).to_le_bytes();
        [b"\x02\x21\x4c\x18".as_slice(), &size, &block].concat()
    };
    let sample = Sample::from_bytes("tar.lz4", &[lz4(first), old(second)].concat())?;
    assert_eq!(sample.names()?, ["a", "b"]);
    assert_eq!(test(&sample.path, &Job::default())?.count, 2);
    extract(&sample.path, &sample.out(), &Job::default())?;
    assert_eq!(fs::read(sample.out().join("b"))?, DATA);
    Ok(())
}

#[test]
fn a_file_with_content_is_never_a_folder() -> Result<()> {
    for format in [ZIP, RAR, CAB] {
        let sample = Sample::new(format, &[dos(file("a"), DOS_FOLDER)])?;
        let entries = list(&sample.path, &Job::default())?;
        assert!(!entries[0].dir, "{}", format.0);
        assert_eq!(test(&sample.path, &Job::default())?.bytes, 8);
        extract(&sample.path, &sample.out(), &Job::default())?;
        assert_eq!(fs::read(sample.out().join("a"))?, DATA);
    }
    Ok(())
}

#[test]
fn a_rar_file_copy_is_not_skipped_as_a_link() -> Result<()> {
    let mut bytes = rar(&[file("a")]);
    // Put the copy in front of the block that ends the archive.
    let end = bytes.split_off(bytes.len() - 8);
    // The last record of the header says that "copy" has the content of "a".
    let redirect = [5, 5, 0, 1, b'a'];
    let mut header = vec![2, 3, redirect.len() as u8 + 1, 0, 4, DATA.len() as u8, 0x20];
    header.extend(crc32fast::hash(DATA).to_le_bytes());
    header.extend([0, 0, 4]);
    header.extend(b"copy");
    header.push(redirect.len() as u8);
    header.extend(redirect);
    header.insert(0, header.len() as u8);
    bytes.extend(crc32fast::hash(&header).to_le_bytes());
    bytes.extend(header);
    bytes.extend(end);
    let sample = Sample::from_bytes("rar", &bytes)?;
    let reason = "Unsupported RAR link or encryption \"copy\"";
    sample.refuses_all(reason);
    let result = extract(&sample.path, &sample.out(), &skip());
    sample.refuses("skip links", result, reason);
    Ok(())
}

#[test]
fn a_zip_edit_finds_the_permissions_of_names_that_start_with_a_dot() -> Result<()> {
    let sample = Sample::new(ZIP, &[unix(file("./run.sh"), 0o100755), file("b")])?;
    let edited = sample.edit(&remove("b"))?;
    let mut zip = zip::ZipArchive::new(fs::File::open(edited)?)?;
    let item = zip.by_index_raw(0)?;
    assert_eq!(item.name()?, "run.sh");
    assert_eq!(item.external_attributes() >> 16, 0o100755);
    assert_eq!(u8::from(item.system()), UNIX);
    Ok(())
}

#[test]
fn zip_duplicates_are_found_after_comments_and_extra_fields() -> Result<()> {
    let plain = zip(&[empty("d/"), file("a"), empty("a")]);
    let start = plain.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    // The lengths of the extra field and the comment, and a record of 6 bytes
    // that fits both.
    for length in [30, 32] {
        let mut bytes = plain.clone();
        bytes[start + length] = 6;
        let after = start + 46 + "d/".len();
        bytes.splice(after..after, *b"\xfe\xca\x02\0ab");
        let size = bytes.len() - 10;
        bytes[size] += 6;
        let sample = Sample::from_bytes("zip", &bytes)?;
        sample.refuses_all("Duplicate ZIP member names");
    }
    Ok(())
}

#[test]
fn a_repeated_zip_folder_can_hide_no_content() -> Result<()> {
    // The checksum of these bytes is 0, like that of no content.
    let hidden = Item {
        data: b"\x9d\x0a\xd9\x6d",
        ..file("d/")
    };
    assert_eq!(crc32fast::hash(hidden.data), 0);
    let sample = Sample::new(ZIP, &[hidden, file("b"), empty("d/")])?;
    sample.refuses_all("Duplicate ZIP member names");
    Ok(())
}

#[test]
fn a_tar_link_in_the_place_of_a_folder_is_named() -> Result<()> {
    let mut builder = tar::Builder::new(Vec::new());
    for name in ["dir/target", "dir/alias/a"] {
        let mut header = tar::Header::new_gnu();
        header.set_size(8);
        header.set_mode(0o644);
        builder.append_data(&mut header, name, DATA)?;
    }
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    builder.append_link(&mut header, "dir/alias", "target")?;
    let sample = Sample::from_bytes("tar", &builder.into_inner()?)?;
    let mut job = Job::default();
    job.options.links = LinkPolicy::Preserve;
    let result = extract(&sample.path, &sample.out(), &job);
    let reason = "File used as a directory in dir/alias/a";
    sample.refuses("extract", result, reason);
    Ok(())
}

#[test]
fn a_listing_shows_a_file_used_as_a_folder() -> Result<()> {
    for format in [TAR, ZIP, SEVEN, RAR] {
        let sample = Sample::new(format, &[file("a"), file("a/b")])?;
        assert_eq!(sample.names()?, ["a", "a/b"]);
    }
    let sample = Sample::from_bytes("qfold", &conflicting_qfold(0)?)?;
    assert_eq!(sample.names()?.len(), 3);
    Ok(())
}

#[test]
fn a_zip_edit_takes_windows_attributes_for_no_permissions() -> Result<()> {
    // A file that OneDrive keeps on the disk, stored by a writer that marks
    // its entries as made on NTFS.
    let mut bytes = zip(&[dos(file("a"), 0x8_0020), file("b")]);
    let start = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bytes[start + 5] = 11;
    let sample = Sample::from_bytes("zip", &bytes)?;
    extract(&sample.path, &sample.out(), &Job::default())?;
    assert_eq!(
        fs::read(sample.out().join("a"))?,
        fs::read(sample.out().join("b"))?
    );
    let edited = sample.edit(&remove("b"))?;
    let mut zip = zip::ZipArchive::new(fs::File::open(edited)?)?;
    let mode = zip.by_index_raw(0)?.external_attributes() >> 16;
    assert_eq!(mode & 0o600, 0o600, "{mode:o}");
    Ok(())
}
