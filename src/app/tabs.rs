//! Visual tab order. Settings is a single gap between shell tabs, never a PTY.
use super::*;
use std::ops::Range;

/// Space between the first tab and the fixed window controls.
pub(super) struct Row {
    pub capacity: usize,
    pub width: f32,
    pub switcher: f32,
    pub arrows: bool,
}

impl Row {
    pub fn new(window: f32, space: f32, total: usize, style: usize) -> Self {
        let compact = style == 1;
        let minimum = if compact { 74. } else { 82. };
        let maximum = if compact { 149. } else { 202. };
        // Reserve the split + button and a reliable window drag target.
        let room = space - 58. - (window * 0.038).clamp(20., 60.);
        let mut switcher = if total > 1 { 58. } else { 0. };
        let overflow = style != 2 && room - switcher < minimum * total as f32;
        let arrows = overflow && window >= 600.;
        if overflow {
            switcher = if total >= 100 { 84. } else { 66. };
            if arrows {
                switcher += 48.;
            }
        }
        let available = room - switcher;
        let capacity = ((available / minimum) as usize).max(1);
        let width = (available / total.clamp(1, capacity) as f32).clamp(66., maximum);
        Self {
            capacity,
            width,
            switcher,
            arrows,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Item {
    Shell(usize),
    Settings,
}

#[derive(Default)]
pub(super) struct Strip {
    pub marked: Vec<u64>,
    settings_visit: u64,
    browsing: Option<(usize, usize)>,
    // None follows the end as new sessions open.
    settings_at: Option<usize>,
    first: usize,
    edge: Option<(bool, f64)>,
    wheel: (f32, f64),
    pub sidebar_focus: Option<(usize, usize, i32)>,
    pub query: String,
    pub result: usize,
}

impl Strip {
    pub fn reset_settings(&mut self) {
        self.settings_at = None;
        self.settings_visit = 0;
    }

    pub fn wheel_step(&mut self, input: &egui::InputState) -> Option<bool> {
        let delta = input.raw_scroll_delta.y + input.raw_scroll_delta.x;
        if delta == 0. || !input.modifiers.is_none() {
            return None;
        }
        // A wheel detent is one tab. A touchpad can emit dozens of small
        // pixel deltas per gesture, so accumulate those before switching.
        let mut stepped = false;
        for event in &input.events {
            if let Event::MouseWheel {
                modifiers, unit, ..
            } = event
            {
                if !modifiers.is_none() {
                    return None;
                }
                stepped |= !matches!(unit, egui::MouseWheelUnit::Point);
            }
        }
        let (distance, last) = &mut self.wheel;
        if input.time - *last > 0.25 || *distance * delta < 0. {
            *distance = 0.;
        }
        *last = input.time;
        *distance += delta;
        if stepped || distance.abs() >= 36. {
            *distance = 0.;
            Some(delta < 0.)
        } else {
            None
        }
    }

    pub fn browse(&mut self, active: usize, total: usize, capacity: usize, forward: bool) {
        self.first = if forward {
            (self.first + 1).min(total.saturating_sub(capacity))
        } else {
            self.first.saturating_sub(1)
        };
        self.browsing = Some((active, total));
    }

    pub fn visible(
        &mut self,
        total: usize,
        active: usize,
        capacity: usize,
        dragging: bool,
    ) -> Range<usize> {
        let count = capacity.max(1).min(total);
        self.first = self.first.min(total - count);
        if self.browsing != Some((active, total)) || count == total {
            self.browsing = None;
        }
        if !dragging && total > 0 && self.browsing.is_none() {
            self.first = self
                .first
                .min(active)
                .max((active + 1).saturating_sub(count));
            self.edge = None;
        }
        self.first..self.first + count
    }

    pub fn scroll_drag(&mut self, ctx: &Context, forward: Option<bool>, last: usize) {
        let Some(forward) = forward.filter(|&right| {
            if right {
                self.first < last
            } else {
                self.first > 0
            }
        }) else {
            self.edge = None;
            return;
        };
        let time = ctx.input(|i| i.time);
        let deadline = match self.edge {
            Some((dir, at)) if dir == forward => at,
            _ => time + 0.32,
        };
        let next = if time >= deadline {
            if forward {
                self.first += 1;
            } else {
                self.first -= 1;
            }
            ctx.request_repaint();
            time + 0.17
        } else {
            deadline
        };
        self.edge = Some((forward, next));
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(next - time));
    }
}

impl Velox {
    // Distinguish shells that would otherwise have identical captions.
    // Only the displayed caption changes. Session and group names stay intact.
    pub(super) fn tab_caption(&self, index: usize) -> String {
        let tab = &self.tabs[index];
        if self.tabs.len() >= 3
            && !tab.group()
            && tab.title.is_empty()
            && tab.pane().title.is_empty()
        {
            let session = &tab.pane().session;
            if let Some(dir) = &session.directory {
                if let Some(folder) = dir.file_name().and_then(|n| n.to_str()) {
                    if self.tabs.iter().any(|other| {
                        !other.group()
                            && other.title.is_empty()
                            && other.pane().title.is_empty()
                            && other.pane().session.profile.name == session.profile.name
                            && other.pane().session.directory.as_ref() != Some(dir)
                    }) {
                        return folder.to_owned();
                    }
                }
            }
        }
        tab.title()
    }

    pub(super) fn tab_count(&self) -> usize {
        self.tabs.len() + usize::from(self.settings_open)
    }

    pub(super) fn settings_slot(&self) -> usize {
        self.strip
            .settings_at
            .unwrap_or(self.tabs.len())
            .min(self.tabs.len())
    }

    pub(super) fn shell_slot(&self, index: usize) -> usize {
        index + usize::from(self.settings_open && self.settings_slot() <= index)
    }

    pub(super) fn active_slot(&self) -> usize {
        if self.panel == Some(Panel::Settings) {
            self.settings_slot()
        } else {
            self.shell_slot(self.current)
        }
    }

    pub(super) fn tab_at(&self, slot: usize) -> Option<Item> {
        if slot >= self.tab_count() {
            return None;
        }
        let pos = self.settings_slot();
        Some(if self.settings_open && slot == pos {
            Item::Settings
        } else {
            Item::Shell(slot - usize::from(self.settings_open && slot > pos))
        })
    }

    pub(super) fn select_slot(&mut self, slot: usize) {
        self.strip.browsing = None;
        self.strip.sidebar_focus = None;
        match self.tab_at(slot) {
            Some(Item::Shell(i)) => self.select(i),
            Some(Item::Settings) if self.panel != Some(Panel::Settings) => {
                self.toggle(Panel::Settings)
            }
            _ => {}
        }
    }

    pub(super) fn sessions(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.tab_count()).flat_map(|slot| {
            let count = match self.tab_at(slot) {
                Some(Item::Shell(i)) => self.tabs[i].panes.len(),
                _ => 1,
            };
            (0..count).map(move |member| (slot, member))
        })
    }

    pub(super) fn session_number(&self, slot: usize, member: usize) -> usize {
        let before = slot - usize::from(self.settings_open && self.settings_slot() < slot);
        slot + 1
            + member
            + self.tabs[..before.min(self.tabs.len())]
                .iter()
                .map(|t| t.panes.len() - 1)
                .sum::<usize>()
    }

    pub(super) fn session_caption(&self, slot: usize, member: usize) -> String {
        match self.tab_at(slot) {
            Some(Item::Shell(i)) if self.tabs[i].group() => format!(
                "{}  /  {}",
                self.tabs[i].title(),
                self.tabs[i].panes[member].label()
            ),
            Some(Item::Shell(i)) => self.tab_caption(i),
            _ => crate::i18n::tr("Settings").to_owned(),
        }
    }

    pub(super) fn select_session(&mut self, slot: usize, member: usize) {
        self.select_slot(slot);
        if let Some(Item::Shell(i)) = self.tab_at(slot) {
            self.tabs[i].focus = member;
        }
    }

    pub(super) fn visit(&mut self, ctx: &Context) {
        // Keep the order frozen throughout a Ctrl+Tab chord, including repeats.
        if ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt) {
            return;
        }
        let pass = ctx.cumulative_pass_nr() + 1;
        if self.panel == Some(Panel::Settings) {
            self.strip.settings_visit = pass;
        } else if let Some(tab) = self.tabs.get_mut(self.current) {
            tab.panes[tab.focus].last_visit = pass;
        }
    }

