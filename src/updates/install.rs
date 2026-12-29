//! Fetch only the portable archive identified by the GitHub release API.
//! Keep downloads in memory until the digest and the exact binary entry pass.
use super::{http, Asset, Failure, Release};
use eframe::egui::Context;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc, Arc,
};
use std::time::Duration;

const MAX_PACKAGE: u64 = 64 * 1024 * 1024;
const MAX_BINARY: u64 = 128 * 1024 * 1024;
const INVALID: &str = "Could not verify the update. Your installation is unchanged.";
const NETWORK: &str = "Download failed. Check your connection and try again.";

#[derive(Clone, Debug)]
pub(crate) struct Package {
    path: String,
    entry: String,
    size: usize,
    digest: [u8; 32],
}

impl Package {
    // The URL comes from Release::downloads, never from a response field.
    pub(super) fn from_assets(url: &str, assets: &[Asset]) -> Option<Self> {
        let name = url.rsplit('/').next()?;
        let mut matches = assets
            .iter()
            .filter(|a| a.name == name && a.state == "uploaded");
        let asset = matches.next()?;
        let size = asset.size?;
        if matches.next().is_some() || !(1..=MAX_PACKAGE).contains(&size) {
            return None;
        }
        let hex = asset.digest.as_deref()?.strip_prefix("sha256:")?;
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut digest = [0; 32];
        for (i, byte) in digest.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
        }
        let path = url.strip_prefix("https://github.com")?.to_owned();
        let base = name.strip_suffix("-portable.zip")?;
        Some(Self {
            path,
            entry: format!("{base}/velox.exe"),
            size: size as usize,
            digest,
        })
    }

    fn unpack(&self, bytes: Vec<u8>) -> Option<Vec<u8>> {
        if bytes.len() != self.size || Sha256::digest(&bytes)[..] != self.digest {
            return None;
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
        let binary = archive.by_name(&self.entry).ok()?;
        let size = binary.size();
        if !binary.is_file() || binary.is_symlink() || !(2..=MAX_BINARY).contains(&size) {
            return None;
        }
        let mut exe = Vec::with_capacity(size as usize);
        binary.take(size + 1).read_to_end(&mut exe).ok()?;
        (exe.len() == size as usize && exe.starts_with(b"MZ")).then_some(exe)
    }
}

struct Transfer {
    progress: Arc<AtomicUsize>,
    total: usize,
    result: mpsc::Receiver<Result<Vec<u8>, &'static str>>,
}

#[derive(Default)]
pub(crate) struct Installer {
    transfer: Option<Transfer>,
    pub error: Option<&'static str>,
}

impl Installer {
    pub fn progress(&self) -> Option<usize> {
        let task = self.transfer.as_ref()?;
        Some(task.progress.load(Ordering::Relaxed) * 100 / task.total)
    }

    pub fn cancel(&mut self) {
        self.transfer = None;
    }

    pub fn begin(&mut self, release: &Release, ctx: &Context) {
        let Some(package) = release.package.clone() else {
            return;
        };
        if self.transfer.is_some() || !release.comparison.is_gt() {
            return;
        }
        self.error = None;
        let progress = Arc::new(AtomicUsize::new(0));
        let counter = Arc::downgrade(&progress);
        let total = package.size;
        let (sender, result) = mpsc::channel();
        let viewport_id = ctx.viewport_id();
        let ui = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("velox-update".into())
            .spawn(move || {
                let bytes = http::download(&package.path, total, |count| {
                    let current = counter.upgrade().ok_or(Failure::Unavailable)?;
                    current.store(count, Ordering::Relaxed);
                    Ok(())
                });
                if counter.upgrade().is_none() {
                    return;
                }
                let value = bytes
                    .map_err(|e| {
                        if e == Failure::Invalid {
                            INVALID
                        } else {
                            NETWORK
                        }
                    })
                    .and_then(|bytes| package.unpack(bytes).ok_or(INVALID));
                if sender.send(value).is_ok() {
                    ui.request_repaint_of(viewport_id);
                }
            });
        if spawned.is_ok() {
            self.transfer = Some(Transfer {
                progress,
                total,
                result,
            });
            ctx.request_repaint();
        } else {
            self.error = Some(NETWORK);
        }
    }

