mod metadata;
mod store;

use anyhow::Result;
use clap::{Parser, Subcommand};
use chrono::{DateTime, Duration, Utc};
use metadata::Entry;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/* ---------- helpers ---------- */

fn parse_duration(s: &str) -> Result<Duration> {
    let n: i64 = s[..s.len() - 1].parse()?;
    Ok(match s.chars().last().unwrap() {
        's' => Duration::seconds(n),
        'm' => Duration::minutes(n),
        'h' => Duration::hours(n),
        'd' => Duration::days(n),
        _ => anyhow::bail!("invalid time format"),
    })
}

fn parse_size(s: &str) -> Result<(char, u64)> {
    let sign = s.chars().next().unwrap();
    let (num, unit) = s[1..].split_at(s.len() - 3);
    let base: u64 = num.parse()?;

    let mul = match unit {
        "KB" => 1024,
        "MB" => 1024 * 1024,
        "GB" => 1024 * 1024 * 1024,
        _ => anyhow::bail!("invalid size unit"),
    };

    Ok((sign, base * mul))
}

/* ---------- CLI ---------- */

#[derive(Parser)]
#[command(name = "ash", about = "Safe rm with restore")]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    Rm {
        paths: Vec<PathBuf>,
        #[arg(long)] size: Option<String>,
        #[arg(long)] older: Option<String>,
        #[arg(long)] note: Option<String>,
        #[arg(short, long)] force: bool,
        #[arg(long)] noconfirm: bool,
        #[arg(long)] dry_run: bool,
    },

    Ls {
        #[arg(long)] recent: bool,
        #[arg(long)] older: Option<String>,
        #[arg(long)] dir: Option<PathBuf>,
        #[arg(long)] json: bool,
    },

    Restore {
        target: String,
        #[arg(long)] dir: Option<PathBuf>,
        #[arg(long)] older: Option<String>,
        #[arg(long)] overwrite: bool,
        #[arg(long)] dry_run: bool,
    },

    Gc {
        #[arg(long, default_value = "30")] older_days: i64,
        #[arg(long)] dry_run: bool,
    },
}

/* ---------- main ---------- */

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Command::Rm { paths, size, older, note, force, noconfirm, dry_run } =>
            rm(paths, size, older, note, force, noconfirm, dry_run)?,

        Command::Ls { recent, older, dir, json } =>
            ls(recent, older, dir, json)?,

        Command::Restore { target, dir, older, overwrite, dry_run } =>
            restore(target, dir, older, overwrite, dry_run)?,

        Command::Gc { older_days, dry_run } =>
            gc(older_days, dry_run)?,
    }
    Ok(())
}

/* ---------- shared ---------- */

fn load_entries() -> Result<Vec<Entry>> {
    let p = store::index_file()?;
    if !p.exists() {
        return Ok(Vec::new());
    }
    fs::read_to_string(p)?
        .lines()
        .map(|l| serde_json::from_str(l).map_err(anyhow::Error::from))
        .collect()
}

fn save_entries(entries: &[Entry]) -> Result<()> {
    let index = store::index_file()?;
    let tmp = index.with_extension("tmp");

    let mut f = fs::File::create(&tmp)?;
    for e in entries {
        writeln!(f, "{}", serde_json::to_string(e)?)?;
    }
    f.sync_all()?;
    fs::rename(tmp, index)?;
    Ok(())
}

fn confirm(msg: &str) -> Result<bool> {
    print!("{msg} [y/N]: ");
    io::stdout().flush()?;
    let mut s = String::new();
    io::stdin().read_line(&mut s)?;
    Ok(matches!(s.trim(), "y" | "Y"))
}

/* ---------- rm ---------- */

