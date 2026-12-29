use super::*;
use crate::{
    i18n::tr,
    updates::{self, Failure, VERSION},
};
use std::cmp::Ordering;

fn description(ui: &mut Ui, message: &str, color: C) {
    ui.add(egui::Label::new(egui::RichText::new(message).size(13.5).color(color)).wrap());
}

// Release text is untrusted. Render a bounded excerpt as text, with simple
// headings and list markers. Links, HTML and images never trigger requests.
fn notes(ui: &mut Ui, text: &str, t: Theme) {
    if text.trim().is_empty() {
        description(ui, tr("No release notes were provided."), t.muted);
        return;
    }
    let mut remaining = 10000;
    for (i, line) in text.lines().enumerate() {
        if i >= 100 || remaining == 0 {
            description(ui, "…", t.muted);
            break;
        }
        let line = line.trim();
        if line.is_empty() || line == "---" {
            continue;
        }
        let heading = line.starts_with('#');
        let line = line.trim_start_matches('#').trim_start();
        let mut clean: String = line
            .chars()
            .take(remaining)
            .filter(|c| !c.is_control())
            .collect();
        remaining = remaining.saturating_sub(clean.chars().count());
        clean = clean.replace("**", "").replace('`', "");
        if let Some(item) = clean
            .strip_prefix("- ")
            .or_else(|| clean.strip_prefix("* "))
        {
            clean = format!("•  {item}");
        }
        ui.add_space(if heading { 14. } else { 8. });
        description(ui, &clean, if heading { t.accent_text } else { t.text });
    }
}

