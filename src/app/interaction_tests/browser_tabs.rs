use super::*;
use browser::Batch;
use std::sync::Arc;

impl UiTest {
    fn mark(&mut self, slot: usize, mods: Modifiers) {
        let pos = self.slot(slot).center();
        for pressed in [true, false] {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                modifiers: mods,
                events: vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: mods,
                    },
                ],
                ..Default::default()
            };
            let _ = self.ctx.run(raw, |ctx| self.app.render(ctx));
        }
    }

    fn grouped(&mut self, style: usize) {
        self.app.settings.tab_style = style;
        self.open_tabs(4);
        self.app.select(0);
        self.mark(2, Modifiers::SHIFT);
        assert_eq!(self.app.strip.marked.len(), 3);
        self.app.batch(&self.ctx, 0, Batch::Group(Layout::Stack));
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn ids(&self) -> Vec<u64> {
        self.app.tabs.iter().map(|t| t.id).collect()
    }
}

#[test]
fn ctrl_and_shift_select_in_visual_order_and_preserve_processes() {
    let mut ui = UiTest::new();
    ui.open_tabs(5);
    let ids = ui.ids();
    let parser = ui.app.tabs[4].pane().session.parser.clone();
    ui.mark(1, Modifiers::CTRL);
    assert_eq!(ui.app.strip.marked, vec![ids[4], ids[1]]);
    ui.mark(3, Modifiers::SHIFT | Modifiers::CTRL);
    assert_eq!(ui.app.strip.marked.len(), 3);
    ui.app.batch(&ui.ctx, 1, Batch::Group(Layout::Grid));
    assert_eq!(ui.ids(), vec![ids[0], ids[1], ids[2]]);
    assert_eq!(ui.app.current, 1);
    let group = &ui.app.tabs[1];
    assert_eq!(
        (group.mode, group.focus, group.panes.len()),
        (Layout::Grid, 2, 3)
    );
    assert!(Arc::ptr_eq(&parser, &group.pane().session.parser));
    ui.app.ungroup();
    assert_eq!(ui.app.tabs.len(), 5);
    assert!(Arc::ptr_eq(
        &parser,
        &ui.app.tabs[ui.app.current].pane().session.parser
    ));
}

#[test]
fn multi_move_keeps_order_across_settings_and_escape_cancels_selection() {
    let mut ui = UiTest::new();
    ui.open_tabs(5);
    let ids = ui.ids();
    ui.app.toggle(Panel::Settings);
    ui.app.move_settings(2);
    ui.app.select(0);
    ui.frame(vec![]);
    ui.mark(3, Modifiers::CTRL);
    ui.drag(
        ui.slot(0).center(),
        ui.slot(5).right_center() - vec2(4., 0.),
    );
    assert_eq!(ui.ids(), vec![ids[1], ids[3], ids[4], ids[0], ids[2]]);
    assert_eq!(ui.app.settings_slot(), 1);
    assert_eq!(ui.app.current, 3);
    ui.mark(2, Modifiers::CTRL);
    ui.key(Key::Escape, Modifiers::NONE);
    assert!(ui.app.strip.marked.is_empty());
}

#[test]
fn batch_close_requires_confirmation_and_preserves_pins() {
    let mut ui = UiTest::new();
    ui.open_tabs(4);
    ui.app.pin_tab(0);
    let ids = ui.ids();
    ui.app.batch(&ui.ctx, 3, Batch::Left);
    assert_eq!(ui.app.closing.as_deref(), Some(&ids[1..3]));
    assert_eq!(ui.ids(), ids);
    ui.key(Key::Escape, Modifiers::NONE);
    assert_eq!(ui.ids(), ids);
    ui.mark(1, Modifiers::SHIFT);
    ui.key(Key::W, Modifiers::CTRL | Modifiers::SHIFT);
    let frame = ui.frame(vec![]);
    let yes = text_at(&frame, crate::i18n::tr("Close tabs")).unwrap();
    ui.click(yes + vec2(4., 4.));
    assert_eq!(ui.ids(), vec![ids[0]]);
    assert!(ui.app.tabs[0].pinned);
    assert!(ui.app.panel.is_none());
}

#[test]
fn ctrl_tab_and_search_reach_individual_members_in_both_directions() {
    let mut ui = UiTest::new();
    ui.grouped(3);
    ui.app.tabs[0].panes[1].title = "API logs".into();
    ui.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(ui.app.current, 1);
    ui.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(ui.app.session_position(), (2, 4));
    ui.key(Key::A, Modifiers::CTRL | Modifiers::SHIFT);
    ui.frame(vec![Event::Text("api log".into())]);
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app.session_position(), (1, 4));
    ui.key(Key::Tab, Modifiers::CTRL);
    assert_eq!(ui.app.tabs[0].focus, 2);
}

