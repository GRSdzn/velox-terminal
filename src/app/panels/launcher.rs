use super::*;
use crate::i18n::tr;

enum Choice {
    Action(Action),
    Tab(usize, usize),
    Insert { suffix: String, revision: u64 },
}

struct Entry {
    title: String,
    detail: String,
    choice: Choice,
    rank: usize,
}

// Prefer literal words, then compact subsequences such as "wsp" in "workspaces".
fn rank(label: &str, query: &str) -> Option<usize> {
    let mut score = 0;
    for word in query.split_whitespace() {
        if let Some(at) = label.find(word) {
            score += at;
        } else {
            let mut chars = label.chars();
            score += 256;
            for c in word.chars() {
                score += chars.position(|x| x == c)?;
            }
        }
    }
    Some(score)
}

impl Velox {
    fn actions(&self) -> Vec<Entry> {
        let mut entries: Vec<_> = Action::ALL
            .iter()
            .copied()
            .filter(|&a| a != Action::Commands && (a != Action::Complete || self.settings.hints))
            .map(|a| Entry {
                title: a.label().into(),
                detail: self.settings.keys.display(a),
                choice: Choice::Action(a),
                rank: 0,
            })
            .collect();
        for (index, (slot, member)) in self.sessions().enumerate() {
            entries.push(Entry {
                title: self.session_caption(slot, member),
                detail: format!("{}  {}", tr("Switch to tab"), index + 1),
                choice: Choice::Tab(slot, member),
                rank: 0,
            });
        }
        entries
    }

    fn completions(&mut self, ctx: &Context) -> Vec<Entry> {
        let language = self.settings.hints_locale();
        let Some(pane) = self.active() else {
            return Vec::new();
        };
        let revision = pane.session.revision();
        let prompt = crate::hints::prompt(
            pane.session.parser.lock().unwrap().screen(),
            pane.session.profile.name,
        );
        let Some(prompt) = prompt else {
            return Vec::new();
        };
        pane.project.refresh(&prompt, ctx);
        crate::hints::candidates(&prompt, &pane.project, language, 64)
            .into_iter()
            .map(|hint| Entry {
                title: format!("{}{}", prompt.prefix, hint.suffix),
                detail: hint.description.into(),
                choice: Choice::Insert {
                    suffix: hint.suffix,
                    revision,
                },
                rank: 0,
            })
            .collect()
    }

    pub(super) fn commands_ui(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        t: Theme,
        active: bool,
        suggestions: bool,
    ) {
        let field = box_at(r.left() + 10., r.top() + 10., r.width() - 52., 36.);
        ui.painter().rect_filled(field, 7., t.base);
        icon(
            ui.painter(),
            Icon::Commands,
            field.left_center() + vec2(18., 0.),
            t.accent_text,
        );
        let edit = ui.put(
            box_at(
                field.left() + 36.,
                field.top() + 5.,
                field.width() - 44.,
                26.,
            ),
            egui::TextEdit::singleline(&mut self.command_query)
                .hint_text(if suggestions {
                    tr("Filter suggestions · Enter to insert")
                } else {
                    tr("Find an action, shortcut or tab")
                })
                .char_limit(128)
                .font(FontId::proportional(14.))
                .text_color(t.text)
                .frame(false),
        );
        if active {
            edit.request_focus();
        }
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 39., r.top() + 12., 32., 32.),
            Icon::Close,
            crate::i18n::tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
            return;
        }
        let query = self.command_query.trim().to_lowercase();
        let mut commands = if suggestions {
            self.completions(ui.ctx())
        } else {
            self.actions()
        };
        if !query.is_empty() {
            commands.retain_mut(|entry| {
                let value = format!("{} {}", entry.title, entry.detail).to_lowercase();
                if let Some(rank) = rank(&value, &query) {
                    entry.rank = rank;
                    true
                } else {
                    false
                }
            });
            commands.sort_by_key(|entry| entry.rank);
        }
        let rows = commands.len().clamp(1, 9);
        if active && rows != self.command_rows {
            self.command_rows = rows;
            ui.ctx().request_repaint();
        }
        let list = box_at(
            r.left() + 10.,
            r.top() + 55.,
            r.width() - 20.,
            r.height() - 66.,
        );
        if commands.is_empty() {
            label(
                ui.painter(),
                list.center(),
                Align2::CENTER_CENTER,
                crate::i18n::tr("No results"),
                14.,
                t.muted,
            );
            return;
        }
        let n = commands.len();
        let (up, down, enter) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::Enter),
            )
        });
        if edit.changed() {
            self.command_index = 0;
        }
        self.command_index = (self.command_index + n + down as usize - up as usize) % n;
        let mut chosen = (active && enter).then_some(self.command_index);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical()
            .id_salt("actions")
            .auto_shrink(false)
            .show(&mut body, |ui| {
                for (i, entry) in commands.iter().enumerate() {
                    let rect = row(ui, 35.);
                    let selected = i == self.command_index;
                    let hit = item(ui, ui.id().with(("option", i)), rect, selected, t);
                    if selected && (up || down || edit.changed() || edit.gained_focus()) {
                        hit.scroll_to_me(None);
                    }
                    let width = ui
                        .painter()
                        .layout_no_wrap(entry.detail.clone(), FontId::proportional(12.), t.muted)
                        .size()
                        .x
                        .min(rect.width() * 0.48);
                    let split = rect.right() - width - 26.;
                    let mut left = rect;
                    left.max.x = split;
                    let mut right = rect;
                    right.min.x = split;
                    label(
                        &ui.painter_at(left),
                        rect.left_center() + vec2(12., 0.),
                        Align2::LEFT_CENTER,
                        &entry.title,
                        14.,
                        if selected { t.accent_text } else { t.text },
                    );
                    label(
                        &ui.painter_at(right),
                        rect.right_center() - vec2(15., 0.),
                        Align2::RIGHT_CENTER,
                        &entry.detail,
                        12.,
                        t.muted,
                    );
                    if hit.on_hover_text(&entry.title).clicked() {
                        chosen = Some(i);
                    }
                }
            });
        if let Some(index) = chosen {
            edit.surrender_focus();
            self.panel = None;
            match commands.swap_remove(index).choice {
                Choice::Action(action) => self.perform(ui.ctx(), action, None),
                Choice::Tab(slot, member) => self.select_session(slot, member),
                Choice::Insert { suffix, revision } => {
                    if let Some(pane) = self.active() {
                        if pane.session.revision() == revision {
                            pane.send(suffix);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn literal_results_beat_fuzzy_subsequences() {
    assert!(rank("workspaces", "wsp").is_some());
    assert!(rank("панель", "пнл").is_some());
    assert!(rank("panes", "pan") < rank("power and tone", "pan"));
    assert!(rank("panes", "test").is_none());
}
