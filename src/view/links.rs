//! Resolve visible terminal text only while Ctrl is held. Defer filesystem
//! access until the click, outside the terminal parser lock.
use super::*;
use crate::i18n::tr;
use regex::Regex;
use std::{ops::Range, path::PathBuf, sync::LazyLock};
use unicode_width::UnicodeWidthStr;
use url::Url;

static START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:https?://|www\.|localhost:\d+|127\.0\.0\.1:\d+|file:///|[a-z]:[/\\])")
        .unwrap()
});
static POSITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?::([0-9]+)(?::([0-9]+))?|#L([0-9]+)(?:C([0-9]+)|-L?[0-9]+)?)$").unwrap()
});

#[derive(Debug)]
pub struct LocalLink {
    pub path: PathBuf,
    pub position: Option<(usize, usize)>,
    pub reveal: bool,
}

impl LocalLink {
    fn parse(value: &str) -> Option<Self> {
        let mut path = value;
        let mut position = None;
        if let Some(c) = POSITION.captures(value) {
            let number = |a, b| {
                c.get(a)
                    .or_else(|| c.get(b))
                    .and_then(|m| m.as_str().parse::<usize>().ok())
            };
            position = Some((number(1, 3)?, number(2, 4).unwrap_or(1)));
            path = &value[..c.get(0)?.start()];
        }
        let path = if path
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("file:///"))
        {
            Url::parse(path).ok()?.to_file_path().ok()?
        } else {
            PathBuf::from(path.replace('/', "\\"))
        };
        let s = path.to_str()?;
        if !s.as_bytes().first()?.is_ascii_alphabetic()
            || s.get(1..3) != Some(":\\")
            || s[3..].contains([':', '|', '*', '?', '<', '>', '\u{22}'])
            || s.chars().any(char::is_control)
        {
            return None;
        }
        Some(Self {
            path,
            position,
            reveal: false,
        })
    }
}

pub(super) struct Link {
    pub(super) text: String,
    span: Selection,
    local: Option<LocalLink>,
}

#[derive(Clone)]
struct CopyMark {
    tooltip: Vec<egui::Shape>,
    target: egui::Id,
    center: Pos2,
    start: f64,
    anchor: Rect,
}

fn copy_address(_response: &egui::Response, text: &str) -> bool {
    #[cfg(not(test))]
    {
        clipboard_win::set_clipboard_string(text).is_ok()
    }
    #[cfg(test)]
    {
        // Keep headless UI tests away from the user's clipboard.
        _response.ctx.copy_text(text.to_owned());
        true
    }
}

pub(super) fn paint_copy_mark(response: &egui::Response, theme: Theme) {
    let ctx = &response.ctx;
    let id = response.id.with("link-copy");
    let Some(mark) = ctx.data(|d| d.get_temp::<CopyMark>(id)) else {
        return;
    };
    let age = (ctx.input(|i| i.time) - mark.start) as f32;
    if age >= 1. {
        ctx.data_mut(|d| d.remove::<CopyMark>(id));
        ctx.request_repaint();
        return;
    }
    let t = if theme.motion {
        (age / 0.12).min((1. - age) / 0.2).clamp(0., 1.)
    } else {
        1.
    };
    let alpha = t * t * (3. - 2. * t);
    if theme.motion && (age < 0.12 || age >= 0.8) {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(
            (if theme.motion { 0.8 } else { 1. }) - age,
        ));
    }
    let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id));
    p.extend(mark.tooltip);
    p.set_opacity(alpha);
    let c = mark.center;
    let ink = theme.readable(C::from_rgb(90, 211, 152));
    p.add(egui::Shape::line(
        vec![c + vec2(-5., 0.), c + vec2(-1.5, 3.5), c + vec2(5., -4.)],
        Stroke::new(1.8_f32, ink),
    ));
}

