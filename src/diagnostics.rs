//! Parse completed command output once, without touching paths from the terminal.
use regex::Regex;
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

static HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:error|warning)(?:\[[^\]]+\])?:\s+.+").unwrap());
static RUST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-->\s+(.+):(\d+):(\d+)$").unwrap());
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^(.+?)(?::(\d+)(?::(\d+))?|\((\d+)(?:,(\d+))?\))\s*:?\s+((?:fatal )?(?:error|warning)\b.*)$").unwrap()
});

#[derive(PartialEq, Eq, Hash, Debug)]
pub struct Problem {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub warning: bool,
}

#[derive(Default)]
pub struct Batch {
    pub items: Vec<Problem>,
    pub partial: bool,
}

#[derive(Default)]
pub struct Report {
    pub batch: Batch,
    pub selected: Option<usize>,
    pub reveal: bool,
    pub delta: Option<(usize, usize)>,
}

impl Report {
    pub fn replace(&mut self, batch: Batch, repeated: bool) {
        let previous = &self.batch;
        let delta = if repeated && !batch.partial && !previous.partial && !previous.items.is_empty()
        {
            let mut counts = std::collections::HashMap::new();
            for item in &previous.items {
                *counts.entry(item).or_insert(0usize) += 1;
            }
            let mut matched = 0;
            for item in &batch.items {
                if let Some(count) = counts.get_mut(item).filter(|n| **n > 0) {
                    *count -= 1;
                    matched += 1;
                }
            }
            Some((previous.items.len() - matched, batch.items.len() - matched))
        } else {
            None
        };
        *self = Self {
            batch,
            delta,
            ..Self::default()
        };
    }

    pub fn step(&mut self, back: bool) -> Option<&Problem> {
        let n = self.batch.items.len();
        if n == 0 {
            return None;
        }
        let index = match self.selected {
            Some(i) if back => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
            None if back => n - 1,
            None => 0,
        };
        self.selected = Some(index);
        self.reveal = true;
        self.batch.items.get(index)
    }
}

pub fn resolve(path: &str, cwd: Option<&Path>) -> Option<PathBuf> {
    let path = PathBuf::from(path.replace('/', "\\"));
    let path = if path.is_absolute() {
        path
    } else {
        if path.has_root() || path.to_str()?.contains(':') {
            return None;
        }
        cwd?.join(path)
    };
    let s = path.to_str()?;
    if s.get(1..3) != Some(":\\")
        || !s.as_bytes()[0].is_ascii_alphabetic()
        || s[3..].contains([':', '|', '*', '?', '<', '>', '"'])
        || s.chars().any(char::is_control)
    {
        return None;
    }
    std::path::absolute(path).ok()
}

fn location<'a>(line: &'a str, header: Option<&'a str>, cwd: Option<&Path>) -> Option<Problem> {
    let (path, row, col, message) = if let Some(header) = header.filter(|_| line.starts_with("-->"))
    {
        let c = RUST.captures(line)?;
        (c.get(1)?, c.get(2)?, c.get(3), header)
    } else {
        let c = INLINE.captures(line)?;
        (
            c.get(1)?,
            c.get(2).or(c.get(4))?,
            c.get(3).or(c.get(5)),
            c.get(6)?.as_str(),
        )
    };
    let message = message.trim();
    let line = row.as_str().parse().ok()?;
    let column = col
        .map(|m| m.as_str().parse())
        .transpose()
        .ok()?
        .unwrap_or(1);
    if line == 0 || column == 0 {
        return None;
    }
    Some(Problem {
        path: resolve(path.as_str(), cwd)?,
        line,
        column,
        warning: message
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("warning")),
        message: message.chars().take(512).collect(),
    })
}

pub fn parse(text: &str, cwd: Option<&Path>, partial: bool) -> Batch {
    let mut batch = Batch {
        partial,
        ..Default::default()
    };
    static SEVERITY: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)error|warning").unwrap());
    if !SEVERITY.is_match(text) {
        return batch;
    }
    let mut header = None;
    for line in text.lines().map(str::trim) {
        if line.len() > 4096 {
            header = None;
            batch.partial = true;
            continue;
        }
        if HEADER.is_match(line) {
            header = Some(line);
        } else if let Some(item) = location(line, header.take(), cwd) {
            if batch.items.len() == 200 {
                batch.partial = true;
                break;
            }
            batch.items.push(item);
        }
    }
    batch
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compiler_locations_and_navigation() {
        let text = "error[E0308]: mismatched types\n   --> src/main.rs:12:8\n   | xx\nD:\\项目\\app.cpp:6:2: warning: unused\napp.ts(8,3): error TS2345: bad\nlib.cs(13): error CS1: bad\n";
        let mut report = Report {
            batch: parse(text, Some(Path::new(r"D:\test")), false),
            ..Default::default()
        };
        assert_eq!(report.batch.items.len(), 4);
        assert!(report.batch.items[1].warning);
        assert_eq!(report.step(true).unwrap().line, 13);
        assert_eq!(
            report.step(false).unwrap().path,
            Path::new(r"D:\test\src\main.rs")
        );
        assert_eq!(report.batch.items[2].column, 3);
    }
    #[test]
    fn changes_only_for_repeated_complete_runs() {
        let cwd = Some(Path::new(r"D:\code"));
        let mut report = Report::default();
        report.replace(parse("a.ts:1: error A\na.ts:2: error B", cwd, false), false);
        assert_eq!(report.delta, None);
        report.replace(parse("a.ts:1: error A\na.ts:3: error C", cwd, false), true);
        assert_eq!(report.delta, Some((1, 1)));
        report.replace(parse("", cwd, true), true);
        assert_eq!(report.delta, None);
    }

    #[test]
    fn invalid_and_truncated() {
        let cwd = Some(Path::new(r"C:\project"));
        assert!(parse(
            "https://x:1: error\n\\\\host\\x:2: error\napp.rs:0: error\nfile:4:2: hello",
            cwd,
            false
        )
        .items
        .is_empty());
        let r = parse(&"app.rs:1: error: x\n".repeat(300), cwd, false);
        assert!(r.partial);
        assert_eq!(r.items.len(), 200);
    }
}