#[test]
fn accordion_expands_only_the_current_or_locked_group() {
    let mut ui = UiTest::new();
    ui.grouped(3);
    assert_eq!(ui.app.drag.members.len(), 3);
    ui.click(ui.slot(1).center());
    ui.frame(vec![]);
    assert_eq!(ui.app.drag.members.len(), 0);
    ui.click(ui.slot(0).left_center() + vec2(16., 0.));
    ui.frame(vec![]);
    assert_eq!(ui.app.drag.members.len(), 3);
    assert_eq!(ui.app.current, 1);
    let member = ui.app.drag.members[2].2;
    ui.click(member.center());
    assert_eq!((ui.app.current, ui.app.tabs[0].focus), (0, 2));
    ui.size = vec2(540., 320.);
    ui.frame(vec![]);
    assert!(ui.app.drag.members.iter().any(|m| m.1 == 2));
}

#[test]
fn reorder_inside_a_stack_never_restarts_a_shell() {
    for style in [0, 2, 3] {
        let mut ui = UiTest::new();
        ui.grouped(style);
        let parser = ui.app.tabs[0].panes[0].session.parser.clone();
        let first = ui.app.drag.members[0].2;
        let last = ui.app.drag.members[2].2;
        let to = last.center()
            + if style == 2 {
                vec2(0., 8.)
            } else {
                vec2(18., 0.)
            };
        ui.drag(first.center(), to);
        assert_eq!(ui.app.tabs.len(), 2, "style {style}");
        assert_eq!(ui.app.tabs[0].focus, 2, "style {style}");
        assert!(Arc::ptr_eq(
            &parser,
            &ui.app.tabs[0].panes[2].session.parser
        ));
    }
}

#[test]
fn compact_markers_switch_members_and_sidebar_resizing_matches_pty_geometry() {
    let mut ui = UiTest::new();
    ui.grouped(1);
    let r = ui.slot(0);
    ui.click(r.center_top() + vec2(0., 3.));
    assert_eq!(ui.app.tabs[0].focus, 1);
    ui.app.settings.tab_style = 2;
    ui.app.settings.sidebar_right = true;
    ui.frame(vec![]);
    assert!(ui.slot(0).left() > 800.);
    let from = pos2(ui.size.x - 214., 216.);
    ui.drag(from, from - vec2(55., 0.));
    assert!(ui.app.settings.sidebar_width > 245);
    let size = ui
        .app
        .launch_viewport(&ui.ctx)
        .size(Layout::Stack, 3, 1, 0.5);
    assert_eq!(ui.app.tabs[0].pane().session.size, size);
}

