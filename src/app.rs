mod browser;
mod commands;
pub(crate) mod desktop;
mod notices;
mod spaces;
mod studio;
mod workspace;
use crate::{
    keys::{Action, Chord},
    palette,
};
use workspace::{Drag, Layout, Source};
mod chrome;
mod geometry;
#[cfg(test)]
mod interaction_tests;
mod panels;
mod tab_menu;
mod tabs;
mod targets;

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
    color: Option<usize>,
    expanded: bool,
    pinned: bool,
    collapsed: bool,
    zoomed: bool,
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
            color: None,
            expanded: false,
            pinned: false,
            collapsed: false,
            zoomed: false,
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
    Suggestions,
    Workspaces,
    Commands,
    Profiles,
    Settings,
    Quick,
    Find,
    Paste,
    Layout,
    CloseGroup,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    #[default]
    General,
    Text,
    Input,
    Window,
    Colors,
    Keys,
    Updates,
}

pub struct Velox {
    studio: studio::Studio,
    spaces: spaces::Spaces,
    new_window: Option<desktop::NewWindow>,
    startup_dir: Option<PathBuf>,
    multiple_windows: bool,
    updates: crate::updates::Updates,
    installer: crate::updates::Installer,
    restarting: Option<crate::updates::restart::Swap>,
    resume: Option<crate::updates::restart::Resume>,
    update_exit: bool,
    notice: Option<notices::Notice>,
    settings_open: bool,
    strip: tabs::Strip,
    focus_mode: bool,
    settings_query: String,
    command_query: String,
    command_index: usize,
    command_rows: usize,
    completion_key: Option<Key>,
    window: crate::window::Window,
    save_at: Option<std::time::Instant>,
    next_id: u64,
    page: Page,
    capture: Option<Action>,
    key_error: String,
    swatch: panels::Swatch,
    hex: String,
    previous: Option<u64>,
    drag: Drag,
    closing: Option<Vec<u64>>,
    close_approved: bool,
    group_name: String,

    menu_x: f32,
    profiles: Vec<Profile>,
    settings: Settings,
    tabs: Vec<Tab>,
    current: usize,
    panel: Option<Panel>,
    search: crate::search::Search,
    pending: String,
    error: Option<String>,
}

