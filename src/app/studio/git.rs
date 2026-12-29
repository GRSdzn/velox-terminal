use super::*;
use anyhow::{bail, ensure, Context as _, Result};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};

const LIMIT: u64 = 1024 * 1024;

struct Repo {
    exe: PathBuf,
    root: PathBuf,
}

impl Repo {
    fn find(cwd: &Path) -> Result<Self> {
        ensure!(local(cwd), tr("Local directory unavailable"));
        let root = cwd
            .ancestors()
            .find(|p| p.join(".git").exists())
            .context(tr("No Git repository in this folder"))?;
        let git_dir = crate::project::git_dir(&root.join(".git"))
            .filter(|p| local(p))
            .context(tr("Local directory unavailable"))?;
        ensure!(git_dir.is_dir(), tr("No Git repository in this folder"));
        // Do not let Windows resolve git.exe relative to the shell's working directory.
        let path = env::var_os("PATH").unwrap_or_default();
        let exe = env::split_paths(&path)
            .filter(|p| p.is_absolute())
            .map(|p| p.join("git.exe"))
            .find(|p| p.is_file())
            .context(tr("Install Git for Windows and add it to PATH"))?;
        Ok(Self {
            exe,
            root: root.to_owned(),
        })
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let mut cmd = Command::new(&self.exe);
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
            .current_dir(&self.root)
            .args([
                "--no-pager",
                "--no-optional-locks",
                "--literal-pathspecs",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "color.ui=false",
                "-c",
                "log.showSignature=false",
            ])
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for key in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_EXTERNAL_DIFF",
        ] {
            cmd.env_remove(key);
        }
        let mut child = cmd.spawn()?;
        let stderr = child.stderr.take().unwrap();
        let errors = std::thread::spawn(move || {
            let mut first = Vec::new();
            let mut stream = stderr;
            let _ = stream.by_ref().take(4096).read_to_end(&mut first);
            let _ = std::io::copy(&mut stream, &mut std::io::sink());
            first
        });
        let mut out = Vec::new();
        let read = child
            .stdout
            .take()
            .unwrap()
            .take(LIMIT + 1)
            .read_to_end(&mut out);
        let status = child.wait()?;
        let err = errors.join().unwrap_or_default();
        read?;
        ensure!(out.len() <= LIMIT as usize, tr("Git output exceeds 1 MiB"));
        if !status.success() {
            bail!("Git ({status}) · {}", String::from_utf8_lossy(&err).trim());
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn load(&self) -> Result<Snapshot> {
        let raw = self.run(&[
            "status",
            "-b",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ])?;
        let mut lines = raw.split_terminator('\0');
        let head = lines
            .next()
            .unwrap_or_default()
            .trim_start_matches("## ")
            .to_owned();
        let changes = lines.map(str::to_owned).collect();
        let branches = self
            .run(&[
                "for-each-ref",
                "--sort=-committerdate",
                "--format=%(HEAD)%(refname)",
                "refs/heads/",
                "refs/remotes/",
            ])?
            .lines()
            .map(str::to_owned)
            .collect();
        let log = self.run(&[
            "log",
            "--all",
            "--topo-order",
            "--max-count=250",
            "--decorate=short",
            "--no-notes",
            "-z",
            "--format=%H%x1f%P%x1f%an%x1f%cs%x1f%D%x1f%s",
            "--",
        ])?;
        Ok(Snapshot {
            root: self.root.clone(),
            head,
            changes,
            branches,
            commits: graph::parse(&log),
        })
    }

    fn switch(&self, name: &str, create: bool) -> Result<()> {
        ensure!(
            !name.is_empty() && !name.starts_with('-') && !name.contains(['\u{fffd}', '\0']),
            tr("Invalid branch name")
        );
        self.run(&["check-ref-format", &format!("refs/heads/{name}")])?;
        if create {
            self.run(&["switch", "-c", name])?;
        } else {
            self.run(&["switch", "--no-guess", "--", name])?;
        }
        Ok(())
    }

    fn diff(&self, kind: &Diff) -> Result<String> {
        let mut args = match kind {
            Diff::Commit(hash) => vec!["show", "--format=medium", "--stat", "--patch", hash],
            Diff::Staged => vec!["diff", "--cached"],
            Diff::Working => vec!["diff"],
        };
        args.extend(["--no-ext-diff", "--no-textconv", "--no-color", "--"]);
        self.run(&args)
    }
}

struct Snapshot {
    root: PathBuf,
    head: String,
    branches: Vec<String>,
    changes: Vec<String>,
    commits: Vec<graph::Commit>,
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Page {
    #[default]
    Graph,
    Branches,
    Changes,
}
enum Diff {
    Commit(String),
    Working,
    Staged,
}
enum Task {
    Load,
    Switch(String, bool),
    Show(Diff),
}
enum Output {
    Loaded(Snapshot),
    Details(Diff, String),
}

#[derive(Default)]
pub(super) struct History {
    pub opened_file: bool,
    cwd: Option<PathBuf>,
    page: Page,
    snapshot: Option<Snapshot>,
    pending: Option<mpsc::Receiver<Result<Output>>>,
    details: Option<(Diff, String)>,
    reload: bool,
    error: Option<String>,
    new_branch: String,
    confirm: Option<(String, bool)>,
}

impl History {
    pub fn commit(&mut self, ctx: &Context, cwd: &Path, hash: &str) -> bool {
        if self.cwd.as_deref() != Some(cwd)
            || self.snapshot.is_none()
            || self.pending.is_some()
            || !(7..=40).contains(&hash.len())
            || !hash.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return false;
        }
        self.start(ctx, cwd, Task::Show(Diff::Commit(hash.to_owned())));
        true
    }

