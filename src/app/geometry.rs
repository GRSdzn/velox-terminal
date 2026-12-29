//! Shared geometry for starting sessions and drawing them. A console that starts
//! at the wrong size can keep addressing rows below the visible input line.
use super::*;
use crate::{ui::box_at, view::grid_bounds};
use egui::Vec2;

impl Layout {
    fn capacity(self, rect: Rect) -> usize {
        let cols = ((rect.width() / 175.) as usize).clamp(1, 4);
        let rows = ((rect.height() / 96.) as usize).clamp(1, 4);
        match self {
            Self::Stack => 1,
            Self::Columns => cols.max(2),
            Self::Rows => rows.max(2),
            Self::Grid => cols.max(2) * rows.max(2),
        }
    }

    fn columns(self, n: usize, rect: Rect) -> usize {
        match self {
            Self::Stack | Self::Rows => 1,
            Self::Columns => n,
            Self::Grid => {
                let max_cols = ((rect.width() / 175.) as usize).clamp(2, 4);
                let max_rows = ((rect.height() / 96.) as usize).clamp(2, 4);
                ((n as f32).sqrt().ceil() as usize)
                    .max(n.div_ceil(max_rows))
                    .min(max_cols)
            }
        }
    }
}

impl Velox {
    pub(super) fn launch_viewport(&self, ctx: &Context) -> Viewport {
        let mut bounds = ctx.screen_rect();
        if !self.focus_mode {
            bounds.min.y += chrome::HEADER;
            bounds.max.y -= chrome::FOOTER;
            if self.settings.tab_style == 2 {
                let w = chrome::sidebar_width(bounds, &self.settings);
                if self.settings.sidebar_right {
                    bounds.max.x -= w;
                } else {
                    bounds.min.x += w;
                }
            }
            if self.studio.active.is_some() {
                bounds.max.x -= self.studio.width.min(bounds.width() - 128.);
            }
        }
        Viewport::new(ctx, bounds, &self.settings, self.focus_mode)
    }
}

pub(super) struct Viewport {
    pub font: FontId,
    pub step: Vec2,
    bounds: Rect,
    padding: u8,
    tab_style: usize,
    focus_mode: bool,
}

impl Viewport {
    pub fn new(ctx: &Context, bounds: Rect, settings: &Settings, focus_mode: bool) -> Self {
        let mut font = FontId::monospace(settings.font);
        font.family = match settings.face {
            1 => FontFamily::Name("Consolas".into()),
            2 => FontFamily::Name("Custom".into()),
            _ => FontFamily::Monospace,
        };
        let scale = ctx.pixels_per_point();
        let step = ctx.fonts(|f| {
            vec2(
                (f.glyph_width(&font, 'M') * scale).round() / scale,
                (f.row_height(&font) + settings.spacing as f32).ceil(),
            )
        });
        Self {
            font,
            step,
            bounds,
            padding: settings.padding,
            tab_style: settings.tab_style,
            focus_mode,
        }
    }

    pub fn size(&self, mode: Layout, total: usize, index: usize, ratio: f32) -> (u16, u16) {
        let panes = self.layout(mode, total, index, ratio, false);
        let area = panes.area(index - panes.start);
        grid_bounds(panes.terminal(area), self.step, self.padding).1
    }

    pub fn layout(
        &self,
        mode: Layout,
        total: usize,
        focus: usize,
        ratio: f32,
        zoomed: bool,
    ) -> PaneLayout {
        let mut bounds = self.bounds;
        let single = zoomed || self.focus_mode;
        let member_row = total > 1
            && !single
            && self.tab_style == 0
            && (mode == Layout::Stack || total > mode.capacity(bounds));
        let member_bar = member_row.then(|| {
            let bar = box_at(bounds.left(), bounds.top(), bounds.width(), 36.);
            bounds.min.y = bar.bottom();
            bar
        });
        let capacity = if single { 1 } else { mode.capacity(bounds) };
        let start = focus / capacity * capacity;
        let count = (total - start).min(capacity);
        let columns = mode.columns(count, bounds);
        let divider = (count == 2).then(|| Divider::new(bounds, columns == 2, ratio));
        PaneLayout {
            bounds,
            start,
            count,
            columns,
            member_bar,
            divider,
            pane_bar: total > 1
                && !self.focus_mode
                && !member_row
                && (zoomed || mode != Layout::Stack),
        }
    }
}

pub(super) struct PaneLayout {
    bounds: Rect,
    pub start: usize,
    pub count: usize,
    pub columns: usize,
    pub member_bar: Option<Rect>,
    pub pane_bar: bool,
    pub divider: Option<Divider>,
}

impl PaneLayout {
    pub fn area(&self, i: usize) -> Rect {
        let r = self.bounds;
        if self.count == 1 {
            return r;
        }
        if let Some(d) = &self.divider {
            return match (d.vertical, i == 0) {
                (true, true) => r.with_max_x(d.rect.left()),
                (true, false) => r.with_min_x(d.rect.right()),
                (false, true) => r.with_max_y(d.rect.top()),
                (false, false) => r.with_min_y(d.rect.bottom()),
            };
        }
        let row = i / self.columns;
        let height = r.height() / self.count.div_ceil(self.columns) as f32;
        let width = r.width() / self.columns.min(self.count - row * self.columns) as f32;
        box_at(
            r.left() + width * (i % self.columns) as f32,
            r.top() + height * row as f32,
            width,
            height,
        )
        .shrink(2.)
    }

    pub fn terminal(&self, area: Rect) -> Rect {
        if self.pane_bar {
            area.with_min_y(area.top() + 31.)
        } else {
            area
        }
    }
}

pub(super) struct Divider {
    pub rect: Rect,
    pub vertical: bool,
    start: f32,
    span: f32,
    min_ratio: f32,
}

impl Divider {
    fn new(bounds: Rect, vertical: bool, ratio: f32) -> Self {
        let (start, span, minimum) = if vertical {
            (bounds.left(), bounds.width(), 156.)
        } else {
            (bounds.top(), bounds.height(), 84.)
        };
        // Clamp the displayed split, not the saved ratio, on a temporary resize.
        let min_ratio = (minimum / span).clamp(0.12, 0.5);
        let at = start + span * ratio.clamp(min_ratio, 1. - min_ratio);
        let rect = if vertical {
            box_at(at - 3., bounds.top(), 6., bounds.height())
        } else {
            box_at(bounds.left(), at - 3., bounds.width(), 6.)
        };
        Self {
            rect,
            vertical,
            start,
            span,
            min_ratio,
        }
    }

    pub fn ratio_at(&self, pos: egui::Pos2) -> f32 {
        let axis = if self.vertical { pos.x } else { pos.y };
        ((axis - self.start) / self.span).clamp(self.min_ratio, 1. - self.min_ratio)
    }
}
