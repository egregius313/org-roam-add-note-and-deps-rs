#![cfg(unix)]

use git2::Repository;
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    repo: PathBuf,
    note: PathBuf,
}

impl Fixture {
    fn new() -> anyhow::Result<Self> {
        let root = tempfile::tempdir()?;
        let repo = root.path().join("repo");
        Repository::init(&repo)?;
        let note = repo.join("note.org");
        fs::write(&note, "note")?;
        Ok(Self { root, repo, note })
    }

    fn db(&self, dir: &Path) -> anyhow::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let path = dir.join("org-roam.db");
        Connection::open(&path)?.execute_batch("CREATE TABLE files (file TEXT); CREATE TABLE nodes (id TEXT, file TEXT); CREATE TABLE links (source TEXT, dest TEXT, type TEXT);")?;
        Ok(path)
    }

    fn run(&self, args: &[&str], xdg: Option<&Path>) -> std::io::Result<Output> {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_add-note-and-deps"));
        cmd.current_dir(&self.repo)
            .env("HOME", self.root.path())
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("RUST_LOG");
        if let Some(xdg) = xdg {
            cmd.env("XDG_CONFIG_HOME", xdg);
        }
        cmd.args(args).arg(&self.note).output()
    }
}

#[test]
fn searches_directories_in_order_and_logs_checks() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let home_emacs = fixture.root.path().join("emacs.d");
    let xdg = fixture.root.path().join("xdg");
    let xdg_emacs = xdg.join("emacs");
    let fallback = fixture.root.path().join(".config/emacs");
    let home_db = fixture.db(&home_emacs)?;
    let xdg_db = fixture.db(&xdg_emacs)?;
    let fallback_db = fixture.db(&fallback)?;
    let run = |xdg| -> anyhow::Result<String> {
        let out = fixture.run(&["--debug"], xdg)?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(String::from_utf8(out.stderr)?)
    };
    assert!(run(Some(&xdg))?.contains(home_db.to_str().unwrap()));
    fs::remove_dir_all(&home_emacs)?;
    let logs = run(Some(&xdg))?;
    assert!(logs.contains(home_emacs.to_str().unwrap()));
    assert!(logs.contains(xdg_db.to_str().unwrap()));
    fs::remove_dir_all(&xdg_emacs)?;
    assert!(run(Some(&xdg))?.contains(fallback_db.to_str().unwrap()));
    assert!(run(None)?.contains(fallback_db.to_str().unwrap()));
    let output = fixture.run(&[], None)?;
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("DEBUG"));
    Ok(())
}

#[test]
fn explicit_directory_and_database_overrides() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.db(&fixture.root.path().join("emacs.d"))?;
    let custom = fixture.root.path().join("custom");
    let db = fixture.db(&custom)?;
    let custom_str = custom.to_str().unwrap();
    let out = fixture.run(&["--debug", "--user-emacs-directory", custom_str], None)?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains(db.to_str().unwrap()));
    let missing = fixture.root.path().join("missing");
    let out = fixture.run(&["--user-emacs-directory", missing.to_str().unwrap()], None)?;
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains(missing.to_str().unwrap()));
    let out = fixture.run(
        &["--user-emacs-directory", fixture.note.to_str().unwrap()],
        None,
    )?;
    assert!(!out.status.success());
    let empty = fixture.root.path().join("empty");
    fs::create_dir(&empty)?;
    let out = fixture.run(&["--user-emacs-directory", empty.to_str().unwrap()], None)?;
    assert!(!out.status.success());
    let out = fixture.run(&["--roam-db", db.to_str().unwrap()], None)?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let missing_db = missing.join("org-roam.db");
    let out = fixture.run(&["--roam-db", missing_db.to_str().unwrap()], None)?;
    assert!(!out.status.success());
    assert!(!missing_db.exists());
    let out = fixture.run(
        &[
            "--roam-db",
            db.to_str().unwrap(),
            "--user-emacs-directory",
            missing.to_str().unwrap(),
        ],
        None,
    )?;
    assert!(!out.status.success());
    Ok(())
}

#[test]
fn discovers_legacy_doom_database() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let emacs = fixture.root.path().join("emacs.d");
    fixture.db(&emacs.join(".local/cache"))?;
    let out = fixture.run(&[], None)?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}