    pub fn refresh(&mut self) {
        self.reload = true;
    }

    fn start(&mut self, ctx: &Context, cwd: &Path, task: Task) {
        self.confirm = None;
        self.details = None;
        self.error = None;
        self.cwd = Some(cwd.to_owned());
        if !matches!(task, Task::Show(_)) {
            self.snapshot = None;
        }
        let path = cwd.to_owned();
        self.pending = Some(worker(ctx, move || {
            let repo = Repo::find(&path)?;
            match task {
                Task::Show(diff) => {
                    let text = repo.diff(&diff)?;
                    return Ok(Output::Details(diff, text));
                }
                Task::Switch(name, create) => repo.switch(&name, create)?,
                Task::Load => {}
            }
            repo.load().map(Output::Loaded)
        }));
    }

    pub fn show(&mut self, ui: &mut Ui, cwd: Option<&Path>, t: Theme, editor: &mut files::Browser) {
        self.opened_file = false;
        let Some(cwd) = cwd else {
            ui.label(tr("Local directory unavailable"));
            return;
        };
        path_label(ui, cwd, t);
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(Output::Loaded(data))) => self.snapshot = Some(data),
                Ok(Ok(Output::Details(diff, text))) => self.details = Some((diff, text)),
                Ok(Err(e)) => self.error = Some(e.to_string()),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some(tr("Git command failed").to_owned())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.spinner();
                    return;
                }
            }
            self.pending = None;
        }
        // Never start Git automatically for a new path read from terminal output.
        if self.cwd.as_deref() != Some(cwd) {
            self.confirm = None;
            self.new_branch.clear();
            if !self.reload && ui.button(tr("Load repository")).clicked() {
                self.refresh();
            }
        }
        if self.reload {
            self.reload = false;
            self.start(ui.ctx(), cwd, Task::Load);
            ui.spinner();
            return;
        }
        if self.cwd.as_deref() != Some(cwd) {
            return;
        }
        if let Some(err) = &self.error {
            ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                ui.colored_label(t.readable(C::LIGHT_RED), err);
            });
        }
        let Some(data) = &self.snapshot else {
            return;
        };
        if let Some((kind, text)) = &self.details {
            if details(ui, t, kind, text) {
                self.details = None;
            }
            return;
        }
        let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover());
        icon(
            ui.painter(),
            Icon::Branch,
            r.left_center() + vec2(11., 0.),
            t.accent_text,
        );
        short_label(
            ui,
            r.with_min_x(r.left() + 26.),
            &data.head,
            14.,
            t.accent_text,
        );
        hit.on_hover_text(&data.head);
        ui.horizontal_wrapped(|ui| {
            for (page, name) in [
                (Page::Graph, tr("Graph")),
                (Page::Branches, tr("Branches")),
                (Page::Changes, tr("Changes")),
            ] {
                let name = if page == Page::Changes {
                    format!("{name} {}", data.changes.len())
                } else {
                    name.to_owned()
                };
                if ui.selectable_label(self.page == page, name).clicked() {
                    self.page = page;
                    self.confirm = None;
                }
            }
        });
        ui.separator();
        let task = match self.page {
            Page::Graph => {
                graph::show(ui, &data.commits, t).map(|hash| Task::Show(Diff::Commit(hash)))
            }
            Page::Changes => {
                let (task, selected) = changes(ui, t, &data.changes);
                if let Some(path) = selected {
                    if let Err(e) = editor.open(ui.ctx(), data.root.join(path)) {
                        self.error = Some(e.to_string());
                    } else {
                        self.opened_file = true;
                    }
                }
                task
            }
            Page::Branches => branches(
                ui,
                t,
                &data.branches,
                &mut self.new_branch,
                &mut self.confirm,
                editor.dirty(),
            ),
        };
        if let Some(task) = task {
            self.start(ui.ctx(), cwd, task);
        }
    }
}

