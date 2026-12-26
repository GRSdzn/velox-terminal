use vt100::Screen;

// Built-in suggestions supplement the active pane's local project.
const COMMANDS: &[(&str, &str, &str)] = &[
    ("*", "git status", "Working tree status"),
    ("*", "git diff", "Show changes"),
    ("*", "git log --oneline", "Compact commit history"),
    ("*", "git branch", "List branches"),
    ("*", "git remote -v", "List remotes"),
    ("*", "git fetch", "Fetch updates"),
    ("*", "git switch ", "Switch branch"),
    ("*", "cargo build", "Build project"),
    ("*", "cargo check", "Check Rust code"),
    ("*", "cargo run", "Run project"),
    ("*", "cargo test", "Run tests"),
    ("*", "cargo clippy", "Lint Rust code"),
    ("*", "cargo fmt", "Format Rust code"),
    ("*", "rustc --version", "Rust version"),
    ("*", "npm run dev", "Development server"),
    ("*", "npm run build", "Build application"),
    ("*", "npm test", "Run tests"),
    ("*", "node --version", "Node.js version"),
    ("*", "python --version", "Python version"),
    ("*", "python -m pip list", "List Python packages"),
    ("*", "go test ./...", "Run Go tests"),
    ("*", "docker ps", "Running containers"),
    ("*", "docker compose up", "Start services"),
    ("*", "cd ", "Change directory"),
    ("ps", "Get-ChildItem", "List directory"),
    ("ps", "Get-Process", "List processes"),
    ("ps", "Get-Command", "Find commands"),
    ("ps", "Get-Help ", "Show help"),
    ("ps", "Set-Location ", "Change directory"),
    ("cmd", "dir", "List directory"),
    ("cmd", "ipconfig", "Network configuration"),
    ("cmd", "tasklist", "List processes"),
    ("sh", "ls -la", "List all files"),
    ("sh", "pwd", "Working directory"),
    ("sh", "grep -n ", "Search lines"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Hint {
    pub suffix: String,
    pub description: &'static str,
}

pub struct Prompt {
    pub cwd: Option<std::path::PathBuf>,
    pub prefix: String,
    shell: &'static str,
    room: usize,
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
    if col < 2
        || col >= cols
        || (col..cols).any(|x| {
            screen
                .cell(row, x)
                .is_some_and(|c| !c.contents().trim().is_empty())
        })
    {
        return None;
    }
    let mut line = String::new();
    for x in 0..col {
        let c = screen.cell(row, x)?;
        if c.has_contents() {
            line.push_str(c.contents())
        } else if !c.is_wide_continuation() {
            line.push(' ')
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
        "Git Bash" | "WSL" => ("sh", line.rsplit_once("$ ")?.1),
        _ => return None,
    };
    let cwd = if shell == "sh" {
        None
    } else {
        Some(line.trim_start_matches("PS ").split_once('>')?.0.into())
    };
    Some(Prompt {
        shell,
        cwd,
        prefix: prefix.trim_start().into(),
        room: usize::from(cols - col),
    })
}

pub fn suggest(p: &Prompt, project: &crate::project::Project, language: usize) -> Option<Hint> {
    if p.prefix.len() < 2 {
        return None;
    }
    candidates(p, project, language, 1).into_iter().next()
}

pub fn candidates(
    p: &Prompt,
    project: &crate::project::Project,
    language: usize,
    limit: usize,
) -> Vec<Hint> {
    let fits = |s: &str| unicode_width::UnicodeWidthStr::width(s) <= p.room;
    let prefix = p.prefix.as_str();
    let mut list = project.suggestions(p, language, limit);
    list.retain(|h| fits(&h.suffix));
    for &(scope, cmd, en) in COMMANDS {
        if list.len() >= limit {
            break;
        }
        if scope != "*" && scope != p.shell {
            continue;
        }
        let Some(head) = cmd.get(..prefix.len()) else {
            continue;
        };
        if head == prefix || scope == "ps" && prefix.eq_ignore_ascii_case(head) {
            let suffix = &cmd[prefix.len()..];
            if !suffix.is_empty() && fits(suffix) && !list.iter().any(|h| h.suffix == suffix) {
                list.push(Hint {
                    suffix: suffix.into(),
                    description: crate::i18n::translate(language, en),
                });
            }
        }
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
