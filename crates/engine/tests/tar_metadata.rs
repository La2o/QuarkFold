//! TAR records that describe other entries: PAX headers and GNU long names.
use anyhow::{Context, Result};
use quarkfold_engine::{Edits, Job, LinkPolicy, edit, extract, extract_member, list, test};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tar::EntryType;

const DATA: &[u8] = b"content";
const LIMIT: usize = 1 << 20;
const GLOBAL: EntryType = EntryType::XGlobalHeader;
const PAX: EntryType = EntryType::XHeader;
const NAME: EntryType = EntryType::GNULongName;
const LINK: EntryType = EntryType::GNULongLink;

/// One TAR entry. Its header can declare another size than the data has.
fn entry(kind: EntryType, name: &str, size: usize, data: &[u8]) -> Vec<u8> {
    let mut header = tar::Header::new_ustar();
    header.set_path(name).unwrap();
    header.set_entry_type(kind);
    header.set_mode(0o755);
    header.set_mtime(1_600_000_000);
    header.set_size(size as u64);
    header.set_cksum();
    let mut out = header.as_bytes().to_vec();
    out.extend(data);
    out.resize(out.len().next_multiple_of(512), 0);
    out
}

fn file(name: &str) -> Vec<u8> {
    entry(EntryType::Regular, name, DATA.len(), DATA)
}

fn extension(kind: EntryType, data: &[u8]) -> Vec<u8> {
    entry(kind, "extension", data.len(), data)
}

fn records(values: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, value) in values {
        let rest = key.len() + value.len() + 3;
        let mut size = rest + 1;
        while size != rest + size.to_string().len() {
            size += 1;
        }
        out.extend(format!("{size} {key}={value}\n").bytes());
    }
    out
}

fn pax(kind: EntryType, values: &[(&str, &str)]) -> Vec<u8> {
    extension(kind, &records(values))
}

fn finish(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = parts.concat();
    out.resize(out.len() + 1024, 0);
    out
}

fn gzip(tar: &[u8]) -> Result<Vec<u8>> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(tar)?;
    Ok(gzip.finish()?)
}

/// An early QFold archive that stores its TAR stream unchanged.
fn qfold(version: u8, tar: &[u8]) -> Vec<u8> {
    let mut out = b"QFAR\r\n\x1a".to_vec();
    out.push(version);
    for block in tar.chunks(256 << 10) {
        out.push(0);
        for value in [block.len() as u32; 2] {
            out.extend(value.to_le_bytes());
        }
        out.extend(crc32fast::hash(block).to_le_bytes());
        out.extend(block);
    }
    out.push(255);
    out.extend((tar.len() as u64).to_le_bytes());
    out.extend(crc32fast::hash(tar).to_le_bytes());
    out
}

/// Every operation must fail for the given reason and leave nothing behind.
fn refused(extension: &str, archive: &[u8], reason: &str) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("archive").with_extension(extension);
    fs::write(&path, archive)?;
    let output = dir.path().join("out");
    let mut skip = Job::default();
    skip.options.links = LinkPolicy::Skip;
    let job = Job::default();
    for (action, result) in [
        ("list", list(&path, &job).map(|_| ())),
        ("test", test(&path, &job).map(|_| ())),
        ("extract", extract(&path, &output, &job).map(|_| ())),
        ("skip links", extract(&path, &output, &skip).map(|_| ())),
        (
            "select",
            extract_member(&path, &output, "first", DATA.len() as u64, &job).map(|_| ()),
        ),
    ] {
        // Early QFold versions cannot restore a single file.
        if action == "select" && extension == "qfold" {
            continue;
        }
        let error = match result {
            Ok(()) => anyhow::bail!("{action} accepted an archive: {reason}"),
            Err(e) => format!("{e:#}"),
        };
        assert!(error.contains(reason), "{action}: {error}");
        assert_eq!(fs::read_dir(dir.path())?.count(), 1, "{action}");
    }
    Ok(())
}

/// Restore an archive and return the names in it.
fn restored(tar: &[u8], check: impl Fn(&Path) -> Result<()>) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for (extension, bytes) in [("tar", tar.to_vec()), ("tar.gz", gzip(tar)?)] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("archive").with_extension(extension);
        fs::write(&path, bytes)?;
        let job = Job::default();
        names = list(&path, &job)?.into_iter().map(|e| e.name).collect();
        assert_eq!(test(&path, &job)?.count, names.len());
        let output = dir.path().join("out");
        assert_eq!(extract(&path, &output, &job)?.count, names.len());
        check(&output)?;
    }
    Ok(names)
}

