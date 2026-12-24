use quarkfold_engine::{
    Job, PasswordRejected, PasswordRequired, create, extract, extract_member, list, test,
};
use std::{fs, process::Command};
use zip::HasZipMetadata;

fn protected(password: &str) -> anyhow::Result<Job> {
    let mut job = Job::default();
    job.set_password(password.to_owned())?;
    Ok(job)
}

#[test]
fn encrypted_formats_require_passwords_and_restore_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("sample");
    fs::create_dir_all(input.join("empty"))?;
    let data = "Some test data\n".repeat(10000);
    fs::write(input.join("秘密.txt"), &data)?;
    fs::write(input.join("another.txt"), &data)?;
    fs::write(input.join("zero"), [])?;
    let mut job = protected("مفتاح-🔑")?;
    job.options.threads = 2;
    let plain = Job::default();
    for ext in ["zip", "7z"] {
        let archive = input.with_extension(ext);
        let out = dir.path().join(format!("out-{ext}"));
        let original = create(&archive, std::slice::from_ref(&input), &job)?;
        if ext == "zip" {
            assert_eq!(list(&archive, &plain)?.len(), original.count);
            let z = zip::ZipArchive::new(fs::File::open(&archive)?)?;
            for i in 0..z.len() {
                let item = z.by_index_data(i)?;
                if !item.is_dir() {
                    assert!(item.encrypted());
                    assert!(matches!(
                        item.get_metadata().aes_settings(),
                        Some((zip::AesMode::Aes256, _))
                    ));
                }
            }
        } else {
            assert!(list(&archive, &plain).unwrap_err().is::<PasswordRequired>());
            let z = sevenz_rust2::ArchiveReader::open(&archive, "مفتاح-🔑".into())?;
            for (i, item) in z.archive().files.iter().enumerate() {
                if item.size > 0 {
                    assert!(z.archive().is_file_encrypted(i));
                }
            }
        }
        assert!(test(&archive, &plain).unwrap_err().is::<PasswordRequired>());
        assert!(
            extract(&archive, &out, &plain)
                .unwrap_err()
                .is::<PasswordRequired>()
        );
        let wrong = extract(&archive, &out, &protected("incorrect")?).unwrap_err();
        assert!(wrong.is::<PasswordRejected>(), "{ext}: {wrong:#}");
        let mut limited = protected("مفتاح-🔑")?;
        limited.options.max_bytes = 1;
        let denied = extract(&archive, &out, &limited).unwrap_err();
        assert!(!denied.is::<PasswordRejected>() && !denied.is::<PasswordRequired>());
        assert!(!out.exists());
        assert_eq!(test(&archive, &job)?, original);
        let member = dir.path().join(format!("member-{ext}"));
        let name = "sample/秘密.txt";
        let size = data.len() as u64;
        let error = extract_member(&archive, &member, name, size, &plain).unwrap_err();
        assert!(error.is::<PasswordRequired>());
        extract_member(&archive, &member, name, size, &job)?;
        assert_eq!(fs::read_to_string(member.join(name))?, data);
        assert_eq!(fs::read_dir(member.join("sample"))?.count(), 1);
        assert_eq!(extract(&archive, &out, &job)?, original);
        assert!(out.join("sample/empty").is_dir());
        assert_eq!(fs::read_to_string(out.join("sample/秘密.txt"))?, data);
        assert_eq!(fs::read_to_string(out.join("sample/another.txt"))?, data);
        assert!(fs::read(out.join("sample/zero"))?.is_empty());
    }
    Ok(())
}

#[test]
fn zip_refuses_to_claim_protection_for_only_folders() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("folder");
    fs::create_dir(&input)?;
    let out = dir.path().join("folder.zip");
    assert!(create(&out, &[input], &protected("test")?).is_err());
    assert!(!out.exists());
    Ok(())
}

#[test]
#[ignore = "set QUARKFOLD_TEST_7ZA to the absolute path of 7za"]
fn external_7zip_password_interop() -> anyhow::Result<()> {
    let cli = std::env::var("QUARKFOLD_TEST_7ZA")?;
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("example.txt");
    let payload = "archive test\n".repeat(1000);
    fs::write(&input, &payload)?;
    let job = protected("interop-test")?;
    for (ext, switch) in [
        ("zip", "-mem=AES256"),
        ("7z", "-mhe=on"),
        ("7z", "-mhe=off"),
    ] {
        let own = dir.path().join(format!("local-{switch}.{ext}"));
        create(&own, std::slice::from_ref(&input), &job)?;
        assert!(
            Command::new(&cli)
                .args(["t", "-pinterop-test"])
                .arg(&own)
                .status()?
                .success()
        );

        let external = dir.path().join(format!("external-{switch}.{ext}"));
        assert!(
            Command::new(&cli)
                .current_dir(dir.path())
                .args(["a", "-pinterop-test", switch])
                .arg(&external)
                .arg("example.txt")
                .status()?
                .success()
        );
        assert!(
            test(&external, &Job::default())
                .unwrap_err()
                .is::<PasswordRequired>()
        );
        let out = dir.path().join(format!("out-{switch}"));
        extract(&external, &out, &job)?;
        assert_eq!(fs::read_to_string(out.join("example.txt"))?, payload);
    }
    Ok(())
}
