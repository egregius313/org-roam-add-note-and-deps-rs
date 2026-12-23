use rusqlite::types::{Assign, FromSql, ToSql};
use std::{
    env::current_dir,
    path::{Path, PathBuf},
};

/// A wrapper around [`PathBuf`] to represent a file in the org-roam system.
///
/// The path is always absolute.
///
/// The path is stored in the database with double quotes around it, so when converting to and from SQL,
/// we need to add or remove the quotes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct RoamFile(PathBuf);

impl std::fmt::Display for RoamFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.display())
    }
}

impl AsRef<Path> for RoamFile {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl<T: Into<PathBuf>> From<T> for RoamFile {
    fn from(p: T) -> Self {
        #[inline(always)]
        fn try_from<T: Into<PathBuf>>(p: T) -> Result<RoamFile, std::io::Error> {
            let path: PathBuf = p.into();

            if path.is_absolute() {
                return Ok(RoamFile(path));
            }
            let file_name = path.canonicalize()?;
            let expanded_path = current_dir()?.join(file_name);
            Ok(RoamFile(expanded_path))
        }
        match try_from(p) {
            Ok(rf) => rf,
            Err(e) => panic!("Failed to convert to RoamFile: {}", e),
        }
    }
}

impl ToSql for RoamFile {
    fn to_sql(&self, a: Assign<'_>) -> rusqlite::Result<()> {
        let path = format!(r#""{}""#, self.0.to_str().unwrap());
        path.to_sql(a)
    }
}

impl FromSql for RoamFile {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        #[allow(non_upper_case_globals)]
        const InvalidType: rusqlite::types::FromSqlError =
            rusqlite::types::FromSqlError::InvalidType;
        match value {
            rusqlite::types::ValueRef::Text(s) => {
                let s = std::str::from_utf8(s).map_err(|_| InvalidType)?;
                let s = s
                    .strip_prefix('"')
                    .ok_or(InvalidType)?
                    .strip_suffix('"')
                    .ok_or(InvalidType)?;
                Ok(RoamFile(PathBuf::from(s)))
            }
            _ => Err(InvalidType),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RoamFile;
    use rusqlite::Connection;

    #[test]
    fn sql_round_trip_preserves_quoted_path() -> rusqlite::Result<()> {
        let conn = Connection::open_in_memory()?;
        let file = RoamFile::from("/tmp/org-roam/a note.org");

        let stored: String = conn.query_row("SELECT ?1", [&file], |row| row.get(0))?;
        assert_eq!(stored, "\"/tmp/org-roam/a note.org\"");

        let restored: RoamFile = conn.query_row("SELECT ?1", [&file], |row| row.get(0))?;
        assert_eq!(restored, file);
        Ok(())
    }
}
