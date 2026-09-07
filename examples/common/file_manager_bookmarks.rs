//! Bookmark persistence for the file manager (FS-304, backlog B-049).
//!
//! Stores a versioned list of bookmarked folder paths as JSON under the
//! platform application-data directory (see `Ui::app_data_dir`). Writes are
//! atomic (temp file + rename); foreign schema versions are rejected.

#![allow(dead_code)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BookmarksSchema {
    version: u32,
    paths: Vec<String>,
}

/// In-memory bookmark list with versioned JSON persistence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bookmarks {
    pub paths: Vec<PathBuf>,
}

impl Bookmarks {
    /// Loads bookmarks from `file`. Missing files and unknown schema
    /// versions yield an empty list (never an error).
    pub fn load(file: &Path) -> Self {
        let json = match fs::read_to_string(file) {
            Ok(json) => json,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<BookmarksSchema>(&json) {
            Ok(schema) if schema.version == 1 => {
                let paths = schema
                    .paths
                    .into_iter()
                    .map(PathBuf::from)
                    .filter(|path| path.is_dir())
                    .collect();
                Self { paths }
            }
            _ => Self::default(),
        }
    }

    /// Atomically writes the bookmarks to `file` (creates parent dirs).
    pub fn save(&self, file: &Path) -> io::Result<()> {
        let schema = BookmarksSchema {
            version: 1,
            paths: self
                .paths
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
        };
        let json = serde_json::to_string_pretty(&schema)
            .map_err(|err| io::Error::other(err.to_string()))?;
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, file)
    }

    /// Adds a folder (validated to exist; duplicates ignored).
    pub fn add(&mut self, path: &Path) {
        if path.is_dir() && !self.paths.iter().any(|existing| existing == path) {
            self.paths.push(path.to_path_buf());
        }
    }

    /// Removes a folder if present.
    pub fn remove(&mut self, path: &Path) {
        self.paths.retain(|existing| existing != path);
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|existing| existing == path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_round_trip_and_validation() {
        let dir = std::env::temp_dir().join(format!(
            "ngrs-bookmarks-test-{}",
            std::process::id()
        ));
        let file = dir.join("bookmarks.json");
        let _ = fs::remove_dir_all(&dir);

        let mut bookmarks = Bookmarks::default();
        bookmarks.add(Path::new("/"));
        bookmarks.add(Path::new("/definitely/not/a/real/dir"));
        bookmarks.add(Path::new("/")); // duplicate ignored
        assert_eq!(bookmarks.paths, vec![PathBuf::from("/")]);
        assert!(bookmarks.contains(Path::new("/")));

        bookmarks.save(&file).unwrap();
        let loaded = Bookmarks::load(&file);
        assert_eq!(loaded.paths, bookmarks.paths);

        // Unknown schema versions are rejected without error.
        fs::write(&file, "{\"version\": 99, \"paths\": [\"/tmp\"]}").unwrap();
        assert!(Bookmarks::load(&file).paths.is_empty());

        // Missing files load empty.
        assert!(Bookmarks::load(&dir.join("missing.json")).paths.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
