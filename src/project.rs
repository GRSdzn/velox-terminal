use crate::hints::{Hint, Prompt};

use eframe::egui::Context;
use std::{
    fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Snapshot {
    pub branch: Option<String>,
    pub kind: Option<&'static str>,
    branches: Vec<String>,
    commands: Vec<&'static str>,
    entries: Vec<(String, bool)>,
}

#[derive(Default)]
pub struct Project {
    pub data: Snapshot,
    key: Option<(PathBuf, Option<PathBuf>, bool)>,
    pending: Option<mpsc::Receiver<Snapshot>>,
    checked: Option<Instant>,
}

// Never follow a prompt into a network share, device or directory junction.
pub fn local(path: &Path) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let Some(s) = path.to_str() else { return false };
    let b = s.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" || s[3..].contains(':') {
        return false;
    }
    let root = [b[0] as u16, 58, 92, 0];
    // SAFETY: root is a nul-terminated drive root, valid for the duration of the call.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return false;
    }
    path.ancestors()
        .skip_while(|p| p.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|p| p.is_absolute())
        .all(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 == 0))
}

fn small_file(path: &Path) -> Option<String> {
    if !local(path) {
        return None;
    }
    let mut s = String::new();
    fs::File::open(path)
        .ok()?
        .take(1024)
        .read_to_string(&mut s)
        .ok()?;
    Some(s.trim().to_owned())
}

fn git_dir(git: &Path) -> Option<PathBuf> {
    if !local(git) {
        return None;
    }
    let dir = if git.is_file() {
        let link = small_file(git)?;
        git.parent()?
            .join(link.strip_prefix("gitdir: ")?.replace('/', "\\"))
    } else {
        git.to_owned()
    };
    Some(dir)
}

fn branch(dir: &Path) -> Option<String> {
    let head = small_file(&dir.join("HEAD"))?;
    if let Some(name) = head.strip_prefix("ref: refs/heads/") {
        return (!name.is_empty() && !name.chars().any(char::is_control)).then(|| name.to_owned());
    }
    (head.len() >= 7 && head.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| format!("@{}", &head[..7]))
}

