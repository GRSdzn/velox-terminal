use eframe::egui::{Key, Modifiers};

pub fn encode(key: Key, mods: Modifiers, application: bool) -> Option<Vec<u8>> {
    use Key::*;
    let modifier = 1 + mods.shift as u8 + 2 * mods.alt as u8 + 4 * mods.ctrl as u8;
    let ss3 = |end: char| {
        if modifier != 1 {
            format!("\x1b[1;{modifier}{end}")
        } else if application || matches!(end, 'P'..='S') {
            format!("\x1bO{end}")
        } else {
            format!("\x1b[{end}")
        }
    };
    let tilde = |n: u8| {
        if modifier == 1 {
            format!("\x1b[{n}~")
        } else {
            format!("\x1b[{n};{modifier}~")
        }
    };
    let seq = match key {
        Enter => "\r".into(),
        Tab if mods.shift => "\x1b[Z".into(),
        Tab => "\t".into(),
        Escape => "\x1b".into(),
        Backspace if mods.ctrl => "\x08".into(),
        Backspace => "\x7f".into(),
        ArrowUp => ss3('A'),
        ArrowDown => ss3('B'),
        ArrowRight => ss3('C'),
        ArrowLeft => ss3('D'),
        Home => ss3('H'),
        End => ss3('F'),
        Insert => tilde(2),
        Delete => tilde(3),
        PageUp => tilde(5),
        PageDown => tilde(6),
        F1 => ss3('P'),
        F2 => ss3('Q'),
        F3 => ss3('R'),
        F4 => ss3('S'),
        F5 => tilde(15),
        F6 => tilde(17),
        F7 => tilde(18),
        F8 => tilde(19),
        F9 => tilde(20),
        F10 => tilde(21),
        F11 => tilde(23),
        F12 => tilde(24),
        Space if mods.ctrl => return Some(vec![0]),
        _ if mods.ctrl && !mods.alt => {
            let name = key.name().as_bytes();
            if name.len() == 1 && name[0].is_ascii_uppercase() {
                return Some(vec![name[0] - b'A' + 1]);
            }
            return None;
        }
        _ => return None,
    };
    Some(seq.into_bytes())
}

pub fn paste(text: &str, bracketed: bool) -> String {
    let clean = text.replace("\r\n", "\n").replace(['\x1b', '\0'], "");
    if bracketed {
        format!("\x1b[200~{clean}\x1b[201~")
    } else {
        clean.replace('\n', "\r")
    }
}

#[test]
fn keyboard_modes() {
    assert_eq!(encode(Key::C, Modifiers::CTRL, false).unwrap(), [3]);
    assert_eq!(
        encode(Key::ArrowUp, Modifiers::NONE, true).unwrap(),
        b"\x1bOA"
    );
    assert_eq!(
        encode(Key::ArrowLeft, Modifiers::CTRL, false).unwrap(),
        b"\x1b[1;5D"
    );
    assert_eq!(paste("а\r\nб", false), "а\rб");
    assert_eq!(paste("abc", true), "\x1b[200~abc\x1b[201~");
}