#[test]
fn sparse_files_are_refused_by_name() -> Result<()> {
    let map = "0,7,1048569,0";
    for (name, values) in [
        (
            "big.bin",
            vec![
                ("GNU.sparse.size", "1048576"),
                ("GNU.sparse.numblocks", "1"),
                ("GNU.sparse.offset", "0"),
                ("GNU.sparse.numbytes", "7"),
            ],
        ),
        (
            "real name.bin",
            vec![
                ("GNU.sparse.size", "1048576"),
                ("GNU.sparse.numblocks", "2"),
                ("GNU.sparse.name", "real name.bin"),
                ("GNU.sparse.map", map),
            ],
        ),
        (
            "real name.bin",
            vec![
                ("GNU.sparse.major", "1"),
                ("GNU.sparse.minor", "0"),
                ("GNU.sparse.name", "real name.bin"),
                ("GNU.sparse.realsize", "1048576"),
            ],
        ),
        // Two line breaks in a value end the record for a reader of lines.
        (
            "big.bin",
            vec![
                ("SCHILY.xattr.user.note", "one\n\ntwo"),
                ("GNU.sparse.map", map),
            ],
        ),
    ] {
        let tar = finish(&[file("first"), pax(PAX, &values), file("big.bin")]);
        let reason = format!("Unsupported sparse TAR file {name:?}");
        refused("tar", &tar, &reason)?;
        refused("tar.gz", &gzip(&tar)?, &reason)?;
    }
    // A damaged line does not hide the rest.
    let damaged = [b"99 lost\n".to_vec(), records(&[("GNU.sparse.map", map)])].concat();
    let tar = finish(&[extension(PAX, &damaged), file("big.bin")]);
    refused("tar", &tar, "Unsupported sparse TAR file \"big.bin\"")?;
    // Nothing follows the header, so its type alone must be the reason. The list
    // of parts could be much larger than the compressed archive.
    let mut header = tar::Header::new_gnu();
    header.set_path("big.bin")?;
    header.set_entry_type(EntryType::GNUSparse);
    header.set_size(0);
    header.as_gnu_mut().unwrap().isextended[0] = 1;
    header.set_cksum();
    let tar = [file("first"), header.as_bytes().to_vec()].concat();
    let reason = "Unsupported sparse TAR file \"big.bin\"";
    refused("tar", &tar, reason)?;
    refused("tar.gz", &gzip(&tar)?, reason)?;
    // Only the keys count, not text that looks like one.
    let values = [("comment", "GNU.sparse.map=0\n25 GNU.sparse.name=other\n")];
    let tar = finish(&[pax(PAX, &values), file("GNU.sparse.name")]);
    assert_eq!(restored(&tar, |_| Ok(()))?, ["GNU.sparse.name"]);
    Ok(())
}

#[test]
fn global_headers_are_not_entries() -> Result<()> {
    let commit = [("comment", "2f59d61d0ab5ee4b9b9ba4b9d3a0ea6f5d6bd3a1")];
    let long = "folder/".repeat(20) + "file";
    let tar = finish(&[
        pax(GLOBAL, &commit),
        pax(GLOBAL, &[("mtime", "5"), ("uname", "someone")]),
        file("first"),
        pax(GLOBAL, &commit),
        pax(PAX, &[("path", &long)]),
        file("short"),
        pax(GLOBAL, &commit),
    ]);
    let names = restored(&tar, |output| {
        assert_eq!(fs::read(output.join("first"))?, DATA);
        assert_eq!(fs::read(output.join(&long))?, DATA);
        let date = fs::metadata(output.join("first"))?.modified()?;
        assert_eq!(date, UNIX_EPOCH + Duration::from_secs(1_600_000_000));
        Ok(())
    })?;
    assert_eq!(names, ["first", &long]);

    // The limit on entries does not count them either.
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("archive.tar");
    fs::write(&path, &tar)?;
    let mut job = Job::default();
    job.options.max_entries = 2;
    assert_eq!(list(&path, &job)?.len(), 2);
    extract_member(
        &path,
        &dir.path().join("out"),
        "first",
        DATA.len() as u64,
        &job,
    )?;
    assert_eq!(fs::read(dir.path().join("out/first"))?, DATA);
    Ok(())
}

