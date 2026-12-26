use crate::palette::{self, COUNT};
use crate::session::{Session, HISTORY};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32 as C, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};
use unicode_width::UnicodeWidthStr;
use vt100::{Color, Screen};

#[derive(Clone, Copy)]
pub struct Theme {
    pub motion: bool,
    pub base: C,
    pub panel: C,
    pub active: C,
    pub accent: C,
    pub text: C,
    pub muted: C,
}

impl Theme {
    pub fn new(id: usize) -> Self {
        let [base, panel, active, accent, text, muted] = match id {
            1 => [0x191622, 0x13101b, 0x342c47, 0xc3a0ff, 0xf3edff, 0xb4a9cc],
            2 => [0x101e29, 0x0b1620, 0x20394d, 0x67cfff, 0xdbefff, 0x95b2c8],
            _ => [0x101319, 0x0b0e13, 0x252c38, 0x62e2be, 0xe0e6f0, 0x99a6ba],
        }
        .map(rgb);
        Self {
            motion: true,
            base,
            panel,
            active,
            accent,
            text,
            muted,
        }
    }
}

fn rgb(n: u32) -> C {
    C::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

fn color(c: Color, default: C, bold: bool, colors: &[C; COUNT]) -> C {
    match c {
        Color::Default => default,
        Color::Rgb(r, g, b) => C::from_rgb(r, g, b),
        Color::Idx(i @ 0..=15) => colors[(if bold && i < 8 { i + 8 } else { i }) as usize],
        Color::Idx(i @ 16..=231) => {
            let v = i - 16;
            let channel = |x: u8| if x == 0 { 0 } else { 55 + 40 * x };
            C::from_rgb(channel(v / 36), channel(v / 6 % 6), channel(v % 6))
        }
        Color::Idx(i) => C::from_gray(8 + (i - 232) * 10),
    }
}

// Only tint the path of a conventional CMD or PowerShell prompt. Explicit SGR colors win.
fn prompt_end(screen: &Screen, row: u16, cols: u16) -> u16 {
    let cell = |col| {
        screen
            .cell(row, col)
            .map(|c| c.contents())
            .unwrap_or_default()
    };
    let first = cell(0);
    let drive = first.len() == 1
        && first.as_bytes()[0].is_ascii_alphabetic()
        && cell(1) == ":"
        && cell(2) == "\\";
    let ps = first == "P" && cell(1) == "S" && cell(2) == " ";
    if !drive && !ps {
        return 0;
    }
    (3..cols).find(|&col| cell(col) == ">").map_or(0, |c| c + 1)
}

pub struct TerminalStyle<'a> {
    pub font: &'a FontId,
    pub step: Vec2,
    pub colors: &'a [C; COUNT],
    pub cursor: usize,
    pub color_prompt: bool,
    pub copy_selection: bool,
    pub padding: u8,
    pub hints: bool,
    pub language: usize,
}

type Cell = (u16, u16);

#[derive(Clone, Copy)]
struct Selection(Cell, Cell);
impl Selection {
    fn sorted(self) -> (Cell, Cell) {
        (self.0.min(self.1), self.0.max(self.1))
    }
    fn contains(self, p: Cell) -> bool {
        let (lo, hi) = self.sorted();
        lo <= p && p <= hi
    }
    fn text(self, screen: &Screen) -> String {
        let ((start, left), (end, right)) = self.sorted();
        let mut lines = Vec::new();
        for r in start..=end {
            let mut line = String::new();
            for c in (if r == start { left } else { 0 })..=(if r == end {
                right
            } else {
                screen.size().1 - 1
            }) {
                if let Some(cell) = screen.cell(r, c) {
                    if cell.has_contents() {
                        line.push_str(&cell.contents());
                    } else if !cell.is_wide_continuation() {
                        line.push(' ');
                    }
                }
            }
            lines.push(line.trim_end().to_owned());
        }
        lines.join("\r\n")
    }
}

#[derive(Default)]
struct ScrollMotion {
    wheel: f32,
    remaining: f32,
}

impl ScrollMotion {
    fn lines(&mut self, delta: f32) -> isize {
        self.wheel += delta / 12.;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        whole as isize
    }

    fn advance(&mut self, dt: f32) -> f32 {
        // Keep the visual lag bounded after rapid wheel turns and Page Up.
        self.remaining = self.remaining.clamp(-6., 6.) * (-28. * dt).exp();
        if self.remaining.abs() < 0.02 {
            self.remaining = 0.;
        }
        self.remaining
    }
}

pub struct Pane {
    pub project: crate::project::Project,
    pub hint: Option<crate::hints::Hint>,
    pub dismissed: bool,
    pub title: String,
    pub session: Session,
    selection: Option<Selection>,
    motion: ScrollMotion,
}

