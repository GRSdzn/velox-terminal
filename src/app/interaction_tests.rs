//! Exercise startup and the first frame of an interaction before the UI settles.
use super::*;
use egui::{FullOutput, Modifiers, PointerButton, Pos2, RawInput, Shape, Vec2, ViewportId};

#[cfg(windows)]
mod browser_tabs;
#[cfg(windows)]
mod tab_strip;

struct UiTest {
    ctx: Context,
    app: Velox,
    size: Vec2,
    scale: f32,
    maximized: bool,
    fullscreen: bool,
}

impl UiTest {
    fn new() -> Self {
        Self {
            ctx: test_context(),
            app: Velox::empty(Settings::parse("profile=CMD\nmotion=false")),
            size: vec2(1120., 680.),
            scale: 1.,
            maximized: false,
            fullscreen: false,
        }
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.modified(events, Modifiers::NONE)
    }

    fn modified(&mut self, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        let mut input = RawInput {
            modifiers,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            ..Default::default()
        };
        let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(self.scale);
        viewport.maximized = Some(self.maximized);
        viewport.fullscreen = Some(self.fullscreen);
        self.ctx.run(input, |ctx| self.app.render(ctx))
    }

    fn button(&mut self, pos: Pos2, pressed: bool) -> FullOutput {
        let button = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos), button])
    }

    fn click(&mut self, pos: Pos2) -> FullOutput {
        self.button(pos, true);
        self.button(pos, false)
    }
}

fn link_terminal() -> UiTest {
    let mut ui = UiTest::new();
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d", "/c", "exit"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    for _ in 0..100 {
        if ui.app.tabs[0]
            .pane()
            .session
            .status
            .lock()
            .unwrap()
            .is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    ui.frame(vec![]);
    ui
}

#[test]
fn ctrl_shift_arrows_extend_from_the_original_caret() {
    let mut ui = link_terminal();
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    let select = |ui: &mut UiTest, key| {
        let mods = ctrl | Modifiers::SHIFT;
        ui.modified(
            vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: mods,
            }],
            mods,
        );
    };
    let echo = |ui: &mut UiTest, text: &str| {
        ui.app.tabs[0]
            .pane()
            .session
            .parser
            .lock()
            .unwrap()
            .process(text.as_bytes());
    };
    // Replay the cursor echoes of a console line editor without writing
    // anything to a live command prompt or the system clipboard.
    echo(&mut ui, "\x1b[2J\x1b[HD:\\>one два three");
    select(&mut ui, Key::ArrowLeft);
    echo(&mut ui, "\x1b[5D");
    select(&mut ui, Key::ArrowLeft);
    echo(&mut ui, "\x1b[4D");
    let copy = ui.modified(vec![Event::Copy], ctrl);
    assert!(copy
        .platform_output
        .commands
        .iter()
        .any(|e| matches!(e,egui::OutputCommand::CopyText(t) if t=="два three")));
    select(&mut ui, Key::ArrowRight);
    echo(&mut ui, "\x1b[4C");
    let copy = ui.modified(vec![Event::Copy], ctrl);
    assert!(copy
        .platform_output
        .commands
        .iter()
        .any(|e| matches!(e,egui::OutputCommand::CopyText(t) if t=="два ")));
}

#[test]
fn ctrl_tooltip_tracks_the_hovered_segment_on_the_first_frame() {
    let mut ui = link_terminal();
    let v = ui.app.launch_viewport(&ui.ctx);
    let layout = v.layout(Layout::Stack, 1, 0, 0.5, false);
    let (origin, (_, cols)) =
        crate::view::grid_bounds(layout.area(0), v.step, ui.app.settings.padding);
    let web = "https://example.org/docs";
    let file = "D:/projects/demo/docs/QA.ru.md";
    // The URL starts 12 cells from the right edge, then wraps to the left.
    let content = format!(
        "\x1b[2J\x1b[H<{web}>\x1b[10;{}HОтчёт ({file})\x1b[16;{}H{web}",
        cols / 2,
        cols - 11
    );
    ui.app.tabs[0]
        .pane()
        .session
        .parser
        .lock()
        .unwrap()
        .process(content.as_bytes());
    let at = |row: u16, col: u16| {
        origin + vec2((col as f32 + 0.5) * v.step.x, (row as f32 + 0.5) * v.step.y)
    };
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    let mut hover = |point, target| {
        let frame = ui.modified(vec![Event::PointerMoved(point)], ctrl);
        text_at(&frame, target).expect("missing link tooltip")
    };
    let top = hover(at(0, 2), web);
    assert!(top.y > origin.y + v.step.y && top.y < origin.y + v.step.y + 32.);
    let middle = hover(at(9, cols / 2), file);
    assert!(middle.x > 200. && middle.x < at(9, cols / 2).x);
    assert!(middle.y < at(9, 0).y && middle.y > at(9, 0).y - 120.);
    assert_eq!(middle, hover(at(9, cols / 2 + 3), file));
    let right = hover(at(15, cols - 2), web);
    let left = hover(at(16, 1), web);
    assert!(right.x > at(15, cols / 2).x && left.x < origin.x + 32.);
    assert!(right.y < at(15, 0).y && (left.y - right.y - v.step.y).abs() <= 1.);
    assert!(text_at(&ui.frame(vec![]), web).is_none());
}

