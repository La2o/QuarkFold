use super::*;

/// Whether an extraction can leave out the links of this format.
pub(super) fn skippable(format: Format) -> bool {
    matches!(format, Format::Zip | Format::Seven | Format::Rar) || format.supports_links()
}

impl App {
    pub(super) fn link_options(
        &mut self,
        ui: &mut Ui,
        format: Option<Format>,
        extracting: bool,
        c: Palette,
    ) {
        let preserve = format.is_some_and(Format::supports_links);
        if !preserve && self.links == LinkPolicy::Preserve {
            self.links = LinkPolicy::Reject;
        }
        ui.add_space(5.);
        rtl::row(ui, |ui| {
            ui.strong(tr(ui.ctx(), "Links"));
            ui.selectable_value(
                &mut self.links,
                LinkPolicy::Reject,
                tr(ui.ctx(), "Stop and show path"),
            );
            ui.selectable_value(
                &mut self.links,
                LinkPolicy::Skip,
                tr(ui.ctx(), "Skip and report"),
            );
            ui.add_enabled_ui(preserve, |ui| {
                ui.selectable_value(
                    &mut self.links,
                    LinkPolicy::Preserve,
                    tr(ui.ctx(), "Preserve"),
                );
            })
            .response
            .on_disabled_hover_text(tr(
                ui.ctx(),
                "Choose a TAR format to preserve supported links.",
            ));
        });
        let help = match self.links {
            LinkPolicy::Preserve if extracting => {
                "Only restore trusted links to regular files inside this archive."
            }
            LinkPolicy::Preserve => {
                "TAR can store relative links to included files. Junctions are unsupported."
            }
            LinkPolicy::Skip => {
                "Linked items will be omitted. Review the report when the job finishes."
            }
            LinkPolicy::Reject if extracting => "Extraction stops if the archive contains a link.",
            LinkPolicy::Reject => {
                "If a file points to another location, stop and show where the link is."
            }
        };
        ui.label(RichText::new(tr(ui.ctx(), help)).size(13.).color(
            if self.links == LinkPolicy::Reject {
                c.muted
            } else {
                c.amber
            },
        ));
    }

    pub(super) fn skipped_dialog(&mut self, ctx: &Context, c: Palette) {
        let response = dialog(ctx, "skipped-links", c).show(ctx, |ui| {
            ui.set_width(465.);
            dialog_title(ui, Icon::Box, "Skipped links", c);
            ui.label(locale::render(
                ctx,
                "{0} linked items were omitted from this job.",
                &[&self.skipped.len().to_string()],
            ));
            ui.add_space(6.);
            ScrollArea::vertical().max_height(210.).show_rows(
                ui,
                ui.text_style_height(&TextStyle::Body),
                self.skipped.len(),
                |ui, range| {
                    for path in &self.skipped[range] {
                        ui.add(Label::new(path.display().to_string()).truncate())
                            .on_hover_text(path.display().to_string());
                    }
                },
            );
            action_row(ui, |ui| {
                if primary(ui, "Close") {
                    self.skipped.clear();
                }
                if ui.button(tr(ui.ctx(), "Copy list")).clicked() {
                    ctx.copy_text(
                        self.skipped
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                }
            });
        });
        if response.should_close() {
            self.skipped.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_settings_apply_to_the_requested_operation_only() {
        let ctx = Context::default();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut app = App::with_args(&ctx, std::iter::once(path.clone()));
        let add = Task::Create(vec![path.clone()], "out.tar".into());
        let preview = Task::Preview(vec![path.clone()], Format::Tar);
        let extract = Task::Extract("out.tar".into(), "restored".into());
        assert_eq!(app.job_for(&add).options.links, LinkPolicy::Reject);
        app.links = LinkPolicy::Preserve;
        for task in [&add, &preview, &extract] {
            assert_eq!(app.job_for(task).options.links, LinkPolicy::Preserve);
        }
        assert_eq!(
            app.job_for(&Task::Bench(vec![path.clone()])).options.links,
            LinkPolicy::Reject
        );
        let _ = ctx.run(compact_input(1.), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                app.link_options(ui, Some(Format::Qf), false, Palette::new(false))
            });
        });
        assert_eq!(app.links, LinkPolicy::Reject);
        app.links = LinkPolicy::Skip;
        assert_eq!(
            app.job_for(&Task::Bench(vec![path])).options.links,
            LinkPolicy::Skip
        );
        assert_eq!(
            app.job_for(&Task::Test("out.tar".into())).options.links,
            LinkPolicy::Reject
        );
    }

    #[test]
    fn extraction_policy_and_omissions_fit_in_both_themes() {
        for dark in [true, false] {
            let ctx = Context::default();
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let mut app = App::with_args(&ctx, std::iter::once(root.clone()));
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.extract_prompt = Some(root.join("sample.tar.zst"));
            let render = |app: &mut App| {
                let _ = ctx.run(compact_input(1.5), |ctx| app.dialogs(ctx));
                let _ = ctx.run(compact_input(1.5), |ctx| app.dialogs(ctx));
                ctx.run(compact_input(1.5), |ctx| app.dialogs(ctx))
            };
            let result = render(&mut app);
            for label in [
                "Stop and show path",
                "Skip and report",
                "Preserve",
                "Choose destination…",
            ] {
                visible_label(&result, label);
            }
            app.extract_prompt = None;
            app.skipped = (0..200).map(|i| root.join(format!("link-{i}"))).collect();
            assert!(!app.browser_ready());
            let result = render(&mut app);
            for label in ["Skipped links", "Copy list", "Close"] {
                visible_label(&result, label);
            }
        }
    }
}
