//! Names of old ZIP, TAR and RAR 4 files, which do not say which alphabet they
//! are in. All of them are made here.
use anyhow::Result;
use quarkfold_engine::{
    Edits, Format, Job, NameEncoding, edit, extract, extract_member, list,
    names::{decide, decode},
    read_member, repack, test,
};
use std::{fs, path::Path, path::PathBuf};

const DATA: &[u8] = b"contents of a file";
const AUTO: NameEncoding = NameEncoding::Auto;

/// The bytes that an old program stored for a name.
fn old(name: &str, label: &'static str) -> Vec<u8> {
    if let Some(web) = encoding_rs::Encoding::for_label(label.as_bytes()) {
        let (bytes, _, lossy) = web.encode(name);
        assert!(!lossy, "{name} in {label}");
        return bytes.into_owned();
    }
    let byte = |c: char| {
        let letter = |&b: &u8| {
            decode(&[b], NameEncoding::Fixed(label)).is_ok_and(|text| text == c.to_string())
        };
        (0..=255).find(letter)
    };
    let bytes = name.chars().map(byte).collect::<Option<_>>();
    bytes.unwrap_or_else(|| panic!("{name} in {label}"))
}

fn stored(names: &[&str], label: &'static str) -> Vec<Vec<u8>> {
    names.iter().map(|name| old(name, label)).collect()
}

/// How all names are read together, and the label of the reading.
fn read(names: &[Vec<u8>], hint: NameEncoding) -> Result<(Vec<String>, &'static str)> {
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let NameEncoding::Fixed(label) = decide(&names, hint)?.encoding else {
        panic!("later jobs could guess again");
    };
    let texts = names
        .iter()
        .map(|name| decode(name, NameEncoding::Fixed(label)));
    Ok((texts.collect::<Result<_>>()?, label))
}

/// Language, names, alphabets and the old alphabet of PCs in that country.
type Group = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static str,
);

const GROUPS: [Group; 16] = [
    (
        "German",
        &[
            "Übergrößenträger.txt",
            "Änderungen für Müller.doc",
            "Fotos/Schöne Grüße.jpg",
        ],
        &["IBM437", "IBM850", "windows-1252"],
        "IBM850",
    ),
    (
        "French",
        &["été à la mer.jpg", "Reçu café.pdf", "Élèves/Noël.doc"],
        &["IBM850", "windows-1252"],
        "IBM850",
    ),
    (
        "Spanish",
        &["Año nuevo.txt", "Canción española.mp3", "Fotos/Niños.jpg"],
        &["IBM850", "windows-1252"],
        "IBM850",
    ),
    (
        "Polish",
        &["Zażółć gęślą jaźń.txt", "Święta/zdjęcie.jpg", "Łódź.pdf"],
        &["IBM852", "windows-1250"],
        "IBM852",
    ),
    (
        "Czech",
        &["Příloha č. 1.doc", "Žluťoučký kůň.txt", "Smlouvy/účet.pdf"],
        &["IBM852", "windows-1250"],
        "IBM852",
    ),
    (
        "Russian",
        &[
            "Документы.doc",
            "Фотографии/Отпуск.jpg",
            "Договор аренды.pdf",
        ],
        &["IBM866", "windows-1251", "KOI8-R"],
        "IBM866",
    ),
    (
        "Greek",
        &[
            "Φωτογραφίες.zip",
            "Έγγραφα/λογαριασμός.pdf",
            "Σημειώσεις.txt",
        ],
        &["IBM737", "windows-1253"],
        "IBM737",
    ),
    (
        "Turkish",
        &[
            "Şeker bayramı.jpg",
            "Öğrenci işleri/ığüşöç.doc",
            "Fotoğraflar.txt",
        ],
        &["IBM857", "windows-1254"],
        "IBM857",
    ),
    (
        "Hebrew",
        &["תמונות.jpg", "מסמכים/חוזה.pdf", "שלום עולם.txt"],
        &["IBM862", "windows-1255"],
        "IBM862",
    ),
    (
        "Arabic",
        &["صور العائلة.jpg", "مستندات/عقد الإيجار.pdf", "ملاحظات.txt"],
        &["IBM720", "windows-1256"],
        "IBM720",
    ),
    (
        "Japanese",
        &[
            "写真.jpg",
            "表.txt",
            "ソフト/説明書.txt",
            "日本語のファイル名.doc",
        ],
        &["Shift_JIS", "EUC-JP"],
        "Shift_JIS",
    ),
    ("short Japanese", &["表", "ソ"], &["Shift_JIS"], "Shift_JIS"),
    (
        "Chinese",
        &["照片.jpg", "文档/合同.doc", "新建文件夹/说明.txt"],
        &["GBK"],
        "GBK",
    ),
    (
        "Taiwanese",
        &["照片.jpg", "文件/合約.doc", "新增資料夾/說明.txt"],
        &["Big5"],
        "Big5",
    ),
    (
        "Korean",
        &["사진.jpg", "문서/계약서.doc", "새 폴더/설명.txt"],
        &["EUC-KR"],
        "EUC-KR",
    ),
    (
        "Thai",
        &["รูปภาพ.jpg", "เอกสาร/สัญญา.pdf"],
        &["windows-874"],
        "windows-874",
    ),
];

