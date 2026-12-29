//! Names that are suggested for new folders.
use super::*;

pub(super) fn extraction_name(name: &str, format: Format) -> String {
    let lower = name.to_ascii_lowercase();
    let suffix = format!(".{}", format.ext());
    let stem = if lower.ends_with(".tar.zstd") {
        name.get(..name.len() - ".tar.zstd".len())
    } else if lower.ends_with(&suffix) {
        name.get(..name.len() - suffix.len())
    } else {
        name.rsplit_once('.').map(|(stem, _)| stem)
    };
    match stem {
        Some(stem) if !stem.is_empty() => format!("{stem} - extracted"),
        _ => "Extracted".into(),
    }
}

#[test]
fn suggested_folder_handles_aliases_and_extension_only_files() {
    assert_eq!(extraction_name("lib.NUPKG", Format::Zip), "lib - extracted");
    assert_eq!(
        extraction_name("logs.tar.zstd", Format::Zstd),
        "logs - extracted"
    );
    assert_eq!(extraction_name(".tgz", Format::Gzip), "Extracted");
    assert_eq!(extraction_name(".qf", Format::Qf), "Extracted");
    assert_eq!(
        extraction_name("docs.TBZ2", Format::Bzip2),
        "docs - extracted"
    );
    assert_eq!(
        extraction_name("صور.tar.zst", Format::Zstd),
        "صور - extracted"
    );
}
