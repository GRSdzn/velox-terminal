//! Track shell boundaries without keeping command text or a second scrollback.
use std::time::{Duration, Instant};
use vt100::Screen;

#[derive(Clone, Copy, Debug)]
pub struct Completion {
    pub command_id: Option<u64>,
    pub elapsed: Duration,
    pub code: Option<i32>,
}

struct Running {
    command_id: Option<u64>,
    cwd: Option<std::path::PathBuf>,
    start: Instant,
    first: usize,
    marked: bool,
}

#[derive(Default)]
pub struct Activity {
    discarded: usize,
    codex: bool,
    running: Option<Running>,
    output: Option<std::ops::Range<usize>>,
    pub cwd: Option<std::path::PathBuf>,
    pub ready: Option<(Completion, crate::diagnostics::Batch)>,
    pub last: Option<Completion>,
    changed: bool,
}

impl Activity {
    fn row(&self, screen: &Screen) -> usize {
        self.discarded + screen.scrollback_len() + usize::from(screen.cursor_position().0)
    }

    pub fn submit(&mut self, screen: &Screen, profile: &str, data: &[u8]) {
        if data.last() != Some(&b'\r') || screen.alternate_screen() {
            return;
        }
        if let Some(prompt) = crate::hints::prompt(screen, profile) {
            if !prompt.prefix.is_empty() || data.len() > 1 {
                // Compare consecutive runs without retaining command text.
                use std::hash::{BuildHasher, RandomState};
                static KEYS: std::sync::LazyLock<RandomState> =
                    std::sync::LazyLock::new(RandomState::new);
                let command_id = prompt
                    .cwd
                    .as_ref()
                    .map(|dir| KEYS.hash_one((dir, &prompt.prefix, data)));
                self.running = Some(Running {
                    command_id,
                    cwd: prompt.cwd,
                    start: Instant::now(),
                    first: self.row(screen) + 1,
                    marked: false,
                });
            }
        }
    }

    fn finish(&mut self, end: usize, code: Option<i32>) {
        if let Some(run) = self.running.take() {
            self.cwd = run.cwd;
            self.last = Some(Completion {
                command_id: run.command_id,
                elapsed: run.start.elapsed(),
                code,
            });
            self.output = (end > run.first).then_some(run.first..end);
            self.changed = true;
        }
    }

    pub fn codex(&self, screen: &Screen) -> bool {
        self.codex && screen.bracketed_paste() && screen.scrollback() == 0
    }

    pub fn observe(&mut self, screen: &mut Screen, profile: &str) -> bool {
        if self.codex
            && (!screen.bracketed_paste() || crate::hints::prompt(screen, profile).is_some())
        {
            self.codex = false;
        }
        if let Some(run) = &self.running {
            let end = self.row(screen);
            if !run.marked && end >= run.first && !screen.alternate_screen() {
                let offset = screen.scrollback();
                screen.set_scrollback(0);
                if crate::hints::prompt(screen, profile).is_some_and(|p| p.prefix.is_empty()) {
                    self.finish(end, None);
                }
                screen.set_scrollback(offset);
            }
        }
        std::mem::take(&mut self.changed)
    }

    pub fn reset_rows(&mut self) {
        self.output = None;
        self.running = None;
    }

    pub fn fallback_directory(&mut self, dir: Option<&std::path::Path>) {
        if let Some(run) = &mut self.running {
            if run.cwd.is_none() {
                run.cwd = dir.map(std::path::Path::to_owned);
            }
        }
    }

    pub fn copy(&self, screen: &mut Screen) -> Option<String> {
        self.extract(screen, self.output.clone()?)
    }

    pub fn diagnostic_tail(&self, screen: &mut Screen) -> Option<(String, bool)> {
        let mut range = self.output.clone()?;
        let first = range.start;
        range.start = first
            .max(self.discarded)
            .max(range.end.saturating_sub(1500));
        let partial = first != range.start;
        self.extract(screen, range).map(|s| (s, partial))
    }

    fn extract(&self, screen: &mut Screen, range: std::ops::Range<usize>) -> Option<String> {
        let bottom = self.discarded + screen.scrollback_len();
        let (height, width) = screen.size();
        if screen.alternate_screen()
            || range.start < self.discarded
            || range.end > bottom + usize::from(height.get())
        {
            return None;
        }
        let offset = screen.scrollback();
        let mut start = range.start;
        let mut text = String::new();
        // Page through the retained rows, preserving wrapped lines and the user's position.
        while start < range.end {
            let scroll = bottom.saturating_sub(start);
            screen.set_scrollback(scroll);
            let first = start - (bottom - scroll);
            let count = (range.end - start).min(usize::from(height.get()) - first);
            for (i, line) in screen
                .rows(0, width.get())
                .skip(first)
                .take(count)
                .enumerate()
            {
                text.push_str(&line);
                if !screen.row_wrapped((first + i) as u16) {
                    text.push('\n');
                }
            }
            start += count;
        }
        screen.set_scrollback(offset);
        let len = text.trim_end_matches('\n').len();
        text.truncate(len);
        (!text.is_empty()).then_some(text)
    }
}

