use super::chrome::HEADER;
use super::*;
use crate::{
    palette,
    ui::{badge, box_at, label, mix, tool, Icon},
    view::{Interaction, TerminalStyle},
};
use egui::{CursorIcon, Id, Pos2, StrokeKind};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum Layout {
    Stack,
    Columns,
    Rows,
    Grid,
}

impl Layout {
    pub(super) const MODES: [(Self, &'static str, Icon); 4] = [
        (Self::Stack, "Stack", Icon::Stack),
        (Self::Columns, "Columns", Icon::SplitRight),
        (Self::Rows, "Rows", Icon::SplitDown),
        (Self::Grid, "Grid", Icon::Grid),
    ];

    fn capacity(self, rect: Rect) -> usize {
        let cols = ((rect.width() / 175.) as usize).clamp(1, 4);
        let rows = ((rect.height() / 96.) as usize).clamp(1, 4);
        match self {
            Self::Stack => 1,
            Self::Columns => cols.max(2),
            Self::Rows => rows.max(2),
            Self::Grid => cols.max(2) * rows.max(2),
        }
    }

    fn columns(self, n: usize, rect: Rect) -> usize {
        match self {
            Self::Stack | Self::Rows => 1,
            Self::Columns => n,
            Self::Grid => {
                let max_cols = ((rect.width() / 175.) as usize).clamp(2, 4);
                let max_rows = ((rect.height() / 96.) as usize).clamp(2, 4);
                ((n as f32).sqrt().ceil() as usize)
                    .max(n.div_ceil(max_rows))
                    .min(max_cols)
            }
        }
    }
}

pub(super) enum PaneAction {
    Paste(usize),
    Zoom(usize),
    Close(usize),
    Detach(usize),
    Focus(usize),
    View(Layout),
}

pub(super) fn pane_menu(hit: &egui::Response, index: usize) -> Option<PaneAction> {
    let mut selected = None;
    chrome::context_menu(hit, |ui| {
        ui.set_min_width(180.);
        for (title, action) in [
            ("Toggle pane zoom", PaneAction::Zoom(index)),
            ("Detach to a new tab", PaneAction::Detach(index)),
            ("Close this pane", PaneAction::Close(index)),
        ] {
            if ui.button(crate::i18n::tr(title)).clicked() {
                selected = Some(action);
                ui.close_menu();
            }
        }
    });
    selected
}

fn pane_strip(
    ui: &Ui,
    tab: &Tab,
    index: usize,
    r: Rect,
    drag: &mut Drag,
    t: Theme,
) -> Option<PaneAction> {
    let id = ui.id().with(("pane_bar", tab.id, index));
    let on = tab.focus == index;
    let tint = tab.tint(t);
    let p = ui.painter();
    p.rect_filled(
        r,
        5.,
        if on {
            mix(t.active, tint, 0.10)
        } else {
            t.panel
        },
    );
    let body = box_at(r.left(), r.top(), r.width() - 82., r.height());
    let hit = ui
        .interact(body, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text(crate::i18n::tr("Double click to zoom or restore"));
    if let Some(action) = pane_menu(&hit, index) {
        return Some(action);
    }
    if hit.drag_started_by(egui::PointerButton::Primary) {
        drag.source = Some(Source {
            tab: tab.id,
            member: Some(index),
        });
    }
    let profile = &tab.panes[index].session.profile;
    let clip = ui.painter_at(body);
    badge(&clip, body.left_center() + vec2(16., 0.), profile, t.panel);
    label(
        &clip,
        body.left_center() + vec2(32., 0.),
        Align2::LEFT_CENTER,
        format!("{}  {}", index + 1, tab.panes[index].label()),
        12.5,
        if on { t.text } else { t.muted },
    );
    if tool(
        ui,
        id.with("zoom"),
        box_at(r.right() - 81., r.center().y - 12., 25., 24.),
        if tab.zoomed {
            Icon::Restore
        } else {
            Icon::Maximize
        },
        crate::i18n::tr("Toggle pane zoom"),
        tab.zoomed,
        t,
    )
    .clicked()
    {
        return Some(PaneAction::Zoom(index));
    }
    if tool(
        ui,
        id.with("detach"),
        box_at(r.right() - 54., r.center().y - 12., 25., 24.),
        Icon::Detach,
        crate::i18n::tr("Detach to a new tab"),
        false,
        t,
    )
    .clicked()
    {
        return Some(PaneAction::Detach(index));
    }
    if tool(
        ui,
        id.with("close"),
        box_at(r.right() - 28., r.center().y - 12., 25., 24.),
        Icon::Close,
        crate::i18n::tr("Close this pane"),
        false,
        t,
    )
    .clicked()
        || hit.middle_clicked()
    {
        return Some(PaneAction::Close(index));
    }
    if hit.double_clicked() {
        return Some(PaneAction::Zoom(index));
    }
    if hit.clicked() {
        return Some(PaneAction::Focus(index));
    }
    None
}

fn member_bar(ui: &mut Ui, tab: &Tab, r: Rect, drag: &mut Drag, t: Theme) -> Option<PaneAction> {
    ui.painter().rect_filled(r, 0., t.panel);
    let tint = tab.tint(t);
    ui.painter().rect_filled(
        box_at(r.left() + 6., r.top() + 7., 3., r.height() - 14.),
        1.,
        tint,
    );
    let mut action = None;
    let strip = box_at(
        r.left() + 14.,
        r.top() + 4.,
        r.width() - 146.,
        r.height() - 8.,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(strip)
            .id_salt(("members", tab.id)),
    );
    let active_id = ui.id().with(("member", tab.id));
    let previous = ui.data_mut(|d| {
        let old = d.get_temp::<usize>(active_id);
        d.insert_temp(active_id, tab.focus);
        old
    });
    egui::ScrollArea::horizontal()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                for (i, pane) in tab.panes.iter().enumerate() {
                    let (r, hit) = ui.allocate_exact_size(vec2(143., 28.), Sense::click_and_drag());
                    if i == tab.focus && previous != Some(i) {
                        hit.scroll_to_me(None);
                    }
                    let active = i == tab.focus;
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        6.,
                        if active {
                            mix(t.active, tint, 0.10)
                        } else {
                            mix(t.panel, t.active, t.hover(&hit) * 0.7)
                        },
                    );
                    let color = if active { tint } else { t.muted };
                    label(
                        &ui.painter_at(r.shrink2(vec2(1., 0.)).intersect(box_at(
                            r.left(),
                            r.top(),
                            r.width() - 26.,
                            r.height(),
                        ))),
                        r.left_center() + vec2(9., 0.),
                        Align2::LEFT_CENTER,
                        format!("{}   {}", i + 1, pane.label()),
                        12.5,
                        color,
                    );
                    if let Some(choice) = pane_menu(&hit, i) {
                        action = Some(choice);
                    }
                    if hit.drag_started_by(egui::PointerButton::Primary) {
                        drag.source = Some(Source {
                            tab: tab.id,
                            member: Some(i),
                        });
                    }
                    if hit.double_clicked() {
                        action = Some(PaneAction::Zoom(i));
                    } else if hit.clicked() {
                        action = Some(PaneAction::Focus(i));
                    }
                    if hit.middle_clicked()
                        || tool(
                            ui,
                            hit.id.with("x"),
                            box_at(r.right() - 25., r.top() + 2., 23., 24.),
                            Icon::Close,
                            crate::i18n::tr("Close pane"),
                            false,
                            t,
                        )
                        .clicked()
                    {
                        action = Some(PaneAction::Close(i));
                    }
                }
            });
        });
    for (i, (mode, name, glyph)) in Layout::MODES.iter().enumerate() {
        let b = box_at(r.right() - 126. + 30. * i as f32, r.top() + 4., 29., 28.);
        if tool(
            ui,
            ui.id().with(("mode", i)),
            b,
            *glyph,
            crate::i18n::tr(name),
            tab.mode == *mode,
            t,
        )
        .clicked()
        {
            action = Some(PaneAction::View(*mode));
        }
    }
    action
}