#[test]
fn names_of_many_countries_are_read_in_their_alphabet() -> Result<()> {
    let (mut wrong, mut wrong_here, mut wrong_single, mut count) = (vec![], vec![], vec![], 0);
    for (language, names, labels, pc) in GROUPS {
        for label in labels {
            count += 1;
            let bytes = stored(names, label);
            let group = format!("{language} {label}");
            if read(&bytes, AUTO)?.0 != names {
                wrong.push(group.clone());
            }
            // On a PC of the same country.
            let hint = NameEncoding::Fixed(pc);
            if read(&bytes, hint)?.0 != names {
                wrong_here.push(group.clone());
            }
            if read(&bytes[..1], hint)?.0 != names[..1] {
                wrong_single.push(group);
            }
        }
    }
    assert_eq!(count, 29);
    // As Russian letters, these Hebrew names look like names too.
    assert_eq!(wrong, ["Hebrew IBM862"]);
    assert!(wrong_here.is_empty(), "{wrong_here:?}");
    assert!(wrong_single.is_empty(), "{wrong_single:?}");
    Ok(())
}

#[test]
fn single_names_from_dos_keep_their_reading() -> Result<()> {
    let names = [
        "Straße.txt",
        "Menü.doc",
        "ÜBERSICHT.TXT",
        "Müller",
        "Größe",
        "Öl.jpg",
        "Weiß",
        "KÄSE.DOC",
        "café.txt",
        "Thèse.doc",
        "garçon.jpg",
        "à lire.txt",
        "déjà vu.mp3",
        "Où.txt",
        "ÉTÉ.TXT",
        "facture n°3.pdf",
        "más.txt",
        "Año",
        "AÑO.TXT",
        "¿Qué.txt",
        "Música",
        "así",
        "Menú.txt",
    ];
    for name in names {
        for hint in [AUTO, NameEncoding::Fixed("IBM850")] {
            assert_eq!(read(&[old(name, "IBM437")], hint)?.0, [name], "{hint:?}");
        }
    }
    // Signs whose bytes are letters in other alphabets.
    for names in [
        &["Factura nº 3.pdf"][..],
        &["Nº 5.txt"],
        &["Mª Jesús.jpg"],
        &["1ª parte.doc", "2ª parte.doc"],
        &["Lección 1ª.doc", "Lección 2ª.doc", "Año nuevo.txt"],
        &["1º de Mayo.jpg", "2º trimestre.xls"],
        &["Facture n° 12.pdf"],
        &["20°.txt"],
        &["20 °C.txt"],
        &["½ Preis.txt"],
        &["Lager ½ Preis.txt", "Größe.txt"],
        &["£5 off.txt"],
        &["Wohnung 80 m².pdf"],
    ] {
        for hint in [AUTO, NameEncoding::Fixed("IBM850")] {
            assert_eq!(read(&stored(names, "IBM437"), hint)?.0, names, "{hint:?}");
        }
    }
    // These end with the bytes of such signs.
    for name in ["až.txt", "muž.txt"] {
        assert_eq!(read(&[old(name, "IBM852")], AUTO)?.0, [name]);
    }
    Ok(())
}

