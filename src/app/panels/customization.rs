use super::*;
use crate::{keys::Bindings, palette};

pub(super) fn choices(ui: &mut Ui, t: Theme, id: &str, names: &[&str], value: &mut usize) -> bool {
    let r = row(ui, 34.);
    let p = ui.painter();
    p.rect_filled(r, 7., t.panel);
    let w = r.width() / names.len() as f32;
    let left = t.tween(ui.ctx(), ui.id().with(("choices", id)), *value as f32 * w);
    p.rect_filled(
        box_at(r.left() + left, r.top(), w, 34.).shrink(3.),
        5.,
        t.active,
    );
    for (i, &name) in names.iter().enumerate() {
        let cell = box_at(r.left() + i as f32 * w, r.top(), w, 34.);
        let resp = ui
            .interact(cell, ui.id().with((id, i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let ink = if i == *value {
            t.text
        } else {
            mix(t.muted, t.text, t.hover(&resp))
        };
        label(p, cell.center(), Align2::CENTER_CENTER, name, 12.5, ink);
        if resp.clicked() && i != *value {
            *value = i;
            return true;
        }
    }
    false
}

pub(super) fn button(ui: &Ui, r: Rect, name: &str, t: Theme, primary: bool) -> bool {
    let resp = ui
        .interact(r, ui.id().with(name), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = mix(
        if primary { t.accent } else { t.active },
        t.text,
        0.12 * t.hover(&resp),
    );
    ui.painter().rect_filled(r, 7., color);
    label(
        ui.painter(),
        r.center(),
        Align2::CENTER_CENTER,
        name,
        13.,
        if primary { t.panel } else { t.text },
    );
    resp.clicked()
}

pub(super) fn switch(ui: &mut Ui, t: Theme, name: &str, value: &mut bool) -> bool {
    let r = row(ui, 38.);
    let hit = ui
        .interact(r, ui.id().with(name), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hit.clicked() {
        *value = !*value;
    }
    let amount = t.fade(ui.ctx(), hit.id.with("value"), *value, 0.13);
    let center = r.right_center() - vec2(22., 0.);
    let p = ui.painter();
    label(
        p,
        r.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        name,
        14.,
        t.text,
    );
    p.rect_filled(
        Rect::from_center_size(center, vec2(38., 21.)),
        11.,
        mix(
            mix(t.line(), t.muted, 0.18 * t.hover(&hit)),
            t.accent,
            amount,
        ),
    );
    p.circle_filled(
        center + vec2((amount - 0.5) * 17., 0.),
        7.4,
        mix(t.text, t.panel, amount),
    );
    hit.clicked()
}

fn slider(ui: &mut Ui, t: Theme, name: &str, value: &mut u8, end: u8, suffix: &str) -> bool {
    let space = row(ui, 38.);
    label(
        ui.painter(),
        space.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        name,
        14.,
        t.text,
    );
    ui.push_id(name, |ui| {
        ui.spacing_mut().slider_width = 119.;
        ui.visuals_mut().selection.bg_fill = t.accent;
        ui.visuals_mut().selection.stroke.color = t.panel;
        ui.put(
            box_at(space.right() - 179., space.top() + 4., 179., 30.),
            egui::Slider::new(value, 0..=end)
                .suffix(suffix)
                .trailing_fill(true),
        )
        .changed()
    })
    .inner
}

impl Velox {
    pub(super) fn window_ui(&mut self, ui: &mut Ui, t: Theme) {
        let s = &mut self.settings;
        caption(ui, crate::i18n::tr("Terminal background"), t);
        let mut dirty = slider(
            ui,
            t,
            crate::i18n::tr("Transparency"),
            &mut s.transparency,
            100,
            "%",
        );
        let notice = row(ui, 23.);
        let (hint, ink) = if self.window.alpha_unavailable {
            (
                crate::i18n::tr("Windows could not enable transparency"),
                C::LIGHT_RED,
            )
        } else {
            (
                crate::i18n::tr("Ctrl + Shift + mouse wheel   ·   5% steps"),
                t.muted,
            )
        };
        label(
            ui.painter(),
            notice.left_center() + vec2(4., 0.),
            Align2::LEFT_CENTER,
            hint,
            12.,
            ink,
        );
        let presets = row(ui, 39.);
        let w = (presets.width() - 18.) / 4.;
        for (i, (name, value)) in [
            (crate::i18n::tr("Solid"), 0),
            (crate::i18n::tr("Light"), 15),
            (crate::i18n::tr("Glass"), 35),
            (crate::i18n::tr("Clear"), 100),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                box_at(
                    presets.left() + (w + 6.) * i as f32,
                    presets.top() + 4.,
                    w,
                    30.,
                ),
                name,
                t,
                s.transparency == value,
            ) {
                s.transparency = value;
                dirty = true;
            }
        }
        dirty |= switch(
            ui,
            t,
            crate::i18n::tr("Separate transparency when inactive"),
            &mut s.separate_inactive,
        );
        if s.separate_inactive {
            dirty |= slider(
                ui,
                t,
                crate::i18n::tr("Inactive"),
                &mut s.inactive_transparency,
                100,
                "%",
            );
        }
        ui.add_space(8.);
        dirty |= switch(
            ui,
            t,
            crate::i18n::tr("Blur transparent background"),
            &mut s.blur,
        );
        if s.blur && self.window.blur_failed {
            ui.colored_label(
                C::LIGHT_RED,
                crate::i18n::tr("Blur is unavailable on this system"),
            );
        }
        caption(ui, crate::i18n::tr("Window"), t);
        dirty |= switch(ui, t, crate::i18n::tr("Rounded corners"), &mut s.rounded);
        dirty |= switch(ui, t, crate::i18n::tr("Always on top"), &mut s.topmost);
        let row = row(ui, 36.);
        let fullscreen = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
        let name = if fullscreen {
            crate::i18n::tr("Exit full screen")
        } else {
            crate::i18n::tr("Enter full screen")
        };
        if button(
            ui,
            row.shrink2(vec2(0., 2.)),
            &format!("{name}    {}", s.keys.display(Action::Fullscreen)),
            t,
            false,
        ) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
        }
        ui.add_space(8.);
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
        caption(ui, crate::i18n::tr("Command line"), t);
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
            ui.add_space(4.);
            ui.colored_label(
                t.muted,
                crate::i18n::tr("PowerShell and CMD show project info, Git branches and local path suggestions."),
            );
        }
        if dirty {
            self.save_soon(ui.ctx());
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn bindings_ui(&mut self, ui: &mut Ui, t: Theme) {
        let hint = if !self.key_error.is_empty() {
            self.key_error.as_str()
        } else if self.capture.is_some() {
            crate::i18n::tr("Press keys · Esc cancels · Backspace clears")
        } else {
            crate::i18n::tr("Select an action, then press a shortcut")
        };
        let notice = row(ui, 36.);
        label(
            ui.painter(),
            notice.left_center() + vec2(4., 0.),
            Align2::LEFT_CENTER,
            hint,
            12.,
            if self.key_error.is_empty() {
                t.muted
            } else {
                C::LIGHT_RED
            },
        );
        let reset = row(ui, 30.);
        if button(
            ui,
            reset,
            crate::i18n::tr("Restore default shortcuts"),
            t,
            false,
        ) {
            self.capture = None;
            self.key_error.clear();
            self.settings.keys = Bindings::default();
            self.save();
        }
        ui.add_space(6.);
        for &a in Action::ALL {
            let r = row(ui, 36.);
            let active = self.capture == Some(a);
            let hit = item(ui, ui.id().with(("key", a)), r, active, t);
            let p = ui.painter();
            label(
                p,
                r.left_center() + vec2(7., 0.),
                Align2::LEFT_CENTER,
                a.label(),
                13.,
                if active { t.accent } else { t.text },
            );
            let current = if active {
                crate::i18n::tr("Press keys…").into()
            } else {
                self.settings.keys.display(a)
            };
            let galley = p.layout_no_wrap(
                current,
                FontId::monospace(11.5),
                if active { t.accent } else { t.text },
            );
            let key = Rect::from_center_size(
                r.right_center() - vec2(galley.size().x / 2. + 15., 0.),
                galley.size() + vec2(16., 8.),
            );
            p.rect_filled(key, 5., t.panel);
            p.rect_stroke(
                key,
                5.,
                Stroke::new(1_f32, if active { t.accent } else { t.line() }),
                StrokeKind::Inside,
            );
            p.galley(key.center() - galley.size() / 2., galley, t.text);
            if hit.clicked() {
                self.capture = if active { None } else { Some(a) };
                self.key_error.clear();
            }
            if active && !self.key_error.is_empty() {
                let err = row(ui, 29.);
                label(
                    ui.painter(),
                    err.left_center() + vec2(6., 0.),
                    Align2::LEFT_CENTER,
                    &self.key_error,
                    12.,
                    C::LIGHT_RED,
                );
            }
        }
    }

    pub(super) fn palette_ui(&mut self, ui: &mut Ui, t: Theme) {
        let mut changed = false;
        let import = row(ui, 32.);
        let title = if self.settings.colors.overrides[palette::CUSTOM]
            .iter()
            .any(Option::is_some)
        {
            crate::i18n::tr("Replace custom palette from JSON…")
        } else {
            crate::i18n::tr("Import palette from JSON…")
        };
        if button(ui, import, title, t, false) {
            self.window.pick_theme = true;
        }
        if let Some(err) = self.window.theme_error {
            ui.colored_label(C::LIGHT_RED, err);
        }
        ui.add_space(8.);
        if choices(
            ui,
            t,
            "palette",
            &palette::NAMES.map(crate::i18n::tr),
            &mut self.settings.colors.preset,
        ) {
            self.hex.clear();
            changed = true;
        }
        ui.add_space(10.);
        let colors = self.settings.colors.colors();
        let demo = row(ui, 82.);
        let p = ui.painter();
        p.rect_filled(demo, 8., colors[palette::BACKGROUND]);
        let at = demo.min + vec2(14., 10.);
        let font = FontId::monospace(13.);
        let prompt = p.text(
            at,
            Align2::LEFT_TOP,
            "PS D:\\work> ",
            font.clone(),
            colors[if self.settings.color_prompt {
                palette::PROMPT
            } else {
                palette::TEXT
            }],
        );
        let input = p.text(
            prompt.right_top(),
            Align2::LEFT_TOP,
            "cargo test",
            font.clone(),
            colors[palette::TEXT],
        );
        p.rect_filled(
            box_at(input.right() + 3., at.y, 2., 17.),
            0.,
            colors[palette::CURSOR],
        );
        for (i, text) in ["ok", "info", "warn", "error", "debug"].iter().enumerate() {
            p.text(
                at + vec2(i as f32 * 61., 23.),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                colors[[2, 4, 3, 1, 5][i]],
            );
        }
        p.rect_filled(
            Rect::from_min_size(at + vec2(0., 46.), vec2(110., 18.)),
            2.,
            colors[palette::SELECTION],
        );
        p.text(
            at + vec2(4., 46.),
            Align2::LEFT_TOP,
            crate::i18n::tr("selection"),
            font,
            C::WHITE,
        );
        caption(ui, crate::i18n::tr("Terminal and interface"), t);
        for j in 0..3 {
            let line = row(ui, 32.);
            for col in 0..2 {
                let i = palette::TEXT + j * 2 + col;
                let b = box_at(
                    line.left() + line.width() / 2. * col as f32,
                    line.top(),
                    line.width() / 2. - 3.,
                    31.,
                );
                let hit = item(ui, ui.id().with(("color", i)), b, self.swatch == i, t);
                let swatch =
                    Rect::from_center_size(b.left_center() + vec2(15., 0.), vec2(17., 17.));
                ui.painter().rect_filled(swatch, 4., colors[i]);
                ui.painter().rect_stroke(
                    swatch,
                    4.,
                    Stroke::new(1_f32, t.muted.gamma_multiply(0.65)),
                    StrokeKind::Inside,
                );
                label(
                    ui.painter(),
                    b.left_center() + vec2(30., 0.),
                    Align2::LEFT_CENTER,
                    crate::i18n::tr(palette::LABELS[i]),
                    12.5,
                    t.text,
                );
                if hit.clicked() {
                    self.swatch = i;
                    self.hex.clear();
                }
            }
        }
        caption(ui, crate::i18n::tr("ANSI · regular and bright colors"), t);
        for j in 0..2 {
            let line = row(ui, 31.);
            let step = line.width() / 8.;
            for col in 0..8 {
                let i = j * 8 + col;
                let b = box_at(line.left() + step * col as f32, line.top(), step, 31.).shrink(3.);
                let hit = ui
                    .interact(b, ui.id().with(("ansi", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::tr(palette::LABELS[i]));
                ui.painter().rect_filled(b, 5., colors[i]);
                if self.swatch == i || hit.hovered() {
                    ui.painter().rect_stroke(
                        b.expand(2.),
                        6.,
                        Stroke::new(1.5_f32, t.text),
                        StrokeKind::Inside,
                    );
                }
                if hit.clicked() {
                    self.swatch = i;
                    self.hex.clear();
                }
            }
        }
        let idx = self.swatch;
        let c = colors[idx];
        let custom = &mut self.settings.colors.overrides[self.settings.colors.preset];
        let field = row(ui, 42.);
        label(
            ui.painter(),
            field.left_center() + vec2(4., 0.),
            Align2::LEFT_CENTER,
            crate::i18n::tr(palette::LABELS[idx]),
            13.,
            t.text,
        );
        let input = box_at(field.right() - 174., field.top() + 7., 91., 28.);
        let edit = ui.put(
            input,
            egui::TextEdit::singleline(&mut self.hex)
                .char_limit(7)
                .font(FontId::monospace(13.))
                .hint_text(palette::hex(c)),
        );
        if edit.changed() {
            if let Some(new) = palette::parse(&self.hex) {
                custom[idx] = Some(new);
                changed = true;
            }
        }
        if !self.hex.is_empty() && palette::parse(&self.hex).is_none() {
            ui.painter().rect_stroke(
                input,
                5.,
                Stroke::new(1_f32, C::LIGHT_RED),
                StrokeKind::Inside,
            );
        }
        if button(
            ui,
            box_at(field.right() - 76., field.top() + 7., 76., 28.),
            crate::i18n::tr("Reset"),
            t,
            false,
        ) {
            custom[idx] = None;
            self.hex.clear();
            changed = true;
        }
        let mut channels = [c.r(), c.g(), c.b()];
        for (i, ch) in channels.iter_mut().enumerate() {
            let line = row(ui, 29.);
            label(
                ui.painter(),
                line.left_center() + vec2(5., 0.),
                Align2::LEFT_CENTER,
                ["R", "G", "B"][i],
                13.,
                [C::LIGHT_RED, C::LIGHT_GREEN, C::LIGHT_BLUE][i],
            );
            ui.spacing_mut().slider_width = line.width() - 87.;
            let slide = ui.put(
                box_at(line.left() + 24., line.top(), line.width() - 24., 28.),
                egui::Slider::new(ch, 0..=255),
            );
            if slide.changed() {
                self.hex.clear();
                changed = true;
            }
        }
        if channels != [c.r(), c.g(), c.b()] {
            custom[idx] = Some(C::from_rgb(channels[0], channels[1], channels[2]));
        }
        ui.add_space(6.);
        let check = row(ui, 31.);
        changed |= ui
            .put(
                check,
                egui::Checkbox::new(
                    &mut self.settings.color_prompt,
                    crate::i18n::tr("Highlight prompt path in PowerShell and CMD"),
                ),
            )
            .changed();
        ui.add_space(6.);
        let reset = row(ui, 31.);
        if button(
            ui,
            reset,
            crate::i18n::tr("Reset current palette"),
            t,
            false,
        ) {
            *custom = [None; palette::COUNT];
            self.hex.clear();
            changed = true;
        }
        if changed {
            self.save();
        }
    }

    pub(super) fn layout_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme) {
        let Some(tab) = self.tabs.get(self.current) else {
            return;
        };
        let count = tab.panes.len();
        let mode = tab.mode;
        let focus = tab.focus;
        label(
            ui.painter(),
            r.min + vec2(16., 23.),
            Align2::LEFT_CENTER,
            crate::i18n::tr("Tabs and panes"),
            17.,
            t.text,
        );
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 42., r.top() + 8., 30., 30.),
            Icon::Close,
            crate::i18n::tr("Close"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(box_at(
            r.left() + 12.,
            r.top() + 45.,
            r.width() - 24.,
            r.height() - 57.,
        )));
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut child, |ui| {
                let title = row(ui, 34.);
                let edit = ui.put(
                    box_at(title.left(), title.top() + 2., title.width() - 75., 29.),
                    egui::TextEdit::singleline(&mut self.group_name)
                        .hint_text(if count > 1 {
                            crate::i18n::tr("Group name")
                        } else {
                            crate::i18n::tr("Tab name")
                        })
                        .char_limit(24),
                );
                if button(
                    ui,
                    box_at(title.right() - 69., title.top() + 2., 69., 29.),
                    crate::i18n::tr("Done"),
                    t,
                    false,
                ) || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    let tab = &mut self.tabs[self.current];
                    let name = self.group_name.trim().to_owned();
                    if tab.group() {
                        tab.title = name;
                    } else {
                        tab.panes[0].title = name;
                    }
                    self.panel = None;
                }
                if count > 1 {
                    ui.add_space(8.);
                    let line = row(ui, 56.);
                    let w = line.width() / 4.;
                    for (i, (layout, name, glyph)) in Layout::MODES.iter().enumerate() {
                        let b = box_at(line.left() + i as f32 * w, line.top(), w - 2., 54.);
                        let hit = item(ui, ui.id().with(("mode", i)), b, *layout == mode, t);
                        let color = if *layout == mode { t.accent } else { t.text };
                        icon(ui.painter(), *glyph, b.center() - vec2(0., 10.), color);
                        label(
                            ui.painter(),
                            b.center() + vec2(0., 11.),
                            Align2::CENTER_CENTER,
                            crate::i18n::tr(name),
                            12.,
                            color,
                        );
                        if hit.clicked() {
                            self.tabs[self.current].change_layout(*layout);
                            self.panel = None;
                        }
                    }
                }
                ui.add_space(6.);
                for (i, (name, glyph)) in [
                    (crate::i18n::tr("Add pane on the right"), Icon::SplitRight),
                    (crate::i18n::tr("Add pane below"), Icon::SplitDown),
                    (crate::i18n::tr("Group with next tab"), Icon::Stack),
                    (crate::i18n::tr("Tile all tabs"), Icon::Grid),
                    (crate::i18n::tr("Detach active pane"), Icon::Detach),
                    (crate::i18n::tr("Ungroup into tabs"), Icon::Stack),
                    (
                        if count > 1 {
                            crate::i18n::tr("Close active pane")
                        } else {
                            crate::i18n::tr("Close tab")
                        },
                        Icon::Close,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    if (matches!(i, 2 | 3) && self.tabs.len() < 2)
                        || (matches!(i, 4 | 5) && count <= 1)
                    {
                        continue;
                    }
                    let r = row(ui, 33.);
                    let hit = item(ui, ui.id().with(("operation", i)), r, false, t);
                    let ink = if i == 6 { C::LIGHT_RED } else { t.text };
                    icon(ui.painter(), glyph, r.left_center() + vec2(17., 0.), ink);
                    label(
                        ui.painter(),
                        r.left_center() + vec2(36., 0.),
                        Align2::LEFT_CENTER,
                        name,
                        13.,
                        ink,
                    );
                    if hit.clicked() {
                        self.panel = None;
                        match i {
                            0 | 1 => self.split(ui.ctx(), i == 1),
                            2 | 3 => self.join_next(ui.ctx(), i == 3),
                            4 => self.detach(focus),
                            5 => self.ungroup(),
                            _ => self.close(ui.ctx(), self.current, true),
                        }
                        return;
                    }
                }
                ui.add_space(6.);
                ui.label(
                    egui::RichText::new(crate::i18n::tr(
                        "Drag a tab to a window edge to split, or onto another tab to group them.",
                    ))
                    .size(12.)
                    .color(t.muted),
                );
            });
    }

    pub(super) fn close_group_ui(&mut self, ui: &Ui, r: Rect, t: Theme) {
        let Some(idx) = self
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == self.closing)
        else {
            self.panel = None;
            return;
        };
        label(
            ui.painter(),
            r.min + vec2(20., 32.),
            Align2::LEFT_CENTER,
            crate::i18n::tr("Close the entire group?"),
            18.,
            t.text,
        );
        label(
            ui.painter(),
            r.min + vec2(20., 70.),
            Align2::LEFT_CENTER,
            localized_format!(
                "All sessions in this group will end ({})",
                "Будут завершены все сеансы группы ({})",
                "Se cerrarán todas las sesiones del grupo ({})",
                self.tabs[idx].panes.len()
            ),
            14.,
            t.muted,
        );
        if button(
            ui,
            box_at(r.right() - 277., r.bottom() - 54., 98., 34.),
            crate::i18n::tr("Cancel"),
            t,
            false,
        ) {
            self.panel = None;
        }
        if button(
            ui,
            box_at(r.right() - 170., r.bottom() - 54., 150., 34.),
            crate::i18n::tr("Close group"),
            t,
            true,
        ) {
            self.remove_tab(ui.ctx(), idx);
        }
    }
}
