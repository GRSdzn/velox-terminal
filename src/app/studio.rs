//! The file browser and optional Git panel use the active shell's local directory.
mod files;
mod git;
mod graph;
mod problems;
mod timeline;

use super::*;
use crate::{
    i18n::tr,
    project::local,
    ui::{icon, short_label, tool, Icon},
};
use egui::{Id, RichText, ScrollArea, TextEdit};
use std::{path::Path, sync::mpsc};

impl Settings {
    pub(super) fn action_enabled(&self, action: Action) -> bool {
        action != Action::Git || self.git_panel
    }
}

#[derive(Default)]
pub(super) struct Studio {
    pub active: Option<Action>,
    pub width: f32,
    files: files::Browser,
    git: git::History,
    pub problems: bool,
    timeline: timeline::Timeline,
}

impl Studio {
    pub fn disable_git(&mut self) {
        if self.active == Some(Action::Git) {
            self.active = None;
        }
        self.git = Default::default();
    }

    pub fn dirty(&self) -> bool {
        self.files.dirty()
    }

    pub fn toggle(&mut self, action: Action, settings: &Settings) {
        if action == Action::Problems {
            self.problems = !self.problems || self.active != Some(Action::Files);
            self.active = Some(Action::Files);
            return;
        }
        if settings.action_enabled(action) {
            self.active = (self.active != Some(action)).then_some(action);
            if self.active == Some(Action::Git) {
                self.git.refresh();
            }
            if self.active == Some(Action::Files) {
                self.files.activate();
            }
        }
    }

    pub fn image_target(&self, ctx: &Context) -> Option<&Path> {
        if self.active == Some(Action::Files) {
            self.files.image_target(ctx)
        } else {
            None
        }
    }

    // Keyboard dispatch precedes drawing. Only the focused text widget may
    // receive text, paste, undo, Ctrl+C etc. Esc returns input to ConPTY.
    pub fn keyboard(&mut self, ctx: &Context, settings: &Settings) -> bool {
        let Some(active) = self.active else {
            return false;
        };
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return false;
        };
        if !(active == Action::Timeline && self.timeline.owns(ctx, id)
            || active == Action::Files && self.files.owns(ctx, id)
            || active == Action::Git && id == branch_id(ctx))
        {
            return false;
        }
        let chord = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Key {
                    key,
                    physical_key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } = e
                {
                    Some(Chord::new(physical_key.unwrap_or(*key), *modifiers))
                } else {
                    None
                }
            })
        });
        if let Some(action) = chord
            .and_then(|key| settings.keys.lookup(key))
            .filter(|&a| {
                matches!(
                    a,
                    Action::Files | Action::Git | Action::Timeline | Action::Problems
                ) && settings.action_enabled(a)
            })
        {
            ctx.memory_mut(|m| m.surrender_focus(id));
            self.toggle(action, settings);
        } else if active == Action::Files {
            self.files.keyboard(ctx, id);
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        true
    }
}

fn editor_id(ctx: &Context) -> Id {
    Id::new(("studio-editor", ctx.viewport_id()))
}
fn filter_id(ctx: &Context) -> Id {
    Id::new(("studio-filter", ctx.viewport_id()))
}
fn branch_id(ctx: &Context) -> Id {
    Id::new(("studio-branch", ctx.viewport_id()))
}

impl Velox {
    pub(super) fn open_commit(&mut self, ctx: &Context, hash: &str) -> bool {
        let Some(dir) = self
            .tabs
            .get(self.current)
            .and_then(|tab| tab.pane().session.directory.as_deref())
        else {
            return false;
        };
        if self.studio.git.commit(ctx, dir, hash) {
            self.focus_mode = false;
            self.studio.active = Some(Action::Git);
            return true;
        }
        false
    }

