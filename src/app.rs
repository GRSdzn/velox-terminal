mod commands;
mod workspace;
use crate::{
    keys::{Action, Chord},
    palette,
};
use workspace::{Drag, Layout, Source};
mod chrome;
mod panels;

use crate::{
    config::{self, Profile, Settings},
    input,
    session::Session,
    view::{Pane, Theme},
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32 as C, Context, Event, FontFamily, FontId, Key, Rect, Sense,
    Stroke, Ui,
};
use std::{env, fs, path::PathBuf};

struct Tab {
    columns: usize,
    id: u64,
    panes: Vec<Pane>,
    focus: usize,
    mode: Layout,
    title: String,
    ratio: f32,
}

impl Tab {
    fn single(id: u64, pane: Pane) -> Self {
        Self {
            id,
            columns: 1,
            panes: vec![pane],
            focus: 0,
            ratio: 0.5,
            mode: Layout::Stack,
            title: String::new(),
        }
    }
    fn pane(&self) -> &Pane {
        &self.panes[self.focus]
    }
}

#[derive(Clone, Copy, PartialEq, Hash)]
enum Panel {
    Commands,
    Profiles,
    Settings,
    Find,
    Paste,
    Layout,
    CloseGroup,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    #[default]
    Style,
    Window,
    Colors,
    Keys,
}

pub struct Velox {
    command_query: String,
    command_index: usize,
    window: crate::window::Window,
    save_at: Option<std::time::Instant>,
    next_id: u64,
    page: Page,
    capture: Option<Action>,
    key_error: String,
    swatch: usize,
    hex: String,
    previous: Option<u64>,
    drag: Drag,
    closing: Option<u64>,
    group_name: String,

    menu_x: f32,
    profiles: Vec<Profile>,
    settings: Settings,
    tabs: Vec<Tab>,
    current: usize,
    panel: Option<Panel>,
    query: String,
    missing: bool,
    pending: String,
    error: Option<String>,
}

