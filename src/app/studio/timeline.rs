mod store;
use super::*;
use anyhow::Result;
use store::{Catalog, Change, Comparison, MIB};

fn field(ctx: &Context, key: &str) -> Id {
    Id::new(("timeline", ctx.viewport_id(), key))
}

fn base(settings: &Settings) -> PathBuf {
    if settings.history_dir.is_empty() {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default()
    } else {
        PathBuf::from(&settings.history_dir)
    }
}

enum Output {
    List(Catalog),
    Created(Catalog),
    Review(Comparison),
    Settings(String, u32, Catalog),
}

#[derive(Default)]
pub(super) struct Timeline {
    location: Option<PathBuf>,
    root: Option<PathBuf>,
    catalog: Catalog,
    review: Option<Comparison>,
    selection: usize,
    name: String,
    draft: String,
    limit: u32,
    limit_id: Option<Id>,
    pending: Option<mpsc::Receiver<Result<Output>>>,
    confirm: Option<Vec<PathBuf>>,
    error: Option<String>,
    reload: bool,
    storage: bool,
}

impl Timeline {
    pub fn owns(&self, ctx: &Context, id: Id) -> bool {
        self.limit_id == Some(id) || ["path", "name"].iter().any(|key| field(ctx, key) == id)
    }

    pub fn refresh(&mut self) {
        self.review = None;
        self.confirm = None;
        self.reload = true;
    }

    fn start(&mut self, ui: &Ui, job: impl FnOnce() -> Result<Output> + Send + 'static) {
        self.confirm = None;
        self.error = None;
        self.pending = Some(worker(ui.ctx(), job));
        ui.ctx().request_repaint();
    }

    fn poll(&mut self, settings: &mut Settings) {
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
            Ok(Output::List(list)) => self.catalog = list,
            Ok(Output::Created(list)) => {
                self.name.clear();
                self.catalog = list;
            }
            Ok(Output::Review(changes)) => {
                self.review = Some(changes);
                self.selection = 0;
            }
            Ok(Output::Settings(path, mib, list)) => {
                let mut next = settings.clone();
                next.history_dir = path;
                next.history_mib = mib;
                match next.save() {
                    Ok(()) => {
                        *settings = next;
                        self.location = Some(base(settings));
                        self.catalog = list;
                        self.storage = false;
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn storage_ui(&mut self, ui: &mut Ui, settings: &Settings) {
        ui.label(tr("Existing local folder"));
        ui.add(
            TextEdit::singleline(&mut self.draft)
                .id(field(ui.ctx(), "path"))
                .hint_text("%LOCALAPPDATA%")
                .desired_width(f32::INFINITY),
        );
        ui.weak(tr(
            "Uses Velox-History-v1. Changing folders leaves old checkpoints in place.",
        ));
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Limit"));
            let limit = ui.add(
                egui::DragValue::new(&mut self.limit)
                    .range(16..=4096)
                    .suffix(" MiB"),
            );
            self.limit_id = Some(limit.id);
            if ui.button(tr("Default")).clicked() {
                self.draft.clear();
                self.limit = 256;
            }
            if ui.button(tr("Apply")).clicked() {
                let mut next = settings.clone();
                next.history_dir = self.draft.trim().replace('/', "\\");
                let limit = self.limit;
                self.start(ui, move || {
                    anyhow::ensure!(
                        !next.history_dir.chars().any(char::is_control),
                        tr("Local directory unavailable")
                    );
                    let list = store::catalog(&base(&next))?;
                    Ok(Output::Settings(next.history_dir, limit, list))
                });
            }
        });
        ui.separator();
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        cwd: Option<&Path>,
        t: Theme,
        settings: &mut Settings,
    ) -> Option<&Change> {
        if self.pending.is_some() {
            ui.spinner();
            return None;
        }
        let dir = base(settings);
        if self.root.as_deref() != cwd || self.location.as_ref() != Some(&dir) || self.reload {
            self.reload = false;
            self.root = cwd.map(Path::to_owned);
            self.location = Some(dir.clone());
            self.confirm = None;
            self.review = None;
            self.catalog = Catalog::default();
            self.draft = settings.history_dir.clone();
            self.limit = settings.history_mib;
            self.start(ui, move || Ok(Output::List(store::catalog(&dir)?)));
            return None;
        }
        if let Some(error) = &self.error {
            ui.colored_label(t.readable(C::LIGHT_RED), error);
        }
        if let Some(comparison) = &self.review {
            if comparison.unavailable > 0 {
                ui.weak(format!("{} · {}", tr("Skipped"), comparison.unavailable));
            }
            let (close, restore) = review(ui, &comparison.changes, &mut self.selection, cwd?, t);
            if close {
                self.review = None;
                self.reload = true;
            } else if restore {
                return self.review.as_ref()?.changes.get(self.selection);
            }
            return None;
        }
        let count = self.catalog.entries.len();
        let size = self.catalog.bytes as f64 / MIB as f64;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Local history"));
            ui.weak(format!("{size:.2} / {} MiB", settings.history_mib));
            ui.toggle_value(&mut self.storage, tr("Storage"));
        });
        if self.storage {
            path_label(ui, &dir.join(store::DIR), t);
            self.storage_ui(ui, settings);
            if self.pending.is_some() {
                return None;
            }
            if ui
                .add_enabled(
                    count > 0,
                    egui::Button::new(format!("{} ({count})", tr("Clear all projects"))),
                )
                .clicked()
            {
                self.confirm = Some(
                    self.catalog
                        .entries
                        .iter()
                        .map(|e| e.path.clone())
                        .collect(),
                );
            }
        }
        if let Some(paths) = &self.confirm {
            ui.label(format!(
                "{} ({})",
                tr("Delete selected checkpoints permanently?"),
                paths.len()
            ));
            let count = paths.len();
            if count == 1 {
                if let Some(entry) = self.catalog.entries.iter().find(|e| e.path == paths[0]) {
                    ui.strong(&entry.meta.name);
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Delete")).clicked() {
                    let paths = self.confirm.take().unwrap();
                    self.start(ui, move || {
                        store::remove(&dir, &paths)?;
                        Ok(Output::List(store::catalog(&dir)?))
                    });
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm = None;
                }
            });
            return None;
        }
        let Some(root) = cwd else {
            ui.weak(tr("Local directory unavailable"));
            return None;
        };
        ui.separator();
        path_label(ui, root, t);
        ui.weak(tr(
            "Saved text files only. May include private data. No encryption.",
        ));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .id(field(ui.ctx(), "name"))
                    .hint_text(tr("Checkpoint name"))
                    .char_limit(64)
                    .desired_width((ui.available_width() - 110.).max(95.)),
            );
            if ui
                .add_enabled(
                    !self.name.trim().is_empty(),
                    egui::Button::new(tr("Create")),
                )
                .clicked()
            {
                let name = self.name.trim().to_owned();
                let limit = u64::from(settings.history_mib) * MIB;
                let root = root.to_owned();
                let dir = dir.clone();
                self.start(ui, move || {
                    store::create(&dir, &root, name, limit)?;
                    Ok(Output::Created(store::catalog(&dir)?))
                });
            }
        });
        if self.pending.is_some() {
            return None;
        }
        let mut open = None;
        let mut found = false;
        for entry in self.catalog.entries.iter().filter(|e| e.meta.root == root) {
            found = true;
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(&entry.meta.name)
                    .on_hover_text(tr("Compare with disk"))
                    .clicked()
                {
                    open = Some(entry.path.clone());
                }
                if ui.small_button("×").on_hover_text(tr("Delete")).clicked() {
                    self.confirm = Some(vec![entry.path.clone()]);
                }
            });
            let minutes = entry.modified.elapsed().unwrap_or_default().as_secs() / 60;
            let age = if minutes >= 1440 {
                format!("{} d", minutes / 1440)
            } else if minutes >= 60 {
                format!("{} h", minutes / 60)
            } else {
                format!("{minutes} min")
            };
            ui.weak(format!(
                "{age}  ·  {} {}  ·  {} {}  ·  {} KiB",
                entry.meta.count,
                tr("Files"),
                entry.meta.skipped,
                tr("Skipped"),
                entry.size.div_ceil(1024)
            ));
        }
        if !found {
            ui.weak(tr("No checkpoints for this folder"));
        }
        if let Some(path) = open {
            let root = root.to_owned();
            self.start(ui, move || {
                Ok(Output::Review(store::compare(&dir, &root, &path)?))
            });
        }
        None
    }
}

