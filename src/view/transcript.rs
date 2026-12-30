//! Codex redraws its history in place. Join two adjacent pages only while
//! reading between them; the live parser and the input area stay untouched.
use super::*;
use egui::{Event, MouseWheelUnit};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Transcript {
    pages: Option<Pages>,
    remainder: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Window {
    pub start: u16,
    pub end: u16,
    pub extra: u16,
    offset: usize,
}

struct Pages {
    body: Range<usize>,
    rows: Vec<String>,
    native: usize,
    goal: i32,
    position: f32,
    waiting: Option<(bool, f64)>,
    revision: u64,
    display: Option<(Window, vt100::Parser)>,
}

fn body(screen: &Screen) -> Option<Range<usize>> {
    let composer = super::attachments::composer(screen)?;
    let end = usize::from(composer.checked_sub(2)?);
    let start = usize::from(screen.cell(0, 0)?.contents() == "›");
    (end >= start + 4).then_some(start..end)
}

fn page(screen: &Screen, body: Range<usize>) -> Vec<String> {
    screen
        .rows_formatted(0, screen.size().1.get())
        .skip(body.start)
        .take(body.len())
        .collect()
}

fn overlap(older: &[String], newer: &[String]) -> usize {
    let n = older.len();
    (1..n)
        .rev()
        .find(|&k| older[n - k..] == newer[..k] && newer[..k].iter().any(|s| !s.trim().is_empty()))
        .unwrap_or(0)
}

impl Pages {
    fn new(screen: &Screen, body: Range<usize>, revision: u64) -> Self {
        Self {
            rows: page(screen, body.clone()),
            body,
            native: 0,
            goal: 0,
            position: 0.,
            waiting: None,
            revision,
            display: None,
        }
    }

    fn accept(&mut self, next: Vec<String>, up: bool) {
        let n = self.body.len();
        let old = &self.rows[self.native..self.native + n];
        let (older, newer) = if up {
            (next.as_slice(), old)
        } else {
            (old, next.as_slice())
        };
        let distance = n - overlap(older, newer);
        let shift = if up { distance } else { 0 } as i32 - self.native as i32;
        self.goal += shift;
        self.position = (self.position + shift as f32).clamp(0., distance as f32);
        self.native = if up { 0 } else { distance };
        self.rows = older[..distance].iter().chain(newer).cloned().collect();
        self.waiting = None;
        self.display = None;
    }

    fn update(&mut self, screen: &Screen, revision: u64, now: f64) -> bool {
        if self.revision != revision {
            if body(screen).as_ref() != Some(&self.body) {
                return false;
            }
            let next = page(screen, self.body.clone());
            let n = self.body.len();
            let current = &self.rows[self.native..self.native + n];
            // A running turn may finish between the wheel event and the
            // page response. A changed status alone is not a page turn.
            if next[..n - 2] == current[..n - 2] {
                self.rows[self.native + n - 2..self.native + n].clone_from_slice(&next[n - 2..]);
            } else if let Some((up, _)) = self.waiting {
                // A new message can push the live view forward just as
                // PageUp is sent. Keep the original anchor until it arrives.
                let content = &current[..n - 2];
                if !up || overlap(content, &next) <= content.len() / 2 {
                    self.accept(next, up);
                }
            } else if let Some(index) = self.rows.windows(n).position(|rows| rows == next) {
                self.native = index;
            } else {
                return false;
            }
            self.revision = revision;
            self.display = None;
        }
        if self.waiting.is_some_and(|(_, time)| now - time > 0.35) {
            self.goal = self.native as i32;
            self.waiting = None;
        }
        true
    }

    fn advance(&mut self, delta: i32, dt: f32, now: f64, motion: bool) -> Option<bool> {
        let max = (self.rows.len() - self.body.len()) as i32;
        let n = self.body.len() as i32;
        if delta != 0 {
            if (self.goal as f32 - self.position) * (delta as f32) < 0. {
                self.goal = self.position.round() as i32;
            }
            self.goal = (self.goal + delta).clamp(-n, max + n);
        }
        let target = self.goal.clamp(0, max) as f32;
        let goal = self.goal as f32;
        self.position =
            (goal + (self.position - goal) * (-23. * dt.min(0.04)).exp()).clamp(0., max as f32);
        if !motion || (self.position - target).abs() < 0.015 {
            self.position = target;
        }
        // Wait for Codex to answer before issuing another page key. When
        // returning to the other edge, align the native viewport as well.
        if self.waiting.is_none()
            && self.position == target
            && (self.goal < 0
                || self.goal > max
                || (self.goal == 0 || self.goal == max) && self.goal != self.native as i32)
        {
            let up = self.goal < self.native as i32;
            self.waiting = Some((up, now));
            return Some(up);
        }
        None
    }

    fn render(&mut self, screen: &Screen) {
        let offset = self.position.floor() as usize;
        let (rows, cols) = screen.size();
        let window = Window {
            start: self.body.start as u16,
            end: self.body.end as u16,
            extra: rows.get(),
            offset,
        };
        if self.display.as_ref().is_some_and(|(w, _)| *w == window) {
            return;
        }
        let mut view = vt100::Parser::new((rows.get() + 1).try_into().unwrap(), cols, 0);
        let mut put = |row: usize, text: &str| {
            view.process(format!("\x1b[0m\x1b[{};1H", row + 1).as_bytes());
            view.process(text.as_bytes());
        };
        for (r, line) in screen.rows_formatted(0, cols.get()).enumerate() {
            if self.body.contains(&r) {
                put(r, &self.rows[offset + r - self.body.start]);
            } else {
                put(r, &line);
            }
        }
        if let Some(extra) = self.rows.get(offset + self.body.len()) {
            put(usize::from(rows.get()), extra);
        }
        let (r, c) = screen.cursor_position();
        view.process(format!("\x1b[{};{}H", r + 1, c + 1).as_bytes());
        self.display = Some((window, view));
    }
}

impl Transcript {
    pub fn screen<'a>(&'a self, live: &'a Screen) -> &'a Screen {
        self.pages
            .as_ref()
            .and_then(|p| p.display.as_ref())
            .map_or(live, |(_, v)| v.screen())
    }
    pub fn view(&mut self) -> Option<(Window, &mut Screen, f32)> {
        let pages = self.pages.as_mut()?;
        let (window, view) = pages.display.as_mut()?;
        Some((*window, view.screen_mut(), pages.position.fract()))
    }
    pub fn handle(
        &mut self,
        session: &Session,
        hit: &egui::Response,
        step: f32,
        motion: bool,
    ) -> bool {
        let ctx = &hit.ctx;
        let (delta, now, dt) = ctx.input(|i| {
            let delta = if hit.hovered() && hit.enabled() && !i.modifiers.any() {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        Event::MouseWheel {
                            unit,
                            delta,
                            modifiers,
                        } if !modifiers.any() => Some(
                            -delta.y
                                * match unit {
                                    MouseWheelUnit::Point => 1. / step,
                                    MouseWheelUnit::Line => 3.,
                                    MouseWheelUnit::Page => f32::from(session.size.0),
                                },
                        ),
                        _ => None,
                    })
                    .sum::<f32>()
            } else {
                0.
            };
            (delta, i.time, i.stable_dt)
        });
        if delta == 0. && self.pages.is_none() {
            return false;
        }
        let parser = session.parser.lock().unwrap();
        let screen = parser.screen();
        if !parser.callbacks().codex(screen)
            || screen.mouse_protocol_mode() != vt100::MouseProtocolMode::None
        {
            *self = Self::default();
            return false;
        }
        if delta * self.remainder < 0. {
            self.remainder = 0.;
        }
        self.remainder += delta;
        let lines = self.remainder.trunc().clamp(-300., 300.) as i32;
        self.remainder = self.remainder.fract();
        let revision = session.revision();
        if self
            .pages
            .as_mut()
            .is_some_and(|p| !p.update(screen, revision, now))
        {
            self.pages = None;
        }
        if self.pages.is_none() {
            if lines == 0 {
                return delta != 0.;
            }
            let Some(range) = body(screen) else {
                drop(parser);
                session.send(if lines < 0 { b"\x1b[5~" } else { b"\x1b[6~" }.to_vec());
                return true;
            };
            self.pages = Some(Pages::new(screen, range, revision));
        }
        let p = self.pages.as_mut().unwrap();
        let key = p.advance(lines, dt, now, motion && !hit.is_pointer_button_down_on());
        let target = p.goal.clamp(0, (p.rows.len() - p.body.len()) as i32) as f32;
        if p.position != target {
            ctx.request_repaint();
        }
        if p.waiting.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(365));
        }
        if p.position != p.native as f32 || p.waiting.is_some() {
            p.render(screen);
        } else {
            self.pages = None;
        }
        drop(parser);
        if let Some(up) = key {
            session.send(if up { b"\x1b[5~" } else { b"\x1b[6~" }.to_vec());
        }
        delta != 0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn transcript(first: usize) -> crate::session::Parser {
        let mut p = crate::session::new_parser(16, 60, 0);
        let mut text = String::from("› Запрос\r\n");
        for i in first..first + 9 {
            text.push_str(&format!("  https://example.org/{i}\r\n"));
        }
        text.push_str("  ↓ Back to bottom · esc\r\n\r\n› draft");
        p.process(text.as_bytes());
        p
    }
    #[test]
    fn joins_adjacent_pages_preserving_footer_and_visible_links() {
        let latest = transcript(20);
        let older = transcript(12);
        let mut p = Pages::new(latest.screen(), body(latest.screen()).unwrap(), 1);
        assert_eq!(p.advance(-3, 0.016, 0., true), Some(true));
        assert_eq!(p.advance(0, 0.016, 0.02, true), None);
        assert!(p.update(older.screen(), 2, 0.03));
        p.advance(0, 0.016, 0.04, true);
        assert!(p.position > 5. && p.position < 8.);
        p.advance(0, 0.016, 0.05, false);
        p.render(older.screen());
        let s = p.display.as_ref().unwrap().1.screen();
        let line = |r| s.contents_between(r, 0, r, 60);
        assert_eq!(line(0), "› Запрос");
        assert_eq!(line(12), "› draft");
        assert_eq!(Link::at(s, (1, 6)).unwrap().text, "https://example.org/17");
        assert_eq!(Selection::line(s, 9).text(s), "  https://example.org/25");
        assert_eq!(p.advance(3, 0.016, 0.06, false), Some(false));
        assert!(p.update(latest.screen(), 3, 0.07));
        assert_eq!(p.position, p.native as f32);
        assert_eq!(p.advance(0, 0.016, 0.08, false), None);
    }
    #[test]
    fn status_and_stream_updates_do_not_consume_a_pending_page() {
        let latest = transcript(20);
        let mut p = Pages::new(latest.screen(), body(latest.screen()).unwrap(), 1);
        assert_eq!(p.advance(-3, 0.016, 0., true), Some(true));
        let mut status = transcript(20);
        status.process(b"\x1b7\x1b[10;1H\x1b[K  Worked for 1s\x1b8");
        assert!(p.update(status.screen(), 2, 0.02));
        assert!(p.waiting.is_some());
        assert!(p.update(transcript(22).screen(), 3, 0.04));
        assert!(p.waiting.is_some());
        assert!(p.update(transcript(12).screen(), 4, 0.06));
        assert!(p.waiting.is_none());
        assert_eq!(p.goal, 5);
    }

    #[test]
    fn end_of_history_does_not_repeat_page_requests() {
        let live = transcript(0);
        let mut p = Pages::new(live.screen(), body(live.screen()).unwrap(), 1);
        assert_eq!(p.advance(-3, 0.01, 0., true), Some(true));
        assert!(p.update(live.screen(), 1, 0.5));
        assert_eq!(p.advance(0, 0.01, 0.5, true), None);
        assert!(!p.update(transcript(50).screen(), 2, 0.6));
    }
}