fn branches(
    ui: &mut Ui,
    t: Theme,
    names: &[String],
    new: &mut String,
    confirm: &mut Option<(String, bool)>,
    dirty: bool,
) -> Option<Task> {
    if let Some((name, create)) = confirm.clone() {
        ui.label(tr(if create {
            "Create and switch to branch?"
        } else {
            "Switch to branch?"
        }));
        ui.colored_label(t.accent_text, &name);
        if dirty {
            ui.label(tr("Save or discard your edits first"));
        }
        let mut task = None;
        ui.horizontal(|ui| {
            if ui.button(tr("Cancel")).clicked() {
                *confirm = None;
            }
            if ui
                .add_enabled(!dirty, egui::Button::new(tr("Switch")))
                .clicked()
            {
                task = Some(Task::Switch(name, create));
                new.clear();
            }
        });
        return task;
    }
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(new)
                .id(branch_id(ui.ctx()))
                .hint_text(tr("New branch"))
                .desired_width(ui.available_width() - 42.),
        );
        if ui
            .add_enabled(!new.is_empty(), egui::Button::new(" + "))
            .on_hover_text(tr("New branch"))
            .clicked()
        {
            *confirm = Some((new.clone(), true));
        }
    });
    ScrollArea::vertical()
        .id_salt("refs")
        .auto_shrink(false)
        .show_rows(ui, 27., names.len(), |ui, range| {
            for i in range {
                let raw = &names[i];
                let current = raw.starts_with('*');
                let full = raw.trim_start_matches([' ', '*']);
                let local = full.starts_with("refs/heads/");
                let name = full
                    .strip_prefix("refs/heads/")
                    .or_else(|| full.strip_prefix("refs/remotes/"))
                    .unwrap_or(full);
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::click());
                ui.painter().rect_filled(
                    r,
                    6.,
                    t.active
                        .gamma_multiply(if current { 0.8 } else { t.hover(&hit) }),
                );
                let ink = if current {
                    t.accent_text
                } else if local {
                    t.text
                } else {
                    t.muted
                };
                icon(
                    ui.painter(),
                    if current { Icon::Check } else { Icon::Branch },
                    r.left_center() + vec2(14., 0.),
                    ink,
                );
                short_label(ui, r.with_min_x(r.left() + 32.), name, 13.5, ink);
                let switch = local && !current;
                let tip = tr(if switch { "Switch" } else { "Copy" });
                if hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{tip} · {full}"))
                    .clicked()
                {
                    if switch {
                        *confirm = Some((name.to_owned(), false));
                    } else {
                        ui.ctx().copy_text(name.to_owned());
                    }
                }
            }
        });
    None
}