fn review(
    ui: &mut Ui,
    changes: &[Change],
    selection: &mut usize,
    root: &Path,
    t: Theme,
) -> (bool, bool) {
    if ui.button(tr("Back")).clicked() {
        return (true, false);
    }
    let mut restore = false;
    ui.strong(format!("{} · {}", tr("Changes"), changes.len()));
    ScrollArea::vertical()
        .id_salt("revisions")
        .max_height(155.)
        .show_rows(ui, 25., changes.len(), |ui, range| {
            for i in range {
                let c = &changes[i];
                let name = c.path.strip_prefix(root).unwrap_or(&c.path).display();
                let status = if c.disk.is_none() { "−" } else { "~" };
                if ui
                    .add(egui::SelectableLabel::new(
                        i == *selection,
                        format!("{status}  {name}"),
                    ))
                    .on_hover_text(c.path.display().to_string())
                    .clicked()
                {
                    *selection = i;
                }
            }
        });
    if let Some(c) = changes.get(*selection) {
        restore = ui.button(tr("Restore in editor")).clicked();
        ui.weak(tr("Review and press Ctrl+S to write to disk"));
        let old = c.disk.as_deref().unwrap_or_default();
        for (prefix, heading, text, color) in [
            ("−", "On disk", old, C::LIGHT_RED),
            ("+", "Checkpoint", c.snapshot.as_str(), C::LIGHT_GREEN),
        ] {
            ui.separator();
            ui.colored_label(t.readable(color), tr(heading));
            for (i, line) in text[c.preview_byte..].lines().enumerate().take(8) {
                let code: String = line.chars().take(240).collect();
                ui.monospace(format!("{prefix} {}  {code}", c.preview_line + i + 1));
            }
        }
    }
    (false, restore)
}

impl Velox {
    pub(in crate::app) fn poll_timeline(&mut self) {
        let timeline = &mut self.studio.timeline;
        timeline.poll(&mut self.settings);
        if self.studio.active != Some(Action::Timeline)
            && (timeline.review.is_some() || timeline.confirm.is_some())
        {
            timeline.refresh();
        }
    }

    pub(super) fn show_timeline(&mut self, ui: &mut Ui, dir: Option<&Path>, t: Theme) {
        ScrollArea::vertical()
            .id_salt("history")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if let Some(change) = self.studio.timeline.show(ui, dir, t, &mut self.settings) {
                    match self.studio.files.restore(
                        ui.ctx(),
                        change.path.clone(),
                        change.disk.as_deref(),
                        &change.snapshot,
                    ) {
                        Ok(()) => {
                            self.studio.active = Some(Action::Files);
                            self.studio.timeline.refresh();
                            self.studio.problems = false;
                        }
                        Err(e) => self.studio.timeline.error = Some(e.to_string()),
                    }
                }
            });
    }
}
