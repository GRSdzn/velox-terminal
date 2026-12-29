use super::*;
use crate::{diagnostics::Problem, view::LocalLink};

fn link(item: &Problem) -> LocalLink {
    LocalLink {
        path: item.path.clone(),
        position: Some((item.line, item.column)),
        reveal: false,
    }
}

impl Velox {
    pub(in crate::app) fn problem_key(&mut self, ctx: &Context) -> bool {
        if self.studio.active != Some(Action::Files) || !self.studio.problems || self.focus_mode {
            return false;
        }
        let Some(back) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key: Key::F8,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.ctrl && !modifiers.alt => Some(modifiers.shift),
                _ => None,
            })
        }) else {
            return false;
        };
        if let Some(target) = self
            .active()
            .and_then(|p| p.session.problems.step(back))
            .map(link)
        {
            self.open_local_link(ctx, target);
            return true;
        }
        false
    }

    pub(super) fn show_problems(&mut self, ui: &mut Ui, t: Theme) {
        let Some(pane) = self.active() else {
            return;
        };
        let report = &mut pane.session.problems;
        let items = &report.batch.items;
        let mut close = false;
        ui.horizontal(|ui| {
            ui.strong(tr("Build problems"));
            ui.weak(format!(
                "{}{}",
                items.len(),
                if report.batch.partial { "+" } else { "" }
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = ui.button("×").clicked();
                if ui.available_width() > 75. {
                    ui.weak("⇧ F8  /  F8");
                }
            });
        });
        if let Some((removed, added)) = report.delta {
            ui.weak(localized_format!(
                "Disappeared {removed} · New {added}",
                "Исчезло {removed} · Новых {added}",
                "Desaparecidos {removed} · Nuevos {added}"
            ));
        } else if items.is_empty() {
            ui.weak(tr("No locations found in the last command"));
        }
        if report.batch.partial {
            ui.weak(tr("Showing part of the output"));
        }
        let mut open = None;
        let height = (ui.available_height() * 0.32).clamp(48., 210.);
        let mut scroll = ScrollArea::vertical()
            .id_salt("diagnostics")
            .max_height(height);
        if std::mem::take(&mut report.reveal) {
            let y =
                report.selected.unwrap_or_default() as f32 * (26. + ui.spacing().item_spacing.y);
            scroll = scroll.vertical_scroll_offset((y - height * 0.5 + 13.).max(0.));
        }
        scroll.show_rows(ui, 26., items.len(), |ui, range| {
            for i in range {
                let item = &items[i];
                let name = item.path.file_name().unwrap_or_default().to_string_lossy();
                let color = t.readable(if item.warning { C::GOLD } else { C::LIGHT_RED });
                let title = format!(
                    "{}:{}:{}  ·  {}",
                    name, item.line, item.column, item.message
                );
                let label = egui::Label::new(RichText::new(title).color(color))
                    .truncate()
                    .sense(Sense::click())
                    .selectable(false);
                let hit = ui
                    .add_sized([ui.available_width(), 26.], label)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("{}\n{}", item.path.display(), item.message));
                if report.selected == Some(i) || hit.hovered() {
                    ui.painter()
                        .rect_filled(hit.rect, 4., color.gamma_multiply(0.13));
                }
                if hit.clicked() {
                    report.selected = Some(i);
                    open = Some(link(item));
                }
            }
        });
        ui.separator();
        if close {
            self.studio.problems = false;
        }
        if let Some(target) = open {
            self.open_local_link(ui.ctx(), target);
        }
    }
}
