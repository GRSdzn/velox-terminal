use super::*;
use tabs::Item;

impl UiTest {
    pub(super) fn open_tabs(&mut self, count: usize) {
        let profile = self.app.default_profile();
        self.app.profiles[profile].args = &["/d"];
        for _ in 0..count {
            self.app.open(&self.ctx, profile, None);
        }
        self.frame(vec![]);
    }

    pub(super) fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                modifiers,
                repeat: false,
            }]);
        }
    }

    pub(super) fn slot(&self, n: usize) -> Rect {
        self.app
            .drag
            .slots
            .iter()
            .find(|(i, ..)| *i == n)
            .unwrap_or_else(|| panic!("missing slot {n} in {:?}", self.app.drag.slots))
            .1
    }

    pub(super) fn drag(&mut self, from: Pos2, to: Pos2) {
        self.button(from, true);
        self.frame(vec![Event::PointerMoved(to)]);
        self.button(to, false);
        self.frame(vec![]);
    }
}

#[test]
fn settings_can_move_without_grouping_and_shortcuts_use_the_visible_order() {
    for style in 0..=3 {
        let mut ui = UiTest::new();
        ui.app.settings.tab_style = style;
        ui.open_tabs(3);
        ui.app.toggle(Panel::Settings);
        ui.frame(vec![]);
        assert_eq!(ui.app.active_slot(), 3);
        let ids = ui.app.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>();
        let target = ui.slot(1).min + vec2(12., 10.);
        ui.drag(ui.slot(3).center(), target);
        assert_eq!(ui.app.tab_at(1), Some(Item::Settings), "style {style}");
        assert_eq!(ui.app.active_slot(), 1);
        assert_eq!(
            ui.app.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            ids
        );
        ui.key(Key::Tab, Modifiers::CTRL);
        assert!(ui.app.panel.is_none());
        assert_eq!(ui.app.current, 1);
        assert_eq!(ui.app.active_slot(), 2);
        ui.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
        assert!(ui.app.panel == Some(Panel::Settings));
        ui.key(Key::Num1, Modifiers::CTRL);
        assert!(ui.app.panel.is_none());
        assert_eq!(ui.app.current, 0);
        ui.key(Key::Num2, Modifiers::CTRL);
        assert!(ui.app.panel == Some(Panel::Settings));
        ui.key(Key::Num4, Modifiers::CTRL);
        assert_eq!(ui.app.current, 2);
        let first = ui.slot(0).min + vec2(7., 8.);
        ui.drag(ui.slot(1).center(), first);
        assert_eq!(ui.app.settings_slot(), 0);
        assert!(ui.app.panel.is_none());
        ui.open_tabs(1);
        assert_eq!(ui.app.settings_slot(), 0);
        assert_eq!(ui.app.active_slot(), 4);
        ui.click(ui.slot(0).right_center() - vec2(15., 0.));
        assert!(!ui.app.settings_open);
        ui.app.toggle(Panel::Settings);
        assert_eq!(ui.app.active_slot(), 4);
    }
}

#[test]
fn dropping_settings_into_a_pane_or_cancelling_a_drag_keeps_its_position() {
    let mut ui = UiTest::new();
    ui.open_tabs(2);
    ui.app.toggle(Panel::Settings);
    ui.frame(vec![]);
    let from = ui.slot(2).center();
    ui.drag(from, pos2(24., 400.));
    assert_eq!(ui.app.settings_slot(), 2);
    assert_eq!(ui.app.tabs.len(), 2);
    ui.button(from, true);
    let to = ui.slot(0).min + vec2(8., 8.);
    ui.frame(vec![Event::PointerMoved(to)]);
    assert!(ui.app.drag.source.is_some());
    ui.key(Key::Escape, Modifiers::NONE);
    ui.button(to, false);
    assert!(ui.app.drag.source.is_none());
    assert_eq!(ui.app.tab_at(2), Some(Item::Settings));
    assert!(ui.app.panel == Some(Panel::Settings));
}