    pub(super) fn cycle(&mut self, forward: bool) {
        if !self.settings.recent_order {
            self.step_tab(forward);
            return;
        }
        let mut order = self.sessions().collect::<Vec<_>>();
        let current = self.active_slot();
        let is_current = |(slot, member): &(usize, usize)| {
            *slot == current
                && match self.tab_at(*slot) {
                    Some(Item::Shell(i)) => self.tabs[i].focus == *member,
                    _ => true,
                }
        };
        order.sort_by_key(|&(slot, n)| {
            std::cmp::Reverse(match self.tab_at(slot) {
                Some(Item::Shell(i)) => self.tabs[i].panes[n].last_visit,
                _ => self.strip.settings_visit,
            })
        });
        if let Some(at) = order.iter().position(is_current) {
            let next = if forward {
                at + 1
            } else {
                at + order.len() - 1
            };
            let (slot, member) = order[next % order.len()];
            self.select_session(slot, member);
        }
    }

    pub(super) fn step_tab(&mut self, forward: bool) {
        self.strip.browsing = None;
        let n = self.tab_count();
        if n == 0 {
            return;
        }
        self.strip.marked.clear();
        if self.panel != Some(Panel::Settings) {
            if let Some(tab) = self.tabs.get_mut(self.current) {
                if forward && tab.focus + 1 < tab.panes.len() {
                    tab.focus += 1;
                    return;
                } else if !forward && tab.focus > 0 {
                    tab.focus -= 1;
                    return;
                }
            }
        }
        self.select_slot((self.active_slot() + if forward { 1 } else { n - 1 }) % n);
        if self.panel != Some(Panel::Settings) {
            let tab = &mut self.tabs[self.current];
            tab.focus = if forward { 0 } else { tab.panes.len() - 1 };
        }
    }