fn branch_names(dir: &Path) -> Vec<String> {
    let common = small_file(&dir.join("commondir"))
        .map_or_else(|| dir.to_owned(), |link| dir.join(link.replace('/', "\\")));
    let heads = common.join("refs/heads");
    let mut names = Vec::new();
    let mut todo = vec![heads.clone()];
    let mut limit = 512usize;
    while let Some(path) = todo.pop() {
        if limit == 0 || !local(&path) {
            continue;
        }
        let Ok(entries) = fs::read_dir(path) else {
            continue;
        };
        for item in entries.take(limit).flatten() {
            limit -= 1;
            let Ok(ty) = item.file_type() else { continue };
            if ty.is_dir() {
                todo.push(item.path())
            } else if ty.is_file() {
                if let Ok(name) = item.path().strip_prefix(&heads) {
                    names.push(name.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    let packed = common.join("packed-refs");
    if local(&packed) {
        if let Ok(file) = fs::File::open(packed) {
            let mut s = String::new();
            if file.take(256 * 1024).read_to_string(&mut s).is_ok() {
                for line in s.split_inclusive('\n').filter(|l| l.ends_with('\n')) {
                    if let Some((_, name)) = line.trim().split_once(" refs/heads/") {
                        names.push(name.to_owned())
                    }
                }
            }
        }
    }
    names.retain(|name| {
        !name.starts_with('-')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "._-/".contains(c))
    });
    names.sort();
    names.dedup();
    names
}

fn scan(cwd: &Path, directory: Option<&Path>, branches: bool) -> Snapshot {
    let mut data = Snapshot::default();
    if !local(cwd) {
        return data;
    }
    for root in cwd.ancestors() {
        if data.kind.is_none() {
            for (file, kind, cmd) in [
                ("Cargo.toml", "Rust", "cargo run"),
                ("package.json", "Node.js", "npm run"),
                ("pyproject.toml", "Python", "python -m pytest"),
                ("requirements.txt", "Python", "python -m pip list"),
                ("go.mod", "Go", "go run ."),
                ("pubspec.yaml", "Flutter", "flutter run"),
                ("CMakeLists.txt", "CMake", "cmake --build build"),
                ("pom.xml", "Maven", "mvn test"),
                ("compose.yaml", "Docker", "docker compose up"),
                ("docker-compose.yml", "Docker", "docker compose up"),
            ] {
                if fs::symlink_metadata(root.join(file)).is_ok_and(|m| m.is_file()) {
                    data.kind.get_or_insert(kind);
                    data.commands.push(cmd);
                }
            }
        }
        let git = root.join(".git");
        if fs::symlink_metadata(&git).is_ok() {
            if let Some(dir) = git_dir(&git) {
                data.branch = branch(&dir);
                if branches {
                    data.branches = branch_names(&dir);
                    data.branches
                        .retain(|name| Some(name) != data.branch.as_ref());
                }
            }
            break;
        }
    }
    if let Some(directory) = directory.filter(|d| local(d)) {
        if let Ok(files) = fs::read_dir(directory) {
            for item in files.take(1500).flatten() {
                if let (Ok(name), Ok(ty)) = (item.file_name().into_string(), item.file_type()) {
                    if ty.is_file() || ty.is_dir() {
                        data.entries.push((name, ty.is_dir()))
                    }
                }
            }
            data.entries
                .sort_by_cached_key(|(name, dir)| (!dir, name.to_lowercase()));
        }
    }
    data
}

struct Argument<'a> {
    dir: PathBuf,
    stem: &'a str,
    quoted: bool,
    folders: bool,
}
fn argument(p: &Prompt) -> Option<Argument<'_>> {
    let (cmd, arg) = p.prefix.split_once(' ')?;
    let cmd = cmd.to_ascii_lowercase();
    let folders = matches!(cmd.as_str(), "cd" | "chdir" | "set-location" | "pushd");
    if !folders
        && !matches!(
            cmd.as_str(),
            "dir"
                | "ls"
                | "cat"
                | "type"
                | "get-content"
                | "get-childitem"
                | "code"
                | "notepad"
                | "python"
                | "node"
                | "more"
                | "explorer"
                | "vim"
                | "nvim"
                | "start-process"
        )
    {
        return None;
    }
    let arg = arg.trim_start();
    let quoted = arg.starts_with('"');
    let path = arg.strip_prefix('"').unwrap_or(arg);
    if path.contains('"') || (!quoted && path.contains(' ')) {
        return None;
    }
    let (parent, stem) = path
        .rsplit_once(['\\', '/'])
        .map_or(("", path), |(d, s)| (&path[..d.len() + 1], s));
    if stem.is_empty() && parent.is_empty() {
        return None;
    }
    let mut dir = p.cwd.clone()?;
    let mut parts = Path::new(parent).components();
    if Path::new(parent).is_absolute() {
        if let Some(std::path::Component::Prefix(prefix)) = parts.next() {
            if let std::path::Prefix::Disk(drive) = prefix.kind() {
                dir = PathBuf::from(format!("{}:\\", drive as char));
                parts.next();
            } else {
                return None;
            }
        }
    }
    for part in parts {
        use std::path::Component::*;
        match part {
            ParentDir => {
                dir.pop();
            }
            Normal(n) => dir.push(n),
            CurDir => {}
            _ => return None,
        }
    }
    Some(Argument {
        dir,
        stem,
        quoted,
        folders,
    })
}

impl Project {
    pub fn refresh(&mut self, p: &Prompt, ctx: &Context) {
        let Some(cwd) = p.cwd.as_ref() else { return };
        let key = (
            cwd.clone(),
            argument(p).map(|a| a.dir),
            p.prefix.starts_with("git switch ") || p.prefix.starts_with("git checkout "),
        );
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(snapshot) => {
                    self.data = snapshot;
                    self.pending = None;
                    self.checked = Some(Instant::now());
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(_) => {}
            }
        }
        if self.key.as_ref() != Some(&key) {
            if self.key.as_ref().is_none_or(|k| k.0 != *cwd) {
                self.data = Snapshot::default();
            } else {
                self.data.entries.clear();
                self.data.branches.clear();
            }
            if self.pending.is_some() {
                return;
            }
            ctx.request_repaint();
            self.key = Some(key.clone());
            self.checked = None;
        }
        if self.pending.is_some() {
            return;
        }
        if self
            .checked
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
        {
            if self.data.branch.is_some() {
                ctx.request_repaint_after(Duration::from_secs(3));
            }
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ui = ctx.clone();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            if tx.send(scan(&key.0, key.1.as_deref(), key.2)).is_ok() {
                ui.request_repaint()
            }
        });
    }

    pub fn suggestions(&self, p: &Prompt, language: usize, limit: usize) -> Vec<Hint> {
        let mut hints = Vec::new();
        let Some((cwd, dir, _)) = self.key.as_ref() else {
            return hints;
        };
        if p.cwd.as_ref() != Some(cwd) {
            return hints;
        }
        if let Some(start) = p
            .prefix
            .strip_prefix("git switch ")
            .or_else(|| p.prefix.strip_prefix("git checkout "))
        {
            return self
                .data
                .branches
                .iter()
                .filter_map(|name| name.strip_prefix(start))
                .filter(|s| !s.is_empty())
                .take(limit)
                .map(|suffix| Hint {
                    suffix: suffix.to_owned(),
                    description: crate::i18n::translate(language, "Local Git branch"),
                })
                .collect();
        }
        if let Some(arg) = argument(p) {
            if dir.as_ref() != Some(&arg.dir) {
                return hints;
            }
            let stem = arg.stem.to_lowercase();
            for (name, folder) in &self.data.entries {
                if arg.folders && !folder || !name.to_lowercase().starts_with(&stem) {
                    continue;
                }
                if !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || "._-".contains(c) || arg.quoted && c == ' ')
                {
                    continue;
                }
                let mut suffix: String = name.chars().skip(arg.stem.chars().count()).collect();
                if *folder && !(arg.quoted && arg.folders) {
                    suffix.push('\\')
                } else if arg.quoted {
                    suffix.push('"')
                }
                if suffix.is_empty() {
                    continue;
                }
                hints.push(Hint {
                    suffix,
                    description: crate::i18n::translate(
                        language,
                        if *folder { "Directory" } else { "File" },
                    ),
                });
                if hints.len() >= limit {
                    return hints;
                }
            }
        }
        for cmd in &self.data.commands {
            if let Some(tail) = cmd.strip_prefix(&p.prefix).filter(|tail| !tail.is_empty()) {
                hints.push(Hint {
                    suffix: tail.into(),
                    description: crate::i18n::translate(language, "Project command"),
                });
                if hints.len() >= limit {
                    break;
                }
            }
        }
        hints
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pane_tracks_cwd_paths_and_branches() {
        let root = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("hint-test-{}", std::process::id()));
        // Cargo can put its build output outside the checkout.
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        fs::create_dir(&root).unwrap();
        let sub = root.join("Код проекта");
        let git = root.join(".git");
        let heads = git.join("refs/heads");
        fs::create_dir(&sub).unwrap();
        fs::create_dir_all(&heads).unwrap();
        for (file, contents) in [
            (root.join("Cargo.toml"), ""),
            (sub.join("пример.rs"), ""),
            (git.join("HEAD"), "ref: refs/heads/main\n"),
            (heads.join("main"), ""),
            (heads.join("feature-a"), ""),
            (git.join("packed-refs"), "01234 refs/heads/packed\n"),
        ] {
            fs::write(file, contents).unwrap()
        }
        let mut state = Project::default();
        let ctx = Context::default();
        let mut check = |cwd: &Path, line: &str, tail: &str| {
            let mut parser = crate::session::new_parser(4, 240, 0);
            parser.process(format!("PS {}> {}", cwd.display(), line).as_bytes());
            let prompt = crate::hints::prompt(parser.screen(), "PowerShell").unwrap();
            for _ in 0..200 {
                state.refresh(&prompt, &ctx);
                if state.pending.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10))
            }
            assert_eq!(state.data.kind, Some("Rust"));
            assert_eq!(state.data.branch.as_deref(), Some("main"));
            assert_eq!(state.suggestions(&prompt, 1, 1)[0].suffix, tail);
        };
        check(&root, "cd \"Ко", "д проекта\"");
        check(&root, "cat \"Код проекта\\при", "мер.rs\"");
        check(&sub, "cat при", "мер.rs");
        check(&sub, "ca", "rgo run");
        check(&sub, "git switch fe", "ature-a");
        check(&sub, "git checkout pa", "cked");
        check(&sub, "type ..\\Car", "go.toml");
        assert_eq!(state.data.branches, Vec::<String>::new());
        fs::write(git.join("HEAD"), "0123456789abcdef").unwrap();
        assert_eq!(branch(&git).as_deref(), Some("@0123456"));
        for path in [
            heads.join("main"),
            heads.join("feature-a"),
            git.join("packed-refs"),
            git.join("HEAD"),
            sub.join("пример.rs"),
            root.join("Cargo.toml"),
        ] {
            fs::remove_file(path).unwrap()
        }
        for path in [heads, git.join("refs"), git, sub, root] {
            fs::remove_dir(path).unwrap()
        }
    }

    #[test]
    fn skip_network_or_relative_roots() {
        assert!(!local(Path::new(r"\\server\share")));
        assert!(!local(Path::new(r"..\target")));
    }
}
