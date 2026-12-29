//! Drop-down mode uses the existing window and its UI message loop.
use crate::{
    config::Settings,
    keys::{Action, Chord},
};
use eframe::egui::{Context, Key, ViewportCommand};
use std::{cell::Cell, mem::size_of};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, InvalidateRect, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    },
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const ID: i32 = 0x564c;

#[derive(Clone, Copy, Default)]
struct Request {
    from_background: bool,
    minimized: Option<WINDOWPLACEMENT>,
    fullscreen: bool,
}

// The callback runs on the window thread. Store only values, never a pointer
// into the Rust app, which can move or be dropped before the HWND is destroyed.
thread_local! {
    static INVOCATION: Cell<Option<Request>> = const { Cell::new(None) };
}

fn placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut place = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: hwnd belongs to this UI, and place is sized and writable.
    (unsafe { GetWindowPlacement(hwnd, &mut place) } != 0).then_some(place)
}

unsafe extern "system" fn on_message(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 invokes this callback on the owning thread during
    // message dispatch. Do not retain native handles past window destruction.
    unsafe {
        if message == WM_HOTKEY && w == ID as usize {
            if IsWindowEnabled(hwnd) != 0 {
                let minimized = if IsIconic(hwnd) != 0 {
                    placement(hwnd)
                } else {
                    None
                };
                let request = Request {
                    from_background: GetForegroundWindow() != hwnd || minimized.is_some(),
                    minimized,
                    fullscreen: false,
                };
                if minimized.is_some() {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
                INVOCATION.set(Some(request));
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            return 0;
        }
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(on_message), id);
            UnregisterHotKey(hwnd, ID);
        }
        DefSubclassProc(hwnd, message, w, l)
    }
}

fn hotkey(chord: Chord) -> Option<(u32, u32)> {
    let key = chord.key;
    let vk = match key {
        Key::Space => VK_SPACE,
        Key::Backtick => VK_OEM_3,
        Key::Enter => VK_RETURN,
        Key::Comma => VK_OEM_COMMA,
        Key::Period => VK_OEM_PERIOD,
        Key::Minus => VK_OEM_MINUS,
        Key::Equals => VK_OEM_PLUS,
        Key::ArrowUp => VK_UP,
        Key::ArrowDown => VK_DOWN,
        Key::ArrowLeft => VK_LEFT,
        Key::ArrowRight => VK_RIGHT,
        k if (Key::A..=Key::Z).contains(&k) => VK_A + (k as u16 - Key::A as u16),
        k if (Key::Num0..=Key::Num9).contains(&k) => VK_0 + (k as u16 - Key::Num0 as u16),
        k if (Key::F1..=Key::F24).contains(&k) => VK_F1 + (k as u16 - Key::F1 as u16),
        _ => return None,
    };
    let mut modifiers = MOD_NOREPEAT;
    if chord.ctrl {
        modifiers |= MOD_CONTROL;
    }
    if chord.alt {
        modifiers |= MOD_ALT;
    }
    if chord.shift {
        modifiers |= MOD_SHIFT;
    }
    Some((modifiers, u32::from(vk)))
}

struct Registration(isize);

impl Registration {
    fn new(hwnd: HWND, chord: Chord) -> Option<Self> {
        let (modifiers, key) = hotkey(chord)?;
        // SAFETY: both registration and unregistration use the same UI
        // thread, HWND and callback; no borrowed app data is passed.
        unsafe {
            if SetWindowSubclass(hwnd, Some(on_message), ID as usize, 0) == 0 {
                return None;
            }
            if RegisterHotKey(hwnd, ID, modifiers, key) == 0 {
                RemoveWindowSubclass(hwnd, Some(on_message), ID as usize);
                return None;
            }
        }
        Some(Self(hwnd as isize))
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let hwnd = self.0 as HWND;
        // SAFETY: WM_NCDESTROY may already have removed this exact subclass.
        // RemoveWindowSubclass fails in that case, so never unregister twice.
        unsafe {
            if RemoveWindowSubclass(hwnd, Some(on_message), ID as usize) != 0 {
                UnregisterHotKey(hwnd, ID);
            }
        }
        INVOCATION.set(None);
    }
}