impl Velox {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        folder_launch: bool,
        resume: Option<crate::updates::restart::Resume>,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_theme(egui::Theme::Dark);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut app = Self::empty(Settings::load());
        app.resume = resume;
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
        // The first pass has the real DPI, font metrics and client area. Some
        // console applications read the size only once, as soon as they start.
        app.spaces.defer_start(folder_launch);
        app
    }

    fn empty(settings: Settings) -> Self {
        Self {
            studio: Default::default(),
            spaces: Default::default(),
            new_window: None,
            startup_dir: None,
            multiple_windows: false,
            updates: Default::default(),
            installer: Default::default(),
            restarting: None,
            resume: None,
            update_exit: false,
            notice: None,
            settings_open: false,
            strip: tabs::Strip::default(),
            focus_mode: false,
            settings_query: String::new(),
            command_query: String::new(),
            command_index: 0,
            command_rows: 9,
            completion_key: None,
            window: Default::default(),
            save_at: None,
            next_id: 0,
            page: Page::General,
            capture: None,
            key_error: String::new(),
            swatch: panels::Swatch::Terminal(palette::BACKGROUND),
            hex: String::new(),
            previous: None,
            drag: Drag::default(),
            closing: None,
            close_approved: false,
            group_name: String::new(),
            menu_x: 16.,
            profiles: config::profiles(),
            settings,
            tabs: vec![],
            current: 0,
            panel: None,
            pending: String::new(),
            search: Default::default(),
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

    fn open(&mut self, ctx: &Context, index: usize, split: Option<Layout>) {
        self.strip.marked.clear();
        self.panel = None;
        let Some(profile) = self.profiles.get(index).cloned() else {
            self.error = Some(crate::i18n::tr("No Windows shells found").into());
            return;
        };
        let directory = self
            .active()
            .and_then(|p| p.session.directory.clone())
            .filter(|dir| crate::project::local(dir) && dir.is_dir())
            .or_else(|| self.startup_dir.clone());
        let viewport = self.launch_viewport(ctx);
        let size = match (split, self.tabs.get(self.current)) {
            (Some(mode), Some(tab)) => {
                let i = tab.panes.len();
                viewport.size(mode, i + 1, i, 0.5)
            }
            _ => viewport.size(Layout::Stack, 1, 0, 0.5),
        };
        let result = if directory.is_some() {
            Session::open_in(profile, ctx, size, directory)
        } else {
            Session::open(profile, ctx, size)
        };
        match result {
            Ok(session) => {
                self.error = None;
                let pane = Pane::new(session);
                if let (Some(mode), Some(tab)) = (split, self.tabs.get_mut(self.current)) {
                    tab.zoomed = false;
                    tab.panes.push(pane);
                    tab.mode = mode;
                    tab.focus = tab.panes.len() - 1;
                    tab.ratio = 0.5;
                    return;
                }
                self.previous = self.tabs.get(self.current).map(|t| t.id);
                self.next_id += 1;
                let tab = Tab::single(self.next_id, pane);
                if self.settings.open_beside && self.current + 1 < self.tabs.len() {
                    self.current += 1;
                    self.insert_tab(self.current, tab);
                    self.sort_pins();
                } else {
                    self.current = self.tabs.len();
                    self.tabs.push(tab);
                }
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
        let mode = if stacked {
            Layout::Rows
        } else {
            Layout::Columns
        };
        self.open(ctx, index, Some(mode));
    }

    fn close(&mut self, ctx: &Context, index: usize, only_pane: bool) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        if tab.pinned && (!only_pane || !tab.group()) {
            return;
        }
        if tab.group() {
            if only_pane {
                let focus = tab.focus;
                self.close_member(ctx, focus);
            } else {
                self.closing = Some(vec![tab.id]);
                self.panel = Some(Panel::CloseGroup);
            }
            return;
        }
        self.remove_tab(ctx, index);
    }

    fn remove_tab(&mut self, ctx: &Context, index: usize) {
        if self.tabs.len() == 1 && self.protect_editor(ctx) {
            return;
        }
        self.strip.marked.retain(|&id| id != self.tabs[index].id);
        let previous = (self.settings.return_previous && index == self.current)
            .then_some(self.previous)
            .flatten();
        self.spaces.remember(&self.tabs[index], None);
        self.take_tab(index);
        if self.current > index || self.current >= self.tabs.len() {
            self.current = self.current.saturating_sub(1);
        }
        if let Some(i) = previous.and_then(|id| self.tabs.iter().position(|t| t.id == id)) {
            self.current = i;
        }
        if self.tabs.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.panel != Some(Panel::Settings) {
            self.panel = None;
        }
    }

    fn running(&self) -> usize {
        self.tabs
            .iter()
            .flat_map(|tab| &tab.panes)
            .filter(|pane| pane.session.status.lock().unwrap().is_none())
            .count()
    }

    fn request_close(&mut self, ctx: &Context) -> bool {
        if self.protect_editor(ctx) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return false;
        }
        if !self.close_approved && self.settings.confirm_exit && self.running() > 1 {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = None;
            self.panel = Some(Panel::CloseGroup);
            self.capture = None;
            self.drag.source = None;
            ctx.request_repaint();
            return false;
        }
        if let Err(e) = self.save_session() {
            self.error = Some(e.to_string());
            self.spaces.failed_restore = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.request_repaint();
            return false;
        }
        true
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

    fn close_settings(&mut self) {
        self.window.pending_import = None;
        self.settings_open = false;
        self.strip.reset_settings();
        self.settings_query.clear();
        self.capture = None;
        self.key_error.clear();
        if self.panel == Some(Panel::Settings) {
            self.panel = None;
        }
    }

    fn toggle(&mut self, panel: Panel) {
        if panel == Panel::Settings {
            if self.panel == Some(panel) {
                self.close_settings();
                return;
            }
            self.strip.marked.clear();
            self.settings_open = true;
        }
        if panel == Panel::Workspaces {
            self.error = self.spaces.refresh().err().map(|e| e.to_string());
        }
        if matches!(panel, Panel::Commands | Panel::Suggestions) {
            self.command_query.clear();
            self.command_index = 0;
            self.command_rows = if panel == Panel::Suggestions { 1 } else { 9 };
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
            self.search.reset();
        }
    }

    fn paste_image(&mut self, ctx: &Context, to_editor: bool) {
        if let Some(doc) = self.studio.image_target(ctx).filter(|_| to_editor) {
            match crate::images::paste_document(doc) {
                Ok(text) => ctx.input_mut(|i| i.events.push(Event::Paste(text))),
                Err(e) => self.error = Some(e.to_string()),
            }
        } else if let Some(pane) = self.active() {
            match crate::images::Picture::from_clipboard(ctx)
                .and_then(|pic| pane.attachments.add(pic, &pane.session))
            {
                Ok(Some(encoded)) => pane.send(encoded),
                Ok(None) => ctx.request_repaint(),
                Err(e) => self.error = Some(e.to_string()),
            }
        }
    }

    fn insert_pictures(&mut self) {
        if let Some(pane) = self.active() {
            match pane.attachments.insert(pane.session.profile.name) {
                Ok(text) => self.paste(&text),
                Err(e) => self.error = Some(e.to_string()),
            }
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
            let data = input::paste(text, bracketed);
            if !pane.replace_input(&data) {
                pane.send(data);
            }
        }
    }

    fn render(&mut self, ctx: &Context) {
        let screen = ctx.screen_rect();
        if screen.width() < 480. || screen.height() < 280. {
            return;
        }
        self.poll_workspace(ctx);
        self.poll_commands(ctx);
        self.poll_timeline();
        self.keyboard(ctx);
        if self.panel != Some(Panel::Find) {
            self.search.reset();
        }
        self.drag.slots.clear();
        self.drag.members.clear();
        let theme = Theme::animated(ctx, &self.settings);
        let colors = self.settings.colors.colors();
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
            style.visuals.widgets.hovered.fg_stroke.color = theme.text;
            style.visuals.widgets.active.fg_stroke.color = theme.on_accent();
            style.visuals.widgets.open.fg_stroke.color = theme.text;
            style.visuals.widgets.noninteractive.fg_stroke.color = theme.text;
            style.visuals.widgets.inactive.weak_bg_fill = theme.active;
            style.visuals.widgets.hovered.weak_bg_fill = style.visuals.widgets.hovered.bg_fill;
            style.visuals.widgets.active.weak_bg_fill = theme.accent;
            style.visuals.window_stroke = Stroke::new(1_f32, theme.line());
            style.visuals.selection.bg_fill = crate::ui::mix(theme.base, theme.accent, 0.35);
            style.visuals.selection.stroke = Stroke::new(1_f32, theme.accent_text);
            style.animation_time = if theme.motion { 0.12 } else { 0. };
        });
        let locked = matches!(self.panel, Some(Panel::Paste | Panel::CloseGroup));
        let frame = egui::Frame::NONE.fill(theme.panel);
        let focus = self.focus_mode && self.panel != Some(Panel::Settings);
        if !focus {
            egui::TopBottomPanel::top(egui::Id::new(("tabs", ctx.viewport_id())))
                .show_separator_line(false)
                .exact_height(chrome::HEADER)
                .frame(frame)
                .show(ctx, |ui| {
                    if locked {
                        ui.disable();
                    }
                    self.header(ui, ctx, theme);
                });
            egui::TopBottomPanel::bottom(egui::Id::new(("status", ctx.viewport_id())))
                .show_separator_line(false)
                .exact_height(chrome::FOOTER)
                .frame(frame)
                .show(ctx, |ui| {
                    if locked {
                        ui.disable();
                    }
                    if self.panel == Some(Panel::Settings)
                        && self.error.is_none()
                        && !self.spaces.loading()
                    {
                        self.settings_footer(ui, theme);
                    } else {
                        self.footer(ui, theme);
                    }
                });
            if self.settings.tab_style == 2 {
                let side = if self.settings.sidebar_right {
                    egui::SidePanel::right(egui::Id::new(("sidebar-right", ctx.viewport_id())))
                } else {
                    egui::SidePanel::left(egui::Id::new(("sidebar", ctx.viewport_id())))
                };
                side.exact_width(chrome::sidebar_width(screen, &self.settings))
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
        }
        if self.panel.is_none() && self.active().is_some_and(|p| p.attachments.pending()) {
            let bar =
                egui::TopBottomPanel::bottom(egui::Id::new(("attachments", ctx.viewport_id())))
                    .frame(egui::Frame::NONE.fill(theme.surface()).inner_margin(6))
                    .show(ctx, |ui| {
                        self.active().is_some_and(|p| p.attachments.bar(ui, theme))
                    });
            if bar.inner {
                self.insert_pictures();
            }
        }
        if !focus && self.panel != Some(Panel::Settings) {
            self.studio_panel(ctx, theme);
        }
        let mut background = colors[palette::BACKGROUND];
        if !self.window.alpha_unavailable {
            background = self
                .settings
                .background(background, ctx.input(|i| i.focused));
        }
        if self.panel == Some(Panel::Settings) {
            background = C::TRANSPARENT;
        }
        let content = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(background))
            .show(ctx, |ui| {
                if self.panel == Some(Panel::Settings) {
                    ui.spacing_mut().item_spacing = vec2(0., 0.);
                    self.settings_ui(ui, ui.max_rect(), theme);
                    return;
                }
                if self.panel.is_some() && self.panel != Some(Panel::Find) {
                    ui.disable();
                }
                self.content(ui, theme, &colors);
                if focus && tab_menu::list_open(ctx) {
                    self.focus_tab_list(ui, theme);
                }
            })
            .response
            .rect;
        if focus && self.panel.is_none() {
            self.focus_control(ctx, theme);
        }
        self.drag_preview(ctx, content, theme);
        self.overlays(ctx, theme);
        self.show_notice(ctx, theme);
        self.visit(ctx);
        if self.panel != Some(Panel::Settings) {
            self.capture = None;
            self.key_error.clear();
        }
        if !locked {
            chrome::resize_edges(ctx);
        }
    }
}

