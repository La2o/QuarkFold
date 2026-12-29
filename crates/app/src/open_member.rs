//! Open one verified document in a system viewer. Never give the shell
//! a path, command line, shortcut or executable name from the archive.
use anyhow::{Context, Result, ensure};
use quarkfold_engine::Job;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const MAX_BYTES: u64 = 64 << 20;
/// Common documents, pictures, sound and video. Left out: whatever can run by
/// itself or hold macros or scripts (.docm, .html, .svg, .rtf, .wmv), and
/// playlists and shortcuts, which only point to something else.
const TYPES: [&str; 32] = [
    "pdf", "docx", "xlsx", "pptx", //
    "txt", "csv", "tsv", "md", "log", "json", "srt", //
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "avif", //
    "mp3", "m4a", "wav", "flac", "ogg", "opus", //
    "mp4", "mov", "mkv", "webm", "avi",
];
const LIFETIME: u64 = 24 * 60 * 60;
const PRIVATE: &str = "Cannot prepare a private temporary folder";
const UNEXPECTED: &str = "Unexpected archive contents";

fn extension(name: &str) -> Option<&'static str> {
    if name.len() > 4096 || name.split('/').count() > 256 {
        return None;
    }
    for part in name.split('/') {
        // The engine independently checks device names and normalization.
        if part.is_empty()
            || part.ends_with([' ', '.'])
            || part.chars().any(|c| {
                c.is_control()
                    || r#"\:*?"<>|"#.contains(c)
                    || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
        {
            return None;
        }
    }
    let (stem, ext) = name.rsplit('/').next()?.rsplit_once('.')?;
    if stem.trim().is_empty() || stem.ends_with([' ', '.']) {
        return None;
    }
    TYPES.into_iter().find(|e| ext.eq_ignore_ascii_case(e))
}

pub(super) fn supported(name: &str) -> bool {
    extension(name).is_some()
}

// A browser row may include its expanded parent folders. Check the final
// component only. Archive member names still go through extension in full.
pub(super) fn local_supported(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .is_some_and(supported)
}

pub(super) fn open_local(path: &Path, job: &Job) -> Result<()> {
    let ext = path
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(extension)
        .context("QuarkFold cannot open this file type directly.")?;
    let path = std::path::absolute(path)?;
    let meta = fs::symlink_metadata(&path)?;
    ensure!(
        ordinary(&meta) && meta.is_file(),
        "Only regular files can be opened directly."
    );
    check_header(&path, ext)?;
    ensure!(!job.cancelled.load(Ordering::Acquire), "Cancelled");
    // Use the original local file, retaining its OS download warning and
    // associations. The archive-only extraction size limit does not apply.
    launch(&path).context("Cannot open this file with the default app")
}

// Run only on a worker. Any zone stream (even malformed) warrants a
// warning. Actual mark propagation happens inside the extraction engine.
#[cfg(windows)]
fn remote(archive: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let Some(Component::Prefix(prefix)) = archive.components().next() else {
        return true;
    };
    let drive = match prefix.kind() {
        Prefix::Disk(d) | Prefix::VerbatimDisk(d) => d,
        _ => return true,
    };
    let root = [u16::from(drive), 58, 92, 0];
    // SAFETY: root is a NUL-terminated drive root, live for this call.
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 0 | 1 | 4)
}

