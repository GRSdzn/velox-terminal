use super::*;
use crate::{i18n::tr, palette};
use customization::button;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::app) enum Swatch {
    Terminal(usize),
    InterfaceBackground,
    InterfaceAccent,
}

impl Swatch {
    fn label(self) -> &'static str {
        tr(match self {
            Self::Terminal(i) => palette::LABELS[i],
            Self::InterfaceBackground => "Velox background",
            Self::InterfaceAccent => "Interface accent",
        })
    }

    fn color(self, colors: &[C; palette::COUNT], theme: Theme) -> C {
        match self {
            Self::Terminal(i) => colors[i],
            Self::InterfaceBackground => theme.panel,
            Self::InterfaceAccent => theme.accent,
        }
    }

    fn set(self, settings: &mut Settings, color: Option<C>) {
        match self {
            Self::Terminal(i) => settings.colors.overrides[settings.colors.preset][i] = color,
            Self::InterfaceBackground => settings.interface[settings.theme].background = color,
            Self::InterfaceAccent => settings.interface[settings.theme].accent = color,
        }
    }
}

impl Velox {
    fn select_swatch(&mut self, swatch: Swatch) {
        self.swatch = swatch;
        self.hex.clear();
    }

    pub(super) fn color_editor(&mut self, ui: &mut Ui, t: Theme) {
        let current = self.swatch.color(&self.settings.colors.colors(), t);
        let id = ui.id().with(("color-editor", self.swatch));
        let card = row(ui, 174.);
        ui.painter().rect_filled(card, 10., t.panel);
        let mut editor = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(id)
                .max_rect(card.shrink(12.)),
        );
        let ui = &mut editor;
        label(
            ui.painter(),
            card.left_top() + vec2(13., 20.),
            Align2::LEFT_CENTER,
            self.swatch.label(),
            13.5,
            t.text,
        );
        ui.add_space(28.);
        let field = row(ui, 30.);
        let mut channels = [current.r(), current.g(), current.b()];
        let mut picker =
            ui.new_child(egui::UiBuilder::new().max_rect(field.with_max_x(field.left() + 42.)));
        picker.spacing_mut().interact_size = vec2(42., 28.);
        let pick = picker
            .color_edit_button_srgb(&mut channels)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tr("Choose color"));
        let p = picker.painter();
        p.rect_filled(pick.rect.expand(2.), 0., t.panel);
        let tile = pick.rect.shrink(1.);
        p.rect_filled(tile, 7., C::from_rgb(channels[0], channels[1], channels[2]));
        p.rect_stroke(
            tile,
            7.,
            Stroke::new(1_f32, mix(t.muted, t.accent, t.hover(&pick))),
            StrokeKind::Inside,
        );

        let input = field
            .with_min_x(field.left() + 50.)
            .with_max_x(field.right() - 88.);
        let hex_id = id.with("hex");
        ui.visuals_mut().extreme_bg_color = t.active;
        if !ui.memory(|m| m.has_focus(hex_id)) {
            self.hex = palette::hex(current);
        }
        let edit = ui.put(
            input,
            egui::TextEdit::singleline(&mut self.hex)
                .id(hex_id)
                .char_limit(7)
                .font(FontId::monospace(13.))
                .margin(egui::Margin::symmetric(8, 6)),
        );
        // A press gives the field focus, but egui places the caret again on
        // release. Select the value on the first click only.
        let gained = edit.gained_focus();
        if edit.is_pointer_button_down_on() && gained {
            ui.data_mut(|d| d.insert_temp(hex_id, true));
        }
        let first_click = !edit.is_pointer_button_down_on()
            && ui.data_mut(|d| d.remove_temp::<bool>(hex_id).unwrap_or_default())
            && edit.clicked();
        if gained || first_click {
            use egui::text::{CCursor, CCursorRange};
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), hex_id) {
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(self.hex.chars().count()),
                )));
                state.store(ui.ctx(), hex_id);
            }
        }
        if let Some(color) = palette::parse(&self.hex) {
            if edit.changed() {
                channels = [color.r(), color.g(), color.b()];
            }
        } else if edit.has_focus() {
            ui.painter().rect_stroke(
                edit.rect,
                8.,
                Stroke::new(1_f32, C::LIGHT_RED),
                StrokeKind::Inside,
            );
        }
        let reset = button(
            ui,
            box_at(field.right() - 80., field.top(), 80., 28.),
            tr("Reset"),
            t,
            false,
        );
        ui.add_space(6.);
        for (i, ch) in channels.iter_mut().enumerate() {
            let line = row(ui, 28.);
            label(
                ui.painter(),
                line.left_center() + vec2(2., 0.),
                Align2::LEFT_CENTER,
                ["R", "G", "B"][i],
                12.5,
                t.text,
            );
            ui.spacing_mut().slider_width = line.width() - 86.;
            ui.put(
                line.with_min_x(line.left() + 22.),
                egui::Slider::new(ch, 0..=255),
            );
        }
        let next = C::from_rgb(channels[0], channels[1], channels[2]);
        if reset || current != next {
            self.swatch
                .set(&mut self.settings, (!reset).then_some(next));
            self.save_soon(ui.ctx());
            ui.ctx().request_repaint();
        }
    }

    fn color_pair(
        &mut self,
        ui: &mut Ui,
        t: Theme,
        pair: [Swatch; 2],
        colors: &[C; palette::COUNT],
        large: bool,
    ) {
        let line = row(ui, if large { 58. } else { 33. });
        let width = (line.width() - 8.) / 2.;
        let hits: [_; 2] = std::array::from_fn(|i| {
            let swatch = pair[i];
            let b = box_at(
                line.left() + i as f32 * (width + 8.),
                line.top(),
                width,
                line.height() - 3.,
            );
            let hit = ui
                .interact(b, ui.id().with(("color", swatch)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.clicked() {
                self.select_swatch(swatch);
            }
            hit
        });
        for (swatch, hit) in pair.into_iter().zip(hits) {
            let b = hit.rect;
            let selected = self.swatch == swatch;
            let color = swatch.color(colors, t);
            let p = ui.painter_at(b);
            let hover = t.hover(&hit);
            if large {
                p.rect_filled(b, 9., mix(t.panel, t.active, hover * 0.45));
                p.rect_stroke(
                    b,
                    9.,
                    Stroke::new(
                        if selected { 1.5_f32 } else { 1. },
                        if selected {
                            t.accent_text
                        } else {
                            mix(t.line(), t.muted, hover)
                        },
                    ),
                    StrokeKind::Inside,
                );
            } else {
                let fill = if selected {
                    mix(t.active, t.accent, 0.10)
                } else {
                    t.active.gamma_multiply(hover)
                };
                p.rect_filled(b, 7., fill);
            }
            let side = if large { 31. } else { 17. };
            let radius = if large { 7. } else { 4. };
            let tile = Rect::from_center_size(
                b.left_center() + vec2(if large { 27. } else { 15. }, 0.),
                vec2(side, side),
            );
            p.rect_filled(tile, radius, color);
            p.rect_stroke(
                tile,
                radius,
                Stroke::new(1_f32, t.muted.gamma_multiply(0.65)),
                StrokeKind::Inside,
            );
            let at = tile.right_center() + vec2(if large { 10. } else { 7. }, 0.);
            label(
                &p,
                at - vec2(0., if large { 9. } else { 0. }),
                Align2::LEFT_CENTER,
                swatch.label(),
                12.5,
                t.text,
            );
            if large {
                p.text(
                    at + vec2(0., 10.),
                    Align2::LEFT_CENTER,
                    palette::hex(color),
                    FontId::monospace(12.),
                    t.muted,
                );
            }
        }
    }

    pub(super) fn palette_ui(&mut self, ui: &mut Ui, t: Theme, side_editor: bool) {
        use Swatch::{InterfaceAccent, InterfaceBackground, Terminal};
        let colors = self.settings.colors.colors();
        self.color_pair(
            ui,
            t,
            [Terminal(palette::BACKGROUND), InterfaceBackground],
            &colors,
            true,
        );
        self.color_pair(
            ui,
            t,
            [Terminal(palette::ACCENT), InterfaceAccent],
            &colors,
            false,
        );
        if !side_editor {
            ui.add_space(6.);
            self.color_editor(ui, t);
        }
        caption(ui, tr("Terminal palette"), t);
        let mut changed = choices(
            ui,
            t,
            "palette",
            &palette::NAMES.map(tr),
            &mut self.settings.colors.preset,
        );
        if changed {
            self.hex.clear();
        }
        ui.add_space(6.);
        for [left, right] in [
            [palette::TEXT, palette::CURSOR],
            [palette::SELECTION, palette::PROMPT],
            [palette::COMMAND, palette::OPTION],
            [palette::ARGUMENT, palette::OPERATOR],
        ] {
            self.color_pair(ui, t, [Terminal(left), Terminal(right)], &colors, false);
        }
        caption(ui, tr("ANSI · regular and bright colors"), t);
        for j in 0..2 {
            let line = row(ui, 31.);
            let step = line.width() / 8.;
            for col in 0..8 {
                let i = j * 8 + col;
                let b = box_at(line.left() + step * col as f32, line.top(), step, 31.).shrink(3.);
                let hit = ui
                    .interact(b, ui.id().with(("ansi", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(Terminal(i).label());
                if hit.clicked() {
                    self.select_swatch(Terminal(i));
                }
                ui.painter().rect_filled(b, 5., colors[i]);
                if self.swatch == Terminal(i) || hit.hovered() {
                    ui.painter().rect_stroke(
                        b.expand(2.),
                        6.,
                        Stroke::new(1.5_f32, t.text),
                        StrokeKind::Inside,
                    );
                }
            }
        }
        ui.add_space(6.);
        changed |= customization::switch(
            ui,
            t,
            tr("Highlight prompt path in PowerShell and CMD"),
            &mut self.settings.color_prompt,
        );
        ui.add_space(6.);
        let import = row(ui, 32.);
        let title = if self.settings.colors.overrides[palette::CUSTOM]
            .iter()
            .any(Option::is_some)
        {
            tr("Replace custom palette from JSON…")
        } else {
            tr("Import palette from JSON…")
        };
        if button(ui, import, title, t, false) {
            self.window.dialog = Some(crate::window::Dialog::Theme);
        }
        if let Some(err) = self.window.theme_error {
            ui.colored_label(C::LIGHT_RED, err);
        }
        ui.add_space(6.);
        let reset = row(ui, 32.);
        if button(ui, reset, tr("Reset current palette"), t, false) {
            self.settings.colors.overrides[self.settings.colors.preset] = [None; palette::COUNT];
            self.hex.clear();
            changed = true;
        }
        if changed {
            self.save_soon(ui.ctx());
            ui.ctx().request_repaint();
        }
    }
}
