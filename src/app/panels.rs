use super::chrome::{FOOTER, HEADER};
use super::*;
use crate::ui::{badge, box_at, icon, label, mix, tool, Icon};
use egui::{Id, StrokeKind};

mod customization;
use customization::choices;

fn row(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
        .0
}

fn item(ui: &Ui, id: Id, rect: Rect, selected: bool, t: Theme) -> egui::Response {
    let hit = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if selected {
        mix(t.active, t.accent, 0.10)
    } else {
        t.active
    };
    ui.painter().rect_filled(
        rect,
        7.,
        fill.gamma_multiply(if selected { 1. } else { t.hover(&hit) }),
    );
    hit
}

fn caption(ui: &mut Ui, text: &str, t: Theme) {
    let r = row(ui, 32.);
    label(
        ui.painter(),
        r.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        text,
        12.5,
        t.muted,
    );
}

fn theme_tile(ui: &Ui, r: Rect, index: usize, name: &str, selected: bool, t: Theme) -> bool {
    let style = Theme::new(index);
    let hit = ui
        .interact(r, ui.id().with(("scheme", index)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let hover = t.hover(&hit);
    p.rect_filled(r, 8., mix(style.base, style.active, hover * 0.4));
    let frame = if selected {
        style.accent
    } else {
        mix(t.line(), t.muted, hover)
    };
    p.rect_stroke(
        r,
        8.,
        Stroke::new(if selected { 1.6_f32 } else { 1.0_f32 }, frame),
        StrokeKind::Inside,
    );
    let origin = r.min + vec2(12., 13.);
    for (x, y, w, c) in [
        (0., 0., 12., style.accent),
        (16., 0., 27., style.text),
        (0., 8., 33., style.muted),
        (37., 8., 13., style.accent),
        (0., 16., 20., style.muted),
    ] {
        p.rect_filled(Rect::from_min_size(origin + vec2(x, y), vec2(w, 3.)), 2., c);
    }
    label(
        p,
        r.left_bottom() + vec2(12., -17.),
        Align2::LEFT_CENTER,
        name,
        13.,
        style.text,
    );
    if selected {
        icon(
            p,
            Icon::Check,
            r.right_top() + vec2(-15., 16.),
            style.accent,
        );
    }
    hit.clicked()
}

impl Velox {
    pub(super) fn overlays(&mut self, ctx: &Context, t: Theme) {
        let screen = ctx.screen_rect();
        let intent = self.panel;
        for panel in [
            Panel::Commands,
            Panel::Profiles,
            Panel::Find,
            Panel::Settings,
            Panel::Paste,
            Panel::Layout,
            Panel::CloseGroup,
        ] {
            let id = Id::new(("popup", panel));
            let showing = intent == Some(panel);
            let f = t.fade(ctx, id.with("fade"), showing, 0.155);
            if f <= 0. && !showing {
                continue;
            }
            if !showing && (intent.is_some() || matches!(panel, Panel::Paste | Panel::CloseGroup)) {
                continue;
            }
            let space = screen.height() - HEADER - FOOTER - 16.;
            let (w, h) = match panel {
                Panel::Commands => (460., space.min(410.)),
                Panel::Settings => (416., space),
                Panel::Layout => (
                    362.,
                    space.min(if self.tabs.get(self.current).is_some_and(Tab::group) {
                        445.
                    } else {
                        331.
                    }),
                ),
                Panel::CloseGroup => (412., 166.),
                Panel::Profiles => (
                    296.,
                    (88. + self.profiles.len() as f32 * 36. + self.tabs.len() as f32 * 34.)
                        .min(space)
                        .min(468.),
                ),
                Panel::Find => (394., if self.missing { 80. } else { 54. }),
                Panel::Paste => (442., space.min(258.)),
            };
            let x = match panel {
                Panel::Profiles => self.menu_x.clamp(10., screen.width() - w - 10.),
                Panel::Paste | Panel::CloseGroup | Panel::Commands => (screen.width() - w) / 2.,
                _ => screen.right() - w - 10.,
            };
            let shift = 1. - f;
            let pos = match panel {
                Panel::Settings => pos2(x + shift * 23., HEADER + 8.),
                Panel::Paste | Panel::CloseGroup => {
                    pos2(x, screen.center().y - h / 2. + shift * 10.)
                }
                _ => pos2(x, HEADER + 8. - shift * 8.),
            };
            let rect = Rect::from_min_size(pos, vec2(w, h));
            if showing
                && !matches!(panel, Panel::Paste | Panel::CloseGroup)
                && ctx.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer.interact_pos().is_some_and(|p| {
                            p.y > HEADER && p.y < screen.bottom() - FOOTER && !rect.contains(p)
                        })
                })
            {
                self.panel = None;
            }
            if matches!(panel, Panel::Paste | Panel::CloseGroup)
                || (panel == Panel::Settings && self.page != Page::Window)
            {
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id.with("dim")));
                let dim = if matches!(panel, Panel::Paste | Panel::CloseGroup) {
                    screen
                } else {
                    box_at(
                        0.,
                        HEADER,
                        screen.width(),
                        screen.height() - HEADER - FOOTER,
                    )
                };
                p.rect_filled(
                    dim,
                    0.,
                    C::from_black_alpha(
                        (f * if matches!(panel, Panel::Paste | Panel::CloseGroup) {
                            120.
                        } else {
                            65.
                        }) as u8,
                    ),
                );
            }
            egui::Area::new(id)
                .fixed_pos(pos)
                .default_size(rect.size())
                .constrain(false)
                .order(egui::Order::Foreground)
                .movable(false)
                .fade_in(false)
                .interactable(showing)
                .show(ctx, |ui| {
                    ui.set_opacity(f);
                    ui.set_min_size(rect.size());
                    ui.set_max_size(rect.size());
                    if !showing {
                        ui.disable();
                    }
                    let r = Rect::from_min_size(ui.min_rect().min, rect.size());
                    let p = ui.painter();
                    for i in [3., 7., 13.] {
                        p.rect_filled(
                            r.translate(vec2(0., 4.)).expand(i),
                            14.,
                            C::from_black_alpha(20),
                        );
                    }
                    p.rect_filled(r, 12., t.surface());
                    p.rect_stroke(
                        r,
                        12.,
                        Stroke::new(1_f32, mix(t.line(), t.muted, 0.12)),
                        StrokeKind::Inside,
                    );
                    ui.spacing_mut().item_spacing = vec2(0., 0.);
                    match panel {
                        Panel::Commands => self.commands_ui(ui, r, t, showing),
                        Panel::Profiles => self.profiles_ui(ui, r, t),
                        Panel::Settings => self.settings_ui(ui, r, t),
                        Panel::Find => self.search_ui(ui, r, t, showing),
                        Panel::Paste => self.confirm_ui(ui, r, t),
                        Panel::Layout => self.layout_ui(ui, r, t),
                        Panel::CloseGroup => self.close_group_ui(ui, r, t),
                    }
                });
        }
        if self.panel != Some(Panel::Paste) {
            self.pending.clear();
        }
    }

    fn profiles_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        let mut list = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(9.)));
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut list, |ui| {
                caption(ui, crate::i18n::tr("New tab"), t);
                let default = self.default_profile();
                for i in 0..self.profiles.len() {
                    let profile = &self.profiles[i];
                    let r = row(ui, 36.);
                    let hit = item(ui, ui.id().with(("profile", i)), r, false, t);
                    let p = ui.painter();
                    badge(p, r.left_center() + vec2(18., 0.), profile, t.panel);
                    label(
                        p,
                        r.left_center() + vec2(38., 0.),
                        Align2::LEFT_CENTER,
                        profile.name,
                        14.,
                        t.text,
                    );
                    if i == default {
                        label(
                            p,
                            r.right_center() - vec2(10., 0.),
                            Align2::RIGHT_CENTER,
                            self.settings.keys.display(Action::New),
                            12.,
                            t.muted,
                        );
                    }
                    if hit.clicked() {
                        self.open(ui.ctx(), i, None);
                    }
                }
                if !self.tabs.is_empty() {
                    ui.add_space(4.);
                    let at = ui.cursor().min;
                    ui.painter().hline(
                        at.x..=at.x + ui.available_width(),
                        at.y,
                        Stroke::new(1_f32, t.line()),
                    );
                    caption(ui, crate::i18n::tr("Open tabs"), t);
                    let mut select = None;
                    for (i, tab) in self.tabs.iter().enumerate() {
                        let r = row(ui, 34.);
                        let hit = item(
                            ui,
                            ui.id().with(("switch", tab.id)),
                            r,
                            i == self.current,
                            t,
                        );
                        let p = ui.painter();
                        label(
                            p,
                            r.left_center() + vec2(18., 0.),
                            Align2::CENTER_CENTER,
                            i + 1,
                            12.,
                            t.muted,
                        );
                        label(
                            p,
                            r.left_center() + vec2(38., 0.),
                            Align2::LEFT_CENTER,
                            tab.title(),
                            13.5,
                            t.text,
                        );
                        if i == self.current {
                            icon(p, Icon::Check, r.right_center() - vec2(17., 0.), t.accent);
                        }
                        if hit.clicked() {
                            select = Some(i);
                        }
                    }
                    if let Some(i) = select {
                        self.select(i);
                    }
                }
            });
    }

    fn settings_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        let x = r.left() + 18.;
        let y = r.top();
        let width = r.width() - 36.;
        label(
            ui.painter(),
            pos2(x, y + 27.),
            Align2::LEFT_CENTER,
            crate::i18n::tr("Settings"),
            20.,
            t.text,
        );
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 45., y + 12., 30., 30.),
            Icon::Close,
            crate::i18n::tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
        }
        let bar = box_at(x, y + 54., width, 36.);
        ui.painter().rect_filled(bar, 8., t.panel);
        let half = width / 4.;
        let marker = t.tween(
            ui.ctx(),
            ui.id().with("segment"),
            self.page as usize as f32 * half,
        );
        ui.painter().rect_filled(
            box_at(x + marker, y + 54., half, 36.).shrink(3.),
            6.,
            t.active,
        );
        for (i, title) in [
            crate::i18n::tr("Appearance"),
            crate::i18n::tr("Window"),
            crate::i18n::tr("Colors"),
            crate::i18n::tr("Shortcuts"),
        ]
        .iter()
        .enumerate()
        {
            let rect = box_at(x + half * i as f32, y + 54., half, 36.);
            let resp = ui
                .interact(rect, ui.id().with(("section", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let ink = if self.page as usize == i {
                t.text
            } else {
                mix(t.muted, t.text, t.hover(&resp))
            };
            label(
                ui.painter(),
                rect.center(),
                Align2::CENTER_CENTER,
                title,
                13.,
                ink,
            );
            if resp.clicked() {
                self.page = [Page::Style, Page::Window, Page::Colors, Page::Keys][i];
                self.capture = None;
                self.key_error.clear();
                self.hex.clear();
            }
        }
        let bounds = box_at(x, y + 101., width, r.height() - 115.);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
        egui::ScrollArea::vertical()
            .id_salt(self.page)
            .auto_shrink(false)
            .show(&mut body, |ui| {
                if self.page == Page::Window {
                    self.window_ui(ui, t);
                    return;
                }
                if self.page == Page::Keys {
                    self.bindings_ui(ui, t);
                    return;
                }
                if self.page == Page::Colors {
                    self.palette_ui(ui, t);
                    return;
                }
                let mut dirty = false;
                caption(ui, crate::i18n::tr("Language"), t);
                let mut language = crate::i18n::language();
                if choices(
                    ui,
                    t,
                    "interface-language",
                    &crate::i18n::LANGUAGES,
                    &mut language,
                ) {
                    if crate::i18n::save(language).is_err() {
                        self.error = Some(crate::i18n::tr("Could not save language").into());
                    }

                    self.window.font_error = None;
                    self.window.theme_error = None;
                    self.key_error.clear();

                    dirty = true;
                    ui.ctx().request_repaint();
                }
                caption(ui, crate::i18n::tr("Color scheme"), t);
                let tiles = row(ui, 68.);
                let tile = (tiles.width() - 16.) / 3.;
                for (i, name) in [
                    crate::i18n::tr("Graphite"),
                    crate::i18n::tr("Dusk"),
                    crate::i18n::tr("Ocean"),
                ]
                .iter()
                .enumerate()
                {
                    let rect = box_at(
                        tiles.left() + i as f32 * (tile + 8.),
                        tiles.top(),
                        tile,
                        68.,
                    );
                    if theme_tile(ui, rect, i, name, self.settings.theme == i, t) {
                        self.settings.theme = i;
                        self.settings.colors.preset = i;
                        dirty = true;
                    }
                }
                ui.add_space(8.);
                caption(ui, crate::i18n::tr("Tab layout"), t);
                dirty |= choices(
                    ui,
                    t,
                    "tabs",
                    &[
                        crate::i18n::tr("Two levels"),
                        crate::i18n::tr("Compact"),
                        crate::i18n::tr("Left"),
                    ],
                    &mut self.settings.tab_style,
                );
                caption(ui, crate::i18n::tr("Font"), t);
                let fonts = ["Cascadia Mono", "Consolas", crate::i18n::tr("Custom font")];
                dirty |= choices(
                    ui,
                    t,
                    "font",
                    if self.settings.custom_font.is_empty() {
                        &fonts[..2]
                    } else {
                        &fonts
                    },
                    &mut self.settings.face,
                );
                ui.add_space(6.);
                let font_button = row(ui, 32.);
                let name = std::path::Path::new(&self.settings.custom_font)
                    .file_name()
                    .and_then(|n| n.to_str());
                let title = name.map_or_else(
                    || crate::i18n::tr("Choose a TTF or OTF font…").to_owned(),
                    |n| {
                        localized_format!(
                            "Change · {}…",
                            "Изменить · {}…",
                            "Cambiar · {}…",
                            n.chars().take(30).collect::<String>()
                        )
                    },
                );
                if customization::button(ui, font_button, &title, t, false) {
                    self.window.pick_font = true;
                }
                if let Some(msg) = self.window.font_error {
                    ui.colored_label(C::LIGHT_RED, msg);
                }
                let r = row(ui, 46.);
                label(
                    ui.painter(),
                    r.left_center() + vec2(4., 0.),
                    Align2::LEFT_CENTER,
                    crate::i18n::tr("Font size"),
                    14.,
                    t.text,
                );
                let control = box_at(r.right() - 114., r.top() + 6., 114., 34.);
                ui.painter().rect_filled(control, 8., t.panel);
                label(
                    ui.painter(),
                    control.center(),
                    Align2::CENTER_CENTER,
                    format!("{:.0} px", self.settings.font),
                    13.,
                    t.text,
                );
                for (i, glyph, tip, delta) in [
                    (0, Icon::Minus, crate::i18n::tr("Decrease"), -1.),
                    (1, Icon::Plus, crate::i18n::tr("Increase"), 1.),
                ] {
                    let b = box_at(
                        control.left() + 2. + i as f32 * 80.,
                        control.top() + 2.,
                        30.,
                        30.,
                    );
                    if tool(ui, ui.id().with(("size", i)), b, glyph, tip, false, t).clicked() {
                        self.settings.font = (self.settings.font + delta).clamp(10., 32.);
                        dirty = true;
                    }
                }
                caption(ui, crate::i18n::tr("Cursor"), t);
                dirty |= choices(
                    ui,
                    t,
                    "cursor",
                    &[
                        crate::i18n::tr("Bar"),
                        crate::i18n::tr("Underline"),
                        crate::i18n::tr("Block"),
                    ],
                    &mut self.settings.cursor,
                );
                let mut spacing = self.settings.spacing;
                let space = row(ui, 42.);
                label(
                    ui.painter(),
                    space.left_center() + vec2(4., 0.),
                    Align2::LEFT_CENTER,
                    crate::i18n::tr("Line spacing"),
                    13.,
                    t.text,
                );
                let s = ui.put(
                    box_at(space.right() - 163., space.top() + 6., 163., 30.),
                    egui::Slider::new(&mut spacing, 0..=10).suffix(" px"),
                );
                if s.changed() {
                    self.settings.spacing = spacing;
                    dirty = true;
                }
                dirty |= customization::switch(
                    ui,
                    t,
                    crate::i18n::tr("Smooth transitions"),
                    &mut self.settings.motion,
                );
                ui.add_space(9.);
                let at = ui.cursor().min;
                ui.painter().hline(
                    at.x..=at.x + ui.available_width(),
                    at.y,
                    Stroke::new(1_f32, t.line()),
                );
                ui.add_space(8.);
                caption(ui, crate::i18n::tr("Default profile"), t);
                let default = self.default_profile();
                for (i, profile) in self.profiles.iter().enumerate() {
                    let r = row(ui, 37.);
                    let hit = item(ui, ui.id().with(("default", i)), r, i == default, t);
                    let p = ui.painter();
                    badge(p, r.left_center() + vec2(18., 0.), profile, t.panel);
                    label(
                        p,
                        r.left_center() + vec2(39., 0.),
                        Align2::LEFT_CENTER,
                        profile.name,
                        13.5,
                        t.text,
                    );
                    if i == default {
                        icon(p, Icon::Check, r.right_center() - vec2(18., 0.), t.accent);
                    }
                    if hit.clicked() {
                        self.settings.profile = profile.name.into();
                        dirty = true;
                    }
                }
                if dirty {
                    self.save();
                }
            });
    }

    fn commands_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme, active: bool) {
        let field = box_at(r.left() + 10., r.top() + 10., r.width() - 52., 36.);
        ui.painter().rect_filled(field, 7., t.base);
        icon(
            ui.painter(),
            Icon::Commands,
            field.left_center() + vec2(18., 0.),
            t.accent,
        );
        let edit = ui.put(
            box_at(
                field.left() + 36.,
                field.top() + 5.,
                field.width() - 44.,
                26.,
            ),
            egui::TextEdit::singleline(&mut self.command_query)
                .hint_text(crate::i18n::tr("Find an action or shortcut"))
                .font(FontId::proportional(14.))
                .text_color(t.text)
                .frame(false),
        );
        if active {
            edit.request_focus();
        }
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 39., r.top() + 12., 32., 32.),
            Icon::Close,
            crate::i18n::tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
            return;
        }
        let query = self.command_query.trim().to_lowercase();
        let commands: Vec<_> = Action::ALL
            .iter()
            .copied()
            .filter(|&a| a != Action::Commands)
            .filter(|&a| {
                let tip = self.settings.keys.tip(a).to_lowercase();
                query.split_whitespace().all(|word| tip.contains(word))
            })
            .collect();
        let list = box_at(
            r.left() + 10.,
            r.top() + 55.,
            r.width() - 20.,
            r.height() - 66.,
        );
        if commands.is_empty() {
            label(
                ui.painter(),
                list.center(),
                Align2::CENTER_CENTER,
                crate::i18n::tr("No results"),
                14.,
                t.muted,
            );
            return;
        }
        let n = commands.len();
        let (up, down, enter) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
            )
        });
        if edit.changed() {
            self.command_index = 0;
        }
        self.command_index = (self.command_index + n + down as usize - up as usize) % n;
        let mut chosen = (active && enter).then_some(commands[self.command_index]);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical()
            .id_salt("actions")
            .auto_shrink(false)
            .show(&mut body, |ui| {
                for (i, &action) in commands.iter().enumerate() {
                    let rect = row(ui, 35.);
                    let selected = i == self.command_index;
                    let hit = item(ui, ui.id().with(action), rect, selected, t);
                    if selected && (up || down || edit.changed() || edit.gained_focus()) {
                        hit.scroll_to_me(None);
                    }
                    label(
                        ui.painter(),
                        rect.left_center() + vec2(12., 0.),
                        Align2::LEFT_CENTER,
                        action.label(),
                        14.,
                        if selected { t.accent } else { t.text },
                    );
                    label(
                        ui.painter(),
                        rect.right_center() - vec2(15., 0.),
                        Align2::RIGHT_CENTER,
                        self.settings.keys.display(action),
                        12.,
                        t.muted,
                    );
                    if hit.clicked() {
                        chosen = Some(action);
                    }
                }
            });
        if let Some(action) = chosen {
            edit.surrender_focus();
            self.panel = None;
            self.perform(ui.ctx(), action, None);
        }
    }

    fn search_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme, active: bool) {
        let mid = r.top() + 27.;
        let field = box_at(r.left() + 10., mid - 17., r.width() - 92., 34.);
        ui.painter().rect_filled(field, 7., t.base);
        ui.painter().rect_stroke(
            field,
            7.,
            Stroke::new(1_f32, mix(t.accent, t.base, 0.38)),
            StrokeKind::Inside,
        );
        icon(
            ui.painter(),
            Icon::Search,
            field.left_center() + vec2(18., 0.),
            t.muted,
        );
        let input = box_at(field.left() + 34., mid - 12., field.width() - 44., 24.);
        let edit = ui.put(
            input,
            egui::TextEdit::singleline(&mut self.query)
                .font(FontId::proportional(14.))
                .text_color(t.text)
                .hint_text(crate::i18n::tr("Search history"))
                .frame(false),
        );
        if active {
            edit.request_focus();
        }
        let next = tool(
            ui,
            ui.id().with("next"),
            box_at(r.right() - 76., mid - 16., 32., 32.),
            Icon::Arrow,
            crate::i18n::tr("Find previous   Enter"),
            false,
            t,
        );
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 41., mid - 16., 32., 32.),
            Icon::Close,
            crate::i18n::tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
        }
        let again = next.clicked() || ui.input(|i| i.key_pressed(Key::Enter));
        if active && (again || edit.changed()) {
            let query = self.query.clone();
            self.missing = self.active().is_none_or(|p| !p.find(&query, again));
        }
        if self.missing {
            label(
                ui.painter(),
                r.left_bottom() + vec2(14., -16.),
                Align2::LEFT_CENTER,
                crate::i18n::tr("No earlier matches"),
                13.,
                t.muted,
            );
        }
    }

    fn confirm_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        let p = ui.painter();
        let x = r.left() + 20.;
        let y = r.top();
        label(
            p,
            pos2(x, y + 27.),
            Align2::LEFT_CENTER,
            crate::i18n::tr("Paste multiple lines?"),
            18.,
            t.text,
        );
        label(
            p,
            pos2(x, y + 54.),
            Align2::LEFT_CENTER,
            crate::i18n::tr("The shell may run pasted commands immediately."),
            13.,
            t.muted,
        );
        let preview = box_at(x, y + 74., r.width() - 40., r.height() - 144.);
        p.rect_filled(preview, 7., t.base);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(preview.shrink(9.)));
        egui::ScrollArea::both()
            .auto_shrink(false)
            .show(&mut child, |ui| {
                ui.label(
                    egui::RichText::new(self.pending.chars().take(2000).collect::<String>())
                        .monospace()
                        .color(t.text),
                );
            });
        let p = ui.painter();
        for (i, name) in [crate::i18n::tr("Cancel"), crate::i18n::tr("Paste")]
            .iter()
            .enumerate()
        {
            let b = box_at(
                r.right() - 226. + i as f32 * 108.,
                r.bottom() - 52.,
                98.,
                34.,
            );
            let resp = ui
                .interact(b, ui.id().with(("confirm", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let base = if i == 1 { t.accent } else { t.active };
            p.rect_filled(b, 7., mix(base, t.text, t.hover(&resp) * 0.12));
            label(
                p,
                b.center(),
                Align2::CENTER_CENTER,
                name,
                13.5,
                if i == 1 { t.panel } else { t.text },
            );
            if resp.clicked() {
                if i == 1 {
                    let text = std::mem::take(&mut self.pending);
                    self.paste(&text);
                }
                self.panel = None;
            }
        }
    }
}
