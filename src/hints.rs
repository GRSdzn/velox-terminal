use vt100::Screen;

mod catalog;

// Built-in suggestions supplement the active pane's local project.
const COMMANDS: &[(&str, &str, &str)] = &[
    ("*", "git status", "Working tree status"),
    ("*", "git diff", "Show changes"),
    ("*", "git log --oneline", "Compact commit history"),
    ("*", "git branch", "List branches"),
    ("*", "git remote -v", "List remotes"),
    ("*", "git fetch", "Fetch updates"),
    ("*", "git switch ", "Switch branch"),
    ("*", "git checkout ", "Switch branch"),
    ("*", "git add ", "Stage files"),
    ("*", "git show", "Show commit"),
    ("*", "git stash list", "List stashes"),
    ("*", "cargo build", "Build project"),
    ("*", "cargo check", "Check Rust code"),
    ("*", "cargo run", "Run project"),
    ("*", "cargo test", "Run tests"),
    ("*", "cargo clippy", "Lint Rust code"),
    ("*", "cargo fmt", "Format Rust code"),
    ("*", "cargo doc", "Build documentation"),
    ("*", "cargo tree", "Dependency tree"),
    ("*", "cargo add ", "Add dependency"),
    ("*", "rustc --version", "Rust version"),
    ("*", "npm run dev", "Development server"),
    ("*", "npm run build", "Build application"),
    ("*", "npm test", "Run tests"),
    ("*", "node --version", "Node.js version"),
    ("*", "python --version", "Python version"),
    ("*", "python -m pip list", "List Python packages"),
    ("*", "python -m pytest", "Run tests"),
    ("*", "python -m venv .venv", "Create virtual environment"),
    ("*", "go test ./...", "Run Go tests"),
    ("*", "docker ps", "Running containers"),
    ("*", "docker compose up", "Start services"),
    ("*", "docker compose ps", "Running containers"),
    ("*", "docker compose logs", "Service logs"),
    ("*", "docker images", "List images"),
    ("*", "cd ", "Change directory"),
    ("ps", "Get-ChildItem", "List directory"),
    ("ps", "Get-Process", "List processes"),
    ("ps", "Get-Command", "Find commands"),
    ("ps", "Get-Help ", "Show help"),
    ("ps", "Set-Location ", "Change directory"),
    ("ps", "Get-Content ", "Read file"),
    ("ps", "Get-Location", "Working directory"),
    ("ps", "Get-Service", "List services"),
    ("ps", "Get-History", "Shell history"),
    ("ps", "Select-String ", "Search lines"),
    ("ps", "Select-Object ", "Select properties"),
    ("ps", "Where-Object ", "Filter objects"),
    ("ps", "Sort-Object ", "Sort objects"),
    ("ps", "Format-Table", "Display as table"),
    ("cmd", "dir", "List directory"),
    ("cmd", "ipconfig", "Network configuration"),
    ("cmd", "tasklist", "List processes"),
    ("cmd", "type ", "Read file"),
    ("cmd", "where ", "Find commands"),
    ("cmd", "findstr ", "Search lines"),
    ("sh", "ls -la", "List all files"),
    ("sh", "pwd", "Working directory"),
    ("sh", "grep -n ", "Search lines"),
    ("sh", "cat ", "Read file"),
    ("sh", "which ", "Find commands"),
    ("sh", "tail -f ", "Follow file"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Hint {
    pub suffix: String,
    pub description: &'static str,
}

impl Hint {
    // Include the separator so the next key can start another argument.
    // Never cut a quoted path or an escaped space in half.
    pub fn next_word(&self) -> &str {
        let s = &self.suffix;
        if s.contains(['"', '\'', '\x60', '\\', '/']) {
            return s;
        }
        let start = s.len() - s.trim_start().len();
        let end = s[start..].find(' ').map_or(s.len(), |i| start + i + 1);
        &s[..end]
    }
}

pub struct Prompt {
    pub cwd: Option<std::path::PathBuf>,
    pub prefix: String,
    shell: &'static str,
    room: usize,
    start: usize,
}

impl Prompt {
    pub fn fits(&self, hint: &Hint) -> bool {
        unicode_width::UnicodeWidthStr::width(hint.suffix.as_str()) <= self.room
    }

    pub fn command(&self) -> &str {
        &self.prefix[self.start..]
    }

    pub fn powershell(&self) -> bool {
        self.shell == "ps"
    }

    // Only the executable is case-insensitive on Windows. Do not ignore
    // case in options, branch names, scripts or Unix commands.
    pub fn tail<'a>(&self, cmd: &'a str) -> Option<&'a str> {
        let (program, rest) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let input = self.command();
        let (typed, args) = input.split_once(' ').unwrap_or((input, ""));
        let head = program.get(..typed.len())?;
        if head != typed && (self.shell == "sh" || !head.eq_ignore_ascii_case(typed)) {
            return None;
        }
        let suffix = if input.contains(' ') {
            if program.len() != typed.len() {
                return None;
            }
            rest.strip_prefix(args.trim_start())?
        } else {
            &cmd[typed.len()..]
        };
        (!suffix.is_empty()).then_some(suffix)
    }
}

