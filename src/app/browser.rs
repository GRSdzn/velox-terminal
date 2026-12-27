//! Operations on a selection use stable IDs. A pin, drop or asynchronous
//! workspace launch may change the display order while a menu is open.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Batch {
    Group(Layout),
    Pin(bool),
    Close,
    Others,
    Left,
    Right,
    Related,
}

impl Velox {
    pub(super) fn mark_tab(&mut self, i: usize, range: bool, additive: bool) {
        let id = self.tabs[i].id;
        let marked = &mut self.strip.marked;
        if range {
            if !additive {
                marked.clear();
            }
            for tab in &self.tabs[i.min(self.current)..=i.max(self.current)] {
                if !marked.contains(&tab.id) {
                    marked.push(tab.id);
                }
            }
        } else {
            if marked.is_empty() {
                marked.push(self.tabs[self.current].id);
            }
            if let Some(at) = marked.iter().position(|&x| x == id) {
                marked.remove(at);
            } else {
                marked.push(id);
            }
        }
    }

    pub(super) fn batch(&mut self, ctx: &Context, i: usize, action: Batch) {
        let marked = std::mem::take(&mut self.strip.marked);
        let id = self.tabs[i].id;
        let chosen = |tab: &Tab| {
            if marked.contains(&id) {
                marked.contains(&tab.id)
            } else {
                tab.id == id
            }
        };
        match action {
            Batch::Related => {
                let profile = self.tabs[i].pane().session.profile.name;
                self.strip.marked = self
                    .tabs
                    .iter()
                    .filter(|t| t.pane().session.profile.name == profile)
                    .map(|t| t.id)
                    .collect();
            }
            Batch::Pin(pin) => {
                for tab in self.tabs.iter_mut().filter(|t| chosen(t)) {
                    tab.pinned = pin;
                }
                self.sort_pins();
            }
            Batch::Group(mode) => {
                let mut ids = self.tabs.iter().filter(|t| chosen(t)).map(|t| t.id);
                let Some(dest) = ids.next() else {
                    return;
                };
                let active = self.tabs[self.current].id;
                let focus = self
                    .tabs
                    .iter()
                    .filter(|t| chosen(t))
                    .map(|t| (t.id, t.panes.len(), t.focus))
                    .scan(0, |offset, (key, n, focus)| {
                        let index = *offset + focus;
                        *offset += n;
                        Some((key, index))
                    })
                    .find(|(key, _)| *key == active)
                    .map_or(0, |(_, n)| n);
                let others: Vec<_> = ids.collect();
                for tab in others {
                    self.place(
                        ctx,
                        Source { tab, member: None },
                        workspace::DropTarget::Join(dest, mode, false),
                    );
                }
                let index = self.tabs.iter().position(|t| t.id == dest).unwrap();
                self.select(index);
                self.tabs[index].focus = focus;
                self.tabs[index].change_layout(mode);
            }
            close => {
                let ids: Vec<_> = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(index, tab)| {
                        !tab.pinned
                            && match close {
                                Batch::Others => !chosen(tab),
                                Batch::Left => *index < i,
                                Batch::Right => *index > i,
                                _ => chosen(tab),
                            }
                    })
                    .map(|(_, tab)| tab.id)
                    .collect();
                if !ids.is_empty() {
                    self.closing = Some(ids);
                    self.panel = Some(Panel::CloseGroup);
                }
            }
        }
    }

    pub(super) fn move_marked(&mut self, gap: usize) {
        let marked = std::mem::take(&mut self.strip.marked);
        let active = self.tabs[self.current].id;
        let mut dst = gap;
        let mut moved = Vec::new();
        for index in (0..self.tabs.len()).rev() {
            if marked.contains(&self.tabs[index].id) {
                dst -= usize::from(self.shell_slot(index) < gap);
                moved.push(self.take_tab(index));
            }
        }
        for (offset, tab) in moved.into_iter().rev().enumerate() {
            self.insert_at_slot(dst + offset, tab);
        }
        self.current = self.tabs.iter().position(|t| t.id == active).unwrap();
        self.sort_pins();
    }

    pub(super) fn shift_tab(&mut self, ctx: &Context, forward: bool) {
        let slot = self.active_slot();
        if (forward && slot + 1 >= self.tab_count()) || (!forward && slot == 0) {
            return;
        }
        let gap = if forward { slot + 2 } else { slot - 1 };
        if self.panel == Some(Panel::Settings) {
            self.move_settings(gap);
        } else {
            self.strip.marked.clear();
            let src = Source {
                tab: self.tabs[self.current].id,
                member: None,
            };
            self.place(ctx, src, workspace::DropTarget::Insert(gap));
        }
    }
}