#[cfg(windows)]
pub(super) fn web_origin(archive: &Path) -> bool {
    if remote(archive) {
        return true;
    }
    let mut stream = archive.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    !matches!(fs::File::open(stream), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

#[cfg(not(windows))]
pub(super) fn web_origin(archive: &Path) -> bool {
    if !archive.is_absolute() || archive.as_os_str().as_encoded_bytes().starts_with(b"//") {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        // List attribute names without reading or logging any origin URL.
        let attrs = std::process::Command::new("/usr/bin/xattr")
            .arg(archive)
            .output();
        attrs.map_or(true, |o| {
            !o.status.success()
                || String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|s| s == "com.apple.quarantine")
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        // GIO is optional. Only request the two desktop download tags.
        let attrs = std::process::Command::new("/usr/bin/gio")
            .args([
                "info",
                "-a",
                "xattr::xdg.origin.url,xattr::xdg.referrer.url",
            ])
            .arg(archive)
            .output();
        attrs.map_or(true, |o| {
            !o.status.success()
                || String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|s| s.trim_start().starts_with("xattr::xdg."))
        })
    }
}

fn ordinary(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.is_symlink()
}

fn root(create: bool) -> Result<PathBuf> {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").context(PRIVATE)?);
    #[cfg(not(windows))]
    let base = std::env::home_dir().context(PRIVATE)?;
    ensure!(base.is_absolute(), PRIVATE);
    #[cfg(windows)]
    ensure!(!remote(&base), PRIVATE);
    let base_meta = fs::symlink_metadata(&base)?;
    ensure!(ordinary(&base_meta) && base_meta.is_dir(), PRIVATE);
    let dir = base.join(".quarkfold-view");
    if create {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        // Never create missing ancestors in the private viewer path.
        builder.recursive(false);
        if let Err(e) = builder.create(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
    }
    let meta = fs::symlink_metadata(&dir)?;
    ensure!(ordinary(&meta) && meta.is_dir(), PRIVATE);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            meta.uid() == base_meta.uid() && meta.mode() & 0o077 == 0,
            PRIVATE
        );
    }
    Ok(dir)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// Expiry uses creation time in the generated name, never the untrusted
// member timestamp. A locked file simply remains for the next pass.
fn cleanup_in(root: &Path, time: u64) -> io::Result<()> {
    for entry in fs::read_dir(root)?.flatten() {
        let name = entry.file_name();
        let Some((stamp, tail)) = name
            .to_str()
            .and_then(|s| s.strip_prefix("view-"))
            .and_then(|s| s.split_once('-'))
        else {
            continue;
        };
        let Some((ext, token)) = tail.split_once('-') else {
            continue;
        };
        if !TYPES.contains(&ext)
            || token.len() != 16
            || !token.bytes().all(|b| b.is_ascii_alphanumeric())
            || !stamp
                .parse::<u64>()
                .is_ok_and(|t| time.saturating_sub(t) >= LIFETIME)
            || !entry.metadata().is_ok_and(|m| ordinary(&m) && m.is_dir())
        {
            continue;
        }
        // Viewers may save additional files here. Never recursively delete
        // their contents or follow a replacement directory or link.
        let dir = entry.path();
        let file = dir.join(format!("Document.{ext}"));
        if fs::symlink_metadata(&file).is_ok_and(|m| ordinary(&m) && m.is_file()) {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(dir);
    }
    Ok(())
}

pub(super) fn cleanup() {
    if !cfg!(test)
        && let Ok(dir) = root(false)
    {
        let _ = cleanup_in(&dir, now());
    }
}

fn check_header(path: &Path, ext: &str) -> Result<()> {
    use io::Read;
    let mut file = fs::File::open(path)?;
    let mut header = [0; 512];
    let n = file.metadata()?.len().min(header.len() as u64) as usize;
    file.read_exact(&mut header[..n])?;
    let bytes = &header[..n];
    // This is a format sanity check. Documents can contain active content.
    let valid = match ext {
        "bmp" => bytes.starts_with(b"BM"),
        "tif" | "tiff" => [b"II*\0", b"MM\0*", b"II+\0", b"MM\0+"]
            .iter()
            .any(|magic| bytes.starts_with(*magic)),
        "heic" | "avif" | "m4a" | "mp4" => bytes.get(4..8) == Some(b"ftyp"),
        // Older cameras and programs start with another part of the file.
        "mov" => bytes.get(4..8).is_some_and(|part| {
            [b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip"]
                .contains(&part.try_into().unwrap())
        }),
        "mkv" | "webm" => bytes.starts_with(b"\x1a\x45\xdf\xa3"),
        "avi" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"AVI "),
        "wav" => {
            (bytes.starts_with(b"RIFF") || bytes.starts_with(b"RF64"))
                && bytes.get(8..12) == Some(b"WAVE")
        }
        "flac" => bytes.starts_with(b"fLaC"),
        "ogg" | "opus" => bytes.starts_with(b"OggS"),
        // A tag, or a first frame: eleven set bits, layer 3 and valid rates.
        // Text in UTF-16 starts almost the same.
        "mp3" => {
            bytes.starts_with(b"ID3")
                || matches!(bytes, [0xff, layer, rates, ..]
                    if layer & 0xe6 == 0xe2 && rates >> 4 != 15 && rates & 12 != 12)
        }
        "pdf" => bytes.starts_with(b"%PDF-"),
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "txt" | "csv" | "tsv" | "md" | "log" | "json" | "srt" => {
            // Zero bytes are normal only in UTF-16, which starts with a mark.
            let wide = bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff");
            let mark = if wide { 2 } else { 0 };
            let start = bytes[mark..].iter().copied().filter(|&b| b != 0).take(4);
            // Excel takes a table with this start for SYLK, which can hold macros.
            let sylk = matches!(ext, "csv" | "tsv") && start.eq(*b"ID;P");
            !sylk
                && (wide || !bytes.contains(&0))
                && !bytes.starts_with(b"MZ")
                && !bytes.starts_with(b"#!")
                && !bytes
                    .windows(15)
                    .any(|s| s.eq_ignore_ascii_case(b"[Desktop Entry]"))
        }
        "docx" | "xlsx" | "pptx" => bytes.starts_with(b"PK\x03\x04"),
        _ => false,
    };
    ensure!(valid, "This file does not match its extension");
    Ok(())
}

fn open_in(
    root: &Path,
    archive: &Path,
    name: &str,
    size: u64,
    job: &Job,
    launch: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let ext = extension(name).context("Only supported documents can be opened directly")?;
    ensure!(size <= MAX_BYTES, "This file is too large to open directly");
    ensure!(!job.cancelled.load(Ordering::Acquire), "Cancelled");
    let prefix = format!("view-{}-{ext}-", now());
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let dir = builder.prefix(&prefix).rand_bytes(16).tempdir_in(root)?;
    let base = dir.path().join("member");
    let summary = quarkfold_engine::extract_member(archive, &base, name, size, job)?;
    ensure!(summary.count == 1 && summary.bytes == size, UNEXPECTED);
    let mut file = base.clone();
    for part in name.split('/') {
        ensure!(
            fs::symlink_metadata(&file).is_ok_and(|m| ordinary(&m) && m.is_dir()),
            UNEXPECTED
        );
        file.push(part);
    }
    let meta = fs::symlink_metadata(&file)?;
    ensure!(
        ordinary(&meta) && meta.is_file() && meta.len() == size,
        UNEXPECTED
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600))?;
    }
    check_header(&file, ext)?;
    // A same-volume rename retains the engine's Windows Zone.Identifier.
    // No member-controlled filename or sibling reaches the viewer.
    let document = dir.path().join(format!("Document.{ext}"));
    fs::rename(file, &document)?;
    fs::remove_dir_all(base)?;
    ensure!(!job.cancelled.load(Ordering::Acquire), "Cancelled");
    launch(&document).context("Cannot open this file with the default app")?;
    let _ = dir.keep();
    Ok(())
}

pub(super) fn open(archive: &Path, name: &str, size: u64, job: &Job) -> Result<()> {
    #[cfg(test)]
    let scratch = tempfile::tempdir()?;
    #[cfg(test)]
    let dir = scratch.path();
    #[cfg(not(test))]
    let dir = &root(true).context(PRIVATE)?;
    open_in(dir, archive, name, size, job, launch)
}

#[cfg(test)]
fn launch(_: &Path) -> Result<()> {
    anyhow::bail!("Viewer disabled during tests")
}

#[cfg(all(windows, not(test)))]
fn launch(path: &Path) -> Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let cwd: Vec<u16> = path
        .parent()
        .context(PRIVATE)?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    // SAFETY: this worker owns the COM apartment until the balanced
    // CoUninitialize call below. The reserved argument must be null.
    let flags = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
    ensure!(
        unsafe { CoInitializeEx(ptr::null(), flags) } >= 0,
        "Cannot open this file with the default app"
    );
    // SAFETY: both strings are NUL-terminated and live for this call.
    // No parameters, shell command, relative path or archive-supplied verb.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            windows_sys::core::w!("open"),
            file.as_ptr(),
            ptr::null(),
            cwd.as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    // SAFETY: CoInitializeEx succeeded on this same thread.
    unsafe { CoUninitialize() };
    ensure!(
        result as isize > 32,
        "Cannot open this file with the default app"
    );
    Ok(())
}

