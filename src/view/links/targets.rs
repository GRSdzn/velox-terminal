use super::*;
use std::path::Path;

// Physical keys, ordered by proximity to the home row.
const KEYS: &[u8] = b"ASDFGHJKLQWERTYUIOPZXCVBNM";
const LIMIT: usize = KEYS.len() * KEYS.len();
static EXTRA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)(?:^|[\s(\[{=])((?:[\w.-]+[/\\])*[\w-][\w.-]*\.[a-z][\w-]{0,12}(?::\d+(?::\d+)?)?|\b[0-9a-f]{7,40}\b)"
).unwrap()
});

pub(crate) enum Target {
    File(LocalLink),
    Url(String),
    Commit(String),
    Copy(String),
    Paste(String),
}

pub(crate) struct Targets {
    links: Vec<Link>,
    prefix: Option<usize>,
    revision: u64,
    scroll: usize,
}

impl Targets {
    pub fn new(pane: &Pane) -> Option<Self> {
        let session = &pane.session;
        let parser = session.parser.lock().unwrap();
        let screen = pane.transcript.screen(parser.screen());
        let cwd = crate::hints::directory(screen, session.profile.name);
        let mut links = collect(screen, cwd.as_deref().or(session.directory.as_deref()));
        links.retain(|link| link.span.0 .0 < session.size.0);
        (!links.is_empty()).then(|| Self {
            links,
            prefix: None,
            revision: session.revision(),
            scroll: screen.scrollback(),
        })
    }

    pub fn valid(&self, session: &Session) -> bool {
        self.revision == session.revision()
            && self.scroll == session.parser.lock().unwrap().screen().scrollback()
    }

    pub fn choose(&mut self, key: &str, mods: egui::Modifiers) -> Option<Target> {
        if key.len() != 1 {
            return None;
        }
        let letter = KEYS
            .iter()
            .position(|&k| k == key.as_bytes()[0].to_ascii_uppercase())?;
        let i = if self.links.len() > KEYS.len() {
            if let Some(prefix) = self.prefix {
                prefix * KEYS.len() + letter
            } else {
                if letter * KEYS.len() < self.links.len() {
                    self.prefix = Some(letter);
                }
                return None;
            }
        } else {
            letter
        };
        if i >= self.links.len() {
            self.prefix = None;
            return None;
        }
        let link = self.links.swap_remove(i);
        Some(if mods.ctrl {
            Target::Copy(link.text)
        } else if mods.shift {
            Target::Paste(link.text)
        } else if let Some(file) = link.local {
            Target::File(file)
        } else if link.text.bytes().all(|c| c.is_ascii_hexdigit()) {
            Target::Commit(link.text)
        } else {
            Target::Url(link.text)
        })
    }

    pub fn paint(&self, p: &egui::Painter, origin: Pos2, step: Vec2, t: Theme) {
        let n = KEYS.len();
        for (i, link) in self.links.iter().enumerate() {
            if self.prefix.is_some_and(|prefix| prefix != i / n) {
                continue;
            }
            let mut label = String::new();
            if self.links.len() > n && self.prefix.is_none() {
                label.push(KEYS[i / n] as char);
            }
            label.push(KEYS[i % n] as char);
            let (row, col) = link.span.0;
            let at = origin + vec2(f32::from(col) * step.x, f32::from(row) * step.y);
            let width = label.len() as f32 * 8. + 7.;
            let rect = Rect::from_min_size(
                pos2((at.x - width).max(origin.x), at.y),
                vec2(width, step.y),
            );
            p.rect_filled(rect, 4., t.accent_text);
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(13.),
                t.base,
            );
        }
    }
}

fn collect(screen: &Screen, cwd: Option<&Path>) -> Vec<Link> {
    let (rows, cols) = screen.size();
    let mut row = 0;
    let mut links = Vec::new();
    while row < rows.get() && links.len() < LIMIT {
        let line = Selection::line(screen, row);
        let text = line.text(screen);
        let first = row;
        row = line.1 .0 + 1;
        if text.len() > 16384 {
            continue;
        }
        let start = links.len();
        let width = usize::from(cols.get());
        Link::scan(&text, first, width, None, &mut links);
        let absolute_end = links.len();
        for captures in EXTRA.captures_iter(&text) {
            if links.len() >= LIMIT {
                break;
            }
            let m = captures.get(1).unwrap();
            let cell = |offset: usize| (first + (offset / width) as u16, (offset % width) as u16);
            let lo = text[..m.start()].width();
            let raw = m.as_str();
            let span = Selection(cell(lo), cell(lo + raw.width() - 1));
            if links[start..absolute_end]
                .iter()
                .any(|link| link.span.contains(span.0))
            {
                continue;
            }
            let local = if raw.contains('.') {
                let Some(path) = cwd.and_then(|cwd| cwd.to_str()) else {
                    continue;
                };
                let Some(mut file) = LocalLink::parse(&format!(r"{path}\{raw}")) else {
                    continue;
                };
                let Some(path) = file
                    .path
                    .to_str()
                    .and_then(|s| crate::diagnostics::resolve(s, None))
                else {
                    continue;
                };
                file.path = path;
                Some(file)
            } else {
                None
            };
            links.push(Link {
                text: raw.to_owned(),
                span,
                local,
            });
        }
        links[start..].sort_by_key(|link| link.span.0);
    }
    links.truncate(LIMIT);
    links
}

#[test]
fn targets_follow_screen_order_and_wrapping() {
    let mut p = crate::session::new_parser(10, 25, 0);
    p.process(
        "文 src/main.rs:22:3 https://example.org/a.rs\r\nD:\\apps\\abc.txt  a84bc21".as_bytes(),
    );
    let links = collect(p.screen(), Some(Path::new(r"D:\code")));
    assert_eq!(links.len(), 4);
    let file = links[0].local.as_ref().unwrap();
    assert_eq!(file.path, Path::new(r"D:\code\src\main.rs"));
    assert_eq!(file.position, Some((22, 3)));
    assert_eq!(links[1].text, "https://example.org/a.rs");
    assert_eq!(links[3].text, "a84bc21");
}