// Work on the command after the last unquoted shell separator. Keep the
// original line intact for command tracking and append-only insertion.
fn command_start(line: &str, shell: &str) -> usize {
    let mut quote = None;
    let mut escaped = false;
    let mut start = 0;
    let escape = match shell {
        "ps" => '\x60',
        "cmd" => '^',
        _ => '\\',
    };
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if c == escape && quote != Some('\'') {
            escaped = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || (c == '\'' && shell != "cmd") {
            quote = Some(c);
        } else if matches!(c, '|' | '&') || (c == ';' && shell != "cmd") {
            start = i + 1;
        }
    }
    line.len() - line[start..].trim_start().len()
}

pub fn directory(screen: &Screen, profile: &str) -> Option<std::path::PathBuf> {
    let (row, _) = screen.cursor_position();
    let line = screen.rows(0, screen.size().1.get()).nth(row as usize)?;
    let line = match profile {
        "CMD" => line.as_str(),
        "PowerShell" | "PowerShell 7" | "PSReadLine" => line.strip_prefix("PS ")?,
        _ => return None,
    };
    let (path, _) = line.split_once('>')?;
    (path.get(1..3) == Some(":\\")
        && path.as_bytes()[0].is_ascii_alphabetic()
        && !path[3..].contains(':')
        && !path.chars().any(char::is_control))
    .then(|| path.into())
}

pub fn prompt(screen: &Screen, profile: &str) -> Option<Prompt> {
    if screen.alternate_screen() || screen.hide_cursor() || screen.scrollback() != 0 {
        return None;
    }
    let (row, col) = screen.cursor_position();
    let cols = screen.size().1.get();
    if col > cols
        || screen.row_wrapped(row)
        || (col..cols).any(|x| {
            screen
                .cell(row, x)
                .is_some_and(|c| !c.contents().trim().is_empty())
        })
    {
        return None;
    }
    let mut first = row;
    while first > 0 && screen.row_wrapped(first - 1) {
        first -= 1;
        if row - first > 8 {
            return None;
        }
    }
    let mut line = String::new();
    for y in first..=row {
        for x in 0..if y == row { col } else { cols } {
            let c = screen.cell(y, x)?;
            if c.has_contents() {
                line.push_str(c.contents())
            } else if !c.is_wide_continuation() {
                line.push(' ')
            }
        }
    }
    let (shell, prefix) = match profile {
        "CMD"
            if line.as_bytes().first()?.is_ascii_alphabetic() && line.get(1..3) == Some(":\\") =>
        {
            ("cmd", line.split_once('>')?.1)
        }
        "PowerShell" | "PowerShell 7" | "PSReadLine" if line.starts_with("PS ") => {
            ("ps", line.split_once('>')?.1)
        }
        "Git Bash" | "WSL" => ("sh", line.split_once("$ ")?.1),
        _ => return None,
    };
    let cwd = if shell == "sh" {
        None
    } else {
        Some(line.trim_start_matches("PS ").split_once('>')?.0.into())
    };
    let prefix = prefix.trim_start();
    Some(Prompt {
        shell,
        cwd,
        prefix: prefix.into(),
        start: command_start(prefix, shell),
        room: usize::from(cols - col),
    })
}

pub fn suggest(p: &Prompt, project: &crate::project::Project, language: usize) -> Option<Hint> {
    p.command().chars().nth(1)?;
    candidates(p, project, language, 1).into_iter().next()
}

