use eframe::egui::{Key, Modifiers};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Chord {
    pub key: Key,
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}
impl Chord {
    pub fn new(key: Key, m: Modifiers) -> Self {
        Self {
            key: if key == Key::Plus { Key::Equals } else { key },
            ctrl: m.ctrl,
            alt: m.alt,
            shift: m.shift,
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        let mut mods = Modifiers::default();
        let mut parts = text.split('+');
        let last = parts.next_back()?;
        for part in parts {
            match part {
                "Ctrl" => mods.ctrl = true,
                "Alt" => mods.alt = true,
                "Shift" => mods.shift = true,
                _ => return None,
            }
        }
        let key = Key::from_name(last)?;
        Some(Self::new(key, mods))
    }
    pub fn valid(self) -> bool {
        let k = self.key;
        let function = (Key::F1..=Key::F24).contains(&k);
        !matches!(k, Key::Escape | Key::Copy | Key::Paste | Key::Cut)
            && !(self.alt && matches!(k, Key::Tab | Key::F4))
            && !(self.ctrl && self.alt && k == Key::Delete)
            && !(self.ctrl && matches!(k, Key::C | Key::X | Key::V | Key::Insert))
            && !(self.shift && matches!(k, Key::Insert | Key::Delete))
            && (self.ctrl
                || self.alt
                || function
                || self.shift && matches!(k, Key::PageUp | Key::PageDown | Key::Tab))
    }
}
impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            write!(f, "Ctrl+")?;
        }
        if self.alt {
            write!(f, "Alt+")?;
        }
        if self.shift {
            write!(f, "Shift+")?;
        }
        write!(f, "{}", self.key.name())
    }
}

macro_rules! commands {
    ($($name:ident => ($label:literal,$default:literal)),+ $(,)?)=>{
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Hash)]
        pub enum Action {$($name),+}
        impl Action {
            pub const ALL:&'static[Self]=&[$(Self::$name),+];
            pub fn label(self)->&'static str{match self {$(Self::$name=>crate::i18n::tr($label)),+}}
            pub fn id(self)->&'static str{match self {$(Self::$name=>stringify!($name)),+}}
            pub fn default_chord(self)->Chord{Chord::parse(match self {$(Self::$name=>$default),+}).unwrap()}
        }
    }
}

commands! {
    New=>("New tab","Ctrl+Shift+T"),
    NewWindow=>("New window","Ctrl+Shift+N"),
    Workspaces=>("Workspaces","Ctrl+Shift+S"),
    Files=>("Files and editor","Ctrl+Alt+E"),
    Problems=>("Build problems","Ctrl+Alt+B"),
    Timeline=>("Local history","Ctrl+Alt+L"),
    Targets=>("Keyboard links","Ctrl+Shift+O"),
    Git=>("Git graph and branches","Ctrl+Alt+G"),
    CloneTab=>("Duplicate tab","Ctrl+Alt+D"),
    MoveLeft=>("Move tab left","Ctrl+Shift+PageUp"),
    MoveRight=>("Move tab right","Ctrl+Shift+PageDown"),
    InGroup=>("New tab in group","Ctrl+Alt+N"),
    Reopen=>("Reopen closed tab or pane","Ctrl+Shift+R"),
    ZoomPane=>("Toggle pane zoom","Ctrl+Shift+Enter"),
    Close=>("Close pane or tab","Ctrl+Shift+W"),
    Next=>("Next tab","Ctrl+Tab"),
    Prev=>("Previous tab","Ctrl+Shift+Tab"),
    TabSearch=>("All tabs","Ctrl+Shift+A"),
    Profiles=>("Profiles and tabs","Ctrl+Shift+P"),
    Layout=>("Groups and layouts","Ctrl+Shift+G"),
    Right=>("New pane on the right","Ctrl+Shift+D"),
    Below=>("New pane below","Alt+Shift+D"),
    Detach=>("Move to new tab","Ctrl+Shift+U"),
    Cycle=>("Next in group","Ctrl+Shift+E"),
    LeftPane=>("Focus left","Alt+Left"),
    RightPane=>("Focus right","Alt+Right"),
    UpPane=>("Focus up","Alt+Up"),
    DownPane=>("Focus down","Alt+Down"),
    Find=>("Search history","Ctrl+Shift+F"),
    Quick=>("Quick appearance","Ctrl+Shift+Comma"),
    PinTab=>("Pin or unpin tab","Ctrl+Alt+P"),
    Focus=>("Focus mode","Ctrl+Shift+F11"),
    DropDown=>("Drop-down terminal","Ctrl+Alt+Space"),
    Settings=>("Settings","Ctrl+Comma"),
    Commands=>("Command palette","Ctrl+Shift+K"),
    Complete=>("Show completions","Ctrl+Space"),
    Hints=>("Local suggestions","Ctrl+Alt+H"),
    Window=>("Window and transparency","Ctrl+Alt+Comma"),
    Fullscreen=>("Full screen","F11"),
    Pin=>("Always on top","Ctrl+Alt+T"),
    MoreTransparent=>("Increase transparency","Ctrl+Shift+Minus"),
    LessTransparent=>("Decrease transparency","Ctrl+Shift+Equals"),
    CopyOutput=>("Copy last command output","Ctrl+Alt+C"),
    Copy=>("Copy","Ctrl+Shift+C"),
    Paste=>("Paste","Ctrl+Shift+V"),
    Larger=>("Increase font size","Ctrl+Equals"),
    Smaller=>("Decrease font size","Ctrl+Minus"),
    Reset=>("Reset zoom","Ctrl+0"),
    PageUp=>("Page up","Shift+PageUp"),
    PageDown=>("Page down","Shift+PageDown"),
}

