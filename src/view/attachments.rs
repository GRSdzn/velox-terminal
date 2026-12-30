//! Image paths belong to a pane, never to an application-wide image number.
//! Only use files created by Velox. Terminal output is not a trusted file path.
use super::*;
use crate::{i18n::tr, images::Picture};
use egui::{Context, Key};
use std::collections::{hash_map::DefaultHasher, VecDeque};
use std::hash::{Hash, Hasher};
use unicode_width::UnicodeWidthStr;

const LIMIT: usize = 8;
const HISTORY_LIMIT: usize = 16;

#[derive(Default)]
pub struct Attachments {
    queued: Vec<Picture>,
    draft: Vec<Option<Picture>>,
    seen: usize,
    sent: VecDeque<(u64, Vec<Option<Picture>>)>,
    copied_until: f64,
}

fn fingerprint(text: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    text.trim().hash(&mut hash);
    hash.finish()
}

fn tag_at(text: &str, col: u16) -> Option<(usize, u16, u16)> {
    for (byte, _) in text.match_indices("[Image #") {
        let rest = &text[byte + 8..];
        let Some((digits, _)) = rest.split_once(']') else {
            continue;
        };
        if digits.is_empty() || digits.len() > 4 || !digits.bytes().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let start = text[..byte].width() as u16;
        let end = start + 9 + digits.len() as u16;
        if (start..end).contains(&col) {
            return Some((digits.parse::<usize>().ok()?.checked_sub(1)?, start, end));
        }
    }
    None
}

fn row_text(screen: &Screen, row: u16) -> String {
    screen.contents_between(row, 0, row, screen.size().1.get())
}

pub(super) fn composer(screen: &Screen) -> Option<u16> {
    let row = screen.cursor_position().0;
    (0..=row)
        .rev()
        .take(12)
        .find(|&r| screen.cell(r, 0).is_some_and(|c| c.contents() == "›"))
}

impl Attachments {
    pub fn pending(&self) -> bool {
        !self.queued.is_empty()
    }

    pub fn add(&mut self, mut pic: Picture, session: &Session) -> anyhow::Result<Option<String>> {
        let parser = session.parser.lock().unwrap();
        let screen = parser.screen();
        let native = parser.callbacks().codex(screen)
            && composer(screen).is_some()
            && matches!(
                session.profile.name,
                "PowerShell" | "PowerShell 7" | "PSReadLine" | "CMD"
            );
        if native {
            // The TUI interprets a bracketed, unquoted, single PNG path as
            // an attachment. Shell quoting here would turn it into plain text.
            let path = pic
                .file
                .to_str()
                .filter(|s| !s.chars().any(char::is_control))
                .ok_or_else(|| anyhow::anyhow!(tr("Cannot paste this image")))?
                .to_owned();
            let start = composer(screen).unwrap();
            let count = (start..=screen.cursor_position().0)
                .map(|r| row_text(screen, r).matches("[Image #").count())
                .sum::<usize>();
            anyhow::ensure!(count.max(self.draft.len()) < 32, tr("Too many images"));
            if count > self.draft.len() {
                self.draft.resize_with(count, || None);
            }
            pic.keep();
            self.draft.push(Some(pic));
            Ok(Some(crate::input::paste(&path, true)))
        } else {
            anyhow::ensure!(self.queued.len() < LIMIT, tr("Too many images"));
            self.queued.push(pic);
            Ok(None)
        }
    }