fn changes<'a>(ui: &mut Ui, t: Theme, lines: &'a [String]) -> (Option<Task>, Option<&'a str>) {
    if lines.is_empty() {
        ui.weak(tr("Working tree clean"));
        return (None, None);
    }
    let mut task = None;
    let mut selected = None;
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Working tree")).clicked() {
            task = Some(Task::Show(Diff::Working));
        }
        if ui.button(tr("Staged changes")).clicked() {
            task = Some(Task::Show(Diff::Staged));
        }
    });
    ScrollArea::both()
        .id_salt("status")
        .show_rows(ui, 21., lines.len(), |ui, range| {
            for i in range {
                let line = &lines[i];
                let color = if line.starts_with('?') {
                    t.muted
                } else if line.starts_with(' ') {
                    t.text
                } else {
                    t.accent_text
                };
                let label = egui::Label::new(RichText::new(line).monospace().color(color));
                if let Some(path) = line.get(3..).filter(|path| {
                    !path.contains('\u{fffd}')
                        && Path::new(path)
                            .components()
                            .all(|c| matches!(c, std::path::Component::Normal(_)))
                }) {
                    if ui
                        .add(label.sense(Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tr("Files and editor"))
                        .clicked()
                    {
                        selected = Some(path);
                    }
                } else {
                    ui.add(label);
                }
            }
        });
    (task, selected)
}

fn details(ui: &mut Ui, t: Theme, kind: &Diff, text: &str) -> bool {
    let mut back = false;
    ui.horizontal_wrapped(|ui| {
        back = ui
            .button(format!(
                "‹  {}",
                tr(if matches!(kind, Diff::Commit(_)) {
                    "Graph"
                } else {
                    "Changes"
                })
            ))
            .clicked();
        match kind {
            Diff::Commit(hash) => {
                if ui
                    .button(&hash[..7])
                    .on_hover_text(tr("Copy hash"))
                    .clicked()
                {
                    ui.ctx().copy_text(hash.clone());
                }
            }
            Diff::Staged => {
                ui.weak(tr("Staged changes"));
            }
            Diff::Working => {
                ui.weak(tr("Working tree"));
            }
        }
        if ui.button(tr("Copy")).clicked() {
            ui.ctx().copy_text(text.to_owned());
        }
    });
    if text.is_empty() {
        ui.weak(tr("No diff to show"));
    }
    let lines: Vec<_> = text.lines().collect();
    ui.spacing_mut().item_spacing.y = 0.;
    let height = ui.text_style_height(&egui::TextStyle::Monospace).ceil() + 4.;
    ScrollArea::both()
        .id_salt(("diff", text.as_ptr() as usize))
        .auto_shrink(false)
        .show_rows(ui, height, lines.len(), |ui, range| {
            for i in range {
                let line = lines[i];
                let ink = match line.as_bytes().first() {
                    Some(b'+') => t.readable(C::from_rgb(89, 209, 152)),
                    Some(b'-') => t.readable(C::from_rgb(255, 131, 133)),
                    Some(b'@') => t.accent_text,
                    _ => t.text,
                };
                ui.add_sized(
                    [ui.available_width(), height],
                    egui::Label::new(RichText::new(line).monospace().color(ink))
                        .extend()
                        .halign(egui::Align::LEFT),
                );
            }
        });
    back
}

#[test]
fn repository_from_subfolder_supports_switch_history_and_both_diffs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let sub = root.join("Код проекта");
    fs::create_dir(&sub)?;
    assert!(Command::new("git.exe")
        .args(["init", "-q", "-b", "main"])
        .arg(root)
        .status()?
        .success());
    let repo = Repo::find(&sub)?;
    assert_eq!(repo.root, root);
    assert!(repo.load()?.commits.is_empty());
    let file = sub.join("пример.txt");
    fs::write(&file, "first\n")?;
    repo.run(&["add", "."])?;
    repo.run(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgSign=false",
        "commit",
        "-m",
        "первый",
    ])?;
    repo.switch("feature/test", true)?;
    assert!(repo.load()?.head.starts_with("feature/test"));
    repo.switch("main", false)?;
    assert!(repo.switch("--discard-changes", false).is_err());
    fs::write(&file, "second\n")?;
    repo.run(&["add", "."])?;
    fs::write(&file, "third\n")?;
    let data = repo.load()?;
    assert_eq!(data.head, "main");
    assert_eq!(data.commits.len(), 1);
    assert_eq!(data.changes, ["MM Код проекта/пример.txt"]);
    assert!(data.branches.contains(&"*refs/heads/main".to_owned()));
    assert!(repo
        .diff(&Diff::Commit(data.commits[0].hash.clone()))?
        .contains("+first"));
    assert!(repo.diff(&Diff::Staged)?.contains("+second"));
    assert!(repo.diff(&Diff::Working)?.contains("+third"));
    Ok(())
}
