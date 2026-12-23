use add_note_and_deps::git::is_modified;
use git2::{Repository, Signature};
use std::{fs, path::Path};
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    repo: Repository,
}

impl Fixture {
    fn new() -> anyhow::Result<Self> {
        let root = tempfile::tempdir()?;
        let repo = Repository::init(root.path().join("repo"))?;
        fs::write(repo.workdir().unwrap().join("note.org"), "original\n")?;
        fs::write(repo.workdir().unwrap().join(".gitignore"), "ignored.org\n")?;
        let mut index = repo.index()?;
        index.add_path(Path::new("note.org"))?;
        index.add_path(Path::new(".gitignore"))?;
        let tree_id = index.write_tree()?;
        index.write()?;
        let signature = Signature::now("Test", "test@example.com")?;
        {
            let tree = repo.find_tree(tree_id)?;
            repo.commit(Some("HEAD"), &signature, &signature, "Initial", &tree, &[])?;
        }
        Ok(Self { root, repo })
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.repo.workdir().unwrap().join(name)
    }
}

#[test]
fn detects_git_statuses() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let note = fixture.path("note.org");
    assert!(!is_modified(&fixture.repo, &note)?);

    fs::write(&note, "modified\n")?;
    assert!(is_modified(&fixture.repo, &note)?);

    let mut index = fixture.repo.index()?;
    index.add_path(Path::new("note.org"))?;
    index.write()?;
    assert!(is_modified(&fixture.repo, &note)?);

    fs::remove_file(&note)?;
    assert!(is_modified(&fixture.repo, &note)?);

    fs::write(fixture.path("new.org"), "new\n")?;
    assert!(is_modified(&fixture.repo, &fixture.path("new.org"))?);

    fs::write(fixture.path("ignored.org"), "ignored\n")?;
    assert!(!is_modified(&fixture.repo, &fixture.path("ignored.org"))?);
    Ok(())
}

#[test]
fn rejects_paths_outside_repository() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let outside = fixture.root.path().join("outside.org");
    fs::write(&outside, "outside\n")?;
    assert!(is_modified(&fixture.repo, &outside).is_err());
    fs::create_dir(fixture.path("nested"))?;
    assert!(is_modified(&fixture.repo, &fixture.path("nested/../../outside.org")).is_err());
    Ok(())
}

#[test]
fn rejects_bare_repository() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let repo = Repository::init_bare(root.path())?;
    let error = is_modified(&repo, &root.path().join("note.org")).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Could not determine git workdir")
    );
    Ok(())
}

#[cfg(unix)]
mod symlinks {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn accepts_paths_through_symlinked_repository() -> anyhow::Result<()> {
        let fixture = Fixture::new()?;
        let alias = fixture.root.path().join("alias");
        symlink(fixture.repo.workdir().unwrap(), &alias)?;
        assert!(!is_modified(&fixture.repo, &alias.join("note.org"))?);
        fs::write(alias.join("note.org"), "modified\n")?;
        assert!(is_modified(&fixture.repo, &alias.join("note.org"))?);
        fs::remove_file(alias.join("note.org"))?;
        assert!(is_modified(&fixture.repo, &alias.join("note.org"))?);
        Ok(())
    }

    #[test]
    fn accepts_real_paths_when_repository_opened_through_symlink() -> anyhow::Result<()> {
        let fixture = Fixture::new()?;
        let alias = fixture.root.path().join("alias");
        symlink(fixture.repo.workdir().unwrap(), &alias)?;
        let repo = Repository::open(alias)?;
        assert!(!is_modified(&repo, &fixture.path("note.org"))?);
        Ok(())
    }

    #[test]
    fn accepts_relative_paths_through_symlinks() -> anyhow::Result<()> {
        let fixture = Fixture::new()?;
        // Keep the process working directory unchanged so tests can run in parallel.
        let cwd = std::env::current_dir()?;
        let local = tempfile::tempdir_in(&cwd)?;
        let alias = local.path().join("alias");
        symlink(fixture.repo.workdir().unwrap(), &alias)?;
        let note = alias.join("note.org");
        let relative = note.strip_prefix(&cwd)?;
        assert!(!is_modified(&fixture.repo, relative)?);
        fs::write(&note, "modified\n")?;
        assert!(is_modified(&fixture.repo, relative)?);
        Ok(())
    }

    #[test]
    fn rejects_symlinks_to_files_outside_repository() -> anyhow::Result<()> {
        let fixture = Fixture::new()?;
        let outside = fixture.root.path().join("outside.org");
        fs::write(&outside, "outside\n")?;
        let link = fixture.path("link.org");
        symlink(outside, &link)?;
        assert!(is_modified(&fixture.repo, &link).is_err());
        Ok(())
    }

    #[test]
    fn resolves_parent_components_after_symlinks() -> anyhow::Result<()> {
        let fixture = Fixture::new()?;
        fs::create_dir(fixture.path("nested"))?;
        let alias = fixture.root.path().join("alias");
        symlink(fixture.path("nested"), &alias)?;
        assert!(!is_modified(&fixture.repo, &alias.join("../note.org"))?);
        Ok(())
    }
}
