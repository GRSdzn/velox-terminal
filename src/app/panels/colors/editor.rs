use super::*;

const DARK: [u32; 8] = [
    0x111111, 0x272727, 0x1B2230, 0x1F1831, 0x11292C, 0x301E24, 0x364255, 0xF5F6F9,
];
const BRIGHT: [u32; 8] = [
    0xD4D4D4, 0xFF889F, 0xFFB36B, 0xF7DA84, 0x95E69E, 0x62E2BE, 0x94BCFF, 0xCDB1FF,
];

impl Velox {
    pub(in crate::app::panels) fn color_editor(
        &mut self,
        ui: &mut Ui,
        t: Theme,
        compact: bool,
    ) -> Rect {
        // Theme transitions may still be animating. Always edit the actual stored color.
        let current = self
            .swatch
            .color(&self.settings.colors.colors(), self.target_theme());
        let id = ui.id().with(("color-editor", self.swatch));
        let card = row(ui, if compact { 176. } else { 232. });
        let p = ui.painter_at(card);
        p.rect_filled(card, 10., t.panel);
        p.rect_stroke(card, 10., Stroke::new(1_f32, t.line()), StrokeKind::Inside);
        let mut editor = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(id)
                .max_rect(card.shrink(14.)),
        );
        let ui = &mut editor;
        let left = card.left() + 14.;
        label(
            &p,
            pos2(left, card.top() + 23.),
            Align2::LEFT_CENTER,
            self.swatch.label(),
            14.5,
            t.text,
        );
        let reset = button(
            ui,
            box_at(card.right() - 92., card.top() + 9., 78., 27.),
            tr("Reset"),
            t,
            false,
        );
        let description = p.layout(
            self.swatch.description().into(),
            FontId::proportional(12.5),
            t.muted,
            card.width() - 27.,
        );
        p.galley(pos2(left, card.top() + 40.), description, t.muted);

        ui.add_space(62.);
        let field = row(ui, 32.);
        let picked =
            super::picker::button_color(ui, t, field.with_max_x(left + 60.), self.swatch, current);
        let mut channels = [picked.r(), picked.g(), picked.b()];
        label(
            &p,
            field.left_center() + vec2(74., 0.),
            Align2::LEFT_CENTER,
            "HEX",
            12.,
            t.muted,
        );
        let input = field.with_min_x(left + 106.);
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

        ui.add_space(8.);
        let chips = row(ui, 22.);
        // A sample always illustrates the palette. Make it clear when the
        // corresponding highlighting is disabled in actual shell sessions.
        let disabled = match self.swatch {
            Swatch::Terminal(palette::PROMPT) if !self.settings.color_prompt => Some((
                tr("Enable prompt highlighting"),
                &mut self.settings.color_prompt,
            )),
            Swatch::Terminal(palette::COMMAND..=palette::OPERATOR) if !self.settings.syntax => {
                Some((tr("Enable command highlighting"), &mut self.settings.syntax))
            }
            _ => None,
        };
        if let Some((title, enabled)) = disabled {
            if button(ui, chips, title, t, true) {
                *enabled = true;
                self.save_soon(ui.ctx());
            }
        } else {
            let step = (chips.width() + 6.) / 8.;
            let background = matches!(
                self.swatch,
                Swatch::Terminal(palette::BACKGROUND) | Swatch::InterfaceBackground
            );
            let options = if background { DARK } else { BRIGHT };
            for (i, value) in options.into_iter().enumerate() {
                let color = palette::rgb(value);
                let b = box_at(
                    chips.left() + i as f32 * step,
                    chips.top(),
                    step - 6.,
                    chips.height(),
                );
                let hit = ui
                    .interact(b, id.with(i), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(palette::hex(color));
                p.rect_filled(b, 6., color);
                p.rect_stroke(
                    b,
                    6.,
                    Stroke::new(1_f32, t.muted.gamma_multiply(0.5)),
                    StrokeKind::Inside,
                );
                if hit.hovered() || color == current {
                    p.rect_stroke(
                        b.expand(2.),
                        7.,
                        Stroke::new(1.5_f32, t.text),
                        StrokeKind::Inside,
                    );
                }
                if hit.clicked() {
                    channels = [color.r(), color.g(), color.b()];
                }
            }
        }
        ui.add_space(4.);
        let line = row(ui, 28.);
        for (i, ch) in channels.iter_mut().enumerate() {
            let line = if compact {
                let stride = line.width() / 3.;
                box_at(
                    line.left() + stride * i as f32,
                    line.top(),
                    stride,
                    line.height(),
                )
            } else if i > 0 {
                row(ui, 28.)
            } else {
                line
            };
            label(
                ui.painter(),
                line.left_center() + vec2(2., 0.),
                Align2::LEFT_CENTER,
                ["R", "G", "B"][i],
                12.5,
                t.readable([C::LIGHT_RED, C::LIGHT_GREEN, C::LIGHT_BLUE][i]),
            );
            let field = line.with_min_x(line.left() + 20.);
            if compact {
                let field = if i < 2 {
                    field.with_max_x(field.right() - 10.)
                } else {
                    field
                };
                ui.put(field, egui::DragValue::new(ch).range(0..=255));
            } else {
                ui.spacing_mut().slider_width = line.width() - 63.;
                ui.put(field, egui::Slider::new(ch, 0..=255));
            }
        }
        let next = C::from_rgb(channels[0], channels[1], channels[2]);
        if reset || current != next {
            self.swatch
                .set(&mut self.settings, (!reset).then_some(next));
            self.save_soon(ui.ctx());
            ui.ctx().request_repaint();
        }
        card
    }
}
