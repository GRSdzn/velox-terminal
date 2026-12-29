//! Launches of the same installed copy share one UI thread. Only the startup
//! folder crosses the local pipe. PTYs and terminal input stay in this process.
use eframe::egui::{Context, ViewportId};
use std::{
    env,
    ffi::OsString,
    fs::{File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Path, PathBuf},
    process,
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
    System::{Pipes::*, RemoteDesktop::ProcessIdToSessionId, Threading::*},
    UI::WindowsAndMessaging::AllowSetForegroundWindow,
};

pub enum Launch {
    Host(File),
    Forwarded,
    Standalone,
}

fn session(pid: u32) -> Option<u32> {
    let mut id = 0;
    // SAFETY: the output is a writable session identifier.
    (unsafe { ProcessIdToSessionId(pid, &mut id) } != 0).then_some(id)
}

// A normal launch must never open a shell in an elevated host or a host
// started under a different Windows logon on the same desktop.
fn identity(process: windows_sys::Win32::Foundation::HANDLE) -> Option<(u32, i32, u32)> {
    use windows_sys::Win32::Security::*;
    let mut token = std::ptr::null_mut();
    let mut stats = TOKEN_STATISTICS::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut len = 0;
    // SAFETY: the two fixed-size token queries have matching output types.
    // The returned token handle is closed on both success and failure.
    unsafe {
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let ok = GetTokenInformation(
            token,
            TokenStatistics,
            std::ptr::from_mut(&mut stats).cast(),
            size_of_val(&stats) as u32,
            &mut len,
        ) != 0
            && GetTokenInformation(
                token,
                TokenElevation,
                std::ptr::from_mut(&mut elevation).cast(),
                size_of_val(&elevation) as u32,
                &mut len,
            ) != 0;
        CloseHandle(token);
        ok.then_some((
            stats.AuthenticationId.LowPart,
            stats.AuthenticationId.HighPart,
            elevation.TokenIsElevated,
        ))
    }
}

fn peer(file: &File, server: bool) -> Option<u32> {
    let mut pid = 0;
    let get = if server {
        GetNamedPipeServerProcessId
    } else {
        GetNamedPipeClientProcessId
    };
    // SAFETY: both handles remain open during the queries. The path length
    // is in UTF-16 code units and the process handle is closed exactly once.
    unsafe {
        if get(file.as_raw_handle(), &mut pid) == 0 || session(pid)? != session(process::id())? {
            return None;
        }
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            return None;
        }
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, 0, path.as_mut_ptr(), &mut len);
        let remote = identity(proc);
        CloseHandle(proc);
        if remote? != identity(GetCurrentProcess())? {
            return None;
        }
        let image = OsString::from_wide(&path[..len as usize]);
        (ok != 0 && Path::new(&image) == env::current_exe().ok()?).then_some(pid)
    }
}

pub fn launch() -> Launch {
    let mut key = DefaultHasher::new();
    env::current_exe().ok().hash(&mut key);
    session(process::id()).hash(&mut key);
    // SAFETY: GetCurrentProcess returns a borrowed pseudo handle.
    unsafe { identity(GetCurrentProcess()) }.hash(&mut key);
    env!("CARGO_PKG_VERSION").hash(&mut key);
    let name = format!(r"\\.\pipe\Velox-{:016x}", key.finish());
    let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
    // SAFETY: NUL terminated name, default security descriptor, synchronous I/O.
    let handle = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            16,
            65536,
            500,
            std::ptr::null(),
        )
    };
    if handle != INVALID_HANDLE_VALUE {
        // SAFETY: CreateNamedPipeW transferred one owned handle.
        return Launch::Host(unsafe { File::from_raw_handle(handle) });
    }
    let Ok(folder) = env::current_dir() else {
        return Launch::Standalone;
    };
    let bytes: Vec<_> = folder
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect();
    for _ in 0..3 {
        if let Ok(mut pipe) = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
            .open(&name)
        {
            let Some(pid) = peer(&pipe, true) else { break };
            // SAFETY: allow only the verified Velox process to activate the requested window.
            unsafe {
                AllowSetForegroundWindow(pid);
            }
            let mut ack = [0];
            if pipe.write_all(&bytes).is_ok() && pipe.read_exact(&mut ack).is_ok() && ack == [1] {
                return Launch::Forwarded;
            }
            break;
        }
        // SAFETY: wide is the same NUL terminated name.
        unsafe {
            WaitNamedPipeW(wide.as_ptr(), 500);
        }
    }
    Launch::Standalone
}

// Windows skips invalidation for hidden windows. The root still owns the
// event loop after its last tab moves away. Wake it only for lifecycle changes.
pub fn wake(ctx: &Context, root: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, PostMessageW, WM_PAINT,
    };
    ctx.request_repaint_of(ViewportId::ROOT);
    // SAFETY: root is the host HWND. The message carries no pointers.
    unsafe {
        if root != 0 && (IsWindowVisible(root as _) == 0 || IsIconic(root as _) != 0) {
            PostMessageW(root as _, WM_PAINT, 0, 0);
        }
    }
}

pub fn listen(launch: Launch, ctx: Context, root: isize) -> mpsc::Receiver<PathBuf> {
    let (tx, rx) = mpsc::channel();
    if let Launch::Host(mut pipe) = launch {
        std::thread::spawn(move || {
            let handle = pipe.as_raw_handle();
            let mut buf = vec![0u8; 65536];
            loop {
                // SAFETY: the owned synchronous pipe outlives the listener loop.
                if unsafe {
                    ConnectNamedPipe(handle, std::ptr::null_mut()) == 0
                        && GetLastError() != ERROR_PIPE_CONNECTED
                } {
                    break;
                }
                if peer(&pipe, false).is_some() {
                    if let Ok(len) = pipe.read(&mut buf) {
                        let wide: Vec<_> = buf[..len]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .copied()
                            .map(u16::from_le_bytes)
                            .collect();
                        let dir = PathBuf::from(OsString::from_wide(&wide));
                        if len % 2 == 0 && dir.is_absolute() && dir.is_dir() && tx.send(dir).is_ok()
                        {
                            wake(&ctx, root);
                            let _ = pipe.write_all(&[1]);
                            // SAFETY: finish the acknowledgement before disconnecting.
                            unsafe {
                                FlushFileBuffers(handle);
                            }
                        }
                    }
                }
                // SAFETY: no outstanding reads or writes on this pipe.
                unsafe {
                    DisconnectNamedPipe(handle);
                }
            }
        });
    }
    rx
}