    pub fn insert(&mut self, profile: &str) -> anyhow::Result<String> {
        let paths = self
            .queued
            .iter()
            .map(|pic| crate::paths::quote(profile, &pic.file))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                anyhow::anyhow!(tr("This path cannot be safely quoted for this shell"))
            })?;
        for pic in &mut self.queued {
            pic.keep();
        }
        self.queued.clear();
        Ok(paths.join(" "))
    }

    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Escape => self.queued.clear(),
            Key::Backspace => {
                self.queued.pop();
            }
            Key::Enter | Key::Tab => return true,
            _ => {}
        }
        false
    }

    pub fn submit(&mut self, screen: &Screen) {
        if self.draft.is_empty() {
            return;
        }
        if let Some(row) = composer(screen) {
            let text = row_text(screen, row);
            if text.contains("[Image #") {
                self.sent
                    .push_back((fingerprint(&text), std::mem::take(&mut self.draft)));
                while self.sent.len() > HISTORY_LIMIT {
                    self.sent.pop_front();
                }
            }
        }
        self.draft.clear();
        self.seen = 0;
    }

    pub fn observe(&mut self, screen: &Screen, native: bool) {
        if !native {
            if !screen.bracketed_paste() {
                self.draft.clear();
                self.sent.clear();
                self.seen = 0;
            }
            return;
        }
        if self.draft.is_empty() {
            return;
        }
        let Some(start) = composer(screen) else {
            return;
        };
        let (row, col) = screen.cursor_position();
        let mut count = 0;
        let mut preceding = 0;
        for r in start..=row {
            let text = row_text(screen, r);
            count += text.matches("[Image #").count();
            preceding += text
                .match_indices("[Image #")
                .filter(|(i, _)| r < row || text[..*i].width() < col as usize)
                .count();
        }
        // On deletion Codex renumbers following attachments. The caret
        // marks the gap. A not-yet-echoed paste must not count as a deletion.
        if self.seen == self.draft.len() && count < self.seen && start == row {
            if count + 1 == self.seen {
                self.draft.remove(preceding.min(count));
            } else {
                self.draft.clear();
            }
        }
        self.seen = count;
    }

    pub fn hover(&self, screen: &Screen, (row, col): Cell) -> Option<(&Picture, u16, u16)> {
        if self.sent.is_empty() && self.draft.is_empty() {
            return None;
        }
        let text = row_text(screen, row);
        let (index, left, right) = tag_at(&text, col)?;
        let pics =
            if composer(screen).is_some_and(|r| row >= r && row <= screen.cursor_position().0) {
                &self.draft
            } else {
                let key = fingerprint(&text);
                let mut matching = self.sent.iter().filter(|(k, _)| *k == key);
                let (_, pics) = matching.next()?;
                if matching.next().is_some() {
                    return None;
                }
                pics
            };
        Some((pics.get(index)?.as_ref()?, left, right))
    }

    pub fn bar(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let mut insert = false;
        let mut remove = None;
        let mut cancel = false;
        let now = ui.input(|i| i.time);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 168.).max(60.);
            ui.allocate_ui(vec2(width, 44.), |ui| {
                egui::ScrollArea::horizontal()
                    .max_height(45.)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, pic) in self.queued.iter_mut().enumerate() {
                                let (area, hit) =
                                    ui.allocate_exact_size(vec2(169., 42.), Sense::click());
                                let p = ui.painter();
                                let at = area.left_center();
                                p.rect_filled(
                                    area,
                                    7.,
                                    crate::ui::mix(t.active, t.accent, 0.10 * t.hover(&hit)),
                                );
                                let size = pic.thumbnail.size_vec2();
                                let size = size * (36. / size.x).min(32. / size.y);
                                p.image(
                                    pic.thumbnail.id(),
                                    Rect::from_center_size(at + vec2(23., 0.), size),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    C::WHITE,
                                );
                                p.text(
                                    at + vec2(48., -8.),
                                    Align2::LEFT_CENTER,
                                    format!("[Image #{}]", i + 1),
                                    FontId::monospace(13.),
                                    t.text,
                                );
                                let [w, h] = pic.dimensions;
                                p.text(
                                    at + vec2(48., 9.),
                                    Align2::LEFT_CENTER,
                                    format!("{w} × {h}"),
                                    FontId::proportional(11.),
                                    t.muted,
                                );
                                if crate::ui::tool(
                                    ui,
                                    hit.id.with("remove"),
                                    Rect::from_center_size(
                                        area.right_center() - vec2(16., 0.),
                                        vec2(26., 26.),
                                    ),
                                    crate::ui::Icon::Close,
                                    tr("Remove image"),
                                    false,
                                    t,
                                )
                                .clicked()
                                {
                                    remove = Some(i);
                                }
                                if preview(&hit, pic) {
                                    pic.keep();
                                    self.copied_until = now + 1.5;
                                }
                            }
                        });
                    });
            });
            ui.vertical(|ui| {
                if ui
                    .button(tr("Insert paths"))
                    .on_hover_text("Tab / Enter")
                    .clicked()
                {
                    insert = true;
                }
                ui.weak(if now < self.copied_until {
                    tr("Path copied")
                } else {
                    "Tab  /  Enter"
                });
            });
            cancel = ui.button("Esc").on_hover_text(tr("Cancel")).clicked();
        });
        if let Some(i) = remove {
            self.queued.remove(i);
        }
        if cancel {
            self.queued.clear();
        }
        insert && self.pending()
    }
}

pub(super) fn preview(hit: &egui::Response, pic: &Picture) -> bool {
    let path = pic.file.display().to_string();
    hit.clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(360.);
            ui.image((pic.thumbnail.id(), pic.thumbnail.size_vec2()));
            let [w, h] = pic.dimensions;
            ui.strong(format!("PNG   {w} × {h}"));
            ui.add(egui::Label::new(egui::RichText::new(&path).monospace()).wrap());
            ui.weak(tr("Click to copy path"));
        });
    let click = hit.clicked() || hit.secondary_clicked();
    if click {
        hit.ctx.copy_text(path);
    }
    click
}

pub(super) fn highlight(
    hit: &egui::Response,
    painter: &egui::Painter,
    rect: Rect,
    accent: C,
    ctx: &Context,
) {
    painter.rect_filled(rect, 4., accent.gamma_multiply(0.17));
    painter.hline(
        rect.x_range(),
        rect.bottom() - 1.,
        Stroke::new(1_f32, accent),
    );
    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    if hit.clicked() || hit.secondary_clicked() {
        ctx.request_repaint();
    }
}

#[test]
fn hit_testing_uses_cells_and_ignores_invalid_numbers() {
    assert_eq!(tag_at("中 [Image #12]", 3), Some((11, 3, 14)));
    assert_eq!(tag_at("中 [Image #12]", 14), None);
    assert_eq!(tag_at("[Image #0]", 3), None);
    assert_eq!(tag_at("[Image #1] [Image #2]", 12), Some((1, 11, 21)));
}