#[test]
fn the_dos_alphabet_is_the_one_of_the_zip_reader() -> Result<()> {
    let name: Vec<u8> = (0x80..=0xff).collect();
    let file = Sample::new("zip", &zip(&[entry(&name)]))?;
    let mut archive = zip::ZipArchive::new(fs::File::open(&file.path)?)?;
    let expected = archive.by_index_raw(0)?.name()?.into_owned();
    assert_eq!(decode(&name, NameEncoding::Fixed("IBM437"))?, expected);
    Ok(())
}

#[test]
fn a_name_that_does_not_fit_has_no_replacement_characters() {
    for (name, label) in [
        (&b"\x81"[..], "Shift_JIS"),
        (b"\xd5", "IBM857"),
        (b"\xff", "UTF-8"),
        (b"a", "no alphabet"),
        (b"a", "UTF-16LE"),
    ] {
        assert!(decode(name, NameEncoding::Fixed(label)).is_err(), "{label}");
    }
}

/// The name as stored, whether it is marked as Unicode, and the content.
type Stored = (Vec<u8>, bool, &'static [u8]);

fn entry(name: &[u8]) -> Stored {
    let data = if name.ends_with(b"/") { b"" } else { DATA };
    (name.to_vec(), false, data)
}

fn entries(names: &[&str], label: &'static str) -> Vec<Stored> {
    names.iter().map(|name| entry(&old(name, label))).collect()
}

fn zip(items: &[Stored]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (name, marked, data) in items {
        let mut common = Vec::new();
        for n in [20u16, if *marked { 0x800 } else { 0 }, 0, 0, 0x576f] {
            common.extend(n.to_le_bytes());
        }
        let size = data.len() as u32;
        for n in [crc32fast::hash(data), size, size] {
            common.extend(n.to_le_bytes());
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0; 2]);
        let offset = out.len() as u32;
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name);
        out.extend(*data);
        directory.extend(b"PK\x01\x02\x14\0");
        directory.extend(&common);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name);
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

fn tar(items: &[Stored]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, _, data) in items {
        let mut header = tar::Header::new_gnu();
        header.as_mut_bytes()[..name.len()].copy_from_slice(name);
        if name.ends_with(b"/") {
            header.set_entry_type(tar::EntryType::Directory);
        }
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(1_700_000_000);
        header.set_cksum();
        tar.append(&header, *data).unwrap();
    }
    tar.into_inner().unwrap()
}

fn gzip(items: &[Stored]) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gzip, &tar(items)).unwrap();
    gzip.finish().unwrap()
}

/// RAR 4 from Windows. It separates folders with a backslash.
fn rar(items: &[Stored]) -> Vec<u8> {
    let mut out = b"Rar!\x1a\x07\0".to_vec();
    let mut block = |header: &[u8], data: &[u8]| {
        out.extend((crc32fast::hash(header) as u16).to_le_bytes());
        out.extend(header);
        out.extend(data);
    };
    block(b"\x73\0\0\x0d\0\0\0\0\0\0\0", b"");
    for (name, marked, data) in items {
        let folder = name.ends_with(b"/");
        let name = name.strip_suffix(b"/").unwrap_or(name);
        let mut header = b"\x74".to_vec();
        let flags = 0x8000 | if *marked { 0x200 } else { 0u16 };
        header.extend(flags.to_le_bytes());
        header.extend((32 + name.len() as u16).to_le_bytes());
        for _ in 0..2 {
            header.extend((data.len() as u32).to_le_bytes());
        }
        header.push(2);
        header.extend(crc32fast::hash(data).to_le_bytes());
        header.extend([0, 0, 0x6f, 0x57, 29, 0x30]);
        header.extend((name.len() as u16).to_le_bytes());
        header.extend(if folder { 0x10u32 } else { 0x20 }.to_le_bytes());
        header.extend(name);
        block(&header, data);
    }
    block(b"\x7b\0\0\x07\0", b"");
    out
}