fn end_of_link(rest: &str, before: &str, local: bool) -> usize {
    let opener = before.chars().next_back();
    if let Some(mark @ ('\u{22}' | '\'' | '\u{60}' | '<')) = opener {
        let close = if mark == '<' { '>' } else { mark };
        if let Some(end) = rest.find(close) {
            return end;
        }
    }
    let mut depth = 0;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ')' if opener == Some('(') => return i,
            _ if c.is_control() || matches!(c, '<' | '>' | '\u{22}' | '\u{60}' | '|') => return i,
            _ if c.is_whitespace() && !(local && opener == Some('(')) => return i,
            _ => {}
        }
    }
    rest.len()
}

fn trim_end(mut s: &str) -> &str {
    loop {
        let previous = s;
        s = s.trim_end_matches([
            '.', ',', ';', ':', '!', '?', '\'', '»', '…', '，', '。', ' ',
        ]);
        for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
            if s.ends_with(close) && s.matches(close).count() > s.matches(open).count() {
                s = &s[..s.len() - 1];
            }
        }
        if s == previous {
            return s;
        }
    }
}

// Codex prints both Markdown links and "Label (target) · Label (target)".
fn caption(before: &str) -> Option<Range<usize>> {
    let prefix = before.strip_suffix('(')?;
    let name = if let Some(label) = prefix.strip_suffix(']') {
        label.rsplit_once('[')?.1
    } else {
        if !prefix.ends_with(char::is_whitespace) {
            return None;
        }
        let label = prefix
            .trim_end()
            .rsplit(['·', '•', '|', '›', ':', ';', '—'])
            .next()?
            .trim();
        if label.contains(['(', ')', '/', '\\']) || label.len() > 256 {
            return None;
        }
        label
    };
    if name.is_empty() || START.is_match(name) {
        return None;
    }
    let start = prefix.rfind(name)?;
    Some(start..start + name.len())
}

impl Link {
    pub(super) fn at(screen: &Screen, point: Cell) -> Option<Self> {
        let line = Selection::line(screen, point.0);
        let text = line.text(screen);
        let cols = usize::from(screen.size().1.get());
        let first = line.0 .0;
        Self::scan(&text, first, cols, Some(point), &mut Vec::new())
    }

    fn scan(
        text: &str,
        first: u16,
        cols: usize,
        point: Option<Cell>,
        links: &mut Vec<Link>,
    ) -> Option<Self> {
        let cell = |n: usize| (first + (n / cols) as u16, (n % cols) as u16);
        let hit = |range: Range<usize>| {
            let lo = text[..range.start].width();
            let hi = text[..range.end].width();
            if hi <= lo {
                return None;
            }
            let span = Selection(cell(lo), cell(hi - 1));
            point.is_none_or(|p| span.contains(p)).then_some(span)
        };
        let mut offset = 0;
        while let Some(m) = START.find_at(text, offset) {
            let before = &text[..m.start()];
            let rest = &text[m.start()..];
            let prefix = m.as_str().to_ascii_lowercase();
            let local = prefix == "file:///" || prefix.as_bytes()[1] == b':';
            let end = end_of_link(rest, before, local);
            offset = m.start() + end.max(m.len());
            let raw = trim_end(&rest[..end]);
            if raw.len() < m.len() {
                continue;
            }
            let span = hit(m.start()..m.start() + raw.len()).or_else(|| {
                if rest[end..].starts_with(')') {
                    caption(before).and_then(hit)
                } else {
                    None
                }
            });
            let Some(span) = span else { continue };
            if local {
                let Some(target) = LocalLink::parse(raw) else {
                    continue;
                };
                let link = Self {
                    text: raw.to_owned(),
                    span,
                    local: Some(target),
                };
                if point.is_some() {
                    return Some(link);
                }
                links.push(link);
                continue;
            }
            let address = if prefix == "www." {
                format!("https://{raw}")
            } else if prefix.starts_with("localhost:") || prefix.starts_with("127.") {
                format!("http://{raw}")
            } else {
                raw.to_owned()
            };
            if address.split_once("://")?.1.starts_with('/')
                || !Url::parse(&address).is_ok_and(|url| url.has_host())
            {
                continue;
            }
            let link = Self {
                text: address,
                span,
                local: None,
            };
            if point.is_some() {
                return Some(link);
            }
            links.push(link);
        }
        None
    }