impl Velox {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut app = Self::empty(Settings::load());
        let custom = load_font(&app.settings.custom_font).ok();
        if custom.is_none() {
            if app.settings.face == 2 {
                app.settings.face = 0;
            }
            if !app.settings.custom_font.is_empty() {
                app.window.font_error =
                    Some(crate::i18n::tr("Font unavailable. Choose the file again"));
                app.settings.custom_font.clear();
            }
        }
        install_fonts(ctx, custom);
        app.open(ctx, app.default_profile(), None);
        app
    }

    fn empty(settings: Settings) -> Self {
        Self {
            command_query: String::new(),
            command_index: 0,
            window: Default::default(),
            save_at: None,
            next_id: 0,
            page: Page::Style,
            capture: None,
            key_error: String::new(),
            swatch: palette::TEXT,
            hex: String::new(),
            previous: None,
            drag: Drag::default(),
            closing: None,
            group_name: String::new(),
            menu_x: 16.,
            profiles: config::profiles(),
            settings,
            tabs: vec![],
            current: 0,
            panel: None,
            pending: String::new(),
            query: String::new(),
            missing: false,
            error: None,
        }
    }

    fn default_profile(&self) -> usize {
        self.profiles
            .iter()
            .position(|p| p.name == self.settings.profile)
            .unwrap_or(0)
    }

    fn active(&mut self) -> Option<&mut Pane> {
        let tab = self.tabs.get_mut(self.current)?;
        tab.panes.get_mut(tab.focus)
    }

    fn open(&mut self, ctx: &Context, index: usize, split: Option<bool>) {
        self.panel = None;
        let Some(profile) = self.profiles.get(index).cloned() else {
            self.error = Some(crate::i18n::tr("No Windows shells found").into());
            return;
        };
        match Session::open(profile, ctx, (30, 110)) {
            Ok(session) => {
                self.error = None;
                let pane = Pane::new(session);
                if let Some(stacked) = split {
                    if let Some(tab) = self.tabs.get_mut(self.current) {
                        tab.panes.push(pane);
                        tab.mode = if stacked {
                            Layout::Rows
                        } else {
                            Layout::Columns
                        };
                        tab.focus = tab.panes.len() - 1;
                        tab.ratio = 0.5;
                        return;
                    }
                }
                self.previous = self.tabs.get(self.current).map(|t| t.id);
                self.current = self.tabs.len();
                self.next_id += 1;
                self.tabs.push(Tab::single(self.next_id, pane));
            }
            Err(err) => {
                self.error = Some(localized_format!(
                    "Could not launch shell · {err:#}",
                    "Не удалось запустить оболочку · {err:#}",
                    "No se pudo iniciar el intérprete · {err:#}"
                ))
            }
        }
    }

    fn split(&mut self, ctx: &Context, stacked: bool) {
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        let name = tab.pane().session.profile.name;
        let index = self
            .profiles
            .iter()
            .position(|p| p.name == name)
            .unwrap_or(0);
        self.open(ctx, index, Some(stacked));
    }

    fn close(&mut self, ctx: &Context, index: usize, only_pane: bool) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        if tab.group() {
            if only_pane {
                let focus = tab.focus;
                self.close_member(ctx, focus);
            } else {
                self.closing = Some(tab.id);
                self.panel = Some(Panel::CloseGroup);
            }
            return;
        }
        self.remove_tab(ctx, index);
    }

    fn remove_tab(&mut self, ctx: &Context, index: usize) {
        self.tabs.remove(index);
        if self.current > index || self.current >= self.tabs.len() {
            self.current = self.current.saturating_sub(1);
        }
        if self.tabs.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.panel = None;
    }

    fn save(&mut self) {
        self.save_at = None;
        if let Err(e) = self.settings.save() {
            self.error = Some(localized_format!(
                "Could not save settings · {e}",
                "Не удалось сохранить настройки · {e}",
                "No se pudieron guardar los ajustes · {e}"
            ));
        }
    }

    fn save_soon(&mut self, ctx: &Context) {
        let delay = std::time::Duration::from_millis(220);
        self.save_at = Some(std::time::Instant::now() + delay);
        ctx.request_repaint_after(delay);
    }

    fn toggle(&mut self, panel: Panel) {
        if panel == Panel::Commands {
            self.command_query.clear();
            self.command_index = 0;
        }
        self.capture = None;
        self.key_error.clear();
        if panel == Panel::Layout {
            self.group_name = self.tabs.get(self.current).map_or_else(String::new, |t| {
                if t.group() {
                    t.title.clone()
                } else {
                    t.pane().title.clone()
                }
            });
        }
        self.panel = (self.panel != Some(panel)).then_some(panel);
        if panel == Panel::Find {
            self.missing = false;
        }
    }

    fn paste(&mut self, text: &str) {
        if let Some(pane) = self.active() {
            let bracketed = pane
                .session
                .parser
                .lock()
                .unwrap()
                .screen()
                .bracketed_paste();
            pane.send(input::paste(text, bracketed));
        }
    }

    fn render(&mut self, ctx: &Context) {
        let screen = ctx.screen_rect();
        if screen.width() < 480. || screen.height() < 280. {
            return;
        }
        self.keyboard(ctx);
        self.drag.slots.clear();
        let mut theme = Theme::animated(ctx, self.settings.theme, self.settings.motion);
        let colors = self.settings.colors.colors();
        if self.settings.colors.overrides[self.settings.colors.preset][palette::ACCENT].is_some()
            || self.settings.colors.preset != self.settings.theme
        {
            theme.accent = colors[palette::ACCENT];
        }
        ctx.style_mut(|style| {
            let widgets = &mut style.visuals.widgets;
            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
                &mut widgets.noninteractive,
            ] {
                state.corner_radius = egui::CornerRadius::same(8);
            }
            style.visuals.widgets.noninteractive.weak_bg_fill = theme.panel;
            style.visuals.window_fill = theme.surface();
            style.visuals.extreme_bg_color = theme.panel;
            style.visuals.widgets.inactive.bg_fill = theme.active;
            style.visuals.widgets.inactive.fg_stroke.color = theme.text;
            style.visuals.widgets.hovered.bg_fill =
                crate::ui::mix(theme.active, theme.accent, 0.22);
            style.visuals.widgets.active.bg_fill = theme.accent;
            style.visuals.widgets.noninteractive.fg_stroke.color = theme.text;
            style.visuals.window_stroke = Stroke::new(1_f32, theme.line());
            style.visuals.selection.bg_fill = crate::ui::mix(theme.base, theme.accent, 0.35);
            style.visuals.selection.stroke = Stroke::new(1_f32, theme.accent);
            style.animation_time = if theme.motion { 0.12 } else { 0. };
        });
        let locked = matches!(self.panel, Some(Panel::Paste | Panel::CloseGroup));
        let frame = egui::Frame::NONE.fill(theme.panel);
        egui::TopBottomPanel::top("tabs")
            .show_separator_line(false)
            .exact_height(chrome::HEADER)
            .frame(frame)
            .show(ctx, |ui| {
                if locked {
                    ui.disable();
                }
                self.header(ui, ctx, theme);
            });
        egui::TopBottomPanel::bottom("status")
            .show_separator_line(false)
            .exact_height(chrome::FOOTER)
            .frame(frame)
            .show(ctx, |ui| {
                if locked {
                    ui.disable();
                }
                self.footer(ui, theme);
            });
        if self.settings.tab_style == 2 {
            egui::SidePanel::left("sidebar")
                .exact_width((screen.width() * 0.22).clamp(142., 215.))
                .resizable(false)
                .show_separator_line(false)
                .frame(frame)
                .show(ctx, |ui| {
                    if locked {
                        ui.disable();
                    }
                    self.sidebar(ui, theme);
                });
        }
        let mut background = colors[palette::BACKGROUND];
        if !self.window.alpha_unavailable {
            background = self
                .settings
                .background(background, ctx.input(|i| i.focused));
        }
        let content = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(background))
            .show(ctx, |ui| {
                if self.panel.is_some() && self.panel != Some(Panel::Find) {
                    ui.disable();
                }
                self.content(ui, theme, &colors);
            })
            .response
            .rect;
        self.drag_preview(ctx, content, theme);
        self.overlays(ctx, theme);
        if self.panel != Some(Panel::Settings) {
            self.capture = None;
            self.key_error.clear();
        }
        if !locked {
            chrome::resize_edges(ctx);
        }
    }
}

