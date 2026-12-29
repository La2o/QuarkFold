//! File type icons and the installer entries that refer to them.
use std::{collections::BTreeMap, fs, path::PathBuf};

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn read(path: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn text(path: &str) -> String {
    String::from_utf8(read(path)).unwrap()
}

/// Icon IDs and files in the order of the resource file.
fn resources() -> Vec<(u32, String)> {
    text("crates/app/quarkfold.rc")
        .lines()
        .filter_map(|line| line.split_once(" ICON "))
        .map(|(id, file)| {
            let file = file.trim_matches('"').trim_start_matches("../../");
            (id.parse().unwrap(), file.to_owned())
        })
        .collect()
}

/// The file type icons, without the app's own.
fn types() -> Vec<(u32, String)> {
    let types = resources().split_off(1);
    let ids: Vec<_> = types.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, (101..=108).collect::<Vec<_>>());
    types
}

/// Width and RGBA pixels of every picture in an icon file.
fn pictures(file: &str) -> Vec<(u32, Vec<u8>)> {
    let bytes = read(file);
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    (0..usize::from(bytes[4]))
        .map(|i| {
            let (size, at) = (word(6 + 16 * i + 8), word(6 + 16 * i + 12));
            let png = eframe::icon_data::from_png_bytes(&bytes[at..at + size])
                .unwrap_or_else(|e| panic!("{file}: {e}"));
            // The directory stores 256 as zero.
            let listed = bytes[6 + 16 * i];
            assert_eq!((png.width % 256, png.height), (listed.into(), png.width));
            (png.width, png.rgba)
        })
        .collect()
}

#[test]
fn icons_have_every_size() {
    for (_, file) in types() {
        let pictures = pictures(&file);
        let sizes: Vec<_> = pictures.iter().map(|p| p.0).collect();
        assert_eq!(sizes, SIZES, "{file}");
        for (size, rgba) in pictures {
            let alpha = |x: u32, y: u32| rgba[(y * size + x) as usize * 4 + 3];
            let end = size - 1;
            for (x, y) in [(0, 0), (end, 0), (0, end), (end, end)] {
                assert_eq!(alpha(x, y), 0, "{file} {size}: corner {x}, {y}");
            }
            let opaque = rgba.chunks(4).filter(|p| p[3] == 255).count();
            assert!(opaque * 2 > (size * size) as usize, "{file} {size}: empty");
        }
    }
}

/// The smallest pictures must differ for everyone, not only in one hue.
#[test]
fn icons_differ_at_16_pixels() {
    // Gray, then blindness to red and to green after Machado et al. (2009).
    const VISION: [(&str, f32, [[f32; 3]; 3]); 4] = [
        ("color", 75., [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]),
        ("gray", 40., [[0.2126, 0.7152, 0.0722]; 3]),
        (
            "no red",
            50.,
            [
                [0.152286, 1.052583, -0.204868],
                [0.114503, 0.786281, 0.099216],
                [-0.003882, -0.048116, 1.051998],
            ],
        ),
        (
            "no green",
            65.,
            [
                [0.367322, 0.860646, -0.227968],
                [0.280085, 0.672501, 0.047413],
                [-0.01182, 0.04294, 0.968881],
            ],
        ),
    ];
    let small: Vec<_> = types()
        .into_iter()
        .map(|(_, file)| (file.clone(), pictures(&file).swap_remove(0).1))
        .collect();
    for (vision, least, matrix) in VISION {
        let seen = |rgba: &[u8]| -> Vec<[f32; 3]> {
            let see = |pixel: &[u8]| {
                // Shown on white.
                let light = [0, 1, 2].map(|i| {
                    let alpha = f32::from(pixel[3]) / 255.;
                    (f32::from(pixel[i]) / 255. * alpha + 1. - alpha).powf(2.2)
                });
                matrix.map(|row| {
                    let sum: f32 = row.iter().zip(light).map(|(a, b)| a * b).sum();
                    sum.clamp(0., 1.).powf(1. / 2.2) * 255.
                })
            };
            rgba.chunks(4).map(see).collect()
        };
        for (i, (a, first)) in small.iter().enumerate() {
            for (b, second) in &small[i + 1..] {
                let pairs = seen(first).into_iter().zip(seen(second));
                let apart = pairs
                    .map(|(p, q)| p.iter().zip(q).map(|(x, y)| (x - y).powi(2)).sum::<f32>())
                    .map(f32::sqrt)
                    .sum::<f32>()
                    / 256.;
                println!("{vision} {apart:.0} {a} {b}");
                assert!(apart >= least, "{vision}: {a} and {b} differ by {apart}");
            }
        }
    }
}

