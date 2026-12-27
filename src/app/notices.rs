use super::*;
use crate::ui::{icon, label, mix, Icon};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

pub(super) struct Notice {
    message: String,
    expires: Instant,
    target: Option<Weak<Mutex<crate::session::Parser>>>,
}

impl Velox {
    pub(super) fn notice(&mut self, message: &str) {
        self.notice = Some(Notice {
            message: message.into(),
            expires: Instant::now() + Duration::from_secs(2),
            target: None,
        });
    }

    pub(super) fn poll_commands(&mut self, ctx: &Context) {
        let foreground = ctx.input(|i| i.focused);
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            for (j, pane) in tab.panes.iter_mut().enumerate() {
                let Some(result) = pane.session.poll_completion() else {
                    continue;
                };
                if !self.settings.notify
                    || result.elapsed.as_secs() < 10
                    || (foreground
                        && self.current == i
                        && tab.focus == j
                        && self.panel != Some(Panel::Settings))
                {
                    continue;
                }
                let seconds = result.elapsed.as_secs();
                let name = pane.label();
                let mut message = localized_format!(
                    "{name} finished in {seconds} s",
                    "{name} · завершено за {seconds} с",
                    "{name} · tarea terminada en {seconds} s"
                );
                if let Some(code) = result.code {
                    message.push_str(&format!("  ·  {code}"));
                }
                self.notice = Some(Notice {
                    message,
                    expires: Instant::now() + Duration::from_secs(6),
                    target: Some(Arc::downgrade(&pane.session.parser)),
                });
                if !foreground {
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                        egui::UserAttentionType::Informational,
                    ));
                }
            }
        }
    }

    pub(super) fn show_notice(&mut self, ctx: &Context, t: Theme) {
        let Some(notice) = &self.notice else {
            return;
        };
        let remaining = notice.expires.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(remaining);
        if !matches!(self.panel, None | Some(Panel::Settings)) {
            return;
        }
        let font = FontId::proportional(13.);
        let width = ctx
            .fonts(|f| {
                f.layout_no_wrap(notice.message.clone(), font, t.text)
                    .size()
                    .x
                    + 56.
            })
            .min(ctx.screen_rect().width() - 36.);
        let size = vec2(width, 38.);
        let at = ctx.screen_rect().right_bottom() - size - vec2(16., chrome::FOOTER + 12.);
        let clicked = egui::Area::new(egui::Id::new("notice"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .movable(false)
            .show(ctx, |ui| {
                let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                ui.painter().rect_filled(
                    r,
                    9.,
                    mix(t.active, t.accent, 0.04 + t.hover(&hit) * 0.10),
                );
                icon(
                    ui.painter(),
                    if notice.target.is_some() {
                        Icon::Commands
                    } else {
                        Icon::Check
                    },
                    r.left_center() + vec2(19., 0.),
                    t.accent_text,
                );
                label(
                    &ui.painter_at(r.shrink2(vec2(8., 0.))),
                    r.left_center() + vec2(38., 0.),
                    Align2::LEFT_CENTER,
                    &notice.message,
                    13.,
                    t.text,
                );
                hit.on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            })
            .inner;
        if clicked {
            self.follow_notice();
        }
    }

    fn follow_notice(&mut self) {
        // Look up the live session again in case a tab moved or closed.
        let Some(target) = self
            .notice
            .take()
            .and_then(|n| n.target)
            .and_then(|target| target.upgrade())
        else {
            return;
        };
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if let Some(j) = tab
                .panes
                .iter()
                .position(|p| Arc::ptr_eq(&p.session.parser, &target))
            {
                tab.focus = j;
                tab.collapsed = false;
                self.select(i);
                return;
            }
        }
    }
}

#[cfg(all(test, windows))]
#[test]
fn notification_follows_reordered_live_pane() {
    let ctx = test_context();
    let mut app = Velox::empty(Settings::parse("profile=CMD"));
    let cmd = app.default_profile();
    app.profiles[cmd].args = &["/d"];
    app.open(&ctx, cmd, None);
    app.split(&ctx, false);
    let pane = &app.tabs[0].panes[1];
    app.notice = Some(Notice {
        message: String::new(),
        expires: Instant::now(),
        target: Some(Arc::downgrade(&pane.session.parser)),
    });
    app.detach(1);
    app.select(0);
    app.follow_notice();
    assert_eq!(app.current, 1);
    assert!(app.notice.is_none());
}
