mod dropdown;

use crate::config::Settings;
use eframe::egui::{Context, ViewportCommand, WindowLevel};
use std::sync::LazyLock;
use windows_sys::core::w;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
};

// Snap is a separate window state, even when the window reports SW_SHOWNORMAL.
// Resolve once so Velox can still launch on Windows 10 before version 1903.
fn is_snapped(hwnd: HWND) -> bool {
    type IsWindowArranged = unsafe extern "system" fn(HWND) -> windows_sys::core::BOOL;
    static ARRANGED: LazyLock<Option<IsWindowArranged>> = LazyLock::new(|| {
        // SAFETY: user32 is linked for the process lifetime. The signature
        // matches the documented BOOL IsWindowArranged(HWND) export.
        unsafe {
            let module = GetModuleHandleW(w!("user32.dll"));
            let proc = GetProcAddress(module, c"IsWindowArranged".as_ptr().cast())?;
            let check: IsWindowArranged = std::mem::transmute(proc);
            Some(check)
        }
    });
    // SAFETY: this is the current viewport's live handle on its UI thread.
    ARRANGED.is_some_and(|check| unsafe { check(hwnd) != 0 })
}

fn rounded_corners(enabled: bool, viewport: &eframe::egui::ViewportInfo, snapped: bool) -> bool {
    enabled
        && !snapped
        && !viewport.maximized.unwrap_or(false)
        && !viewport.fullscreen.unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Dialog {
    Font,
    Theme,
    Import,
    Export,
}

#[derive(Default)]
pub struct Window {
    dropdown: dropdown::DropDown,
    pub dialog: Option<Dialog>,
    pub pending_import: Option<Settings>,
    pub theme_error: Option<&'static str>,
    pub font_error: Option<&'static str>,
    pub blur_failed: bool,
    composition: Option<(isize, u8, bool)>,
    pub alpha_unavailable: bool,
    topmost: Option<bool>,
    corners: Option<(bool, i32, i32, i32)>,
    native_corners: Option<bool>,
}

impl Window {
    pub fn release_shortcut(&mut self) {
        self.dropdown = Default::default();
    }

    pub fn toggle_dropdown(&mut self) {
        self.dropdown.toggle();
    }

    pub fn dropdown_active(&self) -> bool {
        self.dropdown.active()
    }

    pub fn shortcut_failed(&self) -> bool {
        self.dropdown.shortcut_failed()
    }

    pub fn update(&mut self, handle: isize, ctx: &Context, settings: &Settings, primary: bool) {
        let hwnd = handle as _;
        self.dropdown.update(hwnd, ctx, settings, primary);
        if self.composition.is_none_or(|(h, _, _)| h != handle) {
            crate::images::listen(handle);
        }
        let topmost = settings.topmost || self.dropdown_active();
        if self.topmost != Some(topmost) {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if topmost {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            }));
            self.topmost = Some(topmost);
        }
        let alpha = settings.transparency_for(ctx.input(|i| i.focused));
        let blur = settings.blur && alpha > 0;
        let next = (handle, alpha, blur);
        if self.composition != Some(next) {
            // The slider runs after the background has already been painted.
            // Always schedule the matching frame, even when blur is unchanged.
            ctx.request_repaint();
        }
        let previous = self.composition.replace(next);
        if previous.map(|(h, a, b)| (h, a > 0, b)) != Some((handle, alpha > 0, blur)) {
            // Disabling an accent can reset DWM's per-pixel composition.
            if previous.is_some_and(|(_, _, b)| b) && !blur {
                set_blur(hwnd, false);
            }
            // Use DWM composition with the normal 8-bit alpha framebuffer.
            // Requesting WGL_TRANSPARENT_ARB instead requires a colour-key format
            // that many Windows OpenGL drivers don't expose.
            // SAFETY: the HWND belongs to this frame. DWM copies the blur region.
            self.alpha_unavailable = unsafe {
                let region = CreateRectRgn(0, 0, -1, -1);
                if region.is_null() {
                    true
                } else {
                    let params = DWM_BLURBEHIND {
                        dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                        fEnable: 1,
                        hRgnBlur: region,
                        fTransitionOnMaximized: 0,
                    };
                    let result = DwmEnableBlurBehindWindow(hwnd, &params);
                    DeleteObject(region);
                    result < 0
                }
            };
            self.blur_failed = blur && !set_blur(hwnd, true);
        }
        // A window can snap or detach without changing size. Check its state
        // before comparing the cached shape for both DWM and the Win10 region.
        let snapped = settings.rounded && is_snapped(hwnd);
        let rounded = ctx.input(|i| rounded_corners(settings.rounded, i.viewport(), snapped));
        let scale = ctx.pixels_per_point();
        let size = ctx.screen_rect().size() * scale;
        let width = size.x.round() as i32;
        let height = size.y.round() as i32;
        let diameter = (20. * scale).round() as i32;
        let shape = (rounded, width, height, diameter);
        if self.corners == Some(shape) || width <= 0 || height <= 0 {
            return;
        }
        self.corners = Some(shape);
        if self.native_corners != Some(false) {
            let pref = if rounded {
                DWMWCP_ROUND
            } else {
                DWMWCP_DONOTROUND
            };
            // SAFETY: pref is a live DWM_WINDOW_CORNER_PREFERENCE for the whole call.
            let result = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    std::ptr::from_ref(&pref).cast(),
                    std::mem::size_of_val(&pref) as u32,
                )
            };
            self.native_corners = Some(result >= 0);
            if result >= 0 {
                return;
            }
        }
        // Windows 10 does not support DWMWA_WINDOW_CORNER_PREFERENCE.
        // SAFETY: SetWindowRgn takes ownership on success only. A null region
        // restores rectangular bounds for Snap, maximize and fullscreen.
        unsafe {
            if rounded {
                let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
                if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
                    DeleteObject(region);
                }
            } else {
                SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            }
        }
    }
}

