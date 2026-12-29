use super::*;
use crate::ui::mix;

struct Entry {
    path: PathBuf,
    depth: usize,
    expanded: bool,
    name: String,
    folder: bool,
}

fn list(path: &Path, depth: usize) -> Result<Vec<Entry>> {
    use std::os::windows::fs::MetadataExt;
    ensure!(local(path), tr("Local directory unavailable"));
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)?.take(MAX_ENTRIES) {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(meta) = entry.metadata() else { continue };
        if name.eq_ignore_ascii_case(".git") || meta.file_attributes() & 0x400 != 0 {
            continue;
        }
        entries.push(Entry {
            path: entry.path(),
            depth,
            expanded: false,
            name,
            folder: meta.is_dir(),
        });
    }
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok(entries)
}

// Search is explicit and bounded. Never follow directory junctions into another tree.
fn project_files(root: &Path) -> Result<Vec<Entry>> {
    let mut queue = std::collections::VecDeque::from([root.to_owned()]);
    let mut out = vec![];
    let mut scanned = 0;
    while let Some(dir) = queue.pop_front() {
        let rows = match list(&dir, 0) {
            Ok(rows) => rows,
            Err(e) if dir == root => return Err(e),
            Err(_) => continue,
        };
        for mut entry in rows {
            scanned += 1;
            if entry.folder {
                if !matches!(
                    entry.name.as_str(),
                    "target" | "node_modules" | ".tools" | ".venv" | "__pycache__" | ".next"
                ) {
                    queue.push_back(entry.path);
                }
            } else {
                entry.name = entry
                    .path
                    .strip_prefix(root)?
                    .to_string_lossy()
                    .into_owned();
                out.push(entry);
            }
            if out.len() >= MAX_ENTRIES || scanned >= 20_000 {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

#[derive(Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Tree,
    Project,
    Create,
}

#[derive(Default)]
pub(super) struct Tree {
    cwd: Option<PathBuf>,
    root: PathBuf,
    rows: Vec<Entry>,
    mode: Mode,
    create_in: Option<PathBuf>,
    query: String,
    selected: usize,
    reveal: bool,
    reload: bool,
    submit_pending: bool,
    pending: Option<mpsc::Receiver<Result<Vec<Entry>>>>,
    expanding: Option<PathBuf>,
    error: Option<String>,
}

fn matches(query: &str, name: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let lower = name.to_lowercase();
    let mut chars = lower.chars();
    query.chars().all(|c| chars.any(|x| x == c))
}

fn create(parent: &Path, name: &str) -> Result<PathBuf> {
    ensure!(
        local(parent) && parent.is_dir(),
        tr("Local directory unavailable")
    );
    let name = name.trim();
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s))
    });
    ensure!(!reserved, tr("Invalid file name"));
    ensure!(
        !name.is_empty()
            && !name.ends_with('.')
            && !name.contains(['\\', '/', ':', '<', '>', '\u{22}', '|', '?', '*'])
            && !name.chars().any(char::is_control),
        tr("Invalid file name")
    );
    let path = parent.join(name);
    fs::File::create_new(&path)?;
    Ok(path)
}

impl Tree {
    pub fn refresh(&mut self) {
        self.reload = true;
    }

    fn go(&mut self, root: PathBuf) {
        self.root = root;
        self.query.clear();
        self.mode = Mode::Tree;
        self.selected = 0;
        self.reveal = true;
        self.refresh();
    }

    pub fn search(&mut self, ctx: &Context, project: bool) {
        self.query.clear();
        if project || self.mode == Mode::Project {
            self.refresh();
        }
        self.mode = if project { Mode::Project } else { Mode::Tree };
        let id = filter_id(ctx);
        ctx.memory_mut(|m| m.request_focus(id));
    }

    pub fn new_file(&mut self, ctx: &Context) {
        let query = self.query.to_lowercase();
        self.create_in = self
            .rows
            .iter()
            .filter(|row| matches(&query, &row.name))
            .nth(self.selected)
            .and_then(|row| {
                if row.folder {
                    Some(row.path.clone())
                } else {
                    row.path.parent().map(Path::to_owned)
                }
            });
        self.search(ctx, false);
        self.mode = Mode::Create;
    }

