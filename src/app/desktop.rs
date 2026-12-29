//! One native viewport per terminal window. The desktop owns the live tabs,
//! so moving a tab never serializes a shell or starts another process.
use super::*;
use crate::{i18n::tr, instance};
use egui::{ViewportCommand as Win, ViewportId};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::{mpsc, Arc, Mutex};
use windows_sys::Win32::{
    Foundation::POINT,
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    UI::WindowsAndMessaging::*,
};

pub(super) enum NewWindow {
    Empty,
    Detach(Source),
}

pub(crate) struct Host {
    desktop: Arc<Mutex<Desktop>>,
    launches: mpsc::Receiver<PathBuf>,
}

struct Desktop {
    root: isize,
    windows: Vec<View>,
    serial: u64,
    preview: Option<(ViewportId, Rect)>,
}

struct View {
    id: ViewportId,
    hwnd: isize,
    scale: f32,
    start: egui::ViewportBuilder,
    app: Velox,
}

impl Host {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        folder: bool,
        resume: Option<crate::updates::restart::Resume>,
        launch: instance::Launch,
    ) -> Self {
        let app = Velox::new(cc, folder, resume);
        let handle = match cc.window_handle().map(|w| w.as_raw()) {
            Ok(RawWindowHandle::Win32(win)) => win.hwnd.get(),
            _ => 0,
        };
        let root = View {
            id: ViewportId::ROOT,
            hwnd: 0,
            scale: 1.,
            start: Default::default(),
            app,
        };
        Self {
            desktop: Arc::new(Mutex::new(Desktop {
                root: handle,
                windows: vec![root],
                serial: 0,
                preview: None,
            })),
            launches: instance::listen(launch, cc.egui_ctx.clone(), handle),
        }
    }
}

impl eframe::App for Host {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        let mut desk = self.desktop.lock().unwrap();
        for folder in self.launches.try_iter() {
            if !desk.windows.is_empty() {
                desk.open(ctx, 0, Some(folder), None);
            }
        }
        if let Some(i) = desk.index(ViewportId::ROOT) {
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(win) = handle.as_raw() {
                    desk.windows[i].hwnd = win.hwnd.get();
                }
            }
            desk.frame(ctx, i);
        }
        if desk.windows.is_empty() {
            ctx.send_viewport_cmd(Win::Close);
            instance::wake(ctx, desk.root);
            return;
        }
        for view in &desk.windows {
            if view.id == ViewportId::ROOT {
                continue;
            }
            let weak = Arc::downgrade(&self.desktop);
            ctx.show_viewport_deferred(view.id, view.start.clone(), move |ctx, _| {
                let Some(host) = weak.upgrade() else { return };
                let mut desk = host.lock().unwrap();
                if let Some(i) = desk.index(ctx.viewport_id()) {
                    desk.frame(ctx, i);
                }
            });
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        for view in &mut self.desktop.lock().unwrap().windows {
            view.app.flush_settings();
        }
    }
}

impl View {
    fn bind(&mut self, ctx: &Context) -> bool {
        self.scale = ctx.pixels_per_point();
        if self.hwnd != 0 {
            return true;
        }
        // eframe exposes a raw window handle only for its root. Look up our
        // new viewport once, before replacing its unique bootstrap title.
        let Some(title) = &self.start.title else {
            return false;
        };
        let name: Vec<_> = title.encode_utf16().chain([0]).collect();
        // SAFETY: name is NUL terminated. Never operate on a foreign window.
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), name.as_ptr());
            let mut pid = 0;
            if hwnd.is_null()
                || GetWindowThreadProcessId(hwnd, &mut pid)
                    != windows_sys::Win32::System::Threading::GetCurrentThreadId()
                || pid != std::process::id()
            {
                ctx.request_repaint();
                return false;
            }
            self.hwnd = hwnd as isize;
            SetForegroundWindow(hwnd);
        }
        ctx.send_viewport_cmd(Win::Title("Velox Terminal".into()));
        ctx.send_viewport_cmd(Win::Focus);
        true
    }
}

impl Desktop {
    fn index(&self, id: ViewportId) -> Option<usize> {
        self.windows.iter().position(|v| v.id == id)
    }

