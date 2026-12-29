//! Syntax parsing is isolated from input and painting. At most one job is
//! running per editor. While it runs, keep colors on unchanged lines.
use super::*;
use egui::text::{LayoutJob, TextFormat};
use std::sync::LazyLock;
use syntect::{
    easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet, util::LinesWithEndings,
};

static SYNTAX: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

#[derive(Default)]
pub(super) struct Cache {
    last: Option<Paint>,
    pending: Option<mpsc::Receiver<Paint>>,
}

struct Paint {
    path: PathBuf,
    text: String,
    light: bool,
    spans: Vec<(usize, C)>,
}

fn parse(path: PathBuf, text: String, light: bool) -> Paint {
    let set = &*SYNTAX;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let alias = match ext.as_str() {
        "ts" | "tsx" | "jsx" | "mjs" | "cjs" => "js",
        "toml" | "ini" | "cfg" | "env" => "yaml",
        "ps1" | "psm1" | "psd1" | "zsh" | "fish" => "sh",
        "rs" => "rust",
        "yml" => "yaml",
        _ => &ext,
    };
    let syntax = set
        .find_syntax_by_extension(&ext)
        .or_else(|| set.find_syntax_by_token(alias))
        .or_else(|| set.find_syntax_by_token(path.file_name()?.to_str()?))
        .or_else(|| set.find_syntax_by_first_line(text.lines().next()?))
        .unwrap_or_else(|| set.find_syntax_plain_text());
    let theme = &THEMES.themes[if light {
        "InspiredGitHub"
    } else {
        "base16-ocean.dark"
    }];
    let mut highlighter = HighlightLines::new(syntax, theme);
    let mut spans: Vec<(usize, C)> = vec![];
    let mut end = 0;
    for line in LinesWithEndings::from(&text) {
        if line.len() > 8192 || spans.len() > 50_000 {
            break;
        }
        let Ok(tokens) = highlighter.highlight_line(line, set) else {
            break;
        };
        for (style, part) in tokens {
            end += part.len();
            let c = style.foreground;
            let ink = C::from_rgb(c.r, c.g, c.b);
            if let Some(last) = spans.last_mut().filter(|s| s.1 == ink) {
                last.0 = end;
            } else {
                spans.push((end, ink));
            }
        }
    }
    Paint {
        path,
        text,
        light,
        spans,
    }
}

impl Cache {
    pub(super) fn prepare(&mut self, ctx: &Context, doc: &Document, t: Theme) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(paint) => self.last = Some(paint),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            self.pending = None;
        }
        let light = crate::ui::ink(t.panel) == C::BLACK;
        if self
            .last
            .as_ref()
            .is_some_and(|p| p.text == doc.text && p.path == doc.path && p.light == light)
        {
            return;
        }
        let text = doc.text.clone();
        let path = doc.path.clone();
        self.pending = Some(worker(ctx, move || parse(path, text, light)));
    }

    pub(super) fn layout(&self, text: &str, path: &Path, font: &FontId, t: Theme) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = f32::INFINITY;
        let mut append = |s: &str, ink: C| {
            if !s.is_empty() {
                job.append(s, 0., TextFormat::simple(font.clone(), ink));
            }
        };
        let Some(p) = self.last.as_ref().filter(|p| p.path == path) else {
            append(text, t.text);
            return job;
        };
        let (prefix, old_end, new_end) = changed_lines(&p.text, text);
        let mut start = 0;
        let mut middle = false;
        let mut palette = std::collections::HashMap::new();
        for &(end, color) in &p.spans {
            let ink = *palette.entry(color).or_insert_with(|| t.readable(color));
            if start < prefix {
                append(&text[start..end.min(prefix)], ink);
            }
            if end > old_end {
                if !middle {
                    append(&text[prefix..new_end], t.text);
                    middle = true;
                }
                append(
                    &text[new_end + (start.max(old_end) - old_end)..new_end + (end - old_end)],
                    ink,
                );
            }
            start = end;
        }
        let rest = if middle {
            new_end + (start - old_end)
        } else {
            prefix.min(start)
        };
        append(&text[rest..], t.text);
        job
    }
}

fn changed_lines(old: &str, new: &str) -> (usize, usize, usize) {
    if old == new {
        return (old.len(), old.len(), new.len());
    }
    let mut prefix = 0;
    for (a, b) in LinesWithEndings::from(old).zip(LinesWithEndings::from(new)) {
        if a != b {
            break;
        }
        prefix += a.len();
    }
    let mut n = 0;
    for (a, b) in old[prefix..]
        .split_inclusive('\n')
        .rev()
        .zip(new[prefix..].split_inclusive('\n').rev())
    {
        if a != b {
            break;
        }
        n += a.len();
    }
    (prefix, old.len() - n, new.len() - n)
}

#[test]
fn colored_layout_keeps_exact_unicode_text_while_typing() {
    let path = PathBuf::from("editor.rs");
    let text = "fn main() {\n    let x = \"Привет\"; // test\n}\n";
    let p = parse(path.clone(), text.into(), false);
    assert!(p.spans.len() >= 5);
    let cache = Cache {
        last: Some(p),
        pending: None,
    };
    for changed in [
        text,
        "fn main() {\n    🎨\n}\n",
        "яя\n}\n",
        "",
        "fn main() {\n",
    ] {
        assert_eq!(
            cache
                .layout(changed, &path, &FontId::monospace(14.), Theme::new(0))
                .text,
            changed
        );
    }
}