    pub fn poll(&mut self, ctx: &Context) -> Option<Vec<u8>> {
        let task = self.transfer.as_ref()?;
        let result = match task.result.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) => Err(NETWORK),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return None;
            }
        };
        self.transfer = None;
        ctx.request_repaint();
        match result {
            Ok(exe) => Some(exe),
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    const BASE: &str = "velox-terminal-1.2.3-windows-x64";

    fn package(bytes: &[u8]) -> Package {
        use std::fmt::Write as _;
        let mut digest = String::from("sha256:");
        for byte in Sha256::digest(bytes) {
            write!(digest, "{byte:02x}").unwrap();
        }
        let data = serde_json::json!({
            "tag_name":"v1.2.3", "prerelease":false, "draft":false,
            "assets":[{"state":"uploaded","size":bytes.len(),"name":format!("{BASE}-portable.zip"),
                "digest":digest,
                "browser_download_url":"https://example.invalid/injected"}]
        });
        crate::updates::fetch(
            |_, _| {
                Ok(crate::updates::Response {
                    status: 200,
                    text: data.to_string(),
                })
            },
            "1.0.0",
        )
        .unwrap()
        .package
        .unwrap()
    }

    fn archive(entry: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (path, body) in [("velox.ini", "untrusted"), (entry, "MZtest")] {
            zip.start_file(path, SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn package_uses_the_repository_path_and_only_the_expected_binary() {
        let bytes = archive(&format!("{BASE}/velox.exe"));
        let p = package(&bytes);
        assert_eq!(
            p.path,
            format!("/GRSdzn/velox-terminal/releases/download/v1.2.3/{BASE}-portable.zip")
        );
        assert_eq!(p.unpack(bytes.clone()).unwrap(), b"MZtest");
        let mut modified = bytes.clone();
        modified[0] ^= 1;
        assert!(p.unpack(modified).is_none());
        assert!(p.unpack(bytes[1..].to_vec()).is_none());
        for entry in ["velox.exe", "../velox.exe", "wrong/velox.exe"] {
            let wrong = archive(entry);
            assert!(package(&wrong).unpack(wrong).is_none());
        }
    }

    #[test]
    fn no_install_without_unique_digest_and_bounded_size() {
        let mut asset = Asset {
            name: format!("{BASE}-portable.zip"),
            state: "uploaded".into(),
            size: Some(128),
            digest: None,
        };
        let url = format!(
            "https://github.com/GRSdzn/velox-terminal/releases/download/v1.2.3/{}",
            asset.name
        );
        let valid = |a: &Asset| Package::from_assets(&url, std::slice::from_ref(a)).is_some();
        assert!(!valid(&asset));
        asset.digest = Some(format!("sha256:{}", "ab".repeat(32)));
        assert!(valid(&asset));
        assert!(Package::from_assets(&url, &[asset.clone(), asset.clone()]).is_none());
        asset.size = Some(MAX_PACKAGE + 1);
        assert!(!valid(&asset));
        asset.size = Some(0);
        assert!(!valid(&asset));
        asset.size = Some(128);
        asset.digest = Some(format!("sha256:{}", "-1".repeat(32)));
        assert!(!valid(&asset));
    }

    #[test]
    fn cancel_discards_even_a_completed_download() {
        let (tx, result) = mpsc::channel();
        let mut installer = Installer {
            transfer: Some(Transfer {
                progress: Arc::new(AtomicUsize::new(40)),
                total: 80,
                result,
            }),
            error: None,
        };
        assert_eq!(installer.progress(), Some(50));
        tx.send(Ok(vec![1])).unwrap();
        installer.cancel();
        assert!(installer.poll(&Context::default()).is_none());
        assert!(installer.progress().is_none());
    }
}
