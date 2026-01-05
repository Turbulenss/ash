use anyhow::{Context, Result};
use dirs::data_dir;
use std::fs;
use std::path::{Path, PathBuf};

/// ~/.local/share/ash (platform-specific via dirs)
pub fn ash_root() -> Result<PathBuf> {
    let base = data_dir().context("no data dir available")?;
    Ok(base.join("ash"))
}

/// ~/.local/share/ash/objects
pub fn objects_dir() -> Result<PathBuf> {
    let p = ash_root()?.join("objects");
    fs::create_dir_all(&p)?;
    Ok(p)
}

/// ~/.local/share/ash/index.jsonl
pub fn index_file() -> Result<PathBuf> {
    let p = ash_root()?.join("index.jsonl");
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(p)
}

/// Move a file into the object store under its hash ID.
/// Uses rename when possible, falls back to copy+fsync+unlink for EXDEV.
pub fn move_file(src: &Path, id: &str) -> Result<PathBuf> {
    let dir = objects_dir()?.join(id);
    fs::create_dir_all(&dir)?;

    // Use monotonic-ish nanoseconds, avoiding deprecated API
    let ts = chrono::Utc::now()
        .timestamp_nanos_opt()
        .context("failed to generate timestamp")?;

    let dst = dir.join(ts.to_string());

    match fs::rename(src, &dst) {
        Ok(_) => return Ok(dst),
        Err(e) if e.raw_os_error() != Some(18) => return Err(e.into()), // not EXDEV
        Err(_) => {} // EXDEV → fallback
    }

    fs::copy(src, &dst)?;
    fs::File::open(&dst)?.sync_all()?;
    fs::remove_file(src)?;
    Ok(dst)
}
