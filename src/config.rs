use crate::{
    keys::{Action, Bindings},
    palette::{self, Palette},
};
use portable_pty::CommandBuilder;
use std::{env, fs, io, path::PathBuf};

// The inbox PSReadLine 2.0.0 on Windows 10 loses uppercase Cyrillic via ConPTY.
// Only change the current child session. Newer modules retain their key bindings.
pub const POWERSHELL_COMPAT: &str =
    "if ((Get-Module PSReadLine).Version -eq [version]'2.0.0') { Remove-Module PSReadLine }";

#[derive(Clone)]
pub struct Profile {
    pub name: &'static str,
    pub exe: PathBuf,
    pub args: &'static [&'static str],
    pub color: [u8; 3],
}

impl Profile {
    pub fn command(&self) -> CommandBuilder {
        let mut cmd = CommandBuilder::new(&self.exe);
        for arg in self.args {
            cmd.arg(*arg);
        }
        if self.name == "Git Bash" {
            cmd.env("CHERE_INVOKING", "1");
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        if let Ok(dir) = env::current_dir() {
            cmd.cwd(dir);
        }
        cmd
    }
}

pub fn profiles() -> Vec<Profile> {
    let win = PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    let sys = win.join("System32");
    let programs =
        PathBuf::from(env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into()));
    let mut list = Vec::new();
    let mut add = |name: &'static str, exe: PathBuf, args: &'static [&'static str], color| {
        if exe.is_file() {
            list.push(Profile {
                name,
                exe,
                args,
                color,
            });
        }
    };
    add(
        "PowerShell 7",
        programs.join(r"PowerShell\7\pwsh.exe"),
        &["-NoLogo"],
        [110, 178, 255],
    );
    add(
        "PowerShell",
        sys.join(r"WindowsPowerShell\v1.0\powershell.exe"),
        &["-NoLogo", "-NoExit", "-Command", POWERSHELL_COMPAT],
        [110, 178, 255],
    );
    add(
        "PSReadLine",
        sys.join(r"WindowsPowerShell\v1.0\powershell.exe"),
        &["-NoLogo"],
        [110, 178, 255],
    );
    add("CMD", sys.join("cmd.exe"), &[], [188, 195, 216]);
    add(
        "Git Bash",
        programs.join(r"Git\bin\bash.exe"),
        &["--login", "-i"],
        [255, 155, 113],
    );
    add("WSL", sys.join("wsl.exe"), &[], [250, 198, 104]);
    list
}

#[derive(Clone)]
pub struct Settings {
    pub blur: bool,
    pub hints: bool,
    pub hint_language: usize,
    pub custom_font: String,
    pub transparency: u8,
    pub inactive_transparency: u8,
    pub separate_inactive: bool,
    pub rounded: bool,
    pub topmost: bool,
    pub copy_selection: bool,
    pub padding: u8,
    pub keys: Bindings,
    pub colors: Palette,
    pub tab_style: usize,
    pub face: usize,
    pub cursor: usize,
    pub spacing: usize,
    pub color_prompt: bool,
    pub motion: bool,
    pub font: f32,
    pub theme: usize,
    pub profile: String,
}

fn path() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("velox.ini"))
}

