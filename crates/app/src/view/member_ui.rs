use super::*;

fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) -> FullOutput {
    ctx.run(
        RawInput {
            events,
            ..compact_input(1.)
        },
        |ctx| {
            app.panels(ctx);
            app.dialogs(ctx);
        },
    )
}

fn click(ctx: &Context, app: &mut App, pos: Pos2) {
    for pressed in [true, false] {
        frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

fn stable(ctx: &Context, app: &mut App) -> FullOutput {
    // The modal needs a sizing pass before its final position is known.
    for _ in 0..3 {
        frame(ctx, app, vec![]);
    }
    frame(ctx, app, vec![])
}

#[test]
fn double_click_local_file_at_minimum_size() -> anyhow::Result<()> {
    let pdf: &[u8] = b"%PDF-1.4\nexample\n";
    for (name, contents, switch_rows) in [
        ("report.pdf", pdf, false),
        ("report.pdf", pdf, true),
        ("setup.exe", b"MZ", false),
    ] {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join(name);
        fs::write(&path, contents)?;
        if switch_rows {
            fs::write(tmp.path().join("first.pdf"), pdf)?;
        }
        for (dark, arabic) in [(false, false), (true, false), (false, true), (true, true)] {
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
            locale::set_arabic(&ctx, arabic);
            app.dark = dark;
            theme::apply(&ctx, dark);
            let output = stable(&ctx, &mut app);
            if switch_rows {
                click(&ctx, &mut app, visible_label(&output, "first.pdf"));
                assert!(app.selected.contains(&0));
                assert!(app.running.is_none() && app.error.is_none());
            }
            let pos = visible_label(&output, name);
            click(&ctx, &mut app, pos);
            assert_eq!(app.selected.len(), 1);
            let selected = *app.selected.first().unwrap();
            assert_eq!(app.rows[selected].name, name);
            assert!(app.running.is_none() && app.error.is_none());
            assert!(app.member_prompt.is_none());

            click(&ctx, &mut app, pos);
            assert!(app.archive.is_none() && app.member_prompt.is_none());
            if name == "setup.exe" {
                assert!(app.error.is_some() && app.running.is_none());
                visible_label(&stable(&ctx, &mut app), tr(&ctx, "Close"));
                continue;
            }
            let running = app.running.as_ref().expect("open the local PDF");
            assert_eq!(running.archive.as_deref(), Some(path.as_path()));
            let Err(error) = running.rx.recv_timeout(Duration::from_secs(5))? else {
                panic!("test viewer unexpectedly succeeded");
            };
            assert!(
                error
                    .chain()
                    .any(|e| e.to_string() == "Viewer disabled during tests"),
                "{error:#}"
            );
        }
    }
    Ok(())
}

#[test]
fn double_click_archive_member_at_minimum_size() -> anyhow::Result<()> {
    // The listing is synthetic. No real archive or PDF is ever opened.
    let tmp = tempfile::tempdir()?;
    let archive = tmp.path().join("sample.qfold");
    for (dark, arabic) in [(false, false), (true, false), (false, true), (true, true)] {
        for (name, protected) in [
            ("report.pdf", false),
            ("report.pdf", true),
            ("setup.exe", false),
        ] {
            fs::write(&archive, b"")?;
            let ctx = Context::default();
            let mut app = App::with_args(&ctx, std::iter::once(tmp.path().to_owned()));
            locale::set_arabic(&ctx, arabic);
            app.dark = dark;
            theme::apply(&ctx, dark);
            app.reset();
            app.archive = Some(archive.clone());
            app.archive_stamp = App::archive_stamp(&archive);
            app.archive_indexed = true;
            app.archive_protected = protected;
            app.rows = vec![
                Entry {
                    name: "reports".into(),
                    dir: true,
                    size: 0,
                },
                Entry {
                    name: format!("reports/{name}"),
                    dir: false,
                    size: 512,
                },
            ];
            let pos = visible_label(&stable(&ctx, &mut app), name);
            click(&ctx, &mut app, pos);
            assert!(app.selected.contains(&1));
            assert!(app.running.is_none() && app.member_prompt.is_none());
            if !protected && name == "report.pdf" {
                // Force the worker's stale-archive check to fail before
                // preparing the viewer's private directory or extracting.
                fs::write(&archive, b"changed")?;
                assert_ne!(app.archive_stamp, App::archive_stamp(&archive));
            }
            click(&ctx, &mut app, pos);
            let output = stable(&ctx, &mut app);
            if name == "setup.exe" {
                assert!(app.error.is_some());
                assert!(app.running.is_none() && app.member_prompt.is_none());
                visible_label(&output, tr(&ctx, "Close"));
            } else if protected {
                assert!(app.running.is_none());
                let member = app.member_prompt.as_ref().expect("confirm protected file");
                assert_eq!(member.name, "reports/report.pdf");
                assert_eq!(member.size, 512);
                visible_label(&output, &member.name);
                visible_label(&output, tr(&ctx, "Open with the default app?"));
                visible_label(&output, tr(&ctx, "Open file"));
                click(&ctx, &mut app, visible_label(&output, tr(&ctx, "Cancel")));
                assert!(app.member_prompt.is_none() && app.running.is_none());
                assert!(app.password_prompt.is_none() && app.error.is_none());
                visible_label(&stable(&ctx, &mut app), name);
            } else {
                assert!(app.member_prompt.is_none());
                let running = app
                    .running
                    .take()
                    .expect("double-click starts opening this file");
                assert!(running.opening_member);
                assert_eq!(running.label, "Opening file…");
                assert_eq!(running.archive.as_ref(), Some(&archive));
                visible_label(&output, tr(&ctx, running.label));
                let result = running.rx.recv_timeout(Duration::from_secs(5))?;
                let Err(error) = result else {
                    panic!("changed archive accepted");
                };
                assert_eq!(error.to_string(), ARCHIVE_CHANGED);
            }
            assert_eq!(app.archive.as_ref(), Some(&archive));
        }
    }
    Ok(())
}