impl Velox {
    fn update_window(&mut self, ctx: &Context, hwnd: isize, primary: bool) -> bool {
        if self.update_exit {
            return true;
        }
        if let Some(swap) = &mut self.restarting {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| ui.heading(crate::i18n::tr("Restarting Velox…")));
            });
            match swap.poll() {
                Some(Ok(())) => {
                    self.update_exit = true;
                    return true;
                }
                Some(Err(message)) => {
                    self.restarting = None;
                    self.installer.error = Some(message);
                }
                None => {}
            }
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(70));
            return false;
        }
        if crate::images::take(hwnd)
            && self.panel.is_none()
            && !ctx.memory(|m| m.any_popup_open())
            && !chrome::context_open(ctx)
            && self.drag.source.is_none()
            && (ctx.memory(|m| m.focused().is_none()) || self.studio.image_target(ctx).is_some())
        {
            self.paste_image(ctx, true);
        }
        self.render(ctx);
        if self.resume.is_some() && !self.spaces.loading() {
            let resume = self.resume.take().unwrap();
            if self.spaces.failed_restore || self.tabs.is_empty() || resume.ready().is_err() {
                self.update_exit = true;
                return true;
            }
            self.notice(crate::i18n::tr("Velox was updated"));
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.installer.cancel();
            if self.request_close(ctx) {
                return true;
            }
        }
        self.window.update(hwnd, ctx, &self.settings, primary);
        if self.panel != Some(Panel::Settings) || self.page != Page::Updates {
            self.installer.cancel();
        } else if let Some(bytes) = self.installer.poll(ctx) {
            match self.start_update(&bytes) {
                Ok(swap) => {
                    self.window.release_shortcut();
                    self.restarting = Some(swap);
                }
                Err(message) => self.installer.error = Some(message),
            }
            ctx.request_repaint();
        }
        use crate::window::Dialog;
        if let Some(kind) = self.window.dialog.take() {
            if let Some(path) = crate::window::file_dialog(hwnd, kind) {
                match kind {
                    Dialog::Export => {
                        self.error = self.settings.export(&path).err().map(|e| e.to_string());
                        if self.error.is_none() {
                            self.notice(crate::i18n::tr("Settings exported"));
                        }
                    }
                    Dialog::Import => match self.settings.import(&path) {
                        Ok(prefs) => {
                            self.window.pending_import = Some(prefs);
                            self.error = None;
                        }
                        Err(_) => {
                            self.error = Some(crate::i18n::tr("Invalid Velox settings file").into())
                        }
                    },
                    Dialog::Theme => match palette::import(&path) {
                        Ok(values) => {
                            self.settings.colors.overrides[palette::CUSTOM] = values;
                            self.settings.colors.preset = palette::CUSTOM;
                            self.window.theme_error = None;
                            self.swatch = panels::Swatch::Terminal(palette::BACKGROUND);
                            self.hex.clear();
                            Velox::save(self);
                        }
                        Err(msg) => self.window.theme_error = Some(msg),
                    },
                    Dialog::Font => match load_font(&path) {
                        Ok(bytes) => {
                            install_fonts(ctx, Some(bytes));
                            self.settings.custom_font = path;
                            self.settings.face = 2;
                            self.window.font_error = None;
                            Velox::save(self);
                        }
                        Err(message) => self.window.font_error = Some(message),
                    },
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
        false
    }

    fn flush_settings(&mut self) {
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
fn test_context() -> Context {
    let ctx = Context::default();
    // Headless tests can open sessions before their first rendered frame.
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900., 620.))),
        ..Default::default()
    };
    let _ = ctx.run(input, |_| {});
    ctx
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
        let ctx = test_context();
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
        click(&ctx, &mut app, pos2(406., 65.));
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
        let ctx = test_context();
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
        let ctx = test_context();
        let mut app = Velox::empty(Settings::parse("profile=CMD\nhints=true"));
        let id = app.default_profile();
        app.profiles[id].args = &["/d"];
        app.open(&ctx, id, None);
        render(&ctx, &mut app, vec![]);
        let wait = |app: &mut Velox, expected: &str| {
            let session = &app.active().unwrap().session;
            for _ in 0..250 {
                if crate::hints::prompt(session.parser.lock().unwrap().screen(), "CMD")
                    .is_some_and(|p| p.prefix == expected)
                {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            panic!("missing CMD input {expected:?}");
        };
        let tap = |key, modifiers| {
            [true, false]
                .map(|pressed| Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                })
                .to_vec()
        };

        wait(&mut app, "");
        render(&ctx, &mut app, vec![Event::Text("git st".into())]);
        wait(&mut app, "git st");
        render(&ctx, &mut app, vec![]);
        assert_eq!(app.active().unwrap().hint.as_ref().unwrap().suffix, "atus");
        render(&ctx, &mut app, tap(Key::ArrowRight, Modifiers::NONE));
        wait(&mut app, "git status");

        for (filter, accept, expected) in [
            ("diff", Key::Enter, "git diff"),
            ("ыефегы", Key::Tab, "git status"),
        ] {
            app.active().unwrap().send(vec![27]);
            wait(&mut app, "");
            render(&ctx, &mut app, vec![Event::Text("gi".into())]);
            wait(&mut app, "gi");
            render(&ctx, &mut app, vec![]);
            render(&ctx, &mut app, tap(Key::ArrowRight, Modifiers::CTRL));
            wait(&mut app, "git ");
            render(&ctx, &mut app, tap(Key::Space, Modifiers::CTRL));
            render(&ctx, &mut app, vec![]);
            assert!(app.panel == Some(Panel::Suggestions));
            render(&ctx, &mut app, vec![Event::Text(filter.into())]);
            assert_eq!(app.command_query, filter);
            let mut keys = tap(accept, Modifiers::NONE);
            let release = keys.pop().unwrap();
            render(&ctx, &mut app, keys.clone());
            assert!(app.panel.is_none());
            wait(&mut app, expected);
            assert_eq!(app.completion_key, Some(accept));
            render(&ctx, &mut app, keys);
            assert_eq!(app.completion_key, Some(accept));
            render(&ctx, &mut app, vec![release]);
            assert!(app.completion_key.is_none());
            wait(&mut app, expected);
        }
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
        click(&ctx, &mut app, pos2(104., 289.));
        assert!(app.page == Page::Window);
        click(&ctx, &mut app, pos2(634., 214.));
        assert_eq!(app.settings.transparency, 35);
        click(&ctx, &mut app, pos2(817., 253.));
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

    #[cfg(windows)]
    #[test]
    fn splits_inherit_directory_and_reopen_without_disturbing_other_panes() {
        let ctx = test_context();
        let mut app = Velox::empty(Settings::parse("profile=CMD\nmotion=false"));
        let id = app.default_profile();
        app.profiles[id].args = &["/d"];
        app.spaces.defer_start(true);
        render(&ctx, &mut app, vec![]);
        let original = app.tabs[0].pane().session.parser.clone();
        let expected = std::env::current_dir().unwrap().join("src");
        app.active().unwrap().send("cd src\r");
        for _ in 0..250 {
            render(&ctx, &mut app, vec![]);
            if app.tabs[0].pane().session.directory.as_ref() == Some(&expected) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            app.tabs[0].pane().session.directory.as_ref(),
            Some(&expected)
        );
        app.split(&ctx, false);
        assert_eq!(
            app.tabs[0].pane().session.directory.as_ref(),
            Some(&expected)
        );
        app.perform(&ctx, Action::ZoomPane, None);
        assert!(app.tabs[0].zoomed);
        app.request_close(&ctx);
        assert!(app.panel == Some(Panel::CloseGroup) && app.closing.is_none());
        app.panel = None;
        app.active().unwrap().title = "Test".into();
        app.close_member(&ctx, 1);
        assert!(!app.tabs[0].zoomed);
        app.reopen(&ctx);
        for _ in 0..250 {
            app.poll_workspace(&ctx);
            if !app.spaces.loading() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(app.tabs.len(), 2, "{:?}", app.error);
        assert_eq!(app.tabs[1].pane().label(), "Test");
        assert!(std::sync::Arc::ptr_eq(
            &original,
            &app.tabs[0].pane().session.parser
        ));
    }

    #[cfg(windows)]
    #[test]
    fn explorer_drop_inserts_into_target_pane_without_executing() {
        let ctx = test_context();
        let mut app = Velox::empty(Settings::parse("profile=CMD\nmotion=false"));
        let id = app.default_profile();
        app.profiles[id].args = &["/d"];
        app.open(&ctx, id, None);
        app.split(&ctx, false);
        render(&ctx, &mut app, vec![]);
        let contents = |app: &Velox, i: usize| {
            app.tabs[0].panes[i]
                .session
                .parser
                .lock()
                .unwrap()
                .screen()
                .contents()
        };
        for _ in 0..250 {
            if contents(&app, 0).contains('>') && contents(&app, 1).contains('>') {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 620.))),
            events: vec![Event::PointerMoved(pos2(120., 200.))],
            dropped_files: vec![egui::DroppedFile {
                path: Some(PathBuf::from(r"D:\a b.txt")),
                ..Default::default()
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.render(ctx));
        assert_eq!(app.tabs[0].focus, 0);
        for _ in 0..250 {
            if contents(&app, 0).ends_with(r#""D:\a b.txt""#) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(contents(&app, 0).ends_with(r#""D:\a b.txt""#));
        assert!(!contents(&app, 1).contains("a b.txt"));
    }

    #[test]
    fn compact_settings_and_search_cover_all_sections() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("motion=false"));
        app.toggle(Panel::Settings);
        for page in [
            Page::General,
            Page::Colors,
            Page::Input,
            Page::Window,
            Page::Text,
            Page::Keys,
            Page::Updates,
        ] {
            app.page = page;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(540., 320.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.render(ctx));
        }
        render(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(106., 118.));
        render(&ctx, &mut app, vec![Event::Text("шрифт".into())]);
        assert!(app.page == Page::Text);
    }

    #[test]
    fn settings_are_a_single_tab_and_focus_mode_preserves_sessions() {
        let ctx = test_context();
        let mut app = Velox::empty(Settings::parse("motion=false"));
        let cmd = app.profiles.iter().position(|p| p.name == "CMD").unwrap();
        app.profiles[cmd].args = &["/d"];
        app.open(&ctx, cmd, None);
        app.open(&ctx, cmd, None);
        let id = app.tabs[1].id;
        app.perform(&ctx, Action::PinTab, None);
        assert!(app.tabs[0].pinned && app.tabs[0].id == id && app.current == 0);
        app.perform(&ctx, Action::Close, None);
        assert_eq!(app.tabs.len(), 2);
        app.perform(&ctx, Action::Settings, None);
        app.page = Page::Colors;
        app.perform(&ctx, Action::Next, None);
        assert!(app.settings_open && app.panel.is_none() && app.current == 0);
        app.perform(&ctx, Action::Prev, None);
        assert!(app.panel == Some(Panel::Settings) && app.page == Page::Colors);
        app.perform(&ctx, Action::Close, None);
        assert!(!app.settings_open && app.tabs.len() == 2);
        app.split(&ctx, false);
        app.perform(&ctx, Action::Focus, None);
        render(&ctx, &mut app, vec![]);
        assert!(app.focus_mode);
        render(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(!app.focus_mode && !app.tabs[0].zoomed && app.tabs[0].panes.len() == 2);
        app.settings.tab_style = 2;
        render(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(15., 101.));
        assert!(app.tabs[0].collapsed);
    }

    #[test]
    fn context_menu_owns_keyboard_until_escape() {
        let ctx = test_context();
        let mut app = Velox::empty(Settings::parse("profile=CMD\nmotion=false"));
        let cmd = app.default_profile();
        app.profiles[cmd].args = &["/d"];
        app.open(&ctx, cmd, None);
        render(&ctx, &mut app, vec![]);
        let pos = pos2(55., 24.);
        for pressed in [true, false] {
            render(
                &ctx,
                &mut app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        let key = |key, modifiers| Event::Key {
            key,
            modifiers,
            physical_key: None,
            pressed: true,
            repeat: false,
        };
        render(
            &ctx,
            &mut app,
            vec![key(Key::W, Modifiers::CTRL | Modifiers::SHIFT)],
        );
        assert_eq!(app.tabs.len(), 1);
        render(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
        render(&ctx, &mut app, vec![key(Key::Comma, Modifiers::CTRL)]);
        assert!(app.panel == Some(Panel::Settings));
    }

    #[test]
    fn updates_are_opt_in_and_release_buttons_only_request_browser_downloads() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse("motion=false"));
        app.toggle(Panel::Settings);
        render(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(99., 413.));
        assert!(app.page == Page::Updates);
        assert!(
            app.updates.latest.is_none() && !app.updates.checking() && app.updates.error.is_none()
        );
        let base = concat!(
            "https://github.com/GRSdzn/velox-terminal/releases/download/v1.2.3/",
            "velox-terminal-1.2.3-windows-x64-"
        );
        app.updates.latest = Some(crate::updates::Release {
            tag: "v1.2.3".into(),
            comparison: std::cmp::Ordering::Greater,
            notes: "## Changes\n- Test release".into(),
            setup: Some(format!("{base}setup.exe")),
            portable: Some(format!("{base}portable.zip")),
            package: None,
        });
        render(&ctx, &mut app, vec![]);
        for (x, name) in [(380., "setup.exe"), (720., "portable.zip")] {
            let pos = pos2(x, 271.);
            let mut urls = vec![];
            for pressed in [true, false] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 620.))),
                    events: vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                };
                let out = ctx.run(input, |ctx| app.render(ctx));
                for cmd in out.platform_output.commands {
                    if let egui::OutputCommand::OpenUrl(link) = cmd {
                        urls.push(link.url);
                    }
                }
            }
            assert_eq!(urls, vec![format!("{base}{name}")]);
        }
        assert!(app.updates.available() && !app.updates.checking());
    }

    #[test]
    fn settings_navigation_and_paste_cancel() {
        let ctx = Context::default();
        let mut app = Velox::empty(Settings::parse(""));
        render(&ctx, &mut app, vec![]);
        click(&ctx, &mut app, pos2(740., 24.));
        assert!(app.panel == Some(Panel::Settings));
        click(&ctx, &mut app, pos2(101., 373.));
        assert!(app.page == Page::Keys);
        let close = app.drag.slots[0].1.right_center() - vec2(15., 0.);
        click(&ctx, &mut app, close);
        assert!(!app.settings_open);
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
