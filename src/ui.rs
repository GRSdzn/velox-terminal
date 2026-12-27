use crate::{
    config::{Profile, Settings},
    palette::InterfaceColors,
    view::Theme,
};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32 as C, Context, FontId, Id, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui,
};

pub fn mix(a: C, b: C, amount: f32) -> C {
    let t = amount.clamp(0., 1.);
    let blend = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    C::from_rgb(
        blend(a.r(), b.r()),
        blend(a.g(), b.g()),
        blend(a.b(), b.b()),
    )
}

fn luminance(color: C) -> f32 {
    let c = egui::Rgba::from(color);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
}

fn contrast(a: C, b: C) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn ink(background: C) -> C {
    if luminance(background) > 0.179 {
        C::BLACK
    } else {
        C::WHITE
    }
}

impl Theme {
    pub fn interface(index: usize, colors: InterfaceColors) -> Self {
        let mut theme = Self::new(index);
        if let Some(panel) = colors.background {
            let text = ink(panel);
            // Give panels some depth while keeping text legible on midtones.
            let layer = if contrast(panel, text) > 7. {
                text
            } else if text == C::WHITE {
                C::BLACK
            } else {
                C::WHITE
            };
            theme.panel = panel;
            theme.base = mix(panel, layer, 0.035);
            theme.active = mix(panel, layer, 0.125);
            theme.text = text;
            theme.muted = mix(panel, text, 0.73);
            if contrast(theme.accent, theme.surface()) < 3. {
                theme.accent = mix(theme.accent, text, 0.65);
            }
        }
        if let Some(accent) = colors.accent {
            theme.accent = accent;
        }
        theme.accent_text = theme.readable(theme.accent);
        theme
    }

    // Keep the chosen fill intact. Small labels and icons also have to work
    // when the user chooses the same color for the accent and the background.
    pub fn readable(self, color: C) -> C {
        for amount in [0., 0.25, 0.5, 0.75] {
            let candidate = mix(color, self.text, amount);
            if contrast(self.panel, candidate) >= 4.5 && contrast(self.active, candidate) >= 4.5 {
                return candidate;
            }
        }
        self.text
    }

    pub fn on_accent(self) -> C {
        if contrast(self.panel, self.accent) >= 4.5 {
            self.panel
        } else {
            ink(self.accent)
        }
    }

    pub fn line(self) -> C {
        mix(self.base, self.muted, 0.19)
    }
    pub fn surface(self) -> C {
        mix(self.base, self.active, 0.51)
    }
    pub fn fade(self, ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
        if !self.motion {
            return u8::from(on) as f32;
        }
        let v = ctx.animate_bool_with_time(id, on, seconds.min(0.13));
        v * v * (3. - 2. * v)
    }
    pub fn hover(self, resp: &Response) -> f32 {
        self.fade(&resp.ctx, resp.id.with("hover"), resp.hovered(), 0.115)
    }
    pub fn tween(self, ctx: &Context, id: Id, x: f32) -> f32 {
        if !self.motion {
            return x;
        }
        ctx.animate_value_with_time(id, x, 0.10)
    }
    pub fn animated(ctx: &Context, settings: &Settings) -> Self {
        let scheme = |index| Self {
            motion: settings.motion,
            ..Self::interface(index, settings.interface[index])
        };
        if !settings.motion {
            return scheme(settings.theme);
        }
        let mut result = scheme(0);
        for i in [1, 2] {
            let f = result.fade(ctx, Id::new(("scheme", i)), settings.theme == i, 0.2);
            if f == 0. {
                continue;
            }
            let b = scheme(i);
            result.base = mix(result.base, b.base, f);
            result.panel = mix(result.panel, b.panel, f);
            result.accent = mix(result.accent, b.accent, f);
            result.accent_text = mix(result.accent_text, b.accent_text, f);
            result.active = mix(result.active, b.active, f);
            result.text = mix(result.text, b.text, f);
            result.muted = mix(result.muted, b.muted, f);
        }
        result
    }
}

