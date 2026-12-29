use crate::config::Profile;
use eframe::egui;
use portable_pty::{native_pty_system, ChildKiller, PtySize};
use std::{
    io::{Read, Write},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex,
    },
    thread,
};
pub type Parser = vt100::Parser<crate::activity::Activity>;

pub const HISTORY: usize = 5000;

enum Request {
    Write(Vec<u8>),
    Resize(PtySize),
    Stop,
}

pub struct Session {
    pub profile: Profile,
    pub viewport: Arc<Mutex<egui::ViewportId>>,
    pub directory: Option<std::path::PathBuf>,
    revision: Arc<AtomicU64>,
    unread: Arc<AtomicBool>,
    completed: Arc<AtomicBool>,
    pub last: Option<crate::activity::Completion>,
    pub problems: crate::diagnostics::Report,
    pub parser: Arc<Mutex<Parser>>,
    pub status: Arc<Mutex<Option<String>>>,
    tx: Sender<Request>,
    killer: Option<Box<dyn ChildKiller + Send + Sync>>,
    pub size: (u16, u16),
}

fn dimensions((rows, cols): (u16, u16)) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

pub fn new_parser(rows: u16, cols: u16, history: usize) -> Parser {
    Parser::new_with_callbacks(
        rows.try_into().unwrap(),
        cols.try_into().unwrap(),
        history,
        Default::default(),
    )
}

impl Session {
    pub fn open(profile: Profile, ctx: &egui::Context, size: (u16, u16)) -> anyhow::Result<Self> {
        Self::open_in(profile, ctx, size, std::env::current_dir().ok())
    }

