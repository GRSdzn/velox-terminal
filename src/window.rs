mod dropdown;

use crate::config::Settings;
use eframe::egui::{Context, ViewportCommand, WindowLevel};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};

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
    blur: Option<bool>,
    initialized: bool,
    pub alpha_unavailable: bool,
    topmost: Option<bool>,
    corners: Option<(bool, i32, i32, i32)>,
    native_corners: Option<bool>,
}

impl Window {
    pub fn toggle_dropdown(&mut self) {
        self.dropdown.toggle();
    }

    pub fn dropdown_active(&self) -> bool {
        self.dropdown.active()
    }

    pub fn shortcut_failed(&self) -> bool {
        self.dropdown.shortcut_failed()
    }

    pub fn update(&mut self, frame: &eframe::Frame, ctx: &Context, settings: &Settings) {
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return;
        };
        let hwnd = win.hwnd.get() as _;
        self.dropdown.update(hwnd, ctx, settings);
        let topmost = settings.topmost || self.dropdown_active();
        if self.topmost != Some(topmost) {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if topmost {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            }));
            self.topmost = Some(topmost);
        }
        if !self.initialized {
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
            self.initialized = true;
        }

        let blur = settings.blur
            && (settings.transparency > 0
                || (settings.separate_inactive && settings.inactive_transparency > 0));
        if self.blur != Some(blur) {
            if blur || self.blur.is_some() {
                self.blur_failed = !set_blur(hwnd, blur) && blur;
                ctx.request_repaint();
            }
            self.blur = Some(blur);
        }
        let rounded = settings.rounded
            && ctx.input(|i| {
                let v = i.viewport();
                !v.maximized.unwrap_or(false) && !v.fullscreen.unwrap_or(false)
            });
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
        // restores rectangular bounds when maximizing or entering fullscreen.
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

fn set_blur(hwnd: windows_sys::Win32::Foundation::HWND, enabled: bool) -> bool {
    use windows_sys::core::w;
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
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

pub fn file_dialog(frame: &eframe::Frame, kind: Dialog) -> Option<String> {
    use windows_sys::core::w;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let RawWindowHandle::Win32(win) = frame.window_handle().ok()?.as_raw() else {
        return None;
    };
    let mut buf = vec![0u16; 32768];
    let save = kind == Dialog::Export;
    if save {
        for (out, ch) in buf.iter_mut().zip("velox-settings.json".encode_utf16()) {
            *out = ch;
        }
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: win.hwnd.get() as _,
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
