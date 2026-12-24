//! Git-related helper functions.

use git2::Repository;
use std::{
    env::current_dir,
    path::{Path, PathBuf},
};

pub fn find_git_repo() -> anyhow::Result<Repository> {
    let dir = current_dir()?;
    let repo = Repository::discover(dir)?;
    Ok(repo)
}

/// Resolve a path and return it relative to the repository workdir.
pub fn workdir_relative_path(repo: &Repository, path: &Path) -> anyhow::Result<PathBuf> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| anyhow::anyhow!("Could not determine git workdir"))?;
    // Resolve symlink aliases on both sides, allowing missing paths for deleted files.
    let workdir = soft_canonicalize::soft_canonicalize(workdir)?;
    let path = soft_canonicalize::soft_canonicalize(path)?;
    Ok(path.strip_prefix(&workdir)?.to_path_buf())
}

pub fn is_modified(repo: &Repository, path: &Path) -> anyhow::Result<bool> {
    let relative_path = workdir_relative_path(repo, path)?;
    let status = repo.status_file(&relative_path)?;
    Ok(status != git2::Status::CURRENT && status != git2::Status::IGNORED)
}