impl eframe::App for Velox {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.render(ctx);
        self.window.update(frame, ctx, &self.settings);
        if std::mem::take(&mut self.window.pick_theme) {
            if let Some(path) = crate::window::file_dialog(frame, true) {
                match palette::import(&path) {
                    Ok(values) => {
                        self.settings.colors.overrides[palette::CUSTOM] = values;
                        self.settings.colors.preset = palette::CUSTOM;
                        self.window.theme_error = None;
                        self.hex.clear();
                        Velox::save(self);
                    }
                    Err(msg) => self.window.theme_error = Some(msg),
                }
            }
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.window.pick_font) {
            if let Some(path) = crate::window::file_dialog(frame, false) {
                match load_font(&path) {
                    Ok(bytes) => {
                        install_fonts(ctx, Some(bytes));
                        self.settings.custom_font = path;
                        self.settings.face = 2;
                        self.window.font_error = None;
                        Velox::save(self);
                    }
                    Err(message) => self.window.font_error = Some(message),
                }
            }
            ctx.request_repaint();
        }
        if let Some(deadline) = self.save_at {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                Velox::save(self);
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.save_at.is_some() {
            Velox::save(self);
        }
    }
}

fn load_font(path: &str) -> Result<Vec<u8>, &'static str> {
    use ab_glyph::{Font, FontRef};
    let path = std::path::Path::new(path);
    if path.as_os_str().is_empty()
        || !path.is_file()
        || path.metadata().map_or(true, |m| m.len() > 32 * 1024 * 1024)
    {
        return Err(crate::i18n::tr("Choose a font file up to 32 MB"));
    }
    let bytes = fs::read(path).map_err(|_| crate::i18n::tr("Could not read the file"))?;
    let font = FontRef::try_from_slice(&bytes).map_err(|_| crate::i18n::tr("Unsupported font"))?;
    let width = |ch| font.h_advance_unscaled(font.glyph_id(ch));
    if width('M') <= 0.
        || ['M', 'i', '0', ' ']
            .iter()
            .any(|&ch| font.glyph_id(ch).0 == 0 || width(ch) != width('M'))
    {
        return Err(crate::i18n::tr(
            "Choose a monospace font with Latin letters",
        ));
    }
    Ok(bytes)
}

