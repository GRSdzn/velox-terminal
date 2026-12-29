//! Synchronous WinHTTP requests, used only by the manual check's worker.
//! Redirects are manual so a release cannot send a download to an arbitrary host.
use super::{Failure, Response};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::{core::w, Win32::Networking::WinHttp::*};

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, Failure> {
        if raw.is_null() {
            Err(Failure::Network)
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns one non-null WinHTTP handle.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn check(result: i32) -> Result<(), Failure> {
    if result == 0 {
        Err(Failure::Network)
    } else {
        Ok(())
    }
}

pub(super) fn get(host: &str, path: &str) -> Result<Response, Failure> {
    let (status, data) = request(host, path, 512 * 1024, 20, &mut |_| Ok(()))?;
    let text = String::from_utf8(data).map_err(|_| Failure::Invalid)?;
    Ok(Response { status, text })
}

fn asset_location(url: &str) -> Result<(&str, &str), Failure> {
    let https = url.strip_prefix("https://").ok_or(Failure::Invalid)?;
    let slash = https.find('/').ok_or(Failure::Invalid)?;
    let (host, path) = https.split_at(slash);
    if !matches!(
        host,
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
    ) || path.contains(['\\', '#'])
        || path.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(Failure::Invalid);
    }
    Ok((host, path))
}

pub(super) fn download(
    path: &str,
    size: usize,
    mut progress: impl FnMut(usize) -> Result<(), Failure>,
) -> Result<Vec<u8>, Failure> {
    let (status, data) = request("github.com", path, size, 120, &mut progress)?;
    if status == 200 {
        return Ok(data);
    }
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Err(Failure::Unavailable);
    }
    let url = std::str::from_utf8(&data).map_err(|_| Failure::Invalid)?;
    let (host, path) = asset_location(url)?;
    progress(0)?;
    let (status, data) = request(host, path, size, 120, &mut progress)?;
    if status != 200 {
        return Err(Failure::Unavailable);
    }
    Ok(data)
}

fn request(
    host: &str,
    path: &str,
    limit: usize,
    timeout: u64,
    progress: &mut dyn FnMut(usize) -> Result<(), Failure>,
) -> Result<(u32, Vec<u8>), Failure> {
    let host = wide(host);
    let path = wide(path);
    let started = Instant::now();
    // SAFETY: all calls are synchronous. Each UTF-16 input is null terminated,
    // handles outlive their children, and byte counts match the writable buffers.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Velox-Terminal"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 8000))?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let disable =
            WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        check(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            std::ptr::from_ref(&disable).cast(),
            size_of::<u32>() as u32,
        ))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut len = size_of::<u32>() as u32;
        check(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            std::ptr::from_mut(&mut status).cast(),
            &mut len,
            null_mut(),
        ))?;
        let mut data = Vec::new();
        if (300..400).contains(&status) {
            let mut location = [0u16; 8192];
            len = size_of_val(&location) as u32;
            check(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                location.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
            ))?;
            data = String::from_utf16(&location[..len as usize / 2])
                .map_err(|_| Failure::Invalid)?
                .into_bytes();
        } else if status == 200 {
            let mut buf = [0u8; 32768];
            loop {
                if started.elapsed() > Duration::from_secs(timeout) {
                    return Err(Failure::Network);
                }
                let mut n = 0;
                check(WinHttpReadData(
                    request.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut n,
                ))?;
                if n == 0 {
                    break;
                }
                if data.len() + n as usize > limit {
                    return Err(Failure::Invalid);
                }
                data.extend_from_slice(&buf[..n as usize]);
                progress(data.len())?;
            }
        }
        Ok((status, data))
    }
}

#[test]
fn rejects_untrusted_asset_redirects() {
    assert!(asset_location("https://release-assets.githubusercontent.com/file?key=value").is_ok());
    for url in [
        "http://objects.githubusercontent.com/asset",
        "https://objects.githubusercontent.com.evil.example/a",
        "https://objects.githubusercontent.com@evil.example/a",
        "https://objects.githubusercontent.com/a\r\nx",
        "file:///C:/bad",
    ] {
        assert!(asset_location(url).is_err());
    }
}
