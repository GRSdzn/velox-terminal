use super::*;
use anyhow::{ensure, Result};
use std::io::{Read, Write};

const MAX_BYTES: usize = 512 * 1024;
const MAX_ENTRIES: usize = 5000;

struct Document {
    path: PathBuf,
    text: String,
    saved: String,
    crlf: bool,
    bom: bool,
}

fn read(path: &Path) -> Result<String> {
    ensure!(local(path) && path.is_file(), tr("Local file unavailable"));
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_BYTES, tr("File exceeds 512 KiB"));
    ensure!(!bytes.contains(&0), tr("Open a UTF-8 text file"));
    String::from_utf8(bytes).map_err(|_| anyhow::anyhow!(tr("Open a UTF-8 text file")))
}

impl Document {
    fn open(path: PathBuf) -> Result<Self> {
        let raw = read(&path)?;
        let bom = raw.starts_with('\u{feff}');
        let crlf = raw.contains("\r\n");
        let text = raw
            .strip_prefix('\u{feff}')
            .unwrap_or(&raw)
            .replace("\r\n", "\n");
        ensure!(
            !text.contains('\r')
                && (!crlf || text.replace('\n', "\r\n") == raw.trim_start_matches('\u{feff}')),
            tr("Mixed line endings")
        );
        Ok(Self {
            path,
            saved: text.clone(),
            text,
            crlf,
            bom,
        })
    }

    fn encode(&self, text: &str) -> String {
        let mut output = String::new();
        if self.bom {
            output.push('\u{feff}');
        }
        if self.crlf {
            output.push_str(&text.replace('\n', "\r\n"));
        } else {
            output.push_str(text);
        }
        output
    }

    fn save(&mut self) -> Result<()> {
        if self.saved == self.text {
            return Ok(());
        }
        let text = self.text.replace("\r\n", "\n");
        ensure!(!text.contains(['\r', '\0']), tr("Open a UTF-8 text file"));
        let output = self.encode(&text);
        ensure!(output.len() <= MAX_BYTES, tr("File exceeds 512 KiB"));
        let dir = self.path.parent().unwrap();
        ensure!(local(&self.path), tr("Local file unavailable"));
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(output.as_bytes())?;
        tmp.as_file().sync_all()?;
        ensure!(
            read(&self.path)? == self.encode(&self.saved),
            tr("File changed on disk. Copy your edits before reloading.")
        );
        tmp.persist(&self.path)?;
        self.text = text;
        self.saved.clone_from(&self.text);
        Ok(())
    }
}

mod edit;
mod syntax;
mod tree;

#[derive(Default)]
pub(super) struct Browser {
    tree: tree::Tree,
    docs: Vec<Document>,
    current: usize,
    editing: bool,
    syntax: syntax::Cache,
    confirm: bool,
    error: Option<String>,
    focus: bool,
    find: Option<edit::Find>,
    reveal: bool,
    tab_reveal: bool,
    expanded: bool,
}

fn editor(ctx: &Context, path: &Path) -> Id {
    editor_id(ctx).with(path)
}
fn tree_id(ctx: &Context) -> Id {
    Id::new(("file-tree", ctx.viewport_id()))
}
fn search_id(ctx: &Context) -> Id {
    Id::new(("file-search", ctx.viewport_id()))
}

impl Document {
    fn dirty(&self) -> bool {
        self.saved != self.text
    }
}

impl Browser {
    pub fn dirty(&self) -> bool {
        self.docs.iter().any(Document::dirty)
    }

    pub fn refresh(&mut self) {
        self.tree.refresh();
    }

    pub fn activate(&mut self) {
        self.focus = true;
        if !self.editing {
            self.refresh();
        }
    }

    pub fn save(&mut self) {
        if let Some(doc) = self.docs.get_mut(self.current) {
            self.error = doc.save().err().map(|e| e.to_string());
            if self.error.is_none() {
                self.confirm = false;
            }
        }
    }

    pub fn protect(&mut self) {
        if !self.docs.get(self.current).is_some_and(Document::dirty) {
            self.current = self
                .docs
                .iter()
                .position(Document::dirty)
                .unwrap_or_default();
        }
        self.select(self.current);
        self.confirm = true;
    }

    pub fn expanded(&self) -> bool {
        self.expanded
    }

    fn select(&mut self, i: usize) {
        self.current = i;
        self.editing = i < self.docs.len();
        self.confirm = false;
        self.error = None;
        self.focus = true;
        self.find = None;
        self.reveal = true;
        self.tab_reveal = true;
    }