fn install_fonts(ctx: &Context, custom: Option<Vec<u8>>) {
    let dir = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    for (family, names) in [
        (
            FontFamily::Monospace,
            &["CascadiaMono.ttf", "consola.ttf"][..],
        ),
        (FontFamily::Proportional, &["segoeui.ttf"][..]),
    ] {
        for &name in names {
            if let Ok(bytes) = fs::read(dir.join(name)) {
                fonts
                    .font_data
                    .insert(name.into(), egui::FontData::from_owned(bytes).into());
                fonts
                    .families
                    .get_mut(&family)
                    .unwrap()
                    .insert(0, name.into());
                break;
            }
        }
    }
    let family = FontFamily::Name("Consolas".into());
    let mut mono = fonts.families[&FontFamily::Monospace].clone();
    if let Ok(data) = fs::read(dir.join("consola.ttf")) {
        fonts.font_data.insert(
            "consola.ttf".into(),
            egui::FontData::from_owned(data).into(),
        );
        mono.insert(0, "consola.ttf".into());
    }
    fonts.families.insert(family, mono);
    let mut fallback = fonts.families[&FontFamily::Monospace].clone();
    if let Some(bytes) = custom {
        fonts
            .font_data
            .insert("Custom".into(), egui::FontData::from_owned(bytes).into());
        fallback.insert(0, "Custom".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("Custom".into()), fallback);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, PointerButton, Pos2, RawInput};

    fn render(ctx: &Context, app: &mut Velox, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 620.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
    }

    fn click(ctx: &Context, app: &mut Velox, pos: Pos2) {
        for pressed in [true, false] {
            render(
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
        for _ in 0..15 {
            render(ctx, app, vec![]);
        }
    }

    #[test]
    #[cfg(windows)]
    fn drag_preserves_live_sessions_and_group_close_is_confirmed() {
        use std::sync::Arc;
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse(""));
        let cmd = app.profiles.iter().position(|p| p.name == "CMD").unwrap();
        app.profiles[cmd].args = &["/d"];
        app.open(&ctx, cmd, None);
        let first = app.tabs[0].pane().session.parser.clone();
        app.open(&ctx, cmd, None);
        let second = app.tabs[1].pane().session.parser.clone();
        for _ in 0..15 {
            render(&ctx, &mut app, vec![]);
        }
        let drag = |app: &mut Velox, from: Pos2, to: Pos2| {
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(
                &ctx,
                app,
                vec![Event::PointerMoved(from), button(from, true)],
            );
            render(&ctx, app, vec![Event::PointerMoved(from + vec2(12., 0.))]);
            render(&ctx, app, vec![Event::PointerMoved(to)]);
            assert!(app.drag.source.is_some());
            render(&ctx, app, vec![button(to, false)]);
            for _ in 0..15 {
                render(&ctx, app, vec![]);
            }
        };
        drag(&mut app, pos2(260., 24.), pos2(32., 320.));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].mode, Layout::Columns);
        assert!(Arc::ptr_eq(&second, &app.tabs[0].panes[0].session.parser));
        assert!(Arc::ptr_eq(&first, &app.tabs[0].panes[1].session.parser));
        click(&ctx, &mut app, pos2(406., 101.));
        assert_eq!(app.tabs.len(), 2);
        assert!(Arc::ptr_eq(&second, &app.tabs[1].pane().session.parser));
        drag(&mut app, pos2(260., 24.), pos2(95., 24.));
        assert_eq!(app.tabs[0].mode, Layout::Stack);
        assert_eq!(app.tabs[0].panes.len(), 2);
        click(&ctx, &mut app, pos2(193., 24.));
        assert!(app.panel == Some(Panel::CloseGroup));
        click(&ctx, &mut app, pos2(437., 355.));
        assert!(app.panel.is_none());
        assert_eq!(app.tabs[0].panes.len(), 2);
        click(&ctx, &mut app, pos2(143., 66.));
        assert_eq!(app.tabs[0].panes.len(), 1);
        assert!(Arc::ptr_eq(&second, &app.tabs[0].pane().session.parser));
    }

    #[test]
    fn rebound_shortcut_dispatches_and_duplicate_is_rejected() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("key.Find=Ctrl+Shift+Y"));
        let press = |key| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl: true,
                shift: true,
                ..Modifiers::NONE
            },
        };
        render(&ctx, &mut app, vec![press(Key::F)]);
        assert!(app.panel.is_none());
        render(&ctx, &mut app, vec![press(Key::Y)]);
        assert!(app.panel == Some(Panel::Find));
        app.panel = Some(Panel::Settings);
        app.page = Page::Keys;
        app.capture = Some(Action::Close);
        render(&ctx, &mut app, vec![press(Key::Y)]);
        assert!(!app.key_error.is_empty());
        assert_eq!(
            app.settings.keys.get(Action::Close),
            Some(Action::Close.default_chord())
        );
    }

    #[test]
    #[cfg(windows)]
    fn group_layouts_preserve_tabs_and_custom_titles() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse(""));
        let cmd = app.profiles.iter().position(|p| p.name == "CMD").unwrap();
        app.profiles[cmd].args = &["/d"];
        for i in 0..4 {
            app.open(&ctx, cmd, None);
            app.tabs[i].panes[0].title = format!("shell-{i}");
        }
        app.select(0);
        app.join_next(&ctx, true);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].panes.len(), 4);
        assert_eq!(app.tabs[0].mode, Layout::Grid);
        for style in 0..3 {
            app.settings.tab_style = style;
            for (mode, _, _) in Layout::MODES {
                app.tabs[0].mode = mode;
                app.tabs[0].focus = 3;
                render(&ctx, &mut app, vec![]);
            }
        }
        app.ungroup();
        assert_eq!(app.current, 3);
        assert_eq!(app.tabs.len(), 4);
        for (i, tab) in app.tabs.iter().enumerate() {
            assert_eq!(tab.title(), format!("shell-{i}"));
        }
    }

    #[test]
    fn custom_font_validation_and_settings() {
        let fonts = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("Fonts");
        let path = fonts.join("consola.ttf");
        assert!(load_font(path.to_str().unwrap()).is_ok());
        assert!(load_font(fonts.join("arial.ttf").to_str().unwrap()).is_err());
        assert!(load_font("Cargo.toml").is_err());
    }

    #[test]
    fn interactive_hint_accepts_without_enter() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("profile=CMD\nhints=true"));
        let id = app.default_profile();
        app.profiles[id].args = &["/d"];
        app.open(&ctx, id, None);
        render(&ctx, &mut app, vec![]);
        let wait = |app: &mut Velox, text: &str| {
            for _ in 0..200 {
                if app
                    .active()
                    .unwrap()
                    .session
                    .parser
                    .lock()
                    .unwrap()
                    .screen()
                    .contents()
                    .contains(text)
                {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            panic!("missing {text}");
        };
        wait(&mut app, ">");
        render(&ctx, &mut app, vec![Event::Text("git st".into())]);
        wait(&mut app, "git st");
        render(&ctx, &mut app, vec![]);
        assert_eq!(app.active().unwrap().hint.as_ref().unwrap().suffix, "atus");
        render(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        wait(&mut app, "git status");
        let p = app.active().unwrap().session.parser.lock().unwrap();
        assert!(p.screen().contents().ends_with("git status"));
    }

    #[test]
    fn window_controls_and_wheel_adjust_transparency() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("motion=false"));
        let wheel = |y| Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0., y),
            modifiers: Modifiers {
                ctrl: true,
                shift: true,
                ..Modifiers::NONE
            },
        };
        render(&ctx, &mut app, vec![wheel(-1.)]);
        assert_eq!(app.settings.transparency, 5);
        render(&ctx, &mut app, vec![wheel(1.), wheel(1.)]);
        assert_eq!(app.settings.transparency, 0);
        click(&ctx, &mut app, pos2(740., 24.));
        click(&ctx, &mut app, pos2(635., 128.));
        assert!(app.page == Page::Window);
        click(&ctx, &mut app, pos2(718., 269.));
        assert_eq!(app.settings.transparency, 35);
        click(&ctx, &mut app, pos2(850., 307.));
        assert!(app.settings.separate_inactive);
        render(&ctx, &mut app, vec![wheel(-1.)]);
        assert_eq!(app.settings.transparency, 35);
    }

    #[test]
    fn command_palette_search_and_execute() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("motion=false"));
        render(&ctx, &mut app, vec![]);
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        render(
            &ctx,
            &mut app,
            vec![key(
                Key::K,
                Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::NONE
                },
            )],
        );
        render(&ctx, &mut app, vec![]);
        assert!(app.panel == Some(Panel::Commands));
        render(&ctx, &mut app, vec![Event::Text("прозрачность".into())]);
        assert_eq!(app.command_query, "прозрачность");
        render(&ctx, &mut app, vec![key(Key::Enter, Modifiers::NONE)]);
        assert!(app.panel == Some(Panel::Settings) && app.page == Page::Window);
    }

    #[test]
    fn settings_navigation_and_paste_cancel() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse(""));
        render(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(740., 24.));
        assert!(app.panel == Some(Panel::Settings));
        click(&ctx, &mut app, pos2(785., 128.));
        assert!(app.page == Page::Keys);
        click(&ctx, &mut app, pos2(120., 200.));
        assert!(app.panel.is_none());
        render(&ctx, &mut app, vec![Event::Paste("line 1\nline 2".into())]);
        for _ in 0..15 {
            render(&ctx, &mut app, vec![]);
        }
        assert!(app.panel == Some(Panel::Paste));
        click(&ctx, &mut app, pos2(490., 404.));
        assert!(app.panel.is_none() && app.pending.is_empty());
    }
}
