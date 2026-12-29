//! One atomic, compressed file per checkpoint. Never unpack paths to disk.
//! The catalog reads only the small first line. Only explicit user actions
//! touch the project tree, and only the editor can write restored contents.
use super::super::{files, local, tr};
use anyhow::{ensure, Result};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const MIB: u64 = 1024 * 1024;
const MAX_FILES: usize = 3000;
const MAX_SOURCE: u64 = 24 * MIB;
pub(super) const DIR: &str = "Velox-History-v1";
const INVALID: &str = "Invalid checkpoint";
const LARGE: &str = "Folder too large for a checkpoint";
const UNAVAILABLE: &str = "Local directory unavailable";

#[derive(Serialize, Deserialize)]
pub(super) struct Meta {
    velox_checkpoint: u8,
    pub root: PathBuf,
    pub name: String,
    pub count: usize,
    pub skipped: usize,
}

pub(super) struct Entry {
    pub path: PathBuf,
    pub size: u64,
    pub meta: Meta,
    pub modified: SystemTime,
}

#[derive(Default)]
pub(super) struct Catalog {
    pub entries: Vec<Entry>,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize)]
struct Source {
    path: PathBuf,
    text: String,
}

pub(super) struct Change {
    pub path: PathBuf,
    pub snapshot: String,
    pub disk: Option<String>,
    pub preview_line: usize,
    pub preview_byte: usize,
}

#[derive(Default)]
pub(super) struct Comparison {
    pub changes: Vec<Change>,
    pub unavailable: usize,
}

pub(super) fn folder(base: &Path) -> Result<PathBuf> {
    ensure!(local(base) && base.is_dir(), tr(UNAVAILABLE));
    let dir = base.join(DIR);
    if dir.try_exists()? {
        ensure!(local(&dir) && dir.is_dir(), tr(UNAVAILABLE));
    }
    Ok(dir)
}

fn header(reader: &mut impl BufRead) -> Result<Meta> {
    let mut line = String::new();
    reader.take(4096).read_line(&mut line)?;
    let meta: Meta = serde_json::from_str(&line)?;
    ensure!(
        meta.velox_checkpoint == 1 && meta.count <= MAX_FILES && meta.name.len() <= 256,
        tr(INVALID)
    );
    Ok(meta)
}

fn entry(path: &Path) -> Result<Entry> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let stamp = name
        .strip_prefix("velox-")
        .and_then(|s| s.strip_suffix(".vhistory"))
        .unwrap_or_default();
    ensure!(
        stamp.len() == 20 && stamp.bytes().all(|b| b.is_ascii_digit()) && local(path),
        tr(INVALID)
    );
    let file = File::open(path)?;
    let info = file.metadata()?;
    ensure!(info.is_file(), tr(INVALID));
    let meta = header(&mut BufReader::new(file))?;
    Ok(Entry {
        path: path.to_owned(),
        size: info.len(),
        modified: info.modified()?,
        meta,
    })
}

pub(super) fn catalog(base: &Path) -> Result<Catalog> {
    let dir = folder(base)?;
    let mut list = Catalog::default();
    if dir.try_exists()? {
        for item in fs::read_dir(dir)? {
            if let Ok(e) = entry(&item?.path()) {
                list.bytes += e.size;
                list.entries.push(e);
            }
        }
        list.entries.sort_unstable_by(|a, b| b.path.cmp(&a.path));
    }
    Ok(list)
}

fn allowed(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !n.starts_with('.')
        && !n.ends_with(['.', ' '])
        && !n.contains([':', '/', '\\'])
        && !n.chars().any(char::is_control)
        && !matches!(
            n.as_str(),
            "target"
                | "node_modules"
                | "build"
                | "dist"
                | "out"
                | "vendor"
                | "__pycache__"
                | "venv"
                | "velox-history-v1"
                | "id_rsa"
                | "id_ed25519"
                | "velox.ini"
        )
        && !n.contains("secret")
        && !n.contains("credential")
        && !matches!(
            n.rsplit('.').next(),
            Some(
                "pem"
                    | "key"
                    | "pfx"
                    | "p12"
                    | "env"
                    | "log"
                    | "vhistory"
                    | "exe"
                    | "dll"
                    | "zip"
                    | "png"
                    | "jpg"
                    | "pdf"
            )
        )
}

