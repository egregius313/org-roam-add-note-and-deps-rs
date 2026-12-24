//! Resolve the directory used for Emacs configuration.
use log::debug;
use std::{
    env,
    path::{Path, PathBuf},
};

/// Check an explicitly supplied Emacs directory without falling back.
pub fn validate_user_emacs_directory(path: &Path) -> anyhow::Result<PathBuf> {
    debug!("Checking user-emacs-directory: {}", path.display());
    if !path.is_dir() {
        anyhow::bail!(
            "User Emacs directory not found or not a directory: {}",
            path.display()
        );
    }
    Ok(path.to_path_buf())
}

#[inline]
fn env_var_as_path(varname: &str) -> Result<PathBuf, env::VarError> {
    env::var(varname).map(PathBuf::from)
}

/// Find the first existing user Emacs directory in the configured search order.
pub fn resolve_user_emacs_directory() -> anyhow::Result<PathBuf> {
    #[allow(unused_mut)]
    let mut candidates: Vec<PathBuf> = vec![];

    #[cfg(target_family = "unix")]
    {
        let home = env::home_dir();
        if let Some(home) = &home {
            candidates.push(home.join(".emacs.d"));
        }
        if let Ok(xdg) = env_var_as_path("XDG_CONFIG_HOME") {
            candidates.push(xdg.join("emacs"));
        }
        if let Some(home) = &home {
            candidates.push(home.join(".config/emacs"));
        }
    }
    #[cfg(target_family = "windows")]
    {
        if let Ok(appdata) = env_var_as_path("APPDATA") {
            let roaming = appdata.join("Roaming");
            candidates.push(roaming.join(".emacs.d"))
        }
        if let Ok(appdata) = env_var_as_path("LOCALAPPDATA") {
            let roaming = appdata.join("Roaming");
            candidates.push(roaming.join(".emacs.d"))
        }
    }
    for path in candidates.into_iter() {
        debug!("Checking user-emacs-directory: {}", path.display());
        if path.is_dir() {
            return Ok(path);
        }
    }
    anyhow::bail!("Could not find a user Emacs directory; specify --user-emacs-directory")
}