struct Sample {
    dir: tempfile::TempDir,
    path: PathBuf,
}

impl Sample {
    fn new(extension: &str, bytes: &[u8]) -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("old").with_extension(extension);
        fs::write(&path, bytes)?;
        Ok(Self { dir, path })
    }

    fn out(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
}

fn job(names: NameEncoding) -> Job {
    let mut job = Job::default();
    job.options.names = names;
    job
}

fn listed(path: &Path, job: &Job) -> Result<Vec<String>> {
    Ok(list(path, job)?.into_iter().map(|e| e.name).collect())
}

/// Every file and folder below this one, with forward slashes.
fn on_disk(root: &Path) -> Vec<String> {
    fn walk(folder: &Path, prefix: &str, found: &mut Vec<String>) {
        for item in fs::read_dir(folder).unwrap() {
            let item = item.unwrap();
            let name = format!("{prefix}{}", item.file_name().to_str().unwrap());
            if item.file_type().unwrap().is_dir() {
                walk(&item.path(), &format!("{name}/"), found);
            } else {
                assert_eq!(fs::read(item.path()).unwrap(), DATA, "{name}");
            }
            found.push(name);
        }
    }
    let mut found = Vec::new();
    walk(root, "", &mut found);
    found.sort();
    found
}

/// List, test, extract, open one file, edit and repack. All of them have to use
/// the same names, whether the reading is guessed again or given to them.
fn same_everywhere(sample: &Sample, names: &[&str], label: &'static str) -> Result<()> {
    let first = job(AUTO);
    assert_eq!(listed(&sample.path, &first)?, names);
    let read = first.names_read().expect("names had to be guessed");
    assert_eq!(read.encoding, NameEncoding::Fixed(label));
    assert!(read.guessed);
    assert_eq!(read.choices[0].encoding, read.encoding);
    assert_eq!(read.choices[0].problem, None);
    let mut sorted: Vec<_> = names.iter().map(|name| name.to_string()).collect();
    sorted.sort();
    // The parents that the archive does not list.
    for name in names {
        for (n, _) in name.match_indices('/') {
            if !sorted.iter().any(|known| *known == name[..n]) {
                sorted.push(name[..n].to_owned());
            }
        }
    }
    sorted.sort();
    let mut listed_names = names.to_vec();
    listed_names.sort();
    let file = *names.last().unwrap();
    for (n, encoding) in [AUTO, read.encoding].into_iter().enumerate() {
        let job = || job(encoding);
        assert_eq!(listed(&sample.path, &job())?, names);
        assert_eq!(test(&sample.path, &job())?.count, names.len());
        let out = sample.out(&format!("all {n}"));
        assert_eq!(extract(&sample.path, &out, &job())?.count, names.len());
        assert_eq!(on_disk(&out), sorted);
        let size = DATA.len() as u64;
        let folder = |name: &str| sample.out(&format!("all {n}")).join(name).is_dir();
        // Each file, because a stream is read twice if a name is old.
        for (i, name) in names.iter().filter(|name| !folder(name)).enumerate() {
            assert_eq!(read_member(&sample.path, name, size, 99, &job())?, DATA);
            let out = sample.out(&format!("one {n} {i}"));
            extract_member(&sample.path, &out, name, size, &job())?;
            assert_eq!(fs::read(out.join(name))?, DATA);
        }
        // A new TAR file has Unicode names without a mark.
        for (extension, format) in [("zip", Format::Zip), ("tar.gz", Format::Gzip)] {
            let output = sample.out(&format!("repacked {n}.{extension}"));
            let job = job();
            repack(&sample.path, format, &job)?.save(&output, &job)?;
            assert_eq!(job.names_read().unwrap().encoding, read.encoding);
            let mut again = listed(&output, &Job::default())?;
            again.sort();
            assert_eq!(again, listed_names);
        }
        if Format::detect(&sample.path)? == Format::Zip {
            let output = sample.out(&format!("edited {n}.zip"));
            let changes = Edits {
                rename: vec![(file.to_owned(), "new.txt".into())],
                ..Edits::default()
            };
            let job = job();
            edit(&sample.path, &output, &changes, &job)?;
            // Of the old archive. The new one has only marked names.
            assert_eq!(job.names_read().unwrap().encoding, read.encoding);
            let fresh = Job::default();
            let edited = listed(&output, &fresh)?;
            assert!(fresh.names_read().is_none_or(|read| !read.guessed));
            assert!(edited.contains(&"new.txt".into()));
            for name in names.iter().filter(|name| **name != file) {
                assert!(edited.contains(&name.to_string()), "{name} in {edited:?}");
            }
            assert!(!edited.contains(&file.to_owned()));
        }
    }
    Ok(())
}

