use crate::{
    keys::{Action, Bindings},
    palette::{self, InterfaceColors, Palette},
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
    pub fn command(&self, directory: Option<&std::path::Path>) -> CommandBuilder {
        let mut cmd = CommandBuilder::new(&self.exe);
        for arg in self.args {
            cmd.arg(*arg);
        }
        if self.name == "Git Bash" {
            cmd.env("CHERE_INVOKING", "1");
        }
        // portable-pty merges the registry environment over the parent on Windows.
        // Preserve the launching shell's active toolchain and temporary directory.
        for key in ["PATH", "TEMP", "TMP", "CARGO_HOME", "RUSTUP_HOME"] {
            if let Some(value) = env::var_os(key) {
                cmd.env(key, value);
            }
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        if let Some(dir) = directory {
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

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub history_dir: String,
    pub history_mib: u32,
    pub git_panel: bool,
    pub confirm_exit: bool,
    pub restore_session: bool,
    pub blur: bool,
    pub hints: bool,
    pub hint_language: usize,
    pub custom_font: String,
    pub transparency: u8,
    pub inactive_transparency: u8,
    pub separate_inactive: bool,
    pub rounded: bool,
    pub topmost: bool,
    pub global_dropdown: bool,
    pub mouse_reporting: bool,
    pub right_paste: bool,
    pub copy_selection: bool,
    pub padding: u8,
    pub keys: Bindings,
    pub colors: Palette,
    pub interface: [InterfaceColors; palette::INTERFACES.len()],
    pub tab_style: usize,
    pub sidebar_right: bool,
    pub sidebar_width: u16,
    pub open_beside: bool,
    pub return_previous: bool,
    pub stack_delay: bool,
    pub tab_previews: bool,
    pub recent_order: bool,
    pub face: usize,
    pub cursor: usize,
    pub spacing: usize,
    pub current_line: bool,
    pub syntax: bool,
    pub separators: bool,
    pub notify: bool,
    pub blink: bool,
    pub cursor_opacity: u8,
    pub color_prompt: bool,
    pub motion: bool,
    pub font: f32,
    pub theme: usize,
    pub profile: String,
}

fn path() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("velox.ini"))
}

// Write alongside the destination so replacement stays on the same volume.
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let temp = path.with_added_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct PreferencesFile {
    velox_version: u8,
    settings: std::collections::BTreeMap<String, String>,
}

impl Settings {
    // Keep machine-local paths, global key registration and session storage local.
    fn portable(&self) -> PreferencesFile {
        let settings = self
            .serialize()
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter(|(k, _)| {
                !matches!(
                    *k,
                    "custom_font"
                        | "restore_session"
                        | "global_dropdown"
                        | "history_dir"
                        | "history_mib"
                )
            })
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        PreferencesFile {
            velox_version: 1,
            settings,
        }
    }

    pub fn export(&self, path: &str) -> io::Result<()> {
        write_atomic(
            std::path::Path::new(path),
            &serde_json::to_vec_pretty(&self.portable())?,
        )
    }

    pub fn import(&self, path: &str) -> io::Result<Self> {
        use io::Read;
        const MAX: u64 = 128 * 1024;
        let mut data = String::new();
        fs::File::open(path)?
            .take(MAX + 1)
            .read_to_string(&mut data)?;
        if data.len() > MAX as usize {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.parse_backup(&data)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    fn parse_backup(&self, data: &str) -> Option<Self> {
        use std::fmt::Write;
        let backup: PreferencesFile = serde_json::from_str(data).ok()?;
        let mut ini = String::new();
        for (k, v) in &backup.settings {
            if k.contains(['=', '\r', '\n']) || v.chars().any(char::is_control) || v.len() > 128 {
                return None;
            }
            writeln!(ini, "{k}={v}").ok()?;
        }
        let mut prefs = Self::parse(&ini);
        // Reject unsupported keys and invalid values, including conflicting shortcuts.
        let mut canonical = prefs.portable();
        // Backups through 0.3.2 had no independent interface colors.
        if !backup.settings.keys().any(|k| k.starts_with("ui.")) {
            canonical.settings.retain(|k, _| !k.starts_with("ui."));
        }
        // The entire set was added after 0.3.3. A partially missing set
        // still indicates an incomplete export.
        const TAB_OPTIONS: [&str; 7] = [
            "sidebar_right",
            "sidebar_width",
            "recent_order",
            "open_beside",
            "return_previous",
            "stack_delay",
            "tab_previews",
        ];
        if TAB_OPTIONS
            .iter()
            .all(|&k| !backup.settings.contains_key(k))
        {
            for k in TAB_OPTIONS {
                canonical.settings.remove(k);
            }
            // Loading an older shortcut may disable a new default binding.
            for action in [
                Action::CloneTab,
                Action::MoveLeft,
                Action::MoveRight,
                Action::InGroup,
                Action::TabSearch,
            ] {
                let key = format!("key.{}", action.id());
                if !backup.settings.contains_key(&key) && prefs.keys.get(action).is_none() {
                    canonical.settings.remove(&key);
                }
            }
        }
        if canonical != backup {
            return None;
        }
        prefs.restore_session = self.restore_session;
        prefs.history_dir.clone_from(&self.history_dir);
        prefs.history_mib = self.history_mib;
        prefs.git_panel = self.git_panel;
        prefs.global_dropdown = self.global_dropdown;
        prefs.custom_font.clone_from(&self.custom_font);
        if prefs.face == 2 && prefs.custom_font.is_empty() {
            prefs.face = 0;
        }
        Some(prefs)
    }
    pub fn hints_locale(&self) -> usize {
        self.hint_language
            .checked_sub(1)
            .unwrap_or_else(crate::i18n::language)
    }
    pub fn load() -> Self {
        let text = path().and_then(fs::read_to_string).unwrap_or_default();
        let mut settings = Self::parse(&text);
        settings.git_panel = path()
            .and_then(|p| fs::read(p.with_file_name("velox.tools")))
            .is_ok_and(|flags| flags == b"git");
        settings
    }

    pub fn set_git_panel(&mut self, enabled: bool) -> io::Result<()> {
        write_atomic(
            &path()?.with_file_name("velox.tools"),
            if enabled { b"git" } else { b"" },
        )?;
        self.git_panel = enabled;
        Ok(())
    }

    pub fn parse(text: &str) -> Self {
        let mut prefs = Self {
            history_dir: String::new(),
            history_mib: 256,
            git_panel: false,
            confirm_exit: true,
            restore_session: false,
            blur: false,
            hints: false,
            hint_language: 0,
            custom_font: String::new(),
            transparency: 0,
            inactive_transparency: 0,
            separate_inactive: false,
            rounded: true,
            topmost: false,
            global_dropdown: false,
            mouse_reporting: true,
            right_paste: false,
            copy_selection: false,
            padding: 12,
            keys: Bindings::default(),
            colors: Palette::default(),
            interface: Default::default(),
            tab_style: 0,
            sidebar_right: false,
            sidebar_width: 0,
            open_beside: false,
            return_previous: false,
            stack_delay: false,
            tab_previews: false,
            recent_order: false,
            face: 0,
            cursor: 0,
            spacing: 3,
            current_line: true,
            syntax: true,
            separators: true,
            notify: false,
            blink: false,
            cursor_opacity: 100,
            color_prompt: true,
            motion: true,
            font: 16.0,
            theme: palette::MONO_UI,
            profile: String::new(),
        };
        let mut keys = vec![];
        let mut preset = None;
        let mut legacy_accent = true;
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "history_dir" => prefs.history_dir = value.into(),
                    "history_mib" => {
                        prefs.history_mib = value.parse::<u32>().unwrap_or(256).clamp(16, 4096)
                    }
                    "confirm_exit" => prefs.confirm_exit = value != "false",
                    "restore_session" => prefs.restore_session = value == "true",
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
                    "global_dropdown" => prefs.global_dropdown = value == "true",
                    "mouse_reporting" => prefs.mouse_reporting = value != "false",
                    "right_paste" => prefs.right_paste = value == "true",
                    "copy_selection" => prefs.copy_selection = value == "true",
                    "padding" => prefs.padding = value.parse::<u8>().unwrap_or(12).min(32),
                    "sidebar_right" => prefs.sidebar_right = value == "true",
                    "sidebar_width" => {
                        prefs.sidebar_width = value.parse::<u16>().unwrap_or(0).min(420)
                    }
                    "tabs" => prefs.tab_style = value.parse::<usize>().unwrap_or(0).min(3),
                    "open_beside" => prefs.open_beside = value == "true",
                    "return_previous" => prefs.return_previous = value == "true",
                    "stack_delay" => prefs.stack_delay = value == "true",
                    "recent_order" => prefs.recent_order = value == "true",
                    "tab_previews" => prefs.tab_previews = value == "true",
                    "face" => prefs.face = value.parse::<usize>().unwrap_or(0).min(2),
                    "cursor" => prefs.cursor = value.parse::<usize>().unwrap_or(0).min(2),
                    "spacing" => prefs.spacing = value.parse::<usize>().unwrap_or(3).min(10),
                    "current_line" => prefs.current_line = value != "false",
                    "syntax" => prefs.syntax = value != "false",
                    "separators" => prefs.separators = value != "false",
                    "notify" => prefs.notify = value == "true",
                    "blink" => prefs.blink = value == "true",
                    "cursor_opacity" => {
                        prefs.cursor_opacity = value.parse::<u8>().unwrap_or(100).clamp(15, 100)
                    }
                    "color_prompt" => prefs.color_prompt = value != "false",
                    "palette" => {
                        preset = value
                            .parse::<usize>()
                            .ok()
                            .filter(|i| *i < palette::NAMES.len())
                    }
                    k if k.starts_with("key.") => keys.push((&k[4..], value)),
                    k if k.starts_with("ui.") => {
                        let Some((index, role)) = k[3..].split_once('.') else {
                            continue;
                        };
                        let Some(ui) = index
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| prefs.interface.get_mut(i))
                        else {
                            continue;
                        };
                        match role {
                            "background" => ui.background = palette::parse(value),
                            "accent" => ui.accent = palette::parse(value),
                            _ => continue,
                        }
                        legacy_accent = false;
                    }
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
                    "theme" => {
                        prefs.theme = value
                            .parse::<usize>()
                            .ok()
                            .filter(|&id| id < palette::INTERFACES.len())
                            .unwrap_or(palette::MONO_UI)
                    }
                    "profile" => prefs.profile = value.into(),
                    _ => {}
                }
            }
        }
        let paired = if prefs.theme == palette::MONO_UI {
            palette::MONO
        } else {
            prefs.theme
        };
        prefs.colors.preset = preset.unwrap_or(paired);
        // Preserve the visible accent once when migrating from a shared palette.
        if legacy_accent
            && prefs.theme != palette::MONO_UI
            && prefs.colors.preset != palette::MONO
            && (prefs.colors.preset != prefs.theme
                || prefs.colors.overrides[prefs.colors.preset][palette::ACCENT].is_some())
        {
            prefs.interface[prefs.theme].accent = Some(prefs.colors.colors()[palette::ACCENT]);
        }
        prefs.keys.load(&keys);
        prefs
    }

    fn serialize(&self) -> String {
        let mut result = format!(
            "font={}\ntheme={}\nprofile={}\nmotion={}\n",
            self.font, self.theme, self.profile, self.motion
        );
        result += &format!(
            "sidebar_right={}\nsidebar_width={}\nrecent_order={}\n",
            self.sidebar_right, self.sidebar_width, self.recent_order
        );
        result += &format!(
            "open_beside={}\nreturn_previous={}\nstack_delay={}\ntab_previews={}\n",
            self.open_beside, self.return_previous, self.stack_delay, self.tab_previews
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
        result += &format!(
            "current_line={}\nsyntax={}\nseparators={}\nnotify={}\nblink={}\ncursor_opacity={}\n",
            self.current_line,
            self.syntax,
            self.separators,
            self.notify,
            self.blink,
            self.cursor_opacity
        );
        result += &format!("mouse_reporting={}\n", self.mouse_reporting);
        result += &format!("confirm_exit={}\n", self.confirm_exit);
        result += &format!("right_paste={}\n", self.right_paste);
        result += &format!("restore_session={}\n", self.restore_session);
        result += &format!(
            "history_dir={}\nhistory_mib={}\n",
            self.history_dir, self.history_mib
        );
        result += &format!("global_dropdown={}\n", self.global_dropdown);
        for (i, ui) in self.interface.iter().enumerate() {
            if let Some(background) = ui.background {
                result += &format!("ui.{i}.background={}\n", palette::hex(background));
            }
            if let Some(accent) = ui.accent {
                result += &format!("ui.{i}.accent={}\n", palette::hex(accent));
            } else if i == self.theme {
                // An explicit default keeps terminal accents separate after a reset.
                result += &format!("ui.{i}.accent=auto\n");
            }
        }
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
        write_atomic(&path()?, self.serialize().as_bytes())
    }

    pub fn transparency_for(&self, focused: bool) -> u8 {
        if !focused && self.separate_inactive {
            self.inactive_transparency
        } else {
            self.transparency
        }
    }

    pub fn background(&self, base: eframe::egui::Color32, focused: bool) -> eframe::egui::Color32 {
        let percent = self.transparency_for(focused);
        base.gamma_multiply((100 - percent) as f32 / 100.)
    }
}

