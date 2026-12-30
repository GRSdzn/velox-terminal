mod attachments;
mod grid;
mod links;
mod mouse;
mod selection;
mod transcript;
use crate::palette::{self, COUNT};
use crate::session::{Session, HISTORY};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32 as C, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};
use links::Link;
pub use links::LocalLink;
pub(crate) use links::{Target, Targets};
use selection::Selection;
use vt100::{Color, Screen};

#[derive(Clone, Copy)]
pub struct Theme {
    pub mono: bool,
    pub motion: bool,
    pub base: C,
    pub panel: C,
    pub active: C,
    pub accent: C,
    pub accent_text: C,
    pub text: C,
    pub muted: C,
}

impl Theme {
    pub fn new(id: usize) -> Self {
        let [base, panel, active, accent, text, muted] = match id {
            palette::MONO_UI => [0x111111, 0x0d0d0d, 0x272727, 0xd4d4d4, 0xd0d0d0, 0x989898],
            1 => [0x191622, 0x13101b, 0x342c47, 0xc3a0ff, 0xf3edff, 0xb4a9cc],
            2 => [0x101e29, 0x0b1620, 0x20394d, 0x67cfff, 0xdbefff, 0x95b2c8],
            _ => [0x101319, 0x0b0e13, 0x252c38, 0x62e2be, 0xe0e6f0, 0x99a6ba],
        }
        .map(rgb);
        Self {
            mono: id == palette::MONO_UI,
            motion: true,
            base,
            panel,
            active,
            accent,
            accent_text: accent,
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

pub(crate) fn cursor_phase(ctx: &egui::Context, elapsed: std::time::Duration) -> f32 {
    use std::time::Duration;
    let ms = (elapsed.as_millis() % 1200) as u64;
    let phase = ms % 600;
    ctx.request_repaint_after(Duration::from_millis(if phase < 460 {
        460 - phase
    } else {
        25
    }));
    let t = (phase.saturating_sub(460) as f32 / 140.).min(1.);
    let fade = t * t * (3. - 2. * t);
    if ms < 600 {
        1. - 0.84 * fade
    } else {
        0.16 + 0.84 * fade
    }
}

pub struct TerminalStyle<'a> {
    pub search: Option<&'a crate::search::Search>,
    pub font: &'a FontId,
    pub step: Vec2,
    pub colors: &'a [C; COUNT],
    pub settings: &'a crate::config::Settings,
    pub hints: bool,
    pub language: usize,
}

/// ConPTY and the renderer must agree on how many complete cells fit in a pane.
pub(crate) fn grid_bounds(rect: Rect, step: Vec2, padding: u8) -> (Pos2, (u16, u16)) {
    let pad = (padding as f32)
        .min(((rect.height() - step.y * 2.) / 2.).max(0.))
        .min(((rect.width() - step.x * 2.) / 2.5).max(0.));
    let inset = vec2((pad * 1.25).round(), pad);
    let cols = ((rect.width() - inset.x * 2.) / step.x).clamp(2., 600.) as u16;
    let rows = ((rect.height() - inset.y * 2.) / step.y).clamp(2., 300.) as u16;
    (rect.min + inset, (rows, cols))
}

type Cell = (u16, u16);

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

pub enum Interaction {
    Open(LocalLink),
    Focus,
    Paste,
    None,
}

pub struct Pane {
    pub targets: Option<Targets>,
    pub last_visit: u64,
    grid: grid::Grid,
    last_input: std::time::Instant,
    mouse: mouse::Mouse,
    transcript: transcript::Transcript,
    pub attachments: attachments::Attachments,
    pub project: crate::project::Project,
    pub hint: Option<crate::hints::Hint>,
    hint_blocked_at: Option<u64>,
    pub dismissed: bool,
    pub title: String,
    pub session: Session,
    selection: Option<Selection>,
    word_anchor: Option<Cell>,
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
            targets: None,
            last_visit: 0,
            grid: Default::default(),
            last_input: std::time::Instant::now(),
            mouse: Default::default(),
            transcript: Default::default(),
            attachments: Default::default(),
            title: String::new(),
            hint: None,
            hint_blocked_at: None,
            project: Default::default(),
            dismissed: false,
            session,
            selection: None,
            word_anchor: None,
            motion: ScrollMotion::default(),
        }
    }

    pub fn copy(&mut self, ctx: &egui::Context) -> bool {
        if let Some((_, text)) = self.selected_input() {
            ctx.copy_text(text);
            self.clear_selection();
            return true;
        }
        if let Some(sel) = self.selection.take() {
            let parser = self.session.parser.lock().unwrap();
            ctx.copy_text(sel.text(self.transcript.screen(parser.screen())));
            true
        } else {
            false
        }
    }

