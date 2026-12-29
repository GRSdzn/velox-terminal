use super::super::browser::Batch;
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Cell {
    Root(usize),
    Member(usize, usize),
}

impl Velox {
    pub(super) fn header_cells(&self) -> (Vec<Cell>, usize) {
        let mut cells = Vec::with_capacity(self.tab_count());
        let mut focus = 0;
        for slot in 0..self.tab_count() {
            let active = slot == self.active_slot();
            if active {
                focus = cells.len();
            }
            cells.push(Cell::Root(slot));
            if self.settings.tab_style != 3 {
                continue;
            }
            if let Some(Item::Shell(i)) = self.tab_at(slot) {
                let tab = &self.tabs[i];
                if tab.group() && (active || tab.expanded) {
                    if active {
                        focus = cells.len() + tab.focus;
                    }
                    cells.extend((0..tab.panes.len()).map(|n| Cell::Member(i, n)));
                }
            }
        }
        (cells, focus)
    }

    pub(super) fn inline_member(
        &mut self,
        ui: &Ui,
        at: (usize, usize),
        r: Rect,
        edge: Option<f32>,
        t: Theme,
    ) -> Option<TabAction> {
        let (i, n) = at;
        let tab = &self.tabs[i];
        let pane = &tab.panes[n];
        let id = ui.id().with(("inline", tab.id, n));
        let active = i == self.current && self.panel != Some(Panel::Settings) && n == tab.focus;
        let close = active || ui.rect_contains_pointer(r);
        let body = r.with_max_x(r.right() - if close { 26. } else { 5. });
        let hit = tab_hit(ui, id, r, body, edge, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        let tint = tab.tint(t);
        let p = ui.painter();
        let fill = if active {
            0.24
        } else {
            0.065 + 0.07 * t.hover(&hit)
        };
        p.rect_filled(r, 7., mix(t.panel, tint, fill));
        p.hline(
            (r.left() - 3.)..=(r.right() + 1.),
            r.bottom() - 1.,
            Stroke::new(2_f32, tint.gamma_multiply(if active { 1. } else { 0.42 })),
        );
        let mut text = body.with_min_x(r.left() + 9.);
        if body.width() > 98. {
            badge(p, r.left_center() + vec2(16., 0.), &pane.session.profile, t);
            text.min.x += 21.;
        }
        if !active && pane.session.unread() {
            p.circle_filled(text.right_center() - vec2(4., 0.), 3., tint);
            text.max.x -= 12.;
        }
        short_label(
            ui,
            text,
            pane.label(),
            12.5,
            if active { t.text } else { t.muted },
        );
        self.drag.members.push((tab.id, n, r, false));
        if hit.drag_started_by(egui::PointerButton::Primary) {
            self.drag.begin(Source {
                tab: tab.id,
                member: Some(n),
            });
        }
        let mut action = pane_menu(&hit, n);
        if hit.clicked() {
            action = Some(PaneAction::Focus(n));
        }
        if hit.middle_clicked()
            || (close
                && tool(
                    ui,
                    id.with("close"),
                    Rect::from_center_size(r.right_center() - vec2(13., 0.), vec2(23., 24.)),
                    Icon::Close,
                    tr("Close tab"),
                    false,
                    t,
                )
                .clicked())
        {
            action = Some(PaneAction::Close(n));
        }
        if self.drag.source.is_none() {
            hit.on_hover_text(format!("{}  ·  {}", tab.title(), pane.label()));
        }
        action.map(TabAction::Member)
    }

    pub(super) fn tab_context(
        &self,
        ui: &mut Ui,
        i: usize,
        pin: &str,
        close: &str,
    ) -> Option<TabAction> {
        let tab = &self.tabs[i];
        let multi = self.strip.marked.len() > 1 && self.strip.marked.contains(&tab.id);
        let mut action = None;
        ui.set_min_width(202.);
        if multi {
            ui.label(
                egui::RichText::new(localized_format!(
                    "Selected · {}",
                    "Выбрано · {}",
                    "Selección · {}",
                    self.strip.marked.len()
                ))
                .color(ui.visuals().text_color()),
            );
            ui.separator();
            for (name, mode) in [
                ("Group tabs", Layout::Stack),
                ("Tile vertically", Layout::Columns),
                ("Tile horizontally", Layout::Rows),
                ("Tile in grid", Layout::Grid),
            ] {
                if ui.button(tr(name)).clicked() {
                    action = Some(TabAction::Batch(Batch::Group(mode)));
                }
            }
            ui.separator();
            let pin = self
                .tabs
                .iter()
                .any(|t| self.strip.marked.contains(&t.id) && !t.pinned);
            if ui
                .button(tr(if pin {
                    "Pin selected"
                } else {
                    "Unpin selected"
                }))
                .clicked()
            {
                action = Some(TabAction::Batch(Batch::Pin(pin)));
            }
            if ui.button(tr("Close selected…")).clicked() {
                action = Some(TabAction::Batch(Batch::Close));
            }
            if ui.button(tr("Close others…")).clicked() {
                action = Some(TabAction::Batch(Batch::Others));
            }
        } else {
            if ui.button(tr("New tab in group")).clicked() {
                action = Some(TabAction::Run(Action::InGroup));
            }
            if ui
                .add_enabled(
                    !self.spaces.loading(),
                    egui::Button::new(tr("Duplicate tab")),
                )
                .clicked()
            {
                action = Some(TabAction::Run(Action::CloneTab));
            }
            if ui.button(tr("Move to new window")).clicked() {
                action = Some(TabAction::MoveWindow);
            }
            if ui.button(pin).clicked() {
                action = Some(TabAction::Pin);
            }
            if ui.button(tr("Groups and layouts")).clicked() {
                action = Some(TabAction::Menu);
            }
            if tab.group() && ui.button(tr("Ungroup into tabs")).clicked() {
                action = Some(TabAction::Ungroup);
            }
            ui.menu_button(tr("Select and arrange"), |ui| {
                if ui.button(tr("Select same profile")).clicked() {
                    action = Some(TabAction::Batch(Batch::Related));
                }
                for run in [
                    Action::MoveLeft,
                    Action::MoveRight,
                    Action::Right,
                    Action::Below,
                    Action::Focus,
                ] {
                    if ui.button(run.label()).clicked() {
                        action = Some(TabAction::Run(run));
                    }
                }
            });
            if let Some(snapshot) = self.closed_menu(ui) {
                action = Some(TabAction::Restore(snapshot));
            }
            ui.separator();
            ui.menu_button(tr("Close multiple"), |ui| {
                for (name, kind) in [
                    ("Close others…", Batch::Others),
                    ("Close to the left…", Batch::Left),
                    ("Close to the right…", Batch::Right),
                ] {
                    if ui.button(tr(name)).clicked() {
                        action = Some(TabAction::Batch(kind));
                    }
                }
            });
            if !tab.pinned && ui.button(close).clicked() {
                action = Some(TabAction::Close);
            }
        }
        if action.is_some() {
            ui.close_menu();
        }
        action
    }
}

pub(super) fn preview(ui: &mut Ui, tab: &Tab, t: Theme) {
    // Don't wait on a busy PTY. The preview has no history or image cache.
    let Ok(parser) = tab.pane().session.parser.try_lock() else {
        return;
    };
    let screen = parser.screen();
    let mut rows: std::collections::VecDeque<String> = std::collections::VecDeque::with_capacity(6);
    for line in screen.rows(0, screen.size().1.get()) {
        if line.trim().is_empty() {
            continue;
        }
        if rows.len() == 6 {
            rows.pop_front();
        }
        rows.push_back(line.chars().take(52).collect());
    }
    drop(parser);
    if !rows.is_empty() {
        ui.separator();
        for line in rows {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(line)
                        .monospace()
                        .size(11.5)
                        .color(t.text),
                )
                .truncate(),
            );
        }
    }
}
