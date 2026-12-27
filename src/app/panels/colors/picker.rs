use super::*;
use egui::ecolor::{hsv_from_rgb, rgb_from_hsv};

fn popup_id() -> Id {
    Id::new("color-picker")
}

pub(in crate::app::panels) fn dismiss(ctx: &Context) {
    ctx.memory_mut(|m| {
        if m.is_popup_open(popup_id()) {
            m.close_popup()
        }
    });
}

fn rgb(h: f32, s: f32, v: f32) -> C {
    let [r, g, b] = rgb_from_hsv((h, s, v)).map(|x| (255. * x).round() as u8);
    C::from_rgb(r, g, b)
}

fn ramp(p: &egui::Painter, r: Rect, vertical: bool, colors: &[C]) {
    let mut mesh = egui::Mesh::default();
    for (i, &color) in colors.iter().enumerate() {
        let f = i as f32 / (colors.len() - 1) as f32;
        for side in [0., 1.] {
            let (x, y) = if vertical { (side, f) } else { (f, side) };
            mesh.colored_vertex(r.min + vec2(x * r.width(), y * r.height()), color);
        }
        let n = i as u32 * 2;
        if n > 0 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    p.add(mesh);
}

fn position(ui: &Ui, id: Id, r: Rect) -> Option<egui::Vec2> {
    let hit = ui
        .interact(r, id, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Crosshair);
    hit.interact_pointer_pos()
        .filter(|_| hit.clicked() || hit.is_pointer_button_down_on())
        .map(|pos| (r.clamp(pos) - r.min) / r.size())
}

fn popup(ui: &mut Ui, target: Swatch, initial: C, t: Theme) -> C {
    let state = ui.id().with(target);
    // Keep hue and saturation at black and hue at gray. An RGB round-trip
    // would otherwise jump back to red as soon as the user drags away.
    let mut hsv = ui
        .data(|d| d.get_temp::<(C, (f32, f32, f32))>(state))
        .filter(|(color, _)| *color == initial)
        .map(|(_, hsv)| hsv)
        .unwrap_or_else(|| {
            hsv_from_rgb([initial.r(), initial.g(), initial.b()].map(|n| n as f32 / 255.))
        });
    ui.spacing_mut().item_spacing = vec2(0., 0.);
    let title = row(ui, 32.);
    ui.add_space(5.);
    let area = row(ui, 138.).shrink2(vec2(7., 0.));
    ui.add_space(10.);
    let hue = row(ui, 18.).shrink2(vec2(7., 0.));
    ui.add_space(8.);
    let mut color = initial;
    if let Some(at) = position(ui, state.with("hue"), hue) {
        hsv.0 = at.x;
        color = rgb(hsv.0, hsv.1, hsv.2);
    }
    if let Some(at) = position(ui, state.with("sv"), area) {
        hsv.1 = at.x;
        hsv.2 = 1. - at.y;
        color = rgb(hsv.0, hsv.1, hsv.2);
    }
    ui.data_mut(|d| d.insert_temp(state, (color, hsv)));
    let p = ui.painter();
    label(
        p,
        title.left_center() + vec2(7., 0.),
        Align2::LEFT_CENTER,
        target.label(),
        13.,
        t.text,
    );
    p.text(
        title.right_center() - vec2(34., 0.),
        Align2::RIGHT_CENTER,
        palette::hex(color),
        FontId::monospace(12.),
        t.muted,
    );
    if tool(
        ui,
        state.with("close"),
        Rect::from_center_size(title.right_center() - vec2(14., 0.), vec2(25., 25.)),
        Icon::Close,
        tr("Close   Esc"),
        false,
        t,
    )
    .clicked()
    {
        dismiss(ui.ctx());
    }
    ramp(p, area, false, &[C::WHITE, rgb(hsv.0, 1., 1.)]);
    ramp(p, area, true, &[C::TRANSPARENT, C::BLACK]);
    let stops: [C; 7] = std::array::from_fn(|i| rgb(i as f32 / 6., 1., 1.));
    ramp(p, hue, false, &stops);
    for (pos, c) in [
        (
            area.min + vec2(hsv.1 * area.width(), (1. - hsv.2) * area.height()),
            color,
        ),
        (
            hue.left_center() + vec2(hsv.0 * hue.width(), 0.),
            rgb(hsv.0, 1., 1.),
        ),
    ] {
        p.circle_filled(pos, 6., c);
        p.circle_stroke(pos, 7., Stroke::new(1.5_f32, C::from_black_alpha(180)));
        p.circle_stroke(pos, 6., Stroke::new(2_f32, C::WHITE));
    }
    color
}

pub(super) fn button_color(ui: &Ui, t: Theme, r: Rect, target: Swatch, current: C) -> C {
    let id = popup_id();
    let mut anchor = ui
        .interact(r, ui.id().with("choose"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tr("Choose color"));
    if anchor.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let open = ui.memory(|m| m.is_popup_open(id));
    let p = ui.painter();
    let tile = r.shrink(1.);
    p.rect_filled(tile, 7., t.active);
    p.rect_filled(tile.shrink(4.).with_max_x(tile.right() - 23.), 5., current);
    icon(p, Icon::Down, tile.right_center() - vec2(12., 0.), t.text);
    let border = if open {
        t.accent_text
    } else {
        mix(t.line(), t.accent_text, t.hover(&anchor))
    };
    p.rect_stroke(tile, 7., Stroke::new(1_f32, border), StrokeKind::Inside);
    if !open {
        return current;
    }
    // Open beside the field so the sample, HEX value and RGB controls stay visible.
    let screen = ui.ctx().screen_rect();
    let width = 290.;
    let x = if r.left() >= width + 30. {
        r.left() - width - 26.
    } else {
        r.right() + 10.
    };
    let y = (r.top() - 76.).clamp(5., (screen.bottom() - 235.).max(5.));
    anchor.rect = box_at(x.min(screen.right() - width - 6.), y, width, 0.);
    egui::popup_below_widget(
        ui,
        id,
        &anchor,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| popup(ui, target, current, t),
    )
    .unwrap_or(current)
}