    pub fn send(&mut self, data: impl Into<Vec<u8>>) {
        self.word_anchor = None;
        self.dismissed = false;
        self.hint = None;
        // A repaint can precede the shell echo. Don't offer the old suffix
        // again in that frame, especially when Right is held down.
        self.hint_blocked_at = Some(self.session.revision());
        self.motion = ScrollMotion::default();
        self.transcript = Default::default();
        self.selection = None;
        self.last_input = std::time::Instant::now();
        let data = data.into();
        if data == b"\r" {
            self.attachments
                .submit(self.session.parser.lock().unwrap().screen());
        }
        self.session.send(data);
    }

    pub fn scroll(&mut self, lines: isize) {
        self.word_anchor = None;
        self.transcript = Default::default();
        self.selection = None;
        let mut parser = self.session.parser.lock().unwrap();
        let before = parser.screen().scrollback();
        let offset = before.saturating_add_signed(lines);
        parser.screen_mut().set_scrollback(offset.min(HISTORY));
        self.motion.remaining += parser.screen().scrollback() as f32 - before as f32;
    }

    pub fn highlight(&mut self, hit: crate::search::Hit) {
        self.word_anchor = None;
        self.transcript = Default::default();
        self.motion = ScrollMotion::default();
        let mut parser = self.session.parser.lock().unwrap();
        let rows = usize::from(parser.screen().size().0.get());
        parser
            .screen_mut()
            .set_scrollback(hit.depth.saturating_sub(rows / 2));
        let base = parser.screen().scrollback() + rows - 1;
        if let Some(row) = base.checked_sub(hit.depth).filter(|r| *r < rows) {
            self.selection = Some(Selection((row as u16, hit.left), (row as u16, hit.right)));
        }
    }

