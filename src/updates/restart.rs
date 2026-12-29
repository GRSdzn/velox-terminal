//! Same-volume handoff. The current window and its PTYs stay alive until
//! the replacement reports that it has opened the saved layout.
use super::VERSION;
use std::{
    env, fs, io,
    io::Write,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_DELETE_ON_CLOSE;

const PREFIX: &str = ".velox-update-";
const LAYOUT: &str = "layout.json";
const PREVIOUS: &str = "previous.exe";
const READY: &str = "ready";
const START_FAILED: &str = "The new version could not start. Your sessions are still open.";
const RESTORE_FAILED: &str =
    "Could not restore velox.exe. Keep this window open and use the installer.";
const NO_ACCESS: &str =
    "Cannot update this folder. Close other Velox windows or use the installer.";

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(crate) struct Swap {
    exe: PathBuf,
    dir: PathBuf,
    version: String,
    child: Child,
    started: Instant,
    _lock: fs::File,
}

impl Swap {
    pub fn start(bytes: &[u8], layout: &[u8], tag: &str) -> Result<Self, &'static str> {
        let exe = env::current_exe().map_err(|_| NO_ACCESS)?;
        let root = exe.parent().ok_or(NO_ACCESS)?;
        if exe.file_name().and_then(|n| n.to_str()) != Some("velox.exe")
            || !crate::project::local(&exe)
        {
            return Err(NO_ACCESS);
        }
        let lock = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(root.join(".velox-update.lock"))
            .map_err(|_| NO_ACCESS)?;
        let temp = tempfile::Builder::new()
            .prefix(PREFIX)
            .rand_bytes(16)
            .tempdir_in(root)
            .map_err(|_| NO_ACCESS)?;
        let next = temp.path().join("velox.exe");
        write_new(&next, bytes)
            .and_then(|_| write_new(&temp.path().join(LAYOUT), layout))
            .map_err(|_| NO_ACCESS)?;
        fs::rename(&exe, temp.path().join(PREVIOUS)).map_err(|_| NO_ACCESS)?;
        // From here on, never recursively delete a folder containing the backup.
        let dir = temp.keep();
        let launch = fs::rename(next, &exe).and_then(|_| {
            Command::new(&exe)
                .arg("--resume-update")
                .arg(dir.file_name().unwrap())
                .spawn()
        });
        let child = match launch {
            Ok(child) => child,
            Err(_) => return Err(rollback(&exe, &dir)),
        };
        Ok(Self {
            exe,
            dir,
            child,
            version: tag.trim_start_matches('v').into(),
            started: Instant::now(),
            _lock: lock,
        })
    }

    pub fn poll(&mut self) -> Option<Result<(), &'static str>> {
        let alive = matches!(self.child.try_wait(), Ok(None));
        let ready = self.dir.join(READY);
        let reported = fs::read_to_string(&ready).ok();
        if alive && reported.as_deref() == Some(self.version.as_str()) {
            update_registration(&self.exe, &self.version);
            let _ = fs::remove_file(self.dir.join(LAYOUT));
            let _ = fs::remove_file(ready);
            return Some(Ok(()));
        }
        if alive && reported.is_none() && self.started.elapsed() < Duration::from_secs(45) {
            return None;
        }
        // Only stop the replacement we started, never an existing terminal.
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        Some(Err(rollback(&self.exe, &self.dir)))
    }
}

fn rollback(exe: &Path, dir: &Path) -> &'static str {
    let failed = dir.join("failed.exe");
    if exe.exists() && fs::rename(exe, &failed).is_err() {
        return RESTORE_FAILED;
    }
    if fs::rename(dir.join(PREVIOUS), exe).is_err() {
        let _ = fs::rename(&failed, exe);
        return RESTORE_FAILED;
    }
    for file in [
        failed,
        dir.join(LAYOUT),
        dir.join(READY),
        dir.join("ready.tmp"),
        dir.join("velox.exe"),
    ] {
        let _ = fs::remove_file(file);
    }
    let _ = fs::remove_dir(dir);
    START_FAILED
}

#[test]
fn rollback_restores_only_executable_and_keeps_settings() {
    let temp = tempfile::tempdir().unwrap();
    let stage = temp.path().join("stage");
    fs::create_dir(&stage).unwrap();
    let exe = temp.path().join("velox.exe");
    write_new(&stage.join(PREVIOUS), b"original").unwrap();
    write_new(&stage.join(LAYOUT), b"layout").unwrap();
    write_new(&exe, b"broken").unwrap();
    let settings = temp.path().join("velox.ini");
    write_new(&settings, b"hints=true").unwrap();
    assert_eq!(rollback(&exe, &stage), START_FAILED);
    assert_eq!(fs::read(&exe).unwrap(), b"original");
    assert_eq!(fs::read(&settings).unwrap(), b"hints=true");
    assert!(!stage.exists());
}

#[test]
fn reject_external_resume_paths() {
    for arg in [
        r"..\other",
        r"C:\Windows",
        ".velox-update-..",
        ".velox-update-12345678901234/.",
    ] {
        assert!(Resume::open(arg).is_none());
    }
}

fn update_registration(exe: &Path, version: &str) {
    use winreg::{enums::*, RegKey};
    let root = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = root.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VeloxTerminal",
        KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY,
    ) else {
        return;
    };
    // A portable copy must never change a separate installation's version.
    if let Ok(folder) = key.get_value::<String, _>("InstallLocation") {
        if exe.parent() == Some(Path::new(&folder)) {
            let _ = key.set_value("DisplayVersion", &version);
        }
    }
}

pub(crate) struct Resume(PathBuf);

impl Resume {
    pub fn open(name: &str) -> Option<Self> {
        let id = name.strip_prefix(PREFIX)?;
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let dir = env::current_exe().ok()?.with_file_name(name);
        (crate::project::local(&dir)
            && dir.join(PREVIOUS).is_file()
            && crate::project::local(&dir.join(LAYOUT)))
        .then_some(Self(dir))
    }

    pub fn layout(&self, limit: usize) -> io::Result<Vec<u8>> {
        use io::Read;
        let mut bytes = Vec::new();
        fs::File::open(self.0.join(LAYOUT))?
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }

    pub fn ready(self) -> io::Result<()> {
        // Atomic publication prevents the parent seeing a partly written version.
        let temp = self.0.join("ready.tmp");
        write_new(&temp, VERSION.as_bytes())?;
        fs::rename(temp, self.0.join(READY))?;
        let _ = std::thread::Builder::new()
            .name("update-cleanup".into())
            .spawn(move || {
                for _ in 0..150 {
                    if !self.0.join(READY).exists()
                        && fs::remove_file(self.0.join(PREVIOUS)).is_ok()
                    {
                        let _ = fs::remove_dir(&self.0);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        Ok(())
    }
}
