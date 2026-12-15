//! The startup check is quiet. Downloading and installing requires a click.
use anyhow::{Context as _, Result, ensure};
use eframe::egui::{self, Ui};
use semver::Version;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

#[cfg(all(windows, target_arch = "x86_64"))]
mod windows;

const INSTALLED: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/La2o/QuarkFold/releases/latest";
const DOWNLOAD: &str = "https://github.com/La2o/QuarkFold/releases/latest";

pub(super) struct Release {
    version: Version,
    #[cfg(all(windows, target_arch = "x86_64"))]
    installer: Option<windows::Installer>,
}

fn parse_release(text: &str) -> Result<Release> {
    let release: serde_json::Value = serde_json::from_str(text)?;
    ensure!(
        release["draft"] == false && release["prerelease"] == false,
        "Expected a published release"
    );
    let tag = release["tag_name"]
        .as_str()
        .context("Missing release tag")?;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "Expected a stable version"
    );
    Ok(Release {
        #[cfg(all(windows, target_arch = "x86_64"))]
        installer: windows::Installer::from_release(&release, &version).ok(),
        version,
    })
}

fn client(seconds: u64) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent(concat!("QuarkFold/", env!("CARGO_PKG_VERSION")))
        .build();
    ureq::Agent::new_with_config(config)
}

fn check() -> Result<Release> {
    let mut response = client(12)
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    ensure!(
        response.status().as_u16() == 200,
        "Release information unavailable"
    );
    let text = response
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_string()?;
    parse_release(&text)
}

#[derive(Default)]
pub(super) enum Updates {
    #[default]
    Idle,
    Checking {
        rx: Receiver<Result<Release>>,
        manual: bool,
    },
    Current,
    Retry,
    Available(Release),
    #[cfg(all(windows, target_arch = "x86_64"))]
    Fetching(windows::Transfer),
    #[cfg(all(windows, target_arch = "x86_64"))]
    Ready(windows::Package),
    #[cfg(all(windows, target_arch = "x86_64"))]
    Failed(String),
    #[cfg(all(windows, target_arch = "x86_64"))]
    Installing,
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
            Ok(v) if v.version.cmp_precedence(&installed).is_gt() => Self::Available(v),
            _ if !*manual => Self::Idle,
            Ok(_) => Self::Current,
            Err(_) => Self::Retry,
        };
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(super) fn install_when_ready(&mut self, ctx: &egui::Context) -> bool {
        if let Self::Ready(package) = self {
            match package.launch() {
                Ok(()) => *self = Self::Installing,
                Err(err) => *self = Self::Failed(err.to_string()),
            }
        }
        if matches!(self, Self::Installing) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return true;
        }
        false
    }

    pub(super) fn button(&mut self, ui: &mut Ui, _idle: bool) {
        self.poll();
        let label = match self {
            Self::Available(release) => {
                let label = format!("Update to v{}", release.version);
                let label = if label.len() <= 22 {
                    &label
                } else {
                    "Update available"
                };
                let color = super::Palette::new(ui.visuals().dark_mode).green;
                let text = egui::RichText::new(label).strong().color(color);
                #[cfg(all(windows, target_arch = "x86_64"))]
                if let Some(installer) = &release.installer
                    && windows::installed()
                {
                    let tip = if _idle {
                        "Download, verify, install and reopen QuarkFold"
                    } else {
                        "Finish active jobs and close dialogs before updating"
                    };
                    if ui
                        .add_enabled(_idle, egui::Link::new(text))
                        .on_hover_text(tip)
                        .clicked()
                    {
                        *self = match windows::Transfer::start(installer.clone(), ui.ctx().clone())
                        {
                            Ok(job) => Self::Fetching(job),
                            Err(e) => Self::Failed(e.to_string()),
                        };
                    }
                    return;
                }
                ui.hyperlink_to(text, DOWNLOAD)
                    .on_hover_text("Open GitHub releases for a manual update");
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Fetching(job) => {
                if ui
                    .link(format!("{}% · Cancel update", job.percent()))
                    .clicked()
                {
                    job.cancel();
                    *self = Self::Idle;
                } else if let Some(result) = job.poll() {
                    *self = match result {
                        Ok(p) => Self::Ready(p),
                        Err(e) => Self::Failed(e.to_string()),
                    };
                    ui.ctx().request_repaint();
                } else {
                    ui.ctx().request_repaint_after(Duration::from_millis(150));
                }
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Ready(_) => {
                if ui
                    .link("Update queued · Cancel")
                    .on_hover_text("Installs when all jobs and dialogs finish")
                    .clicked()
                {
                    *self = Self::Idle;
                }
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Failed(reason) => {
                ui.hyperlink_to("GitHub", DOWNLOAD);
                if ui
                    .link("Update failed · Retry")
                    .on_hover_text(reason.as_str())
                    .clicked()
                {
                    self.start(ui.ctx(), true);
                }
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Installing => {
                ui.label("Installing…");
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
        tx.send(result.map(|version| Release {
            version,
            #[cfg(all(windows, target_arch = "x86_64"))]
            installer: None,
        }))
        .unwrap();
        status.poll();
        status
    }
    let installed = Version::parse(INSTALLED).unwrap();
    let next = Version::new(installed.major, installed.minor, installed.patch + 1);
    for manual in [true, false] {
        assert!(
            matches!(finish(Ok(next.clone()), manual), Updates::Available(v) if v.version == next)
        );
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
        parse_release(r#"{"draft":false,"prerelease":false,"tag_name":"v0.10.1"}"#).unwrap();
    assert!(parsed.version > Version::parse("0.9.9").unwrap());
    for json in [
        r#"{"draft":true,"prerelease":false,"tag_name":"v1.2.3"}"#,
        r#"{"draft":false,"prerelease":true,"tag_name":"v1.2.3"}"#,
        r#"{"draft":false,"prerelease":false,"tag_name":"v1.2.3-rc.1"}"#,
        r#"{"draft":false,"prerelease":false,"tag_name":"not-a-version"}"#,
        r#"{"message":"rate limited"}"#,
    ] {
        assert!(parse_release(json).is_err());
    }
}

#[test]
#[ignore = "live GitHub API check"]
fn latest_public_release() -> Result<()> {
    println!("Latest stable QuarkFold release {}", check()?.version);
    Ok(())
}