    pub fn cancel(&mut self, ctx: &Context) -> bool {
        if self.mode == Mode::Tree
            && self.query.is_empty()
            && ctx.memory(|m| m.focused()) != Some(filter_id(ctx))
        {
            return false;
        }
        if self.mode == Mode::Project {
            self.refresh();
        }
        self.mode = Mode::Tree;
        self.query.clear();
        self.error = None;
        true
    }

    fn poll(&mut self, ctx: &Context) {
        if self.reload {
            self.reload = false;
            self.submit_pending = false;
            self.error = None;
            self.rows.clear();
            self.selected = 0;
            self.expanding = None;
            let root = self.root.clone();
            let project = self.mode == Mode::Project;
            self.pending = Some(worker(ctx, move || {
                if project {
                    project_files(&root)
                } else {
                    list(&root, 0)
                }
            }));
        }
        let Some(rx) = &self.pending else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(anyhow::anyhow!(tr("Local directory unavailable"))),
        };
        self.pending = None;
        match result {
            Err(e) => self.error = Some(e.to_string()),
            Ok(rows) => {
                if let Some(path) = self.expanding.take() {
                    if let Some(i) = self.rows.iter().position(|e| e.path == path) {
                        self.rows[i].expanded = true;
                        self.rows.splice(i + 1..i + 1, rows);
                    }
                } else {
                    self.rows = rows;
                }
            }
        }
    }

    fn toggle(&mut self, ctx: &Context, i: usize) {
        let dir = &self.rows[i];
        let depth = dir.depth;
        if dir.expanded {
            let count = self.rows[i + 1..]
                .iter()
                .take_while(|r| r.depth > depth)
                .count();
            self.rows.drain(i + 1..i + 1 + count);
            self.rows[i].expanded = false;
        } else if self.pending.is_none() {
            let path = dir.path.clone();
            self.expanding = Some(path.clone());
            self.pending = Some(worker(ctx, move || list(&path, depth + 1)));
        }
        self.error = None;
    }

    fn header(&mut self, ui: &mut Ui, cwd: &Path, t: Theme) {
        let location = if self.mode == Mode::Create {
            self.create_in.as_ref().unwrap_or(&self.root)
        } else {
            &self.root
        };
        path_label(ui, location, t);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.root.parent().is_some(), egui::Button::new(" ↑ "))
                .on_hover_text(tr("Parent folder"))
                .clicked()
            {
                if let Some(dir) = self.root.parent() {
                    self.go(dir.to_owned());
                }
            }
            if ui
                .button(" ~/ ")
                .on_hover_text(tr("Working directory"))
                .clicked()
            {
                self.go(cwd.to_owned());
            }
            if ui.button(" + ").on_hover_text("Ctrl+N").clicked() {
                self.new_file(ui.ctx());
            }
            let hint = match self.mode {
                Mode::Create => tr("New file name"),
                Mode::Project => tr("Find project files"),
                Mode::Tree => tr("Filter by name"),
            };
            let hit = ui.add(
                TextEdit::singleline(&mut self.query)
                    .id(filter_id(ui.ctx()))
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
            if hit.changed() && self.mode != Mode::Create {
                self.selected = 0;
                self.submit_pending = false;
                self.reveal = true;
            }
        });
    }

    pub fn show(&mut self, ui: &mut Ui, cwd: &Path, t: Theme) -> Option<PathBuf> {
        let ctx = ui.ctx().clone();
        let id = tree_id(&ctx);
        let filter = filter_id(&ctx);
        if self.cwd.as_deref() != Some(cwd) {
            self.cwd = Some(cwd.to_owned());
            if self.mode == Mode::Project && ctx.memory(|m| m.focused()) == Some(filter) {
                self.root = cwd.to_owned();
                self.refresh();
            } else {
                self.go(cwd.to_owned());
            }
        }
        self.poll(&ctx);
        let focus = ui.memory(|m| m.focused());
        let keys = focus == Some(id) || focus == Some(filter);
        let tree = focus == Some(id);
        let enabled = ui.is_enabled();
        let key = |key| {
            keys && enabled
                && ctx.input(|i| !i.modifiers.ctrl && !i.modifiers.alt && i.key_pressed(key))
        };
        let enter = key(Key::Enter);
        let down = key(Key::ArrowDown) || tree && key(Key::J);
        let up = key(Key::ArrowUp) || tree && key(Key::K);
        if tree && key(Key::Slash) {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e,Event::Text(s) if s=="/")));
            self.search(&ctx, false);
        }
        if tree && key(Key::Backspace) {
            if let Some(parent) = self.root.parent() {
                self.go(parent.to_owned());
            }
        }
        if tree && key(Key::R) {
            self.refresh();
        }
        self.header(ui, cwd, t);
        if let Some(e) = &self.error {
            ui.colored_label(t.readable(C::LIGHT_RED), e);
        }
        if self.rows.len() >= MAX_ENTRIES {
            ui.weak(tr("Showing the first 5000 entries"));
        }
        if self.mode == Mode::Create && enter {
            let parent = self.create_in.as_ref().unwrap_or(&self.root);
            match create(parent, &self.query) {
                Ok(path) => {
                    self.mode = Mode::Tree;
                    self.query.clear();
                    self.refresh();
                    return Some(path);
                }
                Err(e) => {
                    self.error = Some(e.to_string());
                    ctx.memory_mut(|m| m.request_focus(filter));
                }
            }
        }
        let query = if self.mode == Mode::Create {
            String::new()
        } else {
            self.query.to_lowercase()
        };
        let visible: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| matches(&query, &r.name))
            .map(|(i, _)| i)
            .collect();
        let last = visible.len().saturating_sub(1);
        let before = self.selected;
        if down {
            self.selected += 1;
        }
        if up {
            self.selected = self.selected.saturating_sub(1);
        }
        if tree && key(Key::Home) {
            self.selected = 0;
        }
        if tree && key(Key::End) {
            self.selected = last;
        }
        let height = (ui.available_height() - 25.).max(40.);
        let page = (height / 28.).floor() as usize;
        if key(Key::PageDown) {
            self.selected += page;
        }
        if key(Key::PageUp) {
            self.selected = self.selected.saturating_sub(page);
        }
        self.selected = self.selected.min(last);
        let mut toggle = None;
        let mut choose = enter && self.mode != Mode::Create;
        if self.mode == Mode::Project && self.pending.is_some() {
            self.submit_pending |= choose;
        } else if std::mem::take(&mut self.submit_pending) && keys && self.mode == Mode::Project {
            choose = true;
        }
        if let Some(&i) = visible.get(self.selected) {
            let row = &self.rows[i];
            if tree && (key(Key::ArrowRight) || key(Key::L)) {
                if row.expanded {
                    if self.rows.get(i + 1).is_some_and(|e| e.depth > row.depth) {
                        self.selected = (self.selected + 1).min(last);
                    }
                } else {
                    choose = true;
                }
            }
            if tree && (key(Key::ArrowLeft) || key(Key::H)) {
                if row.expanded {
                    toggle = Some(i);
                } else if let Some(parent) = visible[..self.selected]
                    .iter()
                    .rposition(|&n| self.rows[n].depth < row.depth)
                {
                    self.selected = parent;
                }
            }
            if tree && key(Key::Space) && row.folder {
                choose = true;
            }
            if tree && ctx.input(|i| i.events.contains(&Event::Copy)) {
                ctx.copy_text(row.path.display().to_string());
            }
        }
        self.reveal |= before != self.selected;
        let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
        let handle = ui.interact(area, id, Sense::focusable_noninteractive());
        let mut scroll = ScrollArea::vertical()
            .id_salt(("file-list", id, &self.root))
            .auto_shrink(false)
            .max_height(height);
        if self.reveal {
            let offset = (self.selected.saturating_sub(page / 2) * 28) as f32;
            scroll = scroll.vertical_scroll_offset(offset);
            self.reveal = false;
        }
        ui.spacing_mut().item_spacing.y = 1.;
        let mut click = false;
        scroll.show_rows(ui, 27., visible.len(), |ui, range| {
            if visible.is_empty() {
                if self.pending.is_some() {
                    ui.spinner();
                } else {
                    ui.weak(tr("No matches"));
                }
            }
            for n in range {
                let entry = &self.rows[visible[n]];
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::click());
                let selected = n == self.selected;
                let ink = if entry.folder { t.accent_text } else { t.text };
                let p = ui.painter();
                let bg = if selected {
                    mix(t.active, t.accent, if keys { 0.12 } else { 0.03 })
                } else {
                    t.active.gamma_multiply(t.hover(&hit) * 0.58)
                };
                p.rect_filled(r, 5., bg);
                let mut x = r.left() + 11.;
                for _ in 0..entry.depth.min(10) {
                    p.vline(x, r.y_range(), Stroke::new(1_f32, t.line()));
                    x += 15.;
                }
                if entry.folder {
                    p.text(
                        pos2(x, r.center().y),
                        Align2::CENTER_CENTER,
                        if entry.expanded { "⌄" } else { "›" },
                        FontId::proportional(16.),
                        ink,
                    );
                }
                let at = pos2(x + 19., r.center().y);
                if entry.folder {
                    icon(p, Icon::Folder, at, ink);
                } else {
                    let ext = entry
                        .path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or_default()
                        .to_ascii_lowercase();
                    let badge = match ext.as_str() {
                        "rs" => Some(("Rs", C::from_rgb(241, 147, 104))),
                        "js" | "jsx" => Some(("JS", C::from_rgb(228, 202, 99))),
                        "ts" | "tsx" => Some(("TS", C::from_rgb(113, 169, 244))),
                        "py" => Some(("Py", C::from_rgb(114, 193, 227))),
                        "md" | "mdx" => Some(("M↓", C::from_rgb(133, 182, 250))),
                        "json" | "toml" | "yaml" | "yml" | "ini" => {
                            Some(("{}", C::from_rgb(179, 198, 135)))
                        }
                        "ps1" | "cmd" | "bat" | "sh" => Some((">_", C::from_rgb(190, 158, 240))),
                        "html" | "xml" | "css" | "vue" => Some(("<>", C::from_rgb(234, 146, 156))),
                        _ => None,
                    };
                    if let Some((label, color)) = badge {
                        p.text(
                            at,
                            Align2::CENTER_CENTER,
                            label,
                            FontId::monospace(12.),
                            t.readable(color),
                        );
                    } else {
                        p.rect_stroke(
                            Rect::from_center_size(at, vec2(11., 14.)),
                            2.,
                            Stroke::new(1_f32, t.muted),
                            egui::StrokeKind::Inside,
                        );
                        for y in [-2., 1.] {
                            p.hline(
                                at.x - 2.5..=at.x + 2.5,
                                at.y + y,
                                Stroke::new(1_f32, t.muted),
                            );
                        }
                    }
                }
                short_label(ui, r.with_min_x(x + 34.), &entry.name, 13.5, ink);
                let hit = hit
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(entry.path.display().to_string());
                if hit.clicked() {
                    self.selected = n;
                    click = true;
                    choose = true;
                }
                crate::app::chrome::context_menu(&hit, |ui| {
                    if ui.button(tr("Copy path")).clicked() {
                        ui.ctx().copy_text(entry.path.display().to_string());
                        ui.close_menu();
                    }
                });
            }
        });
        if click
            || (tree && keys && !key(Key::Slash) && !ctx.input(|i| i.pointer.any_pressed()))
            || enter && self.mode != Mode::Create
        {
            handle.request_focus();
        }
        let footer = ui
            .allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover())
            .0;
        short_label(
            ui,
            footer,
            if footer.width() < 310. {
                "↑ ↓   ← →    Enter    /    Ctrl+P"
            } else {
                "↑ ↓   j k     ← →   h l     Enter     /     Ctrl+P     Ctrl+N"
            },
            11.5,
            t.muted,
        );
        if choose {
            if let Some(&i) = visible.get(self.selected) {
                let row = &self.rows[i];
                if row.folder {
                    toggle = Some(i);
                } else {
                    return Some(row.path.clone());
                }
            }
        }
        if let Some(i) = toggle {
            self.toggle(&ctx, i);
            ctx.request_repaint();
        }
        None
    }
}

#[test]
fn creates_only_new_local_files_and_searches_nested_names() {
    let root = tempfile::tempdir().unwrap();
    for dir in ["src", "target", ".git"] {
        let path = root.path().join(dir);
        fs::create_dir(&path).unwrap();
        create(&path, "пример.rs").unwrap();
        assert!(create(&path, "пример.rs").is_err());
    }
    for bad in [
        "..",
        r"..\escape",
        "a:b",
        "CON",
        "nul.txt",
        "COM1.rs",
        "LPT9",
        "",
    ] {
        assert!(create(root.path(), bad).is_err());
    }
    let entries = project_files(root.path()).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(matches("прм", &entries[0].name));
}
