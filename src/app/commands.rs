use super::*;
use egui::Modifiers;

fn chord(event: &Event, mods: Modifiers) -> Option<Chord> {
    match event {
        Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } => {
            let code = if modifiers.ctrl || modifiers.alt {
                physical_key.unwrap_or(*key)
            } else {
                *key
            };
            Some(Chord::new(code, *modifiers))
        }
        Event::Copy if mods.ctrl => Some(Chord::new(Key::C, mods)),
        Event::Paste(_) if mods.ctrl => Some(Chord::new(Key::V, mods)),
        Event::Cut if mods.ctrl => Some(Chord::new(Key::X, mods)),
        _ => None,
    }
}

fn number_tab(key: Key, mods: Modifiers) -> Option<usize> {
    if !mods.ctrl || mods.alt || mods.shift {
        return None;
    }
    [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ]
    .iter()
    .position(|k| *k == key)
}

impl Velox {
    fn adjust_transparency(&mut self, ctx: &Context, delta: i8) {
        let value = self
            .settings
            .transparency
            .saturating_add_signed(delta)
            .min(100);
        if self.settings.transparency != value {
            self.settings.transparency = value;
            self.save_soon(ctx);
        }
    }

    fn paste_request(&mut self, s: String) {
        if s.contains(['\n', '\r']) {
            self.pending = s;
            self.panel = Some(Panel::Paste);
        } else {
            self.paste(&s);
        }
    }

    pub(super) fn perform(&mut self, ctx: &Context, action: Action, event: Option<Event>) {
        use Action::*;
        match action {
            Workspaces => self.toggle(Panel::Workspaces),
            Targets => self.start_targets(ctx),
            Files | Git | Timeline | Problems => {
                self.focus_mode = false;
                self.studio.toggle(action, &self.settings);
            }
            ZoomPane => {
                if let Some(tab) = self.tabs.get_mut(self.current).filter(|tab| tab.group()) {
                    tab.zoomed = !tab.zoomed;
                }
            }
            CloneTab => {
                if self.current < self.tabs.len() {
                    self.clone_tab(ctx, self.current);
                }
            }
            MoveLeft | MoveRight => self.shift_tab(ctx, action == MoveRight),
            InGroup => {
                if let Some(tab) = self.tabs.get(self.current) {
                    self.open(ctx, self.default_profile(), Some(tab.mode));
                }
            }
            Reopen => self.reopen(ctx),
            NewWindow => self.new_window = Some(desktop::NewWindow::Empty),
            New => self.open(ctx, self.default_profile(), None),
            Close if self.panel == Some(Panel::Settings) => self.close_settings(),
            Close | PinTab if self.strip.marked.len() > 1 => {
                if let Some(i) = self
                    .tabs
                    .iter()
                    .position(|t| self.strip.marked.contains(&t.id))
                {
                    let pin = self
                        .tabs
                        .iter()
                        .any(|t| self.strip.marked.contains(&t.id) && !t.pinned);
                    self.batch(
                        ctx,
                        i,
                        if action == Close {
                            browser::Batch::Close
                        } else {
                            browser::Batch::Pin(pin)
                        },
                    );
                }
            }
            Close => self.close(ctx, self.current, true),
            PinTab => self.pin_tab(self.current),
            Next | Prev => self.cycle(action == Next),
            TabSearch => self.open_tab_list(ctx),
            Quick => self.toggle(Panel::Quick),
            Focus => self.focus_mode = !self.focus_mode,
            DropDown => self.window.toggle_dropdown(),
            Settings => self.toggle(Panel::Settings),
            Window => {
                self.page = Page::Window;
                self.settings_query.clear();
                if self.panel != Some(Panel::Settings) {
                    self.toggle(Panel::Settings);
                }
            }
            Commands => self.toggle(Panel::Commands),
            Complete => {
                let ready = self.settings.hints
                    && self.active().is_some_and(|p| {
                        crate::hints::prompt(
                            p.session.parser.lock().unwrap().screen(),
                            p.session.profile.name,
                        )
                        .is_some()
                    });
                if ready {
                    self.toggle(Panel::Suggestions);
                } else if let Some(Event::Key {
                    key: Key::Space,
                    modifiers,
                    ..
                }) = event
                {
                    if modifiers.ctrl {
                        if let Some(pane) = self.active() {
                            pane.send(vec![0]);
                        }
                    }
                }
            }
            Hints => {
                self.settings.hints = !self.settings.hints;
                if let Some(pane) = self.active() {
                    pane.dismissed = false;
                    pane.hint = None;
                }
                self.save_soon(ctx);
            }
            Find => self.toggle(Panel::Find),
            Profiles => self.toggle(Panel::Profiles),
            Layout => self.toggle(Panel::Layout),
            Fullscreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            Pin => {
                self.settings.topmost = !self.settings.topmost;
                self.save_soon(ctx);
            }
            MoreTransparent => self.adjust_transparency(ctx, 5),
            LessTransparent => self.adjust_transparency(ctx, -5),
            Below | Right => self.split(ctx, action == Below),
            Detach => {
                if let Some(tab) = self.tabs.get(self.current) {
                    self.detach(tab.focus);
                }
            }
            LeftPane | RightPane | UpPane | DownPane | Cycle => {
                if let Some(tab) = self.tabs.get_mut(self.current) {
                    let n = tab.panes.len();
                    let step = if matches!(action, UpPane | DownPane)
                        && tab.mode == workspace::Layout::Grid
                    {
                        tab.columns.max(1)
                    } else {
                        1
                    };
                    tab.focus = if action == Cycle {
                        (tab.focus + 1) % n
                    } else if matches!(action, LeftPane | UpPane) {
                        tab.focus.saturating_sub(step)
                    } else {
                        (tab.focus + step).min(n - 1)
                    };
                }
            }
            CopyOutput => {
                if let Some(output) = self.active().and_then(|p| p.session.last_output()) {
                    ctx.copy_text(output);
                    self.notice(crate::i18n::tr("Output copied"));
                    self.error = None;
                } else {
                    self.error = Some(crate::i18n::tr("No command output available").into());
                }
            }
            Copy => {
                if let Some(p) = self.active() {
                    p.copy(ctx);
                }
            }
            Paste => {
                if let Some(Event::Paste(s)) = event {
                    self.paste_request(s);
                } else if let Ok(s) = clipboard_win::get_clipboard_string() {
                    self.paste_request(s);
                } else if crate::images::available() {
                    self.paste_image(ctx, false);
                }
            }
            Larger | Smaller | Reset => {
                self.settings.font = match action {
                    Larger => (self.settings.font + 1.).min(32.),
                    Smaller => (self.settings.font - 1.).max(10.),
                    _ => 16.,
                };
                self.save_soon(ctx);
            }
            PageUp | PageDown => {
                if let Some(p) = self.active() {
                    let step = (p.session.size.0 - 1) as isize;
                    p.scroll(if action == PageUp { step } else { -step });
                }
            }
        }
    }

