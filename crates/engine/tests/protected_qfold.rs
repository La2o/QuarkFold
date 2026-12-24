use anyhow::Result;
use quarkfold_engine::{
    Job, PasswordRejected, PasswordRequired, create, extract, extract_member, list, test,
};
use std::fs;

fn protected(secret: &str) -> Result<Job> {
    let mut job = Job::default();
    job.set_password(secret.to_owned())?;
    Ok(job)
}

#[test]
fn password_never_falls_back_to_plaintext() -> Result<()> {
    assert!(protected("").is_err());
    let root = tempfile::tempdir()?;
    let input = root.path().join("private.txt");
    fs::write(&input, "file content")?;
    let job = protected("example")?;
    let out = input.with_extension("tar.zst");
    assert!(create(&out, std::slice::from_ref(&input), &job).is_err());
    assert!(!out.exists());
    let out = input.with_extension("qfold");
    create(&out, std::slice::from_ref(&input), &job)?;
    assert!(fs::read(&out)?.starts_with(b"age-encryption.org/v1\n"));
    assert_eq!(list(&out, &job)?[0].name, "private.txt");
    let member = root.path().join("member");
    let err = extract_member(&out, &member, "private.txt", 12, &Job::default()).unwrap_err();
    assert!(err.is::<PasswordRequired>());
    assert!(!member.exists());
    extract_member(&out, &member, "private.txt", 12, &job)?;
    assert_eq!(fs::read(member.join("private.txt"))?, b"file content");
    let other = input.with_extension("other.qfold");
    create(&other, &[input], &job)?;
    assert_ne!(fs::read(other)?, fs::read(out)?);
    Ok(())
}

#[test]
fn encrypted_qfold_authenticates_names_contents_and_end_of_stream() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut job = protected("عبارة 🗝 long test passphrase")?;
    job.options.deep_deduplicate = true;
    let base = root.path();
    let source = base.join("private-name.bin");
    let copy = base.join("copy.bin");
    let shifted = base.join("shifted.bin");
    let mut state = 41093u32;
    let data: Vec<u8> = (0..(2 << 20))
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect();
    fs::write(&source, &data)?;
    fs::write(&copy, &data)?;
    let changed = [b"insert".as_slice(), &data].concat();
    fs::write(&shifted, &changed)?;
    let archive = base.join("sample.qfold");
    let summary = create(&archive, &[source, copy, shifted], &job)?;
    assert!(summary.packed < 3 << 20);
    let raw = fs::read(&archive)?;
    assert!(
        !raw.windows(16)
            .any(|w| w == b"private-name.bin" || w == &data[100..116])
    );
    for e in [
        list(&archive, &Job::default()).unwrap_err(),
        test(&archive, &Job::default()).unwrap_err(),
    ] {
        assert!(e.is::<PasswordRequired>());
    }
    assert_eq!(list(&archive, &job)?.len(), 3);
    assert_eq!(test(&archive, &job)?, summary);
    let out = base.join("out");
    let wrong = extract(&archive, &out, &protected("wrong")?).unwrap_err();
    assert!(wrong.is::<PasswordRejected>(), "{wrong:#}");
    assert!(!out.exists());
    let corrupt = base.join("corrupt.qfold");
    let mut modified = raw.clone();
    let offset = modified.len() - 1;
    modified[offset] ^= 1;
    fs::write(&corrupt, modified)?;
    let damaged = extract(&corrupt, &out, &job).unwrap_err();
    assert!(!damaged.is::<PasswordRequired>() && !damaged.is::<PasswordRejected>());
    assert!(!out.exists());
    fs::write(&corrupt, &raw[..offset])?;
    assert!(test(&corrupt, &job).is_err());
    assert_eq!(extract(&archive, &out, &job)?, summary);
    assert_eq!(fs::read(out.join("private-name.bin"))?, data);
    assert_eq!(fs::read(out.join("copy.bin"))?, data);
    assert_eq!(fs::read(out.join("shifted.bin"))?, changed);
    Ok(())
}