#[test]
fn history_storage_stays_local() {
    let settings = Settings::parse("history_dir=D:\\Мой код\\storage\nhistory_mib=96");
    let saved = Settings::parse(&settings.serialize());
    assert_eq!(saved.history_dir, r"D:\Мой код\storage");
    assert_eq!(saved.history_mib, 96);
    let data = serde_json::to_string(&saved.portable()).unwrap();
    assert!(!data.contains("storage") && !data.contains("history_mib"));
    let imported = saved.parse_backup(&data).unwrap();
    assert_eq!(imported.history_dir, saved.history_dir);
    assert_eq!(imported.history_mib, 96);
}

#[test]
fn portable_settings_validate_and_keep_local_state() {
    let source=Settings::parse("tabs=2\nsyntax=false\nblink=true\nfont=19\nkey.Quick=off\ncustom_font=D:\\private.ttf\nface=2\ncolor.0.22=#FEE030\n");
    let data = serde_json::to_string(&source.portable()).unwrap();
    assert!(!data.contains("private"));
    let local = Settings::parse("restore_session=true");
    let new = local.parse_backup(&data).unwrap();
    assert!(new.restore_session && new.blink && !new.syntax);
    assert_eq!(new.face, 0);
    assert_eq!(new.font, 19.);
    assert_eq!(new.colors, source.colors);
    assert_eq!(new.keys.get(Action::Quick), None);
    for invalid in [
        data.replace("19", "99"),
        data.replace("tabs", "bad"),
        data.replace("off", "Ctrl+Tab"),
        data.replace("off", "off\\nprofile=ABC"),
        "{}".into(),
    ] {
        assert!(local.parse_backup(&invalid).is_none());
    }
}