#[test]
fn a_letter_can_contain_the_byte_of_a_backslash() -> Result<()> {
    let names = [
        "ソフト",
        "ソフト/説明書.txt",
        "十字路.txt",
        "写真/表",
        "予定表",
    ];
    let mut items = entries(&names, "Shift_JIS");
    items[0].0.push(b'/');
    items[0].2 = b"";
    assert!(items[3].0.ends_with(b"\\"));
    same_everywhere(&Sample::new("zip", &zip(&items))?, &names, "Shift_JIS")?;
    // An empty file is not a folder because of its last letter.
    items[4].2 = b"";
    let sample = Sample::new("zip", &zip(&items))?;
    let rows = list(&sample.path, &Job::default())?;
    let folders: Vec<_> = rows.iter().filter(|e| e.dir).map(|e| &e.name).collect();
    assert_eq!(folders, ["ソフト"]);
    Ok(())
}

#[test]
fn windows_names_in_a_zip() -> Result<()> {
    let names = [
        "Änderungen für Müller.doc",
        "Fotos/Schöne Grüße.jpg",
        "plain.txt",
    ];
    let mut items = entries(&names, "windows-1252");
    // A newer program has added this one.
    items.push(("Übersicht.txt".into(), true, DATA));
    let names = [names[0], names[1], names[2], "Übersicht.txt"];
    same_everywhere(&Sample::new("zip", &zip(&items))?, &names, "windows-1252")
}

#[test]
fn old_names_in_a_tar() -> Result<()> {
    for (names, label) in [
        (["plain.txt", "Übergrößenträger.txt"], "windows-1252"),
        (["plain.txt", "日本語のファイル名.txt"], "Shift_JIS"),
    ] {
        let items = entries(&names, label);
        same_everywhere(&Sample::new("tar", &tar(&items))?, &names, label)?;
        same_everywhere(&Sample::new("tar.gz", &gzip(&items))?, &names, label)?;
    }
    Ok(())
}

#[test]
fn old_names_in_a_rar() -> Result<()> {
    let names = ["Документы", "Документы/Договор аренды.txt", "Отпуск.jpg"];
    let mut items = entries(&names, "IBM866");
    items[0].0.push(b'/');
    items[0].2 = b"";
    for byte in items[1].0.iter_mut().filter(|b| **b == b'/') {
        *byte = b'\\';
    }
    same_everywhere(&Sample::new("rar", &rar(&items))?, &names, "IBM866")?;
    // The first letter of the second name ends with a backslash, too.
    let names = ["写真/ソフト.txt", "表/説明書.txt"];
    let mut items = entries(&names, "Shift_JIS");
    for (name, _, _) in &mut items {
        let slash = name.iter().position(|&b| b == b'/').unwrap();
        name[slash] = b'\\';
    }
    same_everywhere(&Sample::new("rar", &rar(&items))?, &names, "Shift_JIS")
}