    pub(super) fn keyboard(&mut self, ctx: &Context) {
        if self.drag.source.is_some()
            || ctx.memory(|m| m.any_popup_open())
            || chrome::context_open(ctx)
        {
            return;
        }
        let mods = ctx.input(|i| i.modifiers);
        if self.panel.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.capture.take().is_none() {
                    if self.panel == Some(Panel::Settings) {
                        self.close_settings();
                    } else {
                        self.panel = None;
                    }
                }
                self.key_error.clear();
                self.pending.clear();
                return;
            }
            if let Some(action) = self.capture {
                if let Some(key) = ctx.input(|i| i.events.iter().find_map(|e| chord(e, mods))) {
                    let value = if key == Chord::new(Key::Backspace, Modifiers::NONE) {
                        None
                    } else {
                        Some(key)
                    };
                    match self.settings.keys.assign(action, value) {
                        Ok(()) => {
                            self.save();
                            self.capture = None;
                            self.key_error.clear();
                        }
                        Err(error) => self.key_error = error,
                    }
                }
            } else if self.panel == Some(Panel::Settings) {
                let action = ctx.input(|i| {
                    i.events
                        .iter()
                        .filter(|e| !matches!(e, Event::Key { repeat: true, .. }))
                        .find_map(|e| chord(e, mods).and_then(|c| self.settings.keys.lookup(c)))
                });
                if let Some(
                    a @ (Action::New
                    | Action::NewWindow
                    | Action::MoveLeft
                    | Action::MoveRight
                    | Action::Next
                    | Action::Prev
                    | Action::TabSearch
                    | Action::Close
                    | Action::Settings
                    | Action::Quick
                    | Action::DropDown
                    | Action::Window
                    | Action::Fullscreen),
                ) = action
                {
                    self.perform(ctx, a, None);
                } else if action.is_none() {
                    if let Some(index) = ctx.input(|i| {
                        i.events.iter().find_map(|e| match e {
                            Event::Key {
                                key,
                                physical_key,
                                modifiers,
                                pressed: true,
                                ..
                            } => number_tab(physical_key.unwrap_or(*key), *modifiers),
                            _ => None,
                        })
                    }) {
                        let target = self.sessions().nth(index);
                        if let Some((slot, member)) = target {
                            self.select_session(slot, member);
                        }
                    }
                }
            }
            return;
        }
        if self.target_key(ctx)
            || self.problem_key(ctx)
            || self.studio.keyboard(ctx, &self.settings)
        {
            return;
        }
        if let Some(pane) = self.active().filter(|p| p.attachments.pending()) {
            let key = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Key {
                        key: key @ (Key::Escape | Key::Backspace | Key::Tab | Key::Enter),
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.is_none() => Some(*key),
                    _ => None,
                })
            });
            if let Some(key) = key {
                if pane.attachments.key(key) {
                    self.insert_pictures();
                }
                ctx.request_repaint();
                return;
            }
        }
        if !self.strip.marked.is_empty() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.strip.marked.clear();
            return;
        }
        if self.focus_mode && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.focus_mode = false;
            return;
        }
        let mut skip_alt_text = false;
        for event in ctx.input(|i| i.events.clone()) {
            if let Event::Key {
                key,
                pressed,
                repeat,
                ..
            } = &event
            {
                if self.completion_key == Some(*key) {
                    if *pressed && *repeat {
                        continue;
                    }
                    self.completion_key = None;
                }
            }
            if let Some(a) = chord(&event, mods)
                .and_then(|c| self.settings.keys.lookup(c))
                .filter(|&a| self.settings.action_enabled(a))
            {
                if matches!(event, Event::Key { repeat: true, .. })
                    && !matches!(
                        a,
                        Action::Larger
                            | Action::Smaller
                            | Action::PageDown
                            | Action::PageUp
                            | Action::MoreTransparent
                            | Action::LessTransparent
                    )
                {
                    continue;
                }
                skip_alt_text = matches!(event,Event::Key{modifiers,..} if modifiers.alt);
                self.perform(ctx, a, Some(event));
                if a == Action::Targets || self.panel.is_some() || tab_menu::list_open(ctx) {
                    break;
                }
                continue;
            }
            match event {
                Event::MouseWheel {
                    delta, modifiers, ..
                } if modifiers.ctrl && modifiers.shift && delta.y != 0. => {
                    self.adjust_transparency(ctx, if delta.y > 0. { -5 } else { 5 });
                }
                Event::MouseWheel {
                    delta, modifiers, ..
                } if modifiers.ctrl && delta.y != 0. => {
                    self.perform(
                        ctx,
                        if delta.y > 0. {
                            Action::Larger
                        } else {
                            Action::Smaller
                        },
                        None,
                    );
                }
                Event::Text(s) if !s.is_empty() => {
                    if skip_alt_text {
                        skip_alt_text = false;
                        continue;
                    }
                    if let Some(p) = self.active() {
                        if !p.replace_input(&s) {
                            p.send(s);
                        }
                    }
                }
                Event::Paste(s) if !(mods.ctrl && mods.shift) => {
                    self.paste_request(s);
                    if self.panel.is_some() {
                        break;
                    }
                }
                Event::Copy if !mods.shift => {
                    if let Some(p) = self.active() {
                        if !p.copy(ctx) && mods.ctrl {
                            p.send(vec![3]);
                        }
                    }
                }
                Event::Cut => {
                    if let Some(p) = self.active() {
                        p.send(vec![24]);
                    }
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers: m,
                    ..
                } => {
                    skip_alt_text = false;
                    let code = if m.ctrl {
                        physical_key.unwrap_or(key)
                    } else {
                        key
                    };
                    if let Some(index) = number_tab(code, m) {
                        let target = self.sessions().nth(index);
                        if let Some((slot, member)) = target {
                            self.select_session(slot, member);
                        }
                        if self.panel == Some(Panel::Settings) {
                            break;
                        }
                        continue;
                    }
                    let lang = self.settings.hints_locale();
                    let hints = self.settings.hints;
                    let Some(pane) = self.active() else { continue };
                    if code == Key::Escape && m.is_none() && pane.cancel_word_selection() {
                        continue;
                    }
                    if m.ctrl
                        && m.shift
                        && !m.alt
                        && matches!(code, Key::ArrowLeft | Key::ArrowRight)
                        && pane.select_word(code)
                    {
                        continue;
                    }
                    if matches!(code, Key::Backspace | Key::Delete)
                        && !m.alt
                        && pane.replace_input("")
                    {
                        continue;
                    }
                    let word =
                        code == Key::ArrowRight && m.ctrl && !m.alt && !m.shift && !m.mac_cmd;
                    if hints
                        && (word || (m.is_none() && matches!(code, Key::ArrowRight | Key::Escape)))
                    {
                        if let Some(hint) = pane.hint.take() {
                            let current = crate::hints::prompt(
                                pane.session.parser.lock().unwrap().screen(),
                                pane.session.profile.name,
                            )
                            .and_then(|p| crate::hints::suggest(&p, &pane.project, lang));
                            if current.as_ref() == Some(&hint) {
                                if code == Key::Escape {
                                    pane.dismissed = true;
                                } else if word {
                                    pane.send(hint.next_word().to_owned());
                                } else {
                                    pane.send(hint.suffix);
                                }
                                continue;
                            }
                        }
                    }
                    let exited = pane.session.status.lock().unwrap().is_some();
                    if exited && code == Key::Enter {
                        match Session::open_in(
                            pane.session.profile.clone(),
                            ctx,
                            pane.session.size,
                            pane.session.directory.clone(),
                        ) {
                            Ok(session) => {
                                let title = std::mem::take(&mut pane.title);
                                *pane = Pane::new(session);
                                pane.title = title;
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                        continue;
                    }
                    if code == Key::C && m.ctrl && (pane.copy(ctx) || m.shift) {
                        continue;
                    }
                    let app = pane
                        .session
                        .parser
                        .lock()
                        .unwrap()
                        .screen()
                        .application_cursor();
                    if let Some(data) = input::encode(code, m, app) {
                        pane.send(data);
                    }
                }
                _ => {}
            }
        }
    }
}
