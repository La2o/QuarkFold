//! One-click updates for the per-user x64 NSIS installation only.
use super::*;
use ring::{digest, signature};
use std::{
    fs,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    process::Command,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
};

const NAME: &str = "QuarkFold-Windows-x64-Setup.exe";
const LIMIT: u64 = 128 << 20;
const KEY: &str = include_str!("../../../../packaging/windows/updates-p256.hex");

fn local() -> Result<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local app data")?);
    ensure!(root.is_absolute(), "Expected a local app data path");
    Ok(root)
}

fn is_installed() -> Result<bool> {
    let dir = local()?.join("Programs").join("QuarkFold");
    Ok(dir.join("Uninstall.exe").is_file()
        && dir.join("quarkfold.exe").is_file()
        && std::env::current_exe()?.canonicalize()?
            == dir.join("quarkfold-desktop.exe").canonicalize()?)
}

pub(super) fn installed() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| is_installed().unwrap_or(false))
}

#[derive(Clone)]
pub(crate) struct Installer {
    version: Version,
    size: u64,
    hash: String,
}

fn url(version: &Version, name: &str) -> String {
    format!("https://github.com/La2o/QuarkFold/releases/download/v{version}/{name}")
}

fn asset<'a>(
    release: &'a serde_json::Value,
    version: &Version,
    name: &str,
) -> Result<&'a serde_json::Value> {
    let mut assets = release["assets"]
        .as_array()
        .context("Missing assets")?
        .iter()
        .filter(|v| v["name"] == name);
    let file = assets.next().context("Missing update file")?;
    ensure!(
        assets.next().is_none()
            && file["state"] == "uploaded"
            && file["browser_download_url"] == url(version, name),
        "Unexpected update file"
    );
    Ok(file)
}

fn sha256(data: &[u8]) -> String {
    use std::fmt::Write;
    digest::digest(&digest::SHA256, data)
        .as_ref()
        .iter()
        .fold(String::new(), |mut s, b| {
            write!(s, "{b:02x}").unwrap();
            s
        })
}

fn verify(version: &Version, hash: &str, sig: &[u8]) -> Result<()> {
    let key = KEY
        .trim()
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    let message = format!("QuarkFold Windows x64 v{version}\n{hash}\n");
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, key)
        .verify(message.as_bytes(), sig)
        .map_err(|_| anyhow::anyhow!("Invalid QuarkFold update signature"))
}

impl Installer {
    pub(super) fn from_release(release: &serde_json::Value, version: &Version) -> Result<Self> {
        ensure!(
            release["tag_name"] == format!("v{version}"),
            "Unexpected release tag"
        );
        let exe = asset(release, version, NAME)?;
        let sig = asset(release, version, &format!("{NAME}.sig"))?;
        let size = exe["size"].as_u64().context("Missing installer size")?;
        ensure!(
            (1..=LIMIT).contains(&size) && sig["size"] == 64,
            "Unexpected update size"
        );
        let hash = exe["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .context("Missing SHA-256")?;
        ensure!(
            hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid SHA-256"
        );
        Ok(Self {
            version: version.clone(),
            size,
            hash: hash.to_ascii_lowercase(),
        })
    }

    fn download(self, done: &AtomicU64, stop: &AtomicBool) -> Result<Package> {
        ensure!(
            self.version > Version::parse(INSTALLED)?,
            "Release is no longer newer"
        );
        self.fetch_verified(done, stop)
    }
    fn fetch_verified(self, done: &AtomicU64, stop: &AtomicBool) -> Result<Package> {
        let sig = fetch(
            url(&self.version, &format!("{NAME}.sig")),
            64,
            &AtomicU64::new(0),
            stop,
        )?;
        verify(&self.version, &self.hash, &sig)?;
        let bytes = fetch(url(&self.version, NAME), self.size, done, stop)?;
        ensure!(
            sha256(&bytes) == self.hash,
            "The installer checksum did not match"
        );
        Ok(Package {
            installer: self,
            bytes,
        })
    }
}

fn allowed_redirect(next: &str) -> bool {
    next.parse::<ureq::http::Uri>().is_ok_and(|u| {
        u.scheme_str() == Some("https")
            && u.authority()
                .is_some_and(|a| a.as_str() == "release-assets.githubusercontent.com")
    })
}

fn fetch(mut address: String, size: u64, done: &AtomicU64, stop: &AtomicBool) -> Result<Vec<u8>> {
    let agent = client(180);
    for _ in 0..3 {
        ensure!(!stop.load(Relaxed), "Update cancelled");
        let mut response = agent
            .get(&address)
            .call()
            .context("Cannot download the update from GitHub")?;
        if response.status().is_redirection() {
            let next = response
                .headers()
                .get("Location")
                .context("Missing GitHub redirect")?
                .to_str()?;
            ensure!(allowed_redirect(next), "Unexpected update host");
            address = next.into();
            continue;
        }
        ensure!(response.status().as_u16() == 200, "Update download failed");
        return read_exact_size(response.body_mut().as_reader(), size, done, stop);
    }
    anyhow::bail!("Too many redirects")
}

fn read_exact_size(
    mut reader: impl Read,
    size: u64,
    done: &AtomicU64,
    stop: &AtomicBool,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(size as usize);
    let mut buf = [0; 64 << 10];
    loop {
        ensure!(!stop.load(Relaxed), "Update cancelled");
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(
            bytes.len() + n <= size as usize,
            "Update larger than advertised"
        );
        bytes.extend_from_slice(&buf[..n]);
        done.store(bytes.len() as u64, Relaxed);
    }
    ensure!(bytes.len() == size as usize, "Incomplete update");
    Ok(bytes)
}

pub(crate) struct Transfer {
    size: u64,
    done: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Package>>,
}

impl Transfer {
    pub(super) fn start(installer: Installer, wake: egui::Context) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let done = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let transfer = Self {
            size: installer.size,
            done: done.clone(),
            stop: stop.clone(),
            rx,
        };
        std::thread::Builder::new()
            .name("update-download".into())
            .spawn(move || {
                let _ = tx.send(installer.download(&done, &stop));
                wake.request_repaint();
            })?;
        Ok(transfer)
    }

