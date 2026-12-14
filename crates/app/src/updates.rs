//! Manual, read-only GitHub release check. No startup traffic or unattended installs.
use anyhow::{Context as _, Result, ensure};
use eframe::egui::{self, Align2, Ui};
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
pub(super) struct Updates {
    open: bool,
    pending: Option<Receiver<Result<Version>>>,
    result: Option<Result<Version>>,
}

impl Updates {
    fn start(&mut self, ctx: &egui::Context) {
        self.open = true;
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        self.pending = Some(rx);
        self.result = None;
        std::thread::spawn(move || {
            let _ = tx.send(check());
            wake.request_repaint();
        });
    }

    pub(super) fn button(&mut self, ui: &mut Ui) {
        if ui
            .link("Check for updates")
            .on_hover_text("Check GitHub for the latest QuarkFold release")
            .clicked()
        {
            self.start(ui.ctx());
        }
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Disconnected) => {
                    Some(Err(anyhow::anyhow!("Update worker stopped")))
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.result = Some(result);
                self.pending = None;
            }
        }
        if !self.open {
            return;
        }
        let mut retry = false;
        egui::Window::new("QuarkFold updates")
            .open(&mut self.open)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                ui.set_width(354.);
                ui.label(format!("Installed version   {INSTALLED}"));
                ui.add_space(10.);
                match &self.result {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Checking GitHub for releases…");
                        });
                    }
                    Some(Ok(latest)) => {
                        let installed =
                            Version::parse(INSTALLED).expect("Cargo uses semantic versions");
                        let message = match latest.cmp_precedence(&installed) {
                            std::cmp::Ordering::Greater => {
                                format!("QuarkFold {latest} is available")
                            }
                            std::cmp::Ordering::Equal => "You’re up to date".to_owned(),
                            std::cmp::Ordering::Less => {
                                format!("You’re ahead of the latest release ({latest})")
                            }
                        };
                        ui.strong(message);
                        ui.small("Downloads and installation are manual.");
                    }
                    Some(Err(_)) => {
                        ui.strong("Couldn’t check for updates");
                        ui.label("Check your connection or try again later.");
                        retry = ui.button("Retry").clicked();
                    }
                }
                ui.add_space(8.);
                ui.hyperlink_to("Open latest release on GitHub", DOWNLOAD);
            });
        if retry {
            self.start(ui.ctx());
        }
    }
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
