use super::*;
use crate::ui::{badge, box_at, icon, label, mix, tool, Icon};
use egui::{CursorIcon, Id, ResizeDirection as Edge, ViewportCommand as Win};

pub(super) const HEADER: f32 = 48.;
pub(super) const FOOTER: f32 = 30.;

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
    Close,
    Select,
    Menu,
}

impl Velox {
    fn tab_action(&mut self, ctx: &Context, index: usize, action: TabAction) {
        match action {
            TabAction::Close => self.close(ctx, index, false),
            TabAction::Select => self.select(index),
            TabAction::Menu => {
                self.select(index);
                self.toggle(Panel::Layout);
            }
        }
    }

    fn tab_button(&mut self, ui: &Ui, i: usize, r: Rect, t: Theme) -> Option<(usize, TabAction)> {
        let tab = &self.tabs[i];
        let id = ui.id().with(("tab", tab.id));
        let body = box_at(r.left(), r.top(), r.width() - 28., r.height());
        let hit = ui
            .interact(body, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if ui.is_rect_visible(r) {
            self.drag.slots.push((tab.id, r));
        }
        if hit.drag_started_by(egui::PointerButton::Primary) {
            self.drag.source = Some(Source {
                tab: tab.id,
                member: None,
            });
            self.panel = None;
        }
        let active = t.fade(ui.ctx(), id.with("active"), self.current == i, 0.13);
        let hover = t.hover(&hit);
        let p = ui.painter();
        if self.settings.tab_style == 2 {
            p.rect_filled(r, 7., t.active.gamma_multiply(active * 0.78));
        }
        p.rect_filled(r, 7., t.active.gamma_multiply(hover * (1. - active) * 0.55));
        let text = mix(t.muted, t.text, active.max(0.65 * hover));
        let mid = r.center().y;
        let mut space = body;
        if tab.group() {
            let tint = tab.tint(t);
            let n = tab.panes.len();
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
                    tint.gamma_multiply(if j == tab.focus { 1. } else { 0.4 }),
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
        space.min.x += 32.;
        let name = tab.title();
        let mut display = name.clone();
        let font = FontId::proportional(13.);
        let width = |s: &str| p.layout_no_wrap(s.to_owned(), font.clone(), text).size().x;
        if width(&display) > space.width() {
            while !display.is_empty() && width(&display) + 12. > space.width() {
                display.pop();
            }
            display.push('…');
        }
        label(
            &ui.painter_at(space),
            space.left_center(),
            Align2::LEFT_CENTER,
            display,
            13.,
            text,
        );
        let closing = tool(
            ui,
            id.with("close"),
            box_at(r.right() - 27., mid - 12., 24., 24.),
            Icon::Close,
            if tab.group() {
                crate::i18n::tr("Close group…")
            } else {
                crate::i18n::tr("Close tab")
            },
            false,
            t,
        );
        let action = if hit.middle_clicked() || closing.clicked() {
            Some(TabAction::Close)
        } else if hit.secondary_clicked() || hit.double_clicked() {
            Some(TabAction::Menu)
        } else if hit.clicked() {
            Some(TabAction::Select)
        } else {
            None
        };
        if self.drag.source.is_none() {
            hit.on_hover_text(localized_format!("{name}\nDrag to an edge to split · Drop on a tab to group\nRight-click for actions","{name}\nК краю окна — разделить · На вкладку — сгруппировать\nПравая кнопка — действия","{name}\nArrastra al borde para dividir o a otra pestaña para agrupar\nClic derecho para ver acciones"));
        }
        action.map(|a| (i, a))
    }

    pub(super) fn sidebar(&mut self, ui: &mut Ui, t: Theme) {
        let mut action = None;
        let mut side_focus = None;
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
                    if let Some(ev) = self.tab_button(ui, i, r, t) {
                        action = Some(ev);
                    }
                    let tab = &self.tabs[i];
                    if tab.group() {
                        for (member, pane) in tab.panes.iter().enumerate() {
                            let (r, hit) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 27.),
                                Sense::click_and_drag(),
                            );
                            let on = self.current == i && tab.focus == member;
                            let tint = tab.tint(t);
                            ui.painter().vline(
                                r.left() + 18.,
                                r.y_range(),
                                Stroke::new(1.5_f32, tint.gamma_multiply(0.6)),
                            );
                            if on {
                                ui.painter().circle_filled(
                                    pos2(r.left() + 18., r.center().y),
                                    3.,
                                    tint,
                                );
                            }
                            label(
                                &ui.painter_at(r),
                                r.left_center() + vec2(30., 0.),
                                Align2::LEFT_CENTER,
                                format!("{}  {}", member + 1, pane.label()),
                                12.,
                                if on { tint } else { t.muted },
                            );
                            if hit.clicked() {
                                action = Some((i, TabAction::Select));
                                side_focus = Some(member);
                            }
                            if hit.drag_started() {
                                self.drag.source = Some(Source {
                                    tab: tab.id,
                                    member: Some(member),
                                });
                            }
                        }
                    }
                }
            });
        if let Some((i, a)) = action {
            self.tab_action(ui.ctx(), i, a);
            if let Some(member) = side_focus.take() {
                self.tabs[i].focus = member;
            }
        }
    }

    pub(super) fn header(&mut self, ui: &mut Ui, ctx: &Context, t: Theme) {
        let r = ui.max_rect();
        let mid = r.center().y;
        let mut right = window_buttons(ui, t) - 7.;
        let p = ui.painter();
        p.vline(right, (mid - 9.)..=(mid + 9.), Stroke::new(1_f32, t.line()));
        right -= 9.;
        for (symbol, action, panel) in [
            (Icon::Gear, Action::Settings, Some(Panel::Settings)),
            (Icon::Search, Action::Find, Some(Panel::Find)),
            (Icon::Grid, Action::Layout, Some(Panel::Layout)),
            (Icon::SplitRight, Action::Right, None),
            (Icon::SplitDown, Action::Below, None),
            (Icon::Commands, Action::Commands, Some(Panel::Commands)),
        ] {
            if r.width() < 680. && matches!(symbol, Icon::SplitDown | Icon::Commands) {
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
                    self.page = Page::Style;
                    self.toggle(panel);
                } else {
                    self.panel = None;
                    self.split(ctx, symbol == Icon::SplitDown);
                }
            }
        }
        let side = self.settings.tab_style == 2;
        let mut x = 10.;
        if !side && !self.tabs.is_empty() {
            let available = (right - x - 68. - (r.width() * 0.09).clamp(34., 105.)).max(119.);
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
            p.rect_filled(bg, 8., mix(t.base, t.active, 0.70));
            p.rect_stroke(
                bg,
                8.,
                Stroke::new(1_f32, t.line()),
                egui::StrokeKind::Inside,
            );
            let mut action = None;
            for i in first..first + count {
                if let Some(event) =
                    self.tab_button(ui, i, box_at(x, mid - 17., width - 4., 34.), t)
                {
                    action = Some(event);
                }
                x += width;
            }
            if let Some((idx, action)) = action {
                self.tab_action(ctx, idx, action);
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
            box_at(x + 58., r.top() + 4., right - x - 58., HEADER - 4.),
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
        if let Some(err) = &self.error {
            label(p, pos2(15., y), Align2::LEFT_CENTER, err, 12., C::LIGHT_RED);
            return;
        }
        let Some(tab) = self.tabs.get(self.current) else {
            return;
        };
        let s = &tab.pane().session;
        let alive = s.status.lock().unwrap().is_none();
        let color = if alive { t.accent } else { t.muted };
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
        let project = &tab.pane().project.data;
        if self.settings.hints && (project.branch.is_some() || project.kind.is_some()) {
            let left = sep
                + if self.tabs.len() > 1 && r.width() > 620. {
                    185.
                } else {
                    72.
                };
            if x - left > 254. {
                let mut info = project.kind.unwrap_or_default().to_owned();
                if let Some(branch) = &project.branch {
                    if !info.is_empty() {
                        info.push_str("   ·   ")
                    }
                    info.push_str("Git  ");
                    info.push_str(branch);
                }
                let rect = box_at(left, y - 12., x - left - 207., 24.);
                let text = p.layout(
                    info.clone(),
                    FontId::proportional(12.),
                    t.accent,
                    f32::INFINITY,
                );
                p.with_clip_rect(rect).galley(
                    rect.left_center() - vec2(0., text.size().y * 0.5),
                    text,
                    t.accent,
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
        let zoom = ui
            .interact(
                box_at(x - 106., y - 12., 66., 24.),
                ui.id().with("zoom"),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let c = mix(t.muted, t.accent, t.hover(&zoom));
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
                self.panel = None;
            } else {
                self.page = Page::Keys;
                self.panel = Some(Panel::Settings);
            }
        }
    }
}