    pub(super) fn percent(&self) -> u64 {
        (self.done.load(Relaxed) * 100 / self.size).min(99)
    }
    pub(super) fn cancel(&self) {
        self.stop.store(true, Relaxed);
    }
    pub(super) fn poll(&self) -> Option<Result<Package>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("Download stopped"))),
        }
    }
}

pub(crate) struct Package {
    installer: Installer,
    bytes: Vec<u8>,
}

impl Package {
    pub(super) fn launch(&self) -> Result<()> {
        ensure!(
            is_installed()? && self.installer.version > Version::parse(INSTALLED)?,
            "Use the installer for this copy"
        );
        // Leave this window open if another command-line job is active.
        // Setup probes both binaries again after this process exits.
        drop(
            fs::File::options()
                .write(true)
                .share_mode(1)
                .open(
                    local()?
                        .join("Programs")
                        .join("QuarkFold")
                        .join("quarkfold.exe"),
                )
                .context("Close other QuarkFold jobs and retry")?,
        );
        // Keep one installer in the per-user cache. The next successful
        // download replaces it. Never run a pre-existing cached executable.
        let dir = local()?.join("QuarkFold").join("Updates");
        fs::create_dir_all(&dir)?;
        let path = dir.join(NAME);
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        temp.write_all(&self.bytes)?;
        temp.as_file().sync_all()?;
        drop(temp.persist(&path)?);
        // Lock against writes and deletion through CreateProcess. Recheck
        // the bytes from the actual path after closing the write handle.
        let lock = fs::File::options().read(true).share_mode(1).open(&path)?;
        let bytes = read_exact_size(
            &lock,
            self.installer.size,
            &AtomicU64::new(0),
            &AtomicBool::new(false),
        )?;
        ensure!(
            sha256(&bytes) == self.installer.hash,
            "The saved installer changed"
        );
        Command::new(&path)
            .current_dir(&dir)
            .arg("/S")
            .arg(format!("/QFUPDATE={}", std::process::id()))
            .spawn()
            .context("Could not start the verified installer")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn checks_assets_before_offering_install() {
        let version = Version::new(1, 2, 3);
        let sig = format!("{NAME}.sig");
        let good = json!({"tag_name":"v1.2.3","assets":[
            {"name":NAME,"browser_download_url":url(&version,NAME),"state":"uploaded","size":5,"digest":format!("sha256:{}",sha256(b"hello"))},
            {"name":sig,"browser_download_url":url(&version,&sig),"state":"uploaded","size":64}
        ]});
        assert!(Installer::from_release(&good, &version).is_ok());
        for (index, field, value) in [
            (0, "size", json!(0)),
            (0, "size", json!(LIMIT + 1)),
            (1, "size", json!(63)),
            (0, "digest", json!("sha256:bad")),
            (0, "digest", json!(null)),
            (1, "name", json!("other.sig")),
            (0, "state", json!("open")),
            (
                0,
                "browser_download_url",
                json!("https://github.com/other/release"),
            ),
        ] {
            let mut bad = good.clone();
            bad["assets"][index as usize][field] = value;
            assert!(Installer::from_release(&bad, &version).is_err());
        }
        let mut duplicate = good.clone();
        duplicate["assets"]
            .as_array_mut()
            .unwrap()
            .push(good["assets"][0].clone());
        assert!(Installer::from_release(&duplicate, &version).is_err());
        assert!(Installer::from_release(&good, &Version::new(1, 2, 4)).is_err());
        assert!(verify(&version, &sha256(b"hello"), &[0; 64]).is_err());
    }

    #[test]
    fn accepts_only_https_github_release_redirects() {
        assert!(allowed_redirect(
            "https://release-assets.githubusercontent.com/a?b=c"
        ));
        for s in [
            "http://release-assets.githubusercontent.com/a",
            "https://release-assets.githubusercontent.com.example.com/a",
            "https://release-assets.githubusercontent.com@example.org/a",
            "/relative",
        ] {
            assert!(!allowed_redirect(s));
        }
    }

    #[test]
    fn enforces_transfer_size_and_cancellation() {
        let done = AtomicU64::new(0);
        let stop = AtomicBool::new(false);
        let read = |n| read_exact_size(&b"abc"[..], n, &done, &stop);
        assert!(read(2).is_err());
        assert!(read(4).is_err());
        assert_eq!(read(3).unwrap(), b"abc");
        assert_eq!(done.load(Relaxed), 3);
        stop.store(true, Relaxed);
        assert!(read(3).is_err());
    }

    #[test]
    #[ignore = "requires the signed release installer and its adjacent .sig"]
    fn verify_local_release() -> Result<()> {
        let path = PathBuf::from(std::env::var("QF_TEST_INSTALLER")?);
        let bytes = fs::read(&path)?;
        let sig = fs::read(path.with_extension("exe.sig"))?;
        let version = Version::parse(INSTALLED)?;
        let hash = sha256(&bytes);
        verify(&version, &hash, &sig)?;
        assert!(verify(&version, &sha256(b"tampered"), &sig).is_err());
        assert!(verify(&Version::new(0, 0, 0), &hash, &sig).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "live Windows 0.6.0 compatibility check, never runs setup"]
    fn validate_previous_update() -> Result<()> {
        // The same download and signature protocol used by the first
        // click-to-install release. Keep this test valid after latest changes.
        let version = Version::new(0, 6, 0);
        let response = client(12)
            .get(format!(
                "https://api.github.com/repos/La2o/QuarkFold/releases/tags/v{version}"
            ))
            .call()?
            .body_mut()
            .with_config()
            .limit(512 * 1024)
            .read_to_string()?;
        let release = parse_release(&response)?;
        ensure!(release.version == version, "Unexpected baseline");
        let installer = release.installer.context("Missing signed installer")?;
        ensure!(
            installer.hash == "b63dadf6f4d11a063a9cf5f9ab054b9f4734b0fd4634f6d36782a6518f9135f7",
            "Published 0.6.0 installer changed"
        );
        let done = AtomicU64::new(0);
        let stop = AtomicBool::new(false);
        assert!(installer.clone().download(&done, &stop).is_err());
        assert_eq!(done.load(Relaxed), 0);
        let package = installer.fetch_verified(&done, &stop)?;
        assert_eq!(done.load(Relaxed), package.installer.size);
        Ok(())
    }

    #[test]
    #[ignore = "downloads the published installer without running it"]
    fn verify_published_download() -> Result<()> {
        let installer = check()?.installer.context("Missing signed release")?;
        ensure!(
            installer.version == Version::parse(INSTALLED)?,
            "Unexpected version"
        );
        let package = installer.fetch_verified(&AtomicU64::new(0), &AtomicBool::new(false))?;
        println!(
            "Verified {} bytes, SHA-256 {}",
            package.bytes.len(),
            package.installer.hash
        );
        Ok(())
    }
}
