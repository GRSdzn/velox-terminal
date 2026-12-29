//! Persist layouts only. Shell output, typed commands and environment are never serialized.
use super::*;
use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    io,
    sync::mpsc,
};

const LIBRARY: &str = "velox.workspaces.json";
const SESSION: &str = "velox.session.json";
const LIMIT: usize = 32;
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Snapshot {
    active: usize,
    groups: Vec<Group>,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
struct Group {
    #[serde(default)]
    color: Option<usize>,
    #[serde(default)]
    expanded: bool,
    #[serde(default)]
    pinned: bool,
    title: String,
    layout: Layout,
    ratio: f32,
    focus: usize,
    panes: Vec<Shell>,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
struct Shell {
    profile: String,
    title: String,
    directory: Option<PathBuf>,
}

impl Shell {
    fn capture(pane: &Pane) -> Self {
        Self {
            profile: pane.session.profile.name.to_owned(),
            title: pane.title.clone(),
            directory: pane.session.directory.clone(),
        }
    }
}

impl Group {
    fn capture(tab: &Tab) -> Self {
        Self {
            color: tab.color,
            expanded: tab.expanded,
            pinned: tab.pinned,
            title: tab.title.clone(),
            layout: tab.mode,
            ratio: tab.ratio,
            focus: tab.focus,
            panes: tab.panes.iter().map(Shell::capture).collect(),
        }
    }
}

impl Snapshot {
    fn capture(app: &Velox) -> Self {
        Self {
            active: app.current,
            groups: app.tabs.iter().map(Group::capture).collect(),
        }
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        (
            self.groups.len(),
            self.groups.iter().map(|g| g.panes.len()).sum(),
        )
    }

    fn validate(&self) -> io::Result<()> {
        if self.counts().1 > LIMIT {
            return Err(io::Error::other(tr("Maximum 32 panes per workspace")));
        }
        if self.active >= self.groups.len()
            || self
                .groups
                .iter()
                .any(|g| g.focus >= g.panes.len() || !(0.1..=0.9).contains(&g.ratio))
        {
            return Err(io::Error::other(tr("Invalid layout")));
        }
        Ok(())
    }

    fn launch(
        &self,
        ctx: &Context,
        profiles: &[Profile],
        viewport: &geometry::Viewport,
    ) -> anyhow::Result<Vec<Tab>> {
        self.validate()?;
        let mut tabs = Vec::new();
        // Keep the new sessions separate until the entire layout is ready.
        for group in &self.groups {
            let mut panes = Vec::new();
            for (index, shell) in group.panes.iter().enumerate() {
                let profile = profiles
                    .iter()
                    .find(|p| p.name == shell.profile)
                    .ok_or_else(|| {
                        anyhow::anyhow!("{} · {}", tr("Profile unavailable"), shell.profile)
                    })?;
                if let Some(dir) = &shell.directory {
                    anyhow::ensure!(
                        crate::project::local(dir) && dir.is_dir(),
                        "{} · {}",
                        tr("Local directory unavailable"),
                        dir.display()
                    );
                }
                let size = viewport.size(group.layout, group.panes.len(), index, group.ratio);
                let session =
                    Session::open_in(profile.clone(), ctx, size, shell.directory.clone())?;
                let mut pane = Pane::new(session);
                pane.title = shell.title.clone();
                panes.push(pane);
            }
            tabs.push(Tab {
                id: 0,
                columns: 1,
                panes,
                focus: group.focus,
                mode: group.layout,
                ratio: group.ratio,
                title: group.title.clone(),
                color: group.color,
                expanded: group.expanded,
                pinned: group.pinned,
                collapsed: false,
                zoomed: false,
            });
        }
        Ok(tabs)
    }
}

fn file(name: &str) -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name(name))
}

fn read<T: serde::de::DeserializeOwned>(name: &str) -> io::Result<Option<T>> {
    use io::Read;
    let input = match fs::File::open(file(name)?) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    input.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::other(tr("Workspace file too large")));
    }
    Ok(Some(serde_json::from_slice(&bytes)?))
}

fn write(name: &str, data: &impl Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(data)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::other(tr("Workspace file too large")));
    }
    config::write_atomic(&file(name)?, &bytes)
}

type Library = BTreeMap<String, Snapshot>;

