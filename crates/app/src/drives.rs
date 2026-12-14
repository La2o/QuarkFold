use super::*;

#[cfg(windows)]
pub fn roots() -> Vec<PathBuf> {
    // SAFETY: GetLogicalDrives has no arguments or caller-owned resources.
    // Read the drive mask without probing disconnected shares or empty media.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    from_mask(mask)
}

#[cfg(any(windows, test))]
fn from_mask(mask: u32) -> Vec<PathBuf> {
    (0..26u8)
        .filter(|bit| mask & (1u32 << bit) != 0)
        .map(|bit| PathBuf::from(format!("{}:\\", char::from(b'A' + bit))))
        .collect()
}

#[cfg(not(windows))]
pub fn roots() -> Vec<PathBuf> {
    let mut disks = BTreeSet::from([PathBuf::from("/")]);
    #[cfg(target_os = "macos")]
    let locations = vec![PathBuf::from("/Volumes")];
    #[cfg(not(target_os = "macos"))]
    let locations = {
        let mut paths = vec![PathBuf::from("/mnt"), PathBuf::from("/media")];
        if let Some(user) = std::env::var_os("USER") {
            paths.push(Path::new("/media").join(&user));
            paths.push(Path::new("/run/media").join(user));
        }
        paths
    };
    for location in locations {
        if let Ok(entries) = fs::read_dir(location) {
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    disks.insert(entry.path());
                }
            }
        }
    }
    disks.into_iter().collect()
}

#[test]
fn drive_letters_include_gaps_and_last_letter() {
    assert!(from_mask(0).is_empty());
    assert_eq!(
        from_mask(4 | 8 | 32 | (1 << 25)),
        ["C:\\", "D:\\", "F:\\", "Z:\\"].map(PathBuf::from)
    );
}
