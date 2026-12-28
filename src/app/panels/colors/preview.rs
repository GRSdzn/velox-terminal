use super::*;
use Swatch::{InterfaceAccent, InterfaceBackground, Terminal};

// Use a single click target for the whole sample. More specific areas (the
// caret, a selected word) take priority over the line and its background.
struct Sample {
    p: egui::Painter,
    r: Rect,
    regions: Vec<(Rect, Swatch)>,
}

impl Sample {
    fn terminal(&mut self, colors: [C; palette::COUNT], background: C) {
        use palette::*;
        let r = self.r;
        let p = &self.p;
        let left = r.left() + 14.;
        let short = r.height() < 150.;
        let step = if short { 20. } else { 24. };
        let top = r.top() + if short { 15. } else { 21. };
        let size = ((r.width() - 28.) / 18.).clamp(12., if short { 14. } else { 16. });
        p.rect_filled(r, 10., background);
        self.regions.push((r, Terminal(BACKGROUND)));

        let mut x = left;
        for (text, index) in [
            (r"D:\dev>", PROMPT),
            (" git", COMMAND),
            (" log", ARGUMENT),
            (" -1", OPTION),
            (" main", ARGUMENT),
            (" |", OPERATOR),
            (" cat", COMMAND),
        ] {
            let b = p.text(
                pos2(x, top),
                Align2::LEFT_CENTER,
                text,
                FontId::monospace(size),
                colors[index],
            );
            // Adjacent tokens share the inter-word gap. Center each outline
            // on its word so that it does not touch the previous token.
            let shift = if text.starts_with(' ') {
                size * 0.24
            } else {
                0.
            };
            self.regions.push((
                b.translate(vec2(shift, 0.)).expand2(vec2(0., 1.)),
                Terminal(index),
            ));
            x = b.right();
        }
        let line = p.text(
            pos2(left, top + step),
            Align2::LEFT_CENTER,
            "a72de91  Update",
            FontId::monospace(size),
            colors[TEXT],
        );
        self.regions.push((line, Terminal(TEXT)));
        let selection_ink = crate::ui::ink(colors[SELECTION]);
        let file = p.layout_no_wrap("README.md".into(), FontId::monospace(size), selection_ink);
        let selection = Rect::from_center_size(
            line.right_center() + vec2(11. + file.size().x / 2., 0.),
            file.size(),
        );
        p.rect_filled(selection.expand2(vec2(2., 1.)), 2., colors[SELECTION]);
        p.galley(selection.min, file, selection_ink);
        self.regions
            .push((selection.expand(2.), Terminal(SELECTION)));

        let link = p.text(
            pos2(left, top + step * 2.),
            Align2::LEFT_CENTER,
            "https://github.com",
            FontId::monospace(size),
            colors[ACCENT],
        );
        p.hline(
            link.x_range(),
            link.bottom(),
            Stroke::new(1_f32, colors[ACCENT]),
        );
        self.regions.push((link.expand(2.), Terminal(ACCENT)));
        let line = box_at(r.left() + 1., top + step * 2.5 + 2., r.width() - 2., step);
        p.rect_filled(line, 0., colors[ACCENT].gamma_multiply(0.065));
        self.regions.push((line, Terminal(ACCENT)));
        let prompt = p.text(
            pos2(left, line.center().y),
            Align2::LEFT_CENTER,
            r"D:\dev>",
            FontId::monospace(size),
            colors[PROMPT],
        );
        self.regions.push((prompt, Terminal(PROMPT)));
        let caret = box_at(prompt.right() + 9., line.top() + 3., 3., 18.);
        p.rect_filled(caret, 1., colors[CURSOR]);
        self.regions
            .push((caret.expand2(vec2(8., 3.)), Terminal(CURSOR)));

        let w = (r.width() - 24.) / 16.;
        for (i, color) in colors[..16].iter().enumerate() {
            let cell = box_at(left - 2. + i as f32 * w, r.bottom() - 29., w, 16.);
            p.rect_filled(cell.shrink2(vec2(1.5, 0.)), 4., *color);
            self.regions.push((cell, Terminal(i)));
        }
    }