    pub fn open_in(
        profile: Profile,
        ctx: &egui::Context,
        size: (u16, u16),
        directory: Option<std::path::PathBuf>,
    ) -> anyhow::Result<Self> {
        let pair = native_pty_system().openpty(dimensions(size))?;
        let mut reader = pair.master.try_clone_reader()?;
        let mut writer = pair.master.take_writer()?;
        let mut child = pair
            .slave
            .spawn_command(profile.command(directory.as_deref()))?;
        let killer = child.clone_killer();
        drop(pair.slave);
        let master = pair.master;
        let parser = Arc::new(Mutex::new(new_parser(size.0, size.1, HISTORY)));
        let status = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel();
        // portable-pty requests PSEUDOCONSOLE_INHERIT_CURSOR on Windows.
        // Answer ConPTY's initial DSR before any resize or keyboard input.
        #[cfg(windows)]
        tx.send(Request::Write(b"\x1b[1;1R".to_vec())).unwrap();

        // ConPTY uses synchronous pipes. Keep draining output while closing the master.
        let output = parser.clone();
        let revision = Arc::new(AtomicU64::new(0));
        let generation = revision.clone();
        let unread = Arc::new(AtomicBool::new(false));
        let dirty = unread.clone();
        let completed = Arc::new(AtomicBool::new(false));
        let done = completed.clone();
        let name = profile.name;
        let viewport = Arc::new(Mutex::new(ctx.viewport_id()));
        let target = viewport.clone();
        let repaint = ctx.clone();
        thread::spawn(move || {
            let mut buf = [0; 32768];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let (first_unread, completion) = {
                            let mut parser = output.lock().unwrap();
                            parser.process(&buf[..n]);
                            generation.fetch_add(1, Ordering::Release);
                            let (screen, activity) = parser.screen_and_callbacks_mut();
                            let finished = activity.observe(screen, name);
                            let completion = activity.last.filter(|_| finished).map(|result| {
                                (
                                    result,
                                    activity.cwd.clone(),
                                    activity.diagnostic_tail(screen),
                                )
                            });
                            (!dirty.swap(true, Ordering::Relaxed) || finished, completion)
                        };
                        // Parse once on the existing reader, outside the terminal
                        // lock. A resize cannot invalidate the captured output.
                        if let Some((result, cwd, tail)) = completion {
                            let batch = tail.map_or_else(Default::default, |(text, partial)| {
                                crate::diagnostics::parse(&text, cwd.as_deref(), partial)
                            });
                            let mut parser = output.lock().unwrap();
                            parser.callbacks_mut().ready = Some((result, batch));
                            done.store(true, Ordering::Release);
                        }
                        // A hidden tab needs one activity indicator, not a frame per read.
                        if first_unread {
                            let id = *target.lock().unwrap();
                            repaint.request_repaint_of(id);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });

        let events = tx.clone();
        let exit = status.clone();
        let target = viewport.clone();
        let repaint = ctx.clone();
        thread::spawn(move || {
            let msg = match child.wait() {
                Ok(code) => localized_format!(
                    "Session ended · exit code {}",
                    "Сеанс завершён · код {}",
                    "Fin de sesión · código {}",
                    code.exit_code()
                ),
                Err(err) => localized_format!(
                    "Process error · {err}",
                    "Ошибка процесса · {err}",
                    "Error del proceso · {err}"
                ),
            };
            *exit.lock().unwrap() = Some(msg);
            let _ = events.send(Request::Stop);
            let id = *target.lock().unwrap();
            repaint.request_repaint_of(id);
        });

        let errors = status.clone();
        let target = viewport.clone();
        let repaint = ctx.clone();
        thread::spawn(move || {
            while let Ok(event) = rx.recv() {
                let result = match event {
                    Request::Write(data) => writer
                        .write_all(&data)
                        .and_then(|_| writer.flush())
                        .map_err(anyhow::Error::from),
                    Request::Resize(size) => master.resize(size),
                    Request::Stop => break,
                };
                if let Err(e) = result {
                    *errors.lock().unwrap() = Some(localized_format!(
                        "ConPTY error · {e}",
                        "Ошибка ConPTY · {e}",
                        "Error de ConPTY · {e}"
                    ));
                    let id = *target.lock().unwrap();
                    repaint.request_repaint_of(id);
                    break;
                }
            }
        });
        Ok(Self {
            profile,
            viewport,
            directory,
            revision,
            unread,
            completed,
            last: None,
            problems: Default::default(),
            parser,
            status,
            tx,
            killer: Some(killer),
            size,
        })
    }

    pub fn poll_completion(&mut self) -> Option<crate::activity::Completion> {
        if !self.completed.load(Ordering::Acquire) {
            return None;
        }
        let mut parser = self.parser.lock().unwrap();
        self.completed.store(false, Ordering::Relaxed);
        let (result, batch) = parser.callbacks_mut().ready.take()?;
        drop(parser);
        let repeated = result.command_id.is_some()
            && self.last.and_then(|c| c.command_id) == result.command_id;
        self.problems.replace(batch, repeated);
        self.last = Some(result);
        self.last
    }

    pub fn last_output(&self) -> Option<String> {
        let mut parser = self.parser.lock().unwrap();
        let (screen, activity) = parser.screen_and_callbacks_mut();
        activity.copy(screen)
    }

    pub fn unread(&self) -> bool {
        self.unread.load(Ordering::Relaxed)
    }

    // Called with the parser locked, before painting its latest revision.
    pub fn acknowledge(&self) {
        self.unread.store(false, Ordering::Relaxed);
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn resize(&mut self, size: (u16, u16)) {
        if self.size == size {
            return;
        }
        self.size = size;
        let mut parser = self.parser.lock().unwrap();
        parser.callbacks_mut().reset_rows();
        parser.set_size(size.0.try_into().unwrap(), size.1.try_into().unwrap());
        self.revision.fetch_add(1, Ordering::Release);
        let _ = self.tx.send(Request::Resize(dimensions(size)));
    }

    pub fn send(&self, data: impl Into<Vec<u8>>) {
        let data = data.into();
        let mut p = self.parser.lock().unwrap();
        let (screen, activity) = p.screen_and_callbacks_mut();
        screen.set_scrollback(0);
        activity.submit(screen, self.profile.name, &data);
        activity.fallback_directory(self.directory.as_deref());
        drop(p);
        let _ = self.tx.send(Request::Write(data));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.tx.send(Request::Stop);
        if let Some(mut killer) = self.killer.take() {
            if self
                .status
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_none()
            {
                thread::spawn(move || {
                    let _ = killer.kill();
                });
            }
        }
    }
}

#[test]
fn handles_streaming_utf8_color_and_history() {
    let mut p = new_parser(2, 20, HISTORY);
    for byte in "\x1b[31mПривет\x1b[m\r\n2\r\n3".as_bytes() {
        p.process(&[*byte]);
    }
    p.screen_mut().set_scrollback(HISTORY);
    assert_eq!(p.screen().scrollback(), 1);
    assert!(p.screen().contents().starts_with("Привет"));
    assert_eq!(
        p.screen().cell(0, 0).unwrap().fgcolor(),
        vt100::Color::Idx(1)
    );
}

#[cfg(windows)]
#[test]
fn conpty_compiler_message() {
    check_shell(
        "CMD",
        "echo src/main.rs:12:3: error: expected %COMSPEC%\r",
        "src/main.rs:12:3: error:",
    );
}

#[cfg(windows)]
#[test]
fn conpty_interactive_cmd() {
    check_shell("CMD", "set /a 12345*67\r", "827115");
}

#[cfg(windows)]
#[test]
fn conpty_powershell_utf8() {
    check_shell(
        "PowerShell",
        "'Привет Ёжик ' + (321 * 47)\r",
        "Привет Ёжик 15087",
    );
}

#[cfg(all(test, windows))]
fn check_shell(name: &str, command: &str, expected: &str) {
    use std::time::{Duration, Instant};
    let mut cmd = crate::config::profiles()
        .into_iter()
        .find(|p| p.name == name)
        .unwrap();
    cmd.args = if name == "CMD" {
        &["/d"]
    } else {
        &[
            "-NoLogo",
            "-NoProfile",
            "-NoExit",
            "-Command",
            crate::config::POWERSHELL_COMPAT,
        ]
    };
    let mut term = Session::open(cmd, &egui::Context::default(), (24, 80)).unwrap();
    term.resize((30, 95));
    let start = Instant::now();
    while !term
        .parser
        .lock()
        .unwrap()
        .screen()
        .contents()
        .contains('>')
    {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "missing {name} prompt"
        );
        thread::sleep(Duration::from_millis(20));
    }
    term.send(command.as_bytes().to_vec());
    loop {
        if term
            .parser
            .lock()
            .unwrap()
            .screen()
            .contents()
            .contains(expected)
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no response from {name}. status: {:?}, output: {:?}",
            term.status.lock().unwrap(),
            term.parser.lock().unwrap().screen().contents()
        );
        thread::sleep(Duration::from_millis(25));
    }
    while term.poll_completion().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(11),
            "no command boundary from {name}: {:?}",
            term.parser.lock().unwrap().screen().contents()
        );
        thread::sleep(Duration::from_millis(20));
    }
    let output = term.last_output().unwrap();
    if expected.contains("error:") {
        let issues = &term.problems.batch.items;
        assert_eq!(issues.len(), 1, "{output:?}");
        assert_eq!((issues[0].line, issues[0].column), (12, 3));
        assert!(issues[0].path.ends_with(r"src\main.rs"));
    }
    assert!(
        output.contains(expected) && !output.contains(command.trim()),
        "{name}: {output:?}"
    );
    term.send(b"exit\r".to_vec());
    while term.status.lock().unwrap().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "{name} did not exit"
        );
        thread::sleep(Duration::from_millis(25));
    }
}
