use super::workspace::{pane_menu, PaneAction};
use super::*;
use crate::ui::{badge, box_at, icon, label, mix, tool, Icon};
use egui::{CursorIcon, Id, ResizeDirection as Edge, ViewportCommand as Win};

pub(super) const HEADER: f32 = 48.;
pub(super) const FOOTER: f32 = 30.;

pub(super) fn sidebar_width(screen: Rect) -> f32 {
    (screen.width() * 0.22).clamp(142., 215.)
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
        icon(ui.painter(), symbol, r.center(), mix(t.muted, C::WHITE, v));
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
    Member(PaneAction),
    Pin,
    Collapse,
    Run(Action),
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

// egui's context menus are separate from Memory::any_popup_open. Remember only
// the last pass so removing a tab cannot leave keyboard input blocked.
pub(super) fn context_menu(hit: &egui::Response, contents: impl FnOnce(&mut Ui)) {
    // The menu owns keys from the click itself, including its initial sizing pass.
    hit.context_menu(contents);
    if hit.context_menu_opened() {
        let next = hit.ctx.cumulative_pass_nr() + 1;
        hit.ctx
            .data_mut(|d| d.insert_temp(Id::new("context-menu-pass"), next));
    }
}

pub(super) fn context_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(Id::new("context-menu-pass"))) == Some(ctx.cumulative_pass_nr())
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
            if let Some(choice) = pane_menu(&hit, member) {
                action = Some(choice);
            }
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            drag.source = Some(Source {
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

    fn settings_tab(&mut self, ui: &Ui, r: Rect, edge: Option<f32>, t: Theme) {
        let selected = self.panel == Some(Panel::Settings);
        let id = ui.id().with("prefs-tab");
        let body = box_at(r.left(), r.top(), r.width() - 28., r.height());
        let hit = tab_hit(ui, id, r, body, edge, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let amount = t.fade(ui.ctx(), id.with("on"), selected, 0.1);
        let p = ui.painter();
        p.rect_filled(
            r,
            8.,
            t.active.gamma_multiply(amount.max(t.hover(&hit) * 0.45)),
        );
        let ink = mix(t.muted, t.accent_text, amount);
        icon(p, Icon::Gear, r.left_center() + vec2(17., 0.), ink);
        if r.width() >= 108. {
            label(
                &ui.painter_at(body),
                r.left_center() + vec2(33., 0.),
                Align2::LEFT_CENTER,
                crate::i18n::tr("Settings"),
                13.,
                mix(t.muted, t.text, amount),
            );
        }
        if tool(
            ui,
            id.with("close"),
            box_at(r.right() - 27., r.center().y - 12., 24., 24.),
            Icon::Close,
            crate::i18n::tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
            || hit.middle_clicked()
        {
            self.close_settings();
        } else if hit.clicked() && !selected {
            self.toggle(Panel::Settings);
        }
        if r.width() < 108. {
            hit.on_hover_text(self.settings.keys.tip(Action::Settings));
        }
    }

    fn tab_action(&mut self, ctx: &Context, index: usize, action: TabAction) {
        match action {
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
        let picker = if compact { 42. } else { 0. };
        let body = box_at(
            r.left() + picker,
            r.top(),
            r.width() - 28. - picker,
            r.height(),
        );
        let hit = tab_hit(ui, id, r, body, edge, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if ui.is_rect_visible(r) {
            self.drag.slots.push((tab.id, r, edge.unwrap_or(r.top())));
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            self.drag.source = Some(Source {
                tab: tab.id,
                member: None,
            });
            self.panel = None;
        }
        let active = t.fade(
            ui.ctx(),
            id.with("active"),
            self.current == i && self.panel != Some(Panel::Settings),
            0.13,
        );
        let hover = t.hover(&hit);
        let p = ui.painter();
        if self.settings.tab_style == 2 {
            p.rect_filled(r, 7., t.active.gamma_multiply(active * 0.78));
        }
        p.rect_filled(r, 7., t.active.gamma_multiply(hover * (1. - active) * 0.55));
        let text = mix(t.muted, t.text, active.max(0.65 * hover));
        let mid = r.center().y;
        let mut space = body;
        let mut action = None;
        if tab.group() {
            let tint = tab.tint(t);
            let n = tab.panes.len();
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
                icon(
                    p,
                    Icon::Down,
                    pos2(r.left() + 34., mid),
                    mix(t.muted, tint, t.hover(&anchor)),
                );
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
        } else {
            badge(
                p,
                pos2(r.left() + 17., mid),
                &tab.pane().session.profile,
                t.panel,
            );
        }
        if !compact {
            space.min.x += 32.;
        }
        let name = tab.title();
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
        let mut job =
            egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(13.), text);
        job.wrap.max_width = space.width();
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = ui.fonts(|f| f.layout_job(job));
        ui.painter_at(space).galley(
            space.left_center() - vec2(0., galley.size().y * 0.5),
            galley,
            text,
        );
        use crate::i18n::tr;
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
        let end = tool(
            ui,
            id.with("close"),
            box_at(r.right() - 27., mid - 12., 24., 24.),
            if tab.pinned { Icon::Pin } else { Icon::Close },
            if tab.pinned { pin } else { close },
            tab.pinned,
            t,
        );
        context_menu(&hit, |ui| {
            ui.set_min_width(196.);
            if ui.button(pin).clicked() {
                action = Some(TabAction::Pin);
            }
            if ui.button(tr("Groups and layouts")).clicked() {
                action = Some(TabAction::Menu);
            }
            ui.separator();
            for run in [Action::Right, Action::Below, Action::Focus] {
                if ui.button(run.label()).clicked() {
                    action = Some(TabAction::Run(run));
                }
            }
            if !tab.pinned {
                ui.separator();
                if ui.button(close).clicked() {
                    action = Some(TabAction::Close);
                }
            }
            if action.is_some() {
                ui.close_menu();
            }
        });
        if end.clicked() && tab.pinned {
            action = Some(TabAction::Pin);
        } else if (hit.middle_clicked() || end.clicked()) && !tab.pinned {
            action = Some(TabAction::Close);
        } else if hit.double_clicked() {
            action = Some(TabAction::Menu);
        } else if hit.clicked() {
            action = Some(TabAction::Select);
        }
        if self.drag.source.is_none() {
            hit.on_hover_text(localized_format!("{name}\nDrag to an edge to split · Drop on a tab to group\nRight-click for actions","{name}\nК краю окна — разделить · На вкладку — сгруппировать\nПравая кнопка — действия","{name}\nArrastra al borde para dividir o a otra pestaña para agrupar\nClic derecho para ver acciones"));
        }
        action.map(|a| (i, a))
    }

    pub(super) fn sidebar(&mut self, ui: &mut Ui, t: Theme) {
        let mut action = None;
        let bounds = ui.max_rect();
        let p = ui.painter();
        label(
            p,
            bounds.min + vec2(13., 17.),
            Align2::LEFT_CENTER,
            localized_format!(
                "Tabs  ·  {}",
                "Вкладки  ·  {}",
                "Pestañas  ·  {}",
                self.tabs.len()
            ),
            12.5,
            t.muted,
        );
        p.vline(
            bounds.right() - 1.,
            bounds.y_range(),
            Stroke::new(1_f32, t.line()),
        );
        ui.add_space(35.);
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.;
                for i in 0..self.tabs.len() {
                    let r = ui
                        .allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover())
                        .0
                        .shrink2(vec2(6., 0.));
                    let mut r = r;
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
                            crate::i18n::tr(tip),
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
                        if let Some(choice) =
                            members(ui, tab, i == self.current, &mut self.drag, t, false)
                        {
                            action = Some((i, TabAction::Member(choice)));
                        }
                    }
                }
            });
        if let Some((i, a)) = action {
            self.tab_action(ui.ctx(), i, a);
        }
    }

    pub(super) fn header(&mut self, ui: &mut Ui, ctx: &Context, t: Theme) {
        let r = ui.max_rect();
        let edge = maximized(ctx).then_some(r.top());
        let mid = r.center().y;
        let mut right = window_buttons(ui, t) - 7.;
        let p = ui.painter();
        p.vline(right, (mid - 9.)..=(mid + 9.), Stroke::new(1_f32, t.line()));
        right -= 9.;
        for (symbol, action, panel) in [
            (Icon::Gear, Action::Settings, Some(Panel::Settings)),
            (Icon::Tune, Action::Quick, Some(Panel::Quick)),
            (Icon::Search, Action::Find, Some(Panel::Find)),
            (Icon::Grid, Action::Layout, Some(Panel::Layout)),
            (Icon::SplitRight, Action::Right, None),
            (Icon::SplitDown, Action::Below, None),
            (Icon::Folder, Action::Workspaces, Some(Panel::Workspaces)),
            (Icon::Commands, Action::Commands, Some(Panel::Commands)),
        ] {
            if (r.width() < 1050. && matches!(symbol, Icon::SplitDown | Icon::SplitRight))
                || (r.width() < 780. && symbol == Icon::Folder)
                || (r.width() < 620. && matches!(symbol, Icon::Search | Icon::Grid))
            {
                continue;
            }
            right -= 34.;
            let rect = box_at(right, mid - 16., 32., 32.);
            if tool(
                ui,
                ui.id().with(symbol),
                rect,
                symbol,
                &self.settings.keys.tip(action),
                panel.is_some() && self.panel == panel,
                t,
            )
            .clicked()
            {
                if let Some(panel) = panel {
                    self.toggle(panel);
                } else {
                    self.panel = None;
                    self.split(ctx, symbol == Icon::SplitDown);
                }
            }
        }
        let side = self.settings.tab_style == 2;
        let prefs_width = if !self.settings_open {
            0.
        } else if r.width() < 700. {
            64.
        } else {
            150.
        };
        let mut x = 10.;
        if !side && !self.tabs.is_empty() {
            if self.panel.is_none()
                && self.drag.source.is_none()
                && self.tabs.len() > 1
                && !ui.memory(|m| m.any_popup_open())
                && !context_open(ctx)
            {
                let scroll = ui.input(|i| {
                    if i.modifiers.is_none()
                        && i.pointer
                            .hover_pos()
                            .is_some_and(|p| r.contains(p) && p.x < right)
                    {
                        i.raw_scroll_delta.y + i.raw_scroll_delta.x
                    } else {
                        0.
                    }
                });
                if scroll != 0. {
                    let n = self.tabs.len();
                    self.select((self.current + if scroll < 0. { 1 } else { n - 1 }) % n);
                }
            }
            let available =
                (right - x - prefs_width - 62. - (r.width() * 0.07).clamp(20., 100.)).max(105.);
            let compact = self.settings.tab_style == 1;
            let visible = ((available / if compact { 106. } else { 145. }) as usize).max(1);
            let first = (self.current + 1).saturating_sub(visible);
            let count = self.tabs.len().min(visible);
            let width = (available / count as f32).min(if compact { 149. } else { 202. });
            let left = x + (self.current - first) as f32 * width;
            let marker = t
                .tween(ctx, Id::new("tab-position"), left)
                .clamp(10., (right - 68. - width).max(10.));
            let bg = box_at(marker, mid - 17., width - 4., 34.);
            if self.panel != Some(Panel::Settings) {
                p.rect_filled(bg, 8., mix(t.base, t.active, 0.70));
                p.rect_stroke(
                    bg,
                    8.,
                    Stroke::new(1_f32, t.line()),
                    egui::StrokeKind::Inside,
                );
            }
            let mut action = None;
            for i in first..first + count {
                if let Some(event) =
                    self.tab_button(ui, i, box_at(x, mid - 17., width - 4., 34.), edge, t)
                {
                    action = Some(event);
                }
                x += width;
            }
            if let Some((idx, action)) = action {
                self.tab_action(ctx, idx, action);
            }
        }
        if side && self.panel == Some(Panel::Settings) && !self.tabs.is_empty() {
            let width = (right - x - prefs_width - 104.).clamp(100., 150.);
            let rect = box_at(x, mid - 17., width, 34.);
            if let Some((idx, action)) = self.tab_button(ui, self.current, rect, edge, t) {
                self.tab_action(ctx, idx, action);
            }
            x += width + 4.;
        }
        if prefs_width > 0. {
            self.settings_tab(ui, box_at(x, mid - 17., prefs_width - 4., 34.), edge, t);
            x += prefs_width;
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
        self.menu_x = x + 19.;
        if tool(
            ui,
            ui.id().with("menu"),
            box_at(x + 32., mid - 15., 25., 30.),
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
        label(
            p,
            pos2(sep + 15., y),
            Align2::LEFT_CENTER,
            "UTF-8",
            12.,
            t.muted,
        );
        if self.tabs.len() > 1 && r.width() > 620. {
            label(
                p,
                pos2(sep + 72., y),
                Align2::LEFT_CENTER,
                localized_format!(
                    "Tab {} of {}",
                    "Вкладка {} из {}",
                    "Pestaña {} de {}",
                    self.current + 1,
                    self.tabs.len()
                ),
                12.,
                t.muted,
            );
        }
        let x = r.right() - 12.;
        let mut project_end = x - 207.;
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
            let left = sep
                + if self.tabs.len() > 1 && r.width() > 620. {
                    185.
                } else {
                    72.
                };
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
                ui.interact(rect, ui.id().with("project"), Sense::hover())
                    .on_hover_text(info);
            }
        }
        icon(p, Icon::Grid, pos2(x - 176., y), t.muted);
        label(
            p,
            pos2(x - 160., y),
            Align2::LEFT_CENTER,
            format!("{} × {}", s.size.1, s.size.0),
            12.,
            t.muted,
        );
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
