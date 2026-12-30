//! Cache styled terminal runs in cell coordinates. Pixel placement, the cursor,
//! hints and hover effects can change without revisiting the terminal cells.
use super::*;

// ConPTY often leaves both prompts and status text at the default ink.
// Only supply a fallback for recognizable Codex UI rows, never code or SGR.
fn codex_ink(text: &str) -> Option<usize> {
    let status = text.trim_start_matches([' ', '─', '━']);
    if text.starts_with("› ") || text == "›" {
        Some(12)
    } else if status.starts_with("Worked for ")
        || status.starts_with("Working (")
        || status.starts_with("• Working (")
    {
        Some(11)
    } else if status.starts_with("↓ Back to bottom") || status.starts_with("New activity ·") {
        Some(6)
    } else if status.starts_with("⚠") || status.starts_with("Warning:") {
        Some(3)
    } else if status.starts_with("✖") || status.starts_with("Error:") {
        Some(9)
    } else if let Some(message) = text.strip_prefix("• ") {
        [
            "Ran ",
            "Running ",
            "Explored",
            "Read ",
            "Searched ",
            "Edited ",
            "Added ",
            "Deleted ",
            "Updated Plan",
            "Called ",
        ]
        .iter()
        .any(|prefix| message.starts_with(prefix))
        .then_some(13)
    } else {
        None
    }
}

// Classify cells without building another copy of a command or changing its text.
// Explicit SGR colours from the shell always take precedence.
#[derive(Default)]
struct CommandLine {
    seen_command: bool,
    token: Option<usize>,
    quote: Option<char>,
    escape: bool,
}

impl CommandLine {
    fn next(&mut self, ch: char) -> usize {
        if self.escape {
            self.escape = false;
        } else if self.quote == Some(ch) {
            self.quote = None;
        } else if (ch == '`' || ch == '^') && self.quote.is_none() {
            self.escape = true;
        } else if self.quote.is_none() {
            match ch {
                '|' | '&' | ';' | '<' | '>' => {
                    self.token = None;
                    self.seen_command = matches!(ch, '<' | '>');
                    return palette::OPERATOR;
                }
                ' ' | '\t' => {
                    self.token = None;
                    return palette::TEXT;
                }
                '\'' | '"' => self.quote = Some(ch),
                _ => {}
            }
        }
        *self.token.get_or_insert_with(|| {
            if !self.seen_command {
                self.seen_command = true;
                palette::COMMAND
            } else if matches!(ch, '-' | '/') {
                palette::OPTION
            } else {
                palette::ARGUMENT
            }
        })
    }
}

struct Run {
    slot: u16,
    start: u16,
    end: u16,
    style: (C, C, bool),
    text: std::ops::Range<usize>,
}

#[derive(PartialEq)]
pub(super) struct Key {
    pub codex: bool,
    pub window: Option<transcript::Window>,
    pub revision: u64,
    pub first: usize,
    pub extra: bool,
    pub selection: Option<Selection>,
    pub colors: [C; COUNT],
    pub color_prompt: bool,
    pub syntax: bool,
    pub separators: bool,
}

#[derive(Default)]
pub(super) struct Grid {
    key: Option<Key>,
    runs: Vec<Run>,
    rules: Vec<u16>,
    text: String,
    offset: usize,
}

impl Grid {
    fn finish(&mut self, slot: u16, start: u16, end: u16, style: (C, C, bool), base: C) {
        let last = self.offset + self.text[self.offset..].trim_end().len();
        if end > start && (last > self.offset || style.1 != base || style.2) {
            self.runs.push(Run {
                slot,
                start,
                end,
                style,
                text: self.offset..last,
            });
        }
        self.text.truncate(last);
        self.offset = last;
    }