#[test]
fn shell_drag_across_settings_and_close_preserve_visual_neighbors() {
    let mut ui = UiTest::new();
    ui.open_tabs(3);
    ui.app.toggle(Panel::Settings);
    ui.app.move_settings(1);
    ui.app.select(0);
    ui.frame(vec![]);
    let id = ui.app.tabs[0].id;
    ui.drag(
        ui.slot(0).center(),
        ui.slot(1).right_center() - vec2(7., 0.),
    );
    assert_eq!(ui.app.tab_at(0), Some(Item::Settings));
    assert_eq!(ui.app.tab_at(1), Some(Item::Shell(0)));
    assert_eq!(ui.app.tabs[0].id, id);
    ui.drag(ui.slot(3).center(), ui.slot(0).left_center() + vec2(6., 0.));
    assert_eq!(ui.app.tab_at(1), Some(Item::Settings));
    assert_eq!(ui.app.tabs[1].id, id);
    ui.app.close(&ui.ctx, 0, false);
    assert_eq!(ui.app.tab_at(0), Some(Item::Settings));
    assert_eq!(ui.app.tabs[0].id, id);
}

#[test]
fn overflow_switcher_searches_by_name_path_number_and_settings() {
    let mut ui = UiTest::new();
    ui.size = vec2(680., 520.);
    ui.open_tabs(6);
    ui.app.tabs[0].panes[0].title = "project-blue".into();
    ui.app.tabs[1].panes[0].session.directory =
        Some(std::path::PathBuf::from(r"D:\dev\velox-search"));
    ui.app.toggle(Panel::Settings);
    ui.app.move_settings(2);
    ui.app.select(5);
    ui.frame(vec![]);
    assert_eq!(ui.app.drag.slots.len(), 3);
    let switch = pos2(414., 24.);
    for (query, slot) in [("BLUE", 0), ("velox-search", 1), ("4", 3), ("settings", 2)] {
        ui.click(switch);
        ui.frame(vec![]);
        assert!(ui.ctx.memory(|m| m.any_popup_open()));
        ui.frame(vec![Event::Text(query.into())]);
        ui.key(Key::Enter, Modifiers::NONE);
        assert!(!ui.ctx.memory(|m| m.any_popup_open()));
        assert_eq!(ui.app.active_slot(), slot, "{query}");
        assert!(ui.app.drag.slots.iter().any(|(i, ..)| *i == slot));
    }
    assert!(ui.app.panel == Some(Panel::Settings));
    ui.click(switch);
    ui.frame(vec![]);
    ui.key(Key::Escape, Modifiers::NONE);
    assert!(ui.app.settings_open);
    assert!(!ui.ctx.memory(|m| m.any_popup_open()));
}

#[test]
fn left_sidebar_reveals_active_settings_after_shrinking_the_window() {
    let mut ui = UiTest::new();
    ui.app.settings.tab_style = 2;
    ui.open_tabs(7);
    ui.app.toggle(Panel::Settings);
    ui.frame(vec![]);
    ui.size = vec2(540., 320.);
    for _ in 0..3 {
        ui.frame(vec![]);
    }
    assert!(ui.slot(7).bottom() <= ui.size.y - chrome::FOOTER + 1.);
    ui.key(Key::Tab, Modifiers::CTRL);
    ui.frame(vec![]);
    assert!(ui.slot(0).top() >= chrome::HEADER);
}