fn rm(
    paths: Vec<PathBuf>,
    size: Option<String>,
    older: Option<String>,
    note: Option<String>,
    force: bool,
    noconfirm: bool,
    dry_run: bool,
) -> Result<()> {
    if !force && !noconfirm && !confirm(&format!("Remove {} file(s)?", paths.len()))? {
        return Ok(());
    }

    let cutoff = older.map(|o| Utc::now() - parse_duration(&o).unwrap());
    let size_rule = size.map(|s| parse_size(&s).unwrap());

    for path in paths {
        let meta = fs::metadata(&path)?;
        if meta.is_dir() {
            continue;
        }

        if let Some(c) = cutoff {
            let mtime: DateTime<Utc> = meta.modified()?.into();
            if mtime > c {
                continue;
            }
        }

        if let Some((sign, limit)) = size_rule {
            match sign {
                '+' if meta.len() < limit => continue,
                '-' if meta.len() > limit => continue,
                _ => {}
            }
        }

        if dry_run {
            println!("would remove {}", path.display());
            continue;
        }

        let mut f = fs::File::open(&path)?;
        let mut h = Sha256::new();
        std::io::copy(&mut f, &mut h)?;
        let id = format!("{:x}", h.finalize());

        let stored = store::move_file(&path, &id)?;
        let entry = Entry {
            id,
            original_path: path.to_string_lossy().into(),
            stored_path: stored.to_string_lossy().into(),
            size: meta.len(),
            removed_at: Utc::now(),
            restored_at: None,
            note: note.clone(),
        };

        let mut index = OpenOptions::new()
            .create(true)
            .append(true)
            .open(store::index_file()?)?;
        writeln!(index, "{}", serde_json::to_string(&entry)?)?;
    }
    Ok(())
}

/* ---------- ls ---------- */

fn ls(recent: bool, older: Option<String>, dir: Option<PathBuf>, json: bool) -> Result<()> {
    let mut entries = load_entries()?;

    if let Some(o) = older {
        let cutoff = Utc::now() - parse_duration(&o)?;
        entries.retain(|e| e.removed_at < cutoff);
    }

    if let Some(d) = dir {
        let p = d.to_string_lossy();
        entries.retain(|e| e.original_path.starts_with(&*p));
    }

    if recent {
        entries.sort_by_key(|e| std::cmp::Reverse(e.removed_at));
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else {
        for e in entries {
            println!("{}  {:>8}  {}", &e.id[..8], e.size, e.original_path);
        }
    }
    Ok(())
}

/* ---------- restore ---------- */

fn restore(
    target: String,
    dir: Option<PathBuf>,
    older: Option<String>,
    overwrite: bool,
    dry_run: bool,
) -> Result<()> {
    let mut entries = load_entries()?;
    let cutoff = older.map(|o| Utc::now() - parse_duration(&o).unwrap());

    let idx = entries
        .iter()
        .position(|e| {
            e.restored_at.is_none()
                && (e.id.starts_with(&target)
                    || Path::new(&e.original_path)
                        .file_name()
                        .map(|n| n.to_string_lossy() == target)
                        .unwrap_or(false))
                && cutoff.map(|c| e.removed_at < c).unwrap_or(true)
        })
        .ok_or_else(|| anyhow::anyhow!("no matching entry"))?;

    let e = &mut entries[idx];
    let src = PathBuf::from(&e.stored_path);
    let dst = dir.unwrap_or_else(|| PathBuf::from(&e.original_path));

    if dst.exists() && !overwrite {
        anyhow::bail!("destination exists");
    }

    if dry_run {
        println!("would restore {}", dst.display());
        return Ok(());
    }

    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }

    fs::rename(&src, &dst)?;
    e.restored_at = Some(Utc::now());
    save_entries(&entries)?;
    Ok(())
}

/* ---------- gc ---------- */

fn gc(older_days: i64, dry_run: bool) -> Result<()> {
    let cutoff = Utc::now() - Duration::days(older_days);
    let mut keep = Vec::new();

    for e in load_entries()? {
        if e.restored_at.map(|t| t < cutoff).unwrap_or(false) {
            if !dry_run {
                let _ = fs::remove_file(&e.stored_path);
            }
        } else {
            keep.push(e);
        }
    }

    if !dry_run {
        save_entries(&keep)?;
    }
    Ok(())
}
