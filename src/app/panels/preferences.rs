use super::*;
use crate::i18n::tr;

impl Page {
    const ALL: [Self; 7] = [
        Self::Style,
        Self::Text,
        Self::Colors,
        Self::Window,
        Self::Input,
        Self::Keys,
        Self::Updates,
    ];

    fn description(self) -> (&'static str, Icon, &'static [&'static str]) {
        match self {
            Self::Style => (
                "Appearance",
                Icon::Gear,
                &[
                    "Color scheme",
                    "Interface theme",
                    "Language",
                    "Tab layout",
                    "Default profile",
                    "Smooth transitions",
                    "Export settings…",
                    "Import settings…",
                ],
            ),
            Self::Text => (
                "Font and cursor",
                Icon::Text,
                &[
                    "Font size",
                    "Custom font",
                    "Line spacing",
                    "Cursor",
                    "Cursor opacity",
                    "Blink cursor",
                    "Underline",
                    "Block",
                ],
            ),
            Self::Colors => (
                "Colors",
                Icon::Grid,
                &[
                    "Import palette from JSON…",
                    "ANSI · regular and bright colors",
                    "Prompt path",
                    "Selection",
                    "Command",
                    "Option",
                    "Argument",
                    "Operator",
                    "Interface accent",
                    "Terminal accent",
                    "Terminal background",
                    "Velox background",
                    "Interface background",
                    "Editor background",
                    "Terminal palette",
                    "HEX",
                    "RGB",
                    "Default text",
                ],
            ),
            Self::Window => (
                "Window",
                Icon::Maximize,
                &[
                    "Transparency",
                    "Blur transparent background",
                    "Rounded corners",
                    "Always on top",
                    "Drop-down terminal",
                    "Global shortcut for drop-down terminal",
                    "Full screen",
                ],
            ),
            Self::Input => (
                "Terminal",
                Icon::Commands,
                &[
                    "Local suggestions",
                    "Command line",
                    "Highlight current line",
                    "Highlight commands and arguments",
                    "Separate command blocks",
                    "Alert when tasks over 10 s finish",
                    "Copy on selection",
                    "Right-click to paste without a selection",
                    "Text padding",
                    "Restore session on launch",
                    "Mouse reporting",
                    "Confirm closing multiple sessions",
                ],
            ),
            Self::Keys => ("Shortcuts", Icon::Keyboard, &["Keyboard shortcuts"]),
            Self::Updates => (
                "Updates",
                Icon::Update,
                &[
                    "Check for updates",
                    "What’s new",
                    "Installed version",
                    "Download installer",
                    "Portable ZIP",
                    "GitHub",
                ],
            ),
        }
    }

    pub(super) fn matches(self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let (name, _, terms) = self.description();
        std::iter::once(name)
            .chain(terms.iter().copied())
            .any(|s| contains(s, query) || contains(tr(s), query))
    }
}

fn contains(label: &str, query: &str) -> bool {
    let lower = label.to_lowercase();
    query.split_whitespace().all(|word| lower.contains(word))
}

impl Velox {
    fn choose_section(&mut self, section: Page) {
        self.page = section;
        self.capture = None;
        self.key_error.clear();
        self.hex.clear();
    }

    pub(in crate::app) fn settings_footer(&mut self, ui: &Ui, t: Theme) {
        let r = ui.max_rect();
        let p = ui.painter();
        p.hline(r.x_range(), r.top(), Stroke::new(1_f32, t.line()));
        icon(
            p,
            Icon::Check,
            r.left_center() + vec2(20., 0.),
            t.accent_text,
        );
        label(
            p,
            r.left_center() + vec2(36., 0.),
            Align2::LEFT_CENTER,
            tr("Changes save automatically"),
            12.,
            t.muted,
        );
        if !self.tabs.is_empty() {
            let b = box_at(r.right() - 206., r.top() + 2., 194., r.height() - 4.);
            let hit = item(ui, ui.id().with("return-to-terminal"), b, false, t);
            let ink = mix(t.muted, t.accent_text, t.hover(&hit));
            icon(p, Icon::Commands, b.left_center() + vec2(14., 0.), ink);
            label(
                p,
                b.left_center() + vec2(31., 0.),
                Align2::LEFT_CENTER,
                tr("Back to terminal"),
                12.,
                ink,
            );
            label(
                p,
                b.right_center() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                "Esc",
                11.,
                t.muted,
            );
            if hit.clicked() {
                self.close_settings();
            }
        }
    }

