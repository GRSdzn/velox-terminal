//! Exercise startup and the first frame of an interaction before the UI settles.
use super::*;
use egui::{FullOutput, Modifiers, PointerButton, Pos2, RawInput, Shape, Vec2, ViewportId};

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
        let mut input = RawInput {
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
        assert!(ui.app.page == Page::Style);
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
            (0, "Appearance"),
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
fn background_cards_edit_and_reset_independent_colors() {
    use crate::i18n::tr;
    for width in [1120., 780.] {
        let mut ui = UiTest::new();
        ui.scale = 1.5;
        ui.size.x = width;
        ui.app.toggle(Panel::Settings);
        ui.app.page = Page::Colors;
        let first = ui.frame(vec![]);
        let terminal = text_at(&first, tr("Terminal background")).unwrap() + vec2(5., 5.);
        let interface = text_at(&first, tr("Velox background")).unwrap() + vec2(5., 5.);
        let reset = text_at(&first, tr("Reset")).unwrap() + vec2(5., 5.);
        let hex = reset - vec2(145., 0.);
        let default = ui.app.settings.colors;
        ui.click(interface);
        assert!(ui.app.swatch == panels::Swatch::InterfaceBackground);
        ui.click(hex);
        ui.frame(vec![Event::Paste("#203148".into())]);
        let panel = Some(palette::rgb(0x203148));
        assert_eq!(
            ui.app.settings.interface[0].background, panel,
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
        ui.click(hex);
        assert!(ui.ctx.wants_keyboard_input());
        ui.frame(vec![Event::Text("120F24".into())]);
        let background = palette::rgb(0x120f24);
        assert_eq!(
            ui.app.settings.colors.colors()[palette::BACKGROUND],
            background,
            "width {width}, HEX {:?}",
            ui.app.hex
        );
        assert_eq!(ui.app.settings.interface[0].background, panel);
        ui.click(interface);
        ui.click(reset);
        assert_eq!(ui.app.settings.interface[0].background, None);
        assert_eq!(
            ui.app.settings.colors.colors()[palette::BACKGROUND],
            background
        );
        ui.click(terminal);
        ui.click(reset);
        assert_eq!(ui.app.settings.colors, default);
        assert!(ui.app.save_at.is_some());
    }
}

#[test]
fn switching_interface_theme_and_terminal_palette_is_independent() {
    use crate::i18n::tr;
    let mut ui = UiTest::new();
    ui.app.toggle(Panel::Settings);
    ui.app.settings.colors.preset = palette::CUSTOM;
    let first = ui.frame(vec![]);
    let ocean = text_at(&first, tr("Ocean")).unwrap();
    ui.click(ocean + vec2(4., 4.));
    assert_eq!(ui.app.settings.theme, 2);
    assert_eq!(ui.app.settings.colors.preset, palette::CUSTOM);
    ui.app.page = Page::Colors;
    let colors = ui.frame(vec![]);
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
    for label in ["Two levels", "Compact", "Left"] {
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
