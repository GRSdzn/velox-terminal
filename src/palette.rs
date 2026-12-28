use eframe::egui::Color32 as C;

pub const TEXT: usize = 16;
pub const BACKGROUND: usize = 17;
pub const CURSOR: usize = 18;
pub const SELECTION: usize = 19;
pub const ACCENT: usize = 20;
pub const PROMPT: usize = 21;
pub const COMMAND: usize = 22;
pub const OPTION: usize = 23;
pub const ARGUMENT: usize = 24;
pub const OPERATOR: usize = 25;
pub const COUNT: usize = 26;
// IDs are persisted in INI and JSON. Display order is independent of these IDs.
pub const NAMES: [&str; 6] = ["Mint", "Iris", "Lagoon", "Amber", "Custom", "Mono"];
pub const MONO: usize = 5;
pub const ORDER: [usize; NAMES.len()] = [MONO, 0, 1, 2, 3, CUSTOM];
pub const INTERFACES: [&str; 4] = ["Graphite", "Dusk", "Ocean", "Mono"];
pub const MONO_UI: usize = 3;
pub const INTERFACE_ORDER: [usize; INTERFACES.len()] = [MONO_UI, 0, 1, 2];
pub const CUSTOM: usize = 4;
pub const LABELS: [&str; COUNT] = [
    "Black",
    "Red",
    "Green",
    "Yellow",
    "Blue",
    "Purple",
    "Cyan",
    "White",
    "Gray",
    "Bright red",
    "Bright green",
    "Bright yellow",
    "Bright blue",
    "Bright purple",
    "Bright cyan",
    "Bright white",
    "Default text",
    "Terminal background",
    "Cursor",
    "Selection",
    "Terminal accent",
    "Prompt path",
    "Command",
    "Option",
    "Argument",
    "Operator",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InterfaceColors {
    pub background: Option<C>,
    pub accent: Option<C>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub preset: usize,
    pub overrides: [[Option<C>; COUNT]; NAMES.len()],
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            preset: MONO,
            overrides: [[None; COUNT]; NAMES.len()],
        }
    }
}
impl Palette {
    pub fn colors(&self) -> [C; COUNT] {
        let mut values = match self.preset {
            // Neutral shell chrome and syntax. Keep ANSI hues distinct for
            // diagnostics, diffs and interactive programs using indexed color.
            MONO => [
                0x292929, 0xd98989, 0x98b99d, 0xcbb188, 0x91aac9, 0xb7a1c4, 0x8db8b8, 0xbdbdbd,
                0x858585, 0xe9a7a7, 0xb4d0b6, 0xdec7a0, 0xb2c6de, 0xd2bbd9, 0xacd0d0, 0xe4e4e4,
                0xc6c6c6, 0x111111, 0xd7d7d7, 0x414141, 0xbdbdbd, 0xa2a2a2, 0xdfdfdf, 0xacacac,
                0xc3c3c3, 0x969696,
            ],
            1 => [
                0x282238, 0xff7897, 0x93e2c1, 0xfacb86, 0x90adff, 0xd1a5ff, 0x7adce7, 0xdcd6ed,
                0x817699, 0xffa3ba, 0xb7f9d6, 0xffe6af, 0xb8caff, 0xecc3ff, 0xaff6f9, 0xffffff,
                0xe9e1fa, 0x191622, 0xd9abff, 0x604e8c, 0xc3a0ff, 0xc4a2ff, 0x94d6ff, 0xffcb8b,
                0xc3ebd5, 0xf7a2c9,
            ],
            2 => [
                0x203847, 0xff8681, 0x6ae8bf, 0xffd57f, 0x63acff, 0xa7a0ff, 0x57d5ef, 0xc4e4f6,
                0x7a97b0, 0xffada6, 0x9fffd9, 0xffe5a5, 0x99ceff, 0xd2c6ff, 0x90f4ff, 0xf2fcff,
                0xdbefff, 0x101e29, 0x76e4ff, 0x245878, 0x67cfff, 0x74d9ff, 0x8ebcff, 0xecc484,
                0xb7e6d7, 0xd3a6ff,
            ],
            3 => [
                0x352c27, 0xff7c73, 0xa7d688, 0xf7ba60, 0x90b4eb, 0xe6a1cc, 0x74cfb5, 0xe7d7c3,
                0x988772, 0xffac91, 0xcef8a4, 0xffdb91, 0xb4d8ff, 0xffc7e1, 0xb3efd9, 0xfff9ed,
                0xf3dfc5, 0x1b1715, 0xffcb71, 0x725335, 0xffbc66, 0xffbf77, 0xffd999, 0xb5c8ff,
                0xd3e3bb, 0xff99b4,
            ],
            _ => [
                0x262b38, 0xff788c, 0x7cdea6, 0xf7ce80, 0x75afff, 0xc49bfa, 0x62dce5, 0xcbd6e3,
                0x79879d, 0xffa0ae, 0xa5f3c1, 0xffe3a1, 0xa6caff, 0xe1baff, 0x94f3ee, 0xf9fcff,
                0xe0e6f0, 0x101319, 0x62e2be, 0x305b65, 0x62e2be, 0x7ee6c4, 0x94bcff, 0xf7ce80,
                0xcdd8e9, 0xcfabff,
            ],
        }
        .map(rgb);
        for (c, over) in values.iter_mut().zip(self.overrides[self.preset]) {
            if let Some(value) = over {
                *c = value;
            }
        }
        values
    }
}
pub fn rgb(n: u32) -> C {
    C::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn hex(c: C) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}
