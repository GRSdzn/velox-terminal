use super::*;
use crate::{
    i18n::tr,
    view::{Target, Targets},
};

impl Velox {
    pub(super) fn start_targets(&mut self, ctx: &Context) {
        let Some(pane) = self.active() else {
            return;
        };
        pane.targets = Targets::new(&pane.session);
        if pane.targets.is_none() {
            self.notice(tr("No visible links"));
        } else {
            self.notice(tr("Letter to open · Ctrl to copy · Shift to insert · Esc"));
        }
        ctx.request_repaint();
    }

    pub(super) fn target_key(&mut self, ctx: &Context) -> bool {
        let Some(pane) = self.active() else {
            return false;
        };
        let Some(targets) = &mut pane.targets else {
            return false;
        };
        if !targets.valid(&pane.session)
            || ctx.input(|i| !i.focused || i.pointer.any_pressed() || i.key_pressed(Key::Escape))
        {
            pane.targets = None;
            self.notice = None;
            return true;
        }
        let target = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key,
                    physical_key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } => targets.choose(physical_key.unwrap_or(*key).name(), *modifiers),
                _ => None,
            })
        });
        let Some(target) = target else {
            return true;
        };
        // Opening an editor can focus its TextEdit later in this same frame.
        ctx.input_mut(|input| {
            input.events.retain(|e| {
                !matches!(
                    e,
                    Event::Text(_)
                        | Event::Paste(_)
                        | Event::Copy
                        | Event::Cut
                        | Event::Key { pressed: true, .. }
                )
            })
        });
        pane.targets = None;
        self.notice = None;
        match target {
            Target::Url(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Target::File(link) => self.open_local_link(ctx, link),
            Target::Paste(text) => self.paste(&text),
            Target::Commit(hash) if self.settings.git_panel && self.open_commit(ctx, &hash) => (),
            Target::Commit(text) | Target::Copy(text) => {
                ctx.copy_text(text);
                self.notice(tr("Copied"));
            }
        }
        true
    }
}
