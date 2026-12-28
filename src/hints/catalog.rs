//! Options only after the user has typed a complete command and a space.
use super::{Hint, Prompt};
use crate::i18n::translate;

type Flags = &'static [(&'static str, &'static str)];
const CARGO: Flags = &[
    ("--release", "Optimized build"),
    ("--workspace", "All workspace packages"),
    ("--all-features", "Enable all features"),
    ("--features ", "Select features"),
    ("--no-default-features", "Disable default features"),
    ("--locked", "Keep Cargo.lock unchanged"),
    ("--offline", "Use local cache only"),
    ("--package ", "Select package"),
    ("--target ", "Target platform"),
];

pub(super) fn options(p: &Prompt, language: usize, limit: usize, list: &mut Vec<Hint>) {
    let Some((before, partial)) = p.command().rsplit_once(' ') else {
        return;
    };
    let mut args = before.split_ascii_whitespace();
    let Some(program) = args.next() else { return };
    let program = if p.shell == "sh" {
        program.to_owned()
    } else {
        program.to_ascii_lowercase()
    };
    let subcommand = if matches!(program.as_str(), "git" | "cargo" | "docker") {
        args.next().unwrap_or_default()
    } else {
        ""
    };
    if args.clone().any(|arg| arg == "--" || !arg.starts_with('-')) {
        return;
    }
    let mut add = |options: Flags| {
        for &(option, description) in options {
            if list.len() >= limit {
                break;
            }
            let Some(head) = option.get(..partial.len()) else {
                continue;
            };
            if head != partial
                && !(p.powershell()
                    && program.starts_with("get-")
                    && head.eq_ignore_ascii_case(partial))
            {
                continue;
            }
            let suffix = &option[partial.len()..];
            if suffix.is_empty()
                || args.clone().any(|arg| arg == option.trim_end())
                || list.iter().any(|hint| hint.suffix == suffix)
            {
                continue;
            }
            list.push(Hint {
                suffix: suffix.into(),
                description: translate(language, description),
            });
        }
    };
    match (program.as_str(), subcommand) {
        ("git", "status") => add(&[
            ("--short", "Short status"),
            ("--branch", "Show branch"),
            ("--ignored", "Include ignored files"),
            ("--porcelain", "Machine-readable status"),
        ]),
        ("git", "diff") => add(&[
            ("--staged", "Staged changes"),
            ("--stat", "Change statistics"),
            ("--name-only", "File names only"),
            ("--check", "Check whitespace"),
        ]),
        ("git", "log") => add(&[
            ("--oneline", "Compact commit history"),
            ("--graph", "Commit graph"),
            ("--all", "All refs"),
            ("--decorate", "Show refs"),
            ("--stat", "Change statistics"),
            ("--max-count=", "Limit commits"),
        ]),
        ("git", "branch") => add(&[
            ("--all", "Include remote branches"),
            ("--show-current", "Current branch"),
            ("--list", "List branches"),
        ]),
        ("cargo", "build" | "check" | "test" | "clippy" | "run" | "doc") => {
            if subcommand == "test" {
                add(&[
                    ("--lib", "Library tests"),
                    ("--test ", "Select test target"),
                    ("--no-run", "Compile tests only"),
                ]);
            }
            if subcommand == "doc" {
                add(&[("--open", "Open documentation")]);
            }
            if subcommand != "run" {
                add(CARGO);
            } else {
                add(&[
                    ("--release", "Optimized build"),
                    ("--bin ", "Select binary"),
                    ("--example ", "Select example"),
                    ("--features ", "Select features"),
                    ("--offline", "Use local cache only"),
                ]);
            }
        }
        ("cargo", "fmt") => add(&[
            ("--check", "Check formatting"),
            ("--all", "All workspace packages"),
        ]),
        ("docker", "ps") => add(&[
            ("--all", "Include stopped containers"),
            ("--quiet", "Container IDs only"),
        ]),
        ("get-childitem", _) if p.powershell() => add(&[
            ("-Recurse", "Include subdirectories"),
            ("-File", "Files only"),
            ("-Directory", "Directories only"),
            ("-Force", "Include hidden files"),
            ("-Filter ", "Filter by name"),
            ("-Path ", "Select path"),
        ]),
        _ => {}
    }
}