impl Pane {
    pub fn label(&self) -> &str {
        if self.title.is_empty() {
            self.session.profile.name
        } else {
            &self.title
        }
    }

    pub fn new(session: Session) -> Self {
        Self {
            title: String::new(),
            hint: None,
            project: Default::default(),
            dismissed: false,
            session,
            selection: None,
            motion: ScrollMotion::default(),
        }
    }

    pub fn copy(&mut self, ctx: &egui::Context) -> bool {
        if let Some(sel) = self.selection.take() {
            let parser = self.session.parser.lock().unwrap();
            ctx.copy_text(sel.text(parser.screen()));
            true
        } else {
            false
        }
    }

    pub fn send(&mut self, data: impl Into<Vec<u8>>) {
        self.dismissed = false;
        self.hint = None;
        self.motion = ScrollMotion::default();
        self.selection = None;
        self.session.send(data);
    }

    pub fn scroll(&mut self, lines: isize) {
        self.selection = None;
        let mut parser = self.session.parser.lock().unwrap();
        let before = parser.screen().scrollback();
        let offset = before.saturating_add_signed(lines);
        parser.set_scrollback(offset.min(HISTORY));
        self.motion.remaining += parser.screen().scrollback() as f32 - before as f32;
    }

    // Scan the bounded history one viewport at a time, newest line first.
    pub fn find(&mut self, query: &str, again: bool) -> bool {
        self.motion = ScrollMotion::default();
        let mut p = self.session.parser.lock().unwrap();
        let initial = p.screen().scrollback();
        let (rows, cols) = p.screen().size();
        let query = query.to_lowercase();
        let skip = if again {
            self.selection
                .map(|s| initial + (rows - 1 - s.sorted().0 .0) as usize + 1)
        } else {
            None
        };
        let mut depth = skip.unwrap_or(0);
        self.selection = None;
        if query.is_empty() {
            p.set_scrollback(0);
            return true;
        }
        loop {
            p.set_scrollback(depth);
            let actual = p.screen().scrollback();
            let found = p
                .screen()
                .rows(0, cols)
                .take(rows as usize)
                .enumerate()
                .filter(|(row, _)| actual + rows as usize - 1 - row >= depth)
                .filter_map(|(row, line)| {
                    let line = line.to_lowercase();
                    let at = line.find(&query)?;
                    let start = line[..at].width() as u16;
                    let end = start.saturating_add(query.width() as u16).saturating_sub(1);
                    Some(Selection(
                        (row as u16, start),
                        (row as u16, end.min(cols - 1)),
                    ))
                })
                .last();
            if found.is_some() {
                self.selection = found;
                return true;
            }
            if actual < depth || actual >= HISTORY {
                break;
            }
            depth += rows as usize;
        }
        p.set_scrollback(initial);
        false
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        index: usize,
        rect: Rect,
        active: bool,
        mut theme: Theme,
        style: &TerminalStyle<'_>,
    ) -> bool {
        let TerminalStyle {
            font,
            step,
            colors,
            cursor,
            color_prompt,
            copy_selection,
            padding,
            hints,
            language,
        } = *style;
        theme.base = colors[palette::BACKGROUND];
        theme.text = colors[palette::TEXT];
        let pad = (padding as f32)
            .min(((rect.height() - step.y * 2.) / 2.).max(0.))
            .min(((rect.width() - step.x * 2.) / 2.5).max(0.));
        let inset = vec2((pad * 1.25).round(), pad);
        let origin = rect.min + inset;
        let cols = ((rect.width() - inset.x * 2.) / step.x).clamp(2., 600.) as u16;
        let rows = ((rect.height() - inset.y * 2.) / step.y).clamp(2., 300.) as u16;
        if self.session.size != (rows, cols) {
            self.selection = None;
            self.motion = ScrollMotion::default();
        }
        self.session.resize((rows, cols));
        let response = ui
            .interact(rect, ui.id().with(("pane", index)), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Text);
        let point = |p: Pos2| -> Cell {
            (
                ((p.y - origin.y) / step.y).clamp(0., (rows - 1) as f32) as u16,
                ((p.x - origin.x) / step.x).clamp(0., (cols - 1) as f32) as u16,
            )
        };
        if response.hovered() && !ui.input(|i| i.modifiers.ctrl && i.modifiers.shift) {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            let lines = self.motion.lines(scroll);
            if lines != 0 {
                self.scroll(lines);
            }
        }
        if response.clicked() {
            self.selection = None;
        }
        if response.dragged() {
            if let (Some(a), Some(b)) = (
                ui.input(|i| i.pointer.press_origin()),
                response.interact_pointer_pos(),
            ) {
                self.selection = Some(Selection(point(a), point(b)));
            }
        }
        if response.secondary_clicked() {
            self.copy(ui.ctx());
        } else if copy_selection && response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(selection) = self.selection {
                let parser = self.session.parser.lock().unwrap();
                ui.ctx().copy_text(selection.text(parser.screen()));
            }
        }
        if !theme.motion || response.is_pointer_button_down_on() {
            self.motion.remaining = 0.;
        }
        let lag = self.motion.advance(ui.input(|i| i.stable_dt.min(0.04)));
        let moving = lag != 0.;
        if moving {
            ui.ctx().request_repaint();
        }
        let mut painter = ui.painter_at(Rect::from_min_size(
            origin,
            vec2(cols as f32 * step.x, rows as f32 * step.y),
        ));
        // Keep terminal colours accurate while previewing appearance settings.
        painter.set_fade_to_color(None);
        let mut parser = self.session.parser.lock().unwrap();
        let target = parser.screen().scrollback();
        let visual = (target as f32 - lag).max(0.);
        let first = visual.ceil() as usize;
        let fraction = first as f32 - visual;
        if moving {
            parser.set_scrollback(first);
        }
        let mut text = String::with_capacity(cols as usize);
        // During the transition, paint the exposed part of the next row too.
        // The logical viewport is restored before releasing the parser lock.
        for slot in 0..rows + u16::from(fraction > 0.) {
            let row = if slot == rows {
                parser.set_scrollback(first.saturating_sub(1));
                rows - 1
            } else {
                slot
            };
            let screen = parser.screen();
            let y = origin.y + (slot as f32 - fraction) * step.y;
            let prompt = if color_prompt && !screen.alternate_screen() {
                prompt_end(screen, row, cols)
            } else {
                0
            };
            let mut start = 0;
            let mut style = (theme.text, theme.base, false);
            let paint_run = |start: u16, end: u16, style: (C, C, bool), text: &mut String| {
                let (fg, bg, underline) = style;
                let x = origin.x + start as f32 * step.x;
                let width = (end - start) as f32 * step.x;
                if bg != theme.base {
                    painter.rect_filled(
                        Rect::from_min_size(pos2(x, y), vec2(width, step.y)),
                        0.,
                        bg,
                    );
                }
                let s = text.trim_end();
                if !s.is_empty() {
                    painter.text(
                        pos2(x, y + step.y / 2.),
                        Align2::LEFT_CENTER,
                        s,
                        font.clone(),
                        fg,
                    );
                }
                if underline {
                    painter.hline(x..=x + width, y + step.y - 2., Stroke::new(1_f32, fg));
                }
                text.clear();
            };
            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut fg = color(
                    cell.fgcolor(),
                    if col < prompt {
                        colors[palette::PROMPT]
                    } else {
                        theme.text
                    },
                    cell.bold(),
                    colors,
                );
                let mut bg = color(cell.bgcolor(), theme.base, false, colors);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if self.selection.is_some_and(|s| s.contains((row, col))) {
                    bg = colors[palette::SELECTION];
                    fg = if (bg.r() as i32 * 3 + bg.g() as i32 * 6 + bg.b() as i32) > 1350 {
                        C::BLACK
                    } else {
                        C::WHITE
                    };
                }
                let next = (fg, bg, cell.underline());
                if style != next || cell.is_wide() {
                    paint_run(start, col, style, &mut text);
                    style = next;
                    start = col;
                }
                if cell.has_contents() {
                    text.push_str(&cell.contents());
                } else {
                    text.push(' ');
                }
                if cell.is_wide() {
                    paint_run(start, col + 2, style, &mut text);
                    start = (col + 2).min(cols);
                }
            }
            paint_run(start, cols, style, &mut text);
        }
        if moving {
            parser.set_scrollback(target);
        }
        let screen = parser.screen();
        self.hint = None;
        if active && !moving && target == 0 && !screen.hide_cursor() {
            let (r, c) = screen.cursor_position();
            let pos = origin + vec2(c.min(cols - 1) as f32 * step.x, r as f32 * step.y);
            let ink = colors[palette::CURSOR];
            if hints && !self.dismissed && self.selection.is_none() {
                if let Some(prompt) = crate::hints::prompt(screen, self.session.profile.name) {
                    self.project.refresh(&prompt, ui.ctx());
                    self.hint = crate::hints::suggest(&prompt, &self.project, language);
                }
                if let Some(hint) = &self.hint {
                    painter.text(
                        pos + vec2(0., step.y * 0.5),
                        Align2::LEFT_CENTER,
                        &hint.suffix,
                        font.clone(),
                        theme.muted,
                    );
                    let tip = format!("{}   ·   →", hint.description);
                    let galley = painter.layout_no_wrap(tip, FontId::proportional(12.), theme.text);
                    let size = galley.size() + vec2(18., 8.);
                    let bounds = painter.clip_rect();
                    let y = if pos.y + step.y + size.y <= bounds.bottom() {
                        pos.y + step.y
                    } else {
                        pos.y - size.y
                    };
                    if size.x < bounds.width() && y >= bounds.top() {
                        let at = pos2(pos.x.min(bounds.right() - size.x), y);
                        painter.rect_filled(Rect::from_min_size(at, size), 7., theme.active);
                        painter.galley(at + vec2(9., 4.), galley, theme.text);
                    }
                }
            }
            let cell = Rect::from_min_size(pos, step);
            match cursor {
                1 => {
                    painter.rect_filled(
                        Rect::from_min_size(pos + vec2(0., step.y - 2.), vec2(step.x, 2.)),
                        0.,
                        ink,
                    );
                }
                2 => {
                    painter.rect_filled(cell, 1., ink.gamma_multiply(0.35));
                    painter.rect_stroke(
                        cell,
                        1.,
                        Stroke::new(1_f32, ink),
                        egui::StrokeKind::Inside,
                    );
                }
                _ => {
                    painter.rect_filled(Rect::from_min_size(pos, vec2(2., step.y)), 0., ink);
                }
            }
        }
        drop(parser);
        let painter = ui.painter_at(rect);
        if target > 0 && rect.width() > 145. {
            let pill = Rect::from_min_size(rect.right_bottom() - vec2(128., 43.), vec2(114., 29.));
            let jump = ui
                .interact(pill, response.id.with("jump"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let c = crate::ui::mix(theme.active, theme.accent, 0.12 + theme.hover(&jump) * 0.16);
            painter.rect_filled(pill, 14., c);
            painter.text(
                pill.center(),
                Align2::CENTER_CENTER,
                localized_format!(
                    "↓  Back to input  ·  {target}",
                    "↓  К вводу  ·  {target}",
                    "↓  Volver al cursor  ·  {target}"
                ),
                FontId::proportional(12.),
                theme.text,
            );
            if jump.clicked() {
                self.scroll(-(target as isize));
            }
        }
        if let Some(info) = self.session.status.lock().unwrap().as_ref() {
            painter.rect_filled(
                Rect::from_min_max(pos2(rect.left(), rect.bottom() - 30.), rect.max),
                0.,
                theme.panel,
            );
            painter.text(
                rect.left_bottom() + vec2(12., -15.),
                Align2::LEFT_CENTER,
                localized_format!(
                    "{info}  ·  Enter to restart",
                    "{info}  ·  Enter — перезапустить",
                    "{info}  ·  Enter para reiniciar"
                ),
                FontId::proportional(13.),
                theme.muted,
            );
        }
        response.clicked() || response.drag_started()
    }
}

