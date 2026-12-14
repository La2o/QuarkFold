//! Check once at startup and on demand. Only the status bar changes.
use anyhow::{Context as _, Result, ensure};
use eframe::egui::{self, Ui};
use semver::Version;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

const INSTALLED: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/La2o/QuarkFold/releases/latest";
const DOWNLOAD: &str = "https://github.com/La2o/QuarkFold/releases/latest";

fn release_version(text: &str) -> Result<Version> {
    let release: serde_json::Value = serde_json::from_str(text)?;
    ensure!(
        release["draft"] == false && release["prerelease"] == false,
        "Expected a published release"
    );
    let tag = release["tag_name"]
        .as_str()
        .context("Missing release tag")?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    ensure!(version.pre.is_empty(), "Expected a stable version");
    Ok(version)
}

fn check() -> Result<Version> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .build();
    let text = ureq::Agent::new_with_config(config)
        .get(API)
        .header(
            "User-Agent",
            concat!("QuarkFold/", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .call()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()?;
    release_version(&text)
}

#[derive(Default)]
pub(super) enum Updates {
    #[default]
    Idle,
    Checking {
        rx: Receiver<Result<Version>>,
        manual: bool,
    },
    Current,
    Retry,
    Available(Version),
}

impl Updates {
    pub(super) fn start(&mut self, ctx: &egui::Context, manual: bool) {
        if matches!(self, Self::Checking { .. }) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        *self = Self::Checking { rx, manual };
        let worker = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let _ = tx.send(check());
                wake.request_repaint();
            });
        if worker.is_err() {
            *self = if manual { Self::Retry } else { Self::Idle };
        }
    }

    fn poll(&mut self) {
        let Self::Checking { rx, manual } = self else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("Update worker stopped")),
            Err(TryRecvError::Empty) => return,
        };
        let installed = Version::parse(INSTALLED).expect("Cargo uses semantic versions");
        *self = match result {
            Ok(v) if v.cmp_precedence(&installed).is_gt() => Self::Available(v),
            _ if !*manual => Self::Idle,
            Ok(_) => Self::Current,
            Err(_) => Self::Retry,
        };
    }

    pub(super) fn button(&mut self, ui: &mut Ui) {
        self.poll();
        let label = match self {
            Self::Available(version) => {
                let label = format!("Update to v{version}");
                let label = if label.len() <= 22 {
                    &label
                } else {
                    "Update available"
                };
                let color = super::Palette::new(ui.visuals().dark_mode).green;
                ui.hyperlink_to(egui::RichText::new(label).strong().color(color), DOWNLOAD);
                return;
            }
            Self::Checking { manual: true, .. } => {
                ui.label("Checking…");
                return;
            }
            Self::Current => "Up to date",
            Self::Retry => "Check failed · Retry",
            Self::Idle | Self::Checking { .. } => "Check for updates",
        };
        if ui.link(label).clicked() {
            if let Self::Checking { manual, .. } = self {
                // A user click during startup reuses the request already in flight.
                *manual = true;
            } else {
                self.start(ui.ctx(), true);
            }
        }
    }
}

#[test]
fn startup_is_silent_unless_a_newer_version_exists() {
    fn finish(result: Result<Version>, manual: bool) -> Updates {
        let (tx, rx) = mpsc::channel();
        let mut status = Updates::Checking { rx, manual };
        status.poll();
        assert!(matches!(status, Updates::Checking { .. }));
        tx.send(result).unwrap();
        status.poll();
        status
    }
    let installed = Version::parse(INSTALLED).unwrap();
    let next = Version::new(installed.major, installed.minor, installed.patch + 1);
    for manual in [true, false] {
        assert!(matches!(finish(Ok(next.clone()), manual), Updates::Available(v) if v == next));
    }
    assert!(matches!(
        finish(Ok(installed.clone()), false),
        Updates::Idle
    ));
    assert!(matches!(
        finish(Ok(Version::new(0, 0, 0)), false),
        Updates::Idle
    ));
    assert!(matches!(
        finish(Err(anyhow::anyhow!("offline")), false),
        Updates::Idle
    ));
    assert!(matches!(finish(Ok(installed), true), Updates::Current));
    assert!(matches!(
        finish(Err(anyhow::anyhow!("offline")), true),
        Updates::Retry
    ));
}

#[test]
fn accepts_only_published_semantic_versions() {
    let parsed =
        release_version(r#"{"draft":false,"prerelease":false,"tag_name":"v0.10.1"}"#).unwrap();
    assert!(parsed > Version::parse("0.9.9").unwrap());
    for json in [
        r#"{"draft":true,"prerelease":false,"tag_name":"v1.2.3"}"#,
        r#"{"draft":false,"prerelease":true,"tag_name":"v1.2.3"}"#,
        r#"{"draft":false,"prerelease":false,"tag_name":"v1.2.3-rc.1"}"#,
        r#"{"draft":false,"prerelease":false,"tag_name":"not-a-version"}"#,
        r#"{"message":"rate limited"}"#,
    ] {
        assert!(release_version(json).is_err());
    }
}

#[test]
#[ignore = "live GitHub API check"]
fn latest_public_release() -> Result<()> {
    println!("Latest stable QuarkFold release {}", check()?);
    Ok(())
}