#[test]
fn compact_pins_stay_visible_and_shortcuts_respect_settings() {
    let mut ui = UiTest::new();
    ui.size = vec2(720., 500.);
    ui.open_tabs(7);
    ui.app.pin_tab(0);
    ui.frame(vec![]);
    assert!(ui.slot(0).width() < 50.);
    assert!(ui.slot(6).width() > 70.);
    ui.app.toggle(Panel::Settings);
    ui.key(Key::PageUp, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(ui.app.settings_slot(), 6);
    ui.key(Key::PageDown, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(ui.app.settings_slot(), 7);
}

#[test]
fn cloning_a_stack_restores_profiles_and_layout_in_new_sessions() {
    let mut ui = UiTest::new();
    ui.grouped(0);
    ui.app.tabs[0].color = Some(4);
    ui.app.tabs[0].title = "Dev".into();
    let first = ui.app.tabs[0].pane().session.parser.clone();
    ui.app.clone_tab(&ui.ctx, 0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while ui.app.spaces.loading() && std::time::Instant::now() < deadline {
        ui.app.poll_workspace(&ui.ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(ui.app.tabs.len(), 3, "{:?}", ui.app.error);
    let cloned = &ui.app.tabs[1];
    assert_eq!(cloned.title, "Dev");
    assert_eq!(cloned.color, Some(4));
    assert_eq!(cloned.panes.len(), 3);
    assert!(!Arc::ptr_eq(&first, &cloned.pane().session.parser));
}

#[test]
fn recent_switching_and_numbers_follow_members_and_settings() {
    let mut ui = UiTest::new();
    ui.grouped(3);
    ui.app.toggle(Panel::Settings);
    ui.app.move_settings(1);
    ui.frame(vec![]);
    ui.key(Key::Num5, Modifiers::CTRL);
    assert_eq!(ui.app.current, 1);
    ui.key(Key::Num2, Modifiers::CTRL);
    assert_eq!(ui.app.session_position(), (1, 5));
    ui.key(Key::Num4, Modifiers::CTRL);
    assert!(ui.app.panel == Some(Panel::Settings));
    ui.app.settings.recent_order = true;
    ui.key(Key::Tab, Modifiers::CTRL);
    assert_eq!(ui.app.session_position(), (1, 5));
    ui.key(Key::Tab, Modifiers::CTRL);
    assert!(ui.app.panel == Some(Panel::Settings));
}

#[test]
fn shifted_wheel_browses_the_bar_without_redirecting_input() {
    let mut ui = UiTest::new();
    ui.size = vec2(680., 520.);
    ui.open_tabs(6);
    ui.frame(vec![
        Event::PointerMoved(pos2(40., 22.)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0., 1.),
            modifiers: Modifiers::SHIFT,
        },
    ]);
    ui.frame(vec![]);
    assert_eq!(ui.app.drag.slots[0].0, 2);
    assert_eq!(ui.app.current, 5);
    ui.key(Key::Num6, Modifiers::CTRL);
    assert!(ui.slot(5).is_positive());
}

#[test]
fn new_beside_and_return_to_previous_are_independent() {
    let mut ui = UiTest::new();
    ui.open_tabs(4);
    let ids = ui.ids();
    ui.app.settings.open_beside = true;
    ui.app.settings.return_previous = true;
    ui.app.select(1);
    ui.open_tabs(1);
    assert_eq!(ui.app.current, 2);
    assert_eq!(ui.app.tabs[3].id, ids[2]);
    ui.app.close(&ui.ctx, 2, false);
    assert_eq!(ui.app.current, 1);
    assert_eq!(ui.ids(), ids);
}

#[test]
fn delayed_grouping_ignores_a_fast_drop() {
    let mut ui = UiTest::new();
    ui.open_tabs(3);
    ui.app.settings.stack_delay = true;
    ui.drag(ui.slot(2).center(), ui.slot(0).center());
    assert_eq!(ui.app.tabs.len(), 3);
    ui.button(ui.slot(2).center(), true);
    let to = ui.slot(0).center();
    for _ in 0..28 {
        ui.frame(vec![Event::PointerMoved(to)]);
    }
    ui.button(to, false);
    assert_eq!(ui.app.tabs.len(), 2);
    assert!(ui.app.tabs[0].group());
}

#[test]
fn ctrl_drag_duplicates_to_a_chosen_gap_without_moving_the_original() {
    let mut ui = UiTest::new();
    ui.open_tabs(3);
    ui.app.tabs[2].panes[0].title = "Logs".into();
    let ids = ui.ids();
    let from = ui.slot(2).center();
    let to = ui.slot(0).left_center() + vec2(4., 0.);
    ui.button(from, true);
    for events in [
        vec![Event::PointerMoved(to)],
        vec![Event::PointerButton {
            pos: to,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::CTRL,
        }],
    ] {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, ui.size)),
            modifiers: Modifiers::CTRL,
            events,
            ..Default::default()
        };
        let _ = ui.ctx.run(raw, |ctx| ui.app.render(ctx));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while ui.app.spaces.loading() && std::time::Instant::now() < deadline {
        ui.app.poll_workspace(&ui.ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(ui.app.current, 0);
    assert_eq!(ui.app.tabs[0].title(), "Logs");
    assert_eq!(&ui.ids()[1..], ids.as_slice());
}

#[test]
fn context_menu_groups_a_selection_in_one_click() {
    let mut ui = UiTest::new();
    ui.open_tabs(4);
    ui.mark(1, Modifiers::CTRL);
    let pos = ui.slot(1).center();
    for pressed in [true, false] {
        ui.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Secondary,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    ui.frame(vec![]);
    let shown = ui.frame(vec![]);
    let at = text_at(&shown, crate::i18n::tr("Group tabs")).unwrap();
    ui.click(at + vec2(4., 4.));
    ui.frame(vec![]);
    assert_eq!(ui.app.tabs.len(), 3);
    assert_eq!(ui.app.tabs[1].panes.len(), 2);
    assert!(ui.app.strip.marked.is_empty());
}
