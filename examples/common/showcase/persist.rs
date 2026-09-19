//! Versioned showcase preferences (schema v1) with atomic writes.
//!
//! Mirrors the persistence pattern the other app examples use: a flat,
//! dependency-free JSON document, a schema stamp that rejects foreign
//! versions instead of guessing, and a temp-file-plus-rename write under
//! `Ui::app_data_dir()`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// Current on-disk schema version.
pub const SCHEMA_VERSION: u32 = 1;

/// The subset of showcase state that survives a restart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowcasePrefs {
    pub page: String,
    pub theme: String,
    pub density: String,
    pub log_visible: bool,
}

impl Default for ShowcasePrefs {
    fn default() -> Self {
        Self {
            page: "overview".to_owned(),
            theme: "light".to_owned(),
            density: "comfortable".to_owned(),
            log_visible: true,
        }
    }
}

/// Result of a load attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadOutcome {
    /// No file exists yet; defaults apply.
    Missing,
    /// The file was read and parsed.
    Loaded(ShowcasePrefs),
    /// The file targets another schema version and was not applied.
    ForeignVersion { found: u32 },
}

impl ShowcasePrefs {
    /// Serializes the preferences as a single JSON line.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"schema\":{},\"page\":\"{}\",\"theme\":\"{}\",\"density\":\"{}\",\"log_visible\":{}}}\n",
            SCHEMA_VERSION, self.page, self.theme, self.density, self.log_visible
        )
    }

    /// Parses a preferences document; returns the found schema and value.
    pub fn from_json(json: &str) -> Result<(u32, Self), String> {
        let schema = field_value(json, "schema")
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| "missing schema field".to_owned())?;
        let page = field_value(json, "page")
            .ok_or_else(|| "missing page field".to_owned())?;
        let theme = field_value(json, "theme")
            .ok_or_else(|| "missing theme field".to_owned())?;
        let density = field_value(json, "density")
            .ok_or_else(|| "missing density field".to_owned())?;
        let log_visible = field_value(json, "log_visible")
            .map(|value| value == "true")
            .unwrap_or(true);
        Ok((
            schema,
            Self {
                page,
                theme,
                density,
                log_visible,
            },
        ))
    }

    /// Validates, writes atomically (temp file + rename).
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, self.to_json())?;
        fs::rename(&temp, path)?;
        Ok(())
    }

    /// Loads a preferences file if it exists.
    pub fn load_from(path: &Path) -> io::Result<LoadOutcome> {
        let json = match fs::read_to_string(path) {
            Ok(json) => json,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(LoadOutcome::Missing);
            }
            Err(error) => return Err(error),
        };
        let (version, prefs) =
            Self::from_json(&json).map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
        if version != SCHEMA_VERSION {
            return Ok(LoadOutcome::ForeignVersion { found: version });
        }
        Ok(LoadOutcome::Loaded(prefs))
    }
}

/// Minimal field extractor for the flat preferences document; handles
/// quoted strings and bare tokens (`true`, numbers).
fn field_value(json: &str, field: &str) -> Option<String> {
    let key = format!("\"{field}\"");
    let start = json.find(&key)? + key.len();
    let after_colon = json[start..].trim_start();
    let after_colon = after_colon.strip_prefix(':')?.trim_start();

    if let Some(inner) = after_colon.strip_prefix('"') {
        let end = inner.find('"')?;
        return Some(inner[..end].to_owned());
    }

    let end = after_colon
        .find(|ch: char| ch == ',' || ch == '}' || ch.is_whitespace())
        .unwrap_or(after_colon.len());
    Some(after_colon[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let unique = format!(
            "showcase-prefs-{}-{}-{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        );
        std::env::temp_dir().join(unique).join("showcase.json")
    }

    #[test]
    fn json_round_trip_carries_every_field() {
        let prefs = ShowcasePrefs {
            page: "dialogs".to_owned(),
            theme: "dark".to_owned(),
            density: "compact".to_owned(),
            log_visible: false,
        };
        let (version, parsed) = ShowcasePrefs::from_json(&prefs.to_json()).expect("parse");
        assert_eq!(version, SCHEMA_VERSION);
        assert_eq!(parsed, prefs);
    }

    #[test]
    fn foreign_versions_are_rejected_not_applied() {
        let json = "{\"schema\":99,\"page\":\"controls\",\"theme\":\"light\",\"density\":\"comfortable\",\"log_visible\":true}";
        let path = temp_path("foreign");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&path, json).expect("write");
        let outcome = ShowcasePrefs::load_from(&path).expect("load");
        assert_eq!(outcome, LoadOutcome::ForeignVersion { found: 99 });
        let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
    }

    #[test]
    fn save_and_load_round_trip_under_a_temp_directory() {
        let path = temp_path("round-trip");
        assert_eq!(
            ShowcasePrefs::load_from(&path).expect("missing load"),
            LoadOutcome::Missing
        );
        let prefs = ShowcasePrefs {
            page: "controls".to_owned(),
            theme: "dark".to_owned(),
            density: "compact".to_owned(),
            log_visible: true,
        };
        prefs.save_to(&path).expect("save");
        assert_eq!(
            ShowcasePrefs::load_from(&path).expect("load"),
            LoadOutcome::Loaded(prefs)
        );
        let _ = std::fs::remove_dir_all(path.parent().expect("parent"));
    }
}