    pub fn update(&mut self, screen: &mut Screen, key: Key) -> bool {
        if self.key.as_ref() == Some(&key) {
            return false;
        }
        self.runs.clear();
        self.rules.clear();
        self.text.clear();
        self.offset = 0;
        let target = screen.scrollback();
        let (rows, cols) = screen.size();
        let (rows, cols) = (rows.get(), cols.get());
        let colors = &key.colors;
        let default_fg = colors[palette::TEXT];
        let selection_ink = crate::ui::ink(colors[palette::SELECTION]);
        let default_bg = colors[palette::BACKGROUND];
        screen.set_scrollback(key.first);
        let mut syntax = CommandLine::default();
        let mut continuation = false;
        for slot in 0..rows + u16::from(key.extra) {
            let row = if slot == rows {
                screen.set_scrollback(key.first.saturating_sub(1));
                rows - 1
            } else {
                slot
            };
            let role = if key.codex && key.syntax {
                codex_ink(&screen.contents_between(row, 0, row, cols))
            } else {
                None
            };
            let prompt = if !key.codex
                && !continuation
                && (key.color_prompt || key.syntax || key.separators)
                && !screen.alternate_screen()
            {
                prompt_end(screen, row, cols)
            } else {
                0
            };
            if key.separators && prompt > 0 && (slot > 0 || key.first > 0) {
                self.rules.push(slot);
            }
            if !continuation {
                syntax = CommandLine::default();
            }
            let command_line = prompt > 0 || continuation;
            continuation = command_line && screen.row_wrapped(row);
            let mut start = 0;
            let mut style = (default_fg, default_bg, false);
            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let base_fg = if let Some(index) = role {
                    colors[index]
                } else if key.codex && key.syntax && col == 0 && cell.contents() == "•" {
                    colors[10]
                } else if col < prompt && key.color_prompt {
                    colors[palette::PROMPT]
                } else if key.syntax && command_line && col >= prompt {
                    colors[syntax.next(cell.contents().chars().next().unwrap_or(' '))]
                } else {
                    default_fg
                };
                let mut fg = color(cell.fgcolor(), base_fg, cell.bold(), colors);
                let mut bg = color(cell.bgcolor(), default_bg, false, colors);
                if cell.dim() {
                    fg = crate::ui::mix(fg, bg, 0.42);
                }
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if key.selection.is_some_and(|s| s.contains((row, col))) {
                    bg = colors[palette::SELECTION];
                    fg = selection_ink;
                }
                let next = (fg, bg, cell.underline());
                if style != next || cell.is_wide() {
                    self.finish(slot, start, col, style, default_bg);
                    style = next;
                    start = col;
                }
                if cell.has_contents() {
                    self.text.push_str(cell.contents());
                } else {
                    self.text.push(' ');
                }
                if cell.is_wide() {
                    self.finish(slot, start, (col + 2).min(cols), style, default_bg);
                    start = (col + 2).min(cols);
                }
            }

            self.finish(slot, start, cols, style, default_bg);
        }
        screen.set_scrollback(target);
        self.key = Some(key);
        true
    }

    pub fn paint(
        &self,
        painter: &egui::Painter,
        origin: Pos2,
        fraction: f32,
        step: Vec2,
        font: &FontId,
        base: C,
    ) {
        if let Some(key) = &self.key {
            let rule = Stroke::new(1_f32, key.colors[palette::TEXT].gamma_multiply(0.09));
            for &slot in &self.rules {
                let top = origin.y + (slot as f32 - fraction) * step.y;
                painter.hline(painter.clip_rect().x_range(), top, rule);
            }
        }
        let window = self.key.as_ref().and_then(|k| k.window);
        let body = window.map(|w| {
            let mut clip = painter.clip_rect();
            clip.min.y = clip.min.y.max(origin.y + f32::from(w.start) * step.y);
            clip.max.y = clip.max.y.min(origin.y + f32::from(w.end) * step.y);
            painter.with_clip_rect(clip)
        });
        for run in &self.runs {
            let (painter, slot, shift) = match (window, &body) {
                (Some(w), Some(p)) if run.slot == w.extra => (p, w.end, fraction),
                (Some(w), Some(p)) if (w.start..w.end).contains(&run.slot) => {
                    (p, run.slot, fraction)
                }
                (Some(_), _) => (painter, run.slot, 0.),
                _ => (painter, run.slot, fraction),
            };
            let (fg, bg, underline) = run.style;
            let x = origin.x + run.start as f32 * step.x;
            let y = origin.y + (slot as f32 - shift) * step.y;
            let width = (run.end - run.start) as f32 * step.x;
            if bg != base {
                painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(width, step.y)), 0., bg);
            }
            if !run.text.is_empty() {
                painter.text(
                    pos2(x, y + step.y / 2.),
                    Align2::LEFT_CENTER,
                    &self.text[run.text.clone()],
                    font.clone(),
                    fg,
                );
            }
            if underline {
                painter.hline(x..=x + width, y + step.y - 2., Stroke::new(1_f32, fg));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codex_roles_use_palette_only_for_unstyled_rows() {
        let mut p = crate::session::new_parser(7, 60, 0);
        p.process("› Запрос\r\n• Answer\r\n  Worked for 1m 02s\r\n• Ran cargo test\r\n  ⚠ Warning\r\n› \x1b[31mred".as_bytes());
        let mut grid = Grid::default();
        let k = key(1);
        let colors = k.colors;
        grid.update(p.screen_mut(), Key { codex: true, ..k });
        for (text, index) in [
            ("› Запрос", 12),
            ("•", 10),
            ("  Worked for 1m 02s", 11),
            ("• Ran cargo test", 13),
            ("  ⚠ Warning", 3),
            ("red", 1),
        ] {
            assert!(
                grid.runs
                    .iter()
                    .any(|r| grid.text[r.text.clone()].trim() == text.trim()
                        && r.style.0 == colors[index]),
                "{text}"
            );
        }
        for k in [
            key(2),
            Key {
                codex: true,
                syntax: false,
                ..key(3)
            },
        ] {
            grid.update(p.screen_mut(), k);
            assert!(grid
                .runs
                .iter()
                .all(|r| r.style.0 == colors[palette::TEXT] || r.style.0 == colors[1]));
        }
    }
    #[test]
    fn command_roles_respect_quotes_and_pipeline() {
        let mut line = CommandLine::default();
        for (text, role) in [
            ("git", palette::COMMAND),
            (" -n", palette::OPTION),
            (" 'путь | тест'", palette::ARGUMENT),
            (" |", palette::OPERATOR),
            (" find", palette::COMMAND),
            (" /i", palette::OPTION),
        ] {
            for c in text.chars() {
                let actual = line.next(c);
                if c != ' ' {
                    assert_eq!(actual, role, "{c}");
                }
            }
        }
    }

    #[test]
    fn syntax_survives_soft_wrap_only() {
        let mut p = crate::session::new_parser(5, 12, 10);
        let mut grid = Grid::default();
        p.process(b"C:\\>git log --oneline\r\noutput");
        grid.update(p.screen_mut(), key(1));
        assert!(grid
            .runs
            .iter()
            .any(|r| r.slot == 1 && r.style.0 == key(1).colors[palette::OPTION]));
        assert!(grid
            .runs
            .iter()
            .all(|r| r.slot != 2 || r.style.0 == key(1).colors[palette::TEXT]));
    }

    #[test]
    fn styling_keeps_sgr_and_alternate_screen_intact() {
        let mut p = crate::session::new_parser(5, 60, 10);
        let mut grid = Grid::default();
        p.process(b"C:\\>echo \x1b[31mred\x1b[0m\r\nC:\\>dir");
        grid.update(p.screen_mut(), key(1));
        assert_eq!(grid.rules, [1]);
        assert!(grid
            .runs
            .iter()
            .any(|r| &grid.text[r.text.clone()] == "red" && r.style.0 == key(1).colors[1]));
        p.process(b"\x1b[?1049h\r\nC:\\>echo");
        grid.update(p.screen_mut(), key(2));
        assert!(grid.rules.is_empty());
        assert!(grid
            .runs
            .iter()
            .all(|r| r.style.0 == key(2).colors[palette::TEXT]));
    }

    fn key(revision: u64) -> Key {
        Key {
            codex: false,
            window: None,
            revision,
            first: 0,
            extra: false,
            selection: None,
            colors: palette::Palette::default().colors(),
            color_prompt: true,
            syntax: true,
            separators: true,
        }
    }

    #[test]
    fn caches_until_content_selection_or_style_changes() {
        let mut p = crate::session::new_parser(5, 30, 20);
        p.process("one \x1b[31mred\x1b[m中\r\nПривет".as_bytes());
        let mut grid = Grid::default();
        assert!(grid.update(p.screen_mut(), key(1)));
        assert_eq!(grid.text, "onered中Привет");
        assert!(!grid.update(p.screen_mut(), key(1)));
        assert!(grid.update(
            p.screen_mut(),
            Key {
                selection: Some(Selection((0, 0), (0, 1))),
                ..key(1)
            }
        ));
        assert!(grid.update(p.screen_mut(), key(2)));
        let mut k = key(2);
        k.colors[palette::TEXT] = C::RED;
        assert!(grid.update(p.screen_mut(), k));
    }

    #[test]
    #[ignore = "manual CPU measurement for the cell-to-run conversion"]
    fn measure_grid_updates() {
        use std::{hint::black_box, time::Instant};
        let mut p = crate::session::new_parser(60, 180, 5000);
        p.process(
            "hello world  ·  \x1b[32mVelox\x1b[m Привет  "
                .repeat(6000)
                .as_bytes(),
        );
        let mut grid = Grid::default();
        for change in [true, false] {
            let start = Instant::now();
            let runs = if change { 500 } else { 50000 };
            for i in 0..runs {
                black_box(grid.update(p.screen_mut(), black_box(key(if change { i } else { 0 }))));
            }
            println!(
                "grid 180x60, changed={change}: {:?} per update",
                start.elapsed() / runs as u32
            );
        }
    }
}