    // Measure before painting so switching links never uses the previous
    // address's size. The tooltip layer leaves terminal clicks untouched.
    fn tooltip(&self, response: &egui::Response, anchor: Rect, pointer_x: f32) {
        let ctx = &response.ctx;
        let id = response.id.with("link-copy");
        let copied = response.secondary_clicked() && copy_address(response, &self.text);
        if let Some(mark) = ctx.data(|d| d.get_temp::<CopyMark>(id)) {
            if mark.anchor == anchor
                && mark.target == egui::Id::new(&self.text)
                && ctx.input(|i| i.time) - mark.start < 1.
                && !response.secondary_clicked()
            {
                return;
            }
            ctx.data_mut(|d| d.remove::<CopyMark>(id));
        }
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            response.id.with("link"),
        ));
        let style = ctx.style();
        let frame = egui::Frame::popup(&style)
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(10, 7));
        let margin = frame.total_margin();
        let bounds = ctx.screen_rect().shrink(6.) - margin;
        let top_limit = anchor.top() - 6. - margin.bottom;
        let bottom_start = anchor.bottom() + 6. + margin.top;
        let above = top_limit - bounds.top();
        let below = bounds.bottom() - bottom_start;
        let height = above.max(below);
        let width = bounds.width().min(440.);
        let font = egui::TextStyle::Monospace.resolve(&style);
        let line = painter.fonts(|f| f.row_height(&font));
        const CHECK_SPACE: f32 = 20.;
        if width < line + CHECK_SPACE || height < line {
            return;
        }
        let ink = style.visuals.text_color();
        let mut job = egui::text::LayoutJob::simple(self.text.clone(), font, ink, width);
        job.wrap.max_rows = (height / line) as usize;
        let address = painter.layout_job(job);
        let hint = if self.local.is_some() {
            tr("Ctrl+click to open · Ctrl+Shift+click to show in Explorer")
        } else {
            tr("Open in browser")
        };
        let help = painter.layout(
            format!("{hint}\n{}", tr("Ctrl+right-click to copy")),
            egui::TextStyle::Body.resolve(&style),
            style.visuals.weak_text_color(),
            width,
        );
        let mut size = address.size();
        let help_y = size.y + 4.;
        let show_help = help_y + help.size().y <= height;
        if show_help {
            size.x = size.x.max(help.size().x);
            size.y = help_y + help.size().y;
        }
        // Stay centered over the segment until a very long link would
        // put the pointer outside the tooltip's horizontal extent.
        let reach = (size.x * 0.5 - 24.).max(0.);
        let center = anchor
            .center()
            .x
            .clamp(pointer_x - reach, pointer_x + reach);
        let x = (center - size.x * 0.5)
            .clamp(bounds.left(), (bounds.right() - size.x).max(bounds.left()));
        let y = if size.y <= above {
            top_limit - size.y
        } else {
            bottom_start
        };
        let pos = pos2(x, y);
        let mut tooltip = vec![
            frame.paint(Rect::from_min_size(pos, size)),
            egui::Shape::galley(pos, address, ink),
        ];
        if !show_help {
            painter.extend(tooltip);
            return;
        }
        if copied {
            let label = painter.layout(
                tr("Copied").to_owned(),
                egui::TextStyle::Body.resolve(&style),
                ink,
                size.x - CHECK_SPACE,
            );
            let y = help_y + (size.y - help_y - label.size().y) * 0.5;
            let at = pos + vec2(0., y);
            let last = label.rows.last().unwrap().rect;
            let center = at + vec2(last.right() + 12., last.center().y);
            tooltip.push(egui::Shape::galley(at, label, ink));
            let start = ctx.input(|i| i.time);
            ctx.data_mut(|d| {
                d.insert_temp(
                    id,
                    CopyMark {
                        tooltip,
                        target: egui::Id::new(&self.text),
                        center,
                        start,
                        anchor,
                    },
                )
            });
            return;
        }
        tooltip.push(egui::Shape::galley(pos + vec2(0., help_y), help, ink));
        painter.extend(tooltip);
    }

    pub(super) fn show(
        self,
        painter: &egui::Painter,
        response: &egui::Response,
        origin: Pos2,
        step: Vec2,
        cols: u16,
        ink: C,
    ) -> Option<LocalLink> {
        let pointer = response.hover_pos()?;
        let hovered_row = ((pointer.y - origin.y) / step.y) as u16;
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
            let top = origin.y + f32::from(row) * step.y;
            painter.hline(x0..=x1, top + step.y - 2., Stroke::new(1_f32, ink));
            if row == hovered_row {
                let anchor = Rect::from_min_max(pos2(x0, top), pos2(x1, top + step.y));
                self.tooltip(response, anchor, pointer.x);
            }
        }
        response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        if response.clicked() {
            if let Some(mut file) = self.local {
                file.reveal = response.ctx.input(|i| i.modifiers.shift);
                return Some(file);
            }
            response.ctx.open_url(egui::OpenUrl::new_tab(self.text));
        }
        None
    }
}