    fn browse(&mut self) {
        self.editing = false;
        self.confirm = false;
        self.error = None;
        self.focus = true;
        self.find = None;
    }

    fn close(&mut self, ctx: &Context, discard: bool) {
        if !discard && self.docs[self.current].dirty() {
            self.confirm = true;
            return;
        }
        let old = self.docs.remove(self.current);
        let id = editor(ctx, &old.path);
        TextEdit::store_state(ctx, id, Default::default());
        self.select(self.current.min(self.docs.len().saturating_sub(1)));
    }

    pub fn open(&mut self, ctx: &Context, path: PathBuf) -> Result<()> {
        if let Some(i) = self.docs.iter().position(|doc| doc.path == path) {
            self.select(i);
        } else {
            ensure!(
                self.docs.len() < 24,
                tr("Close a file before opening another")
            );
            let doc = Document::open(path)?;
            TextEdit::store_state(ctx, editor(ctx, &doc.path), Default::default());
            self.docs.push(doc);
            self.select(self.docs.len() - 1);
        }
        let id = editor(ctx, &self.docs[self.current].path);
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.request_repaint();
        Ok(())
    }

    fn active_id(&self, ctx: &Context) -> Id {
        if self.editing {
            editor(ctx, &self.docs[self.current].path)
        } else {
            tree_id(ctx)
        }
    }

    pub fn owns(&self, ctx: &Context, id: Id) -> bool {
        id == tree_id(ctx)
            || id == filter_id(ctx)
            || id == search_id(ctx)
            || self
                .docs
                .get(self.current)
                .is_some_and(|doc| id == editor(ctx, &doc.path))
    }

    pub fn image_target(&self, ctx: &Context) -> Option<&Path> {
        let doc = self.docs.get(self.current)?;
        (ctx.memory(|m| m.focused()) == Some(editor(ctx, &doc.path))).then_some(&doc.path)
    }