fn sources(root: &Path) -> Result<(Vec<Source>, usize)> {
    ensure!(
        root.parent().is_some() && local(root) && root.is_dir(),
        tr(UNAVAILABLE)
    );
    let mut dirs = vec![root.to_owned()];
    let mut result = Vec::new();
    let mut bytes = 0;
    let mut scanned = 0;
    let mut skipped = 0;
    while let Some(dir) = dirs.pop() {
        ensure!(local(&dir), tr(UNAVAILABLE));
        for file in fs::read_dir(dir)? {
            scanned += 1;
            ensure!(scanned <= 20_000, tr(LARGE));
            let file = file?;
            let name = file.file_name();
            let info = file.metadata()?;
            if !name.to_str().is_some_and(allowed) || info.file_attributes() & 0x406 != 0 {
                skipped += 1;
                continue;
            }
            let path = file.path();
            if info.is_dir() {
                dirs.push(path);
                continue;
            }
            if info.is_file() && info.len() <= files::MAX_BYTES as u64 {
                if let Ok(text) = files::read(&path) {
                    bytes += text.len() as u64;
                    ensure!(result.len() < MAX_FILES && bytes <= MAX_SOURCE, tr(LARGE));
                    result.push(Source {
                        path: path.strip_prefix(root)?.to_owned(),
                        text,
                    });
                    continue;
                }
            }
            skipped += 1;
        }
    }
    ensure!(!result.is_empty(), tr("No eligible text files"));
    result.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Ok((result, skipped))
}

pub(super) fn create(base: &Path, root: &Path, name: String, limit: u64) -> Result<()> {
    let dir = folder(base)?;
    ensure!(
        !name.trim().is_empty() && name.len() <= 256 && !name.chars().any(char::is_control),
        tr(INVALID)
    );
    let (data, skipped) = sources(root)?;
    let meta = Meta {
        velox_checkpoint: 1,
        root: root.to_owned(),
        name,
        count: data.len(),
        skipped,
    };
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    ensure!(local(&dir), tr(UNAVAILABLE));
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&mut tmp, &meta)?;
    writeln!(tmp)?;
    ensure!(tmp.as_file().metadata()?.len() < 4096, tr(INVALID));
    let mut writer = GzEncoder::new(&mut tmp, Compression::fast());
    serde_json::to_writer(&mut writer, &data)?;
    writer.finish()?;
    tmp.as_file().sync_all()?;
    // Serialize the quota check and publication across Velox windows.
    let _guard = WRITE.lock().unwrap();
    let list = catalog(base)?;
    ensure!(
        list.entries.len() < 500 && list.bytes + tmp.as_file().metadata()?.len() <= limit,
        tr("History full. Delete checkpoints or increase the limit.")
    );
    let id = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    tmp.persist_noclobber(dir.join(format!("velox-{id:020}.vhistory")))?;
    Ok(())
}

static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) fn remove(base: &Path, paths: &[PathBuf]) -> Result<()> {
    let _guard = WRITE.lock().unwrap();
    let dir = folder(base)?;
    for path in paths {
        ensure!(path.parent() == Some(&dir), tr(INVALID));
        entry(path)?;
        fs::remove_file(path)?;
    }
    Ok(())
}

