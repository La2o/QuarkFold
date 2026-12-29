//! Names that are suggested for new folders.
use super::*;
use quarkfold_engine::naming::archive_stem;

pub(super) fn extraction_name(name: &str, format: Format) -> String {
    match archive_stem(name, format) {
        Some(stem) => format!("{stem} - extracted"),
        None => "Extracted".into(),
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