    fn open(
        &mut self,
        ctx: &Context,
        origin: usize,
        folder: Option<PathBuf>,
        source: Option<Source>,
    ) {
        let parent = &self.windows[origin];
        let mut app = Velox::empty(parent.app.settings.clone());
        app.startup_dir = folder.or_else(|| {
            parent
                .app
                .tabs
                .get(parent.app.current)?
                .pane()
                .session
                .directory
                .clone()
        });
        if source.is_none() {
            app.spaces.defer_start(true);
        }
        self.serial += 1;
        let id = ViewportId::from_hash_of(("velox", self.serial));
        let title = format!("Velox Terminal {}-{}", std::process::id(), self.serial);
        let mut start = crate::viewport().with_title(title);
        if let Some(rect) =
            ctx.input(|i| i.raw.viewports.get(&parent.id).and_then(|v| v.inner_rect))
        {
            start = start
                .with_position(rect.min + vec2(36., 36.))
                .with_inner_size(rect.size());
        }
        let target = self.windows.len();
        self.windows.push(View {
            id,
            hwnd: 0,
            scale: 1.,
            start,
            app,
        });
        if let Some(src) = source {
            if !self.transfer(ctx, origin, target, src, 0) {
                self.windows.pop();
                return;
            }
        }
        instance::wake(ctx, self.root);
    }

    fn frame(&mut self, ctx: &Context, i: usize) {
        if !self.windows[i].bind(ctx) {
            return;
        }
        let id = self.windows[i].id;
        let multiple = self.windows.len() > 1;
        let drag = self.windows[i].app.drag.source;
        let view = &mut self.windows[i];
        view.app.multiple_windows = multiple;
        let close = view.app.update_window(ctx, view.hwnd, i == 0);
        let had_tabs = !view.app.tabs.is_empty();
        if multiple {
            // Preferences belong to the installation. Keep other views from
            // overwriting changes with an old copy when their debouncer fires.
            let (left, right) = self.windows.split_at_mut(i);
            let (here, right) = right.split_first_mut().unwrap();
            for other in left.iter_mut().chain(right) {
                if other.app.settings.git_panel && !here.app.settings.git_panel {
                    other.app.studio.disable_git();
                }
                if other.app.settings != here.app.settings {
                    other.app.settings = here.app.settings.clone();
                    ctx.request_repaint_of(other.id);
                }
            }
        }
        if let Some((target, r)) = self
            .preview
            .filter(|(target, _)| *target == id && ctx.screen_rect().width() >= 210.)
        {
            let p = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new(("incoming", target)),
            ));
            let ink = ctx.style().visuals.widgets.active.bg_fill;
            p.rect_filled(r.expand(1.), 3., ink);
            let pos = pos2(
                r.center().x.clamp(105., ctx.screen_rect().right() - 105.),
                r.bottom().min(ctx.screen_rect().bottom() - 42.) + 18.,
            );
            let badge = Rect::from_center_size(pos, vec2(194., 31.));
            p.rect_filled(badge, 7., ctx.style().visuals.window_fill);
            p.text(
                pos,
                Align2::CENTER_CENTER,
                tr("Move tab"),
                FontId::proportional(14.),
                ink,
            );
        }
        if !close {
            self.drag(ctx, i, drag);
            match self.windows[i].app.new_window.take() {
                Some(NewWindow::Empty) => self.open(ctx, i, None, None),
                Some(NewWindow::Detach(src)) => self.open(ctx, i, None, Some(src)),
                None => {}
            }
        }
        if close || had_tabs && self.windows[i].app.tabs.is_empty() {
            let mut removed = self.windows.remove(i);
            removed.app.flush_settings();
            if !self.windows.is_empty() && id == ViewportId::ROOT {
                ctx.send_viewport_cmd(Win::CancelClose);
                ctx.send_viewport_cmd(Win::Visible(false));
            }
            if let Some(first) = self.windows.first() {
                ctx.request_repaint_of(first.id);
            }
            instance::wake(ctx, self.root);
        }
    }

    fn drag(&mut self, ctx: &Context, origin: usize, previous: Option<workspace::DragSource>) {
        let app = &self.windows[origin].app;
        let released = ctx.input(|i| i.pointer.primary_released());
        let source = if released { previous } else { app.drag.source };
        let active = ctx.input(|i| {
            !i.events.contains(&Event::WindowFocused(false))
                && !i.key_pressed(Key::Escape)
                && !i.modifiers.ctrl
                && (i.pointer.primary_down() || released)
        });
        let drop = if let Some(workspace::DragSource::Terminal(src)) = source.filter(|_| active) {
            self.destination(ctx, origin)
                .map(|(i, gap, line)| (src, i, gap, line))
        } else {
            None
        };
        let next = drop
            .filter(|_| !released)
            .map(|(_, i, _, r)| (self.windows[i].id, r));
        if self.preview != next && (previous.is_some() || app.drag.source.is_some()) {
            if let Some((id, _)) = self.preview {
                ctx.request_repaint_of(id);
            }
            self.preview = next;
            if let Some((id, _)) = next {
                ctx.request_repaint_of(id);
            }
        }
        if let Some((src, target, gap, _)) = drop.filter(|_| released) {
            self.transfer(ctx, origin, target, src, gap);
        }
    }

    fn destination(&self, ctx: &Context, origin: usize) -> Option<(usize, usize, Rect)> {
        if self.windows.len() < 2 {
            return None;
        }
        let view = &self.windows[origin];
        let mut pt = POINT::default();
        // Captured mouse coordinates are relative to the source even on another
        // monitor. Convert via physical pixels using each viewport's own scale.
        // SAFETY: POINT is local and all cached HWNDs belong to this UI thread.
        unsafe {
            if let Some(p) = ctx.pointer_interact_pos() {
                if ctx.screen_rect().contains(p) {
                    return None;
                }
                pt.x = (p.x * view.scale).round() as i32;
                pt.y = (p.y * view.scale).round() as i32;
                if ClientToScreen(view.hwnd as _, &mut pt) == 0 {
                    return None;
                }
            } else if GetCursorPos(&mut pt) == 0 {
                return None;
            }
            let hwnd = WindowFromPoint(pt);
            let index = self
                .windows
                .iter()
                .position(|v| v.hwnd != 0 && v.hwnd == hwnd as isize)?;
            if index == origin || ScreenToClient(hwnd, &mut pt) == 0 {
                return None;
            }
            let other = &self.windows[index];
            if !other.app.accepts_tabs() {
                return None;
            }
            let pos = pos2(pt.x as f32 / other.scale, pt.y as f32 / other.scale);
            if let Some((workspace::DropTarget::Insert(gap), r, _)) =
                other.app.tab_target(None, pos)
            {
                return Some((index, gap, r));
            }
            // Dropping on the terminal body appends before trailing settings.
            let gap = other.app.tabs.len()
                + usize::from(
                    other.app.settings_open && other.app.settings_slot() < other.app.tabs.len(),
                );
            let line = other
                .app
                .drag
                .slots
                .last()
                .map(|(_, r, _)| {
                    if other.app.settings.tab_style == 2 {
                        Rect::from_min_size(r.left_bottom(), vec2(r.width(), 3.))
                    } else {
                        Rect::from_min_size(r.right_top(), vec2(3., r.height()))
                    }
                })
                .unwrap_or_else(|| Rect::from_min_size(pos2(8., 4.), vec2(3., 36.)));
            Some((index, gap, line))
        }
    }

    fn transfer(
        &mut self,
        ctx: &Context,
        origin: usize,
        target: usize,
        src: Source,
        gap: usize,
    ) -> bool {
        let (left, right) = self.windows.split_at_mut(origin.max(target));
        let (from, to) = if origin < target {
            (&mut left[origin], &mut right[0])
        } else {
            (&mut right[0], &mut left[target])
        };
        if !to.app.accepts_tabs() {
            return false;
        }
        let Some(tabs) = from.app.release_tabs(ctx, src) else {
            return false;
        };
        to.app.receive_tabs(tabs, gap, to.id);
        ctx.send_viewport_cmd_to(to.id, Win::Focus);
        ctx.request_repaint_of(to.id);
        ctx.request_repaint();
        true
    }
}

