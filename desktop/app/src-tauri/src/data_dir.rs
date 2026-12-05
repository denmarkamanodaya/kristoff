//! Data carry-over across the two renames. Phase 8 changed the bundle id from `app.kristoff.desktop`
//! to `ph.lexph.desktop`, and the app data folder follows the id: on the first `LexPH` launch the old
//! folder (threads, PDFs, usage) is COPIED into the new one and the old folder is left as it was
//! (docs/desktop/phases/phase-8-lexph-byok.md §2). The 2026-12-05 project rename then renamed the
//! database file from `kristoff.db` to `lexph.db`, in place. The legacy names below exist only so
//! these two steps can find old data.

use std::fs;
use std::io;
use std::path::Path;

/// The app data folder name of the pre-Phase 8 builds (their bundle id).
pub const OLD_IDENTIFIER: &str = "app.kristoff.desktop";

/// The database file of the builds up to 0.3.1; its presence marks a folder as holding old data.
pub const LEGACY_DB_FILE: &str = "kristoff.db";

/// The database file the app opens.
pub const DB_FILE: &str = "lexph.db";

/// The SQLite side files that follow the database name.
const SIDE_SUFFIXES: [&str; 2] = ["-wal", "-shm"];

/// Renames `kristoff.db` (and its WAL and shared-memory files) to `lexph.db` in `dir`, when the
/// legacy file exists and `lexph.db` does not. Returns whether anything was renamed.
///
/// # Errors
/// The first IO failure. The side files move before the main file, so a rename that stops part-way
/// leaves `kristoff.db` in place and the next launch finishes it; no WAL is ever left behind.
pub fn rename_legacy_db(dir: &Path) -> io::Result<bool> {
    let legacy = dir.join(LEGACY_DB_FILE);
    if !legacy.is_file() || dir.join(DB_FILE).exists() {
        return Ok(false);
    }
    for suffix in SIDE_SUFFIXES {
        let side = dir.join(format!("{LEGACY_DB_FILE}{suffix}"));
        if side.exists() {
            fs::rename(side, dir.join(format!("{DB_FILE}{suffix}")))?;
        }
    }
    fs::rename(legacy, dir.join(DB_FILE))?;
    Ok(true)
}

/// Copies the pre-Phase 8 data folder (a sibling of `new_dir` named [`OLD_IDENTIFIER`]) into `new_dir`.
/// Returns whether anything was copied.
///
/// # Errors
/// The first IO failure. A copy that fails part-way leaves no database in `new_dir` (the database
/// is moved in last), so the next launch tries again.
pub fn carry_over(new_dir: &Path) -> io::Result<bool> {
    match new_dir.parent() {
        Some(parent) => carry_over_from(&parent.join(OLD_IDENTIFIER), new_dir),
        None => Ok(false),
    }
}

/// Copies `old_dir` into `new_dir` when `old_dir` holds app data and `new_dir` does not yet (under
/// either database name). Entries already in `new_dir` are kept. The database and its WAL files are
/// copied last, under their legacy name; [`rename_legacy_db`] renames them afterwards.
///
/// # Errors
/// The first IO failure.
pub fn carry_over_from(old_dir: &Path, new_dir: &Path) -> io::Result<bool> {
    let has_data = new_dir.join(DB_FILE).exists() || new_dir.join(LEGACY_DB_FILE).exists();
    if !old_dir.join(LEGACY_DB_FILE).is_file() || has_data {
        return Ok(false);
    }
    fs::create_dir_all(new_dir)?;
    let mut db_files = Vec::new();
    for entry in fs::read_dir(old_dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(LEGACY_DB_FILE) {
            db_files.push(name);
        } else if !new_dir.join(&name).exists() {
            copy_tree(&entry.path(), &new_dir.join(&name))?;
        }
    }
    // The WAL and shared-memory files before the main file, so the database appears complete.
    db_files.sort_by_key(|n| n.len() == LEGACY_DB_FILE.len());
    for name in db_files {
        fs::copy(old_dir.join(&name), new_dir.join(&name))?;
    }
    Ok(true)
}

/// Copies a file, or a folder and everything in it.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return fs::copy(from, to).map(|_| ());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy_tree(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