#[test]
fn import_033_keeps_custom_colors_and_shortcut_priority() {
    let source =
        Settings::parse("theme=0\npalette=4\nui.0.accent=#203040\ncolor.4.17=#182738\ntabs=2");
    let mut old = source.portable();
    for key in [
        "open_beside",
        "return_previous",
        "recent_order",
        "stack_delay",
        "tab_previews",
        "sidebar_right",
        "sidebar_width",
    ] {
        old.settings.remove(key);
    }
    old.settings.insert("key.New".into(), "Ctrl+Alt+D".into());
    let restore = |file: &PreferencesFile| {
        Settings::parse("").parse_backup(&serde_json::to_string(file).unwrap())
    };
    let imported = restore(&old).unwrap();
    assert_eq!(imported.theme, 0);
    assert_eq!(imported.interface, source.interface);
    assert_eq!(imported.colors, source.colors);
    assert_eq!(imported.tab_style, 2);
    assert_eq!(
        imported.keys.get(Action::New),
        Some(Action::CloneTab.default_chord())
    );
    assert_eq!(imported.keys.get(Action::CloneTab), None);
    assert!(restore(&imported.portable()).is_some());
    old.settings.insert("sidebar_right".into(), "true".into());
    assert!(restore(&old).is_none());
}

#[test]
fn mono_is_the_default_without_renumbering_existing_schemes() {
    for input in ["", "profile=CMD\ntabs=3", "theme=3"] {
        let prefs = Settings::parse(input);
        assert_eq!(prefs.theme, palette::MONO_UI);
        assert_eq!(prefs.colors.preset, palette::MONO);
        let json = serde_json::to_string(&prefs.portable()).unwrap();
        for saved in [
            Settings::parse(&prefs.serialize()),
            prefs.parse_backup(&json).unwrap(),
        ] {
            assert_eq!(saved.theme, prefs.theme);
            assert_eq!(saved.interface, prefs.interface);
            assert_eq!(saved.colors, prefs.colors);
        }
    }
    let old = Settings::parse("theme=0\npalette=0\nui.0.accent=auto\ncolor.0.17=#080F26");
    assert_eq!(palette::INTERFACES[old.theme], "Graphite");
    assert_eq!(palette::NAMES[old.colors.preset], "Mint");
    assert_eq!(
        old.colors.colors()[palette::BACKGROUND],
        palette::rgb(0x080f26)
    );
    assert_eq!(Settings::parse("palette=4").colors.preset, palette::CUSTOM);
}