#[test]
fn custom_interface_background_keeps_text_legible() {
    for panel in [
        0x000000, 0x091734, 0x695a82, 0x767676, 0x777777, 0xffffff, 0xeff4fa, 0xff8800, 0x2266cc,
    ]
    .map(crate::palette::rgb)
    {
        let theme = Theme::interface(
            0,
            InterfaceColors {
                background: Some(panel),
                accent: None,
            },
        );
        assert_eq!(theme.panel, panel);
        for area in [theme.panel, theme.surface(), theme.active] {
            assert!(contrast(theme.text, area) >= 4.5, "{panel:?} {area:?}");
        }
        assert!(contrast(theme.on_accent(), theme.accent) >= 4.5);
        assert!(theme.panel != theme.active);
        let same = Theme::interface(
            0,
            InterfaceColors {
                background: Some(panel),
                accent: Some(panel),
            },
        );
        assert_eq!(same.accent, panel);
        assert!(contrast(same.on_accent(), same.accent) >= 4.5);
        for area in [same.panel, same.surface(), same.active] {
            assert!(
                contrast(same.accent_text, area) >= 4.5,
                "{panel:?} {area:?}"
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Back,
    More,
    Palette,
    Folder,
    Commands,
    Stack,
    Detach,
    Plus,
    Minus,
    Down,
    Close,
    Search,
    SplitRight,
    SplitDown,
    Gear,
    Tune,
    Update,
    Pin,
    Chevron,
    Maximize,
    Restore,
    Grid,
    Keyboard,
    Check,
    Text,
}

pub fn icon(p: &Painter, icon: Icon, at: Pos2, color: C) {
    use Icon::*;
    let stroke = Stroke::new(1.4_f32, color);
    let line = |x, y, xx, yy| {
        p.line_segment([at + vec2(x, y), at + vec2(xx, yy)], stroke);
    };
    let frame = |dx, dy, w, h, r: u8| {
        p.rect_stroke(
            Rect::from_center_size(at + vec2(dx, dy), vec2(w, h)),
            r,
            stroke,
            StrokeKind::Middle,
        );
    };
    match icon {
        Back => {
            line(2.5, -5., -2.5, 0.);
            line(-2.5, 0., 2.5, 5.);
        }
        More => {
            for x in [-5.5, 0., 5.5] {
                p.circle_filled(at + vec2(x, 0.), 1.55, color);
            }
        }
        Palette => {
            p.circle_stroke(at, 8., stroke);
            for (x, y) in [(-3.8, 0.), (0., -3.8), (3.8, 0.), (0., 3.8)] {
                p.circle_filled(at + vec2(x, y), 1.55, color);
            }
        }
        Chevron => {
            line(-2.5, -5., 2.5, 0.);
            line(2.5, 0., -2.5, 5.);
        }
        Pin => {
            line(-4., -6., 4., -6.);
            line(-3., -6., -3., -1.);
            line(3., -6., 3., -1.);
            line(-3., -1., -5., 2.);
            line(3., -1., 5., 2.);
            line(-5., 2., 5., 2.);
            line(0., 2., 0., 7.);
        }
        Update => {
            line(0., -7., 0., 3.);
            line(-4., -1., 0., 3.);
            line(0., 3., 4., -1.);
            line(-7., 3., -7., 7.);
            line(-7., 7., 7., 7.);
            line(7., 7., 7., 3.);
        }
        Tune => {
            for (x, y) in [(-3., -5.), (3., 0.), (-1., 5.)] {
                line(-7., y, x - 2., y);
                line(x + 2., y, 7., y);
                p.circle_stroke(at + vec2(x, y), 1.75, stroke);
            }
        }
        Folder => {
            line(-8., -6., -2., -6.);
            line(-2., -6., 0., -4.);
            line(0., -4., 7., -4.);
            line(7., -4., 7., 6.);
            line(7., 6., -8., 6.);
            line(-8., 6., -8., -6.);
            line(-7., -1., 6., -1.);
        }
        Commands => {
            frame(0., 0., 17., 13., 3);
            line(-5., -3., -2., 0.);
            line(-2., 0., -5., 3.);
            line(0., 3., 5., 3.);
        }
        Stack => {
            frame(0., 2., 15., 10., 2);
            line(-5., -6., 5., -6.);
        }
        Detach => {
            line(-1., -5., -6., -5.);
            line(-6., -5., -6., 6.);
            line(-6., 6., 5., 6.);
            line(5., 6., 5., 1.);
            line(-1., 1., 6., -6.);
            line(1., -6., 6., -6.);
            line(6., -6., 6., -1.);
        }
        Plus | Minus => {
            line(-5.6, 0., 5.6, 0.);
            if icon == Plus {
                line(0., -5.6, 0., 5.6);
            }
        }
        Close => {
            line(-4.3, -4.3, 4.3, 4.3);
            line(-4.3, 4.3, 4.3, -4.3);
        }
        Down => {
            line(-4.3, -2., 0., 2.3);
            line(0., 2.3, 4.3, -2.);
        }
        Check => {
            line(-5., 0., -1.6, 3.5);
            line(-1.6, 3.5, 5., -4.);
        }
        Maximize => frame(0., 0., 10., 10., 1),
        Restore => {
            frame(-1.5, 1.5, 9., 9., 1);
            line(-3., -4.5, -3., -6.);
            line(-3., -6., 6., -6.);
            line(6., -6., 6., 3.);
            line(6., 3., 4.5, 3.);
        }
        Search => {
            p.circle_stroke(at - vec2(1.5, 1.5), 5.4, stroke);
            line(2.4, 2.4, 7., 7.);
        }
        Gear => {
            let mut points = Vec::with_capacity(48);
            for i in 0..8 {
                for (offset, rad) in [
                    (-0.5, 6.),
                    (-0.28, 6.),
                    (-0.18, 7.8),
                    (0.18, 7.8),
                    (0.28, 6.),
                ] {
                    let a = (i as f32 + offset) * std::f32::consts::FRAC_PI_4;
                    points.push(at + vec2(a.cos(), a.sin()) * rad);
                }
            }
            p.add(Shape::closed_line(points, Stroke::new(1.25_f32, color)));
            p.circle_stroke(at, 2.4, stroke);
        }
        SplitRight | SplitDown | Grid => {
            frame(0., 0., 15., 12.5, 2);
            if icon != SplitDown {
                line(0., -6., 0., 6.);
            }
            if icon != SplitRight {
                line(-7., 0., 7., 0.);
            }
        }
        Keyboard => {
            frame(0., 0., 17., 11., 2);
            for x in [-5., -2., 1., 4.] {
                line(x, -2., x + 1., -2.);
            }
            line(-4., 2., 4., 2.);
        }
        Text => {
            line(-5., 6., 0., -6.);
            line(0., -6., 5., 6.);
            line(-3.2, 2., 3.2, 2.);
        }
    }
}

pub fn tool(
    ui: &Ui,
    id: Id,
    rect: Rect,
    glyph: Icon,
    tip: &str,
    selected: bool,
    t: Theme,
) -> Response {
    let hit = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let f = t.hover(&hit);
    let fill = if selected {
        mix(t.active, t.accent, 0.10)
    } else {
        t.active
    };
    let p = ui.painter();
    let opacity = if selected { 1. } else { f };
    p.rect_filled(rect.shrink(1.), 6., fill.gamma_multiply(opacity));
    let ink = if selected {
        t.accent_text
    } else {
        mix(t.muted, t.text, f)
    };
    let shift = if hit.is_pointer_button_down_on() {
        1.
    } else {
        0.
    };
    icon(p, glyph, rect.center() + vec2(0., shift), ink);
    hit.on_hover_text(tip)
}

pub fn badge(p: &Painter, at: Pos2, profile: &Profile, bg: C) {
    let [r, g, b] = profile.color;
    let col = C::from_rgb(r, g, b);
    let stroke = Stroke::new(1.65_f32, bg);
    let line = |x, y, xx, yy| {
        p.line_segment([at + vec2(x, y), at + vec2(xx, yy)], stroke);
    };
    match profile.name {
        "PowerShell" | "PowerShell 7" | "PSReadLine" => {
            let points =
                [(-6., -7.), (9.5, -7.), (6., 7.), (-9.5, 7.)].map(|(x, y)| at + vec2(x, y));
            p.add(Shape::convex_polygon(points.to_vec(), col, Stroke::NONE));
            line(-3., -4., 1., 0.);
            line(1., 0., -4.5, 3.8);
            line(0., 3.7, 4., 3.7);
        }
        "Git Bash" => {
            let points = [(0., -9.), (9., 0.), (0., 9.), (-9., 0.)].map(|(x, y)| at + vec2(x, y));
            p.add(Shape::convex_polygon(points.to_vec(), col, Stroke::NONE));
            line(-4.5, -4.5, 3., 3.);
            line(-1., -1., -1., 4.);
            for (x, y) in [(-1., -1.), (3., 3.), (-1., 4.)] {
                p.circle_filled(at + vec2(x, y), 1.45, bg);
            }
        }
        _ => {
            p.rect_filled(Rect::from_center_size(at, vec2(18., 14.)), 3., col);
            line(-5., -3., -2., 0.);
            line(-2., 0., -5., 3.);
            line(0., 3., 5., 3.);
        }
    }
}

pub fn label(p: &Painter, at: Pos2, align: Align2, text: impl ToString, size: f32, color: C) {
    p.text(at, align, text, FontId::proportional(size), color);
}

pub fn short_label(ui: &Ui, rect: Rect, text: &str, size: f32, ink: C) {
    if rect.width() < 5. {
        return;
    }
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), ink);
    job.wrap.max_width = rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter_at(rect).galley(
        rect.left_center() - vec2(0., galley.size().y * 0.5),
        galley,
        ink,
    );
}

pub fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
