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

// In the filter only, also try the English keys behind a Russian layout.
// Never translate the text typed in the shell.
fn english_keys(query: &str) -> Option<String> {
    let mut changed = false;
    let mapped = query
        .chars()
        .map(|c| {
            if let Some(i) = "йцукенгшщзхъфывапролджэячсмитьбю"
                .chars()
                .position(|v| v == c)
            {
                changed = true;
                "qwertyuiop[]asdfghjkl;'zxcvbnm,.".as_bytes()[i] as char
            } else {
                c
            }
        })
        .collect();
    changed.then_some(mapped)
}

impl Velox {
    fn actions(&self) -> Vec<Entry> {
        let mut entries: Vec<_> = Action::ALL
            .iter()
            .copied()
            .filter(|&a| a != Action::Commands && (a != Action::Complete || self.settings.hints))
            .filter(|&a| self.settings.action_enabled(a))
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

    fn completions(&mut self, ctx: &Context, query: &str) -> Vec<Entry> {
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
        // Filter against the whole bounded snapshot before limiting UI rows.
        const MAX_ROWS: usize = 96;
        let limit = if query.is_empty() {
            MAX_ROWS
        } else {
            usize::MAX
        };
        let alternate = english_keys(query);
        // A shared directory must not supply letters for every fuzzy match.
        // Keep the last path component so a filter can include a typed stem.
        let label_prefix = prompt
            .command()
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or_default();
        let mut matches: Vec<_> = crate::hints::candidates(&prompt, &pane.project, language, limit)
            .into_iter()
            .filter_map(|hint| {
                let score = if query.is_empty() {
                    0
                } else {
                    let label = format!("{}{} {}", label_prefix, hint.suffix, hint.description)
                        .to_lowercase();
                    rank(&label, query)
                        .or_else(|| rank(&label, alternate.as_deref()?).map(|n| n + 1024))?
                };
                Some((score, hint))
            })
            .collect();
        matches.sort_by_key(|(score, _)| *score);
        matches
            .into_iter()
            .take(MAX_ROWS)
            .map(|(score, hint)| Entry {
                title: format!("{}{}", prompt.command(), hint.suffix),
                detail: hint.description.into(),
                choice: Choice::Insert {
                    suffix: hint.suffix,
                    revision,
                },
                rank: score,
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
        let accept_tab = active
            && suggestions
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Tab));
        let edit = ui.put(
            box_at(
                field.left() + 36.,
                field.top() + 5.,
                field.width() - 44.,
                26.,
            ),
            egui::TextEdit::singleline(&mut self.command_query)
                .hint_text(if suggestions {
                    tr("Filter suggestions · Tab or Enter to insert")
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
            self.completions(ui.ctx(), &query)
        } else {
            self.actions()
        };
        if !suggestions && !query.is_empty() {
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
        let mut chosen = (active && (enter || accept_tab)).then_some(self.command_index);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical()
            .id_salt(("actions", suggestions))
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
                    let ink = if selected { t.accent_text } else { t.text };
                    if let Choice::Insert { suffix, .. } = &entry.choice {
                        // Right-align overflow so long common paths don't hide the actual match.
                        let p = ui.painter_at(left);
                        let font = FontId::monospace(13.);
                        let prefix = &entry.title[..entry.title.len() - suffix.len()];
                        let head = p.layout_no_wrap(prefix.into(), font.clone(), t.muted);
                        let tail = p.layout_no_wrap(suffix.clone(), font, ink);
                        let width = head.size().x + tail.size().x;
                        let x = (left.left() + 12.).min(left.right() - width - 4.);
                        let y = left.center().y - tail.size().y * 0.5;
                        let split = x + head.size().x;
                        p.galley(pos2(x, y), head, t.muted);
                        p.galley(pos2(split, y), tail, ink);
                    } else {
                        label(
                            &ui.painter_at(left),
                            rect.left_center() + vec2(12., 0.),
                            Align2::LEFT_CENTER,
                            &entry.title,
                            14.,
                            ink,
                        );
                    }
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
                    // A held Enter must never execute the command just inserted.
                    self.completion_key = if enter {
                        Some(Key::Enter)
                    } else if accept_tab {
                        Some(Key::Tab)
                    } else {
                        None
                    };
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
    assert_eq!(english_keys("пше ые").as_deref(), Some("git st"));
    assert_eq!(english_keys("ыефегы").as_deref(), Some("status"));
    assert_eq!(english_keys("git st"), None);
    assert!(rank("workspaces", "wsp").is_some());
    assert!(rank("панель", "пнл").is_some());
    assert!(rank("panes", "pan") < rank("power and tone", "pan"));
    assert!(rank("panes", "test").is_none());
}

#[test]
#[cfg(windows)]
fn powershell_can_filter_beyond_the_first_page_of_paths() {
    use std::{fs, time::Duration};
    let ctx = Context::default();
    let mut app = Velox::empty(Settings::parse("profile=PowerShell\nhints=true"));
    let mut profile = app.profiles[app.default_profile()].clone();
    profile.args = &[
        "-NoLogo",
        "-NoProfile",
        "-NoExit",
        "-Command",
        crate::config::POWERSHELL_COMPAT,
    ];
    let session = Session::open(profile, &ctx, (24, 240)).unwrap();
    app.tabs.push(Tab::single(1, Pane::new(session)));
    let pane = app.active().unwrap();
    for _ in 0..500 {
        if crate::hints::prompt(pane.session.parser.lock().unwrap().screen(), "PowerShell")
            .is_some()
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    let dir = env::current_dir()
        .unwrap()
        .join("target")
        .join(format!("paths-{}", std::process::id()));
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::create_dir(&dir).unwrap();
    let files: Vec<_> = (0..120)
        .map(|i| dir.join(format!("sample-{i:03}.txt")))
        .collect();
    for path in &files {
        fs::write(path, []).unwrap();
    }
    // No Enter. The shell should only echo the input.
    pane.send(format!("Get-Content \"{}\\sample-", dir.display()));
    let mut found = Vec::new();
    for _ in 0..250 {
        found = app.completions(&ctx, "119.txt");
        if !found.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    for path in &files {
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(&dir).unwrap();
    assert_eq!(
        found.len(),
        1,
        "{:?}",
        found.iter().map(|e| &e.title).collect::<Vec<_>>()
    );
    assert!(matches!(&found[0].choice, Choice::Insert { suffix, .. } if suffix == "119.txt\""));
}