fn cells(ui: &Ui, tab: &mut Tab, rect: Rect, count: usize, t: Theme) -> Vec<Rect> {
    if count == 1 {
        return vec![rect];
    }
    let cols = tab.mode.columns(count, rect);
    let rows = count.div_ceil(cols);
    tab.columns = cols;
    let mut result = Vec::new();
    if count == 2 {
        let vertical = cols == 2;
        let (start, width) = if vertical {
            (rect.left(), rect.width())
        } else {
            (rect.top(), rect.height())
        };
        // Clamp the displayed split, not the saved ratio, on a temporary resize.
        let min = if vertical {
            (156. / width).clamp(0.12, 0.5)
        } else {
            (84. / width).clamp(0.12, 0.5)
        };
        let at = start + width * tab.ratio.clamp(min, 1. - min);
        let mut a = rect;
        let mut b = rect;
        let divider = if vertical {
            a.max.x = at - 3.;
            b.min.x = at + 3.;
            box_at(at - 3., rect.top(), 6., rect.height())
        } else {
            a.max.y = at - 3.;
            b.min.y = at + 3.;
            box_at(rect.left(), at - 3., rect.width(), 6.)
        };
        let hit = ui
            .interact(
                divider,
                ui.id().with(("divider", tab.id)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(if vertical {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        if hit.double_clicked() {
            tab.ratio = 0.5;
        }
        if hit.dragged() {
            if let Some(pos) = hit.interact_pointer_pos() {
                let relative = (if vertical { pos.x } else { pos.y }) - start;
                tab.ratio = (relative / width).clamp(min, 1. - min);
            }
        }
        let p = ui.painter();
        p.rect_filled(divider, 0., t.panel);
        let grip = if vertical {
            vec2(3., 32.)
        } else {
            vec2(32., 3.)
        };
        p.rect_filled(
            Rect::from_center_size(divider.center(), grip),
            2.,
            mix(t.muted, t.accent, t.hover(&hit)),
        );
        return vec![a, b];
    }
    let h = rect.height() / rows as f32;
    for i in 0..count {
        let row = i / cols;
        let width = rect.width() / cols.min(count - row * cols) as f32;
        result.push(
            box_at(
                rect.left() + width * (i % cols) as f32,
                rect.top() + h * row as f32,
                width,
                h,
            )
            .shrink(2.),
        );
    }
    result
}

impl Velox {
    pub(super) fn content(&mut self, ui: &mut Ui, t: Theme, colors: &[C; palette::COUNT]) {
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        let mut rect = ui.max_rect();
        let mut action = None;
        let mut font = FontId::monospace(self.settings.font);
        if self.settings.face == 1 {
            font.family = FontFamily::Name("Consolas".into());
        } else if self.settings.face == 2 {
            font.family = FontFamily::Name("Custom".into());
        }
        let scale = ui.ctx().pixels_per_point();
        let step = ui.fonts(|f| {
            vec2(
                (f.glyph_width(&font, 'M') * scale).round() / scale,
                (f.row_height(&font) + self.settings.spacing as f32).ceil(),
            )
        });
        let style = TerminalStyle {
            search: (self.panel == Some(Panel::Find)).then_some(&self.search),
            font: &font,
            step,
            colors,
            settings: &self.settings,
            hints: self.settings.hints && self.panel.is_none(),
            language: self.settings.hints_locale(),
        };
        let zoomed = tab.zoomed || self.focus_mode;
        let member_row = tab.group()
            && !zoomed
            && self.settings.tab_style == 0
            && (tab.mode == Layout::Stack || tab.panes.len() > tab.mode.capacity(rect));
        if member_row {
            let bar = box_at(rect.left(), rect.top(), rect.width(), 36.);
            action = member_bar(ui, tab, bar, &mut self.drag, t);
            rect.min.y += 36.;
        }
        let capacity = if zoomed { 1 } else { tab.mode.capacity(rect) };
        let start = tab.focus / capacity * capacity;
        let count = (tab.panes.len() - start).min(capacity);
        if count == 1 && !zoomed && tab.mode != Layout::Grid {
            tab.columns = 1;
        }
        let tint = tab.tint(t);
        let dropping = self.panel.is_none()
            && ui.input(|i| !i.raw.hovered_files.is_empty() || !i.raw.dropped_files.is_empty());
        let pointer = dropping
            .then(|| crate::paths::drop_position(ui.ctx()))
            .flatten();
        for (i, area) in cells(ui, tab, rect, count, t).into_iter().enumerate() {
            let index = start + i;
            let mut work = area;
            if tab.group()
                && !self.focus_mode
                && !member_row
                && (tab.zoomed || tab.mode != Layout::Stack)
            {
                let bar = box_at(work.left() + 3., work.top() + 3., work.width() - 6., 28.);
                if let Some(a) = pane_strip(ui, tab, index, bar, &mut self.drag, t) {
                    action = Some(a);
                }
                work.min.y += 31.;
            }
            if tab.group() && count > 1 {
                let f = t.fade(
                    ui.ctx(),
                    ui.id().with(("focus", tab.id, index)),
                    index == tab.focus,
                    0.13,
                );
                ui.painter().hline(
                    (area.left() + 8.)..=(area.right() - 8.),
                    area.top() + 1.,
                    Stroke::new(2_f32, tint.gamma_multiply(f)),
                );
                ui.painter().rect_stroke(
                    area.shrink(1.),
                    6.,
                    Stroke::new(1_f32, mix(t.line(), tint, 0.65 * f)),
                    StrokeKind::Inside,
                );
            }
            match tab.panes[index].draw(ui, index, work, tab.focus == index, t, &style) {
                Interaction::Focus => action = Some(PaneAction::Focus(index)),
                Interaction::Paste if self.settings.right_paste && self.panel.is_none() => {
                    action = Some(PaneAction::Paste(index))
                }
                _ => {}
            }
            if dropping && pointer.map_or(index == tab.focus, |p| area.contains(p)) {
                let files = ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
                if files.is_empty() {
                    let p = ui.painter_at(area);
                    p.rect_filled(area.shrink(3.), 8., t.accent.gamma_multiply(0.10));
                    p.rect_stroke(
                        area.shrink(3.),
                        8.,
                        Stroke::new(1.5_f32, t.accent),
                        StrokeKind::Inside,
                    );
                    let badge = Rect::from_center_size(area.center(), vec2(188., 38.));
                    p.rect_filled(badge, 9., t.active);
                    label(
                        &p,
                        badge.center(),
                        Align2::CENTER_CENTER,
                        crate::i18n::tr("Insert paths"),
                        14.,
                        t.accent,
                    );
                } else {
                    let pane = &mut tab.panes[index];
                    match crate::paths::arguments(pane.session.profile.name, &files) {
                        Ok(data) => {
                            let bracketed = pane
                                .session
                                .parser
                                .lock()
                                .unwrap()
                                .screen()
                                .bracketed_paste();
                            pane.send(input::paste(&data, bracketed));
                            action = Some(PaneAction::Focus(index));
                            self.error = None;
                        }
                        Err(e) => self.error = Some(e.into()),
                    }
                }
            }
        }
        if let Some(action) = action {
            self.pane_action(ui.ctx(), self.current, action);
        }
    }

    pub(super) fn pane_action(&mut self, ctx: &Context, index: usize, action: PaneAction) {
        // Closing a background group's member must not redirect keyboard input.
        if !matches!(action, PaneAction::Close(_)) {
            self.select(index);
        }
        let tab = &mut self.tabs[index];
        match action {
            PaneAction::Paste(i) => {
                tab.focus = i;
                self.perform(ctx, Action::Paste, None);
            }
            PaneAction::Zoom(i) => {
                tab.focus = i;
                tab.zoomed = !tab.zoomed;
            }
            PaneAction::View(mode) => tab.change_layout(mode),
            PaneAction::Detach(i) => self.detach(i),
            PaneAction::Focus(i) => tab.focus = i,
            PaneAction::Close(i) => {
                self.spaces.remember(tab, Some(i));
                tab.remove(i);
            }
        }
    }
}

impl Tab {
    pub(super) fn group(&self) -> bool {
        self.panes.len() > 1
    }
    pub(super) fn title(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        if self.group() {
            localized_format!("Group {}", "Группа {}", "Grupo {}", self.id)
        } else {
            self.pane().label().into()
        }
    }
    pub(super) fn tint(&self, t: Theme) -> C {
        [
            t.accent,
            C::from_rgb(161, 157, 255),
            C::from_rgb(255, 178, 115),
            C::from_rgb(109, 196, 255),
            C::from_rgb(244, 134, 173),
        ][self.id as usize % 5]
    }
    fn remove(&mut self, idx: usize) -> Pane {
        self.zoomed = false;
        let pane = self.panes.remove(idx);
        if self.focus > idx || self.focus >= self.panes.len() {
            self.focus = self.focus.saturating_sub(1);
        }
        if !self.group() {
            self.title.clear();
            self.collapsed = false;
            self.mode = Layout::Stack;
            self.ratio = 0.5;
        }
        pane
    }
    pub(super) fn change_layout(&mut self, mode: Layout) {
        self.zoomed = false;
        self.mode = mode;
        self.ratio = 0.5;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Source {
    pub tab: u64,
    pub member: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DropTarget {
    Insert(usize),
    Join(u64, Layout, bool),
    Detach,
    SplitNew(Layout, bool),
}

#[derive(Default)]
pub(super) struct Drag {
    pub source: Option<Source>,
    pub slots: Vec<(u64, Rect)>,
}

impl Velox {
    pub(super) fn sort_pins(&mut self) {
        if let Some(id) = self.tabs.get(self.current).map(|t| t.id) {
            self.tabs.sort_by_key(|t| !t.pinned);
            self.current = self.tabs.iter().position(|t| t.id == id).unwrap();
        }
    }

    pub(super) fn pin_tab(&mut self, index: usize) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.pinned = !tab.pinned;
            self.sort_pins();
        }
    }

    pub(super) fn select(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if idx != self.current {
            self.previous = self.tabs.get(self.current).map(|t| t.id);
        }
        self.current = idx;
        self.panel = None;
    }

    fn beside(&self, source: u64) -> Option<u64> {
        let active = self.tabs.get(self.current)?;
        if active.id != source {
            return Some(active.id);
        }
        self.previous
            .filter(|id| *id != source && self.tabs.iter().any(|t| t.id == *id))
            .or_else(|| self.tabs.iter().find(|t| t.id != source).map(|t| t.id))
    }

    fn extract(&mut self, source: Source) -> Tab {
        let idx = self.tabs.iter().position(|t| t.id == source.tab).unwrap();
        if let Some(member) = source.member.filter(|_| self.tabs[idx].group()) {
            self.next_id += 1;
            Tab::single(self.next_id, self.tabs[idx].remove(member))
        } else {
            self.tabs.remove(idx)
        }
    }

    pub(super) fn detach(&mut self, idx: usize) {
        if !self.tabs[self.current].group() {
            return;
        }
        let src = Source {
            tab: self.tabs[self.current].id,
            member: Some(idx),
        };
        let new = self.extract(src);
        self.tabs.insert(self.current + 1, new);
        self.select(self.current + 1);
        self.sort_pins();
    }
    pub(super) fn ungroup(&mut self) {
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        if !tab.group() {
            return;
        }
        let focus = tab.focus;
        let rest = tab.panes.split_off(1);
        tab.focus = 0;
        tab.title.clear();
        tab.change_layout(Layout::Stack);
        for (i, pane) in rest.into_iter().enumerate() {
            self.next_id += 1;
            self.tabs
                .insert(self.current + 1 + i, Tab::single(self.next_id, pane));
        }
        self.select(self.current + focus);
        self.sort_pins();
    }
    pub(super) fn close_member(&mut self, ctx: &Context, idx: usize) {
        if self.tabs[self.current].group() {
            self.pane_action(ctx, self.current, PaneAction::Close(idx));
            self.panel = None;
        } else {
            self.close(ctx, self.current, true);
        }
    }
    pub(super) fn join_next(&mut self, ctx: &Context, all: bool) {
        if self.tabs.len() <= 1 {
            return;
        }
        let dest = self.tabs[self.current].id;
        let next = self.tabs[(self.current + 1) % self.tabs.len()].id;
        let sources: Vec<_> = self
            .tabs
            .iter()
            .filter(|t| t.id != dest && (all || t.id == next))
            .map(|t| t.id)
            .collect();
        for id in sources {
            self.place(
                ctx,
                Source {
                    tab: id,
                    member: None,
                },
                DropTarget::Join(
                    dest,
                    if all { Layout::Grid } else { Layout::Columns },
                    false,
                ),
            );
        }
        self.tabs[self.current].focus = 0;
    }
    fn place(&mut self, ctx: &Context, src: Source, drop: DropTarget) {
        let Some(si) = self.tabs.iter().position(|t| t.id == src.tab) else {
            return;
        };
        if src.member.is_some_and(|m| m >= self.tabs[si].panes.len()) {
            return;
        }
        self.panel = None;
        match drop {
            DropTarget::Insert(mut dst) => {
                let removed = src.member.is_none() || !self.tabs[si].group();
                let item = self.extract(src);
                if removed && dst > si {
                    dst -= 1;
                }
                self.current = dst.min(self.tabs.len());
                self.tabs.insert(self.current, item);
            }
            DropTarget::Join(dest, mode, front) => {
                if !self.tabs.iter().any(|t| t.id == dest) {
                    return;
                }
                if dest == src.tab {
                    let Some(member) = src.member.filter(|_| self.tabs[si].group()) else {
                        return;
                    };
                    self.select(si);
                    let tab = &mut self.tabs[si];
                    // A reorder never dissolves the group, even when it has just two panes.
                    let moved = tab.panes.remove(member);
                    tab.focus = if front { 0 } else { tab.panes.len() };
                    tab.panes.insert(tab.focus, moved);
                    if tab.mode != mode {
                        tab.change_layout(mode);
                    }
                    tab.zoomed = false;
                    tab.collapsed = false;
                    return;
                }
                let mut incoming = self.extract(src);
                self.current = self.tabs.iter().position(|t| t.id == dest).unwrap();
                let tab = &mut self.tabs[self.current];
                tab.change_layout(mode);
                tab.pinned |= incoming.pinned;
                tab.collapsed = false;
                tab.focus = incoming.focus + if front { 0 } else { tab.panes.len() };
                if front {
                    incoming.panes.append(&mut tab.panes);
                    tab.panes = incoming.panes;
                } else {
                    tab.panes.extend(incoming.panes);
                }
            }
            DropTarget::Detach => {
                if let Some(i) = src.member {
                    self.select(si);
                    self.detach(i);
                }
            }
            DropTarget::SplitNew(mode, front) => {
                self.select(si);
                if self.tabs[si].group() {
                    self.tabs[si].change_layout(mode);
                    return;
                }
                self.split(ctx, mode == Layout::Rows);
                if self.tabs[si].group() {
                    if !front {
                        self.tabs[si].panes.swap(0, 1);
                    }
                    self.tabs[si].focus = usize::from(!front);
                }
            }
        }
        self.sort_pins();
    }

    fn target(&self, src: Source, pos: Pos2, content: Rect) -> Option<(DropTarget, Rect, String)> {
        let side = self.settings.tab_style == 2;
        for (i, &(id, r)) in self.drag.slots.iter().enumerate() {
            if !r.expand(2.).contains(pos) {
                continue;
            }
            let point = if side {
                (pos.y - r.top()) / r.height()
            } else {
                (pos.x - r.left()) / r.width()
            };
            if (0.25..0.75).contains(&point) && id != src.tab {
                return Some((
                    DropTarget::Join(id, Layout::Stack, false),
                    r,
                    crate::i18n::tr("Group tabs").into(),
                ));
            }
            let after = point > 0.5;
            let index = self.tabs.iter().position(|t| t.id == id).unwrap_or(i) + usize::from(after);
            let line = if side {
                box_at(
                    r.left(),
                    if after { r.bottom() } else { r.top() },
                    r.width(),
                    3.,
                )
            } else {
                box_at(
                    if after { r.right() } else { r.left() },
                    r.top(),
                    3.,
                    r.height(),
                )
            };
            return Some((
                DropTarget::Insert(index),
                line,
                crate::i18n::tr("Move tab").into(),
            ));
        }
        if !content.contains(pos) {
            if src.member.is_some() && pos.y < content.top() {
                return Some((
                    DropTarget::Detach,
                    box_at(4., 4., 160., 38.),
                    crate::i18n::tr("Move to new tab").into(),
                ));
            }
            if pos.y < HEADER && !side {
                return Some((
                    DropTarget::Insert(self.tabs.len()),
                    box_at(pos.x, 6., 3., 36.),
                    crate::i18n::tr("Move to end").into(),
                ));
            }
            return None;
        }
        let x = (pos.x - content.left()) / content.width();
        let y = (pos.y - content.top()) / content.height();
        let dest = if src.member.is_some() {
            // A member dragged from a background group belongs in the visible workspace.
            self.tabs.get(self.current).map(|tab| tab.id)
        } else {
            self.beside(src.tab)
        };
        let other = dest
            .and_then(|id| self.tabs.iter().find(|t| t.id == id))
            .map(Tab::title)
            .unwrap_or_else(|| crate::i18n::tr("New pane").into());
        if x.min(1. - x).min(y.min(1. - y)) > 0.29 {
            if let Some(id) = dest.filter(|&d| d != src.tab) {
                return Some((
                    DropTarget::Join(id, Layout::Stack, false),
                    content.shrink(8.),
                    localized_format!(
                        "Group with · {other}",
                        "В группу · {other}",
                        "Agrupar con · {other}"
                    ),
                ));
            }
            if src.member.is_some() {
                return Some((
                    DropTarget::Detach,
                    content.shrink(8.),
                    crate::i18n::tr("Move to new tab").into(),
                ));
            }
            return None;
        }
        let (mode, front, title, region) = if x.min(1. - x) <= y.min(1. - y) {
            let w = content.width() / 2.;
            (
                Layout::Columns,
                x < 0.5,
                if x < 0.5 {
                    crate::i18n::tr("Left")
                } else {
                    crate::i18n::tr("Right")
                },
                box_at(
                    if x < 0.5 {
                        content.left()
                    } else {
                        content.center().x
                    },
                    content.top(),
                    w,
                    content.height(),
                ),
            )
        } else {
            let h = content.height() / 2.;
            (
                Layout::Rows,
                y < 0.5,
                if y < 0.5 {
                    crate::i18n::tr("Top")
                } else {
                    crate::i18n::tr("Bottom")
                },
                box_at(
                    content.left(),
                    if y < 0.5 {
                        content.top()
                    } else {
                        content.center().y
                    },
                    content.width(),
                    h,
                ),
            )
        };
        let action = dest.map_or(DropTarget::SplitNew(mode, front), |id| {
            DropTarget::Join(id, mode, front)
        });
        Some((action, region.shrink(5.), format!("{title} · {other}")))
    }

    pub(super) fn drag_preview(&mut self, ctx: &Context, content: Rect, t: Theme) {
        let Some(source) = self.drag.source else {
            return;
        };
        if ctx.input(|i| i.key_pressed(Key::Escape) || !i.focused) {
            self.drag.source = None;
            return;
        }
        let Some(pos) = ctx.pointer_interact_pos() else {
            self.drag.source = None;
            return;
        };
        let target = self.target(source, pos, content);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.drag.source = None;
            if let Some((action, _, _)) =
                target.filter(|_| ctx.input(|i| i.pointer.primary_released()))
            {
                self.place(ctx, source, action);
            }
            ctx.request_repaint();
            return;
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("drop")));
        if let Some((_, r, text)) = target {
            painter.rect_filled(r, 7., t.accent.gamma_multiply(0.13));
            painter.rect_stroke(r, 7., Stroke::new(2_f32, t.accent), StrokeKind::Inside);
            let g = painter.layout_no_wrap(text, FontId::proportional(14.), t.base);
            let size = g.size() + vec2(26., 16.);
            let center = if r.height() > 65. && r.width() > size.x {
                r.center()
            } else {
                pos + vec2(0., 40.)
            };
            let bounds = ctx.screen_rect().shrink(4.).shrink2(size / 2.);
            let bubble = Rect::from_center_size(bounds.clamp(center), size);
            painter.rect_filled(bubble, 9., t.accent);
            painter.galley(bubble.center() - g.size() / 2., g, t.base);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn split(ctx: &Context) -> Velox {
        let mut app = Velox::empty(Settings::parse("profile=CMD\nmotion=false"));
        let cmd = app.default_profile();
        app.profiles[cmd].args = &["/d"];
        app.open(ctx, cmd, None);
        app.split(ctx, false);
        app.tabs[0].title = "Build".into();
        app.tabs[0].ratio = 0.36;
        app
    }

    #[test]
    fn moving_tabs_and_panes_preserves_group_geometry_and_identity() {
        let ctx = Context::default();
        let mut app = split(&ctx);
        let id = app.tabs[0].id;
        let original = app.tabs[0].panes[1].session.parser.clone();
        let mut src = Source {
            tab: id,
            member: Some(1),
        };
        app.place(&ctx, src, DropTarget::Join(id, Layout::Columns, true));
        assert_eq!(app.tabs[0].title, "Build");
        assert_eq!(app.tabs[0].focus, 0);
        assert!(std::sync::Arc::ptr_eq(
            &original,
            &app.tabs[0].pane().session.parser
        ));
        app.open(&ctx, app.default_profile(), None);
        src.member = None;
        app.place(&ctx, src, DropTarget::Insert(2));
        assert_eq!(app.tabs[1].ratio, 0.36);
        app.pin_tab(1);
        app.place(&ctx, src, DropTarget::Insert(2));
        assert_eq!(app.tabs[0].id, id);
        assert!(app.tabs[0].pinned);
        assert_eq!(app.current, 0);

        app.tabs[0].change_layout(Layout::Grid);
        app.tabs[0].columns = 2;
        app.focus_mode = true;
        let _ = ctx.run(Default::default(), |ctx| app.render(ctx));
        assert_eq!(app.tabs[0].columns, 2);
    }

    #[test]
    fn dragging_a_background_group_member_targets_the_visible_workspace() {
        let ctx = Context::default();
        let mut app = split(&ctx);
        app.settings.tab_style = 2;
        let src = Source {
            tab: app.tabs[0].id,
            member: Some(0),
        };
        app.open(&ctx, app.default_profile(), None);
        let dest = app.tabs[1].id;
        let area = box_at(210., 48., 800., 600.);
        let (target, _, _) = app.target(src, area.left_center(), area).unwrap();
        assert_eq!(target, DropTarget::Join(dest, Layout::Columns, true));
        app.place(&ctx, src, target);
        assert_eq!(app.tabs[0].panes.len(), 1);
        assert_eq!(app.tabs[1].panes.len(), 2);
        assert_eq!(app.current, 1);
    }

    fn click(ctx: &Context, app: &mut Velox, size: egui::Vec2, pos: Pos2) {
        let frame = |app: &mut Velox, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.render(ctx));
        };
        frame(app, vec![]);
        for pressed in [true, false] {
            frame(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        frame(app, vec![]);
    }

    #[test]
    fn sidebar_collapse_focus_and_close_keep_other_groups_running() {
        let ctx = Context::default();
        let mut app = split(&ctx);
        app.settings.tab_style = 2;
        app.tabs[0].change_layout(Layout::Stack);
        app.open(&ctx, app.default_profile(), None);
        app.split(&ctx, false);
        let active = app.tabs[1].pane().session.parser.clone();
        let size = vec2(900., 620.);
        click(&ctx, &mut app, size, pos2(15., 101.));
        assert!(app.tabs[0].collapsed);
        assert_eq!(app.current, 1);
        click(&ctx, &mut app, size, pos2(15., 101.));
        assert!(!app.tabs[0].collapsed);
        click(&ctx, &mut app, size, pos2(72., 136.));
        assert_eq!((app.current, app.tabs[0].focus), (0, 0));
        click(&ctx, &mut app, size, pos2(72., 270.));
        assert_eq!((app.current, app.tabs[1].focus), (1, 1));
        click(&ctx, &mut app, size, pos2(178., 136.));
        assert_eq!(app.tabs[0].panes.len(), 1);
        assert!(std::sync::Arc::ptr_eq(
            &active,
            &app.tabs[app.current].pane().session.parser
        ));
    }

    #[test]
    fn compact_picker_and_narrow_settings_keep_navigation_available() {
        let ctx = Context::default();
        let mut app = split(&ctx);
        app.settings.tab_style = 1;
        app.tabs[0].change_layout(Layout::Stack);
        let size = vec2(540., 320.);
        click(&ctx, &mut app, size, pos2(28., 24.));
        assert!(ctx.memory(|m| m.any_popup_open()));
        click(&ctx, &mut app, size, pos2(73., 59.));
        assert_eq!(app.tabs[0].focus, 0);
        assert!(!ctx.memory(|m| m.any_popup_open()));

        app.settings.tab_style = 2;
        app.toggle(Panel::Settings);
        click(&ctx, &mut app, size, pos2(48., 24.));
        assert!(app.panel.is_none() && app.settings_open);
        click(&ctx, &mut app, size, pos2(26., 24.));
        assert!(app.panel == Some(Panel::Settings));
        click(&ctx, &mut app, size, pos2(312., 24.));
        assert!(app.panel == Some(Panel::Commands));
    }
}