    pub fn keyboard(&mut self, ctx: &Context, id: Id) {
        self.editing = id != tree_id(ctx) && id != filter_id(ctx) && !self.docs.is_empty();
        let key = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((physical_key.unwrap_or(*key), *modifiers)),
                _ => None,
            })
        });
        let Some((key, m)) = key else { return };
        if m.ctrl && !m.alt {
            match key {
                Key::S if self.editing => self.save(),
                Key::W if self.editing => self.close(ctx, false),
                Key::B => self.toggle_tree(),
                Key::Tab | Key::PageDown | Key::PageUp if !self.docs.is_empty() => {
                    let n = self.docs.len();
                    let back = key == Key::PageUp || (key == Key::Tab && m.shift);
                    self.select((self.current + if back { n - 1 } else { 1 }) % n);
                }
                Key::P => {
                    self.browse();
                    self.focus = false;
                    self.tree.search(ctx, true);
                }
                Key::F | Key::G if self.editing => {
                    self.find = Some(edit::Find::new(key == Key::G));
                    let search = search_id(ctx);
                    ctx.memory_mut(|m| m.request_focus(search));
                }
                Key::F if !self.editing => self.tree.search(ctx, false),
                Key::N if !self.editing => self.tree.new_file(ctx),
                Key::ArrowLeft | Key::ArrowRight | Key::Backspace | Key::Delete
                    if self.editing && id == self.active_id(ctx) =>
                {
                    edit::words(ctx, id, &self.docs[self.current].text);
                    self.reveal = true;
                    return;
                }
                _ => return,
            }
            // Do not let the widget handle a shortcut a second time.
            ctx.input_mut(|input| {
                input.events.retain(|e| match e {
                    Event::Key {
                        key: k,
                        physical_key,
                        pressed: true,
                        ..
                    } => physical_key.unwrap_or(*k) != key,
                    _ => true,
                });
            });
            ctx.request_repaint();
        } else if key == Key::Escape {
            if self.confirm {
                self.confirm = false;
            } else if self.find.take().is_some() || !self.editing && self.tree.cancel(ctx) {
                self.focus = true;
            } else {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        } else if key == Key::F11 {
            self.expanded = !self.expanded;
        }
    }

    pub fn toggle_tree(&mut self) {
        if self.editing {
            self.browse();
        } else if !self.docs.is_empty() {
            self.select(self.current);
        } else {
            self.focus = true;
        }
    }

    pub fn resize(&mut self) {
        self.expanded = !self.expanded;
        self.focus = true;
    }

    fn tabs(&mut self, ui: &mut Ui, t: Theme) {
        let mut pick = None;
        let mut close = false;
        ScrollArea::horizontal()
            .id_salt(("open-files", ui.ctx().viewport_id()))
            .auto_shrink([false, true])
            .max_height(29.)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, doc) in self.docs.iter().enumerate() {
                        let selected = self.editing && i == self.current;
                        let name = doc.path.file_name().unwrap_or_default().to_string_lossy();
                        let title = if doc.dirty() {
                            format!("●  {name}")
                        } else {
                            name.into_owned()
                        };
                        let hit = ui
                            .selectable_label(
                                selected,
                                RichText::new(title).color(if selected { t.text } else { t.muted }),
                            )
                            .on_hover_text(doc.path.display().to_string());
                        if selected && self.tab_reveal {
                            hit.scroll_to_me(None);
                        }
                        if hit.clicked() {
                            pick = Some(i);
                        }
                        if hit.middle_clicked() {
                            pick = Some(i);
                            close = true;
                        }
                    }
                })
            });
        self.tab_reveal = false;
        if let Some(i) = pick {
            self.select(i);
            if close {
                self.close(ui.ctx(), false);
            }
        }
    }

    fn show_tree(&mut self, ui: &mut Ui, dir: &Path, t: Theme) {
        if let Some(path) = self.tree.show(ui, dir, t) {
            if let Err(e) = self.open(ui.ctx(), path) {
                self.error = Some(e.to_string());
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, cwd: Option<&Path>, t: Theme) {
        if !self.docs.is_empty() {
            self.tabs(ui, t);
        }
        if let Some(e) = &self.error {
            ui.colored_label(t.readable(C::LIGHT_RED), e);
        }
        if self.focus {
            let id = self.active_id(ui.ctx());
            ui.memory_mut(|m| m.request_focus(id));
            self.focus = false;
        }
        if let Some(dir) = cwd.filter(|_| !self.docs.is_empty() && ui.available_width() >= 715.) {
            let bounds = ui.available_rect_before_wrap();
            let x = bounds.left() + (bounds.width() * 0.32).clamp(235., 340.);
            ui.painter()
                .vline(x, bounds.y_range(), Stroke::new(1_f32, t.line()));
            let left = bounds.with_max_x(x - 9.);
            let right = bounds.with_min_x(x + 9.);
            // Render the editor first so Enter in the tree cannot type into
            // the file that is being opened in the very same frame.
            let mut code = ui.new_child(egui::UiBuilder::new().id_salt("code").max_rect(right));
            code.set_clip_rect(right);
            self.editor(&mut code, t);
            let mut folders = ui.new_child(egui::UiBuilder::new().id_salt("tree").max_rect(left));
            folders.set_clip_rect(left);
            self.show_tree(&mut folders, dir, t);
            ui.advance_cursor_after_rect(bounds);
        } else if self.editing {
            self.editor(ui, t);
        } else if let Some(dir) = cwd {
            self.show_tree(ui, dir, t);
        } else {
            ui.label(tr("Local directory unavailable"));
        }
        // Keep navigation local. Otherwise egui moves focus to the nearest
        // toolbar control on arrows, or clears it before we can handle Esc.
        if let Some(id) = ui
            .memory(|m| m.focused())
            .filter(|&id| self.owns(ui.ctx(), id))
        {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: self.editing,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
        }
        if self.focus {
            ui.ctx().request_repaint();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_utf8_without_changing_bom_or_line_endings_and_rejects_stale_buffers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("пример.txt");
        for (start, end) in [("\u{feff}", "\r\n"), ("", "\n")] {
            fs::write(&path, format!("{start}hi{end}")).unwrap();
            let mut doc = Document::open(path.clone()).unwrap();
            assert_eq!(doc.text, "hi\n");
            doc.text.push_str("текст\n");
            doc.save().unwrap();
            assert_eq!(read(&path).unwrap(), format!("{start}hi{end}текст{end}"));
            doc.text.push('!');
            fs::write(&path, "external").unwrap();
            assert!(doc.save().is_err());
            assert_eq!(read(&path).unwrap(), "external");
        }
    }

    #[test]
    fn rejects_binary_large_and_mixed_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file");
        for bytes in [
            vec![0],
            vec![255],
            vec![65; MAX_BYTES + 1],
            b"one\r\ntwo\n".to_vec(),
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(Document::open(path.clone()).is_err());
        }
    }
}