#[derive(Default)]
pub(super) struct DropDown {
    enabled: bool,
    chord: Option<Chord>,
    registration: Option<Registration>,
    pending: Option<Request>,
    saved: Option<(WINDOWPLACEMENT, bool)>,
}

impl DropDown {
    pub(super) fn active(&self) -> bool {
        self.saved.is_some()
    }

    pub(super) fn shortcut_failed(&self) -> bool {
        self.enabled && self.registration.is_none()
    }

    pub(super) fn toggle(&mut self) {
        self.pending = Some(Request::default());
    }

    pub(super) fn update(&mut self, hwnd: HWND, ctx: &Context, settings: &Settings, primary: bool) {
        let chord = settings.keys.get(Action::DropDown);
        let enabled = primary && settings.global_dropdown;
        if self.enabled != enabled || self.chord != chord {
            self.registration = None;
            self.enabled = enabled;
            self.chord = chord;
            if self.enabled {
                self.registration = chord.and_then(|key| Registration::new(hwnd, key));
            }
            ctx.request_repaint();
        }
        let Some(mut req) = primary
            .then(|| INVOCATION.take())
            .flatten()
            .or(self.pending.take())
        else {
            return;
        };
        if self.active() && req.from_background {
            // The global shortcut already restored focus. Keep the overlay open.
            return;
        }
        if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            // winit controls geometry in fullscreen. Wait for the normal window
            // to return before reading or restoring its placement.
            req.fullscreen = true;
            self.pending = Some(req);
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            ctx.request_repaint();
            return;
        }
        if let Some((saved, fullscreen)) = &self.saved {
            // SAFETY: saved was read from GetWindowPlacement on this HWND.
            if unsafe { SetWindowPlacement(hwnd, saved) } != 0 {
                if *fullscreen {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
                }
                self.saved = None;
            }
        } else {
            if let Some(saved) = req.minimized.or_else(|| placement(hwnd)) {
                if expand(hwnd, ctx.pixels_per_point()) {
                    self.saved = Some((saved, req.fullscreen));
                } else {
                    // SAFETY: restore the previous state even if the global
                    // shortcut already brought a minimized window forward.
                    unsafe { SetWindowPlacement(hwnd, &saved) };
                }
            }
            if !self.active() && req.fullscreen {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
            }
        }
        ctx.request_repaint();
    }
}

fn expand(hwnd: HWND, scale: f32) -> bool {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: monitor is initialized, and all geometry operations use
    // physical coordinates for this live top-level window.
    unsafe {
        let display = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(display, &mut monitor) == 0 {
            return false;
        }
        let (x, y, w, h) = bounds(monitor.rcWork, scale);
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetWindowPos(hwnd, HWND_TOP, x, y, w, h, SWP_SHOWWINDOW) != 0
    }
}

fn bounds(work: RECT, scale: f32) -> (i32, i32, i32, i32) {
    let width = work.right - work.left;
    let height = work.bottom - work.top;
    let w = (width * 88 / 100)
        .max((540. * scale).ceil() as i32)
        .min(width);
    let h = (height / 2).max((320. * scale).ceil() as i32).min(height);
    (work.left + (width - w) / 2, work.top, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_uses_configured_key_and_disables_repeat() {
        let key = Action::DropDown.default_chord();
        assert_eq!(
            hotkey(key),
            Some((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, u32::from(VK_SPACE)))
        );
        for (binding, vk) in [("Alt+Z", VK_Z), ("Ctrl+9", VK_9), ("Shift+F11", VK_F11)] {
            assert_eq!(
                hotkey(Chord::parse(binding).unwrap()).unwrap().1,
                u32::from(vk)
            );
        }
    }

    #[test]
    fn respects_work_area_on_a_secondary_display() {
        let work = RECT {
            left: -2000,
            top: 40,
            right: 0,
            bottom: 1120,
        };
        assert_eq!(bounds(work, 1.5), (-1880, 40, 1760, 540));
        let compact = RECT {
            left: 20,
            top: 0,
            right: 820,
            bottom: 600,
        };
        assert_eq!(bounds(compact, 1.5), (20, 0, 800, 480));
    }
}