    pub fn clear_selection(&mut self) {
        self.word_anchor = None;
        self.selection = None;
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        index: usize,
        rect: Rect,
        active: bool,
        theme: Theme,
        style: &TerminalStyle<'_>,
    ) -> Interaction {
        let TerminalStyle {
            search,
            font,
            step,
            colors,
            settings,
            hints,
            language,
        } = *style;
        let crate::config::Settings {
            cursor,
            color_prompt,
            mouse_reporting,
            copy_selection,
            padding,
            ..
        } = *settings;
        let background = colors[palette::BACKGROUND];
        let accent = colors[palette::ACCENT];
        let muted = crate::ui::mix(background, colors[palette::TEXT], 0.66);
        let (origin, (rows, cols)) = grid_bounds(rect, step, padding);
        if self.session.size != (rows, cols) {
            self.word_anchor = None;
            self.transcript = Default::default();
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
        let reported = mouse_reporting && self.mouse.report(&self.session, &response, point);
        let paged = !reported
            && self
                .transcript
                .handle(&self.session, &response, step.y, theme.motion);
        if paged {
            self.clear_selection();
        }
        if response.is_pointer_button_down_on() || response.clicked() {
            self.word_anchor = None;
        }
        if reported {
            self.transcript = Default::default();
        }
        if response.hovered() && !reported && !paged && !ui.input(|i| i.modifiers.ctrl) {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            let lines = self.motion.lines(scroll);
            if lines != 0 {
                self.scroll(lines);
            }
        }
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        let grid = Rect::from_min_size(origin, vec2(cols as f32 * step.x, rows as f32 * step.y));
        let link = response
            .hover_pos()
            .filter(|pos| ctrl && self.motion.remaining == 0. && grid.contains(*pos))
            .and_then(|pos| {
                Link::at(
                    self.transcript
                        .screen(self.session.parser.lock().unwrap().screen()),
                    point(pos),
                )
            });
        let picture = response
            .hover_pos()
            .filter(|_| !reported && self.motion.remaining == 0.)
            .and_then(|pos| {
                let cell = point(pos);
                let parser = self.session.parser.lock().unwrap();
                if !parser.callbacks().codex(parser.screen()) {
                    return None;
                }
                self.attachments
                    .hover(self.transcript.screen(parser.screen()), cell)
                    .map(|(pic, left, right)| {
                        let at = origin + vec2(left as f32 * step.x, cell.0 as f32 * step.y);
                        let bounds =
                            Rect::from_min_size(at, vec2(f32::from(right - left) * step.x, step.y));
                        attachments::preview(&response, pic);
                        bounds
                    })
            });
        if response.clicked() && !reported && picture.is_none() {
            self.selection = None;
            if let Some(pos) = response.interact_pointer_pos().filter(|_| !ctrl) {
                let cell = point(pos);
                if response.triple_clicked() {
                    self.selection = Some(Selection::line(
                        self.transcript
                            .screen(self.session.parser.lock().unwrap().screen()),
                        cell.0,
                    ));
                } else if response.double_clicked() {
                    self.selection = Some(Selection::word(
                        self.transcript
                            .screen(self.session.parser.lock().unwrap().screen()),
                        cell,
                    ));
                }
            }
        }
        if response.dragged() && !reported {
            if let (Some(a), Some(b)) = (
                ui.input(|i| i.pointer.press_origin()),
                response.interact_pointer_pos(),
            ) {
                self.selection = Some(Selection(point(a), point(b)));
            }
        }
        let mut paste = false;
        if response.secondary_clicked() && !reported && link.is_none() && picture.is_none() && !ctrl
        {
            paste = !self.copy(ui.ctx());
        } else if copy_selection
            && !reported
            && (response.drag_stopped_by(egui::PointerButton::Primary)
                || response.double_clicked()
                || response.triple_clicked())
        {
            if let Some(selection) = self.selection {
                let parser = self.session.parser.lock().unwrap();
                ui.ctx()
                    .copy_text(selection.text(self.transcript.screen(parser.screen())));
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
        let mut painter = ui.painter_at(grid);
        // Keep terminal colours accurate while previewing appearance settings.
        painter.set_fade_to_color(None);
        let mut parser = self.session.parser.lock().unwrap();
        self.session.acknowledge();
        let revision = self.session.revision();
        let history = parser.screen().scrollback_len();
        let target = parser.screen().scrollback();
        let visual = (target as f32 - lag).max(0.);
        let first = visual.ceil() as usize;
        let fraction = first as f32 - visual;
        let codex = parser.callbacks().codex(parser.screen());
        let selection = self.word_selection(parser.screen()).or(self.selection);
        let (window, display, fraction) = match self.transcript.view() {
            Some((window, view, offset)) if codex => (Some(window), view, offset),
            _ => (None, parser.screen_mut(), fraction),
        };
        let changed = self.grid.update(
            display,
            grid::Key {
                codex,
                window,
                revision,
                first,
                extra: window.is_none() && fraction > 0.,
                selection,
                colors: *colors,
                color_prompt,
                syntax: settings.syntax,
                separators: settings.separators,
            },
        );
        let screen = parser.screen();
        if changed {
            self.attachments
                .observe(screen, parser.callbacks().codex(screen));
        }
        let show_cursor = active && !moving && target == 0 && !screen.hide_cursor();
        let (r, c) = screen.cursor_position();
        if changed && target == 0 && !screen.alternate_screen() {
            if let Some(dir) = crate::hints::directory(screen, self.session.profile.name) {
                self.session.directory = Some(dir);
            }
        }
        let show_hint = hints
            && show_cursor
            && !self.dismissed
            && self.hint_blocked_at != Some(revision)
            && selection.is_none();
        let prompt = if show_hint {
            crate::hints::prompt(screen, self.session.profile.name)
        } else {
            None
        };
        let highlight = settings.current_line
            && show_cursor
            && !screen.alternate_screen()
            && prompt_end(screen, r, cols) > 0;
        drop(parser);
        if highlight {
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(rect.left() + 2., origin.y + r as f32 * step.y),
                    vec2(rect.width() - 4., step.y),
                ),
                0.,
                accent.gamma_multiply(0.065),
            );
        }
        self.grid
            .paint(&painter, origin, fraction, step, font, background);
        if let Some(search) = search.filter(|_| active && !moving) {
            for hit in search.visible(revision, target, rows) {
                let row = target + usize::from(rows) - 1 - hit.depth;
                let top = origin + vec2(hit.left as f32 * step.x, row as f32 * step.y);
                let width = (hit.right - hit.left + 1) as f32 * step.x;
                painter.rect_filled(
                    Rect::from_min_size(top, vec2(width, step.y)),
                    2.,
                    accent.gamma_multiply(0.20),
                );
            }
        }
        let mut open = None;
        if let Some(bounds) = picture {
            attachments::highlight(&response, &painter, bounds, accent, ui.ctx());
        } else if let Some(link) = link {
            open = link.show(&painter, &response, origin, step, cols, accent);
        }
        links::paint_copy_mark(&response, theme);
        self.hint = None;
        if show_cursor {
            let pos = origin + vec2(c.min(cols - 1) as f32 * step.x, r as f32 * step.y);
            let blink = if settings.blink && theme.motion && ui.input(|i| i.focused) {
                cursor_phase(ui.ctx(), self.last_input.elapsed())
            } else {
                1.
            };
            let ink = colors[palette::CURSOR]
                .gamma_multiply(blink * settings.cursor_opacity as f32 / 100.);
            if let Some(prompt) = prompt {
                self.project.refresh(&prompt, ui.ctx());
                self.hint = crate::hints::suggest(&prompt, &self.project, language);
                if let Some(hint) = &self.hint {
                    let inline = prompt.fits(hint);
                    if inline {
                        painter.text(
                            pos + vec2(0., step.y * 0.5),
                            Align2::LEFT_CENTER,
                            &hint.suffix,
                            font.clone(),
                            muted,
                        );
                    }
                    let tip = if hint.next_word() != hint.suffix {
                        format!("{}   ·   →    Ctrl+→", hint.description)
                    } else {
                        format!("{}   ·   →", hint.description)
                    };
                    let bounds = painter.clip_rect();
                    let galley = if inline {
                        painter.layout_no_wrap(tip, FontId::proportional(12.), theme.text)
                    } else {
                        // Keep the entire suffix visible near the right edge.
                        painter.layout(
                            format!("{}{}  →", prompt.command(), hint.suffix),
                            FontId::monospace(13.),
                            theme.text,
                            (bounds.width() - 22.).max(1.),
                        )
                    };
                    let size = galley.size() + vec2(18., 8.);
                    let y = if pos.y + step.y + size.y <= bounds.bottom() {
                        pos.y + step.y
                    } else {
                        pos.y - size.y
                    };
                    if size.x < bounds.width() && y >= bounds.top() {
                        let at = pos2(pos.x.min(bounds.right() - size.x), y);
                        painter.rect_filled(Rect::from_min_size(at, size), 7., theme.active);
                        painter.galley(at + vec2(9., 4.), galley, theme.text);
                    } else if !inline {
                        self.hint = None;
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
        let painter = ui.painter_at(rect);
        if history > 0 && rect.height() > 80. && !reported {
            let track = Rect::from_min_size(
                rect.right_top() + vec2(-13., 6.),
                vec2(9., rect.height() - 12.),
            );
            let hit = ui.interact(
                track,
                response.id.with("scrollbar"),
                Sense::click_and_drag(),
            );
            let h = (track.height() * rows as f32 / (history as f32 + rows as f32)).max(25.);
            let travel = track.height() - h;
            let grip = Rect::from_min_size(
                track.min + vec2(0., travel * (1. - target as f32 / history as f32)),
                vec2(track.width(), h),
            );
            let hover = theme.hover(&hit);
            if target > 0 || hover > 0. || hit.dragged() {
                painter.rect_filled(
                    grip.shrink2(vec2(2. - hover, 0.)),
                    4.,
                    muted.gamma_multiply(0.45 + hover * 0.45),
                );
            }
            if let Some(pos) = hit
                .interact_pointer_pos()
                .filter(|_| hit.clicked() || hit.dragged())
            {
                let progress = ((pos.y - track.top() - h / 2.) / travel).clamp(0., 1.);
                let offset = ((1. - progress) * history as f32).round() as isize;
                self.scroll(offset - target as isize);
                self.motion = ScrollMotion::default();
                ui.ctx().request_repaint();
            }
        }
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
        if let Some(targets) = &self.targets {
            if !active
                || !targets.valid(&self.session)
                || response.clicked()
                || response.drag_started()
            {
                self.targets = None;
            } else {
                targets.paint(&painter, origin, step, theme);
            }
        }
        if let Some(local) = open {
            Interaction::Open(local)
        } else if paste {
            Interaction::Paste
        } else if response.clicked() || response.drag_started() {
            Interaction::Focus
        } else {
            Interaction::None
        }
    }
}

#[test]
fn terminal_palette_and_prompt_detection() {
    let mut scheme = palette::Palette::default();
    scheme.overrides[scheme.preset][1] = Some(C::from_rgb(207, 34, 11));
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
    let mut p = crate::session::new_parser(4, 40, 0);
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
    let mut p = crate::session::new_parser(3, 10, 0);
    p.process("abc\r\nПривет".as_bytes());
    assert_eq!(Selection((1, 2), (0, 1)).text(p.screen()), "bc\r\nПри");
}
