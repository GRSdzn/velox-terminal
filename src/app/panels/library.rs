use super::*;
use crate::i18n::tr;
use customization::{button, switch};

impl Velox {
    pub(super) fn library_ui(&mut self, ui: &mut Ui, r: Rect, t: Theme, active: bool) {
        let left = r.left() + 20.;
        let top = r.top();
        let width = r.width() - 40.;
        icon(
            ui.painter(),
            Icon::Folder,
            pos2(left + 10., top + 28.),
            t.accent_text,
        );
        label(
            ui.painter(),
            pos2(left + 32., top + 28.),
            Align2::LEFT_CENTER,
            tr("Workspaces"),
            19.,
            t.text,
        );
        if tool(
            ui,
            ui.id().with("close"),
            box_at(r.right() - 45., top + 12., 30., 30.),
            Icon::Close,
            tr("Close   Esc"),
            false,
            t,
        )
        .clicked()
        {
            self.panel = None;
        }
        let bounds = box_at(left, top + 54., width, r.height() - 68.);
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
        egui::ScrollArea::vertical()
            .id_salt("library")
            .auto_shrink(false)
            .show(&mut body, |ui| self.library_body(ui, t, active));
    }

    fn library_body(&mut self, ui: &mut Ui, t: Theme, active: bool) {
        let field = row(ui, 36.);
        let edit = ui.put(
            box_at(field.left(), field.top(), field.width() - 125., 36.),
            egui::TextEdit::singleline(&mut self.spaces.name)
                .hint_text(tr("Name this layout"))
                .font(FontId::proportional(14.))
                .margin(egui::Margin::symmetric(10, 8))
                .char_limit(64),
        );
        if active && self.spaces.deleting.is_none() {
            edit.request_focus();
        }
        let name = self.spaces.name.trim().to_owned();
        let exists = self.spaces.saved.contains_key(&name);
        let save = button(
            ui,
            box_at(field.right() - 115., field.top(), 115., 36.),
            if exists { tr("Replace") } else { tr("Save") },
            t,
            !name.is_empty(),
        );
        if !name.is_empty()
            && active
            && (save || !exists && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            self.save_space(name, false);
        }
        ui.add_space(9.);
        let mut enabled = self.settings.restore_session;
        if switch(ui, t, tr("Restore session on launch"), &mut enabled) {
            self.set_restore(ui.ctx(), enabled);
        }
        ui.add_space(6.);
        ui.label(
            egui::RichText::new(tr(
                "Opens new tabs with saved profiles and folders. Commands are never replayed.",
            ))
            .size(12.5)
            .color(t.muted),
        );
        ui.add_space(12.);
        let at = ui.cursor().min;
        ui.painter().hline(
            at.x..=at.x + ui.available_width(),
            at.y,
            Stroke::new(1_f32, t.line()),
        );
        ui.add_space(8.);
        if self.spaces.saved.is_empty() {
            caption(ui, tr("Save the current layout to return to it later"), t);
        }
        let mut launch = None;
        let mut remove = None;
        for (name, snapshot) in &self.spaces.saved {
            let r = row(ui, 54.);
            let delete = self.spaces.deleting.as_ref() == Some(name);
            let body = box_at(
                r.left(),
                r.top(),
                r.width() - if delete { 142. } else { 38. },
                r.height(),
            );
            let hit = item(ui, ui.id().with(("workspace", name)), body, false, t);
            let p = ui.painter_at(body);
            icon(
                &p,
                Icon::Stack,
                body.left_center() + vec2(16., 0.),
                t.accent_text,
            );
            label(
                &p,
                body.left_top() + vec2(36., 16.),
                Align2::LEFT_CENTER,
                name,
                14.5,
                t.text,
            );
            let (tabs, panes) = snapshot.counts();
            label(
                &p,
                body.left_top() + vec2(36., 36.),
                Align2::LEFT_CENTER,
                localized_format!(
                    "Tabs  {tabs}     ·     Panes  {panes}",
                    "Вкладки  {tabs}     ·     Панели  {panes}",
                    "Pestañas  {tabs}     ·     Paneles  {panes}"
                ),
                12.,
                t.muted,
            );
            if hit.on_hover_text(name).clicked() && !delete {
                launch = Some(snapshot.clone());
            }
            if delete
                && button(
                    ui,
                    box_at(r.right() - 135., r.top() + 10., 95., 34.),
                    tr("Delete"),
                    t,
                    true,
                )
            {
                remove = Some(name.clone());
            }
            if tool(
                ui,
                ui.id().with(("delete", name)),
                box_at(r.right() - 34., r.top() + 10., 32., 32.),
                Icon::Close,
                if delete { tr("Cancel") } else { tr("Delete") },
                false,
                t,
            )
            .clicked()
            {
                self.spaces.deleting = (!delete).then(|| name.clone());
            }
        }
        if let Some(name) = remove {
            self.save_space(name, true);
        }
        if let Some(layout) = launch {
            self.launch_workspace(ui.ctx(), layout, false);
        }
    }
}