mod targets;
pub(crate) use targets::{Target, Targets};

#[cfg(test)]
mod tests {
    use super::*;
    fn at(source: &str, needle: &str, width: u16) -> Option<Link> {
        let mut p = crate::session::new_parser(16, width, 0);
        p.process(source.as_bytes());
        let index = source[..source.find(needle).unwrap()].width() as u16;
        Link::at(p.screen(), (index / width, index % width))
    }

    #[test]
    fn separate_captions_and_wrapped_paths() {
        let text="  Примеры нового интерфейса (D:/projects/demo/README.ru.md) · Подробный отчёт (D:/projects/demo/docs/QA.ru.md)";
        for cols in [32, 65, 180] {
            for word in ["Примеры", "интерфейса", "D:/", "README"] {
                let link = at(text, word, cols).unwrap();
                assert_eq!(
                    link.local.unwrap().path,
                    PathBuf::from(r"D:\projects\demo\README.ru.md")
                );
            }
            for word in ["отчёт", "QA.ru", "docs/"] {
                let link = at(text, word, cols).unwrap();
                assert_eq!(
                    link.local.unwrap().path,
                    PathBuf::from(r"D:\projects\demo\docs\QA.ru.md")
                );
            }
            assert!(at(text, " ·", cols).is_none());
        }
    }

    #[test]
    fn path_variants_and_locations() {
        for (text, where_to) in [
            (r"[Отчёт](D:\Мой проект (2)\src.rs:42:7)", Some((42, 7))),
            (r"'D:\Мой проект (2)\src.rs#L42'", Some((42, 1))),
            ("file:///D:/Мой%20проект%20(2)/src.rs", None),
        ] {
            let target = at(text, "src", 90).unwrap().local.unwrap();
            assert_eq!(target.path, PathBuf::from(r"D:\Мой проект (2)\src.rs"));
            assert_eq!(target.position, where_to);
        }
        assert!(at("javascript:alert(1)", "alert", 80).is_none());
        assert!(at(r"\\server\share\readme.md", "share", 80).is_none());
        assert!(at("file://remote/data", "remote", 80).is_none());
        assert!(at("https:///bad", "bad", 80).is_none());
    }

    #[test]
    fn web_targets_keep_query_fragment_and_balanced_parentheses() {
        let line = "[Справка](https://example.net/wiki/Rust_(lang)?q=1&b=2#intro).";
        for needle in ["Справка", "Rust", "intro"] {
            let link = at(line, needle, 23).unwrap();
            assert_eq!(
                link.text,
                "https://example.net/wiki/Rust_(lang)?q=1&b=2#intro"
            );
            assert!(link.local.is_none());
        }
        assert_eq!(
            at("localhost:3000/page", "page", 40).unwrap().text,
            "http://localhost:3000/page"
        );
        assert_eq!(
            at("www.example.com.", "example", 40).unwrap().text,
            "https://www.example.com"
        );
        assert!(at(line, ").", 23).is_none());
    }
}
