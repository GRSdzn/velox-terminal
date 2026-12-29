use super::*;
use egui::text::{CCursor, CCursorRange};

pub(super) struct Find {
    line: bool,
    query: String,
    missed: bool,
}

impl Find {
    pub(super) fn new(line: bool) -> Self {
        Self {
            line,
            query: String::new(),
            missed: false,
        }
    }

    fn locate(&self, text: &str, selection: CCursorRange, back: bool) -> Option<CCursorRange> {
        if self.line {
            let line = self.query.trim().parse::<usize>().ok()?.checked_sub(1)?;
            let pos = if line == 0 {
                0
            } else {
                text.chars()
                    .enumerate()
                    .filter(|(_, c)| *c == '\n')
                    .nth(line - 1)?
                    .0
                    + 1
            };
            return Some(CCursorRange::one(CCursor::new(pos)));
        }
        let query = self.query.as_str();
        if query.is_empty() {
            return None;
        }
        let start = if back {
            selection.primary.index.min(selection.secondary.index)
        } else {
            selection.primary.index.max(selection.secondary.index)
        };
        let byte = text
            .char_indices()
            .nth(start)
            .map_or(text.len(), |(i, _)| i);
        let hit = if back {
            text[..byte].rfind(query).or_else(|| text.rfind(query))
        } else {
            text[byte..]
                .find(query)
                .map(|p| byte + p)
                .or_else(|| text.find(query))
        }?;
        let i = text[..hit].chars().count();
        Some(CCursorRange::two(
            CCursor::new(i),
            CCursor::new(i + query.chars().count()),
        ))
    }
}

// Treat identifiers and punctuation as distinct runs, including non-Latin names.
fn boundary(text: &[char], pos: usize, right: bool) -> usize {
    let word = |c: char| c == '_' || c.is_alphanumeric();
    let mut i = pos.min(text.len());
    if right {
        if let Some(&first) = text.get(i) {
            while i < text.len() && !text[i].is_whitespace() && word(text[i]) == word(first) {
                i += 1;
            }
            while i < text.len() && text[i].is_whitespace() {
                i += 1;
            }
        }
    } else {
        while i > 0 && text[i - 1].is_whitespace() {
            i -= 1;
        }
        if i > 0 {
            let first = text[i - 1];
            while i > 0 && !text[i - 1].is_whitespace() && word(text[i - 1]) == word(first) {
                i -= 1;
            }
        }
    }
    i
}

fn cursor(ctx: &Context, id: Id, text: &str) -> CCursorRange {
    TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .unwrap_or_else(|| CCursorRange::one(CCursor::new(text.chars().count())))
}

fn select(ctx: &Context, id: Id, r: CCursorRange) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(r));
    TextEdit::store_state(ctx, id, state);
}

pub(super) fn words(ctx: &Context, id: Id, text: &str) {
    let chars: Vec<_> = text.chars().collect();
    let mut r = cursor(ctx, id, text);
    let mut deleting = false;
    ctx.input_mut(|input| {
        input.events.retain_mut(|event| {
            let Event::Key {
                key,
                modifiers,
                physical_key,
                pressed: true,
                ..
            } = event
            else {
                return true;
            };
            if !modifiers.ctrl || modifiers.alt || deleting {
                return true;
            }
            let delete = matches!(key, Key::Delete | Key::Backspace);
            if !delete && !matches!(key, Key::ArrowLeft | Key::ArrowRight) {
                return true;
            }
            if !delete || r.primary.index == r.secondary.index {
                let next = boundary(
                    &chars,
                    r.primary.index,
                    matches!(key, Key::ArrowRight | Key::Delete),
                );
                if delete && next == r.primary.index {
                    return false;
                }
                r.primary = CCursor::new(next);
                if !delete && !modifiers.shift {
                    r.secondary = r.primary;
                }
            }
            if delete {
                // Let TextEdit delete the selection so its undo stack stays intact.
                deleting = true;
                *key = Key::Backspace;
                *physical_key = Some(*key);
                *modifiers = egui::Modifiers::NONE;
            }
            delete
        })
    });
    select(ctx, id, r);
}