/// A blurred gap or a stub of a tail turns the small comic page into a floppy disk.
#[test]
fn small_comic_has_clear_panels_and_a_bubble() {
    const WHITE: [u8; 3] = [255; 3];
    for ((size, rgba), (start, end)) in
        pictures("assets/types/comic.ico")
            .into_iter()
            .zip([(3, 13), (4, 16), (4, 20)])
    {
        let row = |y: usize| -> Vec<[u8; 3]> {
            (start..end)
                .map(|x| (y * size as usize + x) * 4)
                .map(|at| rgba[at..at + 3].try_into().unwrap())
                .collect()
        };
        let line = (start..end).find(|y| !row(*y).contains(&WHITE)).unwrap();
        let tile = row(line)[0];
        for y in start..line {
            let gap: Vec<_> = row(y).into_iter().filter(|p| *p != WHITE).collect();
            assert_eq!(gap, [tile], "{size}: gap between the panels in row {y}");
        }
        // The bubble is the darkest part. Its tail narrows from two pixels to one.
        let dark = (line..end).flat_map(row).min_by_key(|p| p[1]).unwrap();
        let widths: Vec<_> = (line..end)
            .map(|y| row(y).into_iter().filter(|p| *p == dark).count())
            .filter(|wide| *wide > 0)
            .collect();
        assert!(widths.ends_with(&[2, 1]), "{size}: tail in {widths:?}");
    }
}

#[test]
fn every_offered_type_has_a_group_and_an_icon() {
    let script = text("packaging/windows/associations.nsh");
    let entries = |name: &str| -> Vec<Vec<String>> {
        let start = script.find(&format!("!macro {name} action")).unwrap();
        script[start..]
            .lines()
            .skip(1)
            .take_while(|line| *line != "!macroend")
            .map(|line| line.trim().strip_prefix("!insertmacro ${action} ").unwrap())
            .map(|line| line.split(' ').map(str::to_owned).collect())
            .collect()
    };
    let icons: BTreeMap<_, _> = resources().into_iter().collect();
    let mut groups = BTreeMap::new();
    for group in entries("ArchiveGroups") {
        let id = group.last().unwrap().parse().unwrap();
        let file = icons.get(&id).unwrap_or_else(|| panic!("No icon {id}"));
        assert!(file.starts_with("assets/types/"), "{file}");
        groups.insert(group[0].clone(), file.as_str());
    }
    let mut files: Vec<_> = groups.values().collect();
    files.sort();
    files.dedup();
    assert_eq!(files.len(), 8);

    let types = [entries("ArchiveTypes"), entries("TarSuffixes")].concat();
    assert_eq!(types.len(), 39);
    for entry in &types {
        let [ext, group] = &entry[..] else {
            panic!("{entry:?}")
        };
        assert!(groups.contains_key(group), "{ext}: unknown group {group}");
    }
    for (ext, name) in [
        (".qfold", "qfold"),
        (".zip", "zip"),
        (".7z", "7z"),
        (".rar", "rar"),
        (".cab", "cab"),
        (".gz", "tar"),
        (".jar", "package"),
        (".cbz", "comic"),
    ] {
        let entry = types.iter().find(|entry| entry[0] == ext).unwrap();
        assert_eq!(groups[&entry[1]], format!("assets/types/{name}.ico"));
    }
}

#[cfg(windows)]
#[test]
fn program_contains_the_icons() {
    use std::{os::windows::ffi::OsStrExt, path::Path, ptr};
    use windows_sys::Win32::UI::{Shell::ExtractIconExW, WindowsAndMessaging::DestroyIcon};

    // Windows sorts by ID, so the lowest one is the icon at position 0.
    assert_eq!(resources()[0], (1, "assets/quarkfold.ico".to_owned()));
    let types = types();

    let program = Path::new(env!("CARGO_BIN_EXE_quarkfold-desktop"));
    let wide: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: The path ends in zero. No icons are requested, only their number.
    let count = unsafe { ExtractIconExW(wide.as_ptr(), -1, ptr::null_mut(), ptr::null_mut(), 0) };
    assert_eq!(count as usize, 1 + types.len());
    // A negative position asks for an ID, as the installer entries do.
    let load = |id: u32| {
        let mut icon = ptr::null_mut();
        // SAFETY: The path ends in zero and there is room for the one small icon requested.
        unsafe { ExtractIconExW(wide.as_ptr(), -(id as i32), ptr::null_mut(), &mut icon, 1) };
        let found = !icon.is_null();
        if found {
            // SAFETY: Windows created this icon for us and nothing else uses it.
            unsafe { DestroyIcon(icon) };
        }
        found
    };
    for (id, file) in &types {
        assert!(load(*id), "{file} is missing");
    }
    assert!(!load(109));
}
