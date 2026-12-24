//! Locate the org-roam database.
use log::debug;
use std::path::{Path, PathBuf};

use crate::emacs::{resolve_user_emacs_directory, validate_user_emacs_directory};

/// Resolve the database under the selected user Emacs directory.
pub fn resolve_org_roam_db_path(user_emacs_directory: Option<&Path>) -> anyhow::Result<PathBuf> {
    let directory = match user_emacs_directory {
        Some(path) => validate_user_emacs_directory(path)?,
        None => resolve_user_emacs_directory()?,
    };
    // The second location preserves compatibility with Doom Emacs installations.
    let candidates = [
        directory.join("org-roam.db"),
        directory.join(".local/cache/org-roam.db"),
    ];
    for path in &candidates {
        debug!("Checking org-roam database: {}", path.display());
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
    }
    anyhow::bail!(
        "Org-roam database not found in user Emacs directory: {}",
        directory.display()
    )
}
