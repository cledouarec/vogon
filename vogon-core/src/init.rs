//! Creation of a new workspace.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::load::{FORMAT_VERSION, MANIFEST};

/// A workspace could not be created.
#[derive(Debug)]
pub enum InitError {
    /// The directory already holds a manifest; it is left untouched.
    AlreadyExists(PathBuf),
    /// The directory or the manifest could not be written.
    Io {
        /// Path that could not be written.
        path: PathBuf,
        /// Cause.
        source: io::Error,
    },
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InitError::AlreadyExists(path) => {
                write!(f, "`{}` already exists", path.display())
            }
            InitError::Io { path, source } => {
                write!(f, "cannot write `{}`: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for InitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            InitError::AlreadyExists(_) => None,
            InitError::Io { source, .. } => Some(source),
        }
    }
}

/// Creates a workspace in `dir`, creating the directory if needed, and
/// returns the path of the manifest. The workspace is named after the
/// directory. An existing manifest is never overwritten.
pub fn init(dir: &Path) -> Result<PathBuf, InitError> {
    let io_error = |path: &Path| {
        let path = path.to_owned();
        move |source| InitError::Io { path, source }
    };
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    let name = fs::canonicalize(dir)
        .map_err(io_error(dir))?
        .file_name()
        .map_or_else(
            || "processes".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
    let path = dir.join(MANIFEST);
    let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            return Err(InitError::AlreadyExists(path));
        }
        Err(e) => return Err(io_error(&path)(e)),
    };
    file.write_all(manifest(&name).as_bytes())
        .map_err(io_error(&path))?;
    Ok(path)
}

fn manifest(name: &str) -> String {
    // A JSON string is a valid double-quoted YAML scalar, whatever the name.
    let name = serde_json::Value::from(name);
    format!(
        "# Vogon workspace manifest.
vogon: {FORMAT_VERSION}
name: {name}
responsibility_model: rasic
sources:
  - \"roles/**/*.yaml\"
  - \"work-products/**/*.yaml\"
  - \"guidance/**/*.yaml\"
  - \"processes/**/*.yaml\"
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::load;

    #[test]
    fn creates_a_workspace_that_loads_without_diagnostics() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("acme #1");
        let path = init(&dir).unwrap();
        assert_eq!(path, dir.join(MANIFEST));

        let loaded = load(&path).unwrap();
        assert_eq!(loaded.diagnostics, []);
        let workspace = loaded.workspace.unwrap();
        assert_eq!(workspace.manifest.name, "acme #1");
        assert!(workspace.elements.is_empty());
    }

    #[test]
    fn never_overwrites_a_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(MANIFEST);
        fs::write(&path, "keep me").unwrap();
        assert!(matches!(init(tmp.path()), Err(InitError::AlreadyExists(p)) if p == path));
        assert_eq!(fs::read_to_string(&path).unwrap(), "keep me");
    }
}
