//! Header menus share the same visual order as the strip and the sidebar.
use super::{tabs::Item, *};
use crate::{
    i18n::tr,
    ui::{badge, box_at, icon, label, mix, short_label, tool, Icon},
};
use egui::{CursorIcon, Id, PopupCloseBehavior, Response};

fn list_id(ctx: &Context) -> Id {
    Id::new(("velox-tab-list", ctx.viewport_id()))
}

pub(super) fn list_open(ctx: &egui::Context) -> bool {
    let id = list_id(ctx);
    ctx.memory(|m| m.is_popup_open(id))
}

fn popup(ui: &Ui, mut anchor: Response, id: Id, width: f32, contents: impl FnOnce(&mut Ui)) {
    // Align the flyout with the right edge even on its first frame.
    anchor.rect.min.x = (anchor.rect.right() - width).max(8.);
    anchor.rect.max.x = anchor.rect.min.x + width;
    anchor.rect.max.y = chrome::HEADER + 4.;
    egui::popup_below_widget(
        ui,
        id,
        &anchor,
        PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.spacing_mut().item_spacing = vec2(0., 0.);
            contents(ui);
        },
    );
}

fn menu_row(ui: &mut Ui, id: Id, height: f32, selected: bool, t: Theme) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let hit = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let fill = if selected {
        mix(t.active, t.accent, 0.10)
    } else {
        t.active.gamma_multiply(t.hover(&hit))
    };
    ui.painter().rect_filled(r.shrink(1.), 7., fill);
    hit
}

impl Velox {
    pub(super) fn open_tab_list(&mut self, ctx: &egui::Context) {
        if self.tab_count() == 0 {
            return;
        }
        if self.panel != Some(Panel::Settings) {
            self.panel = None;
        }
        self.strip.query.clear();
        self.strip.result = self.session_position().0;
        let id = list_id(ctx);
        ctx.memory_mut(|m| m.open_popup(id));
    }

    // Keep the terminal grid unchanged when the header is hidden in focus mode.
    pub(super) fn focus_tab_list(&mut self, ui: &Ui, t: Theme) {
        let anchor = box_at(ui.max_rect().center().x + 195., 0., 1., 1.);
        let hit = ui.interact(anchor, list_id(ui.ctx()).with("focus"), Sense::hover());
        popup(ui, hit, list_id(ui.ctx()), 392., |ui| self.tabs_list(ui, t));
    }

