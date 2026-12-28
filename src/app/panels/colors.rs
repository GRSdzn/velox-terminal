use super::*;
use crate::{i18n::tr, palette};
use customization::button;

mod editor;
mod picker;
mod preview;
pub(super) use picker::dismiss as dismiss_picker;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::app) enum Swatch {
    Terminal(usize),
    InterfaceBackground,
    InterfaceAccent,
}

impl Swatch {
    // Search changes the editing target, never a saved theme or palette.
    pub(super) fn find(query: &str) -> Option<Self> {
        let matches = |key: &'static str| {
            super::preferences::contains(key, query) || super::preferences::contains(tr(key), query)
        };
        if query.is_empty() {
            return None;
        }
        if matches("Terminal background") {
            return Some(Self::Terminal(palette::BACKGROUND));
        }
        if matches("Interface accent") {
            return Some(Self::InterfaceAccent);
        }
        if [
            "Velox background",
            "Interface background",
            "Interface theme",
            "Velox interface",
        ]
        .into_iter()
        .chain(palette::INTERFACES)
        .any(matches)
        {
            return Some(Self::InterfaceBackground);
        }
        if matches("Links and highlights") {
            return Some(Self::Terminal(palette::ACCENT));
        }
        if matches("Editor background")
            || matches("Terminal area")
            || matches("Terminal palette")
            || matches("Color scheme")
            || palette::NAMES.into_iter().any(matches)
        {
            return Some(Self::Terminal(palette::BACKGROUND));
        }
        (palette::TEXT..palette::COUNT)
            .chain(0..palette::TEXT)
            .find(|&i| matches(palette::LABELS[i]))
            .map(Self::Terminal)
    }

    pub(super) fn interface(self) -> bool {
        !matches!(self, Self::Terminal(_))
    }

    fn label(self) -> &'static str {
        tr(match self {
            Self::Terminal(palette::ACCENT) => "Links and highlights",
            Self::Terminal(i) => palette::LABELS[i],
            Self::InterfaceBackground => "Velox background",
            Self::InterfaceAccent => "Interface accent",
        })
    }

    fn description(self) -> &'static str {
        use palette::*;
        tr(match self {
            Self::InterfaceBackground => "Base color for the tab bar, menus and settings.",
            Self::InterfaceAccent => "Buttons, switches and the active tab indicator.",
            Self::Terminal(BACKGROUND) => "The area behind commands and their output.",
            Self::Terminal(TEXT) => "Output without a color set by the shell or app.",
            Self::Terminal(CURSOR) => "The caret at the next character position.",
            Self::Terminal(SELECTION) => "Background of text selected with the mouse.",
            Self::Terminal(ACCENT) => "Links, search matches and the current line.",
            Self::Terminal(PROMPT) => "Working directory in PowerShell and CMD.",
            Self::Terminal(COMMAND) => "The program you run, such as git or cargo.",
            Self::Terminal(OPTION) => "A command flag such as --help or -n.",
            Self::Terminal(ARGUMENT) => "A value passed to a command, such as a file name.",
            Self::Terminal(OPERATOR) => "Symbols that connect commands, such as | or &&.",
            Self::Terminal(_) => "ANSI color used by apps for their output.",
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

    fn target_theme(&self) -> Theme {
        let index = self.settings.theme;
        Theme::interface(index, self.settings.interface[index])
    }

    fn color_row(&mut self, ui: &mut Ui, t: Theme, swatch: Swatch, color: C) {
        let b = row(ui, 38.).shrink2(vec2(0., 1.));
        let active = self.swatch == swatch;
        let hit = item(ui, ui.id().with(("color", swatch)), b, active, t)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(swatch.description());
        if hit.clicked() {
            self.select_swatch(swatch);
        }
        let p = ui.painter_at(b);
        let tile = Rect::from_center_size(b.left_center() + vec2(21., 0.), vec2(22., 22.));
        p.rect_filled(tile, 6., color);
        p.rect_stroke(
            tile,
            6.,
            Stroke::new(1_f32, t.muted.gamma_multiply(0.55)),
            StrokeKind::Inside,
        );
        let ink = if active { t.accent_text } else { t.text };
        label(
            &p,
            b.left_center() + vec2(43., 0.),
            Align2::LEFT_CENTER,
            swatch.label(),
            13.,
            ink,
        );
        p.text(
            b.right_center() - vec2(35., 0.),
            Align2::RIGHT_CENTER,
            palette::hex(color),
            FontId::monospace(12.),
            t.muted,
        );
        if active {
            icon(&p, Icon::Check, b.right_center() - vec2(16., 0.), ink);
        } else if hit.hovered() {
            icon(&p, Icon::Chevron, b.right_center() - vec2(16., 0.), t.muted);
        }
    }

    fn palette_tiles(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let columns = if ui.available_width() < 426. {
            3
        } else {
            palette::ORDER.len()
        };
        let rows = palette::ORDER.len().div_ceil(columns);
        let r = row(ui, 64. * rows as f32 - 6.);
        let w = (r.width() + 6.) / columns as f32;
        let mut changed = false;
        for (pos, i) in palette::ORDER.into_iter().enumerate() {
            let key = palette::NAMES[i];
            let tile = box_at(
                r.left() + w * (pos % columns) as f32,
                r.top() + 64. * (pos / columns) as f32,
                w - 6.,
                58.,
            );
            let hit = ui
                .interact(tile, ui.id().with(("preset", i)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.clicked() && self.settings.colors.preset != i {
                self.settings.colors.preset = i;
                self.hex.clear();
                changed = true;
            }
            let active = self.settings.colors.preset == i;
            let mut sample = self.settings.colors;
            sample.preset = i;
            let colors = sample.colors();
            let p = ui.painter_at(tile);
            p.rect_filled(tile, 8., mix(t.panel, t.active, 0.5 * t.hover(&hit)));
            let border = if active {
                t.accent_text
            } else {
                mix(t.line(), t.muted, t.hover(&hit))
            };
            p.rect_stroke(
                tile,
                8.,
                Stroke::new(if active { 1.5_f32 } else { 1. }, border),
                StrokeKind::Inside,
            );
            let strip = tile.shrink2(vec2(9., 0.));
            let step = strip.width() / 4.;
            let swatches = if i == palette::MONO {
                [
                    palette::SELECTION,
                    palette::OPERATOR,
                    palette::TEXT,
                    palette::COMMAND,
                ]
            } else {
                [palette::ACCENT, palette::COMMAND, palette::OPTION, 5]
            };
            for (j, index) in swatches.iter().enumerate() {
                p.rect_filled(
                    box_at(
                        strip.left() + step * j as f32 + 1.,
                        tile.top() + 12.,
                        step - 2.,
                        10.,
                    ),
                    3.,
                    colors[*index],
                );
            }
            label(
                &p,
                tile.center() + vec2(0., 10.),
                Align2::CENTER_CENTER,
                tr(key),
                if tile.width() < 76. { 11.5 } else { 12.5 },
                if active { t.accent_text } else { t.text },
            );
        }
        changed
    }

    fn terminal_rows(&mut self, ui: &mut Ui, t: Theme) -> bool {
        use palette::*;
        let colors = self.settings.colors.colors();
        caption(ui, tr("Terminal area"), t);
        for i in [BACKGROUND, TEXT, CURSOR, SELECTION, ACCENT] {
            self.color_row(ui, t, Swatch::Terminal(i), colors[i]);
        }
        caption(ui, tr("Command line"), t);
        for i in [PROMPT, COMMAND, OPTION, ARGUMENT, OPERATOR] {
            self.color_row(ui, t, Swatch::Terminal(i), colors[i]);
        }
        let mut changed = customization::switch(
            ui,
            t,
            tr("Highlight prompt path"),
            &mut self.settings.color_prompt,
        );
        changed |= customization::switch(
            ui,
            t,
            tr("Highlight commands and arguments"),
            &mut self.settings.syntax,
        );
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
                    .on_hover_text(Swatch::Terminal(i).label());
                if hit.clicked() {
                    self.select_swatch(Swatch::Terminal(i));
                }
                ui.painter().rect_filled(b, 5., colors[i]);
                if self.swatch == Swatch::Terminal(i) || hit.hovered() {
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
        changed
    }

    pub(super) fn color_scope(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let mut scope = usize::from(self.swatch.interface());
        let changed = choices(
            ui,
            t,
            "color-scope",
            &[tr("Terminal area"), tr("Velox interface")],
            &mut scope,
        );
        if changed {
            self.select_swatch(if scope == 1 {
                Swatch::InterfaceBackground
            } else {
                Swatch::Terminal(palette::BACKGROUND)
            });
        }
        changed
    }

    fn presets(&mut self, ui: &mut Ui, t: Theme) -> bool {
        let interface = self.swatch.interface();
        let header = ui.available_rect_before_wrap();
        caption(
            ui,
            if interface {
                tr("Interface theme")
            } else {
                tr("Terminal palette")
            },
            t,
        );
        let mut changed = if interface {
            self.theme_tiles(ui, t)
        } else {
            self.palette_tiles(ui, t)
        };
        // Keep the two scopes independent unless explicitly linked by the user.
        let mono_ui = self.settings.theme == palette::MONO_UI;
        let mono_shell = self.settings.colors.preset == palette::MONO;
        if mono_ui != mono_shell && mono_ui == interface {
            let action = if interface {
                tr("Use Mono for terminal too")
            } else {
                tr("Use Mono for interface too")
            };
            let rect = box_at(header.right() - 172., header.top() + 2., 172., 26.);
            if button(ui, rect, action, t, false) {
                self.settings.theme = palette::MONO_UI;
                self.settings.colors.preset = palette::MONO;
                changed = true;
            }
        }
        changed
    }

    pub(super) fn palette_ui(&mut self, ui: &mut Ui, t: Theme, side_editor: bool, compact: bool) {
        use Swatch::{InterfaceAccent, InterfaceBackground};
        let first = side_editor || !compact;
        let mut changed = first && self.presets(ui, t);
        let before = self.swatch;
        let mut editor = None;
        if !side_editor {
            if !compact {
                caption(ui, tr("Click a color to edit it"), t);
            }
            let r = row(ui, if compact { 124. } else { self.preview_height() });
            self.colors_preview(ui, r, t);
            ui.add_space(8.);
            let card = self.color_editor(ui, t, compact);
            editor = Some((r, card));
        }
        if !first {
            changed |= self.presets(ui, t);
        }
        ui.add_space(6.);
        if self.swatch.interface() {
            let theme = self.target_theme();
            caption(ui, tr("Tabs, menus and settings"), t);
            self.color_row(ui, t, InterfaceBackground, theme.panel);
            self.color_row(ui, t, InterfaceAccent, theme.accent);
        } else {
            changed |= self.terminal_rows(ui, t);
        }
        if let Some((sample, card)) = editor {
            if before != self.swatch {
                let area = sample.union(card);
                if area.height() <= ui.clip_rect().height() {
                    ui.scroll_to_rect(area, None);
                } else {
                    ui.scroll_to_rect(card, Some(egui::Align::Min));
                }
            }
        }
        if changed {
            self.save_soon(ui.ctx());
            ui.ctx().request_repaint();
        }
    }
}
