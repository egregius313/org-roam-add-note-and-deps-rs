#![cfg(unix)]

use git2::Repository;
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

/// Owns the home directory, repository, note and databases used by one test.
/// TempDir removes the entire fixture when it is dropped.
struct Fixture {
    home: TempDir,
    repo: PathBuf,
    note: PathBuf,
}

impl Fixture {
    fn new() -> anyhow::Result<Self> {
        let home = tempfile::tempdir()?;
        let repo = home.path().join("repo");
        Repository::init(&repo)?;
        let note = repo.join("note.org");
        fs::write(&note, "note")?;
        Ok(Self { home, repo, note })
    }

    fn home_emacs_dir(&self) -> PathBuf {
        self.home.path().join(".emacs.d")
    }

    fn xdg_config_home(&self) -> PathBuf {
        self.home.path().join("xdg")
    }

    fn xdg_emacs_dir(&self) -> PathBuf {
        self.xdg_config_home().join("emacs")
    }

    fn default_config_emacs_dir(&self) -> PathBuf {
        self.home.path().join(".config/emacs")
    }

    fn create_database(&self, directory: &Path) -> anyhow::Result<PathBuf> {
        fs::create_dir_all(directory)?;
        let database = directory.join("org-roam.db");
        Connection::open(&database)?.execute_batch(
            "CREATE TABLE files (file TEXT);\n             CREATE TABLE nodes (id TEXT, file TEXT);\n             CREATE TABLE links (source TEXT, dest TEXT, type TEXT);",
        )?;
        Ok(database)
    }

    /// Build an isolated CLI invocation. Individual tests may add flags or environment variables.
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_add-note-and-deps"));
        command
            .current_dir(&self.repo)
            .env("HOME", self.home.path())
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("RUST_LOG")
            .arg(&self.note);
        command
    }

    fn debug_logs(&self, xdg_config_home: Option<&Path>) -> anyhow::Result<String> {
        let mut command = self.command();
        command.arg("--debug");
        if let Some(path) = xdg_config_home {
            command.env("XDG_CONFIG_HOME", path);
        }
        let output = command.output()?;
        assert_success(&output);
        Ok(String::from_utf8(output.stderr)?)
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_failure(output: &Output) {
    assert!(
        !output.status.success(),
        "command unexpectedly succeeded: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_selected_database(logs: &str, database: &Path) {
    let message = format!("Using org-roam database at {}", database.display());
    assert!(
        logs.contains(&message),
        "expected {message:?} in logs:\n{logs}"
    );
}

#[test]
fn fixture_removes_its_files_on_drop() -> anyhow::Result<()> {
    let home = {
        let fixture = Fixture::new()?;
        fixture.create_database(&fixture.home_emacs_dir())?;
        fixture.home.path().to_path_buf()
    };
    assert!(
        !home.exists(),
        "fixture directory was not removed: {}",
        home.display()
    );
    Ok(())
}

#[test]
fn searches_directories_in_order_and_logs_checks() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let home_emacs = fixture.home_emacs_dir();
    let xdg = fixture.xdg_config_home();
    let xdg_emacs = fixture.xdg_emacs_dir();
    let fallback = fixture.default_config_emacs_dir();
    let home_db = fixture.create_database(&home_emacs)?;
    let xdg_db = fixture.create_database(&xdg_emacs)?;
    let fallback_db = fixture.create_database(&fallback)?;

    assert_selected_database(&fixture.debug_logs(Some(&xdg))?, &home_db);
    fs::remove_dir_all(&home_emacs)?;
    let logs = fixture.debug_logs(Some(&xdg))?;
    assert!(
        logs.contains(&format!(
            "Checking user-emacs-directory: {}",
            home_emacs.display()
        )),
        "{logs}"
    );
    assert_selected_database(&logs, &xdg_db);
    fs::remove_dir_all(&xdg_emacs)?;
    assert_selected_database(&fixture.debug_logs(Some(&xdg))?, &fallback_db);
    assert_selected_database(&fixture.debug_logs(None)?, &fallback_db);

    let output = fixture.command().output()?;
    assert_success(&output);
    assert!(!String::from_utf8_lossy(&output.stderr).contains("DEBUG"));
    Ok(())
}

#[test]
fn explicit_directory_and_database_overrides() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.create_database(&fixture.home_emacs_dir())?;
    let custom = fixture.home.path().join("custom");
    let database = fixture.create_database(&custom)?;

    let output = fixture
        .command()
        .arg("--debug")
        .arg("--user-emacs-directory")
        .arg(&custom)
        .output()?;
    assert_success(&output);
    assert_selected_database(&String::from_utf8(output.stderr)?, &database);

    let missing = fixture.home.path().join("missing");
    let output = fixture
        .command()
        .arg("--user-emacs-directory")
        .arg(&missing)
        .output()?;
    assert_failure(&output);
    assert!(String::from_utf8_lossy(&output.stderr).contains(missing.to_str().unwrap()));

    let output = fixture
        .command()
        .arg("--user-emacs-directory")
        .arg(&fixture.note)
        .output()?;
    assert_failure(&output);
    let empty = fixture.home.path().join("empty");
    fs::create_dir(&empty)?;
    let output = fixture
        .command()
        .arg("--user-emacs-directory")
        .arg(&empty)
        .output()?;
    assert_failure(&output);

    let output = fixture.command().arg("--roam-db").arg(&database).output()?;
    assert_success(&output);
    let missing_db = missing.join("org-roam.db");
    let output = fixture
        .command()
        .arg("--roam-db")
        .arg(&missing_db)
        .output()?;
    assert_failure(&output);
    assert!(!missing_db.exists());
    let output = fixture
        .command()
        .arg("--roam-db")
        .arg(&database)
        .arg("--user-emacs-directory")
        .arg(&missing)
        .output()?;
    assert_failure(&output);
    Ok(())
}

#[test]
fn discovers_legacy_doom_database() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.create_database(&fixture.home_emacs_dir().join(".local/cache"))?;
    assert_success(&fixture.command().output()?);
    Ok(())
}
