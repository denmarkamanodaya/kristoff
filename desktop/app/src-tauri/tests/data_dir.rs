//! Data carry-over: the Phase 8 folder copy (the `app.kristoff.desktop` folder is copied into the
//! `ph.lexph.desktop` one on first launch, never over existing data, the old folder left as it was)
//! and the 2026-12-05 database rename (`kristoff.db` to `lexph.db`, in place).

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_app::data_dir::{OLD_IDENTIFIER, carry_over, rename_legacy_db};
use std::fs;
use std::path::Path;

fn old_data(root: &Path) {
    let old = root.join(OLD_IDENTIFIER);
    fs::create_dir_all(old.join("docs/abc")).unwrap();
    fs::write(old.join("kristoff.db"), b"db").unwrap();
    fs::write(old.join("kristoff.db-wal"), b"wal").unwrap();
    fs::write(old.join("docs/abc/whole.pdf"), b"%PDF").unwrap();
}

#[test]
fn copies_the_threads_database_and_pdfs_into_the_new_folder() {
    let root = tempfile::tempdir().unwrap();
    old_data(root.path());
    let new = root.path().join("ph.lexph.desktop");

    let copied = carry_over(&new).unwrap();

    assert!(copied);
    assert_eq!(fs::read(new.join("kristoff.db")).unwrap(), b"db");
    assert_eq!(fs::read(new.join("kristoff.db-wal")).unwrap(), b"wal");
    assert_eq!(fs::read(new.join("docs/abc/whole.pdf")).unwrap(), b"%PDF");
    assert!(
        root.path()
            .join(OLD_IDENTIFIER)
            .join("kristoff.db")
            .exists()
    );
}

#[test]
fn never_copies_over_a_folder_that_already_has_lexph_data() {
    let root = tempfile::tempdir().unwrap();
    old_data(root.path());
    let new = root.path().join("ph.lexph.desktop");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("kristoff.db"), b"newer").unwrap();

    let copied = carry_over(&new).unwrap();

    assert!(!copied);
    assert_eq!(fs::read(new.join("kristoff.db")).unwrap(), b"newer");
    assert!(!new.join("docs").exists());
}

#[test]
fn never_copies_over_a_folder_that_already_has_a_renamed_database() {
    let root = tempfile::tempdir().unwrap();
    old_data(root.path());
    let new = root.path().join("ph.lexph.desktop");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("lexph.db"), b"newer").unwrap();

    let copied = carry_over(&new).unwrap();

    assert!(!copied);
    assert!(!new.join("kristoff.db").exists());
}

#[test]
fn renames_the_legacy_database_and_its_side_files_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("kristoff.db"), b"db").unwrap();
    fs::write(dir.path().join("kristoff.db-wal"), b"wal").unwrap();
    fs::write(dir.path().join("kristoff.db-shm"), b"shm").unwrap();

    let renamed = rename_legacy_db(dir.path()).unwrap();

    assert!(renamed);
    assert_eq!(fs::read(dir.path().join("lexph.db")).unwrap(), b"db");
    assert_eq!(fs::read(dir.path().join("lexph.db-wal")).unwrap(), b"wal");
    assert_eq!(fs::read(dir.path().join("lexph.db-shm")).unwrap(), b"shm");
    assert!(!dir.path().join("kristoff.db").exists());
    assert!(!dir.path().join("kristoff.db-wal").exists());
}

#[test]
fn never_renames_over_an_existing_lexph_database() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("kristoff.db"), b"old").unwrap();
    fs::write(dir.path().join("lexph.db"), b"current").unwrap();

    let renamed = rename_legacy_db(dir.path()).unwrap();

    assert!(!renamed);
    assert_eq!(fs::read(dir.path().join("lexph.db")).unwrap(), b"current");
    assert_eq!(fs::read(dir.path().join("kristoff.db")).unwrap(), b"old");
}

#[test]
fn finishes_a_rename_that_stopped_after_the_side_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("kristoff.db"), b"db").unwrap();
    fs::write(dir.path().join("lexph.db-wal"), b"wal").unwrap();

    let renamed = rename_legacy_db(dir.path()).unwrap();

    assert!(renamed);
    assert_eq!(fs::read(dir.path().join("lexph.db")).unwrap(), b"db");
    assert_eq!(fs::read(dir.path().join("lexph.db-wal")).unwrap(), b"wal");
}

#[test]
fn copy_then_rename_moves_old_folder_data_to_lexph_db() {
    let root = tempfile::tempdir().unwrap();
    old_data(root.path());
    let new = root.path().join("ph.lexph.desktop");

    carry_over(&new).unwrap();
    rename_legacy_db(&new).unwrap();

    assert_eq!(fs::read(new.join("lexph.db")).unwrap(), b"db");
    assert_eq!(fs::read(new.join("lexph.db-wal")).unwrap(), b"wal");
}

#[test]
fn does_nothing_on_a_mac_that_never_ran_an_old_build() {
    let root = tempfile::tempdir().unwrap();
    let new = root.path().join("ph.lexph.desktop");

    assert!(!carry_over(&new).unwrap());
    assert!(!new.exists());
}