    pub(super) fn open_local_link(&mut self, ctx: &Context, link: crate::view::LocalLink) {
        let path = link.path;
        if !local(&path) {
            self.error = Some(format!(
                "{} · {}",
                tr("Local file unavailable"),
                path.display()
            ));
            return;
        }
        // Never execute a file from terminal output. Explorer can select any
        // file, including binaries, without invoking its default action.
        if link.reveal || path.is_dir() {
            let explorer = env::var_os("SystemRoot")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
                .join("explorer.exe");
            let mut command = std::process::Command::new(explorer);
            if !path.is_dir() {
                command.arg("/select,");
            }
            self.error = command.arg(path).spawn().err().map(|e| e.to_string());
            return;
        }
        match self.studio.files.open(ctx, path) {
            Ok(()) => {
                self.error = None;
                self.focus_mode = false;
                self.studio.active = Some(Action::Files);
                if let Some((line, column)) = link.position {
                    self.studio.files.jump(ctx, line, column);
                }
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub(super) fn protect_editor(&mut self, ctx: &Context) -> bool {
        if !self.studio.dirty() {
            return false;
        }
        self.focus_mode = false;
        self.panel = None;
        self.studio.active = Some(Action::Files);
        self.studio.files.protect();
        self.close_approved = false;
        ctx.request_repaint();
        true
    }

    pub(super) fn studio_panel(&mut self, ctx: &Context, t: Theme) {
        let Some(active) = self.studio.active else {
            return;
        };
        let dir = self
            .tabs
            .get(self.current)
            .and_then(|tab| tab.pane().session.directory.clone());
        let dir = dir.as_deref();
        let max = (ctx.available_rect().width() - 150.).max(260.);
        let expanded = active == Action::Files && self.studio.files.expanded();
        let side = egui::SidePanel::right(Id::new(("studio", ctx.viewport_id(), expanded)));
        let panel = if expanded {
            side.resizable(false).exact_width(max)
        } else {
            side.default_width(490.).width_range(260.0..=max)
        }
        .frame(egui::Frame::NONE.fill(t.surface()).inner_margin(10))
        .show(ctx, |ui| {
            ui.set_clip_rect(ui.max_rect());
            if self.panel.is_some() {
                ui.disable();
            }
            ui.spacing_mut().item_spacing = vec2(5., 6.);
            ui.spacing_mut().interact_size.y = 25.;
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
            let mut x = bar.left();
            let compact = bar.width() < 370.;
            for (action, glyph, name) in [
                (Action::Files, Icon::Folder, tr("Files")),
                (Action::Timeline, Icon::Clock, tr("History")),
                (Action::Git, Icon::Branch, "Git"),
            ] {
                if !self.settings.action_enabled(action) {
                    continue;
                }
                let rect = crate::ui::box_at(
                    x,
                    bar.top(),
                    if compact {
                        32.
                    } else if action == Action::Git {
                        65.
                    } else {
                        98.
                    },
                    30.,
                );
                let hit = ui
                    .interact(rect, ui.id().with(action), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let selected = action == active;
                let ink = if selected { t.accent_text } else { t.muted };
                ui.painter().rect_filled(
                    rect,
                    7.,
                    if selected {
                        t.active
                    } else {
                        t.active.gamma_multiply(t.hover(&hit))
                    },
                );
                icon(ui.painter(), glyph, rect.left_center() + vec2(16., 0.), ink);
                if !compact {
                    short_label(ui, rect.with_min_x(x + 31.), name, 13.5, ink);
                }
                if action == Action::Files && self.studio.dirty() {
                    ui.painter().circle_filled(
                        rect.right_center() - vec2(7., 0.),
                        3.,
                        t.accent_text,
                    );
                }
                let tip = if selected && action == Action::Files {
                    "Ctrl+B".to_string()
                } else {
                    self.settings.keys.tip(action)
                };
                if hit.on_hover_text(tip).clicked() {
                    if !selected {
                        self.studio.toggle(action, &self.settings);
                    } else if action == Action::Files {
                        self.studio.files.toggle_tree();
                    }
                }
                x = rect.right() + 3.;
            }
            if active == Action::Files && bar.width() >= x - bar.left() + 90. {
                let rect = crate::ui::box_at(bar.right() - 90., bar.top(), 30., 30.);
                if tool(
                    ui,
                    ui.id().with("editor-size"),
                    rect,
                    if expanded {
                        Icon::Restore
                    } else {
                        Icon::Maximize
                    },
                    "F11",
                    expanded,
                    t,
                )
                .clicked()
                {
                    self.studio.files.resize();
                }
            }
            for (offset, glyph, name) in
                [(60., Icon::Refresh, "Refresh"), (30., Icon::Close, "Close")]
            {
                let rect = crate::ui::box_at(bar.right() - offset, bar.top(), 30., 30.);
                if tool(ui, ui.id().with(glyph), rect, glyph, tr(name), false, t).clicked() {
                    if glyph == Icon::Close {
                        self.studio.active = None;
                    } else if active == Action::Timeline {
                        self.studio.timeline.refresh();
                    } else if active == Action::Files {
                        self.studio.files.refresh();
                    } else {
                        self.studio.git.refresh();
                    }
                }
            }
            ui.separator();
            if active == Action::Files {
                if self.studio.problems {
                    self.show_problems(ui, t);
                }
                self.studio.files.show(ui, dir, t);
            } else if active == Action::Timeline {
                self.show_timeline(ui, dir, t);
            } else {
                self.studio.git.show(ui, dir, t, &mut self.studio.files);
                if self.studio.git.opened_file {
                    self.studio.active = Some(Action::Files);
                }
            }
        });
        self.studio.width = panel.response.rect.width();
    }
}

fn path_label(ui: &mut Ui, path: &Path, t: Theme) {
    let path = path.display().to_string();
    let (rect, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 21.), Sense::click());
    short_label(ui, rect, &path, 12.5, t.muted);
    if hit
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{}\n{}", path, tr("Copy path")))
        .clicked()
    {
        ui.ctx().copy_text(path);
    }
}

fn worker<T: Send + 'static>(
    ctx: &Context,
    task: impl FnOnce() -> T + Send + 'static,
) -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let id = ctx.viewport_id();
    std::thread::spawn(move || {
        if tx.send(task()).is_ok() {
            ctx.request_repaint_of(id);
        }
    });
    rx
}