// Feed replacements through TextEdit so indentation is one undoable edit.
fn indent(ctx: &Context, id: Id, text: &str) -> Option<CCursorRange> {
    let (key, shift) = ctx.input(|i| {
        i.events.iter().find_map(|e| match e {
            Event::Key {
                key: key @ (Key::Tab | Key::Enter),
                pressed: true,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt => Some((*key, modifiers.shift)),
            _ => None,
        })
    })?;
    let selection = cursor(ctx, id, text);
    let start = selection.primary.index.min(selection.secondary.index);
    let end = selection.primary.index.max(selection.secondary.index);
    let byte = |index| {
        text.char_indices()
            .nth(index)
            .map_or(text.len(), |(i, _)| i)
    };
    let prefix = &text[..byte(start)];
    let line = prefix.rsplit('\n').next().unwrap_or_default();
    let unit = if text.lines().take(100).any(|line| line.starts_with('\t')) {
        "\t"
    } else {
        "    "
    };
    let mut after = None;
    let replacement = if key == Key::Enter {
        let spaces: String = line
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .collect();
        let extra = if line.trim_end().ends_with(['{', '[', '(']) {
            unit
        } else {
            ""
        };
        format!("\n{spaces}{extra}")
    } else if start == end {
        if shift {
            return None;
        }
        unit.to_owned()
    } else {
        let from = start - line.chars().count();
        let last = byte(end);
        let tail = if text[..last].ends_with('\n') {
            0
        } else {
            text[last..].split('\n').next()?.chars().count()
        };
        let to = end + tail;
        let block = &text[byte(from)..byte(to)];
        let mut next = String::new();
        for row in block.split_inclusive('\n') {
            if shift {
                let skip = if row.starts_with('\t') {
                    1
                } else {
                    row.chars().take(4).take_while(|c| *c == ' ').count()
                };
                next.push_str(&row[skip..]);
            } else {
                next.push_str(unit);
                next.push_str(row);
            }
        }
        let range = |n| CCursorRange::two(CCursor::new(from), CCursor::new(n));
        select(ctx, id, range(to));
        after = Some(range(from + next.chars().count()));
        next
    };
    ctx.input_mut(|input| {
        if let Some(e) = input
            .events
            .iter_mut()
            .find(|e| matches!(e,Event::Key{key:k,pressed:true,..} if *k==key))
        {
            *e = if replacement.is_empty() {
                Event::Key {
                    key: Key::Backspace,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }
            } else {
                Event::Paste(replacement)
            };
        }
    });
    after
}

impl Browser {
    pub(in crate::app::studio) fn jump(&mut self, ctx: &Context, line: usize, column: usize) {
        let doc = &self.docs[self.current];
        let mut start = 0;
        for _ in 1..line {
            let Some(end) = doc.text[start..].find('\n') else {
                start = doc.text.len();
                break;
            };
            start += end + 1;
        }
        let offset = doc.text[start..]
            .split('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .take(column.saturating_sub(1))
            .count();
        let cursor = CCursor::new(doc.text[..start].chars().count() + offset);
        select(ctx, editor(ctx, &doc.path), CCursorRange::one(cursor));
        self.reveal = true;
    }

    fn search_bar(&mut self, ui: &mut Ui) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        let ctx = ui.ctx().clone();
        let search = search_id(&ctx);
        let doc = &self.docs[self.current];
        let id = editor(&ctx, &doc.path);
        let focused = ctx.memory(|m| m.focused());
        let mut go = ctx.input(|i| {
            focused == Some(search) && i.key_pressed(Key::Enter)
                || (focused == Some(search) || focused == Some(id)) && i.key_pressed(Key::F3)
        });
        let mut back = ctx.input(|i| i.modifiers.shift);
        let mut close = false;
        ui.horizontal(|ui| {
            let hint = if find.line {
                tr("Go to line")
            } else {
                tr("Find in file")
            };
            let response = ui.add(
                TextEdit::singleline(&mut find.query)
                    .id(search)
                    .hint_text(hint)
                    .desired_width((ui.available_width() - 100.).max(60.)),
            );
            if response.changed() {
                find.missed = false;
            }
            if !find.line && ui.button("↑").on_hover_text("Shift+F3").clicked() {
                back = true;
                go = true;
            }
            if ui
                .button(if find.line { "↵" } else { "↓" })
                .on_hover_text("Enter")
                .clicked()
            {
                go = true;
            }
            close = ui.button("×").on_hover_text("Esc").clicked();
        });
        if go {
            // Moving focus to the editor must not also insert the search Enter.
            ctx.input_mut(|input| {
                input.events.retain(|e| {
                    !matches!(
                        e,
                        Event::Key {
                            key: Key::Enter,
                            pressed: true,
                            ..
                        }
                    )
                })
            });
            let hit = find.locate(&doc.text, cursor(&ctx, id, &doc.text), back);
            find.missed = hit.is_none();
            if let Some(r) = hit {
                select(&ctx, id, r);
                self.reveal = true;
                close = find.line;
                ctx.memory_mut(|m| m.request_focus(id));
            } else {
                ctx.memory_mut(|m| m.request_focus(search));
            }
        }
        if find.missed {
            ui.weak(tr("No matches"));
        }
        if close {
            self.find = None;
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    pub(super) fn editor(&mut self, ui: &mut Ui, t: Theme) {
        let ctx = ui.ctx().clone();
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.docs[self.current].dirty(),
                    egui::Button::new(tr("Save")),
                )
                .on_hover_text("Ctrl+S")
                .clicked()
            {
                self.save();
                self.focus = true;
            }
            if ui
                .button(tr("Find in file"))
                .on_hover_text("Ctrl+F")
                .clicked()
            {
                self.find = Some(Find::new(false));
                let id = search_id(&ctx);
                ctx.memory_mut(|m| m.request_focus(id));
            }
            close = ui.button(tr("Close")).on_hover_text("Ctrl+W").clicked();
        });
        if close {
            self.close(&ctx, false);
            ctx.request_repaint();
            return;
        }
        if self.confirm {
            ui.label(tr("Save or discard your edits first"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Discard edits")).clicked() {
                    close = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm = false;
                    self.focus = true;
                }
            });
            if close {
                self.close(&ctx, true);
                ctx.request_repaint();
                return;
            }
        }
        path_label(ui, &self.docs[self.current].path, t);
        self.search_bar(ui);
        let doc = &mut self.docs[self.current];
        let id = editor(&ctx, &doc.path);
        let after = if ctx.memory(|m| m.focused()) == Some(id) && ui.is_enabled() {
            indent(&ctx, id, &doc.text)
        } else {
            None
        };
        let width = ui.available_width();
        let height = (ui.available_height() - 32.).max(40.);
        let font = FontId::monospace(14.);
        self.syntax.prepare(&ctx, doc, t);
        let mut layout = |ui: &Ui, text: &str, _: f32| {
            let job = self.syntax.layout(text, &doc.path, &font, t);
            ui.fonts(|f| f.layout_job(job))
        };
        let mut line = 1;
        let mut column = 1;
        let reveal = std::mem::take(&mut self.reveal);
        ScrollArea::both()
            .id_salt(("editor", id))
            .auto_shrink(false)
            .max_height(height)
            .drag_to_scroll(false)
            .show(ui, |ui| {
                let edit = TextEdit::multiline(&mut doc.text)
                    .id(id)
                    .code_editor()
                    .cursor_at_end(false)
                    .font(font.clone())
                    .margin(egui::Margin {
                        left: 54,
                        top: 4,
                        ..Default::default()
                    })
                    .desired_width((width - 54.).max(10.))
                    .min_size(vec2(width - 54., height - 4.))
                    .layouter(&mut layout)
                    .show(ui);
                if let Some(r) = after {
                    select(&ctx, id, r);
                }
                if edit.response.changed() {
                    ctx.request_repaint();
                }
                if let Some(range) = edit.state.cursor.char_range() {
                    let at = edit.galley.from_ccursor(range.primary);
                    line = at.rcursor.row + 1;
                    column = at.rcursor.column + 1;
                    if reveal {
                        let rect = edit
                            .galley
                            .pos_from_ccursor(range.primary)
                            .translate(edit.galley_pos.to_vec2());
                        ui.scroll_to_rect(rect.expand2(vec2(12., 16.)), None);
                    }
                }
                let p = ui.painter();
                for (i, row) in edit.galley.rows.iter().enumerate() {
                    let at = edit.galley_pos + row.rect.left_center().to_vec2();
                    if at.y > p.clip_rect().bottom() + 10. {
                        break;
                    }
                    if at.y >= p.clip_rect().top() - 10. {
                        if line == i + 1 {
                            let rect = Rect::from_x_y_ranges(
                                p.clip_rect().x_range(),
                                row.rect.translate(edit.galley_pos.to_vec2()).y_range(),
                            );
                            p.rect_filled(rect, 1., t.text.gamma_multiply(0.055));
                        }
                        p.text(
                            at - vec2(11., 0.),
                            Align2::RIGHT_CENTER,
                            i + 1,
                            FontId::monospace(12.),
                            if line == i + 1 {
                                t.accent_text
                            } else {
                                t.muted
                            },
                        );
                    }
                }
            });
        ui.horizontal(|ui| {
            if ui
                .button(format!("{line}:{column}"))
                .on_hover_text(format!("{}  Ctrl+G", tr("Go to line")))
                .clicked()
            {
                self.find = Some(Find::new(true));
                let search = search_id(&ctx);
                ctx.memory_mut(|m| m.request_focus(search));
            }
            ui.weak(if doc.format.crlf {
                "UTF-8 · CRLF"
            } else {
                "UTF-8 · LF"
            });
            if ui.available_width() > 110. {
                ui.weak("Ctrl+B  ·  Ctrl+P");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_word_motion() {
        let chars: Vec<_> = "один два_2::три".chars().collect();
        for (start, end) in [(0, 5), (5, 10), (10, 12), (12, 15)] {
            assert_eq!(boundary(&chars, start, true), end);
            assert_eq!(boundary(&chars, end, false), start);
        }
        assert_eq!(boundary(&chars, 15, true), 15);
        assert_eq!(boundary(&chars, 0, false), 0);
    }
    #[test]
    fn find_wraps_and_jumps_to_char_offsets() {
        let s = "🎨\nтест\nтест\n";
        let mut f = Find::new(false);
        f.query = "тест".into();
        let first = f
            .locate(s, CCursorRange::one(CCursor::new(0)), false)
            .unwrap();
        assert_eq!((first.secondary.index, first.primary.index), (2, 6));
        assert_eq!(f.locate(s, first, true).unwrap().primary.index, 11);
        f.line = true;
        f.query = "3".into();
        assert_eq!(f.locate(s, first, false).unwrap().primary.index, 7);
    }
}