    pub(super) fn tools_menu(&mut self, ui: &Ui, rect: Rect, t: Theme) {
        let id = ui.id().with("tools-menu");
        let hit = tool(
            ui,
            ui.id().with("tools"),
            rect,
            Icon::More,
            tr("More actions"),
            ui.memory(|m| m.is_popup_open(id)),
            t,
        );
        if hit.clicked() {
            if self.panel != Some(Panel::Settings) {
                self.panel = None;
            }
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        popup(ui, hit, id, 350., |ui| {
            let max_height = ui.ctx().screen_rect().height() - chrome::HEADER - 34.;
            ui.set_max_height(max_height);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, (glyph, action)) in [
                        (Icon::Commands, Action::Commands),
                        (Icon::Search, Action::Find),
                        (Icon::Folder, Action::Workspaces),
                        (Icon::Grid, Action::Layout),
                        (Icon::SplitRight, Action::Right),
                        (Icon::SplitDown, Action::Below),
                        (Icon::Maximize, Action::Focus),
                        (Icon::Tune, Action::Quick),
                        (Icon::Gear, Action::Settings),
                        (Icon::Maximize, Action::NewWindow),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if i == 3 || i == 7 {
                            let y = ui.cursor().min.y + 4.;
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                y,
                                Stroke::new(1_f32, t.line()),
                            );
                            ui.add_space(9.);
                        }
                        let row = menu_row(ui, id.with(i), 35., false, t);
                        let r = row.rect;
                        icon(
                            ui.painter(),
                            glyph,
                            r.left_center() + vec2(17., 0.),
                            t.muted,
                        );
                        let shortcut = ui.painter().text(
                            r.right_center() - vec2(12., 0.),
                            Align2::RIGHT_CENTER,
                            self.settings.keys.display(action),
                            FontId::proportional(12.),
                            t.muted,
                        );
                        short_label(
                            ui,
                            r.with_min_x(r.left() + 36.)
                                .with_max_x(shortcut.left() - 8.),
                            action.label(),
                            13.5,
                            t.text,
                        );
                        if row.clicked() {
                            ui.memory_mut(|m| m.close_popup());
                            self.panel = None;
                            self.perform(ui.ctx(), action, None);
                        }
                    }
                });
        });
    }

    pub(super) fn tab_switcher(&mut self, ui: &Ui, r: Rect, arrows: bool, t: Theme) {
        let id = list_id(ui.ctx());
        let open = list_open(ui.ctx());
        if arrows {
            for (right, x, glyph, action) in [
                (false, r.left(), Icon::Back, Action::Prev),
                (true, r.right() - 24., Icon::Chevron, Action::Next),
            ] {
                if tool(
                    ui,
                    id.with(right),
                    box_at(x, r.top(), 24., r.height()),
                    glyph,
                    &self.settings.keys.tip(action),
                    false,
                    t,
                )
                .clicked()
                {
                    self.step_tab(right);
                }
            }
        }
        let body = if arrows { r.shrink2(vec2(24., 0.)) } else { r };
        let hit = ui
            .interact(body, id.with("button"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(self.settings.keys.tip(Action::TabSearch));
        let hover = if open { 1. } else { t.hover(&hit) };
        let p = ui.painter();
        p.rect_filled(
            body.shrink(1.),
            7.,
            mix(t.active, t.accent, hover * 0.12).gamma_multiply(0.60 + 0.40 * hover),
        );
        let ink = mix(t.text, t.accent_text, hover);
        let (pos, count) = self.session_position();
        let text = if body.width() >= 60. {
            format!("{}/{}", pos + 1, count)
        } else {
            count.to_string()
        };
        if body.width() < 60. {
            icon(p, Icon::Stack, body.left_center() + vec2(14., 0.), t.muted);
        }
        label(
            p,
            body.center() + vec2(if body.width() >= 60. { -7. } else { 4. }, 0.),
            Align2::CENTER_CENTER,
            text,
            12.,
            ink,
        );
        icon(p, Icon::Down, body.right_center() - vec2(10., 0.), ink);
        if hit.clicked() {
            if open {
                ui.memory_mut(|m| m.close_popup());
            } else {
                self.open_tab_list(ui.ctx());
            }
        }
        popup(ui, hit, id, 392., |ui| self.tabs_list(ui, t));
    }

    // The popup and Ctrl+Tab both visit individual sessions, including hidden ones.
    pub(super) fn session_position(&self) -> (usize, usize) {
        let slot = self.active_slot();
        let member = match self.tab_at(slot) {
            Some(Item::Shell(i)) => self.tabs[i].focus,
            _ => 0,
        };
        let count = self.tabs.iter().map(|t| t.panes.len()).sum::<usize>()
            + usize::from(self.settings_open);
        (self.session_number(slot, member) - 1, count)
    }

    fn results(&self, query: &str) -> Vec<(usize, usize, usize)> {
        let number = query
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=self.session_position().1).contains(n));
        let matches = |s: &str| s.to_lowercase().contains(query);
        self.sessions()
            .enumerate()
            .filter_map(|(n, (slot, member))| {
                let found = if let Some(index) = number {
                    index == n + 1
                } else if query.is_empty() {
                    true
                } else if let Some(Item::Shell(i)) = self.tab_at(slot) {
                    let tab = &self.tabs[i];
                    let pane = &tab.panes[member];
                    matches(&tab.title())
                        || matches(pane.label())
                        || matches(pane.session.profile.name)
                        || pane
                            .session
                            .directory
                            .as_ref()
                            .is_some_and(|p| matches(&p.to_string_lossy()))
                } else {
                    matches(tr("Settings")) || "settings".contains(query)
                };
                found.then_some((slot, member, n + 1))
            })
            .collect()
    }

    fn tabs_list(&mut self, ui: &mut Ui, t: Theme) {
        // A popup remembers its last size, which may have been just one
        // search result. Set the bounds before positioning the search field.
        const ROW: f32 = 46.;
        let room = ui.ctx().screen_rect().height() - chrome::HEADER - 84.;
        let height = (room / ROW).floor().clamp(1., 7.) * ROW;
        ui.set_max_height(45. + height);
        let last_height = ui.id().with("results-height");
        let resized = ui.data_mut(|d| {
            let old = d.get_temp::<f32>(last_height);
            d.insert_temp(last_height, height);
            old != Some(height)
        });
        let field = ui
            .allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover())
            .0;
        ui.painter().rect_filled(field, 7., t.panel);
        icon(
            ui.painter(),
            Icon::Search,
            field.left_center() + vec2(18., 0.),
            t.muted,
        );
        let edit = ui.put(
            field
                .shrink2(vec2(0., 7.))
                .with_min_x(field.left() + 34.)
                .with_max_x(field.right() - 12.),
            egui::TextEdit::singleline(&mut self.strip.query)
                .hint_text(tr("Find a tab or folder"))
                .char_limit(100)
                .frame(false)
                .text_color(t.text)
                .font(FontId::proportional(14.)),
        );
        edit.request_focus();
        let query = self.strip.query.trim().to_lowercase();
        let slots = self.results(&query);
        if slots.is_empty() {
            let body = ui
                .allocate_exact_size(vec2(ui.available_width(), 55.), Sense::hover())
                .0;
            label(
                ui.painter(),
                body.center(),
                Align2::CENTER_CENTER,
                tr("No results"),
                13.,
                t.muted,
            );
            return;
        }
        let (up, down, enter) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
            )
        });
        if edit.changed() {
            self.strip.result = 0;
        }
        self.strip.result =
            (self.strip.result + slots.len() + usize::from(down) - usize::from(up)) % slots.len();
        let mut target = enter.then_some(slots[self.strip.result]);
        let active = self.active_slot();
        ui.advance_cursor_after_rect(field);
        ui.add_space(7.);
        ui.visuals_mut().clip_rect_margin = 0.;
        egui::ScrollArea::vertical()
            .id_salt("tab-results")
            .animated(false)
            .min_scrolled_height(ROW)
            .drag_to_scroll(ui.input(|i| i.has_touch_screen()))
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (n, &(slot, member, number)) in slots.iter().enumerate() {
                    let selected = slot == active
                        && match self.tab_at(slot) {
                            Some(Item::Shell(i)) => member == self.tabs[i].focus,
                            _ => true,
                        };
                    let focused = n == self.strip.result;
                    let hit = menu_row(ui, ui.id().with(("slot", slot, member)), ROW, focused, t);
                    let r = hit.rect;
                    if focused && (up || down || resized || edit.gained_focus() || edit.changed()) {
                        hit.scroll_to_me(None);
                    }
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let p = ui.painter();
                    let ink = if selected { t.accent_text } else { t.text };
                    label(
                        p,
                        r.left_center() + vec2(16., 0.),
                        Align2::CENTER_CENTER,
                        number,
                        12.,
                        t.muted,
                    );
                    let glyph = r.left_center() + vec2(43., 0.);
                    let title = self.session_caption(slot, member);
                    let detail = match self.tab_at(slot).unwrap() {
                        Item::Settings => {
                            icon(p, Icon::Gear, glyph, t.accent_text);
                            tr("Velox interface").to_owned()
                        }
                        Item::Shell(i) => {
                            let tab = &self.tabs[i];
                            let pane = &tab.panes[member];
                            let s = &pane.session;
                            if tab.group() {
                                icon(p, Icon::Stack, glyph, tab.tint(t));
                            } else {
                                badge(p, glyph, &s.profile, t);
                            }
                            let mut detail = s.profile.name.to_owned();
                            if let Some(dir) = &s.directory {
                                if !tab.group() && title == detail {
                                    detail = dir.display().to_string();
                                } else {
                                    detail.push_str(&format!("  ·  {}", dir.display()));
                                }
                            }
                            if tab.pinned {
                                icon(p, Icon::Pin, r.right_center() - vec2(40., 0.), t.muted);
                            }
                            detail
                        }
                    };
                    if selected {
                        icon(
                            p,
                            Icon::Check,
                            r.right_center() - vec2(17., 0.),
                            t.accent_text,
                        );
                    }
                    let name = box_at(r.left() + 62., r.top() + 4., r.width() - 116., 19.);
                    short_label(ui, name, &title, 13.5, ink);
                    short_label(ui, name.translate(vec2(0., 18.)), &detail, 11.5, t.muted);
                    if hit.clicked() {
                        target = Some((slot, member, number));
                    }
                    hit.on_hover_text(format!("{title}\n{detail}"));
                }
            });
        if let Some((slot, member, _)) = target {
            ui.memory_mut(|m| m.close_popup());
            edit.surrender_focus();
            self.select_session(slot, member);
        }
    }
}
