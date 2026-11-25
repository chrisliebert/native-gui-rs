//! Versioned ratings/favorites/settings store with atomic writes and
//! missing-file pruning (PG-110, B-238; PRD section 7.5).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::library::PhotoId;
use super::shell::RatingEdit;
use super::state::RatingLookup;

/// Schema version written by this build.
pub const RATINGS_VERSION: u32 = 1;

/// Ratings are `0..=MAX_RATING`; `0` means "unrated" (the entry is removed).
pub const MAX_RATING: u8 = 5;

/// Persisted app settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GallerySettings {
    pub sort: String,
    pub sort_descending: bool,
    pub slide_interval_secs: u32,
    pub loop_slideshow: bool,
}

impl Default for GallerySettings {
    fn default() -> Self {
        Self {
            sort: "name".to_owned(),
            sort_descending: false,
            slide_interval_secs: 5,
            loop_slideshow: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RatingsSchema {
    version: u32,
    #[serde(default)]
    last_folder: Option<String>,
    #[serde(default)]
    ratings: BTreeMap<String, u8>,
    #[serde(default)]
    favorites: BTreeSet<String>,
    #[serde(default)]
    settings: GallerySettings,
}

/// Outcome of loading the store.
#[derive(Debug, Clone, PartialEq)]
pub enum StoreLoad {
    Loaded(RatingsStore),
    /// No file yet: a fresh store may be used.
    Missing,
    /// The file belongs to a newer schema; reject rather than partially
    /// applying it.
    ForeignVersion(u32),
    /// The file could not be parsed; the caller starts fresh and reports it.
    Invalid(String),
}

/// In-memory ratings, favorites, and settings.
#[derive(Debug, Clone, PartialEq)]
pub struct RatingsStore {
    pub version: u32,
    pub last_folder: Option<String>,
    pub ratings: BTreeMap<String, u8>,
    pub favorites: BTreeSet<String>,
    pub settings: GallerySettings,
}

impl Default for RatingsStore {
    fn default() -> Self {
        Self::new()
    }
}

impl RatingsStore {
    pub fn new() -> Self {
        Self {
            version: RATINGS_VERSION,
            last_folder: None,
            ratings: BTreeMap::new(),
            favorites: BTreeSet::new(),
            settings: GallerySettings::default(),
        }
    }

    /// Sets a rating (`0` clears it; values clamp to `MAX_RATING`).
    pub fn set_rating(&mut self, id: &PhotoId, rating: u8) {
        let rating = rating.min(MAX_RATING);
        if rating == 0 {
            self.ratings.remove(id.as_str());
        } else {
            self.ratings.insert(id.0.clone(), rating);
        }
    }

    pub fn set_favorite(&mut self, id: &PhotoId, favorite: bool) {
        if favorite {
            self.favorites.insert(id.0.clone());
        } else {
            self.favorites.remove(id.as_str());
        }
    }

    /// Drops entries whose files no longer exist; returns how many were
    /// removed.
    pub fn prune_missing(&mut self) -> usize {
        let before = self.ratings.len() + self.favorites.len();
        let known: Vec<PathBuf> = self
            .ratings
            .keys()
            .chain(self.favorites.iter())
            .map(PathBuf::from)
            .collect();
        let missing: BTreeSet<String> = known
            .iter()
            .filter(|path| !path.exists())
            .map(|path| path.to_string_lossy().into_owned())
            .collect();

        self.ratings.retain(|path, _| !missing.contains(path));
        self.favorites.retain(|path| !missing.contains(path));
        before - (self.ratings.len() + self.favorites.len())
    }

    /// Serializes to the versioned JSON schema.
    pub fn to_json(&self) -> String {
        let schema = RatingsSchema {
            version: self.version,
            last_folder: self.last_folder.clone(),
            ratings: self.ratings.clone(),
            favorites: self.favorites.clone(),
            settings: self.settings.clone(),
        };
        serde_json::to_string_pretty(&schema).unwrap_or_default()
    }

    /// Parses JSON with the version gate and defaults for missing fields.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let schema: RatingsSchema =
            serde_json::from_str(json).map_err(|error| error.to_string())?;
        if schema.version != RATINGS_VERSION {
            return Err(format!("foreign version {}", schema.version));
        }
        Ok(Self {
            version: schema.version,
            last_folder: schema.last_folder,
            ratings: schema.ratings,
            favorites: schema.favorites,
            settings: schema.settings,
        })
    }

    /// Atomically writes the store (temp file plus rename, parent dirs
    /// created).
    pub fn save_to(&self, file: &Path) -> io::Result<()> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = file.with_extension("json.tmp");
        fs::write(&tmp, self.to_json())?;
        fs::rename(&tmp, file)
    }

    /// Loads the store, distinguishing missing, foreign-version, and invalid
    /// files so the shell can report them honestly.
    pub fn load_from(file: &Path) -> StoreLoad {
        let json = match fs::read_to_string(file) {
            Ok(json) => json,
            Err(_) => return StoreLoad::Missing,
        };
        match serde_json::from_str::<RatingsSchema>(&json) {
            Ok(schema) if schema.version == RATINGS_VERSION => StoreLoad::Loaded(Self {
                version: schema.version,
                last_folder: schema.last_folder,
                ratings: schema.ratings,
                favorites: schema.favorites,
                settings: schema.settings,
            }),
            Ok(schema) => StoreLoad::ForeignVersion(schema.version),
            Err(error) => StoreLoad::Invalid(error.to_string()),
        }
    }
}

impl RatingLookup for RatingsStore {
    fn rating(&self, id: &PhotoId) -> u8 {
        self.ratings.get(id.as_str()).copied().unwrap_or(0)
    }