#[test]
fn ctrl_hover_and_click_route_links_without_sending_input() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Мой отчёт.md");
    fs::write(&path, "один\nдва\nтри").unwrap();
    let file = path.display().to_string().replace('\\', "/");
    let mut ui = link_terminal();
    let v = ui.app.launch_viewport(&ui.ctx);
    let layout = v.layout(Layout::Stack, 1, 0, 0.5, false);
    let (origin, _) = crate::view::grid_bounds(layout.area(0), v.step, ui.app.settings.padding);
    let at = |row: f32| origin + vec2(2.5 * v.step.x, (row + 0.5) * v.step.y);
    let content = format!(
        "\x1b[2J\x1b[HСайт (https://example.org/a?x=1#about)\r\nПодробный отчёт ({file}:2:2)"
    );
    ui.app.tabs[0]
        .pane()
        .session
        .parser
        .lock()
        .unwrap()
        .process(content.as_bytes());
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    let click = |ui: &mut UiTest, pos, button| {
        let event = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: ctrl,
        };
        ui.modified(vec![Event::PointerMoved(pos), event(true)], ctrl);
        ui.modified(vec![Event::PointerMoved(pos), event(false)], ctrl)
    };
    let hover = ui.modified(vec![Event::PointerMoved(at(1.))], ctrl);
    assert_eq!(
        hover.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    let plain = ui.frame(vec![Event::PointerMoved(at(1.))]);
    assert_ne!(
        plain.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    ui.click(at(1.));
    assert!(ui.app.studio.active.is_none());
    let copy = click(&mut ui, at(1.), PointerButton::Secondary);
    let address = format!("{file}:2:2");
    let pos = text_at(&hover, &address).unwrap();
    assert_eq!(text_at(&copy, &address), Some(pos));
    let copied = crate::i18n::tr("Copied");
    let shortcuts = crate::i18n::tr("Ctrl+right-click to copy");
    let has_shortcuts = |output: &FullOutput| {
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(shortcuts)))
    };
    assert!(has_shortcuts(&hover));
    assert!(!has_shortcuts(&copy));
    assert!(text_at(&copy, copied).unwrap().y > pos.y);
    let mark = ui.frame(vec![]);
    assert_eq!(text_at(&mark, &address), Some(pos));
    let end = mark
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == copied => {
                Some(t.galley.rows.last()?.rect.translate(t.pos.to_vec2()))
            }
            _ => None,
        })
        .unwrap();
    assert!(mark.shapes.iter().any(|s| matches!(&s.shape, Shape::Path(p)
        if p.points.len() == 3 && p.points[0].x > end.right()
        && p.points[2].x < end.right() + 21. && end.y_range().contains(p.points[0].y))));
    for _ in 0..65 {
        ui.frame(vec![]);
    }
    assert!(text_at(&ui.frame(vec![]), &address).is_none());
    let restored = ui.modified(vec![Event::PointerMoved(at(1.))], ctrl);
    assert!(has_shortcuts(&restored));
    assert!(text_at(&restored, copied).is_none());
    assert!(text_at(&restored, &address).is_some());
    assert!(copy
        .platform_output
        .commands
        .iter()
        .any(|e| matches!(e,egui::OutputCommand::CopyText(t) if t==&format!("{file}:2:2"))));
    assert!(ui.app.studio.active.is_none());
    let browser_copy = click(&mut ui, at(0.), PointerButton::Secondary);
    assert!(text_at(&browser_copy, copied).is_some());
    assert!(!has_shortcuts(&browser_copy));
    let web = click(&mut ui, at(0.), PointerButton::Primary);
    assert!(web.platform_output.commands.iter().any(|e|matches!(e,egui::OutputCommand::OpenUrl(target) if target.url=="https://example.org/a?x=1#about")));
    click(&mut ui, at(1.), PointerButton::Primary);
    assert_eq!(ui.app.studio.active, Some(Action::Files));
    let frame = ui.frame(vec![]);
    assert_eq!(ui.app.studio.image_target(&ui.ctx), Some(path.as_path()));
    assert!(text_at(&frame, "2:2").is_some());
    assert!(!ui.app.studio.dirty());
}

