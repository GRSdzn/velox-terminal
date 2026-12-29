//! Windows delivers a paste shortcut to egui-winit even when the clipboard
//! only contains a bitmap. In that case winit emits no text event. Intercept
//! just that case, without polling or altering the system clipboard.
use crate::{i18n::tr, project::local};
use anyhow::{ensure, Context, Result};
use arboard::ImageData;
use image::{
    codecs::png::{CompressionType, FilterType, PngEncoder},
    ExtendedColorType, ImageEncoder,
};
use std::{cell::Cell, fs, path::Path};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::InvalidateRect,
    System::DataExchange::GetClipboardSequenceNumber,
    UI::{
        Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_INSERT, VK_MENU, VK_SHIFT, VK_V},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{WM_KEYDOWN, WM_NCDESTROY},
    },
};

thread_local! {
    static PASTE:Cell<Option<(isize,u32)>>=const{Cell::new(None)};
}

pub fn listen(handle: isize) {
    // SAFETY: called by the window owner, with no borrowed callback data.
    unsafe {
        SetWindowSubclass(handle as HWND, Some(message), 0x56494d47, 0);
    }
}

pub fn available() -> bool {
    use clipboard_win::{formats::CF_DIBV5, is_format_avail, register_format};
    is_format_avail(CF_DIBV5) || register_format("PNG").is_some_and(|id| is_format_avail(id.into()))
}

unsafe extern "system" fn message(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 calls this on the owning UI thread with a live HWND.
    unsafe {
        if msg == WM_NCDESTROY {
            if PASTE.get().is_some_and(|(h, _)| h == hwnd as isize) {
                PASTE.set(None);
            }
            RemoveWindowSubclass(hwnd, Some(message), id);
        } else if msg == WM_KEYDOWN
            && ((w == VK_V as usize && GetKeyState(VK_CONTROL as i32) < 0)
                || (w == VK_INSERT as usize && GetKeyState(VK_SHIFT as i32) < 0))
            && GetKeyState(VK_MENU as i32) >= 0
            && !clipboard_win::is_format_avail(clipboard_win::formats::CF_UNICODETEXT)
            && available()
        {
            if l & (1 << 30) == 0 {
                PASTE.set(Some((hwnd as isize, GetClipboardSequenceNumber())));
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            return 0;
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

pub fn take(hwnd: isize) -> bool {
    let Some((handle, seq)) = PASTE.get() else {
        return false;
    };
    if handle != hwnd {
        return false;
    }
    PASTE.set(None);
    // SAFETY: read-only Win32 call without pointer parameters.
    seq == unsafe { GetClipboardSequenceNumber() }
}

use eframe::egui;

pub struct Picture {
    pub file: tempfile::TempPath,
    pub thumbnail: egui::TextureHandle,
    pub dimensions: [usize; 2],
}

impl Picture {
    pub fn from_clipboard(ctx: &egui::Context) -> Result<Self> {
        Self::prepare(
            ctx,
            &std::env::current_exe()?,
            &arboard::Clipboard::new()?.get_image()?,
        )
    }

    pub fn prepare(ctx: &egui::Context, base: &Path, image: &ImageData<'_>) -> Result<Self> {
        let file = encode(base, "pastes", image)?;
        let dimensions = [image.width, image.height];
        let scale = (192. / image.width as f64)
            .min(124. / image.height as f64)
            .min(1.);
        let [w, h] = dimensions.map(|n| ((n as f64 * scale).round() as usize).max(1));
        // Sample only the preview pixels. Do not retain the full clipboard bitmap.
        let mut pixels = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let offset = (y * image.height / h * image.width + x * image.width / w) * 4;
                pixels.extend_from_slice(&image.bytes[offset..offset + 4]);
            }
        }
        let thumbnail = ctx.load_texture(
            "image preview",
            egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels),
            egui::TextureOptions::LINEAR,
        );
        Ok(Self {
            file,
            thumbnail,
            dimensions,
        })
    }

    pub fn keep(&mut self) {
        self.file.disable_cleanup(true);
    }
}

pub fn paste_document(document: &Path) -> Result<String> {
    let image = arboard::Clipboard::new()?.get_image()?;
    save_document(document, &image)
}

fn save_document(base: &Path, image: &ImageData<'_>) -> Result<String> {
    let file = encode(base, "assets", image)?;
    let name = file
        .file_name()
        .and_then(|s| s.to_str())
        .context(tr("Cannot paste this image"))?;
    let link = format!("assets/{name}");
    let ext = base
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    file.keep()?;
    Ok(if matches!(ext.as_str(), "md" | "mdx" | "markdown") {
        format!("![image]({link})")
    } else {
        link
    })
}

fn encode(base: &Path, folder: &str, image: &ImageData<'_>) -> Result<tempfile::TempPath> {
    let invalid = tr("Cannot paste this image");
    let pixels = image.width.checked_mul(image.height).context(invalid)?;
    ensure!(
        (1..=25_000_000).contains(&pixels) && image.bytes.len() == pixels * 4,
        invalid
    );
    let parent = base.parent().context(invalid)?;
    ensure!(local(parent), tr("Local directory unavailable"));
    let dir = parent.join(folder);
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    ensure!(
        local(&dir) && dir.is_dir(),
        tr("Local directory unavailable")
    );
    let mut tmp = tempfile::Builder::new()
        .prefix("velox-")
        .suffix(".png")
        .tempfile_in(&dir)?;
    PngEncoder::new_with_quality(
        tmp.as_file_mut(),
        CompressionType::Fast,
        FilterType::Adaptive,
    )
    .write_image(
        &image.bytes,
        image.width as u32,
        image.height as u32,
        ExtendedColorType::Rgba8,
    )?;
    Ok(tmp.into_temp_path())
}

#[test]
fn picture_paste_encodes_rgba_and_inserts_only_a_reference() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("пример.md");
    let img = ImageData {
        width: 2,
        height: 1,
        bytes: vec![0, 255, 1, 255, 10, 20, 30, 40].into(),
    };
    let link = save_document(&base, &img).unwrap();
    let file = link
        .strip_prefix("![image](")
        .unwrap()
        .strip_suffix(')')
        .unwrap();
    assert!(file.starts_with("assets/velox-"));
    let bytes = image::open(root.path().join(file))
        .unwrap()
        .to_rgba8()
        .into_raw();
    assert_eq!(bytes, img.bytes.as_ref());
    let plain = save_document(&base.with_extension("txt"), &img).unwrap();
    assert_ne!(file, plain);
    assert!(root.path().join(plain).is_file());
    let picture = Picture::prepare(&egui::Context::default(), &base, &img).unwrap();
    let shell = crate::paths::quote("CMD", &picture.file).unwrap();
    assert!(shell.starts_with('"') && shell.ends_with('"') && shell.contains(r"\pastes\"));
    let path = Path::new(shell.trim_matches('\u{22}'));
    assert!(path.is_file());
    drop(picture);
    assert!(!path.exists());
}
