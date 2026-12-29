//! Terminal mouse protocols. Holding Shift leaves the events with Velox.
use super::{Cell, Session};
use eframe::egui::{self, Event, PointerButton, Pos2};
use vt100::{MouseProtocolEncoding as Encoding, MouseProtocolMode as Mode};

#[derive(Default)]
pub(super) struct Mouse {
    down: Option<u8>,
    last: Option<Cell>,
    wheel: f32,
    pages: f32,
}

fn encode(encoding: Encoding, button: u8, release: bool, (row, col): Cell, out: &mut Vec<u8>) {
    use std::io::Write;
    let (x, y) = (col + 1, row + 1);
    if encoding == Encoding::Sgr {
        let end = if release { 'm' } else { 'M' };
        let _ = write!(out, "\x1b[<{button};{x};{y}{end}");
    } else {
        let limit = if encoding == Encoding::Utf8 {
            2015
        } else {
            223
        };
        if x > limit || y > limit {
            return;
        }
        out.extend_from_slice(b"\x1b[M");
        out.push(32 + if release { 3 } else { button });
        for value in [x + 32, y + 32] {
            if encoding == Encoding::Utf8 {
                let mut buf = [0; 4];
                out.extend_from_slice(
                    char::from_u32(u32::from(value))
                        .unwrap()
                        .encode_utf8(&mut buf)
                        .as_bytes(),
                );
            } else {
                out.push(value as u8);
            }
        }
    }
}

impl Mouse {
    // Some applications redraw an internal transcript without enabling a
    // mouse protocol or writing to scrollback. Keep precise touchpad deltas.
    pub fn transcript(&mut self, session: &Session, hit: &egui::Response) -> bool {
        if !hit.hovered() || !hit.enabled() || hit.ctx.input(|i| i.modifiers.any()) {
            self.pages = 0.;
            return false;
        }
        let delta = hit.ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } if !modifiers.any() => Some(match unit {
                        egui::MouseWheelUnit::Point => delta.y / 90.,
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                    }),
                    _ => None,
                })
                .sum::<f32>()
        });
        if delta == 0. {
            return false;
        }
        {
            let parser = session.parser.lock().unwrap();
            let screen = parser.screen();
            if !parser.callbacks().codex(screen) || screen.mouse_protocol_mode() != Mode::None {
                self.pages = 0.;
                return false;
            }
        }
        let pages = page_delta(&mut self.pages, delta);
        if pages != 0 {
            let key = if pages > 0 { b"\x1b[5~" } else { b"\x1b[6~" };
            session.send(key.repeat(pages.unsigned_abs() as usize));
        }
        true
    }

    pub fn report(
        &mut self,
        session: &Session,
        hit: &egui::Response,
        point: impl Fn(Pos2) -> Cell,
    ) -> bool {
        let (mode, encoding) = {
            let parser = session.parser.lock().unwrap();
            let screen = parser.screen();
            if screen.scrollback() != 0 {
                return false;
            }
            (
                screen.mouse_protocol_mode(),
                screen.mouse_protocol_encoding(),
            )
        };
        if mode == Mode::None || !hit.enabled() {
            self.down = None;
            self.last = None;
            self.wheel = 0.;
            return false;
        }
        let hovered = hit.hovered() || hit.is_pointer_button_down_on();
        let mut out = Vec::new();
        let handled = hit.ctx.input(|i| {
            if self.down.is_none() && (!hovered || i.modifiers.shift || i.modifiers.ctrl) {
                self.last = None;
                return false;
            }
            for event in &i.events {
                match event {
                    Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        ..
                    } => {
                        let code = match button {
                            PointerButton::Primary => 0,
                            PointerButton::Middle => 1,
                            PointerButton::Secondary => 2,
                            _ => continue,
                        };
                        if *pressed && hit.rect.contains(*pos) && hovered {
                            self.down = Some(code);
                            encode(encoding, code, false, point(*pos), &mut out);
                        } else if !pressed && self.down == Some(code) {
                            self.down = None;
                            if mode != Mode::Press {
                                encode(encoding, code, true, point(*pos), &mut out);
                            }
                        }
                    }
                    Event::PointerMoved(pos)
                        if mode == Mode::AnyMotion
                            || mode == Mode::ButtonMotion && self.down.is_some() =>
                    {
                        let cell = point(*pos);
                        if self.last != Some(cell) {
                            encode(encoding, 32 + self.down.unwrap_or(3), false, cell, &mut out);
                            self.last = Some(cell);
                        }
                    }
                    Event::MouseWheel { delta, unit, .. } if hovered => {
                        if let Some(pos) = i.pointer.hover_pos() {
                            self.wheel += match unit {
                                egui::MouseWheelUnit::Point => delta.y / 20.,
                                egui::MouseWheelUnit::Line => delta.y,
                                egui::MouseWheelUnit::Page => delta.y * 10.,
                            };
                            let steps = self.wheel.trunc();
                            self.wheel -= steps;
                            for _ in 0..(steps.abs() as usize).min(32) {
                                encode(
                                    encoding,
                                    if steps > 0. { 64 } else { 65 },
                                    false,
                                    point(pos),
                                    &mut out,
                                );
                            }
                        }
                    }
                    Event::WindowFocused(false) => {
                        self.down = None;
                        self.last = None;
                    }
                    _ => {}
                }
            }
            true
        });
        if !out.is_empty() {
            session.send(out);
        }
        handled
    }
}

fn page_delta(remainder: &mut f32, delta: f32) -> i32 {
    if remainder.signum() != delta.signum() {
        *remainder = 0.;
    }
    *remainder += delta;
    let pages = remainder.trunc();
    *remainder -= pages;
    (pages as i32).clamp(-3, 3)
}

#[test]
fn transcript_scroll_accumulates_and_changes_direction() {
    let mut r = 0.;
    assert_eq!(page_delta(&mut r, 0.6), 0);
    assert_eq!(page_delta(&mut r, 0.5), 1);
    assert_eq!(page_delta(&mut r, -1.), -1);
    assert_eq!(page_delta(&mut r, 12.), 3);
}

#[test]
fn mouse_reports_use_one_based_coordinates_and_bound_legacy_ranges() {
    let mut out = Vec::new();
    encode(Encoding::Sgr, 0, false, (7, 242), &mut out);
    encode(Encoding::Sgr, 0, true, (7, 242), &mut out);
    assert_eq!(out, b"\x1b[<0;243;8M\x1b[<0;243;8m");
    out.clear();
    encode(Encoding::Default, 0, false, (0, 260), &mut out);
    assert!(out.is_empty());
    encode(Encoding::Default, 0, false, (0, 0), &mut out);
    assert_eq!(out, b"\x1b[M !!");
}