impl Settings {
    pub fn hints_locale(&self) -> usize {
        self.hint_language
            .checked_sub(1)
            .unwrap_or_else(crate::i18n::language)
    }
    pub fn load() -> Self {
        let text = path().and_then(fs::read_to_string).unwrap_or_default();
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Self {
        let mut prefs = Self {
            blur: false,
            hints: false,
            hint_language: 0,
            custom_font: String::new(),
            transparency: 0,
            inactive_transparency: 0,
            separate_inactive: false,
            rounded: true,
            topmost: false,
            copy_selection: false,
            padding: 12,
            keys: Bindings::default(),
            colors: Palette::default(),
            tab_style: 0,
            face: 0,
            cursor: 0,
            spacing: 3,
            color_prompt: true,
            motion: true,
            font: 16.0,
            theme: 0,
            profile: String::new(),
        };
        let mut keys = vec![];
        let mut preset = None;
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "blur" => prefs.blur = value == "true",
                    "hints" => prefs.hints = value == "true",
                    "english" => prefs.hint_language = if value == "true" { 2 } else { 0 },
                    "hint_language" => {
                        prefs.hint_language = value.parse::<usize>().unwrap_or(0).min(3)
                    }
                    "custom_font" => prefs.custom_font = value.to_owned(),
                    "transparency" => {
                        prefs.transparency = value.parse::<u8>().unwrap_or(0).min(100)
                    }
                    "inactive_transparency" => {
                        prefs.inactive_transparency = value.parse::<u8>().unwrap_or(0).min(100)
                    }
                    "separate_inactive" => prefs.separate_inactive = value == "true",
                    "rounded" => prefs.rounded = value != "false",
                    "topmost" => prefs.topmost = value == "true",
                    "copy_selection" => prefs.copy_selection = value == "true",
                    "padding" => prefs.padding = value.parse::<u8>().unwrap_or(12).min(32),
                    "tabs" => prefs.tab_style = value.parse::<usize>().unwrap_or(0).min(2),
                    "face" => prefs.face = value.parse::<usize>().unwrap_or(0).min(2),
                    "cursor" => prefs.cursor = value.parse::<usize>().unwrap_or(0).min(2),
                    "spacing" => prefs.spacing = value.parse::<usize>().unwrap_or(3).min(10),
                    "color_prompt" => prefs.color_prompt = value != "false",
                    "palette" => {
                        preset = value
                            .parse::<usize>()
                            .ok()
                            .filter(|i| *i < palette::NAMES.len())
                    }
                    k if k.starts_with("key.") => keys.push((&k[4..], value)),
                    k if k.starts_with("color.") => {
                        if let Some((scheme, slot)) = k[6..].split_once('.') {
                            let Some(s) = scheme
                                .parse::<usize>()
                                .ok()
                                .and_then(|i| prefs.colors.overrides.get_mut(i))
                            else {
                                continue;
                            };
                            if let Some(c) = slot.parse::<usize>().ok().and_then(|i| s.get_mut(i)) {
                                *c = palette::parse(value);
                            }
                        }
                    }
                    "motion" => prefs.motion = value != "false",
                    "font" => prefs.font = value.parse::<u8>().unwrap_or(16).clamp(10, 32) as f32,
                    "theme" => prefs.theme = value.parse::<usize>().unwrap_or(0).min(2),
                    "profile" => prefs.profile = value.into(),
                    _ => {}
                }
            }
        }
        prefs.colors.preset = preset.unwrap_or(prefs.theme);
        prefs.keys.load(&keys);
        prefs
    }

    fn serialize(&self) -> String {
        let mut result = format!(
            "font={}\ntheme={}\nprofile={}\nmotion={}\n",
            self.font, self.theme, self.profile, self.motion
        );
        result += &format!(
            "tabs={}\nface={}\ncursor={}\nspacing={}\ncolor_prompt={}\npalette={}\n",
            self.tab_style,
            self.face,
            self.cursor,
            self.spacing,
            self.color_prompt,
            self.colors.preset
        );
        result += &format!(
            "transparency={}\ninactive_transparency={}\nseparate_inactive={}\nrounded={}\ntopmost={}\ncopy_selection={}\npadding={}\n",
            self.transparency, self.inactive_transparency, self.separate_inactive, self.rounded, self.topmost, self.copy_selection, self.padding
        );
        result += &format!(
            "blur={}\nhints={}\nhint_language={}\ncustom_font={}\n",
            self.blur, self.hints, self.hint_language, self.custom_font
        );
        for (scheme, palette) in self.colors.overrides.iter().enumerate() {
            for (i, c) in palette.iter().enumerate() {
                if let Some(c) = c {
                    result += &format!("color.{scheme}.{i}={}\n", palette::hex(*c));
                }
            }
        }
        for &a in Action::ALL {
            let key = self.keys.get(a);
            if key != Some(a.default_chord()) {
                result += &format!(
                    "key.{}={}\n",
                    a.id(),
                    key.map_or_else(|| "off".into(), |c| c.to_string())
                );
            }
        }
        result
    }

    pub fn save(&self) -> io::Result<()> {
        fs::write(path()?, self.serialize())
    }

    pub fn background(&self, base: eframe::egui::Color32, focused: bool) -> eframe::egui::Color32 {
        let percent = if !focused && self.separate_inactive {
            self.inactive_transparency
        } else {
            self.transparency
        };
        base.gamma_multiply((100 - percent) as f32 / 100.)
    }
}