#[test]
fn links_in_a_tar_find_old_names() -> Result<()> {
    let name = old("Übersicht für Müller.txt", "windows-1252");
    let mut bytes = Vec::new();
    // The link comes first, so that its target is the first old name.
    let mut header = tar::Header::new_gnu();
    header.as_mut_bytes()[..4].copy_from_slice(b"link");
    header.as_mut_bytes()[157..157 + name.len()].copy_from_slice(&name);
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    header.set_cksum();
    bytes.extend(header.as_bytes());
    bytes.extend(tar(&[entry(&name)]));
    let sample = Sample::new("tar", &bytes)?;
    let job = Job::default();
    let names = listed(&sample.path, &job)?;
    assert_eq!(names, ["link", "Übersicht für Müller.txt"]);
    assert_eq!(job.names_read().unwrap().choices[0].problem, None);
    assert_eq!(test(&sample.path, &Job::default())?.count, 2);
    Ok(())
}

#[test]
fn names_that_need_no_guess_are_read_as_before() -> Result<()> {
    let plain = entries(&["a.txt", "folder/b.txt"], "UTF-8");
    let mut marked = entries(&["Größe.txt", "写真.jpg"], "UTF-8");
    for (_, mark, _) in &mut marked {
        *mark = true;
    }
    for (extension, bytes) in [
        ("zip", zip(&plain)),
        ("zip", zip(&marked)),
        ("tar", tar(&plain)),
        ("rar", rar(&plain)),
        ("rar", rar(&marked)),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        for encoding in [AUTO, NameEncoding::Fixed("Shift_JIS")] {
            let job = job(encoding);
            assert_eq!(list(&sample.path, &job)?.len(), 2);
            assert!(job.names_read().is_none(), "{extension}");
        }
    }
    // Without the mark, but valid. Nobody has to choose.
    let names = ["Größe.txt", "写真.jpg"];
    let items = entries(&names, "UTF-8");
    for (extension, bytes) in [
        ("zip", zip(&items)),
        ("tar", tar(&items)),
        ("rar", rar(&items)),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        let job = Job::default();
        assert_eq!(listed(&sample.path, &job)?, names);
        let read = job.names_read().unwrap();
        assert_eq!(read.encoding, NameEncoding::Fixed("UTF-8"), "{extension}");
        assert!(!read.guessed && read.choices.is_empty());
    }
    Ok(())
}

#[test]
fn names_of_two_programs_stay_readable() -> Result<()> {
    let mut items = entries(&["Übersicht.txt", "写真.jpg", "Größe.txt"], "UTF-8");
    items.extend(entries(&["Menü.doc"], "IBM437"));
    let sample = Sample::new("zip", &zip(&items))?;
    let job = Job::default();
    let names = listed(&sample.path, &job)?;
    assert_eq!(
        names,
        ["Übersicht.txt", "写真.jpg", "Größe.txt", "Menü.doc"]
    );
    assert!(job.names_read().unwrap().guessed);
    Ok(())
}

/// The reading that a person chose is refused, and so is its restore.
fn refused(sample: &Sample, label: &'static str, reason: &str) {
    let encoding = NameEncoding::Fixed(label);
    let out = sample.out("refused");
    for (what, result) in [
        ("list", list(&sample.path, &job(encoding)).map(drop)),
        ("test", test(&sample.path, &job(encoding)).map(drop)),
        (
            "extract",
            extract(&sample.path, &out, &job(encoding)).map(drop),
        ),
    ] {
        let error = format!("{:#}", result.expect_err(what));
        assert!(error.contains(reason), "{what}: {error}");
        assert!(!out.exists(), "{what}");
    }
    assert_eq!(fs::read_dir(sample.dir.path()).unwrap().count(), 1);
}