#[test]
fn timeline_roundtrip_previews_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("project");
    fs::create_dir(&project).unwrap();
    let file = project.join("review.txt");
    fs::write(&file, "first\nbefore\n").unwrap();
    let mut ui = UiTest::new();
    ui.app.settings.history_dir = tmp.path().display().to_string();
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    let session = &mut ui.app.active().unwrap().session;
    session.profile.name = "Test shell";
    session.directory = Some(project);
    ui.app.perform(&ui.ctx, Action::Timeline, None);
    let click = |ui: &mut UiTest, title: &'static str| {
        let label = crate::i18n::tr(title);
        for _ in 0..100 {
            if let Some(pos) = text_at(&ui.frame(vec![]), label) {
                ui.click(pos + vec2(4., 4.));
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
        panic!("missing {title}");
    };
    click(&mut ui, "Checkpoint name");
    ui.frame(vec![Event::Text("sample".into())]);
    click(&mut ui, "Create");
    for _ in 0..100 {
        if text_at(&ui.frame(vec![]), crate::i18n::tr("Checkpoint name")).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    fs::write(&file, "first\nafter\n").unwrap();
    click(&mut ui, "sample");
    click(&mut ui, "Restore in editor");
    ui.frame(vec![]);
    assert!(ui.app.studio.dirty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "first\nafter\n");
    ui.frame(vec![Event::Key {
        key: Key::S,
        physical_key: Some(Key::S),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::COMMAND,
    }]);
    assert_eq!(fs::read_to_string(&file).unwrap(), "first\nbefore\n");
}

#[test]
fn keyboard_labels_and_problem_navigation_preserve_editor_contents() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("main.rs");
    fs::write(&path, "first\nsecond\nthird\n").unwrap();
    let mut ui = UiTest::new();
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d", "/c", "exit"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    for _ in 0..100 {
        if ui.app.tabs[0]
            .pane()
            .session
            .status
            .lock()
            .unwrap()
            .is_some()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    ui.frame(vec![]);
    let session = &mut ui.app.active().unwrap().session;
    session.directory = Some(tmp.path().to_owned());
    session
        .parser
        .lock()
        .unwrap()
        .process(b"\x1b[2J\x1b[Hmain.rs:2:3");
    let key = |key| Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    ui.app.perform(&ui.ctx, Action::Targets, None);
    assert!(ui.app.active().unwrap().targets.is_some());
    ui.frame(vec![key(Key::A), Event::Text("a".into())]);
    let frame = ui.frame(vec![]);
    assert_eq!(ui.app.studio.image_target(&ui.ctx), Some(path.as_path()));
    assert!(text_at(&frame, "2:3").is_some());
    assert!(!ui.app.studio.dirty());
    ui.app.active().unwrap().session.problems.batch =
        crate::diagnostics::parse("main.rs:3:2: error: type", Some(tmp.path()), false);
    ui.app.perform(&ui.ctx, Action::Problems, None);
    ui.frame(vec![key(Key::F8)]);
    let frame = ui.frame(vec![]);
    assert!(text_at(&frame, "3:2").is_some());
    assert!(!ui.app.studio.dirty());
}

#[test]
fn picture_queue_keeps_copies_and_discards_only_unused_files() {
    let mut ui = UiTest::new();
    let dir = tempfile::tempdir().unwrap();
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    ui.frame(vec![]);
    let add = |ui: &mut UiTest| {
        let img = arboard::ImageData {
            width: 3,
            height: 2,
            bytes: vec![255; 24].into(),
        };
        let pic = crate::images::Picture::prepare(&ui.ctx, &dir.path().join("terminal.exe"), &img)
            .unwrap();
        let path = pic.file.to_path_buf();
        let pane = ui.app.active().unwrap();
        assert!(pane.attachments.add(pic, &pane.session).unwrap().is_none());
        path
    };
    let copied = add(&mut ui);
    let unused = add(&mut ui);
    ui.frame(vec![]);
    let output = ui.frame(vec![]);
    let at = text_at(&output, "[Image #1]").unwrap() + vec2(4., 4.);
    assert!(text_at(&output, "[Image #2]").is_some());
    let click = ui.click(at);
    assert!(click.platform_output.commands.iter().any(
        |cmd| matches!(cmd,egui::OutputCommand::CopyText(text) if text==copied.to_str().unwrap())
    ));
    ui.frame(vec![Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(copied.exists());
    assert!(!unused.exists());
    assert!(!ui.app.active().unwrap().attachments.pending());
    let third = add(&mut ui);
    ui.app.insert_pictures();
    assert!(third.is_file());
    assert!(!ui.app.active().unwrap().attachments.pending());
}

#[test]
#[cfg(windows)]
fn an_input_line_near_the_bottom_survives_the_first_paint() {
    let mut ui = UiTest::new();
    ui.scale = 1.5;
    install_fonts(&ui.ctx, None);
    ui.frame(vec![]);
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.app.spaces.defer_start(false);
    ui.app.poll_workspace(&ui.ctx);
    let initial = ui.app.tabs[0].pane().session.size;
    ui.frame(vec![]);
    let painted = ui.app.tabs[0].pane().session.size;

    // A console app positions the prompt relative to its startup height, then
    // clears the next row. If both addresses clamp to the last row, "п" is lost.
    let mut parser = crate::session::new_parser(painted.0, painted.1, 0);
    let row = initial.0 - 3;
    let output = format!(
        "\x1b[{row};1H› п\x1b[K\x1b[{};2H\x1b[K\x1b[{row};4Hривет",
        row + 1
    );
    parser.process(output.as_bytes());
    assert!(parser.screen().contents().contains("› привет"));
    assert_eq!(initial, painted);
    assert_eq!(ui.app.tabs.len(), 1);
}

#[test]
#[cfg(windows)]
fn new_shells_and_splits_start_at_the_visible_grid_size() {
    for (width, height, scale, style, stacked) in [
        (1120., 680., 1.5, 0, false),
        (816., 512., 1.25, 2, true),
        (704., 484., 1., 1, false),
    ] {
        let mut ui = UiTest::new();
        ui.size = vec2(width, height);
        ui.scale = scale;
        ui.app.settings.tab_style = style;
        ui.app.settings.font = 21.;
        ui.app.settings.padding = 13;
        ui.app.settings.spacing = 3;
        let profile = ui.app.default_profile();
        ui.app.profiles[profile].args = &["/d"];
        ui.frame(vec![]);
        ui.app.open(&ui.ctx, profile, None);
        let single = ui.app.tabs[0].pane().session.size;
        ui.frame(vec![]);
        assert_eq!(single, ui.app.tabs[0].pane().session.size);
        ui.app.split(&ui.ctx, stacked);
        let split = ui.app.tabs[0].pane().session.size;
        ui.frame(vec![]);
        assert_eq!(split, ui.app.tabs[0].pane().session.size);
        assert!(if stacked {
            split.0 < single.0
        } else {
            split.1 < single.1
        });
    }
}

fn text_at(output: &FullOutput, label: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.text() == label => Some(t.pos),
        _ => None,
    })
}

