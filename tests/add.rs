#![cfg(unix)] // The CLI resolves its database from HOME on Unix.

use git2::Repository;
use rusqlite::{Connection, params};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    repo: Repository,
    db: Connection,
}

impl Fixture {
    fn new() -> anyhow::Result<Self> {
        let root = tempfile::tempdir()?;
        let repo = Repository::init(root.path().join("repo"))?;
        let db_path = root.path().join(".emacs.d/org-roam.db");
        fs::create_dir_all(db_path.parent().unwrap())?;
        let db = Connection::open(db_path)?;
        db.execute_batch(
            "CREATE TABLE files (file TEXT);\n             CREATE TABLE nodes (id TEXT, file TEXT);\n             CREATE TABLE links (source TEXT, dest TEXT, type TEXT);",
        )?;
        Ok(Self { root, repo, db })
    }

    fn run(&self, cwd: &Path, note: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
        Command::new(env!("CARGO_BIN_EXE_add-note-and-deps"))
            .current_dir(cwd)
            .env("HOME", self.root.path())
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .arg(note)
            .output()
    }
}

#[test]
fn stages_notes_and_assets_relative_to_workdir() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let workdir = fixture.repo.workdir().unwrap();
    fs::create_dir(workdir.join("nested"))?;
    fs::write(workdir.join("note.org"), "note")?;
    fs::write(workdir.join("nested/asset.png"), "asset")?;

    // Exercise paths reached through a symlink as well as running below the workdir.
    let input_root = fixture.root.path().join("alias");
    std::os::unix::fs::symlink(workdir, &input_root)?;

    let note = input_root.join("note.org");
    let asset = input_root.join("nested/asset.png");
    let quoted = |path: &Path| format!("\"{}\"", path.display());
    fixture
        .db
        .execute("INSERT INTO files VALUES (?1)", [quoted(&note)])?;
    fixture
        .db
        .execute("INSERT INTO nodes VALUES ('note', ?1)", [quoted(&note)])?;
    fixture.db.execute(
        "INSERT INTO links VALUES ('note', ?1, '\"file\"')",
        params![quoted(&asset)],
    )?;

    let cwd = workdir.join("nested");
    let output = fixture.run(&cwd, &note, &[])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut paths: Vec<_> = std::str::from_utf8(&output.stdout)?.lines().collect();
    paths.sort_unstable();
    assert_eq!(paths, ["nested/asset.png", "note.org"]);

    let output = fixture.run(&cwd, &note, &["--absolute-paths"])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut paths: Vec<_> = std::str::from_utf8(&output.stdout)?.lines().collect();
    paths.sort_unstable();
    let mut expected = [note.to_str().unwrap(), asset.to_str().unwrap()];
    expected.sort_unstable();
    assert_eq!(paths, expected);

    let output = fixture.run(&cwd, &note, &["--add", "--absolute-paths"])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let index = fixture.repo.index()?;
    assert!(index.get_path(Path::new("note.org"), 0).is_some());
    assert!(index.get_path(Path::new("nested/asset.png"), 0).is_some());

    let mut index = index;
    let tree = fixture.repo.find_tree(index.write_tree()?)?;
    let signature = git2::Signature::now("Test", "test@example.com")?;
    fixture
        .repo
        .commit(Some("HEAD"), &signature, &signature, "Initial", &tree, &[])?;
    let output = fixture.run(&cwd, &note, &[])?;
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    let output = fixture.run(&cwd, &note, &["--show-all"])?;
    assert!(output.status.success());
    let mut paths: Vec<_> = std::str::from_utf8(&output.stdout)?.lines().collect();
    paths.sort_unstable();
    assert_eq!(paths, ["nested/asset.png", "note.org"]);
    let output = fixture.run(&cwd, &note, &["--show-all", "--absolute-paths"])?;
    assert!(output.status.success());
    let mut paths: Vec<_> = std::str::from_utf8(&output.stdout)?.lines().collect();
    paths.sort_unstable();
    assert_eq!(paths, expected);
    Ok(())
}

#[test]
fn rejects_files_outside_workdir() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let outside = fixture.root.path().join("outside.org");
    fs::write(&outside, "outside")?;
    let cwd = fixture.repo.workdir().unwrap();
    let output = fixture.run(cwd, &outside, &["--add"])?;
    assert!(!output.status.success());
    let output = fixture.run(cwd, &outside, &["--show-all"])?;
    assert!(!output.status.success());
    let output = fixture.run(cwd, &outside, &["--show-all", "--absolute-paths"])?;
    assert!(output.status.success());
    assert_eq!(
        std::str::from_utf8(&output.stdout)?.trim(),
        outside.to_str().unwrap()
    );
    assert!(fixture.repo.index()?.is_empty());
    Ok(())
}