#[test]
fn a_reading_with_unsafe_or_equal_names_is_refused() -> Result<()> {
    let problem = |job: &Job, label| {
        let read = job.names_read().unwrap();
        let wanted = NameEncoding::Fixed(label);
        let choice = read.choices.into_iter().find(|c| c.encoding == wanted);
        choice.unwrap().problem
    };
    // In the DOS alphabet the byte before the backslash is a letter of its own.
    for (rest, reason) in [("..", "Unsafe"), ("con", "Unsafe"), ("..\\x", "Unsafe")] {
        let mut name = b"\x83\\".to_vec();
        name.extend(rest.as_bytes());
        let sample = Sample::new("rar", &rar(&[entry(&name)]))?;
        refused(&sample, "IBM437", reason);
        let job = Job::default();
        let _ = list(&sample.path, &job);
        let problem = problem(&job, "IBM437").expect("a reason");
        assert!(problem.contains(reason), "{problem}");
    }
    // Windows does not tell these two apart, but as Russian letters they differ.
    let sample = Sample::new("zip", &zip(&[entry(b"\x90t\x90"), entry(b"\x82t\x82")]))?;
    refused(&sample, "IBM437", "Duplicate path");
    let job = Job::default();
    let error = list(&sample.path, &job).unwrap_err().to_string();
    assert_eq!(problem(&job, "IBM437"), Some(error));
    assert_eq!(problem(&job, "IBM866"), None);
    let chosen = self::job(NameEncoding::Fixed("IBM866"));
    assert_eq!(listed(&sample.path, &chosen)?, ["РtР", "ВtВ"]);

    // Nothing makes this one safe.
    for (extension, bytes) in [
        ("zip", zip(&[entry(b"../\x81.txt")])),
        ("tar", tar(&[entry(b"../\x81.txt")])),
        ("rar", rar(&[entry(b"..\\\x81.txt")])),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        refused(&sample, "IBM437", "Unsafe");
        let job = Job::default();
        assert!(list(&sample.path, &job).is_err());
        let choices = job.names_read().unwrap().choices;
        assert!(choices.len() > 3 && choices.iter().all(|c| c.problem.is_some()));
    }
    Ok(())
}

#[test]
fn a_file_with_the_name_of_a_folder_is_a_problem() -> Result<()> {
    // In DOS both start with the same letter, large and small.
    let (file, inside) = (entry(b"\x90t"), entry(b"\x82t/x"));
    for (extension, bytes) in [
        ("zip", zip(&[file.clone(), inside.clone()])),
        ("tar", tar(&[file, inside])),
        ("rar", rar(&[entry(b"\x90t"), entry(b"\x82t\\x")])),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        let job = Job::default();
        assert_eq!(listed(&sample.path, &job)?, ["Ét", "ét/x"]);
        let choices = job.names_read().unwrap().choices;
        let problem = |label| {
            let wanted = NameEncoding::Fixed(label);
            let choice = choices.iter().find(|c| c.encoding == wanted);
            choice.unwrap().problem.clone()
        };
        let reason = test(&sample.path, &self::job(NameEncoding::Fixed("IBM437")));
        assert_eq!(problem("IBM437"), Some(reason.unwrap_err().to_string()));
        assert_eq!(problem("IBM866"), None);
    }
    // A folder of its own is none, even if only its type says what it is.
    let mut zip = zip(&[(b"\x82t".to_vec(), false, b""), entry(b"\x82t/x")]);
    let directory = zip.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    zip[directory + 38] = 0x10;
    let mut tar = tar(&[(b"\x82t/".to_vec(), false, b""), entry(b"\x82t/x")]);
    // The type of the first header stays, but not the slash.
    tar[2] = 0;
    let mut header = tar::Header::new_gnu();
    header.as_mut_bytes().copy_from_slice(&tar[..512]);
    header.set_cksum();
    tar[..512].copy_from_slice(header.as_bytes());
    let folder = (b"\x82t/".to_vec(), false, &b""[..]);
    for (extension, bytes) in [
        ("zip", zip),
        ("tar", tar),
        ("rar", rar(&[folder, entry(b"\x82t\\x")])),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        let job = Job::default();
        let rows = list(&sample.path, &job)?;
        assert!(rows[0].dir && rows[0].name == "ét", "{extension}");
        assert_eq!(job.names_read().unwrap().choices[0].problem, None);
    }
    Ok(())
}