#[test]
fn studio_tree_keyboard_selection_word_deletion_and_file_switch() {
    let mut ui = UiTest::new();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("first.rs");
    fs::write(&path, "привет мир сегодня").unwrap();
    fs::write(tmp.path().join("second.rs"), "second").unwrap();
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    ui.app.tabs[0].panes[0].session.profile.name = "Test shell";
    ui.app.tabs[0].panes[0].session.directory = Some(tmp.path().to_owned());
    ui.app.perform(&ui.ctx, Action::Files, None);
    let wait = |ui: &mut UiTest, text: &str| {
        for _ in 0..100 {
            if text_at(&ui.frame(vec![]), text).is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        let items: Vec<_> = ui
            .frame(vec![])
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let Shape::Text(t) = s.shape {
                    Some(t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect();
        panic!("missing {text} in {items:?}");
    };
    let press = |ui: &mut UiTest, key, modifiers| {
        let event = |pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        };
        ui.frame(vec![event(true), event(false)]);
    };
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    wait(&mut ui, "first.rs");
    press(&mut ui, Key::Enter, Modifiers::NONE);
    wait(&mut ui, "привет мир сегодня");
    press(&mut ui, Key::End, ctrl);
    press(&mut ui, Key::ArrowLeft, ctrl);
    press(&mut ui, Key::ArrowRight, ctrl);
    press(&mut ui, Key::ArrowLeft, ctrl | Modifiers::SHIFT);
    ui.frame(vec![Event::Text("завтра".into())]);
    wait(&mut ui, "привет мир завтра");
    press(&mut ui, Key::Home, ctrl);
    press(&mut ui, Key::ArrowRight, ctrl | Modifiers::SHIFT);
    press(&mut ui, Key::Backspace, Modifiers::NONE);
    wait(&mut ui, "мир завтра");
    press(&mut ui, Key::End, ctrl);
    press(&mut ui, Key::Backspace, ctrl);
    wait(&mut ui, "мир ");
    press(&mut ui, Key::B, ctrl);
    wait(&mut ui, "second.rs");
    press(&mut ui, Key::ArrowDown, Modifiers::NONE);
    press(&mut ui, Key::Enter, Modifiers::NONE);
    wait(&mut ui, "second");
    press(&mut ui, Key::Tab, ctrl);
    wait(&mut ui, "мир ");
    press(&mut ui, Key::S, ctrl);
    assert_eq!(fs::read_to_string(path).unwrap(), "мир ");
    press(&mut ui, Key::F11, Modifiers::NONE);
    wait(&mut ui, "second.rs");
    press(&mut ui, Key::P, ctrl);
    ui.frame(vec![Event::Text("scnd".into())]);
    wait(&mut ui, "second.rs");
    press(&mut ui, Key::Enter, Modifiers::NONE);
    wait(&mut ui, "second");
    press(&mut ui, Key::F, ctrl);
    ui.frame(vec![Event::Text("econd".into())]);
    press(&mut ui, Key::Enter, Modifiers::NONE);
    ui.frame(vec![Event::Text("ample".into())]);
    wait(&mut ui, "sample");
    press(&mut ui, Key::Escape, Modifiers::NONE);
    press(&mut ui, Key::S, ctrl);
    press(&mut ui, Key::G, ctrl);
    ui.frame(vec![Event::Text("1".into())]);
    press(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(!ui.app.studio.dirty());
    press(&mut ui, Key::Delete, ctrl);
    ui.frame(vec![Event::Text("fn main() {".into())]);
    press(&mut ui, Key::Enter, Modifiers::NONE);
    ui.frame(vec![Event::Text("test();".into())]);
    wait(&mut ui, "fn main() {\n    test();");
    press(&mut ui, Key::A, ctrl);
    press(&mut ui, Key::Tab, Modifiers::NONE);
    wait(&mut ui, "    fn main() {\n        test();");
    press(&mut ui, Key::Tab, Modifiers::SHIFT);
    wait(&mut ui, "fn main() {\n    test();");
    press(&mut ui, Key::S, ctrl);
    assert_eq!(
        fs::read_to_string(tmp.path().join("second.rs")).unwrap(),
        "fn main() {\n    test();"
    );
    assert_eq!(ui.app.tabs.len(), 1);
    assert!(!ui.app.studio.dirty());
}

#[test]
fn studio_keeps_editor_input_out_of_the_shell_and_protects_unsaved_edits() {
    let mut ui = UiTest::new();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("тест.txt");
    fs::write(&path, "hello").unwrap();
    assert!(!ui.app.settings.git_panel);
    ui.app.perform(&ui.ctx, Action::Git, None);
    assert!(ui.app.studio.active.is_none());
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    ui.app.tabs[0].panes[0].session.profile.name = "Test shell";
    ui.app.tabs[0].panes[0].session.directory = Some(tmp.path().to_owned());
    ui.frame(vec![]);
    let full_size = ui.app.tabs[0].pane().session.size;
    ui.app.perform(&ui.ctx, Action::Files, None);
    let mut file = None;
    for _ in 0..100 {
        file = text_at(&ui.frame(vec![]), "тест.txt");
        if file.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(full_size.1 > ui.app.tabs[0].pane().session.size.1);
    ui.click(file.unwrap() + vec2(6., 6.));
    ui.frame(vec![]);
    ui.frame(vec![Event::Paste("new\ntext".into())]);
    assert!(ui.app.panel.is_none());
    assert!(ui.app.studio.dirty());
    ui.app.perform(&ui.ctx, Action::Close, None);
    assert_eq!(ui.app.tabs.len(), 1);
    assert!(text_at(&ui.frame(vec![]), crate::i18n::tr("Discard edits")).is_some());
    ui.frame(vec![Event::Key {
        key: Key::S,
        physical_key: Some(Key::S),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::COMMAND,
    }]);
    assert!(!ui.app.studio.dirty());
    assert!(fs::read_to_string(path).unwrap().contains("new\ntext"));
    ui.size = vec2(540., 320.);
    ui.app.settings.tab_style = 2;
    ui.frame(vec![]);
    ui.app.perform(&ui.ctx, Action::Git, None);
    assert_eq!(ui.app.studio.active, Some(Action::Files));
    ui.frame(vec![]);
    ui.app.perform(&ui.ctx, Action::Files, None);
    assert!(ui.app.studio.active.is_none());
}

#[test]
fn studio_graph_opens_patches_and_changed_files_in_the_editor() {
    let tmp = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git.exe")
            .current_dir(tmp.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-b", "main"]);
    fs::write(tmp.path().join("notes.txt"), "base text\n").unwrap();
    git(&["add", "notes.txt"]);
    git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgSign=false",
        "commit",
        "-m",
        "Test commit",
    ]);
    fs::write(tmp.path().join("notes.txt"), "changed text\n").unwrap();
    let mut ui = UiTest::new();
    ui.app.settings.git_panel = true;
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    ui.frame(vec![]);
    ui.app.open(&ui.ctx, profile, None);
    ui.app.tabs[0].panes[0].session.profile.name = "Test shell";
    ui.app.tabs[0].panes[0].session.directory = Some(tmp.path().to_owned());
    ui.app.perform(&ui.ctx, Action::Git, None);
    let wait_text = |ui: &mut UiTest, text: &str| {
        for _ in 0..500 {
            if let Some(pos) = text_at(&ui.frame(vec![]), text) {
                return pos + vec2(4., 5.);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("missing {text}");
    };
    let at = wait_text(&mut ui, "Test commit");
    ui.click(at);
    wait_text(&mut ui, "+base text");
    let at = wait_text(&mut ui, &format!("‹  {}", crate::i18n::tr("Graph")));
    ui.click(at);
    let at = wait_text(&mut ui, &format!("{} 1", crate::i18n::tr("Changes")));
    ui.click(at);
    let at = wait_text(&mut ui, " M notes.txt");
    ui.click(at);
    assert_eq!(ui.app.studio.active, Some(Action::Files));
    wait_text(&mut ui, "changed text\n");
}

#[test]
fn settings_use_the_destination_layout_on_the_click_frame() {
    use crate::i18n::tr;
    for width in [900., 1120.] {
        let mut ui = UiTest::new();
        ui.size.x = width;
        ui.app.toggle(Panel::Settings);
        ui.frame(vec![]);
        let clicked = ui.click(pos2(98., 413.));
        assert!(ui.app.page == Page::Updates);
        assert_eq!(text_at(&clicked, tr("Preview")), None);
        let settled = ui.frame(vec![]);
        let label = tr("Check for updates");
        assert!(text_at(&clicked, label).is_some());
        assert_eq!(text_at(&clicked, label), text_at(&settled, label));

        let clicked = ui.click(pos2(98., 167.));
        assert!(ui.app.page == Page::General);
        let settled = ui.frame(vec![]);
        assert_eq!(text_at(&clicked, tr("Preview")).is_some(), width > 1000.);
        assert_eq!(
            text_at(&clicked, tr("Language")),
            text_at(&settled, tr("Language"))
        );
        assert_eq!(text_at(&clicked, "Español"), text_at(&settled, "Español"));
    }
}

#[test]
fn animated_settings_keep_the_same_text_positions_during_fast_navigation() {
    use crate::i18n::tr;
    for width in [590., 1120.] {
        let mut ui = UiTest::new();
        ui.size.x = width;
        ui.scale = 1.5;
        ui.app.settings.motion = true;
        ui.app.toggle(Panel::Settings);
        let mut last = ui.frame(vec![]);
        for (index, title) in [
            (4, "Terminal"),
            (1, "Font and cursor"),
            (5, "Shortcuts"),
            (2, "Colors"),
            (6, "Updates"),
            (3, "Window"),
            (0, "General"),
        ] {
            let pos = if width > 670. {
                text_at(&last, tr(title)).unwrap() + vec2(3., 3.)
            } else {
                pos2(14. + (width - 28.) * (index as f32 + 0.5) / 7., 118.)
            };
            let bounds = Rect::from_min_max(
                if width > 670. {
                    pos2(212., chrome::HEADER)
                } else {
                    pos2(0., 137.)
                },
                pos2(width, ui.size.y - chrome::FOOTER),
            );
            let body = |out: &FullOutput| {
                out.shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Text(t) if bounds.contains(t.pos) => {
                            Some((t.galley.text().to_owned(), t.pos))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            let clicked = body(&ui.click(pos));
            assert!(
                clicked.iter().any(|(s, _)| s == tr(title)),
                "{title} at {width} {clicked:?}"
            );
            last = ui.frame(vec![]);
            assert_eq!(clicked, body(&last), "{title} at {width}");
        }
    }
}

#[test]
fn color_scopes_edit_and_reset_independent_backgrounds() {
    use crate::i18n::tr;
    for width in [1120., 780.] {
        let mut ui = UiTest::new();
        ui.scale = 1.5;
        ui.size.x = width;
        ui.app.toggle(Panel::Settings);
        ui.app.page = Page::Colors;
        let first = ui.frame(vec![]);
        let terminal = text_at(&first, tr("Terminal area")).unwrap() + vec2(5., 5.);
        let interface = text_at(&first, tr("Velox interface")).unwrap() + vec2(5., 5.);
        let reset = |out: &FullOutput| text_at(out, tr("Reset")).unwrap() + vec2(5., 5.);
        let hex = |out: &FullOutput| text_at(out, "HEX").unwrap() + vec2(65., 6.);
        assert!(text_at(&first, tr("Terminal background")).is_some());
        assert!(text_at(&first, tr("Velox background")).is_none());
        let default = ui.app.settings.colors;
        let selected = ui.click(interface);
        assert!(text_at(&selected, tr("Velox background")).is_some());
        assert!(text_at(&selected, tr("Terminal background")).is_none());
        assert!(ui.app.swatch == panels::Swatch::InterfaceBackground);
        ui.click(hex(&selected));
        ui.frame(vec![Event::Paste("#203148".into())]);
        let panel = Some(palette::rgb(0x203148));
        assert_eq!(
            ui.app.settings.interface[palette::MONO_UI].background,
            panel,
            "width {width}, HEX {:?}",
            ui.app.hex
        );
        assert_eq!(ui.app.settings.colors, default);
        let selected = ui.click(terminal);
        assert!(
            ui.app.swatch == panels::Swatch::Terminal(palette::BACKGROUND),
            "width {width}, pos {terminal:?}"
        );
        assert_eq!(
            text_at(&selected, tr("Reset")),
            text_at(&first, tr("Reset"))
        );
        ui.click(hex(&selected));
        assert!(ui.ctx.wants_keyboard_input());
        ui.frame(vec![Event::Text("120F24".into())]);
        let background = palette::rgb(0x120f24);
        assert_eq!(
            ui.app.settings.colors.colors()[palette::BACKGROUND],
            background,
            "width {width}, HEX {:?}",
            ui.app.hex
        );
        assert_eq!(
            ui.app.settings.interface[palette::MONO_UI].background,
            panel
        );
        let shown = ui.click(interface);
        ui.click(reset(&shown));
        assert_eq!(ui.app.settings.interface[palette::MONO_UI].background, None);
        assert_eq!(
            ui.app.settings.colors.colors()[palette::BACKGROUND],
            background
        );
        let shown = ui.click(terminal);
        ui.click(reset(&shown));
        assert_eq!(ui.app.settings.colors, default);
        assert!(ui.app.save_at.is_some());
    }
}

#[test]
fn applying_mono_to_both_scopes_is_explicit_and_preserves_edits() {
    use crate::i18n::tr;
    for (scope, action) in [
        ("Terminal area", "Use Mono for interface too"),
        ("Velox interface", "Use Mono for terminal too"),
    ] {
        let mut ui = UiTest::new();
        ui.app.settings = Settings::parse(
            "theme=0\npalette=4\nui.0.accent=#204060\ncolor.4.17=#123456\nmotion=false",
        );
        let colors = ui.app.settings.colors.overrides;
        let interface = ui.app.settings.interface;
        ui.app.toggle(Panel::Settings);
        ui.app.page = Page::Colors;
        let first = ui.frame(vec![]);
        let click = |out: &FullOutput, name| text_at(out, tr(name)).unwrap() + vec2(5., 5.);
        let selected = ui.click(click(&first, scope));
        let one = ui.click(click(&selected, "Mono"));
        let prefs = &ui.app.settings;
        assert_ne!(
            prefs.theme == palette::MONO_UI,
            prefs.colors.preset == palette::MONO
        );
        ui.click(click(&one, action));
        let both = ui.frame(vec![]);
        assert!(text_at(&both, tr(action)).is_none());
        assert_eq!(ui.app.settings.theme, palette::MONO_UI);
        assert_eq!(ui.app.settings.colors.preset, palette::MONO);
        assert_eq!(ui.app.settings.colors.overrides, colors);
        assert_eq!(ui.app.settings.interface, interface);
    }
}

#[test]
fn switching_interface_theme_and_terminal_palette_is_independent() {
    use crate::i18n::tr;
    let mut ui = UiTest::new();
    ui.app.toggle(Panel::Settings);
    ui.app.settings.colors.preset = palette::CUSTOM;
    let general = ui.frame(vec![]);
    assert!(text_at(&general, tr("Interface theme")).is_none());
    assert!(text_at(&general, tr("Ocean")).is_none());
    ui.app.page = Page::Colors;
    let first = ui.frame(vec![]);
    let interface = text_at(&first, tr("Velox interface")).unwrap();
    let themes = ui.click(interface + vec2(4., 4.));
    let ocean = text_at(&themes, tr("Ocean")).unwrap();
    ui.click(ocean + vec2(4., 4.));
    assert_eq!(ui.app.settings.theme, 2);
    assert_eq!(ui.app.settings.colors.preset, palette::CUSTOM);
    let terminal = text_at(&themes, tr("Terminal area")).unwrap();
    let colors = ui.click(terminal + vec2(4., 4.));
    let iris = text_at(&colors, tr("Iris")).unwrap();
    let before = Theme::animated(&ui.ctx, &ui.app.settings);
    ui.click(iris + vec2(4., 4.));
    assert_eq!(ui.app.settings.colors.preset, 1);
    assert_eq!(ui.app.settings.theme, 2);
    let after = Theme::animated(&ui.ctx, &ui.app.settings);
    assert_eq!((after.panel, after.accent), (before.panel, before.accent));
}

#[test]
fn switching_a_segment_keeps_every_label_visible() {
    use crate::i18n::tr;
    let mut ui = UiTest::new();
    ui.app.toggle(Panel::Settings);
    let before = ui.frame(vec![]);
    let compact = text_at(&before, tr("Compact")).unwrap();
    let clicked = ui.click(compact + vec2(5., 5.));
    assert_eq!(ui.app.settings.tab_style, 1);
    for label in ["Two levels", "Compact", "Vertical", "Accordion"] {
        assert!(text_at(&clicked, tr(label)).is_some(), "{label}");
    }
}

#[test]
#[cfg(windows)]
fn header_tabs_reach_the_screen_edge_only_when_expanded() {
    for (maximized, fullscreen) in [(false, false), (true, false), (false, true)] {
        let mut ui = UiTest::new();
        ui.maximized = maximized;
        ui.fullscreen = fullscreen;
        let profile = ui.app.default_profile();
        ui.app.profiles[profile].args = &["/d"];
        ui.app.open(&ui.ctx, profile, None);
        ui.app.open(&ui.ctx, profile, None);
        ui.frame(vec![]);
        ui.click(pos2(65., 0.));
        if !maximized && !fullscreen {
            assert_eq!(ui.app.current, 1);
            continue;
        }
        assert_eq!(ui.app.current, 0);
        let second = ui.app.drag.slots[1].1;
        // Even above the X, a click on the margin must only select the tab.
        ui.click(pos2(second.right() - 15., 1.));
        assert_eq!(ui.app.current, 1);
        assert_eq!(ui.app.tabs.len(), 2);
        ui.app.toggle(Panel::Settings);
        ui.frame(vec![]);
        ui.click(pos2(63., 0.));
        assert!(ui.app.panel.is_none());
        let settings_x = ui.app.drag.slots[1].1.right() + 40.;
        ui.click(pos2(settings_x, 0.));
        assert!(ui.app.panel == Some(Panel::Settings));
    }
}

#[test]
#[cfg(windows)]
fn dragging_along_the_top_edge_can_group_compact_tabs() {
    let mut ui = UiTest::new();
    ui.maximized = true;
    ui.app.settings.tab_style = 1;
    let profile = ui.app.default_profile();
    ui.app.profiles[profile].args = &["/d"];
    for _ in 0..3 {
        ui.app.open(&ui.ctx, profile, None);
    }
    ui.frame(vec![]);
    let first = ui.app.drag.slots[0].1.center_top();
    let second = ui.app.drag.slots[1].1.center_top();
    ui.button(pos2(first.x, 0.), true);
    ui.frame(vec![Event::PointerMoved(pos2(second.x, 0.))]);
    ui.button(pos2(second.x, 0.), false);
    assert_eq!(ui.app.tabs.len(), 2);
    assert_eq!(ui.app.tabs[0].panes.len(), 2);
    ui.frame(vec![]);
    let second = ui.app.drag.slots[1].1;
    ui.click(pos2(second.center().x, 0.));
    assert_eq!(ui.app.current, 1);
    // The top margin above the compact group picker selects without opening it.
    ui.click(pos2(ui.app.drag.slots[0].1.left() + 15., 0.));
    assert_eq!(ui.app.current, 0);
    assert!(!ui.ctx.memory(|m| m.any_popup_open()));
    ui.click(second.right_center() - vec2(15., 0.));
    assert_eq!(ui.app.tabs.len(), 1);
}

#[test]
fn preview_selects_the_element_under_the_pointer_and_edits_only_that_color() {
    use crate::i18n::tr;
    use panels::Swatch::*;
    let mut ui = UiTest::new();
    ui.app.toggle(Panel::Settings);
    ui.app.page = Page::Colors;
    let initial = ui.frame(vec![]);
    let colors = ui.app.settings.colors;
    for (name, key) in [
        (r"D:\dev>", palette::PROMPT),
        (" git", palette::COMMAND),
        (" -1", palette::OPTION),
        (" main", palette::ARGUMENT),
        (" |", palette::OPERATOR),
        ("https://github.com", palette::ACCENT),
        ("README.md", palette::SELECTION),
        ("a72de91  Update", palette::TEXT),
    ] {
        let button = text_at(&initial, name).unwrap_or_else(|| panic!("{name}")) + vec2(4., 5.);
        ui.click(button);
        assert_eq!(ui.app.swatch, Terminal(key), "{name}");
    }
    assert_eq!(colors, ui.app.settings.colors);
    let command = text_at(&initial, " git").unwrap() + vec2(4., 5.);
    let chosen = ui.click(command);
    let hex = text_at(&chosen, "HEX").unwrap() + vec2(62., 4.);
    ui.click(hex);
    ui.frame(vec![Event::Paste("#66CCFF".into())]);
    let mut expected = colors;
    expected.overrides[expected.preset][palette::COMMAND] = Some(palette::rgb(0x66ccff));
    assert_eq!(ui.app.settings.colors, expected);
    let interface = text_at(&initial, tr("Velox interface")).unwrap();
    let sample = ui.click(interface + vec2(5., 5.));
    let button = text_at(&sample, tr("New tab")).unwrap() + vec2(3., 4.);
    ui.click(button);
    assert_eq!(ui.app.swatch, InterfaceAccent);
    assert!(ui.app.tabs.is_empty());
    assert_eq!(ui.app.settings.colors, expected);
}

#[test]
fn settings_search_targets_a_color_without_applying_a_theme() {
    for (query, expected) in [
        ("velox background", panels::Swatch::InterfaceBackground),
        ("interface accent", panels::Swatch::InterfaceAccent),
        (
            "terminal background",
            panels::Swatch::Terminal(palette::BACKGROUND),
        ),
        ("bright green", panels::Swatch::Terminal(10)),
        ("argument", panels::Swatch::Terminal(palette::ARGUMENT)),
        ("ocean", panels::Swatch::InterfaceBackground),
    ] {
        let mut ui = UiTest::new();
        ui.app.toggle(Panel::Settings);
        ui.frame(vec![]);
        ui.click(pos2(105., 121.));
        ui.frame(vec![Event::Text(query.into())]);
        assert!(ui.app.page == Page::Colors, "{query}");
        assert_eq!(ui.app.swatch, expected);
        assert_eq!(ui.app.settings.theme, palette::MONO_UI);
        assert_eq!(ui.app.settings.colors, palette::Palette::default());
    }
}

#[test]
fn compact_color_editor_keeps_scope_description_and_rgb_controls_in_view() {
    use crate::i18n::tr;
    let mut ui = UiTest::new();
    ui.size = vec2(746., 453.);
    ui.scale = 1.5;
    ui.app.settings.syntax = false;
    ui.app.toggle(Panel::Settings);
    ui.app.page = Page::Colors;
    let colors = ui.frame(vec![]);
    let command = text_at(&colors, " git").unwrap() + vec2(4., 4.);
    let editor = ui.click(command);
    for label in [tr("Velox interface"), tr("Command"), "HEX", "R", "G", "B"] {
        let at = text_at(&editor, label).unwrap_or_else(|| panic!("{label}"));
        assert!(at.y + 14. <= ui.size.y - chrome::FOOTER, "{label} {at:?}");
    }
    let enable = text_at(&editor, tr("Enable command highlighting")).unwrap() + vec2(5., 6.);
    assert!(!ui.app.settings.syntax);
    ui.click(enable);
    assert!(ui.app.settings.syntax);
    let unchanged = ui.app.settings.colors;
    let first = ui.frame(vec![]);
    let target = text_at(&first, tr("Velox interface")).unwrap() + vec2(5., 6.);
    ui.frame(vec![
        Event::PointerMoved(pos2(502., 335.)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -380.),
            modifiers: Modifiers::NONE,
        },
    ]);
    let scrolled = ui.frame(vec![]);
    assert_eq!(
        text_at(&scrolled, tr("Velox interface")),
        text_at(&first, tr("Velox interface"))
    );
    ui.click(target);
    assert_eq!(ui.app.swatch, panels::Swatch::InterfaceBackground);
    assert_eq!(ui.app.settings.colors, unchanged);
}

#[test]
fn picker_keeps_hue_on_gray_and_closes_without_leaving_settings() {
    use crate::i18n::tr;
    let mut ui = UiTest::new();
    ui.app.toggle(Panel::Settings);
    ui.app.page = Page::Colors;
    let initial = ui.frame(vec![]);
    let open = text_at(&initial, "HEX").unwrap() + vec2(-40., 6.);
    let default = ui.app.settings.colors;
    let mut gray = default;
    gray.overrides[gray.preset][palette::BACKGROUND] = Some(C::from_rgb(120, 120, 120));
    ui.app.settings.colors = gray;
    ui.click(open);
    ui.frame(vec![]);
    assert!(ui.ctx.memory(|m| m.any_popup_open()));
    assert_eq!(ui.app.settings.colors, gray);
    ui.click(pos2(588., 479.));
    assert_eq!(ui.app.settings.colors, gray);
    ui.click(pos2(704., 337.));
    let picked = ui.app.settings.colors.colors()[palette::BACKGROUND];
    assert!(
        picked.g() > 200 && picked.b() > 200 && picked.r() < 40,
        "{picked:?}"
    );
    let escape = || Event::Key {
        key: Key::Escape,
        physical_key: Some(Key::Escape),
        pressed: true,
        modifiers: Modifiers::NONE,
        repeat: false,
    };
    ui.frame(vec![escape()]);
    assert!(!ui.ctx.memory(|m| m.any_popup_open()));
    assert!(ui.app.panel == Some(Panel::Settings));
    ui.click(open);
    ui.frame(vec![]);
    assert!(ui.ctx.memory(|m| m.any_popup_open()));
    let position = text_at(&initial, tr("General")).unwrap() + vec2(4., 4.);
    ui.click(position);
    assert!(ui.app.page == Page::General);
    assert!(!ui.ctx.memory(|m| m.any_popup_open()));
    ui.frame(vec![escape()]);
    assert!(!ui.app.settings_open);
}