fn set_blur(hwnd: HWND, enabled: bool) -> bool {
    // Windows 11 22H2+ provides a documented desktop acrylic backdrop.
    let mode = if enabled {
        DWMSBT_TRANSIENTWINDOW
    } else {
        DWMSBT_NONE
    };
    // SAFETY: HWND belongs to the calling UI thread, all buffers live through each call.
    unsafe {
        if DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            std::ptr::from_ref(&mode).cast(),
            std::mem::size_of_val(&mode) as u32,
        ) >= 0
        {
            return true;
        }
        // Windows 10: dynamically resolve the optional WCA_ACCENT_POLICY API.
        #[repr(C)]
        struct Attribute {
            id: u32,
            data: *mut [u32; 4],
            size: usize,
        }
        type SetAttribute =
            unsafe extern "system" fn(windows_sys::Win32::Foundation::HWND, *mut Attribute) -> i32;
        let module = GetModuleHandleW(w!("user32.dll"));
        let Some(proc) = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast())
        else {
            return false;
        };
        let apply: SetAttribute = std::mem::transmute(proc);
        let mut policy = [if enabled { 3u32 } else { 0 }, 0, 0, 0];
        let mut attr = Attribute {
            id: 19,
            size: std::mem::size_of_val(&policy),
            data: &mut policy,
        };
        apply(hwnd, &mut attr) != 0
    }
}

pub fn file_dialog(handle: isize, kind: Dialog) -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 32768];
    let save = kind == Dialog::Export;
    if save {
        for (out, ch) in buf.iter_mut().zip("velox-settings.json".encode_utf16()) {
            *out = ch;
        }
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: handle as _,
        lpstrDefExt: if save { w!("json") } else { std::ptr::null() },
        lpstrFilter: match kind {
            Dialog::Theme => match crate::i18n::language() {
                1 => w!("Color scheme (*.json)\0*.json\0"),
                2 => w!("Paleta de colores (*.json)\0*.json\0"),
                _ => w!("Цветовая схема (*.json)\0*.json\0"),
            },
            Dialog::Font => match crate::i18n::language() {
                1 => w!("Fonts (*.ttf, *.otf)\0*.ttf;*.otf\0"),
                2 => w!("Fuentes (*.ttf, *.otf)\0*.ttf;*.otf\0"),
                _ => w!("Шрифты (*.ttf, *.otf)\0*.ttf;*.otf\0"),
            },
            Dialog::Import | Dialog::Export => w!("Velox Terminal (*.json)\0*.json\0"),
        },
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    // SAFETY: modal call with a live parent and a writable UTF-16 buffer of nMaxFile units.
    if unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    } == 0
    {
        return None;
    }
    String::from_utf16(&buf[..buf.iter().position(|&x| x == 0)?]).ok()
}

#[test]
fn snap_temporarily_squares_a_floating_window_without_a_resize() {
    let mut viewport = eframe::egui::ViewportInfo::default();
    assert!(rounded_corners(true, &viewport, false));
    assert!(!rounded_corners(true, &viewport, true));
    assert!(rounded_corners(true, &viewport, false));
    assert!(!rounded_corners(false, &viewport, false));
    viewport.maximized = Some(true);
    assert!(!rounded_corners(true, &viewport, false));
    viewport.maximized = Some(false);
    viewport.fullscreen = Some(true);
    assert!(!rounded_corners(true, &viewport, false));
}