#[test]
fn terminal_and_interface_colors_round_trip_independently() {
    let prefs = Settings::parse(concat!(
        "theme=2\npalette=1\ncolor.1.17=#080F26\ncolor.1.20=#99FFCC\n",
        "ui.2.background=#211735\nui.2.accent=#FBBAAE\nui.0.background=#F0F2FF\n"
    ));
    let json = serde_json::to_string(&prefs.portable()).unwrap();
    for mut saved in [
        Settings::parse(&prefs.serialize()),
        Settings::parse("").parse_backup(&json).unwrap(),
    ] {
        assert_eq!(saved.interface, prefs.interface);
        assert_eq!(saved.colors, prefs.colors);
        assert_eq!(
            saved.interface[saved.theme].background,
            Some(palette::rgb(0x211735))
        );
        assert_eq!(
            saved.interface[saved.theme].accent,
            Some(palette::rgb(0xfbbaae))
        );
        assert_eq!(
            saved.colors.colors()[palette::BACKGROUND],
            palette::rgb(0x080f26)
        );
        saved.theme = 0;
        assert_eq!(
            saved.interface[saved.theme].background,
            Some(palette::rgb(0xf0f2ff))
        );
        assert_eq!(saved.colors, prefs.colors);
        saved.colors.preset = 3;
        assert_eq!(saved.interface, prefs.interface);
    }
    for bad in ["#BEE", "bogus", "#000000FF"] {
        assert!(prefs.parse_backup(&json.replace("#211735", bad)).is_none());
    }
}