    pub(in crate::app) fn settings_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        self.updates.poll();
        let backdrop = ui.painter().rect_filled(r, 0., t.surface());
        let sidebar = r.width() >= 670. && r.height() >= 310.;
        let nav_width = if sidebar { 212. } else { 0. };
        let nav = box_at(
            r.left(),
            r.top(),
            if sidebar { nav_width } else { r.width() },
            if sidebar { r.height() } else { 100. },
        );
        if sidebar {
            ui.painter().rect_filled(nav, 0., mix(t.panel, t.base, 0.5));
            ui.painter()
                .vline(nav.right(), nav.y_range(), Stroke::new(1_f32, t.line()));
            label(
                ui.painter(),
                nav.left_top() + vec2(20., 28.),
                Align2::LEFT_CENTER,
                tr("Settings"),
                19.,
                t.text,
            );
        }
        let top = r.top();
        let filter = box_at(
            nav.left() + 14.,
            top + if sidebar { 56. } else { 12. },
            nav.width() - 28.,
            34.,
        );
        ui.painter()
            .rect_filled(filter, 8., if sidebar { t.active } else { t.panel });
        icon(
            ui.painter(),
            Icon::Search,
            filter.left_center() + vec2(17., 0.),
            t.muted,
        );
        let edit = ui.put(
            box_at(
                filter.left() + 32.,
                filter.top() + 6.,
                filter.width() - 59.,
                22.,
            ),
            egui::TextEdit::singleline(&mut self.settings_query)
                .frame(false)
                .char_limit(64)
                .hint_text(tr("Find a setting"))
                .font(FontId::proportional(13.5)),
        );
        let mut changed = edit.changed();
        if !self.settings_query.is_empty()
            && tool(
                ui,
                ui.id().with("reset-filter"),
                box_at(filter.right() - 26., filter.top() + 5., 24., 24.),
                Icon::Close,
                tr("Reset"),
                false,
                t,
            )
            .clicked()
        {
            self.settings_query.clear();
            changed = true;
        }
        let query = self.settings_query.trim().to_lowercase();
        let mut matching: Vec<_> = Page::ALL
            .into_iter()
            .filter(|&p| {
                p.matches(&query)
                    || p == Page::Keys
                        && Action::ALL
                            .iter()
                            .any(|a| contains(&self.settings.keys.tip(*a), &query))
            })
            .collect();
        if changed {
            if let Some(first) = matching.first() {
                self.choose_section(*first);
            }
        }
        let sections = Page::ALL.len() as f32;
        let item_height = ((r.height() - 106.) / sections).clamp(29., 41.);
        // Resolve navigation before painting either column. The old page's
        // preview must never reserve space in the new page's first frame.
        let items: [_; Page::ALL.len()] = std::array::from_fn(|i| {
            let section = Page::ALL[i];
            let b = if sidebar {
                box_at(
                    nav.left() + 12.,
                    top + 100. + i as f32 * item_height,
                    nav_width - 24.,
                    item_height - 3.,
                )
            } else {
                let w = (nav.width() - 28.) / sections;
                box_at(nav.left() + 14. + i as f32 * w, top + 54., w - 3., 34.)
            };
            let hit = ui
                .interact(b, ui.id().with(("section", section)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.clicked() {
                self.choose_section(section);
                if !matching.contains(&section) {
                    self.settings_query.clear();
                    matching = Page::ALL.to_vec();
                    changed = true;
                }
            }
            (section, hit)
        });
        for (section, hit) in items {
            let b = hit.rect;
            let (title, glyph, _) = section.description();
            let selected = t.fade(
                ui.ctx(),
                hit.id.with("selected"),
                section == self.page,
                0.09,
            );
            let hover = t.hover(&hit);
            ui.painter().rect_filled(
                b,
                7.,
                mix(t.active, t.accent, selected * 0.10).gamma_multiply(selected.max(hover)),
            );
            let normal = if !matching.contains(&section) {
                mix(t.muted, t.panel, 0.5)
            } else {
                mix(t.muted, t.text, hover)
            };
            let ink = mix(normal, t.accent_text, selected);
            if sidebar {
                icon(ui.painter(), glyph, b.left_center() + vec2(19., 0.), ink);
                label(
                    ui.painter(),
                    b.left_center() + vec2(39., 0.),
                    Align2::LEFT_CENTER,
                    tr(title),
                    13.5,
                    ink,
                );
            } else {
                icon(ui.painter(), glyph, b.center(), ink);
                hit.on_hover_text(tr(title));
            }
            if section == Page::Updates && self.updates.available() {
                ui.painter()
                    .circle_filled(b.right_center() - vec2(12., 0.), 3.5, t.accent_text);
            }
        }
        let x = r.left() + nav_width + 20.;
        let available = r.width() - nav_width - 40.;
        let show_preview = matches!(
            self.page,
            Page::Style | Page::Text | Page::Colors | Page::Window
        );
        let preview_width = if show_preview && available >= 765. && r.height() >= 290. {
            (available * 0.38).clamp(280., 440.)
        } else {
            0.
        };
        let width =
            (available - preview_width - if preview_width > 0. { 28. } else { 0. }).min(810.);
        let heading = if sidebar { top + 28. } else { top + 110. };
        label(
            ui.painter(),
            pos2(x + 3., heading),
            Align2::LEFT_CENTER,
            tr(self.page.description().0),
            18.,
            t.text,
        );
        if matching.is_empty() {
            label(
                ui.painter(),
                pos2(x + width / 2., heading + 50.),
                Align2::CENTER_CENTER,
                tr("No results"),
                14.,
                t.muted,
            );
            return;
        }
        let bounds = box_at(
            x,
            heading + 23.,
            width,
            (r.bottom() - heading - 39.).max(40.),
        );
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("settings-page", self.page))
                .max_rect(bounds),
        );
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(self.page)
            // A fast click on another control can otherwise move the whole
            // page by the distance the mouse travelled before the press.
            .drag_to_scroll(ui.input(|i| i.has_touch_screen()))
            .auto_shrink(false);
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let side_file = preview_width >= 300. && r.height() >= self.preview_height() + 201.;
        let side_colors = preview_width > 0. && r.height() >= self.preview_height() + 266.;
        scroll.show(&mut body, |ui| {
            if show_preview && preview_width == 0. && self.page != Page::Window {
                let r = row(ui, self.preview_height());
                self.preview(ui, r.shrink2(vec2(1., 4.)), t);
                ui.add_space(6.);
            }
            match self.page {
                Page::Style => {
                    self.appearance_ui(ui, t);
                    if !side_file {
                        self.preferences_file(ui, t);
                    }
                }
                Page::Window => self.window_ui(ui, t),
                Page::Colors => self.palette_ui(ui, t, side_colors),
                Page::Text => self.typography_ui(ui, t),
                Page::Input => self.terminal_ui(ui, t),
                Page::Keys => self.bindings_ui(ui, t),
                Page::Updates => self.updates_ui(ui, t),
            }
        });
        if preview_width > 0. {
            let rect = box_at(
                x + width + 28.,
                heading + 28.,
                preview_width,
                self.preview_height().min(r.bottom() - heading - 40.),
            );
            label(
                ui.painter(),
                rect.left_top() + vec2(4., -25.),
                Align2::LEFT_CENTER,
                tr("Preview"),
                13.,
                t.muted,
            );
            if !self.window.alpha_unavailable
                && (self.settings.transparency > 0 || self.settings.separate_inactive)
            {
                // Leave the native framebuffer clear behind the sample so the
                // desktop and DWM blur remain visible while editing opacity.
                let panels = [
                    Rect::from_min_max(r.min, pos2(r.right(), rect.top())),
                    Rect::from_min_max(pos2(r.left(), rect.bottom()), r.max),
                    Rect::from_min_max(pos2(r.left(), rect.top()), rect.left_bottom()),
                    Rect::from_min_max(rect.right_top(), pos2(r.right(), rect.bottom())),
                ];
                ui.painter().set(
                    backdrop,
                    egui::Shape::Vec(
                        panels
                            .into_iter()
                            .map(|area| egui::Shape::rect_filled(area, 0., t.surface()))
                            .collect(),
                    ),
                );
            }
            self.preview(ui, rect, t);
            if (self.page == Page::Style && side_file) || (self.page == Page::Colors && side_colors)
            {
                let area = box_at(
                    rect.left(),
                    rect.bottom() + 16.,
                    rect.width(),
                    r.bottom() - rect.bottom() - 24.,
                );
                let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area));
                if self.page == Page::Colors {
                    self.color_editor(&mut side, t);
                } else {
                    self.preferences_file(&mut side, t);
                }
            }
        }
    }

    fn preview_height(&self) -> f32 {
        (self.settings.font + self.settings.spacing as f32 + 3.) * 4. + 72.
    }

    fn preview(&self, ui: &Ui, r: Rect, t: Theme) {
        let colors = self.settings.colors.colors();
        let p = ui.painter_at(r);
        p.rect_filled(
            r,
            10.,
            if self.window.alpha_unavailable {
                colors[palette::BACKGROUND]
            } else {
                self.settings
                    .background(colors[palette::BACKGROUND], ui.input(|i| i.focused))
            },
        );
        p.rect_stroke(r, 10., Stroke::new(6_f32, t.surface()), StrokeKind::Outside);
        p.rect_stroke(r, 10., Stroke::new(1_f32, t.line()), StrokeKind::Inside);
        let mut font = FontId::monospace(self.settings.font);
        font.family = match self.settings.face {
            1 => FontFamily::Name("Consolas".into()),
            2 => FontFamily::Name("Custom".into()),
            _ => FontFamily::Monospace,
        };
        let cell_width = ui.fonts(|f| f.glyph_width(&font, 'M'));
        let roomy = r.width() - 32. >= cell_width * 18.;
        let pos = r.left_top() + vec2(16., self.settings.font * 0.65 + 14.);
        let first = p.text(
            pos,
            Align2::LEFT_CENTER,
            "D:\\dev>",
            font.clone(),
            colors[if self.settings.color_prompt {
                palette::PROMPT
            } else {
                palette::TEXT
            }],
        );
        let cmd = p.text(
            first.right_center(),
            Align2::LEFT_CENTER,
            if roomy { " git log" } else { " dir" },
            font.clone(),
            colors[if self.settings.syntax {
                palette::COMMAND
            } else {
                palette::TEXT
            }],
        );
        let opt = p.text(
            cmd.right_center(),
            Align2::LEFT_CENTER,
            if roomy { " -1" } else { " /b" },
            font.clone(),
            colors[if self.settings.syntax {
                palette::OPTION
            } else {
                palette::TEXT
            }],
        );
        if roomy && opt.right() + cell_width * 11. < r.right() - 12. {
            let arg = p.text(
                opt.right_center(),
                Align2::LEFT_CENTER,
                " main",
                font.clone(),
                colors[if self.settings.syntax {
                    palette::ARGUMENT
                } else {
                    palette::TEXT
                }],
            );
            let pipe = p.text(
                arg.right_center(),
                Align2::LEFT_CENTER,
                " | ",
                font.clone(),
                colors[if self.settings.syntax {
                    palette::OPERATOR
                } else {
                    palette::TEXT
                }],
            );
            p.text(
                pipe.right_center(),
                Align2::LEFT_CENTER,
                "cat",
                font.clone(),
                colors[if self.settings.syntax {
                    palette::COMMAND
                } else {
                    palette::TEXT
                }],
            );
        }
        let line_height = font.size + 3. + self.settings.spacing as f32;
        let line = p.text(
            pos + vec2(0., line_height),
            Align2::LEFT_CENTER,
            "9ba10c",
            font.clone(),
            colors[3],
        );
        p.text(
            line.right_center(),
            Align2::LEFT_CENTER,
            " main",
            font.clone(),
            colors[2],
        );
        p.text(
            pos + vec2(0., line_height * 2.),
            Align2::LEFT_CENTER,
            if roomy {
                "  Update README"
            } else {
                "  README.md"
            },
            font.clone(),
            colors[palette::TEXT],
        );
        let current = pos + vec2(0., line_height * 3.);
        if self.settings.separators {
            p.hline(
                (r.left() + 10.)..=(r.right() - 10.),
                current.y - line_height * 0.5,
                Stroke::new(1_f32, colors[palette::TEXT].gamma_multiply(0.09)),
            );
        }
        if self.settings.current_line {
            p.rect_filled(
                box_at(
                    r.left() + 2.,
                    current.y - line_height * 0.5,
                    r.width() - 4.,
                    line_height,
                ),
                0.,
                colors[palette::ACCENT].gamma_multiply(0.065),
            );
        }
        let prompt = p.text(
            current,
            Align2::LEFT_CENTER,
            "D:\\dev> ",
            font,
            colors[if self.settings.color_prompt {
                palette::PROMPT
            } else {
                palette::TEXT
            }],
        );
        let cursor = match self.settings.cursor {
            1 => box_at(prompt.right(), prompt.bottom() - 3., cell_width, 2.),
            2 => box_at(
                prompt.right(),
                prompt.top() + 2.,
                cell_width,
                prompt.height() - 4.,
            ),
            _ => box_at(prompt.right(), prompt.top() + 2., 2., prompt.height() - 4.),
        };
        p.rect_filled(
            cursor,
            0.,
            colors[palette::CURSOR].gamma_multiply(
                self.settings.cursor_opacity as f32 / 100.
                    * if self.settings.blink && t.motion && ui.is_rect_visible(r) {
                        crate::view::cursor_phase(
                            ui.ctx(),
                            std::time::Duration::from_secs_f64(ui.input(|i| i.time.max(0.))),
                        )
                    } else {
                        1.
                    },
            ),
        );
        for i in 0..8 {
            p.rect_filled(
                box_at(
                    r.left() + 16. + (r.width() - 28.) / 8. * i as f32,
                    r.bottom() - 21.,
                    (r.width() - 28.) / 8. - 4.,
                    7.,
                ),
                2.,
                colors[i + 8],
            );
        }
    }

    fn theme_tiles(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let mut dirty = false;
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
            if theme_tile(ui, rect, i, name, &self.settings, t) && self.settings.theme != i {
                self.settings.theme = i;
                self.hex.clear();
                dirty = true;
            }
        }
        dirty
    }

    fn font_size_ui(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let mut dirty = false;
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
        dirty
    }

    pub(super) fn quick_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        label(
            ui.painter(),
            r.left_top() + vec2(19., 23.),
            Align2::LEFT_CENTER,
            tr("Quick appearance"),
            16.,
            t.text,
        );
        if tool(
            ui,
            ui.id().with("dismiss-quick"),
            box_at(r.right() - 42., r.top() + 9., 28., 28.),
            Icon::Close,
            tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
        }
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(box_at(
            r.left() + 16.,
            r.top() + 48.,
            r.width() - 32.,
            r.height() - 60.,
        )));
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut body, |ui| {
                let mut dirty = self.theme_tiles(ui, t);
                dirty |= self.font_size_ui(ui, t);
                dirty |= customization::slider(
                    ui,
                    t,
                    tr("Transparency"),
                    &mut self.settings.transparency,
                    100,
                    "%",
                );
                dirty |= customization::switch(
                    ui,
                    t,
                    tr("Blur transparent background"),
                    &mut self.settings.blur,
                );
                dirty |= customization::switch(
                    ui,
                    t,
                    tr("Highlight current line"),
                    &mut self.settings.current_line,
                );
                ui.add_space(8.);
                let rect = row(ui, 34.);
                if customization::button(ui, rect, tr("All settings"), t, true) {
                    self.choose_section(Page::Style);
                    self.settings_query.clear();
                    self.toggle(Panel::Settings);
                }
                if dirty {
                    self.save_soon(ui.ctx());
                }
            });
    }

    fn appearance_ui(&mut self, ui: &mut Ui, t: Theme) {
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
        caption(ui, tr("Interface theme"), t);
        dirty |= self.theme_tiles(ui, t);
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
                icon(
                    p,
                    Icon::Check,
                    r.right_center() - vec2(18., 0.),
                    t.accent_text,
                );
            }
            if hit.clicked() {
                self.settings.profile = profile.name.into();
                dirty = true;
            }
        }
        ui.add_space(12.);
        if dirty {
            self.save_soon(ui.ctx());
        }
    }

    fn preferences_file(&mut self, ui: &mut Ui, t: Theme) {
        let mut dirty = false;
        caption(ui, tr("Settings file"), t);
        let pending = self.window.pending_import.is_some();
        if pending {
            ui.colored_label(t.text, tr("Replace current preferences and shortcuts?"));
        }
        let rect = row(ui, 36.);
        let w = rect.width() * 0.5 - 4.;
        let left = box_at(rect.left(), rect.top(), w, 34.);
        let right = box_at(rect.center().x + 4., rect.top(), w, 34.);
        if pending {
            if customization::button(ui, left, tr("Cancel"), t, false) {
                self.window.pending_import = None;
            } else if customization::button(ui, right, tr("Replace"), t, true) {
                self.settings = self.window.pending_import.take().unwrap();
                self.notice(tr("Settings imported"));
                self.capture = None;
                self.hex.clear();
                dirty = true;
            }
        } else {
            if customization::button(ui, left, tr("Import settings…"), t, false) {
                self.window.dialog = Some(crate::window::Dialog::Import);
            }
            if customization::button(ui, right, tr("Export settings…"), t, false) {
                self.window.dialog = Some(crate::window::Dialog::Export);
            }
        }
        if dirty {
            self.save_soon(ui.ctx());
        }
    }

    fn typography_ui(&mut self, ui: &mut Ui, t: Theme) {
        let mut dirty = false;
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
            self.window.dialog = Some(crate::window::Dialog::Font);
        }
        if let Some(msg) = self.window.font_error {
            ui.colored_label(C::LIGHT_RED, msg);
        }
        dirty |= self.font_size_ui(ui, t);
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
        dirty |= customization::switch(ui, t, tr("Blink cursor"), &mut self.settings.blink);
        dirty |= customization::slider(
            ui,
            t,
            tr("Cursor opacity"),
            &mut self.settings.cursor_opacity,
            100,
            "%",
        );
        self.settings.cursor_opacity = self.settings.cursor_opacity.max(15);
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

        if dirty {
            self.save_soon(ui.ctx());
        }
    }

    fn terminal_ui(&mut self, ui: &mut Ui, t: Theme) {
        let mut restore = self.settings.restore_session;
        if customization::switch(ui, t, tr("Restore session on launch"), &mut restore) {
            self.set_restore(ui.ctx(), restore);
        }
        let s = &mut self.settings;
        let mut dirty = false;
        use customization::{slider, switch};
        dirty |= switch(
            ui,
            t,
            tr("Confirm closing multiple sessions"),
            &mut s.confirm_exit,
        );
        caption(ui, crate::i18n::tr("Workspace"), t);
        dirty |= slider(
            ui,
            t,
            crate::i18n::tr("Text padding"),
            &mut s.padding,
            32,
            " px",
        );
        dirty |= switch(
            ui,
            t,
            crate::i18n::tr("Copy on selection"),
            &mut s.copy_selection,
        );
        dirty |= switch(
            ui,
            t,
            tr("Right-click to paste without a selection"),
            &mut s.right_paste,
        );
        dirty |= switch(ui, t, tr("Mouse reporting"), &mut s.mouse_reporting);
        if s.mouse_reporting {
            ui.colored_label(
                t.muted,
                tr("Hold Shift to select text inside a console app"),
            );
        }
        caption(ui, crate::i18n::tr("Command line"), t);
        dirty |= switch(ui, t, tr("Highlight current line"), &mut s.current_line);
        dirty |= switch(ui, t, tr("Highlight commands and arguments"), &mut s.syntax);
        dirty |= switch(ui, t, tr("Separate command blocks"), &mut s.separators);
        dirty |= switch(
            ui,
            t,
            tr("Alert when tasks over 10 s finish"),
            &mut s.notify,
        );
        dirty |= switch(ui, t, crate::i18n::tr("Local suggestions"), &mut s.hints);
        if s.hints {
            dirty |= choices(
                ui,
                t,
                "hint-language",
                &[
                    crate::i18n::tr("Interface"),
                    "Русский",
                    "English",
                    "Español",
                ],
                &mut s.hint_language,
            );
            ui.add_space(6.);
            ui.colored_label(t.muted, crate::i18n::tr("→  Complete    ·    Esc  Dismiss"));
            ui.colored_label(t.muted, s.keys.tip(Action::Complete));
            ui.add_space(4.);
            ui.colored_label(
                t.muted,
                crate::i18n::tr("PowerShell and CMD show project info, Git branches and local path suggestions."),
            );
        }

        if dirty {
            self.save_soon(ui.ctx());
        }
    }
}