    fn is_favorite(&self, id: &PhotoId) -> bool {
        self.favorites.contains(id.as_str())
    }
}

impl RatingEdit for RatingsStore {
    fn set_rating(&mut self, id: &PhotoId, rating: u8) {
        RatingsStore::set_rating(self, id, rating);
    }

    fn set_favorite(&mut self, id: &PhotoId, favorite: bool) {
        RatingsStore::set_favorite(self, id, favorite);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let module_tag = module_path!().replace("::", "-");
            let base = std::env::temp_dir();
            let _ = fs::create_dir_all(&base);
            loop {
                let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                let path = base.join(format!(
                    "native-gui-{tag}-{module_tag}-{}-{seq}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn rating_clamps_and_zero_clears() {
        let mut store = RatingsStore::new();
        let id = PhotoId("/p/a.jpg".to_owned());
        store.set_rating(&id, 4);
        assert_eq!(store.rating(&id), 4);
        store.set_rating(&id, 99);
        assert_eq!(store.rating(&id), MAX_RATING);
        store.set_rating(&id, 0);
        assert_eq!(store.rating(&id), 0);
        assert!(store.ratings.is_empty(), "clear removes the entry");
    }

    #[test]
    fn favorites_toggle() {
        let mut store = RatingsStore::new();
        let id = PhotoId("/p/a.jpg".to_owned());
        assert!(!store.is_favorite(&id));
        store.set_favorite(&id, true);
        assert!(store.is_favorite(&id));
        store.set_favorite(&id, false);
        assert!(!store.is_favorite(&id));
    }

    #[test]
    fn json_round_trips_with_settings() {
        let mut store = RatingsStore::new();
        store.set_rating(&PhotoId("/p/a.jpg".to_owned()), 3);
        store.set_favorite(&PhotoId("/p/b.jpg".to_owned()), true);
        store.last_folder = Some("/p".to_owned());
        store.settings.sort = "modified".to_owned();
        store.settings.loop_slideshow = false;

        let json = store.to_json();
        let loaded = RatingsStore::from_json(&json).expect("round trip");
        assert_eq!(loaded, store);
    }

    #[test]
    fn foreign_versions_are_rejected() {
        let json = r#"{"version": 99, "ratings": {"/p/a.jpg": 5}}"#;
        assert_eq!(
            RatingsStore::from_json(json),
            Err("foreign version 99".to_owned())
        );

        let dir = TempDir::new("gallery-foreign");
        let file = dir.path().join("library.json");
        fs::write(&file, json).expect("write");
        assert_eq!(
            RatingsStore::load_from(&file),
            StoreLoad::ForeignVersion(99)
        );
    }

    #[test]
    fn missing_files_and_invalid_json_are_distinguished() {
        let dir = TempDir::new("gallery-missing");
        let file = dir.path().join("library.json");
        assert_eq!(RatingsStore::load_from(&file), StoreLoad::Missing);

        fs::write(&file, "not json").expect("write");
        assert!(matches!(
            RatingsStore::load_from(&file),
            StoreLoad::Invalid(_)
        ));
    }

    #[test]
    fn save_load_round_trip_is_atomic() {
        let dir = TempDir::new("gallery-roundtrip");
        let file = dir.path().join("nested").join("library.json");

        let mut store = RatingsStore::new();
        store.set_rating(&PhotoId("/p/a.jpg".to_owned()), 5);
        store.save_to(&file).expect("save");
        assert!(!file.with_extension("json.tmp").exists(), "temp renamed");
        match RatingsStore::load_from(&file) {
            StoreLoad::Loaded(loaded) => assert_eq!(loaded, store),
            other => panic!("expected a loaded store, got {other:?}"),
        }
    }

    #[test]
    fn partial_json_uses_settings_defaults() {
        let json = r#"{"version": 1}"#;
        let loaded = RatingsStore::from_json(json).expect("defaults");
        assert_eq!(loaded.settings, GallerySettings::default());
        assert!(loaded.ratings.is_empty());
        assert!(loaded.favorites.is_empty());
    }

    #[test]
    fn prune_missing_drops_vanished_files() {
        let root = TempDir::new("gallery-prune");
        let kept = root.path().join("kept.jpg");
        fs::write(&kept, b"x").expect("write");

        let mut store = RatingsStore::new();
        store.set_rating(&PhotoId::from_path(&kept), 4);
        store.set_favorite(&PhotoId::from_path(&root.path().join("gone.jpg")), true);
        assert_eq!(store.prune_missing(), 1);
        assert_eq!(store.rating(&PhotoId::from_path(&kept)), 4);
        assert!(store.favorites.is_empty());
    }

    #[test]
    fn lookup_trait_reads_the_store() {
        let mut store = RatingsStore::new();
        store.set_rating(&PhotoId("/p/a.jpg".to_owned()), 2);
        store.set_favorite(&PhotoId("/p/b.jpg".to_owned()), true);
        assert_eq!(store.rating(&PhotoId("/p/a.jpg".to_owned())), 2);
        assert_eq!(store.rating(&PhotoId("/p/c.jpg".to_owned())), 0);
        assert!(store.is_favorite(&PhotoId("/p/b.jpg".to_owned())));
        assert!(!store.is_favorite(&PhotoId("/p/a.jpg".to_owned())));
    }
}