#[test]
fn shared_accents_migrate_once_and_can_be_reset() {
    let mut prefs = Settings::parse("theme=0\npalette=3\ncolor.3.20=#9B88F0\n");
    let old = palette::rgb(0x9b88f0);
    assert_eq!(prefs.interface[0].accent, Some(old));
    let mut backup = prefs.portable();
    backup.settings.retain(|key, _| !key.starts_with("ui."));
    let old_json = serde_json::to_string(&backup).unwrap();
    assert_eq!(
        Settings::parse("")
            .parse_backup(&old_json)
            .unwrap()
            .interface,
        prefs.interface
    );
    prefs.interface[0].accent = None;
    let restored = Settings::parse(&prefs.serialize());
    assert_eq!(restored.interface[0].accent, None);
    assert_eq!(restored.colors.colors()[palette::ACCENT], old);
    let regular = Settings::parse("theme=1\n");
    assert_eq!(regular.colors.preset, 1);
    assert_eq!(regular.interface[1], InterfaceColors::default());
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
fn browser_preferences_roundtrip() {
    let saved=Settings::parse("tabs=3\nreturn_previous=true\nopen_beside=true\nrecent_order=true\nsidebar_width=260\nsidebar_right=true\ntab_previews=true\nstack_delay=true");
    let prefs = Settings::parse(&saved.serialize());
    assert_eq!(prefs.tab_style, 3);
    assert_eq!(prefs.sidebar_width, 260);
    assert!(
        prefs.return_previous
            && prefs.open_beside
            && prefs.recent_order
            && prefs.sidebar_right
            && prefs.tab_previews
            && prefs.stack_delay
    );
    assert!(!Settings::parse("").tab_previews);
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
fn startup_mouse_and_close_options_roundtrip() {
    let defaults = Settings::parse("");
    assert!(
        defaults.confirm_exit
            && defaults.mouse_reporting
            && !defaults.restore_session
            && !defaults.right_paste
    );
    let s = Settings::parse(
        "confirm_exit=false\nrestore_session=true\nmouse_reporting=false\nright_paste=true",
    );
    let saved = Settings::parse(&s.serialize());
    assert!(
        saved.restore_session && !saved.confirm_exit && !saved.mouse_reporting && saved.right_paste
    );
}

#[test]
fn settings_ignore_invalid_entries() {
    let prefs = Settings::parse("font=NaN\ntheme=999\nprofile=CMD\n");
    assert!(prefs.motion);
    assert!(!Settings::parse("motion=false\n").motion);
    assert_eq!(
        (prefs.font, prefs.theme, prefs.profile.as_str()),
        (16.0, palette::MONO_UI, "CMD")
    );
}
