use super::*;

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

#[test]
fn wrapped_link_and_selection_keep_unicode_and_discard_punctuation() {
    let mut p = crate::session::new_parser(5, 16, 10);
    p.process("中 (https://example.org/путь).\r\nfile://other".as_bytes());
    let screen = p.screen();
    assert_eq!(
        Link::at(screen, (1, 1)).unwrap().text,
        "https://example.org/путь"
    );
    // Both cells of the wide caption are clickable, the gap is not.
    assert_eq!(
        Link::at(screen, (0, 1)).unwrap().text,
        "https://example.org/путь"
    );
    assert!(Link::at(screen, (0, 2)).is_none());
    assert!(Link::at(screen, (2, 4)).is_none());
    assert_eq!(
        Selection::line(screen, 1).text(screen),
        "中 (https://example.org/путь)."
    );
    assert_eq!(Selection::word(screen, (0, 1)).text(screen), "中");
}