#[test]
fn global_values_that_change_files_are_refused() -> Result<()> {
    for key in ["path", "linkpath", "size", "GNU.sparse.name"] {
        let values = [("SCHILY.xattr.user.note", "one\n\ntwo"), (key, "7")];
        let tar = finish(&[file("first"), pax(GLOBAL, &values), file("second")]);
        let reason = format!("Unsupported global TAR value {key:?}");
        refused("tar", &tar, &reason)?;
        refused("tar.gz", &gzip(&tar)?, &reason)?;
    }
    // The tar crate would apply the PAX values to the global header.
    for before in [
        pax(PAX, &[("path", "other")]),
        extension(NAME, b"other\0"),
        [extension(LINK, b"other\0"), pax(PAX, &[("path", "other")])].concat(),
    ] {
        let global = pax(GLOBAL, &[("comment", "text")]);
        let tar = finish(&[file("first"), before, global, file("second")]);
        refused("tar", &tar, "Unsupported global TAR header between")?;
    }
    Ok(())
}

#[test]
fn huge_metadata_is_refused_before_it_is_read() -> Result<()> {
    let reason = "TAR name or metadata record is larger than 1 MiB";
    let comment = pax(PAX, &[("comment", "text")]);
    let sized = [
        pax(PAX, &[("size", "1000")]),
        entry(EntryType::Regular, "second", 3, &[7; 1000]),
    ]
    .concat();
    for kind in [NAME, LINK, PAX, GLOBAL] {
        for before in [
            vec![],
            file("first"),
            [file("first"), sized.clone()].concat(),
            extension(if kind == LINK { NAME } else { LINK }, b"name\0"),
            [pax(GLOBAL, &[]), pax(GLOBAL, &[("comment", "text")])].concat(),
            if kind == PAX {
                [extension(NAME, b"name\0"), extension(LINK, b"name\0")].concat()
            } else {
                [
                    comment.clone(),
                    extension(if kind == LINK { NAME } else { LINK }, b"name\0"),
                ]
                .concat()
            },
        ] {
            // Nothing follows the header, so only its size can be the reason.
            for size in [LIMIT + 1, 1 << 33] {
                let tar = [before.clone(), entry(kind, "extension", size, b"")].concat();
                refused("tar", &tar, reason)?;
                refused("tar.gz", &gzip(&tar)?, reason)?;
            }
        }
    }
    let tar = finish(&[extension(NAME, &vec![b'a'; 4 * LIMIT]), file("first")]);
    for version in 1..=4 {
        refused("qfold", &qfold(version, &tar), reason)?;
    }
    // A full record still works.
    let text = "a".repeat(LIMIT - "1048576 comment=\n".len());
    let full = records(&[("comment", &text)]);
    assert_eq!(full.len(), LIMIT);
    let lines = |text: &str| extension(PAX, text.repeat(LIMIT / text.len()).as_bytes());
    let tar = finish(&[
        extension(GLOBAL, &full),
        extension(PAX, &full),
        file("first"),
        lines("\n"),
        file("damaged"),
        lines("524288 \n"),
        file("also damaged"),
        sized,
        file("third"),
    ]);
    let names = restored(&tar, |output| {
        assert_eq!(fs::read(output.join("second"))?, [7; 1000]);
        Ok(())
    })?;
    assert_eq!(
        names,
        ["first", "damaged", "also damaged", "second", "third"]
    );
    Ok(())
}