    fn interface(&mut self, t: Theme) {
        let p = &self.p;
        let r = self.r;
        p.rect_filled(r, 10., t.panel);
        self.regions.push((r, InterfaceBackground));
        let short = r.height() < 150.;
        let tab = box_at(
            r.left() + 10.,
            r.top() + if short { 6. } else { 10. },
            119.,
            29.,
        );
        p.rect_filled(tab, 7., mix(t.active, t.accent, 0.06));
        icon(
            p,
            Icon::Commands,
            tab.left_center() + vec2(16., 0.),
            t.accent_text,
        );
        label(
            p,
            tab.left_center() + vec2(32., 0.),
            Align2::LEFT_CENTER,
            "PowerShell",
            13.,
            t.text,
        );
        p.rect_filled(
            box_at(tab.center().x - 12., tab.bottom() - 2., 24., 2.),
            1.,
            t.accent_text,
        );
        self.regions.push((tab, InterfaceAccent));
        icon(p, Icon::Plus, tab.right_center() + vec2(21., 0.), t.muted);
        icon(
            p,
            Icon::More,
            pos2(r.right() - 54., tab.center().y),
            t.muted,
        );
        icon(
            p,
            Icon::Gear,
            pos2(r.right() - 23., tab.center().y),
            t.muted,
        );
        let b = if short {
            r.shrink(8.).with_min_y(tab.bottom() + 9.)
        } else {
            p.hline(r.x_range(), tab.bottom() + 9., Stroke::new(1_f32, t.line()));
            r.shrink(12.).with_min_y(tab.bottom() + 21.)
        };
        p.rect_filled(b, 7., t.surface());
        let y = b.top() + if short { 18. } else { 23. };
        label(
            p,
            pos2(b.left() + 12., y),
            Align2::LEFT_CENTER,
            tr("Smooth transitions"),
            13.,
            t.text,
        );
        let switch = box_at(b.right() - 51., y - 10., 38., 20.);
        p.rect_filled(switch, 10., t.accent);
        p.circle_filled(switch.right_center() - vec2(11., 0.), 7., t.on_accent());
        self.regions.push((switch.expand(3.), InterfaceAccent));
        let button = box_at(
            b.left() + 12.,
            b.bottom() - if short { 33. } else { 38. },
            126.,
            if short { 25. } else { 28. },
        );
        p.rect_filled(button, 7., t.accent);
        label(
            p,
            button.center(),
            Align2::CENTER_CENTER,
            tr("New tab"),
            13.,
            t.on_accent(),
        );
        self.regions.push((button, InterfaceAccent));
    }
}

impl Velox {
    pub(in crate::app::panels) fn colors_preview(&mut self, ui: &Ui, r: Rect, t: Theme) {
        let mut sample = Sample {
            p: ui.painter_at(r.expand(2.)),
            r,
            regions: Vec::with_capacity(32),
        };
        if self.swatch.interface() {
            sample.interface(self.target_theme());
        } else {
            let colors = self.settings.colors.colors();
            let bg = if self.window.alpha_unavailable {
                colors[palette::BACKGROUND]
            } else {
                self.settings
                    .background(colors[palette::BACKGROUND], ui.input(|i| i.focused))
            };
            sample.terminal(colors, bg);
        }
        let hit = ui
            .interact(r, ui.id().with("colors-preview"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let hover = hit
            .hover_pos()
            .and_then(|pos| sample.regions.iter().rev().find(|(b, _)| b.contains(pos)))
            .copied();
        if let Some((_, key)) = hover {
            if hit.clicked() {
                self.select_swatch(key);
                ui.ctx().request_repaint();
            }
            hit.on_hover_text(key.label());
        }
        let p = &sample.p;
        p.rect_stroke(r, 10., Stroke::new(1_f32, t.line()), StrokeKind::Inside);
        for (b, key) in sample.regions {
            if key != self.swatch && !hover.is_some_and(|(_, over)| over == key) {
                continue;
            }
            let ink = if key == self.swatch {
                t.accent_text
            } else {
                t.muted
            };
            let (rect, radius) = if b == r { (r, 10.) } else { (b.expand(1.), 4.) };
            p.rect_stroke(rect, radius, Stroke::new(1_f32, ink), StrokeKind::Outside);
        }
    }
}
