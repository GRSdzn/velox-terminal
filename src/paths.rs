//! Insert Explorer drops as arguments to the receiving shell without pressing Enter.
use crate::i18n::tr;
use eframe::egui::{self, Pos2};
use std::path::Path;

pub fn drop_position(ctx: &egui::Context) -> Option<Pos2> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    // OLE drag-and-drop can suspend normal cursor movement events.
    let mut point = POINT { x: 0, y: 0 };
    let origin = ctx.input(|i| i.viewport().inner_rect.map(|r| r.min));
    if let Some(origin) = origin {
        // SAFETY: point is writable storage for a single POINT.
        if unsafe { GetCursorPos(&mut point) } != 0 {
            return Some(
                (egui::vec2(point.x as f32, point.y as f32) / ctx.pixels_per_point()
                    - origin.to_vec2())
                .to_pos2(),
            );
        }
    }
    ctx.input(|i| i.pointer.hover_pos())
}

pub(crate) fn quote(profile: &str, path: &Path) -> Option<String> {
    let path = path.to_str()?;
    if path.chars().any(|c| c.is_control() || c == '"') {
        return None;
    }
    match profile {
        // CMD expands environment references even inside double quotes.
        "CMD" if path.contains(['%', '!']) => None,
        "CMD" => Some(format!("\"{path}\"")),
        "Git Bash" | "WSL" => {
            if path.get(1..3) != Some(":\\") || !path.as_bytes()[0].is_ascii_alphabetic() {
                return None;
            }
            let base = if profile == "WSL" { "/mnt/" } else { "/" };
            let drive = path[..1].to_ascii_lowercase();
            let rest = path[2..].replace('\\', "/").replace('\'', "'\\''");
            Some(format!("'{base}{drive}{rest}'"))
        }
        // PowerShell also recognizes typographic apostrophes as delimiters.
        _ if path.contains(['‘', '’', '‚', '‛']) => None,
        _ => Some(format!("'{}'", path.replace('\'', "''"))),
    }
}

pub fn arguments(profile: &str, files: &[egui::DroppedFile]) -> Result<String, &'static str> {
    let mut text = String::new();
    for file in files {
        let argument = file
            .path
            .as_deref()
            .and_then(|path| quote(profile, path))
            .ok_or_else(|| tr("This path cannot be safely quoted for this shell"))?;
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&argument);
    }
    Ok(text)
}

#[test]
fn shell_specific_path_quoting() {
    let path = Path::new(r"D:\проба & '2'\a.rs");
    assert_eq!(
        quote("PowerShell", path).unwrap(),
        r"'D:\проба & ''2''\a.rs'"
    );
    assert_eq!(quote("CMD", path).unwrap(), r#""D:\проба & '2'\a.rs""#);
    assert_eq!(
        quote("WSL", path).unwrap(),
        r"'/mnt/d/проба & '\''2'\''/a.rs'"
    );
    assert_eq!(quote("Git Bash", Path::new(r"C:\a b")).unwrap(), "'/c/a b'");
    assert!(quote("CMD", Path::new(r"D:\%test%")).is_none());
    assert!(quote("CMD", Path::new("x\ry")).is_none());
    assert!(quote("PowerShell", Path::new("x’y")).is_none());
    assert!(quote("WSL", Path::new(r"\\server\share")).is_none());
}