impl vt100::Callbacks for Activity {
    fn on_scroll(&mut self, _: vt100::capture::RowContents<'_>, alternate: bool) {
        if !alternate {
            self.discarded += 1;
        }
    }
    fn unhandled_osc(&mut self, screen: &mut Screen, params: &[&[u8]]) {
        // Codex CLI advertises its activity with OSC 7501. Never guess based
        // on a command in the scrollback or a process in a different tab.
        if let [b"7501", fields, ..] = params {
            self.codex = fields.split(|&b| b == b':').any(|kv| kv == b"app=codex");
            return;
        }
        // OSC 133 and VS Code's OSC 633 carry an exit status. Prompt detection alone never does.
        if screen.alternate_screen() || !matches!(params.first(), Some(&b"133" | &b"633")) {
            return;
        }
        match params.get(1).copied() {
            Some(b"C") => {
                let row = self.row(screen);
                let previous = self.running.take().filter(|run| !run.marked);
                self.running = Some(Running {
                    command_id: previous.as_ref().and_then(|r| r.command_id),
                    cwd: previous.and_then(|r| r.cwd),
                    start: Instant::now(),
                    first: row,
                    marked: true,
                });
            }
            Some(b"D") => {
                let code = params
                    .get(2)
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .and_then(|s| s.parse().ok());
                let end = self.row(screen) + usize::from(screen.cursor_position().1 != 0);
                self.finish(end, code);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::session::new_parser;

    #[test]
    fn codex_uses_activity_signals_only_in_bracketed_mode() {
        let mut p = new_parser(5, 64, 5);
        p.process(b"PS D:\\> codex\r\n");
        assert!(!p.callbacks().codex(p.screen()));
        p.process(b"\x1b[?2004h\x1b]7501;state=idle:app=codex\x1b\\");
        assert!(p.callbacks().codex(p.screen()));
        p.process(b"\x1b[?2004l");
        let (s, a) = p.screen_and_callbacks_mut();
        a.observe(s, "PowerShell");
        assert!(!a.codex(s));
        p.process(b"\x1b[?2004h\x1b]7501;state=idle:app=other\x07");
        assert!(!p.callbacks().codex(p.screen()));
    }

    #[test]
    fn detect_prompt_and_copy_across_pages_without_moving_scroll() {
        let mut p = new_parser(3, 30, 10);
        p.process(b"C:\\>dir");
        let (s, a) = p.screen_and_callbacks_mut();
        a.submit(s, "CMD", b"\r");
        p.process("\r\none\r\nдва\r\nthree\r\nfour\r\nC:\\>".as_bytes());
        let (s, a) = p.screen_and_callbacks_mut();
        s.set_scrollback(2);
        assert!(a.observe(s, "CMD"));
        assert!(!a.observe(s, "CMD"));
        assert_eq!(a.last.unwrap().code, None);
        assert_eq!(a.copy(s).as_deref(), Some("one\nдва\nthree\nfour"));
        assert_eq!(s.scrollback(), 2);
        a.reset_rows();
        assert!(a.copy(s).is_none());
    }

    #[test]
    fn diagnostic_tail_survives_eviction_without_moving_scroll() {
        let mut p = new_parser(6, 46, 1600);
        p.process(b"\x1b]133;C\x07");
        p.process("unrelated line\r\n".repeat(2200).as_bytes());
        p.process(b"file.c:10:2: error: type\r\n\x1b]133;D;1\x07");
        let (s, a) = p.screen_and_callbacks_mut();
        s.set_scrollback(19);
        assert!(a.copy(s).is_none());
        let (text, partial) = a.diagnostic_tail(s).unwrap();
        assert!(partial);
        assert_eq!(text.lines().count(), 1500);
        assert!(text.ends_with("file.c:10:2: error: type"));
        assert_eq!(s.scrollback(), 19);
    }

    #[test]
    fn marked_exit_code_split_input_and_retention_limit() {
        let mut p = new_parser(3, 12, 2);
        for byte in b"\x1b]133;C\x07long command output\r\n\x1b]133;D;17\x07" {
            p.process(&[*byte]);
        }
        let (s, a) = p.screen_and_callbacks_mut();
        assert_eq!(a.last.unwrap().code, Some(17));
        assert_eq!(a.copy(s).as_deref(), Some("long command output"));
        p.process(b"\r\n1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n");
        let (s, a) = p.screen_and_callbacks_mut();
        assert!(a.copy(s).is_none());
    }
}