#[derive(Clone, PartialEq)]
pub struct Bindings(Vec<Option<Chord>>);
impl Default for Bindings {
    fn default() -> Self {
        Self(
            Action::ALL
                .iter()
                .map(|a| Some(a.default_chord()))
                .collect(),
        )
    }
}
impl Bindings {
    pub fn get(&self, action: Action) -> Option<Chord> {
        self.0[action as usize]
    }
    pub fn display(&self, a: Action) -> String {
        self.get(a).map_or_else(
            || "—".into(),
            |k| {
                k.to_string()
                    .replace("Comma", ",")
                    .replace("Equals", "=")
                    .replace("Minus", "−")
            },
        )
    }
    pub fn tip(&self, a: Action) -> String {
        format!("{}   {}", a.label(), self.display(a))
    }
    pub fn lookup(&self, chord: Chord) -> Option<Action> {
        Action::ALL
            .iter()
            .copied()
            .find(|&a| self.get(a) == Some(chord))
    }
    pub fn assign(&mut self, action: Action, chord: Option<Chord>) -> Result<(), String> {
        if let Some(key) = chord {
            if !key.valid() && key != action.default_chord() {
                return Err(
                    crate::i18n::tr("Use Ctrl, Alt or an F-key. Avoid system shortcuts").into(),
                );
            }
            if let Some(other) = self.lookup(key) {
                if other != action {
                    return Err(localized_format!(
                        "Already assigned to “{}”",
                        "Уже назначено для «{}»",
                        "Ya asignado a «{}»",
                        other.label()
                    ));
                }
            }
        }
        self.0[action as usize] = chord;
        Ok(())
    }
    pub fn load(&mut self, values: &[(&str, &str)]) {
        let mut candidate = self.clone();
        let mut custom = vec![false; candidate.0.len()];
        for &(name, val) in values {
            let Some(&action) = Action::ALL.iter().find(|a| a.id() == name) else {
                continue;
            };
            if val == "off" {
                candidate.0[action as usize] = None;
                custom[action as usize] = true;
            } else if let Some(c) =
                Chord::parse(val).filter(|c| c.valid() || *c == action.default_chord())
            {
                candidate.0[action as usize] = Some(c);
                custom[action as usize] = true;
            }
        }
        // User bindings from older versions take priority over new defaults.
        for (i, &explicit) in custom.iter().enumerate() {
            if let (true, Some(key)) = (explicit, candidate.0[i]) {
                for (j, other) in candidate.0.iter_mut().enumerate() {
                    if j != i && *other == Some(key) {
                        if custom[j] {
                            return;
                        }
                        *other = None;
                    }
                }
            }
        }
        *self = candidate;
    }
}

#[test]
fn shortcuts_roundtrip_and_reject_duplicates() {
    let mut keys = Bindings::default();
    for &a in Action::ALL {
        let key = a.default_chord();
        assert_eq!(Chord::parse(&key.to_string()), Some(key));
        assert_eq!(keys.lookup(key), Some(a));
    }
    assert!(keys.assign(Action::New, keys.get(Action::Close)).is_err());
    assert!(keys
        .assign(Action::New, Some(Chord::new(Key::T, Modifiers::NONE)))
        .is_err());
    keys.assign(Action::Close, None).unwrap();
    keys.assign(Action::New, Some(Action::Close.default_chord()))
        .unwrap();
    assert_eq!(
        keys.lookup(Action::Close.default_chord()),
        Some(Action::New)
    );
    let mut previous = Bindings::default();
    previous.load(&[("Find", "F11")]);
    assert_eq!(previous.get(Action::Fullscreen), None);
    assert_eq!(
        previous.lookup(Action::Fullscreen.default_chord()),
        Some(Action::Find)
    );
}