#[test]
fn keyboard_tab_search_is_available_without_resizing_a_focused_shell() {
    let mut ui = UiTest::new();
    ui.open_tabs(3);
    ui.app.focus_mode = true;
    ui.frame(vec![]);
    let size = ui.app.tabs[2].pane().session.size;
    ui.key(Key::A, Modifiers::CTRL | Modifiers::SHIFT);
    ui.frame(vec![]);
    assert!(tab_menu::list_open(&ui.ctx));
    assert_eq!(size, ui.app.tabs[2].pane().session.size);
    ui.key(Key::ArrowDown, Modifiers::NONE);
    ui.key(Key::Enter, Modifiers::NONE);
    assert!(!tab_menu::list_open(&ui.ctx));
    assert_eq!(ui.app.current, 0);
    assert!(ui.app.focus_mode);
    ui.app.toggle(Panel::Settings);
    ui.frame(vec![]);
    ui.key(Key::A, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(tab_menu::list_open(&ui.ctx));
    ui.key(Key::Escape, Modifiers::NONE);
    assert!(ui.app.panel == Some(Panel::Settings));
}

#[test]
fn wheel_detents_and_touchpad_gestures_select_tabs_without_stealing_modified_scroll() {
    let mut ui = UiTest::new();
    ui.size = vec2(680., 520.);
    ui.open_tabs(5);
    let at = ui.slot(4).center();
    let scroll = |unit, dy, modifiers| {
        vec![
            Event::PointerMoved(at),
            Event::MouseWheel {
                unit,
                delta: vec2(0., dy),
                modifiers,
            },
        ]
    };
    use egui::MouseWheelUnit::{Line, Point};
    ui.frame(scroll(Line, 1., Modifiers::NONE));
    assert_eq!(ui.app.active_slot(), 3);
    for _ in 0..5 {
        ui.frame(scroll(Point, 6., Modifiers::NONE));
    }
    assert_eq!(ui.app.active_slot(), 3);
    ui.frame(scroll(Point, 6., Modifiers::NONE));
    assert_eq!(ui.app.active_slot(), 2);
    ui.frame(scroll(Point, -42., Modifiers::NONE));
    assert_eq!(ui.app.active_slot(), 3);
    ui.frame(scroll(Line, 1., Modifiers::CTRL));
    assert_eq!(ui.app.active_slot(), 3);
    ui.frame(vec![
        Event::PointerMoved(pos2(55., 204.)),
        Event::MouseWheel {
            unit: Line,
            delta: vec2(0., -1.),
            modifiers: Modifiers::NONE,
        },
    ]);
    assert_eq!(ui.app.active_slot(), 3);
}

#[test]
fn dragging_to_the_window_edge_inserts_before_the_first_tab() {
    let mut ui = UiTest::new();
    ui.maximized = true;
    ui.open_tabs(3);
    let last = ui.app.tabs[2].id;
    ui.drag(ui.slot(2).center(), pos2(0., 0.));
    assert_eq!(ui.app.tabs[0].id, last);
    ui.app.toggle(Panel::Settings);
    ui.frame(vec![]);
    ui.drag(ui.slot(3).center(), pos2(0., 0.));
    assert_eq!(ui.app.tab_at(0), Some(Item::Settings));
}

#[test]
fn duplicate_profiles_use_folder_names_only_for_untitled_tabs_with_distinct_paths() {
    let mut ui = UiTest::new();
    ui.open_tabs(3);
    for tab in &mut ui.app.tabs {
        tab.panes[0].session.directory = Some(r"D:\dev\api".into());
    }
    let initial = ui.app.tabs[0].title();
    assert_eq!(ui.app.tab_caption(0), initial);
    ui.app.tabs[1].panes[0].session.directory = Some(r"D:\dev\чаты".into());
    assert_eq!(ui.app.tab_caption(0), "api");
    assert_eq!(ui.app.tab_caption(1), "чаты");
    assert_eq!(ui.app.tabs[0].title(), initial);
    ui.app.tabs[0].panes[0].title = "Build".into();
    assert_eq!(ui.app.tab_caption(0), "Build");
}

#[test]
fn a_single_search_result_does_not_shrink_the_next_tab_list() {
    let mut ui = UiTest::new();
    ui.open_tabs(6);
    for (i, t) in ui.app.tabs.iter_mut().enumerate() {
        t.panes[0].title = format!("Document {i}");
    }
    ui.key(Key::A, Modifiers::CTRL | Modifiers::SHIFT);
    ui.frame(vec![Event::Text("document 4".into())]);
    ui.frame(vec![]);
    ui.key(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app.current, 4);
    ui.key(Key::A, Modifiers::CTRL | Modifiers::SHIFT);
    ui.frame(vec![]);
    let shown = ui.frame(vec![]);
    let search = text_at(&shown, crate::i18n::tr("Find a tab or folder")).unwrap();
    let mut titles = shown
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(t)
                if t.pos.y > chrome::HEADER
                    && s.clip_rect.contains(t.pos)
                    && t.galley.text().starts_with("Document ") =>
            {
                assert!(
                    t.pos.y >= search.y + 30.,
                    "result overlaps the search field"
                );
                Some(t.galley.text())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), 6, "{titles:?}");
    ui.size = vec2(540., 320.);
    ui.frame(vec![]);
    let small = ui.frame(vec![]);
    // The title also appears in the tab strip. Only count a visible row in the popup.
    assert!(
        small
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(t)
                if t.galley.text() == "Document 4"
                    && t.pos.y > chrome::HEADER + 42.
                    && t.pos.y < ui.size.y - 32.
                    && s.clip_rect.contains(t.pos)
            )),
        "the selected result should stay visible after resizing"
    );
}
