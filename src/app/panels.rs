use super::chrome::{FOOTER, HEADER};
use super::*;
use crate::ui::{badge, box_at, icon, label, mix, tool, Icon};
use egui::{Id, StrokeKind};

mod colors;
mod customization;
mod launcher;
mod library;
mod preferences;
mod update_page;
pub(super) use colors::Swatch;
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

fn theme_tile(ui: &Ui, r: Rect, index: usize, name: &str, settings: &Settings, t: Theme) -> bool {
    let style = Theme::interface(index, settings.interface[index]);
    let selected = settings.theme == index;
    let hit = ui
        .interact(r, ui.id().with(("scheme", index)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let hover = t.hover(&hit);
    p.rect_filled(r, 8., mix(style.base, style.active, hover * 0.4));
    let frame = if selected {
        style.accent_text
    } else {
        mix(t.line(), t.muted, hover)
    };
    p.rect_stroke(
        r,
        8.,
        Stroke::new(if selected { 1.6_f32 } else { 1.0_f32 }, frame),
        StrokeKind::Inside,
    );
    let compact = r.width() < 94.;
    let inset = if compact { 8. } else { 12. };
    let origin = r.min + vec2(inset, 13.);
    let scale = ((r.width() - inset - 24.) / 50.).clamp(0., 1.);
    for (x, y, w, c) in [
        (0., 0., 12., style.accent),
        (16., 0., 27., style.text),
        (0., 8., 33., style.muted),
        (37., 8., 13., style.accent),
        (0., 16., 20., style.muted),
    ] {
        p.rect_filled(
            Rect::from_min_size(origin + vec2(x * scale, y), vec2(w * scale, 3.)),
            2.,
            c,
        );
    }
    crate::ui::short_label(
        ui,
        r.shrink2(vec2(inset, 0.)).with_min_y(r.bottom() - 34.),
        name,
        if compact { 12. } else { 13. },
        style.text,
    );
    if selected {
        icon(
            p,
            Icon::Check,
            r.right_top() + vec2(-15., 16.),
            style.accent_text,
        );
    }
    hit.clicked()
}

impl Velox {
    pub(super) fn overlays(&mut self, ctx: &Context, t: Theme) {
        if self.panel != Some(Panel::Settings) || self.page != Page::Colors {
            colors::dismiss_picker(ctx);
        }
        let screen = ctx.screen_rect();
        let intent = self.panel;
        for panel in [
            Panel::Workspaces,
            Panel::Commands,
            Panel::Suggestions,
            Panel::Profiles,
            Panel::Find,
            Panel::Quick,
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
                Panel::Workspaces => (
                    screen.width().min(560.) - 24.,
                    space.min(228. + 54. * self.spaces.saved.len().clamp(1, 4) as f32),
                ),
                Panel::Commands | Panel::Suggestions => (
                    (if panel == Panel::Suggestions {
                        580_f32
                    } else {
                        478_f32
                    })
                    .min(screen.width() - 20.),
                    space.min(66. + self.command_rows as f32 * 35.),
                ),
                Panel::Quick => (368., space.min(265.)),
                Panel::Settings => continue,
                Panel::Layout => (
                    362.,
                    space.min(if self.tabs.get(self.current).is_some_and(Tab::group) {
                        484.
                    } else {
                        331.
                    }),
                ),
                Panel::CloseGroup => (412., 166.),
                Panel::Profiles => (
                    296.,
                    (88. + self.profiles.len() as f32 * 36.
                        + self.session_position().1 as f32 * 34.)
                        .min(space)
                        .min(468.),
                ),
                Panel::Find => (455., 88.),
                Panel::Paste => (442., space.min(258.)),
            };
            let x = match panel {
                Panel::Profiles => self.menu_x.clamp(10., screen.width() - w - 10.),
                Panel::Paste
                | Panel::CloseGroup
                | Panel::Commands
                | Panel::Suggestions
                | Panel::Workspaces => (screen.width() - w) / 2.,
                _ => screen.right() - w - 10.,
            };
            let shift = 1. - f;
            let pos = match panel {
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
            if matches!(panel, Panel::Paste | Panel::CloseGroup) {
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, id.with("dim")));
                p.rect_filled(screen, 0., C::from_black_alpha((f * 120.) as u8));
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
                        Panel::Workspaces => self.library_ui(ui, r, t, showing),
                        Panel::Commands | Panel::Suggestions => {
                            self.commands_ui(ui, r, t, showing, panel == Panel::Suggestions)
                        }
                        Panel::Profiles => self.profiles_ui(ui, r, t),
                        Panel::Settings => unreachable!(),
                        Panel::Quick => self.quick_ui(ui, r, t),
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
                    badge(p, r.left_center() + vec2(18., 0.), profile, t);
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
                if self.tab_count() > 0 {
                    ui.add_space(4.);
                    let at = ui.cursor().min;
                    ui.painter().hline(
                        at.x..=at.x + ui.available_width(),
                        at.y,
                        Stroke::new(1_f32, t.line()),
                    );
                    caption(ui, crate::i18n::tr("Open tabs"), t);
                    let mut select = None;
                    let current = self.session_position().0;
                    for (i, (slot, member)) in self.sessions().enumerate() {
                        let name = self.session_caption(slot, member);
                        let r = row(ui, 34.);
                        let active = i == current;
                        let hit = item(ui, ui.id().with(("switch", i)), r, active, t);
                        let p = ui.painter();
                        label(
                            p,
                            r.left_center() + vec2(18., 0.),
                            Align2::CENTER_CENTER,
                            i + 1,
                            12.,
                            t.muted,
                        );
                        crate::ui::short_label(
                            ui,
                            r.with_min_x(r.left() + 38.).with_max_x(r.right() - 34.),
                            &name,
                            13.5,
                            t.text,
                        );
                        if active {
                            icon(
                                p,
                                Icon::Check,
                                r.right_center() - vec2(17., 0.),
                                t.accent_text,
                            );
                        }
                        if hit.clicked() {
                            select = Some((slot, member));
                        }
                    }
                    if let Some((slot, member)) = select {
                        self.select_session(slot, member);
                    }
                }
            });
    }

    fn search_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme, active: bool) {
        use crate::i18n::tr;
        let mid = r.top() + 27.;
        let field = box_at(r.left() + 10., mid - 17., r.width() - 124., 34.);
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
            egui::TextEdit::singleline(&mut self.search.options.text)
                .char_limit(512)
                .font(FontId::proportional(14.))
                .text_color(t.text)
                .hint_text(tr("Search history"))
                .frame(false),
        );
        if active {
            edit.request_focus();
        }
        let mut direction = ui.input(|i| {
            if !i.key_pressed(Key::Enter) {
                0
            } else if i.modifiers.shift {
                -1
            } else {
                1
            }
        });
        for (i, glyph, hint, step) in [
            (0, "↑", tr("Find previous   Enter"), 1),
            (1, "↓", tr("Find next   Shift+Enter"), -1),
        ] {
            let b = box_at(r.right() - 109. + 34. * i as f32, mid - 16., 32., 32.);
            if item(ui, ui.id().with(glyph), b, false, t)
                .on_hover_text(hint)
                .clicked()
            {
                direction = step;
            }
            label(
                ui.painter(),
                b.center(),
                Align2::CENTER_CENTER,
                glyph,
                17.,
                t.text,
            );
        }
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 41., mid - 16., 32., 32.),
            Icon::Close,
            tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
            return;
        }
        let mut changed = edit.changed();
        for (i, glyph, hint, on) in [
            (0, "Aa", tr("Match case"), &mut self.search.options.case),
            (
                1,
                ".*",
                tr("Regular expression"),
                &mut self.search.options.pattern,
            ),
        ] {
            let b = box_at(r.left() + 10. + 42. * i as f32, r.bottom() - 36., 38., 28.);
            if item(ui, ui.id().with(glyph), b, *on, t)
                .on_hover_text(hint)
                .clicked()
            {
                *on = !*on;
                changed = true;
            }
            label(
                ui.painter(),
                b.center(),
                Align2::CENTER_CENTER,
                glyph,
                14.,
                if *on { t.accent_text } else { t.muted },
            );
        }
        if active {
            if changed {
                self.search.reset();
            }
            if let Some(tab) = self.tabs.get_mut(self.current) {
                let pane = &mut tab.panes[tab.focus];
                if changed {
                    pane.clear_selection();
                }
                if let Some(hit) = self.search.advance(ui.ctx(), &pane.session, direction) {
                    pane.highlight(hit);
                    ui.ctx().request_repaint();
                }
            }
        }
        label(
            ui.painter(),
            r.right_bottom() - vec2(16., 22.),
            Align2::RIGHT_CENTER,
            self.search.status(),
            12.5,
            t.muted,
        );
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
                if i == 1 { t.on_accent() } else { t.text },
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
