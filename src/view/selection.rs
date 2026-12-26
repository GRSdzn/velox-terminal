use super::*;
use regex::Regex;
use std::sync::LazyLock;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Selection(pub Cell, pub Cell);

impl Selection {
    pub(super) fn sorted(self) -> (Cell, Cell) {
        (self.0.min(self.1), self.0.max(self.1))
    }

    pub(super) fn contains(self, p: Cell) -> bool {
        let (lo, hi) = self.sorted();
        lo <= p && p <= hi
    }

    pub(super) fn word(screen: &Screen, (row, mut col): Cell) -> Self {
        if col > 0
            && screen
                .cell(row, col)
                .is_some_and(|c| c.is_wide_continuation())
        {
            col -= 1;
        }
        let class = |x| {
            let Some(ch) = screen
                .cell(row, x)
                .and_then(|c| c.contents().chars().next())
            else {
                return 0;
            };
            if ch.is_whitespace() {
                0
            } else if ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.' | '/' | '\\' | ':' | '~')
            {
                1
            } else {
                2
            }
        };
        let kind = class(col);
        let same = |x| {
            screen
                .cell(row, x)
                .is_some_and(|c| c.is_wide_continuation())
                || class(x) == kind
        };
        let mut start = col;
        let mut end = col;
        while start > 0 && same(start - 1) {
            start -= 1;
        }
        while end + 1 < screen.size().1.get() && same(end + 1) {
            end += 1;
        }
        Self((row, start), (row, end))
    }

    pub(super) fn line(screen: &Screen, row: u16) -> Self {
        let mut head = row;
        let mut tail = row;
        while head > 0 && screen.row_wrapped(head - 1) {
            head -= 1;
        }
        while tail + 1 < screen.size().0.get() && screen.row_wrapped(tail) {
            tail += 1;
        }
        Self((head, 0), (tail, screen.size().1.get() - 1))
    }

    pub(super) fn text(self, screen: &Screen) -> String {
        let ((start, mut left), (end, right)) = self.sorted();
        if left > 0
            && screen
                .cell(start, left)
                .is_some_and(|c| c.is_wide_continuation())
        {
            left -= 1;
        }
        let mut out = String::new();
        for r in start..=end {
            let first = if r == start { left } else { 0 };
            let last = if r == end {
                right
            } else {
                screen.size().1.get() - 1
            };
            for col in first..=last {
                if let Some(cell) = screen.cell(r, col) {
                    if cell.has_contents() {
                        out.push_str(cell.contents());
                    } else if !cell.is_wide_continuation() {
                        out.push(' ');
                    }
                }
            }
            if r == end || !screen.row_wrapped(r) {
                out.truncate(out.trim_end_matches(' ').len());
                if r < end {
                    out.push_str("\r\n");
                }
            }
        }
        out
    }
}

static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\bhttps?://[^\s\x00-\x1f<>"'\\]+"#).unwrap());

pub(super) struct Link {
    text: String,
    span: Selection,
}

impl Link {
    pub(super) fn at(screen: &Screen, point: Cell) -> Option<Self> {
        let line = Selection::line(screen, point.0);
        let text = line.text(screen);
        let cols = usize::from(screen.size().1.get());
        let cell = |i: usize| (line.0 .0 + (i / cols) as u16, (i % cols) as u16);
        let mut offset = 0;
        let mut column = 0;
        for m in URL.find_iter(&text) {
            let mut url = m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']);
            for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
                if url.ends_with(close) && url.matches(close).count() > url.matches(open).count() {
                    url = &url[..url.len() - 1];
                }
            }
            column += text[offset..m.start()].width();
            let start = cell(column);
            let end = cell(column + url.width() - 1);
            let span = Selection(start, end);
            if span.contains(point)
                && url
                    .split_once("://")
                    .is_some_and(|(_, s)| !s.is_empty() && !s.starts_with('/'))
            {
                return Some(Self {
                    text: url.to_owned(),
                    span,
                });
            }
            offset = m.end();
            column += m.as_str().width();
        }
        None
    }

    pub(super) fn show(
        self,
        painter: &egui::Painter,
        response: &egui::Response,
        origin: Pos2,
        step: Vec2,
        cols: u16,
        ink: C,
    ) {
        let ((start, left), (end, right)) = self.span.sorted();
        for row in start..=end {
            let x0 = origin.x
                + if row == start {
                    left as f32 * step.x
                } else {
                    0.
                };
            let x1 = origin.x
                + if row == end {
                    (right + 1) as f32 * step.x
                } else {
                    cols as f32 * step.x
                };
            painter.hline(
                x0..=x1,
                origin.y + (row + 1) as f32 * step.y - 2.,
                Stroke::new(1_f32, ink),
            );
        }
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        response.clone().on_hover_text(&self.text);
        if response.clicked() {
            response.ctx.open_url(egui::OpenUrl::new_tab(self.text));
        } else if response.secondary_clicked() {
            response.ctx.copy_text(self.text);
        }
    }
}

#[test]
fn wrapped_link_and_selection_keep_unicode_and_discard_punctuation() {
    let mut p = crate::session::new_parser(5, 16, 10);
    p.process("中 (https://example.org/путь).\r\nfile://other".as_bytes());
    let screen = p.screen();
    assert_eq!(
        Link::at(screen, (1, 1)).unwrap().text,
        "https://example.org/путь"
    );
    assert!(Link::at(screen, (0, 1)).is_none());
    assert!(Link::at(screen, (2, 4)).is_none());
    assert_eq!(
        Selection::line(screen, 1).text(screen),
        "中 (https://example.org/путь)."
    );
    assert_eq!(Selection::word(screen, (0, 1)).text(screen), "中");
}
