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

pub fn prompt(screen: &Screen, profile: &str) -> Option<Prompt> {
    if screen.alternate_screen() || screen.hide_cursor() || screen.scrollback() != 0 {
        return None;
    }
    let (row, col) = screen.cursor_position();
    let cols = screen.size().1;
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
            line.push_str(&c.contents())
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
    let prefix = p.prefix.as_str();
    let shell = p.shell;
    if prefix.len() >= 2 {
        if let Some(hint) = project.suggest(p, language) {
            return (unicode_width::UnicodeWidthStr::width(hint.suffix.as_str()) <= p.room)
                .then_some(hint);
        }
    }
    if prefix.len() < 2 || !prefix.is_ascii() {
        return None;
    }
    COMMANDS.iter().find_map(|&(scope, cmd, en)| {
        if scope != "*" && scope != shell {
            return None;
        }
        let head = cmd.get(..prefix.len())?;
        if head == prefix || (scope == "ps" && prefix.eq_ignore_ascii_case(head)) {
            let suffix = &cmd[prefix.len()..];
            if !suffix.is_empty() && suffix.len() <= p.room {
                return Some(Hint {
                    suffix: suffix.into(),
                    description: crate::i18n::translate(language, en),
                });
            }
        }
        None
    })
}

#[test]
fn completions_follow_visible_prompt() {
    let check = |s: &str, p: &str, en| {
        let mut parser = vt100::Parser::new(8, 80, 5);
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