fn download(ui: &Ui, rect: Rect, name: &'static str, url: &str, t: Theme, primary: bool) {
    if customization::button(ui, rect, tr(name), t, primary) {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

impl Velox {
    pub(super) fn updates_ui(&mut self, ui: &mut Ui, t: Theme) {
        let state = &mut self.updates;
        let card = row(ui, 78.);
        let p = ui.painter();
        p.rect_filled(card, 10., t.panel);
        let x = card.left() + 16.;
        label(
            p,
            pos2(x, card.top() + 23.),
            Align2::LEFT_CENTER,
            tr("Installed version"),
            12.5,
            t.muted,
        );
        label(
            p,
            pos2(x, card.top() + 51.),
            Align2::LEFT_CENTER,
            format!("Velox Terminal  {VERSION}"),
            17.,
            t.text,
        );
        let check = box_at(card.right() - 210., card.center().y - 18., 196., 36.);
        let progress = self.installer.progress();
        if progress.is_some() {
            if customization::button(ui, check, tr("Cancel download"), t, false) {
                self.installer.cancel();
            }
        } else if state.checking() {
            p.rect_filled(check, 7., t.active);
            label(
                p,
                check.center(),
                Align2::CENTER_CENTER,
                tr("Checking…"),
                13.,
                t.muted,
            );
        } else if customization::button(ui, check, tr("Check for updates"), t, true) {
            self.installer.error = None;
            state.check(ui.ctx());
        }
        ui.add_space(13.);
        let (status, ink) = if state.checking() {
            (tr("Checking GitHub for a stable release…"), t.muted)
        } else if let Some(error) = state.error {
            (
                tr(match error {
                    Failure::Network => {
                        "Could not connect to GitHub. Check your connection and try again."
                    }
                    Failure::NoRelease => "No stable release is available.",
                    Failure::Invalid => "Unexpected release data. Please check the release page.",
                    Failure::Unavailable => "GitHub is temporarily unavailable. Try again later.",
                }),
                C::LIGHT_RED,
            )
        } else if let Some(release) = &state.latest {
            match release.comparison {
                Ordering::Greater => (tr("A newer version is available"), t.accent_text),
                Ordering::Equal => (tr("You’re up to date"), t.accent_text),
                Ordering::Less => (tr("Your build is newer than the latest release"), t.text),
            }
        } else {
            (
                tr("Check manually at any time. Velox does not check on startup."),
                t.muted,
            )
        };
        description(ui, status, ink);
        let release = state
            .latest
            .as_ref()
            .filter(|_| !state.checking() && state.error.is_none());
        let meta = row(ui, 40.);
        let url = if let Some(latest) = release {
            label(
                ui.painter(),
                meta.left_center(),
                Align2::LEFT_CENTER,
                format!("{}  ·  {}", tr("Latest release"), latest.tag),
                13.,
                t.muted,
            );
            latest.page()
        } else {
            label(
                ui.painter(),
                meta.left_center(),
                Align2::LEFT_CENTER,
                "GRSdzn / velox-terminal",
                13.,
                t.muted,
            );
            updates::LATEST.into()
        };
        download(
            ui,
            box_at(meta.right() - 154., meta.top() + 4., 154., 31.),
            "Open on GitHub",
            &url,
            t,
            false,
        );
        if let Some(r) = release.filter(|r| r.comparison == Ordering::Greater) {
            ui.add_space(6.);
            if let Some(percent) = progress {
                let area = row(ui, 36.);
                let caption = if percent == 100 {
                    tr("Verifying update…").to_owned()
                } else {
                    format!("{}  {percent}%", tr("Downloading…"))
                };
                ui.painter().rect_filled(area, 7., t.active);
                let bar = area.with_max_x(area.left() + area.width() * percent as f32 / 100.);
                ui.painter()
                    .rect_filled(bar, 7., t.accent.gamma_multiply(0.20));
                label(
                    ui.painter(),
                    area.center(),
                    Align2::CENTER_CENTER,
                    caption,
                    14.,
                    t.text,
                );
                description(
                    ui,
                    tr("Stay on this page. Leaving cancels the download."),
                    t.muted,
                );
                return;
            }
            if r.package.is_some() {
                description(ui, tr("Save your work first. Tabs and folders reopen in new shells. Running commands will stop."), t.text);
                ui.add_space(8.);
                let action = row(ui, 38.);
                if self.multiple_windows {
                    ui.put(
                        action,
                        egui::Label::new(tr("Close other windows before updating.")).wrap(),
                    );
                } else if customization::button(ui, action, tr("Update and restart"), t, true) {
                    self.installer.begin(r, ui.ctx());
                }
                if let Some(error) = self.installer.error {
                    ui.add_space(6.);
                    description(ui, tr(error), C::LIGHT_RED);
                }
                ui.add_space(12.);
            }
            let mut assets = [
                ("Download installer", r.setup.as_deref()),
                ("Portable ZIP", r.portable.as_deref()),
            ]
            .into_iter()
            .filter_map(|(name, url)| url.map(|link| (name, link)));
            if let Some((name, link)) = assets.next() {
                let area = row(ui, 36.);
                let mut first = area;
                if let Some((name, link)) = assets.next() {
                    first.max.x = area.center().x - 4.;
                    let mut right = area;
                    right.min.x = area.center().x + 4.;
                    download(ui, right, name, link, t, false);
                }
                download(ui, first, name, link, t, r.package.is_none());
                ui.add_space(10.);
                description(
                    ui,
                    tr("The installer and ZIP open in your browser. Close Velox before installing manually."),
                    t.muted,
                );
            } else {
                description(
                    ui,
                    tr("Open the release on GitHub for available downloads."),
                    t.muted,
                );
            }
        }
        let divider = row(ui, 30.);
        ui.painter().hline(
            divider.x_range(),
            divider.center().y,
            Stroke::new(1_f32, t.line()),
        );
        let title = row(ui, 27.);
        label(
            ui.painter(),
            title.left_center(),
            Align2::LEFT_CENTER,
            tr("What’s new"),
            16.,
            t.text,
        );
        if let Some(latest) = release.filter(|r| r.comparison != Ordering::Equal) {
            ui.add_space(8.);
            let mut selected = usize::from(state.show_published);
            choices(
                ui,
                t,
                "release-notes",
                &[
                    &format!("Velox {VERSION}"),
                    &format!("GitHub  {}", latest.tag),
                ],
                &mut selected,
            );
            state.show_published = selected == 1;
        }
        if let Some(latest) = release.filter(|_| state.show_published) {
            notes(ui, &latest.notes, t);
        } else {
            notes(ui, updates::current_notes(), t);
        }
        ui.add_space(18.);
    }
}