impl Tab {
    pub(super) fn attach(&mut self, viewport: ViewportId) {
        for pane in &mut self.panes {
            *pane.session.viewport.lock().unwrap() = viewport;
            pane.last_visit = 0;
        }
    }
}

impl Velox {
    fn accepts_tabs(&self) -> bool {
        self.resume.is_none()
            && self.restarting.is_none()
            && !self.spaces.loading()
            && self.installer.progress().is_none()
            && self.drag.source.is_none()
            && !matches!(self.panel, Some(Panel::Paste | Panel::CloseGroup))
    }

    fn release_tabs(&mut self, ctx: &Context, src: Source) -> Option<Vec<Tab>> {
        if !self.accepts_tabs() {
            return None;
        }
        let tab = self.tabs.iter().find(|t| t.id == src.tab)?;
        if src.member.is_some_and(|m| m >= tab.panes.len()) {
            return None;
        }
        let single_member = src.member.is_some() && tab.group();
        let batch =
            !single_member && self.strip.marked.contains(&src.tab) && self.strip.marked.len() > 1;
        let selected: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if batch {
                    self.strip.marked.contains(&t.id)
                } else {
                    t.id == src.tab
                }
            })
            .map(|(i, _)| i)
            .collect();
        if !single_member && selected.len() == self.tabs.len() && self.protect_editor(ctx) {
            return None;
        }
        let active = self.tabs.get(self.current).map(|t| t.id);
        let mut moved = Vec::new();
        if single_member {
            moved.push(self.extract(src));
        } else {
            for i in selected.into_iter().rev() {
                moved.push(self.take_tab(i));
            }
            moved.reverse();
        }
        self.strip.marked.clear();
        self.current = self
            .tabs
            .iter()
            .position(|t| Some(t.id) == active)
            .or_else(|| self.tabs.iter().position(|t| Some(t.id) == self.previous))
            .unwrap_or(self.current.min(self.tabs.len().saturating_sub(1)));
        self.previous = self
            .previous
            .filter(|id| self.tabs.iter().any(|t| t.id == *id));
        self.panel = None;
        Some(moved)
    }

    fn receive_tabs(&mut self, tabs: Vec<Tab>, gap: usize, id: ViewportId) {
        self.previous = self.tabs.get(self.current).map(|t| t.id);
        self.strip.marked.clear();
        self.panel = None;
        for (offset, mut tab) in tabs.into_iter().enumerate() {
            self.next_id += 1;
            tab.id = self.next_id;
            tab.attach(id);
            self.insert_at_slot((gap + offset).min(self.tab_count()), tab);
        }
        self.sort_pins();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    fn cmd(ctx: &Context) -> Velox {
        let mut app = Velox::empty(Settings::parse("profile=CMD\nmotion=false"));
        let index = app.default_profile();
        app.profiles[index].args = &["/d"];
        app.open(ctx, index, None);
        assert_eq!(app.tabs.len(), 1);
        app
    }

    fn wait_for(session: &Session, text: &str) {
        let start = Instant::now();
        while !session
            .parser
            .lock()
            .unwrap()
            .screen()
            .contents()
            .contains(text)
        {
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "did not receive {text}"
            );
            thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn moving_a_live_group_preserves_state_and_routes_output_to_the_destination() {
        let ctx = test_context();
        let mut from = cmd(&ctx);
        let mut to = cmd(&ctx);
        from.open(&ctx, from.default_profile(), Some(Layout::Columns));
        let tab = &mut from.tabs[0];
        tab.title = "backend".into();
        tab.color = Some(2);
        tab.pinned = true;
        let src = Source {
            tab: tab.id,
            member: None,
        };
        let session = &tab.pane().session;
        let parser = session.parser.clone();
        wait_for(session, ">");
        session.send(b"set /a VELOX_TRANSFER=12345*3\r".to_vec());
        wait_for(session, "37035");
        let target = ViewportId::from_hash_of("second");
        let tabs = from.release_tabs(&ctx, src).unwrap();
        to.settings_open = true;
        to.receive_tabs(tabs, 1, target);
        assert!(from.tabs.is_empty());
        assert_eq!(to.tabs.len(), 2);
        assert_eq!(to.settings_slot(), 2);
        assert_eq!(to.current, 0);
        let group = &to.tabs[0];
        assert_eq!(group.title, "backend");
        assert_eq!(group.color, Some(2));
        assert_eq!(group.mode, Layout::Columns);
        assert_eq!(group.panes.len(), 2);
        assert!(group.pinned);
        assert_ne!(group.id, to.tabs[1].id);
        for pane in &group.panes {
            assert_eq!(*pane.session.viewport.lock().unwrap(), target);
        }
        let moved = &group.pane().session;
        assert!(Arc::ptr_eq(&parser, &moved.parser));
        moved.send(b"set /a VELOX_TRANSFER+7\r".to_vec());
        wait_for(moved, "37042");
        let member = Source {
            tab: group.id,
            member: Some(group.focus),
        };
        let back = to.release_tabs(&ctx, member).unwrap();
        from.receive_tabs(back, 0, ViewportId::ROOT);
        assert_eq!(to.tabs[0].panes.len(), 1);
        assert!(Arc::ptr_eq(&parser, &from.tabs[0].pane().session.parser));
    }

    #[test]
    fn a_stale_or_blocked_drop_never_closes_a_shell() {
        let ctx = test_context();
        let mut from = cmd(&ctx);
        let mut src = Source {
            tab: from.tabs[0].id,
            member: Some(9),
        };
        assert!(from.release_tabs(&ctx, src).is_none());
        src.member = None;
        from.panel = Some(Panel::Paste);
        assert!(from.release_tabs(&ctx, src).is_none());
        assert_eq!(from.tabs.len(), 1);
        assert_eq!(from.tabs[0].id, src.tab);
    }
}