pub fn parse(s: &str) -> Option<C> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok().map(rgb)
}

// Accept only a single flat colour scheme with unescaped string fields.
// Never treat a theme as a settings file or an executable profile.
pub fn import(path: &str) -> Result<[Option<C>; COUNT], &'static str> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(65537).read_to_string(&mut text))
        .map_err(|_| crate::i18n::tr("Cannot read UTF-8 file"))?;
    if text.len() > 65536 {
        return Err(crate::i18n::tr("Scheme exceeds 64 KB"));
    }
    scheme(&text)
}

fn scheme(text: &str) -> Result<[Option<C>; COUNT], &'static str> {
    const KEYS: [&str; COUNT] = [
        "black",
        "red",
        "green",
        "yellow",
        "blue",
        "purple",
        "cyan",
        "white",
        "brightBlack",
        "brightRed",
        "brightGreen",
        "brightYellow",
        "brightBlue",
        "brightPurple",
        "brightCyan",
        "brightWhite",
        "foreground",
        "background",
        "cursorColor",
        "selectionBackground",
        "accent",
        "prompt",
        "command",
        "option",
        "argument",
        "operator",
    ];
    const INVALID: &str = "Choose one JSON scheme with string values";
    fn quoted<'a>(input: &mut &'a str) -> Result<&'a str, &'static str> {
        let (value, rest) = input
            .trim_start()
            .strip_prefix('"')
            .and_then(|s| s.split_once('"'))
            .ok_or(crate::i18n::tr(INVALID))?;
        if value.contains('\\') || value.chars().any(char::is_control) {
            return Err(crate::i18n::tr(INVALID));
        }
        *input = rest.trim_start();
        Ok(value)
    }
    let mut rest = text
        .trim_start_matches('\u{feff}')
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or(crate::i18n::tr(INVALID))?;
    let mut values = [None; COUNT];
    loop {
        let key = quoted(&mut rest)?;
        rest = rest.strip_prefix(':').ok_or(crate::i18n::tr(INVALID))?;
        let val = quoted(&mut rest)?;
        if key != "name" && key != "$schema" {
            let idx = KEYS
                .iter()
                .position(|k| *k == key)
                .ok_or(crate::i18n::tr("Unknown color scheme field"))?;
            if values[idx].is_some() {
                return Err(crate::i18n::tr("Duplicate color in scheme"));
            }
            if val.len() != 7 || !val.starts_with('#') {
                return Err(crate::i18n::tr("Expected #RRGGBB color"));
            }
            values[idx] = Some(parse(val).ok_or(crate::i18n::tr("Check the #RRGGBB colors"))?);
        }
        if rest.is_empty() {
            break;
        }
        rest = rest.strip_prefix(',').ok_or(crate::i18n::tr(INVALID))?;
    }
    if values[TEXT].is_none() || values[BACKGROUND].is_none() {
        return Err(crate::i18n::tr(
            "Both foreground and background are required",
        ));
    }
    Ok(values)
}

#[test]
fn import_sample_and_reject_invalid_themes() {
    let values = scheme(include_str!("../themes/aurora.json")).unwrap();
    assert!(values.iter().all(Option::is_some));
    assert_eq!(values[TEXT], Some(rgb(0xdce9fa)));
    assert_eq!(values[4], Some(rgb(0x75baff)));
    for bad in [
        "{}",
        r##"{"background":"#010101","foreground":"#xx1122"}"##,
        r##"{"background":"#010101","foreground":"#ff1122","foreground":"#fff000"}"##,
        r##"{"background":"#010101","foreground":"#ff1122",}"##,
    ] {
        assert!(scheme(bad).is_err());
    }
}
