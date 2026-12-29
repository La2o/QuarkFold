//! Names for new files and folders. Nothing is ever overwritten, so a name that
//! is taken gets a number.
use super::*;

/// The name of an archive without its ending, or nothing if no name for a folder
/// is left. `format` is what [`Format::detect`] says about it.
pub fn archive_stem(name: &str, format: Format) -> Option<&str> {
    let lower = name.to_ascii_lowercase();
    let suffix = format!(".{}", format.ext());
    let stem = if lower.ends_with(".tar.zstd") {
        name.get(..name.len() - ".tar.zstd".len())
    } else if lower.ends_with(&suffix) {
        name.get(..name.len() - suffix.len())
    } else {
        name.rsplit_once('.').map(|(stem, _)| stem)
    };
    // Windows cannot open a folder that ends with a dot or a space.
    stem.map(|stem| stem.trim_end_matches([' ', '.']))
        .filter(|stem| !stem.is_empty() && !is_device(stem))
}

/// The same name with a number, such as `photos (2).tar.gz`. For a folder, use
/// [`fitted`] with the number as the ending, because a folder has no extension.
pub fn numbered(name: &str, n: u32) -> String {
    let (stem, end) = split(name);
    fitted(stem, &format!(" ({n}){end}"))
}

/// `stem` and `end` together, with the stem cut to what a file system allows.
pub fn fitted(stem: &str, end: &str) -> String {
    let mut stem = stem.to_owned();
    while length(&stem) + length(end) > LONGEST && stem.pop().is_some() {}
    stem + end
}

const LONGEST: usize = 255;

/// Windows counts UTF-16 units and Linux counts bytes.
fn length(name: &str) -> usize {
    match cfg!(windows) {
        true => name.encode_utf16().count(),
        false => name.len(),
    }
}

/// Whether a file system allows a name of this length.
pub(crate) fn fits(name: &str) -> bool {
    length(name) <= LONGEST
}

/// The extension with its dot. `.tar` belongs to the one that follows it.
fn split(name: &str) -> (&str, &str) {
    let dot = |name: &str| name.rfind('.').filter(|&n| n > 0);
    let Some(mut at) = dot(name) else {
        return (name, "");
    };
    // `Mr. Smith` has no extension, and a very long one is none either.
    if at + 1 == name.len() || name[at..].contains(' ') || length(&name[at..]) > 32 {
        return (name, "");
    }
    if let Some(tar) = dot(&name[..at])
        && name[tar..at].eq_ignore_ascii_case(".tar")
    {
        at = tar;
    }
    name.split_at(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stem_leaves_out_the_whole_ending() {
        for (name, format, stem) in [
            ("photos.tar.gz", Gzip, Some("photos")),
            ("photos.TGZ", Gzip, Some("photos")),
            ("logs.tar.zstd", Zstd, Some("logs")),
            ("logs.tar.zst", Zstd, Some("logs")),
            ("lib.NUPKG", Zip, Some("lib")),
            ("v1.2.zip", Zip, Some("v1.2")),
            (".hidden.zip", Zip, Some(".hidden")),
            ("..data.7z", Seven, Some("..data")),
            ("photos (2).zip", Zip, Some("photos (2)")),
            // Windows cannot open a folder that ends like this.
            ("photos .zip", Zip, Some("photos")),
            ("photos..zip", Zip, Some("photos")),
            ("photos. .tar.gz", Gzip, Some("photos")),
            ("...zip", Zip, None),
            (" .zip", Zip, None),
            ("CON.zip", Zip, None),
            ("nul.txt.zip", Zip, None),
            ("com1.tar.gz", Gzip, None),
            ("console.zip", Zip, Some("console")),
            ("صور.tar.zst", Zstd, Some("صور")),
            ("صور.zip", Zip, Some("صور")),
            (".tar.gz", Gzip, None),
            (".tgz", Gzip, None),
            (".tar.zstd", Zstd, None),
            (".zip", Zip, None),
            ("zip", Zip, None),
        ] {
            assert_eq!(archive_stem(name, format), stem, "{name}");
        }
    }

    #[test]
    fn the_number_comes_before_the_whole_ending() {
        for (name, third) in [
            ("photos.tar.gz", "photos (3).tar.gz"),
            ("photos.TAR.zstd", "photos (3).TAR.zstd"),
            ("photos.7z", "photos (3).7z"),
            ("report.pdf.qfold", "report.pdf (3).qfold"),
            ("photos", "photos (3)"),
            ("photos (2).zip", "photos (2) (3).zip"),
            ("صور.tar.gz", "صور (3).tar.gz"),
            (".bashrc", ".bashrc (3)"),
            (".config.json", ".config (3).json"),
            (".tar.gz", ".tar (3).gz"),
            ("Notes by Mr. Smith", "Notes by Mr. Smith (3)"),
            ("ends with a dot.", "ends with a dot. (3)"),
        ] {
            assert_eq!(numbered(name, 3), third);
        }
    }

    #[test]
    fn long_names_keep_their_number_and_ending() {
        let name = "ä".repeat(300) + ".tar.gz";
        let name = numbered(&name, 12);
        assert!(name.ends_with("ä (12).tar.gz"));
        let length = match cfg!(windows) {
            true => name.encode_utf16().count(),
            false => name.len(),
        };
        assert!((254..=255).contains(&length), "{length}");
        // This is no extension, so the name itself gets shorter.
        let name = numbered(&format!("a.{}", "b".repeat(253)), 2);
        assert!(name.starts_with("a.bbb") && name.ends_with("b (2)"));
        assert_eq!(name.len(), 255);
    }
}