#[cfg(all(not(windows), not(test)))]
fn launch(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("/usr/bin/open");
    #[cfg(not(target_os = "macos"))]
    let mut command = if Path::new("/usr/bin/xdg-open").is_file() {
        std::process::Command::new("/usr/bin/xdg-open")
    } else {
        let mut gio = std::process::Command::new("/usr/bin/gio");
        gio.arg("open");
        gio
    };
    let mut child = command.arg(path).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_requires_an_unambiguous_relative_document_name() {
        for good in [
            "case/report.PDF",
            "notes.txt",
            "文/表.xlsx",
            "a.docx",
            "a.pptx",
            "table.CSV",
            "song.mp3",
            "film.mkv",
            "photo.heic",
        ] {
            assert!(supported(good));
        }
        for bad in [
            "",
            "../file.pdf",
            "a//file.pdf",
            "a/../file.pdf",
            "C:/file.pdf",
            "/file.pdf",
            r"x\file.pdf",
            "a.pdf:foo.txt",
            "a.docm",
            "a.xlsm",
            "a.svg",
            "a.html",
            "a.rtf",
            "a.wmv",
            "a.m3u",
            "a.url",
            "a.ps1",
            "a.csv.bat",
            "a.pdf.exe",
            "a.lnk",
            "a.desktop",
            ".txt",
            "a.pdf.",
            "a.pdf ",
            "a\u{202e}exe.pdf",
            "nul\0.txt",
        ] {
            assert!(!supported(bad), "{bad:?}");
        }
    }

    #[test]
    fn local_documents_are_checked_before_launch() -> Result<()> {
        let root = tempfile::tempdir()?;
        let parent = root.path().join("folder with spaces");
        fs::create_dir(&parent)?;
        let file = parent.join("report.PDF");
        let job = Job::default();
        assert!(local_supported(&file));
        assert_eq!(
            open_local(&parent.join("report.pdf.exe"), &job)
                .unwrap_err()
                .to_string(),
            "QuarkFold cannot open this file type directly."
        );
        let folder = parent.join("folder.pdf");
        fs::create_dir(&folder)?;
        assert_eq!(
            open_local(&folder, &job).unwrap_err().to_string(),
            "Only regular files can be opened directly."
        );
        fs::write(&file, b"MZtest")?;
        assert_eq!(
            open_local(&file, &job).unwrap_err().to_string(),
            "This file does not match its extension"
        );
        let pdf = b"%PDF-1.4\nexample\n";
        fs::write(&file, pdf)?;
        #[cfg(unix)]
        {
            let link = parent.join("link.pdf");
            std::os::unix::fs::symlink(&file, &link)?;
            assert_eq!(
                open_local(&link, &job).unwrap_err().to_string(),
                "Only regular files can be opened directly."
            );
        }
        job.cancel();
        assert_eq!(
            open_local(&file, &job).unwrap_err().to_string(),
            "Cancelled"
        );
        assert_eq!(fs::read(&file)?, pdf);
        Ok(())
    }

    #[test]
    fn headers_must_match_the_requested_type() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("sample");
        let samples = [
            ("pdf", b"%PDF-".as_slice()),
            ("docx", b"PK\x03\x04"),
            ("xlsx", b"PK\x03\x04"),
            ("pptx", b"PK\x03\x04"),
            ("txt", b"text"),
            ("csv", b"name;size\r\n"),
            ("tsv", b"name\tsize\r\n"),
            ("md", b"# Title"),
            ("csv", b"ID;Name\r\n1;Sun cream\r\n"),
            ("log", b"12:00 started"),
            ("log", b"\xff\xfe1\x002\0"),
            ("txt", b"\xfe\xff\0a\0b"),
            ("json", b"{\"a\": 1}"),
            ("srt", b"1\r\n00:00:01,000 --> 00:00:02,000\r\n"),
            ("bmp", b"BM1234"),
            ("tif", b"II*\0"),
            ("tiff", b"MM\0*"),
            ("heic", b"\0\0\0\x18ftypheic"),
            ("avif", b"\0\0\0\x1cftypavif"),
            ("mp3", b"ID3\x04"),
            ("mp3", b"\xff\xfb\x90\x64"),
            ("m4a", b"\0\0\0\x20ftypM4A "),
            ("wav", b"RIFF1234WAVE"),
            ("wav", b"RF641234WAVE"),
            ("flac", b"fLaC"),
            ("ogg", b"OggS"),
            ("opus", b"OggS"),
            ("mp4", b"\0\0\0\x20ftypisom"),
            ("mov", b"\0\0\0\x14ftypqt  "),
            ("mov", b"\0\0\x10\0moov"),
            ("mov", b"\0\0\0\x08wide\0\0\0\0mdat"),
            ("mov", b"\0\0\0\x08free"),
            ("mov", b"\0\0\0\x08skip"),
            ("mov", b"\0\x10\0\0mdat"),
            ("mkv", b"\x1a\x45\xdf\xa3"),
            ("webm", b"\x1a\x45\xdf\xa3"),
            ("avi", b"RIFF1234AVI "),
            ("jpg", b"\xff\xd8\xff"),
            ("jpeg", b"\xff\xd8\xff"),
            ("gif", b"GIF89a"),
            ("webp", b"RIFF1234WEBP"),
            ("png", b"\x89PNG\r\n\x1a\n"),
        ];
        for ext in TYPES {
            assert!(samples.iter().any(|s| s.0 == ext), "no sample for .{ext}");
        }
        for (ext, header) in samples {
            assert!(supported(&format!("photo.{ext}")));
            fs::write(&file, header)?;
            check_header(&file, ext)?;
            for wrong in [
                b"MZmalformed".as_slice(),
                b"\x7fELF\x02\x01\x01\0\0",
                b"#!/bin/sh\n",
                b"L\0\0\0\x01\x14\x02\0\0\0\0\0",
                b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1\0\0\0\0",
            ] {
                fs::write(&file, wrong)?;
                assert!(check_header(&file, ext).is_err(), "{ext} {wrong:?}");
            }
        }
        for (ext, wrong) in [
            ("mp3", b"\xff\xfeM\0Z\0".as_slice()),
            ("csv", b"ID;PWXL;N;E\r\nNN;NAuto_open;ER101C1\r\n"),
            ("tsv", b"\xff\xfeI\0D\0;\0P\0"),
            ("txt", b"# note\n[desktop entry]\nExec=sh\n"),
        ] {
            fs::write(&file, wrong)?;
            assert!(check_header(&file, ext).is_err(), "{ext} {wrong:?}");
        }
        Ok(())
    }

    #[test]
    fn opens_only_the_verified_document_and_keeps_it_until_expiry() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let input = root.join("docs");
        fs::create_dir(&input)?;
        let pdf = b"%PDF-1.4\nexample\n";
        fs::write(input.join("report.PDF"), pdf)?;
        fs::write(input.join("sibling.txt"), "private")?;
        let cache = root.join("cache");
        fs::create_dir(&cache)?;
        for ext in ["qfold", "zip"] {
            let archive = root.join(format!("docs.{ext}"));
            quarkfold_engine::create(&archive, std::slice::from_ref(&input), &Job::default())?;
            #[cfg(windows)]
            let mark = b"[ZoneTransfer]\r\nZoneId=3\r\n";
            #[cfg(windows)]
            {
                fs::write(root.join(format!("docs.{ext}:Zone.Identifier")), mark)?;
                assert!(web_origin(&archive));
            }
            let mut output = PathBuf::new();
            open_in(
                &cache,
                &archive,
                "docs/report.PDF",
                pdf.len() as u64,
                &Job::default(),
                |path| {
                    output = path.to_owned();
                    assert_eq!(path.file_name().unwrap(), "Document.pdf");
                    assert_eq!(fs::read_dir(path.parent().unwrap())?.count(), 1);
                    assert_eq!(fs::read(path)?, pdf);
                    #[cfg(windows)]
                    assert_eq!(
                        fs::read(path.with_file_name("Document.pdf:Zone.Identifier"))?,
                        mark
                    );
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        assert_eq!(fs::metadata(path)?.permissions().mode() & 0o777, 0o600);
                        assert_eq!(
                            fs::metadata(path.parent().unwrap())?.permissions().mode() & 0o777,
                            0o700
                        );
                    }
                    Ok(())
                },
            )?;
            cleanup_in(&cache, now())?;
            assert_eq!(fs::read(&output)?, pdf);
            let other = output.with_file_name("Document.txt");
            fs::write(&other, "saved by viewer")?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                let held = fs::File::options().read(true).share_mode(0).open(&output)?;
                cleanup_in(&cache, now() + LIFETIME)?;
                drop(held);
                assert!(output.exists());
            }
            cleanup_in(&cache, now() + LIFETIME)?;
            assert!(!output.exists());
            assert_eq!(fs::read(other)?, b"saved by viewer");
        }
        Ok(())
    }

    #[test]
    fn errors_and_cancellation_leave_no_viewer_copy() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let archive = dir.path().join("docs.qfold");
        let bad = dir.path().join("bad.pdf");
        let good = dir.path().join("note.txt");
        fs::write(&bad, b"MZtest")?;
        fs::write(&good, b"text")?;
        quarkfold_engine::create(&archive, &[bad, good], &Job::default())?;
        let cache = dir.path().join("cache");
        fs::create_dir(&cache)?;
        for (name, size) in [
            ("bad.pdf", 6),
            ("note.txt", MAX_BYTES + 1),
            ("note.txt", 3),
            ("../note.txt", 4),
        ] {
            assert!(
                open_in(&cache, &archive, name, size, &Job::default(), |_| panic!(
                    "unexpected launch"
                ))
                .is_err()
            );
        }
        let cancelled = Job::default();
        cancelled.cancel();
        assert!(
            open_in(&cache, &archive, "note.txt", 4, &cancelled, |_| panic!(
                "cancelled"
            ))
            .is_err()
        );
        assert!(open_in(&cache, &archive, "note.txt", 4, &Job::default(), launch).is_err());
        assert_eq!(fs::read_dir(&cache)?.count(), 0);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_does_not_follow_directory_symlinks() -> Result<()> {
        let root = tempfile::tempdir()?;
        let outside = tempfile::tempdir()?;
        let target = outside.path().join("Document.pdf");
        fs::write(&target, "untouched")?;
        std::os::unix::fs::symlink(
            outside.path(),
            root.path().join("view-1-pdf-abcdefghijklmnop"),
        )?;
        cleanup_in(root.path(), LIFETIME + 2)?;
        assert_eq!(fs::read(target)?, b"untouched");
        Ok(())
    }
}