#[test]
fn terminal_palette_and_prompt_detection() {
    let mut scheme = palette::Palette::default();
    scheme.overrides[0][1] = Some(C::from_rgb(207, 34, 11));
    let colors = scheme.colors();
    assert_eq!(
        color(Color::Idx(1), C::WHITE, false, &colors),
        C::from_rgb(207, 34, 11)
    );
    assert_eq!(color(Color::Idx(1), C::WHITE, true, &colors), colors[9]);
    assert_eq!(
        color(Color::Rgb(5, 6, 7), C::WHITE, true, &colors),
        C::from_rgb(5, 6, 7)
    );
    let mut p = vt100::Parser::new(4, 40, 0);
    p.process(b"PS D:\\work> cargo test\r\nD:\\>echo test\r\nother > text");
    assert_eq!(prompt_end(p.screen(), 0, 40), 11);
    assert_eq!(prompt_end(p.screen(), 1, 40), 4);
    assert_eq!(prompt_end(p.screen(), 2, 40), 0);
}

#[test]
fn smooth_scroll_settles_and_accumulates_small_wheel_events() {
    let mut motion = ScrollMotion::default();
    assert_eq!(motion.lines(6.), 0);
    assert_eq!(motion.lines(0.), 0);
    assert_eq!(motion.lines(6.), 1);
    assert_eq!(motion.lines(-36.), -3);
    motion.remaining = 90.;
    for _ in 0..20 {
        let previous = motion.remaining;
        let lag = motion.advance(1. / 60.);
        assert!(lag <= previous && (0.0..6.0).contains(&lag));
    }
    assert_eq!(motion.remaining, 0.);
}

#[test]
fn selection_works_in_reverse() {
    let mut p = vt100::Parser::new(3, 10, 0);
    p.process("abc\r\nПривет".as_bytes());
    assert_eq!(Selection((1, 2), (0, 1)).text(p.screen()), "bc\r\nПри");
}
