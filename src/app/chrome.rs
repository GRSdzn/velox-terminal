mod groups;
use super::tabs::Item;
use super::workspace::{pane_menu, PaneAction};
use super::*;
use crate::i18n::tr;
use crate::ui::short_label;
use crate::ui::{badge, box_at, icon, label, mix, tool, Icon};
use egui::{CursorIcon, Id, ResizeDirection as Edge, ViewportCommand as Win};
use groups::Cell;

pub(super) const HEADER: f32 = 48.;
pub(super) const FOOTER: f32 = 30.;

pub(super) fn sidebar_width(screen: Rect, settings: &Settings) -> f32 {
    if settings.sidebar_width == 0 {
        (screen.width() * 0.22).clamp(142., 215.)
    } else {
        (settings.sidebar_width as f32).clamp(142., (screen.width() - 360.).clamp(142., 420.))
    }
}

fn maximized(ctx: &Context) -> bool {
    ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    })
}

fn toggle_size(ctx: &Context) -> Win {
    if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        Win::Fullscreen(false)
    } else {
        Win::Maximized(!maximized(ctx))
    }
}

fn window_buttons(ui: &Ui, t: Theme) -> f32 {
    let rect = ui.max_rect();
    let mut x = rect.right();
    let max = maximized(ui.ctx());
    for (i, symbol, cmd) in [
        (0, Icon::Close, Win::Close),
        (
            1,
            if max { Icon::Restore } else { Icon::Maximize },
            toggle_size(ui.ctx()),
        ),
        (2, Icon::Minus, Win::Minimized(true)),
    ] {
        x -= 42.;
        let r = box_at(x, rect.top(), 42., HEADER);
        let hit = ui.interact(r, ui.id().with(("caption", i)), Sense::click());
        let v = t.hover(&hit);
        let fill = if i == 0 {
            C::from_rgb(204, 52, 70)
        } else {
            t.active
        };
        ui.painter().rect_filled(r, 0., mix(t.panel, fill, v));
        icon(
            ui.painter(),
            symbol,
            r.center(),
            mix(t.muted, if i == 0 { C::WHITE } else { t.text }, v),
        );
        if hit.clicked() {
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
    x
}

pub(super) fn resize_edges(ctx: &Context) {
    if maximized(ctx) {
        return;
    }
    let Some(point) = ctx.pointer_hover_pos() else {
        return;
    };
    let r = ctx.screen_rect();
    let dx = (point.x - r.left()).min(r.right() - point.x);
    let dy = (point.y - r.top()).min(r.bottom() - point.y);
    if dx > 4. && dy > 4. {
        return;
    }
    let (edge, cursor) = match (
        dx < 10.,
        dy < 10.,
        point.x < r.center().x,
        point.y < r.center().y,
    ) {
        (true, true, true, true) => (Edge::NorthWest, CursorIcon::ResizeNwSe),
        (true, true, false, true) => (Edge::NorthEast, CursorIcon::ResizeNeSw),
        (true, true, true, false) => (Edge::SouthWest, CursorIcon::ResizeNeSw),
        (true, true, false, false) => (Edge::SouthEast, CursorIcon::ResizeNwSe),
        (true, false, true, _) => (Edge::West, CursorIcon::ResizeHorizontal),
        (true, false, false, _) => (Edge::East, CursorIcon::ResizeHorizontal),
        (_, _, _, true) => (Edge::North, CursorIcon::ResizeVertical),
        _ => (Edge::South, CursorIcon::ResizeVertical),
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(Win::BeginResize(edge));
    }
}

enum TabAction {
    Mark(bool, bool),
    Batch(browser::Batch),
    Restore(spaces::Snapshot),
    Expand,
    Ungroup,
    Member(PaneAction),
    Pin,
    Collapse,
    Run(Action),
    MoveWindow,
    Close,
    Select,
    Menu,
}

// The strip over an expanded window's tab belongs to the tab, including
// directly above the close button and group picker. Keep those controls small.
fn tab_hit(
    ui: &Ui,
    id: Id,
    tab: Rect,
    body: Rect,
    edge: Option<f32>,
    sense: Sense,
) -> egui::Response {
    let hit = ui.interact(body, id, sense);
    if let Some(top) = edge {
        let strip = Rect::from_min_max(pos2(tab.left(), top), tab.right_top());
        hit | ui.interact(strip, id.with("top-edge"), sense)
    } else {
        hit
    }
}

fn tab_surface(ui: &Ui, hit: &egui::Response, rect: Rect, selected: bool, t: Theme) -> f32 {
    let active = t.fade(ui.ctx(), hit.id.with("active"), selected, 0.085);
    let hover = t.hover(hit);
    let p = ui.painter();
    p.rect_filled(
        rect,
        8.,
        mix(t.active, t.accent, 0.055 * active).gamma_multiply(active.max(hover * 0.52)),
    );
    active
}

// egui's context menus are separate from Memory::any_popup_open. Remember only
// the last pass so removing a tab cannot leave keyboard input blocked.
pub(super) fn context_menu(hit: &egui::Response, contents: impl FnOnce(&mut Ui)) {
    // The menu owns keys from the click itself, including its initial sizing pass.
    hit.context_menu(contents);
    if hit.context_menu_opened() {
        let id = Id::new(("context-menu-pass", hit.ctx.viewport_id()));
        let next = hit.ctx.cumulative_pass_nr() + 1;
        hit.ctx.data_mut(|d| d.insert_temp(id, next));
    }
}

pub(super) fn context_open(ctx: &Context) -> bool {
    let id = Id::new(("context-menu-pass", ctx.viewport_id()));
    ctx.data(|d| d.get_temp::<u64>(id)) == Some(ctx.cumulative_pass_nr())
}

// Shared by the expanded tree and the compact tab's member picker.
fn members(
    ui: &mut Ui,
    tab: &Tab,
    selected: bool,
    drag: &mut Drag,
    t: Theme,
    popup: bool,
) -> Option<PaneAction> {
    let tint = tab.tint(t);
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 4.;
    for (member, pane) in tab.panes.iter().enumerate() {
        let r = ui
            .allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover())
            .0;
        let id = ui.id().with(("member", tab.id, member));
        let detach = r.width() >= 175.;
        let body = box_at(
            r.left() + 6.,
            r.top(),
            r.width() - if detach { 62. } else { 38. },
            r.height(),
        );
        let hit = ui
            .interact(body, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        let on = selected && tab.focus == member;
        let p = ui.painter();
        p.rect_filled(
            r.shrink2(vec2(6., 0.)),
            6.,
            tint.gamma_multiply(if on { 0.11 } else { t.hover(&hit) * 0.07 }),
        );
        p.vline(
            r.left() + 18.,
            r.y_range(),
            Stroke::new(1.5_f32, tint.gamma_multiply(0.55)),
        );
        if on || pane.session.unread() {
            p.circle_filled(
                pos2(r.left() + 18., r.center().y),
                3.,
                if on { tint } else { t.accent_text },
            );
        }
        let name = format!("{}  {}", member + 1, pane.label());
        label(
            &ui.painter_at(body),
            r.left_center() + vec2(29., 0.),
            Align2::LEFT_CENTER,
            &name,
            12.,
            if on { tint } else { t.muted },
        );
        if !popup {
            if ui.is_rect_visible(r) {
                drag.members
                    .push((tab.id, member, r.intersect(ui.clip_rect()), true));
            }
            if let Some(choice) = pane_menu(&hit, member) {
                action = Some(choice);
            }
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            drag.begin(Source {
                tab: tab.id,
                member: Some(member),
            });
            if popup {
                ui.memory_mut(|m| m.close_popup());
            }
        }
        if hit.double_clicked() {
            action = Some(PaneAction::Zoom(member));
        } else if hit.clicked() {
            action = Some(PaneAction::Focus(member));
        }
        if hit.middle_clicked()
            || tool(
                ui,
                id.with("close"),
                box_at(r.right() - 31., r.center().y - 12., 23., 24.),
                Icon::Close,
                crate::i18n::tr("Close this pane"),
                false,
                t,
            )
            .clicked()
        {
            action = Some(PaneAction::Close(member));
        }
        if detach
            && tool(
                ui,
                id.with("detach"),
                box_at(r.right() - 55., r.center().y - 12., 23., 24.),
                Icon::Detach,
                crate::i18n::tr("Detach to a new tab"),
                false,
                t,
            )
            .clicked()
        {
            action = Some(PaneAction::Detach(member));
        }
        if drag.source.is_none() {
            hit.on_hover_text(name);
        }
    }
    action
}

impl Velox {
    pub(super) fn focus_control(&mut self, ctx: &Context, t: Theme) {
        let corner = ctx.screen_rect().right_top() + vec2(-39., 7.);
        if !ctx
            .pointer_hover_pos()
            .is_some_and(|p| p.y < 55. && p.x > corner.x - 20.)
        {
            return;
        }
        egui::Area::new(Id::new("leave-focus"))
            .fixed_pos(corner)
            .movable(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(ui.min_rect().min, vec2(30., 30.));
                ui.set_min_size(rect.size());
                ui.painter().rect_filled(rect, 7., t.surface());
                if tool(
                    ui,
                    ui.id().with("restore"),
                    rect,
                    Icon::Restore,
                    &self.settings.keys.tip(Action::Focus),
                    true,
                    t,
                )
                .clicked()
                {
                    self.focus_mode = false;
                }
            });
    }

    fn settings_tab(&mut self, ui: &Ui, r: Rect, edge: Option<f32>, t: Theme) -> bool {
        let selected = self.panel == Some(Panel::Settings);
        let id = ui.id().with("prefs-tab");
        let close = selected || r.width() >= 126. || ui.rect_contains_pointer(r);
        let body = r.with_max_x(r.right() - if close { 28. } else { 5. });
        let hit = tab_hit(ui, id, r, body, edge, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if ui.is_rect_visible(r) {
            self.drag
                .slots
                .push((self.settings_slot(), r, edge.unwrap_or(r.top())));
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            self.drag.source = Some(workspace::DragSource::Settings);
        }
        let amount = tab_surface(ui, &hit, r, selected, t);
        let ink = mix(t.muted, t.accent_text, amount);
        let show_label = body.width() >= 82.;
        let glyph = if show_label {
            r.left_center() + vec2(15., 0.)
        } else {
            body.center()
        };
        icon(ui.painter(), Icon::Gear, glyph, ink);
        if show_label {
            short_label(
                ui,
                body.with_min_x(r.left() + 28.),
                tr("Settings"),
                if body.width() < 101. { 12. } else { 13. },
                mix(t.muted, t.text, amount),
            );
        }
        let closing = (close
            && tool(
                ui,
                id.with("close"),
                box_at(r.right() - 27., r.center().y - 12., 24., 24.),
                Icon::Close,
                tr("Close   Esc"),
                false,
                t,
            )
            .clicked())
            || hit.middle_clicked();
        if hit.clicked() && !selected && !closing {
            self.toggle(Panel::Settings);
        }
        if self.drag.source.is_none() {
            hit.on_hover_text(format!(
                "{}\n{}",
                self.settings.keys.tip(Action::Settings),
                tr("Drag to move this tab")
            ));
        }
        closing
    }

    fn tab_action(&mut self, ctx: &Context, index: usize, action: TabAction) {
        match action {
            TabAction::MoveWindow => {
                self.new_window = Some(desktop::NewWindow::Detach(Source {
                    tab: self.tabs[index].id,
                    member: None,
                }));
            }
            TabAction::Mark(range, add) => self.mark_tab(index, range, add),
            TabAction::Batch(batch) => self.batch(ctx, index, batch),
            TabAction::Restore(snapshot) => self.launch_workspace(ctx, snapshot, true),
            TabAction::Expand => self.tabs[index].expanded = !self.tabs[index].expanded,
            TabAction::Ungroup => {
                self.select(index);
                self.ungroup();
            }
            TabAction::Member(a) => self.pane_action(ctx, index, a),
            TabAction::Pin => self.pin_tab(index),
            TabAction::Collapse => self.tabs[index].collapsed = !self.tabs[index].collapsed,
            TabAction::Run(action) => {
                self.select(index);
                self.perform(ctx, action, None);
            }
            TabAction::Close => self.close(ctx, index, false),
            TabAction::Select => self.select(index),
            TabAction::Menu => {
                self.select(index);
                self.toggle(Panel::Layout);
            }
        }
    }

    fn tab_button(
        &mut self,
        ui: &Ui,
        i: usize,
        r: Rect,
        edge: Option<f32>,
        t: Theme,
    ) -> Option<(usize, TabAction)> {
        let tab = &self.tabs[i];
        let id = ui.id().with(("tab", tab.id));
        let compact = tab.group() && self.settings.tab_style == 1;
        let accordion = tab.group() && self.settings.tab_style == 3;
        let slot = self.shell_slot(i);
        let selected = self.current == i && self.panel != Some(Panel::Settings);
        let mini = tab.pinned && !tab.group() && r.width() < 60.;
        let dense = r.width() < 126.;
        let show_end = !mini
            && (!dense
                || tab.pinned
                || (selected && (!tab.group() || r.width() >= 104.))
                || ui.rect_contains_pointer(r));
        let picker = if accordion {
            30.
        } else if compact {
            if dense {
                30.
            } else {
                42.
            }
        } else {
            0.
        };
        let body = r
            .with_min_x(r.left() + picker)
            .with_max_x(r.right() - if show_end { 28. } else { 5. });
        let hit = tab_hit(ui, id, r, body, edge, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if ui.is_rect_visible(r) {
            self.drag.slots.push((slot, r, edge.unwrap_or(r.top())));
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            self.drag.begin(Source {
                tab: tab.id,
                member: None,
            });
            self.panel = None;
        }
        let active = tab_surface(ui, &hit, r, selected, t);
        if self.strip.marked.contains(&tab.id) {
            ui.painter()
                .rect_filled(r, 8., t.accent.gamma_multiply(0.13));
            ui.painter().rect_stroke(
                r,
                8.,
                Stroke::new(1.5_f32, t.accent_text),
                egui::StrokeKind::Inside,
            );
        }
        let hover = t.hover(&hit);
        let p = ui.painter();
        let text = mix(t.muted, t.text, active.max(0.65 * hover));
        let mid = r.center().y;
        let mut space = body;
        let mut action = None;
        if tab.group() {
            let tint = tab.tint(t);
            let n = tab.panes.len();
            if accordion {
                let expanded = selected || tab.expanded;
                if expanded {
                    p.hline(
                        (r.left() + 4.)..=(r.right() + 1.),
                        r.bottom() - 1.,
                        Stroke::new(2_f32, tint),
                    );
                }
                let lock = ui
                    .interact(
                        r.with_max_x(r.left() + picker),
                        id.with("expand"),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tr(if tab.expanded {
                        "Auto collapse"
                    } else {
                        "Keep group open"
                    }));
                if lock.clicked() {
                    action = Some(TabAction::Expand);
                }
                if tab.expanded {
                    p.circle_filled(r.min + vec2(27., 7.), 3., tint);
                }
            }
            if compact {
                let anchor = ui
                    .interact(
                        box_at(r.left(), r.top(), picker, r.height()),
                        id.with("picker"),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::i18n::tr("Expand group"));
                let popup = id.with("members");
                if anchor.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup));
                    action = Some(TabAction::Select);
                }
                if !dense {
                    icon(
                        p,
                        Icon::Down,
                        pos2(r.left() + 34., mid),
                        mix(t.muted, tint, t.hover(&anchor)),
                    );
                }
                egui::popup_below_widget(
                    ui,
                    popup,
                    &anchor,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_width(245.);
                        egui::ScrollArea::vertical()
                            .max_height((ui.ctx().screen_rect().height() - 85.).min(320.))
                            .show(ui, |ui| {
                                if let Some(choice) =
                                    members(ui, tab, i == self.current, &mut self.drag, t, true)
                                {
                                    action = Some(TabAction::Member(choice));
                                }
                            });
                    },
                );
            }
            p.rect_filled(
                box_at(r.left() + 6., mid - 10., 21., 20.),
                6.,
                mix(t.panel, tint, 0.19),
            );
            label(
                p,
                pos2(r.left() + 16.5, mid),
                Align2::CENTER_CENTER,
                n,
                12.,
                tint,
            );
            if compact {
                let width = (r.width() - 10.) / n as f32;
                if width >= 5. {
                    for (j, pane) in tab.panes.iter().enumerate() {
                        let marker = box_at(r.left() + 5. + width * j as f32, r.top(), width, 7.);
                        let segment = ui
                            .interact(marker, id.with(("segment", j)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(pane.label());
                        p.rect_filled(
                            marker.shrink2(vec2(1., 2.)),
                            1.,
                            tint.gamma_multiply(if j == tab.focus || segment.hovered() {
                                1.
                            } else {
                                0.35
                            }),
                        );
                        if segment.clicked() {
                            action = Some(TabAction::Member(PaneAction::Focus(j)));
                        }
                    }
                }
            } else if !selected && !accordion {
                let dots = n.min(10);
                let length = ((r.width() - 24.) / dots as f32).min(20.);
                for j in 0..dots {
                    let segment = box_at(
                        r.left() + 9. + j as f32 * length,
                        r.bottom() - 3.,
                        length - 2.,
                        2.,
                    );
                    p.rect_filled(
                        segment,
                        1.,
                        tint.gamma_multiply(if j == tab.focus * dots / n { 1. } else { 0.4 }),
                    );
                }
            }
            if !compact && !accordion {
                space.min.x += 32.;
            }
        } else if mini {
            badge(p, r.center(), &tab.pane().session.profile, t);
            p.circle_filled(r.right_top() + vec2(-6., 6.), 2., t.accent_text);
        } else if dense && show_end && r.width() < 113. {
            space.min.x += 9.;
        } else if dense {
            label(
                p,
                r.left_center() + vec2(13., 0.),
                Align2::CENTER_CENTER,
                self.session_number(slot, 0),
                11.5,
                if selected { t.accent_text } else { t.muted },
            );
            space.min.x += 26.;
        } else {
            badge(p, pos2(r.left() + 17., mid), &tab.pane().session.profile, t);
            space.min.x += 32.;
        }
        let name = self.tab_caption(i);
        if let Some(unread) = tab.panes.iter().enumerate().find(|(j, p)| {
            (i != self.current || *j != tab.focus || self.panel == Some(Panel::Settings))
                && p.session.unread()
        }) {
            let color = match unread.1.session.last {
                Some(done) if done.code.is_some_and(|c| c != 0) => C::LIGHT_RED,
                Some(_) => C::from_rgb(112, 222, 157),
                None => t.accent_text,
            };
            p.circle_filled(space.right_center() - vec2(6., 0.), 3., color);
            space.max.x -= 15.;
        }
        if !mini {
            short_label(ui, space, &name, if dense { 12.5 } else { 13. }, text);
        }
        let close = if tab.group() {
            tr("Close group…")
        } else {
            tr("Close tab")
        };
        let pin = if tab.pinned {
            tr("Unpin tab")
        } else {
            tr("Pin tab")
        };
        let end = show_end
            && tool(
                ui,
                id.with("close"),
                box_at(r.right() - 27., mid - 12., 24., 24.),
                if tab.pinned { Icon::Pin } else { Icon::Close },
                if tab.pinned { pin } else { close },
                tab.pinned,
                t,
            )
            .clicked();
        context_menu(&hit, |ui| {
            if let Some(a) = self.tab_context(ui, i, pin, close) {
                action = Some(a);
            }
        });
        if end && tab.pinned {
            action = Some(TabAction::Pin);
        } else if (hit.middle_clicked() || end) && !tab.pinned {
            action = Some(TabAction::Close);
        } else if hit.clicked() && ui.input(|i| i.modifiers.ctrl || i.modifiers.shift) {
            action = Some(ui.input(|i| TabAction::Mark(i.modifiers.shift, i.modifiers.ctrl)));
        } else if hit.double_clicked() {
            action = Some(if accordion {
                TabAction::Expand
            } else {
                TabAction::Menu
            });
        } else if hit.clicked() {
            action = Some(TabAction::Select);
        }
        if self.drag.source.is_none() {
            let folder = tab
                .pane()
                .session
                .directory
                .as_ref()
                .map(|dir| format!("\n{}", dir.display()))
                .unwrap_or_default();
            let profile = tab.pane().session.profile.name;
            let profile = if name == profile || tab.group() {
                String::new()
            } else {
                format!("  ·  {profile}")
            };
            hit.on_hover_ui(|ui| {
                ui.set_max_width(360.);
                ui.label(format!(
                    "{}  ·  {name}{profile}{folder}",
                    self.session_number(slot, tab.focus)
                ));
                ui.weak(tr("Ctrl or Shift + click to select tabs"));
                if self.settings.tab_previews {
                    groups::preview(ui, tab, t);
                }
            });
        }
        action.map(|a| (i, a))
    }

    pub(super) fn sidebar(&mut self, ui: &mut Ui, t: Theme) {
        let bounds = ui.max_rect();
        let p = ui.painter();
        let total = self.tab_count();
        label(
            p,
            bounds.min + vec2(13., 17.),
            Align2::LEFT_CENTER,
            localized_format!(
                "Tabs  ·  {}",
                "Вкладки  ·  {}",
                "Pestañas  ·  {}",
                self.session_position().1
            ),
            12.5,
            t.muted,
        );
        let right = self.settings.sidebar_right;
        let x = if right {
            bounds.left() + 1.
        } else {
            bounds.right() - 1.
        };
        let grip = ui
            .interact(
                box_at(x - 4., bounds.top(), 8., bounds.height()),
                ui.id().with("resize-side"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if grip.double_clicked() {
            self.settings.sidebar_width = 0;
            self.save_soon(ui.ctx());
        } else if grip.dragged() {
            if let Some(pos) = grip.interact_pointer_pos() {
                let width = if right {
                    bounds.right() - pos.x
                } else {
                    pos.x - bounds.left()
                };
                self.settings.sidebar_width = width.round().clamp(142., 420.) as u16;
                self.save_soon(ui.ctx());
            }
        }
        p.vline(
            x,
            bounds.y_range(),
            Stroke::new(
                1_f32,
                if grip.hovered() || grip.dragged() {
                    t.accent
                } else {
                    t.line()
                },
            ),
        );
        ui.add_space(35.);
        let focus = (self.active_slot(), total, bounds.height().round() as i32);
        let reveal = self.strip.sidebar_focus != Some(focus);
        self.strip.sidebar_focus = Some(focus);
        let mut action = None;
        let mut closing_settings = false;
        egui::ScrollArea::vertical()
            .id_salt("shell-tree")
            .animated(false)
            .drag_to_scroll(ui.input(|i| i.has_touch_screen()))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for slot in 0..total {
                    let Some(item) = self.tab_at(slot) else {
                        continue;
                    };
                    let mut r = ui
                        .allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover())
                        .0
                        .shrink2(vec2(6., 0.));
                    if reveal && slot == self.active_slot() && self.drag.source.is_none() {
                        ui.scroll_to_rect(r, None);
                        if r.bottom() > bounds.bottom() + 1. || r.top() < bounds.top() + 34. {
                            ui.ctx().request_repaint();
                        }
                    }
                    if !ui.is_rect_visible(r)
                        && matches!(item,Item::Shell(i) if !self.tabs[i].group())
                    {
                        continue;
                    }
                    let Item::Shell(i) = item else {
                        closing_settings = self.settings_tab(ui, r, None, t);
                        continue;
                    };
                    if self.tabs[i].group() {
                        let tab = &self.tabs[i];
                        let (symbol, tip) = if tab.collapsed {
                            (Icon::Chevron, "Expand group")
                        } else {
                            (Icon::Down, "Collapse group")
                        };
                        if tool(
                            ui,
                            ui.id().with(("collapse", tab.id)),
                            box_at(r.left(), r.center().y - 12., 22., 24.),
                            symbol,
                            tr(tip),
                            false,
                            t,
                        )
                        .clicked()
                        {
                            action = Some((i, TabAction::Collapse));
                        }
                        r.min.x += 22.;
                    }
                    if let Some(ev) = self.tab_button(ui, i, r, None, t) {
                        action = Some(ev);
                    }
                    let tab = &self.tabs[i];
                    if tab.group() && !tab.collapsed {
                        if let Some(choice) = members(
                            ui,
                            tab,
                            i == self.current && self.panel != Some(Panel::Settings),
                            &mut self.drag,
                            t,
                            false,
                        ) {
                            action = Some((i, TabAction::Member(choice)));
                        }
                    }
                }
                if self.drag.source.is_some() {
                    let clip = ui.clip_rect();
                    if let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| clip.contains(*p)) {
                        let dy = (clip.top() + 22. - pos.y).max(0.)
                            - (pos.y + 22. - clip.bottom()).max(0.);
                        if dy != 0. {
                            ui.scroll_with_delta(vec2(0., dy));
                            ui.ctx().request_repaint();
                        }
                    }
                }
            });
        if closing_settings {
            self.close_settings();
        } else if let Some((i, a)) = action {
            self.tab_action(ui.ctx(), i, a);
        }
    }

    pub(super) fn header(&mut self, ui: &mut Ui, ctx: &Context, t: Theme) {
        let r = ui.max_rect();
        let mid = r.center().y;
        let edge = maximized(ctx).then_some(r.top());
        let divider = window_buttons(ui, t) - 7.;
        let p = ui.painter();
        p.vline(
            divider,
            (mid - 9.)..=(mid + 9.),
            Stroke::new(1_f32, t.line()),
        );
        let gear = box_at(divider - 41., mid - 16., 32., 32.);
        if tool(
            ui,
            ui.id().with(Icon::Gear),
            gear,
            Icon::Gear,
            &self.settings.keys.tip(Action::Settings),
            self.panel == Some(Panel::Settings),
            t,
        )
        .clicked()
        {
            self.toggle(Panel::Settings);
        }
        let tools = gear.translate(vec2(-34., 0.));
        self.tools_menu(ui, tools, t);

        let side = self.settings.tab_style == 2;
        let total = self.tab_count();
        let mut x = r.left() + 10.;
        let sessions = self.session_position().1;
        let show_list = sessions > 1 || tab_menu::list_open(ctx);
        // Keep a compact leading run of pinned shells visible during overflow.
        // Leave space for the active tab and the window drag target on small screens.
        const PIN: f32 = 44.;
        let limit = ((tools.left() - x - 298.) / PIN) as usize;
        let pins = if side {
            0
        } else {
            (0..total.min(limit)).take_while(|&slot| {
                matches!(self.tab_at(slot),Some(Item::Shell(i)) if self.tabs[i].pinned && !self.tabs[i].group())
            }).count()
        };
        let count = if self.settings.tab_style == 3 {
            total
                + self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(i, tab)| {
                        tab.group()
                            && (tab.expanded
                                || (*i == self.current && self.panel != Some(Panel::Settings)))
                    })
                    .map(|(_, tab)| tab.panes.len())
                    .sum::<usize>()
        } else {
            total
        };
        let layout = tabs::Row::new(
            r.width(),
            tools.left() - x - pins as f32 * PIN,
            (count - pins).max(if show_list { 2 } else { 1 }),
            self.settings.tab_style,
        );
        let switcher = if show_list {
            layout.switcher.max(58.)
        } else {
            0.
        };
        let right = tools.left() - switcher;
        if show_list {
            self.tab_switcher(
                ui,
                box_at(right, mid - 15., switcher - 4., 30.),
                layout.arrows,
                t,
            );
        }

        if !side {
            self.strip.sidebar_focus = None;
            if matches!(self.panel, None | Some(Panel::Settings))
                && self.drag.source.is_none()
                && sessions > 1
                && !ui.memory(|m| m.any_popup_open())
                && !context_open(ctx)
            {
                let scroll = ui.input(|i| {
                    if i.pointer
                        .hover_pos()
                        .is_some_and(|p| r.contains(p) && p.x < tools.left())
                    {
                        self.strip.wheel_step(i)
                    } else {
                        None
                    }
                });
                if let Some(forward) = scroll {
                    self.step_tab(forward);
                }
            }
            let (cells, active) = self.header_cells();
            let total = cells.len() - pins;
            if self.drag.source.is_none()
                && !ui.memory(|m| m.any_popup_open())
                && !context_open(ctx)
            {
                let shift_wheel = ui.input(|i| {
                    if !i
                        .pointer
                        .hover_pos()
                        .is_some_and(|p| r.contains(p) && p.x < tools.left())
                    {
                        return None;
                    }
                    i.events.iter().find_map(|e| match e {
                        Event::MouseWheel {
                            modifiers, delta, ..
                        } if modifiers.shift
                            && !modifiers.ctrl
                            && !modifiers.alt
                            && delta.x + delta.y != 0. =>
                        {
                            Some(delta.x + delta.y < 0.)
                        }
                        _ => None,
                    })
                });
                if let Some(forward) = shift_wheel {
                    self.strip
                        .browse(active.saturating_sub(pins), total, layout.capacity, forward);
                }
            }
            let range = self.strip.visible(
                total,
                active.saturating_sub(pins),
                layout.capacity,
                self.drag.source.is_some() || active < pins,
            );
            if self.drag.source.is_some() && range.len() < total {
                let start = x + pins as f32 * PIN;
                let end = start + range.len() as f32 * layout.width;
                let edge_hover = ctx
                    .pointer_hover_pos()
                    .filter(|p| r.contains(*p))
                    .and_then(|p| {
                        if p.x < start + 16. {
                            Some(false)
                        } else if p.x > end - 16. && p.x < end + 24. {
                            Some(true)
                        } else {
                            None
                        }
                    });
                self.strip.scroll_drag(ctx, edge_hover, total - range.len());
            }
            let mut action = None;
            let mut closing_settings = false;
            for at in (0..pins).chain(range.map(|n| n + pins)) {
                let w = if at < pins { PIN } else { layout.width };
                let rect = box_at(x, mid - 17., w - 4., 34.);
                let slot = match cells[at] {
                    Cell::Root(slot) => slot,
                    Cell::Member(i, n) => {
                        if let Some(a) = self.inline_member(ui, (i, n), rect, edge, t) {
                            action = Some((i, a));
                        }
                        x += w;
                        continue;
                    }
                };
                match self.tab_at(slot) {
                    Some(Item::Shell(i)) => {
                        if let Some(event) = self.tab_button(ui, i, rect, edge, t) {
                            action = Some(event);
                        }
                    }
                    Some(Item::Settings) => closing_settings = self.settings_tab(ui, rect, edge, t),
                    None => break,
                }
                x += w;
            }
            if closing_settings {
                self.close_settings();
            } else if let Some((i, a)) = action {
                self.tab_action(ctx, i, a);
            }
        }
        if tool(
            ui,
            ui.id().with("new"),
            box_at(x + 1., mid - 15., 30., 30.),
            Icon::Plus,
            &self.settings.keys.tip(Action::New),
            false,
            t,
        )
        .clicked()
        {
            self.open(ctx, self.default_profile(), None);
        }
        self.menu_x = x;
        if tool(
            ui,
            ui.id().with("menu"),
            box_at(x + 31., mid - 15., 25., 30.),
            Icon::Down,
            &self.settings.keys.tip(Action::Profiles),
            self.panel == Some(Panel::Profiles),
            t,
        )
        .clicked()
        {
            self.toggle(Panel::Profiles);
        }
        let drag = ui.interact(
            box_at(
                x + 58.,
                r.top() + 4.,
                (right - x - 58.).max(0.),
                HEADER - 4.,
            ),
            ui.id().with("drag"),
            Sense::click_and_drag(),
        );
        if drag.double_clicked() {
            ctx.send_viewport_cmd(toggle_size(ctx));
        } else if drag.drag_started_by(egui::PointerButton::Primary)
            && !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
        {
            ctx.send_viewport_cmd(Win::StartDrag);
        }
        p.hline(
            r.x_range(),
            r.bottom() - 0.5,
            Stroke::new(1_f32, mix(t.panel, t.line(), 0.55)),
        );
    }

    pub(super) fn footer(&mut self, ui: &Ui, t: Theme) {
        let r = ui.max_rect();
        let y = r.center().y;
        let p = ui.painter();
        p.hline(
            r.x_range(),
            r.top() + 0.5,
            Stroke::new(1_f32, mix(t.panel, t.line(), 0.52)),
        );
        if self.spaces.loading() {
            label(
                p,
                pos2(15., y),
                Align2::LEFT_CENTER,
                crate::i18n::tr("Opening workspace…"),
                12.,
                t.accent_text,
            );
            return;
        }
        if let Some(err) = &self.error {
            let clip = box_at(r.left() + 15., r.top(), r.width() - 55., r.height());
            label(
                &ui.painter_at(clip),
                pos2(15., y),
                Align2::LEFT_CENTER,
                err,
                12.,
                C::LIGHT_RED,
            );
            ui.interact(clip, ui.id().with("error"), Sense::hover())
                .on_hover_text(err);
            if tool(
                ui,
                ui.id().with("dismiss"),
                box_at(r.right() - 34., y - 12., 25., 24.),
                Icon::Close,
                crate::i18n::tr("Close"),
                false,
                t,
            )
            .clicked()
            {
                self.error = None;
            }
            return;
        }
        let Some(tab) = self.tabs.get(self.current) else {
            return;
        };
        let s = &tab.pane().session;
        let alive = s.status.lock().unwrap().is_none();
        let color = if alive { t.accent_text } else { t.muted };
        p.circle_filled(pos2(18., y), 6., color.gamma_multiply(0.10));
        p.circle_filled(pos2(18., y), 3., color);
        let name = if alive {
            s.profile.name
        } else {
            crate::i18n::tr("Exited")
        };
        let tag = p.text(
            pos2(31., y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(12.),
            t.text,
        );
        let sep = tag.right() + 15.;
        p.vline(sep, (y - 6.)..=(y + 6.), Stroke::new(1_f32, t.line()));
        let mut quick = None;
        let mut x = sep + 4.;
        for (action, glyph) in [(Action::Files, Icon::Folder), (Action::Git, Icon::Branch)] {
            if self.settings.action_enabled(action) {
                let area = box_at(x, y - 12., 30., 24.);
                if tool(
                    ui,
                    ui.id().with(action),
                    area,
                    glyph,
                    &self.settings.keys.tip(action),
                    self.studio.active == Some(action),
                    t,
                )
                .clicked()
                {
                    quick = Some(action);
                }
                if action == Action::Files && self.studio.dirty() {
                    p.circle_filled(area.right_top() + vec2(-6., 5.), 3., t.accent_text);
                }
                x += 31.;
            }
        }
        let problems = s.problems.batch.items.len();
        if problems > 0 && x + 48. < r.right() - 220. {
            let rect = box_at(x, y - 11., 46., 22.);
            let hit = ui
                .interact(rect, ui.id().with("problems"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let ink = t.readable(if s.problems.batch.items.iter().all(|i| i.warning) {
                C::GOLD
            } else {
                C::LIGHT_RED
            });
            p.rect_filled(rect, 6., ink.gamma_multiply(0.10 + t.hover(&hit) * 0.1));
            label(
                p,
                rect.center(),
                Align2::CENTER_CENTER,
                format!("! {problems}"),
                12.,
                ink,
            );
            if hit
                .on_hover_text(self.settings.keys.tip(Action::Problems))
                .clicked()
            {
                quick = Some(Action::Problems);
            }
            x += 52.;
        }
        let content_left = x.max(sep + 72.);
        let (position, count) = self.session_position();
        let show_position = count > 1 && r.width() > 620. + (content_left - sep - 72.);
        if show_position {
            label(
                p,
                pos2(content_left, y),
                Align2::LEFT_CENTER,
                localized_format!(
                    "Tab {} of {}",
                    "Вкладка {} из {}",
                    "Pestaña {} de {}",
                    position + 1,
                    count
                ),
                12.,
                t.muted,
            );
        }
        let x = r.right() - 12.;
        let mut project_end = x - 207.;
        // Keep the tab bar stable. All actions also live in the More menu.
        if r.width() >= 640. {
            p.vline(
                project_end + 6.,
                (y - 6.)..=(y + 6.),
                Stroke::new(1_f32, t.line()),
            );
            let actions = [
                (Icon::SplitDown, Action::Below),
                (Icon::SplitRight, Action::Right),
                (Icon::Search, Action::Find),
                (Icon::Folder, Action::Workspaces),
                (Icon::Commands, Action::Commands),
            ];
            let count = if r.width() < 840. { 3 } else { actions.len() };
            for (glyph, action) in actions.into_iter().take(count) {
                project_end -= 31.;
                if tool(
                    ui,
                    ui.id().with(glyph),
                    box_at(project_end, y - 12., 29., 24.),
                    glyph,
                    &self.settings.keys.tip(action),
                    false,
                    t,
                )
                .clicked()
                {
                    quick = Some(action);
                }
            }
            project_end -= 8.;
        }
        let mut copy_requested = false;
        if let Some(last) = s.last.filter(|_| r.width() >= 720.) {
            let time = format!("{:.2} s", last.elapsed.as_secs_f32());
            let text = if let Some(code) = last.code {
                format!("{time}  ·  {code}")
            } else {
                time
            };
            let ink = if last.code.is_some_and(|c| c != 0) {
                C::LIGHT_RED
            } else {
                t.accent_text
            };
            let width = p
                .layout_no_wrap(text.clone(), FontId::proportional(12.), ink)
                .size()
                .x
                + 20.;
            let rect = box_at(project_end - width, y - 11., width, 22.);
            let hit = ui
                .interact(rect, ui.id().with("last-output"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            p.rect_filled(rect, 6., ink.gamma_multiply(0.06 + t.hover(&hit) * 0.1));
            label(p, rect.center(), Align2::CENTER_CENTER, text, 12., ink);
            copy_requested = hit
                .on_hover_text(self.settings.keys.tip(Action::CopyOutput))
                .clicked();
            project_end -= width + 10.;
        }
        let project = &tab.pane().project.data;
        if self.settings.hints && (project.branch.is_some() || project.kind.is_some()) {
            let left = content_left + if show_position { 113. } else { 0. };
            if project_end - left > 47. {
                let mut info = project.kind.unwrap_or_default().to_owned();
                if let Some(branch) = &project.branch {
                    if !info.is_empty() {
                        info.push_str("   ·   ")
                    }
                    info.push_str("Git  ");
                    info.push_str(branch);
                }
                let rect = box_at(left, y - 12., project_end - left, 24.);
                let text = p.layout(
                    info.clone(),
                    FontId::proportional(12.),
                    t.accent_text,
                    f32::INFINITY,
                );
                p.with_clip_rect(rect).galley(
                    rect.left_center() - vec2(0., text.size().y * 0.5),
                    text,
                    t.accent_text,
                );
                if self.settings.git_panel {
                    if ui
                        .interact(rect, ui.id().with("project"), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(self.settings.keys.tip(Action::Git))
                        .clicked()
                    {
                        quick = Some(Action::Git);
                    }
                } else {
                    ui.interact(rect, ui.id().with("project"), Sense::hover())
                        .on_hover_text(info);
                }
            }
        }
        let layout = ui
            .interact(
                box_at(x - 194., y - 12., 86., 24.),
                ui.id().with("layout"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(self.settings.keys.tip(Action::Layout));
        let ink = mix(t.muted, t.accent_text, t.hover(&layout));
        if layout.clicked() {
            quick = Some(Action::Layout);
        }
        icon(p, Icon::Grid, pos2(x - 176., y), ink);
        label(
            p,
            pos2(x - 160., y),
            Align2::LEFT_CENTER,
            format!("{} × {}", s.size.1, s.size.0),
            12.,
            ink,
        );
        if let Some(action) = quick {
            self.perform(ui.ctx(), action, None);
        }
        if copy_requested {
            self.perform(ui.ctx(), Action::CopyOutput, None);
        }
        let zoom = ui
            .interact(
                box_at(x - 106., y - 12., 66., 24.),
                ui.id().with("zoom"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let c = mix(t.muted, t.accent_text, t.hover(&zoom));
        icon(p, Icon::Text, pos2(x - 94., y), c);
        label(
            p,
            pos2(x - 82., y),
            Align2::LEFT_CENTER,
            format!("{:.0}%", self.settings.font / 16. * 100.),
            12.,
            c,
        );
        if zoom
            .on_hover_text(self.settings.keys.tip(Action::Reset))
            .clicked()
        {
            self.settings.font = 16.;
            self.save();
        }
        p.vline(x - 35., (y - 6.)..=(y + 6.), Stroke::new(1_f32, t.line()));
        if tool(
            ui,
            ui.id().with("keys"),
            box_at(x - 26., y - 12., 30., 24.),
            Icon::Keyboard,
            crate::i18n::tr("Keyboard shortcuts"),
            self.panel == Some(Panel::Settings) && self.page == Page::Keys,
            t,
        )
        .clicked()
        {
            if self.page == Page::Keys && self.panel == Some(Panel::Settings) {
                self.close_settings();
            } else {
                self.settings_open = true;
                self.settings_query.clear();
                self.page = Page::Keys;
                self.panel = Some(Panel::Settings);
            }
        }
    }
}