#[test]
fn custom_scheme_survives_restart() {
    let mut s = Settings::parse("color.0.4=#000011");
    s.colors.overrides[palette::CUSTOM] = palette::import("themes/aurora.json").unwrap();
    s.colors.preset = palette::CUSTOM;
    let saved = Settings::parse(&s.serialize());
    assert_eq!(saved.colors, s.colors);
    assert_eq!(saved.colors.overrides[0][4], Some(palette::rgb(17)));
}

#[test]
fn custom_font_and_hint_settings() {
    let s = Settings::parse(
        "hints=true\nenglish=true\nblur=true\nface=2\ncustom_font=D:\\Шрифты\\Mono.ttf",
    );
    let saved = Settings::parse(&s.serialize());
    assert!(saved.hints && saved.hint_language == 2 && saved.blur);
    assert_eq!(saved.face, 2);
    assert_eq!(saved.custom_font, s.custom_font);
    assert!(!Settings::parse("").hints);
}

#[test]
fn window_settings_roundtrip_and_alpha() {
    use eframe::egui::Color32;
    let base = Color32::from_rgb(50, 80, 120);
    let mut s = Settings::parse("transparency=50\ninactive_transparency=110\nrounded=false\ntopmost=true\ncopy_selection=true\npadding=120");
    assert_eq!(s.background(base, false), s.background(base, true));
    s.separate_inactive = true;
    let s = Settings::parse(&s.serialize());
    assert!(s.topmost && !s.rounded && s.copy_selection);
    assert_eq!(s.padding, 32);
    assert_eq!(s.background(base, true).to_array(), [25, 40, 60, 128]);
    assert_eq!(s.background(base, false), Color32::TRANSPARENT);
    assert_eq!(Settings::parse("").background(base, true), base);
}

#[test]
fn custom_settings_roundtrip() {
    let s =
        Settings::parse("theme=2\ncolor.2.16=#ff8720\ncolor.3.16=#007799\nkey.New=Ctrl+Shift+Y\nkey.Prev=off\ntabs=2\n");
    let mut saved = Settings::parse(&s.serialize());
    assert_eq!(saved.colors.preset, 2);
    assert_eq!(saved.colors.colors()[16], palette::rgb(0xff8720));
    saved.colors.preset = 3;
    assert_eq!(saved.colors.colors()[16], palette::rgb(0x007799));
    assert_eq!(saved.keys.display(Action::New), "Ctrl+Shift+Y");
    assert_eq!(saved.keys.get(Action::Prev), None);
    assert_eq!(saved.tab_style, 2);
}

#[test]
fn settings_ignore_invalid_entries() {
    let prefs = Settings::parse("font=NaN\ntheme=999\nprofile=CMD\n");
    assert!(prefs.motion);
    assert!(!Settings::parse("motion=false\n").motion);
    assert_eq!(
        (prefs.font, prefs.theme, prefs.profile.as_str()),
        (16.0, 2, "CMD")
    );
}