pub(super) fn compare(base: &Path, root: &Path, path: &Path) -> Result<Comparison> {
    ensure!(
        path.parent() == Some(&folder(base)?) && local(path) && local(root),
        tr(INVALID)
    );
    let mut reader = BufReader::new(File::open(path)?);
    let meta = header(&mut reader)?;
    ensure!(meta.root == root, tr(INVALID));
    let data: Vec<Source> =
        serde_json::from_reader(BufReader::new(GzDecoder::new(reader).take(64 * MIB)))?;
    ensure!(data.len() == meta.count, tr(INVALID));
    let mut review = Comparison::default();
    let mut bytes = 0;
    for source in data {
        let relative = source.path.to_str().unwrap_or_default();
        ensure!(
            !relative.is_empty()
                && relative
                    .split(['\\', '/'])
                    .all(|s| !s.is_empty() && allowed(s))
                && source.text.len() <= files::MAX_BYTES
                && !source.text.contains('\0'),
            tr(INVALID)
        );
        let path = root.join(source.path);
        // A deleted directory, changed junction, binary or oversized file
        // must not prevent review of the remaining files.
        if !path.parent().is_some_and(local) {
            review.unavailable += 1;
            continue;
        }
        let disk = match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => match files::read(&path) {
                Ok(text) => Some(text),
                Err(_) => {
                    review.unavailable += 1;
                    continue;
                }
            },
        };
        if disk.as_ref() != Some(&source.text) {
            bytes += disk.as_ref().map_or(0, |s| s.len() as u64);
            ensure!(bytes <= MAX_SOURCE, tr(LARGE));
            let mut preview_byte = 0;
            let mut preview_line = 0;
            for (a, b) in disk
                .as_deref()
                .unwrap_or_default()
                .split_inclusive('\n')
                .zip(source.text.split_inclusive('\n'))
            {
                if a != b {
                    break;
                }
                preview_byte += a.len();
                preview_line += 1;
            }
            review.changes.push(Change {
                path,
                snapshot: source.text,
                disk,
                preview_byte,
                preview_line,
            });
        }
    }
    Ok(review)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_compare_limit_and_scoped_cleanup() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let base = tmp.path();
        let root = base.join("Проект");
        fs::create_dir(&root)?;
        fs::create_dir(root.join("target"))?;
        for path in [
            ".env",
            "private.pem",
            "credentials.json",
            "target/cache.txt",
            "test.rs",
            "notes.txt",
        ] {
            fs::write(root.join(path), "данные\r\n")?;
        }
        fs::write(root.join("binary"), [0, 1, 2])?;
        assert!(catalog(base)?.entries.is_empty());
        assert!(!folder(base)?.exists());
        create(base, &root, "До изменений".into(), MIB)?;
        let list = catalog(base)?;
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].meta.count, 2);
        let path = &list.entries[0].path;
        assert!(compare(base, &root, path)?.changes.is_empty());
        assert!(compare(base, base, path).is_err());
        fs::write(root.join("test.rs"), "after")?;
        fs::remove_file(root.join("notes.txt"))?;
        let diff = compare(base, &root, path)?.changes;
        assert_eq!(diff.len(), 2);
        assert!(diff[0].disk.is_none());
        assert_eq!(diff[1].snapshot, "данные\r\n");
        fs::write(root.join("test.rs"), [0, 255])?;
        let review = compare(base, &root, path)?;
        assert_eq!(review.changes.len(), 1);
        assert_eq!(review.unavailable, 1);
        fs::write(root.join("test.rs"), "after")?;
        assert!(create(base, &root, "More".into(), list.bytes).is_err());
        assert_eq!(catalog(base)?.bytes, list.bytes);
        let other = folder(base)?.join("velox-00000000000000000000.vhistory");
        fs::write(&other, "unrelated")?;
        assert!(remove(base, std::slice::from_ref(&other)).is_err());
        assert!(remove(&root, std::slice::from_ref(path)).is_err());
        remove(base, std::slice::from_ref(path))?;
        assert!(catalog(base)?.entries.is_empty());
        assert_eq!(fs::read_to_string(other)?, "unrelated");
        assert_eq!(fs::read_to_string(root.join("test.rs"))?, "after");
        Ok(())
    }

    #[test]
    fn rejects_escape_components() {
        for name in [
            "..",
            ".",
            r"C:",
            r"..\file",
            "evil:alternate",
            "bad. ",
            ".git",
            "folder/name",
        ] {
            assert!(!allowed(name));
        }
    }
}