pub fn candidates(
    p: &Prompt,
    project: &crate::project::Project,
    language: usize,
    limit: usize,
) -> Vec<Hint> {
    if limit == 0 {
        return vec![];
    }
    let mut list = project.suggestions(p, language, limit);
    if list.len() >= limit {
        return list;
    }
    for &(scope, cmd, en) in COMMANDS {
        if list.len() >= limit {
            break;
        }
        if scope != "*" && scope != p.shell {
            continue;
        }
        if cmd.starts_with("npm run ") && project.has_package(p) {
            continue;
        }
        if let Some(suffix) = p.tail(cmd) {
            if !list.iter().any(|h| h.suffix == suffix) {
                list.push(Hint {
                    suffix: suffix.into(),
                    description: crate::i18n::translate(language, en),
                });
            }
        }
    }
    if list.len() < limit {
        catalog::options(p, language, limit, &mut list);
    }
    list
}

#[test]
fn completions_follow_visible_prompt() {
    let check = |s: &str, p: &str, en| {
        let mut parser = crate::session::new_parser(8, 80, 5);
        parser.process(s.as_bytes());
        suggest(&prompt(parser.screen(), p)?, &Default::default(), en)
    };
    assert_eq!(
        check("PS C:\\Код> get-pr", "PowerShell", 0)
            .unwrap()
            .description,
        "Список процессов"
    );
    assert_eq!(check("C:\\>git st", "CMD", 1).unwrap().suffix, "atus");
    assert_eq!(
        check("user:~$ cargo te", "WSL", 1).unwrap().description,
        "Run tests"
    );
    for s in [
        "Password: gi",
        "C:\\>git status",
        "C:\\>git stx\x08",
        "C:\\>get-pr",
        "\x1b[?1049hC:\\>git st",
    ] {
        assert!(check(s, "CMD", 0).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, profile: &str, width: u16) -> Prompt {
        let mut parser = crate::session::new_parser(12, width, 0);
        parser.process(text.as_bytes());
        prompt(parser.screen(), profile).unwrap()
    }

    #[test]
    fn separators_quotes_and_shell_case() {
        for (text, profile, expected) in [
            ("C:\\>echo ok && GIT   st", "CMD", "atus"),
            ("PS D:\\> Get-Process | sort-ob", "PowerShell", "ject "),
            ("PS D:\\> echo 'x;y'; cargo te", "PowerShell 7", "st"),
            ("user:~$ echo a || git sw", "WSL", "itch "),
            ("user:~$ echo 'ok | git st", "Git Bash", ""),
            ("user:~$ GIT st", "WSL", ""),
            ("PS D:\\> echo \x60| git st", "PowerShell", ""),
            ("C:\\>echo \"x && git st", "CMD", ""),
        ] {
            let p = line(text, profile, 80);
            let hint = suggest(&p, &Default::default(), 1);
            assert_eq!(
                hint.map(|h| h.suffix).unwrap_or_default(),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn flags_obey_context_and_skip_duplicates() {
        for (text, expected) in [
            ("cargo test --rel", "ease"),
            ("git status --sh", "ort"),
            ("git log --oneline --gr", "aph"),
            ("get-childitem -rec", "urse"),
            ("git status --short --sh", ""),
            ("cargo test -- --re", ""),
            ("git status --re", ""),
        ] {
            let p = line(&format!("PS D:\\> {text}"), "PowerShell", 80);
            let hint = suggest(&p, &Default::default(), 1);
            assert_eq!(
                hint.map(|h| h.suffix).unwrap_or_default(),
                expected,
                "{text}"
            );
        }
        let p = line("C:\\>git log ", "CMD", 80);
        let all = candidates(&p, &Default::default(), 1, 100);
        assert_eq!(all.iter().filter(|h| h.suffix == "--oneline").count(), 1);
    }

    #[test]
    fn wrapped_prompt_and_short_last_row_keep_full_completion() {
        let p = line("PS D:\\длинный\\путь> git st", "PowerShell", 14);
        assert_eq!(p.prefix, "git st");
        let hint = suggest(&p, &Default::default(), 1).unwrap();
        assert_eq!(hint.suffix, "atus");
        assert!(!p.fits(&hint));
        assert_eq!(candidates(&p, &Default::default(), 1, 10)[0], hint);
    }

    #[test]
    fn word_completion_preserves_quoted_paths() {
        for (suffix, word) in [
            ("t status", "t "),
            (" log --oneline", " log "),
            ("д проекта\"", "д проекта\""),
            ("д\x60 проекта\\", "д\x60 проекта\\"),
        ] {
            let hint = Hint {
                suffix: suffix.into(),
                description: "",
            };
            assert_eq!(hint.next_word(), word);
        }
    }
}