struct Pending {
    snapshot: Snapshot,
    receiver: mpsc::Receiver<anyhow::Result<Vec<Tab>>>,
    reopen: bool,
    destination: Option<usize>,
}

#[derive(Default)]
pub(super) struct Spaces {
    pub(super) saved: Library,
    pub(super) name: String,
    pub(super) deleting: Option<String>,
    startup_pending: bool,
    folder_launch: bool,
    closed: VecDeque<Snapshot>,
    pending: Option<Pending>,
    // Don't overwrite a saved session if its contents could not be restored.
    pub(super) failed_restore: bool,
}

impl Spaces {
    pub(super) fn defer_start(&mut self, folder_launch: bool) {
        self.folder_launch = folder_launch;
        self.startup_pending = true;
    }

    pub(super) fn loading(&self) -> bool {
        self.startup_pending || self.pending.is_some()
    }

    pub(super) fn refresh(&mut self) -> io::Result<()> {
        self.deleting = None;
        self.name.clear();
        self.saved = read(LIBRARY)?.unwrap_or_default();
        Ok(())
    }

    fn update(&mut self, name: String, snapshot: Option<Snapshot>) -> io::Result<()> {
        // Preserve changes made in other windows since the panel opened.
        let mut current: Library = read(LIBRARY)?.unwrap_or_default();
        if self.saved.get(&name) != current.get(&name) {
            self.saved = current;
            return Err(io::Error::other(tr("Workspace changed in another window")));
        }
        if let Some(snapshot) = snapshot {
            snapshot.validate()?;
            current.insert(name, snapshot);
        } else {
            current.remove(&name);
        }
        write(LIBRARY, &current)?;
        self.saved = current;
        self.name.clear();
        self.deleting = None;
        Ok(())
    }

    pub(super) fn remember(&mut self, tab: &Tab, member: Option<usize>) {
        let group = match member {
            Some(i) => Group {
                color: None,
                expanded: false,
                pinned: false,
                title: String::new(),
                layout: Layout::Stack,
                ratio: 0.5,
                focus: 0,
                panes: vec![Shell::capture(&tab.panes[i])],
            },
            None => Group::capture(tab),
        };
        if group.panes.len() <= LIMIT {
            self.closed.truncate(9);
            self.closed.push_front(Snapshot {
                active: 0,
                groups: vec![group],
            });
        }
    }
}

impl Velox {
    pub(super) fn save_space(&mut self, name: String, delete: bool) {
        let snapshot = (!delete).then(|| Snapshot::capture(self));
        self.error = self
            .spaces
            .update(name, snapshot)
            .err()
            .map(|e| e.to_string());
    }

    pub(super) fn save_session(&mut self) -> io::Result<()> {
        if !self.settings.restore_session
            || self.spaces.folder_launch
            || self.spaces.failed_restore
            || self.spaces.loading()
        {
            return Ok(());
        }
        if self.tabs.is_empty() {
            return write(SESSION, &Option::<Snapshot>::None);
        }
        let snapshot = Snapshot::capture(self);
        snapshot.validate()?;
        write(SESSION, &snapshot)
    }

