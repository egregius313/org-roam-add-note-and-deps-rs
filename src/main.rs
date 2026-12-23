//! A tool to add an org-roam note and all its dependencies to the git repository.
use clap::Parser;
use log::{debug, info};
use rusqlite::Connection;
use std::path::PathBuf;

use add_note_and_deps::{
    RoamFile,
    git::{find_git_repo, is_modified},
    references::transitive_closure_of_files,
};

/// Add an org-roam note and all its dependencies to the git repository.
#[derive(Parser)]
struct Args {
    /// Add files to git index instead of printing them
    #[arg(long, action = clap::ArgAction::SetTrue)]
    add: bool,
    /// Only consider files that are new or modified in git
    #[arg(long, action = clap::ArgAction::SetTrue)]
    exclude_unchanged: bool,
    /// Show all files, not just modified ones
    #[arg(long, action = clap::ArgAction::SetTrue)]
    show_all: bool,
    /// Print absolute paths instead of paths relative to the Git workdir
    #[arg(long, action = clap::ArgAction::SetTrue)]
    absolute_paths: bool,
    /// Enable debug logging
    #[arg(long, action = clap::ArgAction::SetTrue)]
    debug: bool,
    /// User Emacs directory to use when locating the database
    #[arg(long)]
    user_emacs_directory: Option<PathBuf>,
    /// Path to org-roam database (overrides automatic discovery)
    #[arg(long = "roam-db")]
    org_roam_db: Option<PathBuf>,
    /// Files to start from
    #[arg(required = true)]
    files: Vec<RoamFile>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    if args.debug {
        env_logger::Builder::new()
            .filter_level(log::LevelFilter::Debug)
            .init();
    } else {
        env_logger::init();
    }

    // Validate an explicit directory even when an explicit database is also supplied.
    if let Some(directory) = &args.user_emacs_directory {
        add_note_and_deps::emacs::validate_user_emacs_directory(directory)?;
    }

    let repo = find_git_repo()?;
    info!("Found git repository at {}", repo.path().display());

    let db_path = if let Some(path) = args.org_roam_db {
        debug!("Checking explicit org-roam database: {}", path.display());
        if !path.is_file() {
            anyhow::bail!("Org-roam database not found: {}", path.display());
        }
        path
    } else {
        add_note_and_deps::roam_db::resolve_org_roam_db_path(args.user_emacs_directory.as_deref())?
    };
    info!("Using org-roam database at {}", db_path.display());

    let conn = Connection::open(db_path)?;
    info!("Connected to database");

    let files = if args.exclude_unchanged {
        transitive_closure_of_files(&conn, &args.files, |file| {
            is_modified(&repo, file.as_ref()).unwrap_or(false)
        })?
    } else {
        // No filtering, include all files
        transitive_closure_of_files(&conn, &args.files, |_| false)?
    };

    if args.add {
        let mut index = repo.index()?;
        for (_, relative_path) in files.workdir_relative_paths(&repo) {
            index.add_path(&relative_path?)?;
        }
        index.write()?;
    } else if args.absolute_paths {
        for file in files.paths() {
            if args.show_all || is_modified(&repo, file)? {
                println!("{}", file.display());
            }
        }
    } else {
        for (file, relative_path) in files.workdir_relative_paths(&repo) {
            if args.show_all || is_modified(&repo, file)? {
                println!("{}", relative_path?.display());
            }
        }
    }

    Ok(())
}
