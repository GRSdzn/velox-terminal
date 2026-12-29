//! Search a page at a time, releasing the terminal lock before matching text.
use crate::{i18n::tr, session::Session};
use eframe::egui::Context;
use regex::RegexBuilder;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use unicode_width::UnicodeWidthStr;

const LIMIT: usize = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hit {
    pub depth: usize,
    pub left: u16,
    pub right: u16,
}

#[derive(Default, Clone, PartialEq)]
pub struct Options {
    pub text: String,
    pub case: bool,
    pub pattern: bool,
}

impl Options {
    fn scan(
        &self,
        parser: &Mutex<crate::session::Parser>,
        cancel: &AtomicBool,
    ) -> Result<Vec<Hit>, &'static str> {
        let pattern = if self.pattern {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };
        let re = RegexBuilder::new(&pattern)
            .size_limit(1024 * 1024)
            .case_insensitive(!self.case)
            .build()
            .map_err(|_| tr("Invalid or complex expression"))?;
        let mut results = Vec::new();
        let mut offset = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let (top, lines) = {
                let mut p = parser.lock().unwrap();
                let screen = p.screen_mut();
                let initial = screen.scrollback();
                let (rows, cols) = screen.size();
                screen.set_scrollback(offset);
                let top = screen.scrollback() + usize::from(rows.get()) - 1;
                // The oldest page may overlap the previous one.
                let count = (top + 1).saturating_sub(offset);
                let lines = screen.rows(0, cols.get()).take(count).collect::<Vec<_>>();
                screen.set_scrollback(initial);
                (top, lines)
            };
            if lines.is_empty() {
                break;
            }
            for (row, line) in lines.iter().enumerate().rev() {
                let start = results.len();
                let mut end = 0;
                let mut column = 0;
                for m in re.find_iter(line).filter(|m| !m.is_empty()) {
                    column += line[end..m.start()].width();
                    let left = column;
                    column += m.as_str().width();
                    end = m.end();
                    results.push(Hit {
                        depth: top - row,
                        left: left as u16,
                        right: column.saturating_sub(1).max(left) as u16,
                    });
                }
                results[start..].reverse();
                if results.len() >= LIMIT {
                    results.truncate(LIMIT);
                    return Ok(results);
                }
            }
            offset = top + 1;
        }
        Ok(results)
    }
}

struct Job {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Vec<Hit>, &'static str>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Search {
    pub options: Options,
    hits: Vec<Hit>,
    at: usize,
    job: Option<Job>,
    revision: Option<u64>,
    scheduled: Option<std::time::Instant>,
    error: Option<&'static str>,
}

impl Search {
    pub fn reset(&mut self) {
        self.job = None;
        self.hits.clear();
        self.at = 0;
        self.revision = None;
        self.scheduled = None;
        self.error = None;
    }

    pub fn visible(&self, revision: u64, offset: usize, rows: u16) -> &[Hit] {
        if self.revision != Some(revision) {
            return &[];
        }
        let first = self.hits.partition_point(|h| h.depth < offset);
        let last = self
            .hits
            .partition_point(|h| h.depth < offset + usize::from(rows));
        &self.hits[first..last]
    }

    pub fn status(&self) -> String {
        if let Some(msg) = self.error {
            return msg.into();
        }
        if self.job.is_some() || self.scheduled.is_some() {
            return "…".into();
        }
        if self.options.text.is_empty() {
            return String::new();
        }
        let count = self.hits.len();
        if count == 0 {
            return tr("No results").into();
        }
        let cap = if count == LIMIT { "+" } else { "" };
        format!("{} / {count}{cap}", self.at + 1)
    }

    pub fn advance(&mut self, ctx: &Context, session: &Session, direction: isize) -> Option<Hit> {
        let revision = session.revision();
        if self.options.text.is_empty() {
            return None;
        }
        if self.revision != Some(revision) {
            self.reset();
            self.revision = Some(revision);
            // Coalesce rapid typing, terminal resizes and bursts of shell output.
            self.scheduled = Some(std::time::Instant::now() + std::time::Duration::from_millis(85));
        }
        if let Some(deadline) = self.scheduled {
            let delay = deadline.saturating_duration_since(std::time::Instant::now());
            if !delay.is_zero() && direction == 0 {
                ctx.request_repaint_after(delay);
                return None;
            }
            self.scheduled = None;
            let options = self.options.clone();
            let parser = session.parser.clone();
            let viewport_id = ctx.viewport_id();
            let ctx = ctx.clone();
            let (tx, rx) = mpsc::channel();
            let cancel = Arc::new(AtomicBool::new(false));
            self.job = Some(Job {
                cancel: cancel.clone(),
                rx,
            });
            std::thread::spawn(move || {
                let results = options.scan(&parser, &cancel);
                if tx.send(results).is_ok() {
                    ctx.request_repaint_of(viewport_id);
                }
            });
        }
        if let Some(job) = &self.job {
            match job.rx.try_recv() {
                Ok(Ok(hits)) => self.hits = hits,
                Ok(Err(message)) => self.error = Some(message),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some(tr("Search interrupted"))
                }
            }
            self.job = None;
        } else if direction == 0 {
            return None;
        }
        if self.hits.is_empty() {
            return None;
        }
        self.at = (self.at as isize + direction).rem_euclid(self.hits.len() as isize) as usize;
        Some(self.hits[self.at])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scans_only_retained_lines_and_restores_scroll_position() {
        let mut p = crate::session::new_parser(31, 50, crate::session::HISTORY);
        for n in 0..10_000 {
            p.process(format!("line {n}\r\n").as_bytes());
        }
        p.screen_mut().set_scrollback(925);
        let lock = Mutex::new(p);
        let mut query = Options {
            text: "line ".into(),
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let hits = query.scan(&lock, &cancel).unwrap();
        assert_eq!(hits.len(), crate::session::HISTORY + 30);
        assert!(hits
            .windows(2)
            .all(|pair| pair[0].depth + 1 == pair[1].depth));
        query.text = "line 9000".into();
        assert_eq!(query.scan(&lock, &cancel).unwrap()[0].depth, 1000);
        assert_eq!(lock.lock().unwrap().screen().scrollback(), 925);
        query.text = "line 1000".into();
        assert!(query.scan(&lock, &cancel).unwrap().is_empty());
    }

    #[test]
    fn counts_repeats_and_unicode_across_overlapping_pages() {
        let mut parser = crate::session::new_parser(3, 40, 5000);
        parser.process("中Ёж ёЖ\r\n2\r\n3\r\n4\r\n5\r\n6\r\nЁЖ".as_bytes());
        parser.screen_mut().set_scrollback(2);
        let lock = Mutex::new(parser);
        let cancel = AtomicBool::new(false);
        let mut options = Options {
            text: "ёж".into(),
            ..Default::default()
        };
        let hits = options.scan(&lock, &cancel).unwrap();
        assert_eq!(hits.len(), 3);
        assert_eq!(hits[0].depth, 0);
        assert_eq!(
            hits[1],
            Hit {
                depth: 6,
                left: 5,
                right: 6
            }
        );
        assert_eq!(
            hits[2],
            Hit {
                depth: 6,
                left: 2,
                right: 3
            }
        );
        assert_eq!(lock.lock().unwrap().screen().scrollback(), 2);
        options.case = true;
        assert!(options.scan(&lock, &cancel).unwrap().is_empty());
        options.pattern = true;
        options.text = "^[2-5]$".into();
        assert_eq!(options.scan(&lock, &cancel).unwrap().len(), 4);
        options.text = "[".into();
        assert!(options.scan(&lock, &cancel).is_err());
    }
}