    pub(super) fn start_update(
        &mut self,
        bytes: &[u8],
    ) -> Result<crate::updates::restart::Swap, &'static str> {
        if self.multiple_windows {
            return Err("Close other windows before updating.");
        }
        const NOT_READY: &str = "Cannot reopen this layout. Check your folders and try again.";
        if self.studio.dirty() {
            return Err("Save or discard your edits first");
        }
        if self.spaces.loading() || self.spaces.failed_restore || self.resume.is_some() {
            return Err(NOT_READY);
        }
        let tag = &self
            .updates
            .latest
            .as_ref()
            .filter(|r| r.comparison.is_gt() && r.package.is_some())
            .ok_or(NOT_READY)?
            .tag;
        let snapshot = Snapshot::capture(self);
        snapshot.validate().map_err(|_| NOT_READY)?;
        let layout =
            serde_json::to_vec(&(self.spaces.folder_launch, snapshot)).map_err(|_| NOT_READY)?;
        if layout.len() > MAX_BYTES {
            return Err(NOT_READY);
        }
        if self.save_at.is_some() {
            self.settings
                .save()
                .map_err(|_| "Could not save settings. Update canceled.")?;
            self.save_at = None;
        }
        crate::updates::restart::Swap::start(bytes, &layout, tag)
    }

    fn start(&mut self, ctx: &Context) {
        if let Some(resume) = &self.resume {
            // A one-time restart must not overwrite the user's normal session file.
            let layout = resume
                .layout(MAX_BYTES)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<(bool, Snapshot)>(&bytes).ok());
            if let Some((folder_launch, snapshot)) = layout {
                self.spaces.folder_launch = folder_launch;
                self.launch_workspace(ctx, snapshot, false);
            } else {
                self.spaces.failed_restore = true;
            }
            return;
        }
        if !self.spaces.folder_launch && self.settings.restore_session {
            match read::<Option<Snapshot>>(SESSION) {
                Ok(Some(Some(snapshot))) => {
                    self.launch_workspace(ctx, snapshot, false);
                    return;
                }
                Err(e) => {
                    self.open(ctx, self.default_profile(), None);
                    self.spaces.failed_restore = true;
                    self.error = Some(e.to_string());
                    return;
                }
                _ => {}
            }
        }
        self.open(ctx, self.default_profile(), None);
    }

    pub(super) fn set_restore(&mut self, ctx: &Context, enabled: bool) {
        self.settings.restore_session = enabled;
        self.spaces.failed_restore = false;
        self.save_soon(ctx);
        let result = if enabled {
            self.save_session()
        } else {
            file(SESSION).and_then(fs::remove_file).or_else(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(e)
                }
            })
        };
        self.error = result.err().map(|e| e.to_string());
    }

    pub(super) fn clone_tab(&mut self, ctx: &Context, index: usize) {
        let slot = self.shell_slot(index) + 1;
        self.clone_at(ctx, index, slot);
    }

    pub(super) fn clone_at(&mut self, ctx: &Context, index: usize, gap: usize) {
        if self.spaces.loading() {
            return;
        }
        let mut group = Group::capture(&self.tabs[index]);
        group.pinned = false;
        self.launch_workspace(
            ctx,
            Snapshot {
                active: 0,
                groups: vec![group],
            },
            false,
        );
        if let Some(pending) = self.spaces.pending.as_mut() {
            pending.destination = Some(gap);
        }
    }

    pub(super) fn closed_menu(&self, ui: &mut Ui) -> Option<Snapshot> {
        if self.spaces.closed.is_empty() {
            return None;
        }
        let mut restore = None;
        ui.menu_button(tr("Recently closed"), |ui| {
            ui.set_max_width(320.);
            ui.add_enabled_ui(!self.spaces.loading(), |ui| {
                for (n, snapshot) in self.spaces.closed.iter().enumerate() {
                    let group = &snapshot.groups[0];
                    let shell = &group.panes[group.focus];
                    let title = [&group.title, &shell.title, &shell.profile]
                        .into_iter()
                        .find(|s| !s.is_empty())
                        .unwrap_or(&shell.profile);
                    let folder = shell
                        .directory
                        .as_deref()
                        .and_then(|p| p.file_name())
                        .unwrap_or_default()
                        .to_string_lossy();
                    let name = if folder.is_empty() {
                        title.to_string()
                    } else {
                        format!("{title}  ·  {folder}")
                    };
                    if ui
                        .add(egui::Button::new(format!("{}    {name}", n + 1)).truncate())
                        .clicked()
                    {
                        restore = Some(snapshot.clone());
                        ui.close_menu();
                    }
                }
            });
        });
        restore
    }

    pub(super) fn reopen(&mut self, ctx: &Context) {
        if let Some(snapshot) = self.spaces.closed.front().cloned() {
            self.launch_workspace(ctx, snapshot, true);
        }
    }

    pub(super) fn launch_workspace(&mut self, ctx: &Context, snapshot: Snapshot, reopen: bool) {
        if self.spaces.loading() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let profiles = self.profiles.clone();
        let viewport = self.launch_viewport(ctx);
        let workspace = snapshot.clone();
        let viewport_id = ctx.viewport_id();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(workspace.launch(&repaint, &profiles, &viewport));
            repaint.request_repaint_of(viewport_id);
        });
        self.spaces.pending = Some(Pending {
            snapshot,
            receiver,
            reopen,
            destination: None,
        });
        self.panel = None;
        self.error = None;
    }

    pub(super) fn poll_workspace(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.spaces.startup_pending) {
            self.start(ctx);
        }
        let Some(pending) = &self.spaces.pending else {
            return;
        };
        let result = match pending.receiver.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!(tr("Invalid layout"))),
        };
        let pending = self.spaces.pending.take().unwrap();
        match result {
            Ok(tabs) => {
                let previous = self.tabs.get(self.current).map(|t| t.id);
                let mut active = self.tabs.len() + pending.snapshot.active;
                for mut tab in tabs {
                    tab.attach(ctx.viewport_id());
                    self.next_id += 1;
                    tab.id = self.next_id;
                    if let Some(gap) = pending.destination {
                        self.insert_at_slot(gap.min(self.tab_count()), tab);
                        active = self.current;
                        if let Some(index) = self.tabs.iter().position(|t| Some(t.id) == previous) {
                            self.current = index;
                        }
                    } else {
                        self.tabs.push(tab);
                    }
                }
                // Don't redirect input if another panel was opened during launch.
                if self.panel.is_none() {
                    self.select(active);
                }
                self.sort_pins();
                if pending.reopen {
                    if let Some(i) = self
                        .spaces
                        .closed
                        .iter()
                        .position(|v| v == &pending.snapshot)
                    {
                        self.spaces.closed.remove(i);
                    }
                }
            }
            Err(error) => {
                if self.tabs.is_empty() {
                    if self.resume.is_none() {
                        self.open(ctx, self.default_profile(), None);
                    }
                    self.spaces.failed_restore = true;
                }
                self.error = Some(error.to_string());
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn restores_layout_without_serializing_terminal_text() {
    let ctx = test_context();
    let mut app = Velox::empty(Settings::parse("profile=CMD"));
    let cmd = app.default_profile();
    app.profiles[cmd].args = &["/d"];
    app.open(&ctx, cmd, None);
    app.split(&ctx, true);
    app.tabs[0].ratio = 0.61;
    app.tabs[0].title = "Сборка".into();
    app.tabs[0].panes[1].title = "Logs".into();
    app.active()
        .unwrap()
        .session
        .parser
        .lock()
        .unwrap()
        .process(b"temporary-output");
    app.open(&ctx, cmd, None);
    let snap = Snapshot::capture(&app);
    let json = serde_json::to_string(&snap).unwrap();
    assert!(!json.contains("temporary-output"));
    let viewport = app.launch_viewport(&ctx);
    let restored = snap.launch(&ctx, &app.profiles, &viewport).unwrap();
    assert_eq!(snap.active, 1);
    assert_eq!(restored.len(), 2);
    assert_eq!(Group::capture(&restored[0]), snap.groups[0]);
    for (index, pane) in restored[0].panes.iter().enumerate() {
        assert_eq!(
            pane.session.size,
            viewport.size(Layout::Rows, 2, index, 0.61)
        );
    }
    assert!(snap.launch(&ctx, &[], &viewport).is_err());
    let mut invalid = snap;
    invalid.groups[0].panes[0].directory = Some(r"\\host\share".into());
    assert!(invalid.launch(&ctx, &app.profiles, &viewport).is_err());
}

#[test]
fn rejects_empty_or_inconsistent_layouts() {
    let mut snapshot = Snapshot {
        active: 0,
        groups: vec![],
    };
    assert!(snapshot.validate().is_err());
    let mut group = Group {
        color: Some(2),
        expanded: true,
        pinned: true,
        title: "開発".into(),
        layout: Layout::Grid,
        ratio: 0.35,
        focus: 0,
        panes: vec![Shell {
            profile: "CMD".into(),
            title: "Код".into(),
            directory: Some(r"D:\Мой проект".into()),
        }],
    };
    snapshot.groups.push(group.clone());
    let json = serde_json::to_string(&snapshot).unwrap();
    assert_eq!(snapshot, serde_json::from_str(&json).unwrap());
    assert!(snapshot.validate().is_ok());
    group.focus = 1;
    snapshot.groups.push(group);
    assert!(snapshot.validate().is_err());
    snapshot.groups = vec![snapshot.groups[0].clone(); LIMIT + 1];
    assert!(snapshot.validate().is_err());
}
