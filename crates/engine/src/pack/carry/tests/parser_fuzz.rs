//! The name puts this campaign in the daily job.
use super::*;

mod archives;

const MIXED: [&str; 2] = ["mixed", "same"];

#[test]
fn changed_recipes_are_refused_or_restore_the_same_file() -> Result<()> {
    let entry = |name: &str, size: usize| Entry {
        name: name.into(),
        dir: false,
        size: size as u64,
    };
    // The recipe takes 32 KiB from each of two files around a literal.
    let first = noise(1, 65536);
    let second = noise(2, 65536);
    let mut seed = 65541u64.to_le_bytes().to_vec();
    for (id, offset) in [(1u64, 0u64), (2, 512)] {
        seed.push(1);
        seed.extend(32768u32.to_le_bytes());
        seed.extend(id.to_le_bytes());
        seed.extend(offset.to_le_bytes());
        if id == 1 {
            seed.push(0);
            seed.extend(5u32.to_le_bytes());
            seed.extend(b"value");
        }
    }
    let accepted = std::sync::atomic::AtomicUsize::new(0);
    let check = |bytes: &[u8]| {
        let run = || -> Result<()> {
            let dir = tempfile::tempdir()?;
            let archive = dir.path().join("a.qfold");
            let mut out = Vec::new();
            let payload = [b"x", first.as_slice(), &second, bytes, bytes].concat();
            let frames = qf::encode(&mut out, 1, 1, payload.len() as u64, 6, |to| {
                Ok(to.write_all(&payload)?)
            })?;
            let mut records = Builder::new(5)?;
            records.push(&entry("gone", 1), 0, Kind::File)?;
            records.push(&entry("first", 65536), 0, Kind::File)?;
            records.push(&entry("second", 65536), 0, Kind::File)?;
            let n = bytes.len() as u64;
            // The later one can refer to what an edit leaves of the other.
            for name in MIXED {
                records.push(&entry(name, 65541), 0, Kind::Recipe(n))?;
            }
            records.finish(&mut out, &frames)?;
            fs::write(&archive, out)?;
            // The daily job limits the address space, which threads use up.
            let mut job = Job::default();
            job.options.threads = 2;
            let valid = crate::extract(&archive, &dir.path().join("before"), &job).is_ok();
            for name in ["gone", "first", "second", "mixed"] {
                let mut remove = vec!["gone".to_owned()];
                if name != "gone" {
                    remove.push(name.into());
                }
                let changes = Edits {
                    remove,
                    ..Edits::default()
                };
                let output = dir.path().join(format!("{name}.qfold"));
                let result = edit(&archive, &output, &changes, &job);
                assert_eq!(result.is_ok(), valid, "{result:?}");
                if valid {
                    let restored = dir.path().join(name);
                    crate::extract(&output, &restored, &job)?;
                    for mixed in MIXED.into_iter().filter(|mixed| *mixed != name) {
                        let before = fs::read(dir.path().join("before").join(mixed))?;
                        assert!(fs::read(restored.join(mixed))? == before);
                    }
                    assert!(!restored.join(name).exists());
                }
            }
            accepted.fetch_add(usize::from(valid), Relaxed);
            Ok(())
        };
        run().unwrap();
    };
    check(&seed);
    assert_eq!(accepted.swap(0, Relaxed), 1);
    // Each case writes, restores and edits archives.
    let cases = crate::parser_fuzz::counted("QFOLD_RECIPE_CASES", 64, |rng| {
        if rng.draw(2) == 0 {
            return check(&rng.change(&seed));
        }
        // Copy from elsewhere. Many of these recipes are valid.
        let mut bytes = seed.clone();
        for copy in [8, 39] {
            let id = [1, 2, 1, 2, 1, 2, 0, 3][rng.draw(8)] as u64;
            let offset = rng.draw(33_000) as u64;
            bytes[copy + 5..copy + 13].copy_from_slice(&id.to_le_bytes());
            bytes[copy + 13..copy + 21].copy_from_slice(&offset.to_le_bytes());
        }
        check(&bytes);
    });
    let accepted = accepted.into_inner();
    eprintln!("{accepted} of {cases} changed recipes accepted");
    assert!(cases < 64 || accepted > 0);
    Ok(())
}