    // Drop positions designate the gap *before* a visual slot.
    pub(super) fn move_settings(&mut self, gap: usize) {
        if self.settings_open {
            let at = gap - usize::from(gap > self.settings_slot());
            self.strip.settings_at = (at < self.tabs.len()).then_some(at);
        }
    }

    pub(super) fn take_tab(&mut self, index: usize) -> Tab {
        if let Some(at) = self.strip.settings_at.as_mut() {
            *at -= usize::from(index < *at);
        }
        self.tabs.remove(index)
    }

    pub(super) fn insert_tab(&mut self, index: usize, tab: Tab) {
        if let Some(at) = self.strip.settings_at.as_mut() {
            *at += usize::from(index <= *at);
        }
        self.tabs.insert(index, tab);
    }

    pub(super) fn insert_at_slot(&mut self, slot: usize, tab: Tab) {
        let at = self.settings_slot();
        if self.settings_open && slot > at {
            // Moving a terminal past the trailing settings tab fixes its position.
            self.strip.settings_at = Some(at);
            self.current = (slot - 1).min(self.tabs.len());
            self.tabs.insert(self.current, tab);
        } else {
            self.current = slot.min(self.tabs.len());
            self.insert_tab(self.current, tab);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_keeps_space_for_tabs_and_dragging_without_hiding_actions() {
        for window in (540..=2560).step_by(7) {
            let width = window as f32;
            // System buttons, divider, settings, More and left inset.
            let space = width - 218.;
            for style in 0..=1 {
                for n in [1, 2, 3, 6, 8, 10, 20, 50, 100, 255] {
                    let row = Row::new(width, space, n, style);
                    let end = row.width * n.min(row.capacity) as f32 + 58. + row.switcher;
                    assert!(end + 19.9 <= space, "{window} {style} {n}");
                    assert!(row.width >= 74.);
                    assert_eq!(row.switcher > 0., n > 1);
                    assert_eq!(row.arrows, n > row.capacity && window >= 600);
                }
            }
        }
        for (window, minimum) in [(540., 2), (680., 3), (900., 5), (1120., 8), (1366., 10)] {
            let row = Row::new(window, window - 218., minimum, 0);
            assert!(row.capacity >= minimum);
        }
    }

    #[test]
    fn a_moving_window_reveals_the_active_slot_but_stays_put_during_drag() {
        let mut strip = Strip::default();
        for total in 1..=35 {
            for capacity in 1..=15 {
                for active in (0..total).chain((0..total).rev()) {
                    let visible = strip.visible(total, active, capacity, false);
                    assert!(visible.contains(&active));
                    assert_eq!(visible.len(), capacity.min(total));
                    assert!(visible.end <= total);
                    assert_eq!(strip.visible(total, 0, capacity, true), visible);
                }
            }
        }
        assert!(strip.visible(0, 0, 1, false).is_empty());
    }
}