#[test]
fn exact_pax_dates_replace_header_dates() -> Result<()> {
    fn at(seconds: i64, nanos: u32) -> SystemTime {
        let start = if seconds < 0 {
            UNIX_EPOCH - Duration::from_secs(seconds.unsigned_abs())
        } else {
            UNIX_EPOCH + Duration::from_secs(seconds as u64)
        };
        start + Duration::from_nanos(nanos.into())
    }
    let header = at(1_600_000_000, 0);
    for (value, date) in [
        ("1700000000", at(1_700_000_000, 0)),
        ("1700000000.25", at(1_700_000_000, 250_000_000)),
        ("1700000000.123456700000", at(1_700_000_000, 123_456_700)),
        ("1700000000.", at(1_700_000_000, 0)),
        ("0", at(0, 0)),
        ("-0.5", at(-1, 500_000_000)),
        ("-86400", at(-86_400, 0)),
        ("-86400.5", at(-86_401, 500_000_000)),
        ("", header),
        (".", header),
        ("-", header),
        ("+5", header),
        ("--5", header),
        ("nan", header),
        ("12:30", header),
        ("5.-5", header),
        ("1.2.3", header),
        ("1,5", header),
    ] {
        let tar = finish(&[
            pax(PAX, &[("mtime", value)]),
            entry(EntryType::Directory, "sub/", 0, b""),
            pax(PAX, &[("atime", "7"), ("mtime", value)]),
            file("sub/file"),
            // The record describes one entry only.
            file("plain"),
        ]);
        restored(&tar, |output| {
            for name in ["sub", "sub/file"] {
                let found = fs::metadata(output.join(name))?.modified()?;
                assert_eq!(found, date, "{name} {value:?}");
            }
            assert_eq!(fs::metadata(output.join("plain"))?.modified()?, header);
            Ok(())
        })
        .with_context(|| format!("date {value:?}"))?;
    }
    // Dates beyond every clock restore as the nearest possible one.
    let nines = "9".repeat(400);
    for value in [&nines, &format!("-{nines}.9"), "9223372036854775808"] {
        let tar = finish(&[pax(PAX, &[("mtime", value)]), file("sub/file")]);
        restored(&tar, |output| {
            assert_eq!(fs::read(output.join("sub/file"))?, DATA);
            Ok(())
        })
        .with_context(|| format!("date {value:?}"))?;
    }
    Ok(())
}

#[test]
fn contradictory_pax_values_are_refused() -> Result<()> {
    let note = ("SCHILY.xattr.user.note", "one\n\ntwo");
    for values in [
        [note, ("path", "right")],
        [note, ("linkpath", "right")],
        [note, ("size", "3")],
        [("path", "wrong"), ("path", "right")],
    ] {
        let tar = finish(&[file("first"), pax(PAX, &values), file("wrong")]);
        refused("tar", &tar, "Contradictory PAX values for \"wrong\"")?;
    }
    // Values that the tar crate reads correctly, or that change nothing.
    let values = [("path", "right"), note, ("path", "right"), ("size", "7")];
    let tar = finish(&[pax(PAX, &values), file("wrong")]);
    assert_eq!(restored(&tar, |_| Ok(()))?, ["right"]);
    Ok(())
}

#[test]
fn early_qfold_versions_hold_no_pax_records() -> Result<()> {
    let sparse = [("GNU.sparse.name", "big.bin")];
    for version in 1..=4 {
        let tar = finish(&[extension(NAME, b"a longer name\0"), file("first")]);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("archive.qfold");
        fs::write(&path, qfold(version, &tar))?;
        assert_eq!(list(&path, &Job::default())?[0].name, "a longer name");
        for (record, reason) in [
            (pax(PAX, &sparse), "Unexpected PAX record"),
            (pax(PAX, &[("mtime", "5")]), "Unexpected PAX record"),
            (pax(GLOBAL, &[("comment", "text")]), "special entry"),
        ] {
            let archive = qfold(version, &finish(&[record, file("first")]));
            refused("qfold", &archive, reason)?;
            fs::write(&path, archive)?;
            let output = dir.path().join("edited.qfold");
            let changes = Edits {
                rename: vec![("first".into(), "second".into())],
                ..Default::default()
            };
            let error = edit(&path, &output, &changes, &Job::default()).unwrap_err();
            assert!(format!("{error:#}").contains(reason), "{error:#}");
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        }
    }
    Ok(())
}

#[test]
fn the_last_valid_pax_date_counts() -> Result<()> {
    for dates in [["5", "1700000000"], ["1700000000", "later"]] {
        let tar = finish(&[pax(PAX, &dates.map(|date| ("mtime", date))), file("a")]);
        restored(&tar, |output| {
            let found = fs::metadata(output.join("a"))?.modified()?;
            assert_eq!(found, UNIX_EPOCH + Duration::from_secs(1_700_000_000));
            Ok(())
        })?;
    }
    Ok(())
}
