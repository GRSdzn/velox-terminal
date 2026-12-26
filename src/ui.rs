use crate::{config::Profile, view::Theme};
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

impl Theme {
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
    pub fn animated(ctx: &Context, choice: usize, motion: bool) -> Self {
        let target = Self {
            motion,
            ..Self::new(choice)
        };
        let mut result = Self::new(0);
        result.motion = motion;
        for i in [1, 2] {
            let f = target.fade(ctx, Id::new(("scheme", i)), choice == i, 0.2);
            let b = Self::new(i);
            result.base = mix(result.base, b.base, f);
            result.panel = mix(result.panel, b.panel, f);
            result.accent = mix(result.accent, b.accent, f);
            result.active = mix(result.active, b.active, f);
            result.text = mix(result.text, b.text, f);
            result.muted = mix(result.muted, b.muted, f);
        }
        result
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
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
        t.accent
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

pub fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
