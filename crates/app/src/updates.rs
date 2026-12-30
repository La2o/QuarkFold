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
                Err(err) => *self = Self::Failed(format!("{err:#}")),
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
                let version = release.version.to_string();
                // Long versions would crowd the status bar.
                let label = if format!("Update to v{version}").len() <= 22 {
                    super::locale::render(ui.ctx(), "Update to v{0}", &[&version])
                } else {
                    super::tr(ui.ctx(), "Update available").to_owned()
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
                        .on_hover_text(super::tr(ui.ctx(), tip))
                        .clicked()
                    {
                        *self = match windows::Transfer::start(installer.clone(), ui.ctx().clone())
                        {
                            Ok(job) => Self::Fetching(job),
                            Err(e) => Self::Failed(format!("{e:#}")),
                        };
                    }
                    return;
                }
                ui.hyperlink_to(text, DOWNLOAD).on_hover_text(super::tr(
                    ui.ctx(),
                    "Open GitHub releases for a manual update",
                ));
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Fetching(job) => {
                let percent = job.percent().to_string();
                let label = super::locale::render(ui.ctx(), "{0}% · Cancel update", &[&percent]);
                if ui.link(label).clicked() {
                    job.cancel();
                    *self = Self::Idle;
                } else if let Some(result) = job.poll() {
                    *self = match result {
                        Ok(p) => Self::Ready(p),
                        Err(e) => Self::Failed(format!("{e:#}")),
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
                    .link(super::tr(ui.ctx(), "Update queued · Cancel"))
                    .on_hover_text(super::tr(
                        ui.ctx(),
                        "Installs when all jobs and dialogs finish",
                    ))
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
                    .link(super::tr(ui.ctx(), "Update failed · Retry"))
                    .on_hover_text(super::messages::translate(ui.ctx(), reason))
                    .clicked()
                {
                    self.start(ui.ctx(), true);
                }
                return;
            }
            #[cfg(all(windows, target_arch = "x86_64"))]
            Self::Installing => {
                ui.label(super::tr(ui.ctx(), "Installing…"));
                return;
            }
            Self::Checking { manual: true, .. } => {
                ui.label(super::tr(ui.ctx(), "Checking…"));
                return;
            }
            Self::Current => "Up to date",
            Self::Retry => "Check failed · Retry",
            Self::Idle | Self::Checking { .. } => "Check for updates",
        };
        if ui.link(super::tr(ui.ctx(), label)).clicked() {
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
fn update_link_stays_visible_and_clickable_after_scale_changes() -> Result<()> {
    use super::view::{compact_input, visible_label};
    use egui::{Event, OutputCommand, PointerButton, pos2};
    let ctx = egui::Context::default();
    let temp = tempfile::tempdir()?;
    let mut app = super::App::with_args(&ctx, std::iter::once(temp.path().to_owned()));
    app.message = "Long archive name ".repeat(40);
    app.destination = Some(temp.path().to_owned());
    // No assets means a manual download link on every OS. Inspect the
    // outgoing command without dispatching it to a browser.
    app.updates = Updates::Available(parse_release(
        r#"{"draft":false,"prerelease":false,"tag_name":"v14.10.200"}"#,
    )?);
    assert!(app.can_update());
    for dark in [true, false] {
        app.dark = dark;
        super::theme::apply(&ctx, dark);
        for (scale, x) in [
            (1., 0.),
            (1.25, -1536.),
            (1.75, 1920.),
            (2., -1920.),
            (1.5, 2560.),
            (1., 0.),
        ] {
            let mut input = compact_input(scale);
            let rect = input.screen_rect.unwrap().translate(pos2(x, 40.).to_vec2());
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .inner_rect = Some(rect);
            let mut render = |events| {
                input.events = events;
                ctx.run(input.clone(), |ctx| app.panels(ctx))
            };
            let _ = render(vec![]);
            let output = render(vec![]);
            assert_eq!(output.pixels_per_point, scale);
            assert!(output.platform_output.commands.is_empty());
            let pos = visible_label(&output, "Update to v14.10.200");
            assert!(visible_label(&output, "Show files").x < pos.x);
            for pressed in [true, false] {
                let response = render(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                let opened = response
                    .platform_output
                    .commands
                    .iter()
                    .any(|c| matches!(c, OutputCommand::OpenUrl(url) if url.url == DOWNLOAD));
                assert_eq!(opened, !pressed);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "live GitHub API check"]
fn latest_public_release() -> Result<()> {
    println!("Latest stable QuarkFold release {}", check()?.version);
    Ok(())
}

#[test]
fn status_bar_texts_do_not_overlap_in_any_language() -> Result<()> {
    use super::view::compact_input;
    let ctx = egui::Context::default();
    super::locale::initialize(&ctx);
    let temp = tempfile::tempdir()?;
    std::fs::write(temp.path().join("a.txt"), b"a")?;
    let mut app = super::App::with_args(&ctx, std::iter::once(temp.path().to_owned()));
    app.message = "Long archive name ".repeat(40);
    app.destination = Some(temp.path().to_owned());
    let release = r#"{"draft":false,"prerelease":false,"tag_name":"v14.10.200"}"#;
    let states = [
        Updates::Available(parse_release(release)?),
        #[cfg(all(windows, target_arch = "x86_64"))]
        Updates::Failed("offline".into()),
    ];
    let mut overlaps = Vec::new();
    for state in states {
        app.updates = state;
        for code in ["en", "ar", "es", "fr", "de"] {
            super::locale::set_language(&ctx, code);
            for selected in [false, true] {
                app.selected.clear();
                if selected {
                    app.selected.insert(0);
                }
                let _ = ctx.run(compact_input(1.), |ctx| app.panels(ctx));
                let output = ctx.run(compact_input(1.), |ctx| app.panels(ctx));
                let texts = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        // What the clip hides, such as the sidebar list, is left out.
                        egui::Shape::Text(t) => Some((
                            t.galley.text().to_owned(),
                            t.galley
                                .rect
                                .translate(t.pos.to_vec2())
                                .intersect(shape.clip_rect),
                        )),
                        _ => None,
                    })
                    .filter(|(_, rect)| rect.is_positive() && rect.center().y > 431.)
                    .collect::<Vec<_>>();
                assert!(texts.len() > 3, "{code}: {texts:?}");
                for (n, (a, left)) in texts.iter().enumerate() {
                    for (b, right) in &texts[n + 1..] {
                        if left.shrink(0.5).intersects(*right) {
                            overlaps.push(format!(
                                "{code} {selected}: {a:.20} {left:?} / {b:.20} {right:?}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(overlaps.is_empty(), "{overlaps:#?}");
    Ok(())
}
