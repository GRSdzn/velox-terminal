use super::*;
use crate::keys::Bindings;

pub(super) fn choices(ui: &mut Ui, t: Theme, id: &str, names: &[&str], value: &mut usize) -> bool {
    let r = row(ui, 34.);
    let p = ui.painter();
    p.rect_filled(r, 7., t.panel);
    let w = r.width() / names.len() as f32;
    // Animate the selected index. A width change is a layout update, not a selection change.
    let left = t.tween(ui.ctx(), ui.id().with(("choices", id)), *value as f32) * w;
    p.rect_filled(
        box_at(r.left() + left, r.top(), w, 34.).shrink(3.),
        5.,
        t.active,
    );
    let mut next = *value;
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
        let font = FontId::proportional(12.5);
        let width = p.layout_no_wrap(name.into(), font, ink).size().x;
        let size = 12.5 * ((cell.width() - 6.) / width).clamp(0.82, 1.);
        label(
            &ui.painter_at(cell),
            cell.center(),
            Align2::CENTER_CENTER,
            name,
            size,
            ink,
        );
        if resp.clicked() {
            next = i;
        }
    }
    let changed = next != *value;
    *value = next;
    changed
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
        if primary { t.on_accent() } else { t.text },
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
    let text = p.layout(
        name.into(),
        FontId::proportional(14.),
        t.text,
        (r.width() - 55.).max(60.),
    );
    p.galley(
        r.left_center() + vec2(4., -text.size().y * 0.5),
        text,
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
        mix(t.text, t.on_accent(), amount),
    );
    hit.clicked()
}

pub(super) fn slider(
    ui: &mut Ui,
    t: Theme,
    name: &str,
    value: &mut u8,
    end: u8,
    suffix: &str,
) -> bool {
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
        ui.visuals_mut().selection.stroke.color = t.on_accent();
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
        let dropdown = row(ui, 38.).shrink2(vec2(0., 2.));
        let active = self.window.dropdown_active();
        let title = if active {
            crate::i18n::tr("Restore window")
        } else {
            crate::i18n::tr("Drop-down terminal")
        };
        if button(
            ui,
            dropdown,
            &format!("{title}    {}", s.keys.display(Action::DropDown)),
            t,
            active,
        ) {
            self.window.toggle_dropdown();
        }
        dirty |= switch(
            ui,
            t,
            crate::i18n::tr("Global shortcut for drop-down terminal"),
            &mut s.global_dropdown,
        );
        if s.global_dropdown && self.window.shortcut_failed() {
            ui.colored_label(
                C::LIGHT_RED,
                crate::i18n::tr("Shortcut unavailable. Choose a different one."),
            );
        }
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
        let query = self.settings_query.trim().to_lowercase();
        for &a in Action::ALL {
            if !Page::Keys.matches(&query)
                && !query
                    .split_whitespace()
                    .all(|word| self.settings.keys.tip(a).to_lowercase().contains(word))
            {
                continue;
            }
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
                if active { t.accent_text } else { t.text },
            );
            let current = if active {
                crate::i18n::tr("Press keys…").into()
            } else {
                self.settings.keys.display(a)
            };
            let galley = p.layout_no_wrap(
                current,
                FontId::monospace(11.5),
                if active { t.accent_text } else { t.text },
            );
            let key = Rect::from_center_size(
                r.right_center() - vec2(galley.size().x / 2. + 15., 0.),
                galley.size() + vec2(16., 8.),
            );
            p.rect_filled(key, 5., t.panel);
            p.rect_stroke(
                key,
                5.,
                Stroke::new(1_f32, if active { t.accent_text } else { t.line() }),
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
                    let colors = row(ui, 32.);
                    let tab = &mut self.tabs[self.current];
                    label(
                        ui.painter(),
                        colors.left_center(),
                        Align2::LEFT_CENTER,
                        crate::i18n::tr("Group color"),
                        13.,
                        t.muted,
                    );
                    for (n, color) in Tab::colors(t).into_iter().enumerate() {
                        let center = colors.right_center() - vec2(133. - 30. * n as f32, 0.);
                        let hit = ui
                            .interact(
                                Rect::from_center_size(center, vec2(28., 28.)),
                                ui.id().with(("color", n)),
                                Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if hit.clicked() {
                            tab.color = Some(n);
                        }
                        ui.painter().circle_filled(center, 8., color);
                        if hit.hovered() || tab.tint(t) == t.readable(color) {
                            ui.painter()
                                .circle_stroke(center, 11., Stroke::new(1.5_f32, t.text));
                        }
                    }
                    ui.add_space(8.);
                    let line = row(ui, 56.);
                    let w = line.width() / 4.;
                    for (i, (layout, name, glyph)) in Layout::MODES.iter().enumerate() {
                        let b = box_at(line.left() + i as f32 * w, line.top(), w - 2., 54.);
                        let hit = item(ui, ui.id().with(("mode", i)), b, *layout == mode, t);
                        let color = if *layout == mode {
                            t.accent_text
                        } else {
                            t.text
                        };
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
                        || (i == 6 && count == 1 && self.tabs[self.current].pinned)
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
        let targets: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                !t.pinned && self.closing.as_ref().is_some_and(|ids| ids.contains(&t.id))
            })
            .map(|(i, _)| i)
            .collect();
        if self.closing.is_some() && targets.is_empty() {
            self.panel = None;
            return;
        }
        let (title, confirm) = match targets.as_slice() {
            [] => ("Close this window?", "Close window"),
            [i] if self.tabs[*i].group() => ("Close the entire group?", "Close group"),
            _ => ("Close these tabs?", "Close tabs"),
        };
        let title = crate::i18n::tr(title);
        let sessions = if targets.is_empty() {
            self.running()
        } else {
            targets.iter().map(|&i| self.tabs[i].panes.len()).sum()
        };
        label(
            ui.painter(),
            r.min + vec2(20., 32.),
            Align2::LEFT_CENTER,
            title,
            18.,
            t.text,
        );
        label(
            ui.painter(),
            r.min + vec2(20., 70.),
            Align2::LEFT_CENTER,
            localized_format!(
                "Shell sessions will end · {}",
                "Будут завершены сеансы оболочек · {}",
                "Se cerrarán las sesiones · {}",
                sessions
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
            crate::i18n::tr(confirm),
            t,
            true,
        ) {
            if !targets.is_empty() {
                self.closing = None;
                for index in targets.into_iter().rev() {
                    self.remove_tab(ui.ctx(), index);
                }
            } else {
                self.close_approved = true;
                self.panel = None;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}