#[test]
fn a_name_that_is_too_long_is_refused_without_a_guess() -> Result<()> {
    let long = |n: usize| [&vec![0x81; n][..], b".txt"].concat();
    // The name of the next entry, as GNU TAR stores a long one.
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    for _ in 0..4 {
        let name = long((1 << 20) - 10);
        let mut header = tar::Header::new_gnu();
        header.set_path("././@LongLink")?;
        header.set_entry_type(tar::EntryType::GNULongName);
        header.set_size(name.len() as u64);
        header.set_cksum();
        let mut record = [header.as_bytes(), &name[..]].concat();
        record.resize(record.len().next_multiple_of(512), 0);
        std::io::Write::write_all(&mut packed, &record)?;
        std::io::Write::write_all(&mut packed, &tar(&[entry(b"short")])[..1024])?;
    }
    std::io::Write::write_all(&mut packed, &[0; 1024])?;
    for (extension, bytes) in [
        ("tar.gz", packed.finish()?),
        ("zip", zip(&[entry(&long(5000))])),
        ("rar", rar(&[entry(&long(5000))])),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        let job = Job::default();
        let error = list(&sample.path, &job).unwrap_err().to_string();
        assert_eq!(error, "Invalid path length or depth", "{extension}");
        // No reading was tried. That would take minutes for more such names.
        assert!(job.names_read().is_none(), "{extension}");
        refused(&sample, "IBM437", "Invalid path length or depth");
    }
    Ok(())
}

#[test]
fn a_chosen_reading_that_no_longer_fits_offers_others() -> Result<()> {
    let items = entries(&["Übersicht für Müller.txt", "Größe.txt"], "windows-1252");
    for (extension, bytes) in [
        ("zip", zip(&items)),
        ("tar", tar(&items)),
        ("rar", rar(&items)),
    ] {
        let sample = Sample::new(extension, &bytes)?;
        refused(&sample, "UTF-8", "cannot be read as UTF-8");
        let job = job(NameEncoding::Fixed("UTF-8"));
        assert!(list(&sample.path, &job).is_err());
        let read = job.names_read().unwrap();
        assert_eq!(
            read.choices[0].encoding,
            NameEncoding::Fixed("windows-1252")
        );
        assert!(read.choices.last().unwrap().problem.is_some());
        refused(&sample, "no alphabet", "Unknown alphabet");
    }
    Ok(())
}

#[test]
fn all_names_of_a_large_archive_have_to_fit() -> Result<()> {
    // Only this name shows that the others cannot be Japanese.
    let mut items: Vec<_> = (0..9000)
        .map(|n| {
            let mut name = old("写真", "Shift_JIS");
            name.extend(format!("{n}.txt").as_bytes());
            entry(&name)
        })
        .collect();
    let sample = Sample::new("zip", &zip(&items))?;
    let job = Job::default();
    assert_eq!(listed(&sample.path, &job)?[8999], "写真8999.txt");
    items[4444].0 = b"\xa0\xfd.txt".to_vec();
    let sample = Sample::new("zip", &zip(&items))?;
    let job = Job::default();
    assert_eq!(list(&sample.path, &job)?.len(), 9000);
    let read = job.names_read().unwrap();
    assert_ne!(read.encoding, NameEncoding::Fixed("Shift_JIS"));
    Ok(())
}
