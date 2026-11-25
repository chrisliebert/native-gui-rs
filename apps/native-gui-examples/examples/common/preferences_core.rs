//! Backend-agnostic settings model for the preferences example pair.
//!
//! Holds a versioned settings document with per-field validation, defaults and
//! reset, dirty tracking against the last saved snapshot, and atomic
//! persistence (temp file + rename) under a caller-provided directory.

// Both entry points compile this module but each uses a different subset of
// the API, so per-target dead-code warnings are expected and not meaningful.
#![allow(dead_code)]

use std::fmt::{Display, Formatter};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

#[path = "user_path.rs"]
#[allow(clippy::duplicate_mod)]
mod user_path;
pub use user_path::abbreviate_user_path;

/// Schema version written to disk; foreign versions are rejected on load.
pub const SCHEMA_VERSION: u32 = 1;
/// Application folder inside `Ui::app_data_dir()`.
pub const APP_DIR: &str = "native-gui";
/// Settings file name inside the application folder.
pub const FILE_NAME: &str = "preferences.json";

/// Bounds enforced by [`ValidationError`].
pub const AUTOSAVE_MIN: u32 = 5;
pub const AUTOSAVE_MAX: u32 = 600;
pub const FONT_SIZE_MIN: u32 = 8;
pub const FONT_SIZE_MAX: u32 = 32;
pub const RECENT_FILES_MAX: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "System",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Theme::ALL
            .into_iter()
            .find(|theme| theme.label().eq_ignore_ascii_case(label.trim()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

impl LogLevel {
    pub const ALL: [LogLevel; 4] = [
        LogLevel::Error,
        LogLevel::Warn,
        LogLevel::Info,
        LogLevel::Debug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LogLevel::Error => "Error",
            LogLevel::Warn => "Warning",
            LogLevel::Info => "Info",
            LogLevel::Debug => "Debug",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        LogLevel::ALL
            .into_iter()
            .find(|level| level.label().eq_ignore_ascii_case(label.trim()))
    }
}

/// The settings document.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub restore_session: bool,
    pub check_updates: bool,
    pub autosave_seconds: u32,
    pub font_size: u32,
    pub word_wrap: bool,
    pub recent_files: u32,
    pub telemetry: bool,
    pub advanced_logging: bool,
    pub log_level: LogLevel,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            restore_session: true,
            check_updates: true,
            autosave_seconds: 30,
            font_size: 14,
            word_wrap: true,
            recent_files: 10,
            telemetry: false,
            advanced_logging: false,
            log_level: LogLevel::Warn,
        }
    }
}

/// A rejected field value, including the accepted range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationError {
    AutosaveSeconds { min: u32, max: u32 },
    FontSize { min: u32, max: u32 },
    RecentFiles { min: u32, max: u32 },
}

impl ValidationError {
    pub fn message(self) -> String {
        match self {
            ValidationError::AutosaveSeconds { min, max } => {
                format!("Autosave interval must be {min}–{max} seconds")
            }
            ValidationError::FontSize { min, max } => {
                format!("Font size must be {min}–{max} pt")
            }
            ValidationError::RecentFiles { min, max } => {
                format!("Recent files must be {min}–{max}")
            }
        }
    }
}

impl Display for ValidationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())
    }
}

/// Result of loading a settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOutcome {
    /// The file existed and replaced the draft settings.
    Loaded,
    /// No file yet; defaults are kept.
    Missing,
    /// The file targets another schema version and was not applied.
    ForeignVersion { found: u32 },
}

/// Draft + saved settings with dirty tracking and persistence.
#[derive(Debug, Clone)]
pub struct Preferences {
    saved: Settings,
    draft: Settings,
    advanced_expanded: bool,
    pub message: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self::new()
    }
}

impl Preferences {
    pub fn new() -> Self {
        Self {
            saved: Settings::default(),
            draft: Settings::default(),
            advanced_expanded: false,
            message: "Defaults loaded".to_owned(),
        }
    }

    pub fn with_settings(saved: Settings) -> Self {
        Self {
            draft: saved.clone(),
            saved,
            advanced_expanded: false,
            message: "Settings loaded".to_owned(),
        }
    }

    /// Default persistence path under a platform data directory.
    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir.join(APP_DIR).join(FILE_NAME)
    }

    pub fn settings(&self) -> &Settings {
        &self.draft
    }

    pub fn saved(&self) -> &Settings {
        &self.saved
    }

    pub fn is_dirty(&self) -> bool {
        self.draft != self.saved
    }

    pub fn advanced_expanded(&self) -> bool {
        self.advanced_expanded
    }

    pub fn toggle_advanced(&mut self) -> bool {
        self.advanced_expanded = !self.advanced_expanded;
        self.advanced_expanded
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.draft.theme = theme;
    }

    pub fn set_restore_session(&mut self, value: bool) {
        self.draft.restore_session = value;
    }

    pub fn set_check_updates(&mut self, value: bool) {
        self.draft.check_updates = value;
    }

    pub fn set_word_wrap(&mut self, value: bool) {
        self.draft.word_wrap = value;
    }

    pub fn set_telemetry(&mut self, value: bool) {
        self.draft.telemetry = value;
    }

    pub fn set_advanced_logging(&mut self, value: bool) {
        self.draft.advanced_logging = value;
    }

    pub fn set_log_level(&mut self, level: LogLevel) {
        self.draft.log_level = level;
    }

    /// Validates a proposed autosave interval; rejected values leave the draft
    /// untouched and surface the reason in `message`.
    pub fn set_autosave_seconds(&mut self, value: u32) -> Result<(), ValidationError> {
        if !(AUTOSAVE_MIN..=AUTOSAVE_MAX).contains(&value) {
            let error = ValidationError::AutosaveSeconds {
                min: AUTOSAVE_MIN,
                max: AUTOSAVE_MAX,
            };
            self.message = error.message();
            return Err(error);
        }
        self.draft.autosave_seconds = value;
        self.message.clear();
        Ok(())
    }

    /// Validates a proposed font size; rejected values leave the draft untouched.
    pub fn set_font_size(&mut self, value: u32) -> Result<(), ValidationError> {
        if !(FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&value) {
            let error = ValidationError::FontSize {
                min: FONT_SIZE_MIN,
                max: FONT_SIZE_MAX,
            };
            self.message = error.message();
            return Err(error);
        }
        self.draft.font_size = value;
        self.message.clear();
        Ok(())
    }

    /// Validates a proposed recent-files count; rejected values leave the draft untouched.
    pub fn set_recent_files(&mut self, value: u32) -> Result<(), ValidationError> {
        if value > RECENT_FILES_MAX {
            let error = ValidationError::RecentFiles {
                min: 0,
                max: RECENT_FILES_MAX,
            };
            self.message = error.message();
            return Err(error);
        }
        self.draft.recent_files = value;
        self.message.clear();
        Ok(())
    }

    /// Validates the whole draft.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !(AUTOSAVE_MIN..=AUTOSAVE_MAX).contains(&self.draft.autosave_seconds) {
            return Err(ValidationError::AutosaveSeconds {
                min: AUTOSAVE_MIN,
                max: AUTOSAVE_MAX,
            });
        }
        if !(FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&self.draft.font_size) {
            return Err(ValidationError::FontSize {
                min: FONT_SIZE_MIN,
                max: FONT_SIZE_MAX,
            });
        }
        if self.draft.recent_files > RECENT_FILES_MAX {
            return Err(ValidationError::RecentFiles {
                min: 0,
                max: RECENT_FILES_MAX,
            });
        }
        Ok(())
    }

    /// Restores the draft to the built-in defaults (the saved snapshot is kept).
    pub fn reset_defaults(&mut self) {
        self.draft = Settings::default();
        self.message = "Defaults restored (not saved yet)".to_owned();
    }

    /// Discards the draft changes in favour of the saved snapshot.
    pub fn revert(&mut self) {
        self.draft = self.saved.clone();
        self.message = "Reverted to saved settings".to_owned();
    }

    /// Serializes the draft to the versioned JSON document.
    pub fn to_json(&self) -> String {
        let s = &self.draft;
        format!(
            concat!(
                "{{\n",
                "  \"version\": {},\n",
                "  \"theme\": \"{}\",\n",
                "  \"restoreSession\": {},\n",
                "  \"checkUpdates\": {},\n",
                "  \"autosaveSeconds\": {},\n",
                "  \"fontSize\": {},\n",
                "  \"wordWrap\": {},\n",
                "  \"recentFiles\": {},\n",
                "  \"telemetry\": {},\n",
                "  \"advancedLogging\": {},\n",
                "  \"logLevel\": \"{}\"\n",
                "}}\n"
            ),
            SCHEMA_VERSION,
            s.theme.label(),
            s.restore_session,
            s.check_updates,
            s.autosave_seconds,
            s.font_size,
            s.word_wrap,
            s.recent_files,
            s.telemetry,
            s.advanced_logging,
            s.log_level.label(),
        )
    }

    /// Parses a versioned JSON document. Unknown versions are reported by
    /// [`Preferences::load_from`] rather than parsed here.
    pub fn from_json(json: &str) -> io::Result<(u32, Settings)> {
        let version = extract_u32(json, "version")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "missing version field"))?;
        if version != SCHEMA_VERSION {
            return Ok((version, Settings::default()));
        }

        let theme = extract_string(json, "theme")
            .and_then(|value| Theme::from_label(&value))
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid theme field"))?;
        let restore_session = extract_bool(json, "restoreSession").ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidData, "invalid restoreSession field")
        })?;
        let check_updates = extract_bool(json, "checkUpdates")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid checkUpdates field"))?;
        let autosave_seconds = extract_u32(json, "autosaveSeconds").ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidData, "invalid autosaveSeconds field")
        })?;
        let font_size = extract_u32(json, "fontSize")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid fontSize field"))?;
        let word_wrap = extract_bool(json, "wordWrap")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid wordWrap field"))?;
        let recent_files = extract_u32(json, "recentFiles")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid recentFiles field"))?;
        let telemetry = extract_bool(json, "telemetry")
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid telemetry field"))?;
        let advanced_logging = extract_bool(json, "advancedLogging").ok_or_else(|| {
            io::Error::new(ErrorKind::InvalidData, "invalid advancedLogging field")
        })?;
        let log_level = extract_string(json, "logLevel")
            .and_then(|value| LogLevel::from_label(&value))
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid logLevel field"))?;

        let settings = Settings {
            theme,
            restore_session,
            check_updates,
            autosave_seconds,
            font_size,
            word_wrap,
            recent_files,
            telemetry,
            advanced_logging,
            log_level,
        };

        Ok((version, settings))
    }

    /// Validates, writes atomically (temp file + rename), and updates the saved
    /// snapshot on success.
    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        self.validate()
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error.message()))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, self.to_json())?;
        fs::rename(&temp, path)?;
        self.saved = self.draft.clone();
        self.message = format!("Saved to {}", abbreviate_user_path(path));
        Ok(())
    }

    /// Loads a settings file if it exists, applying it to both snapshots.
    pub fn load_from(&mut self, path: &Path) -> io::Result<LoadOutcome> {
        let json = match fs::read_to_string(path) {
            Ok(json) => json,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.message = "No saved preferences yet".to_owned();
                return Ok(LoadOutcome::Missing);
            }
            Err(error) => return Err(error),
        };

        let (version, settings) = Self::from_json(&json)?;
        if version != SCHEMA_VERSION {
            self.message = format!(
                "Preferences version {version} is not supported (expected {SCHEMA_VERSION})"
            );
            return Ok(LoadOutcome::ForeignVersion { found: version });
        }

        self.saved = settings.clone();
        self.draft = settings;
        self.message = format!("Loaded from {}", abbreviate_user_path(path));
        Ok(LoadOutcome::Loaded)
    }
}

/// Minimal field extractors for the flat settings document.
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

fn extract_string(json: &str, field: &str) -> Option<String> {
    field_value(json, field)
}

fn extract_u32(json: &str, field: &str) -> Option<u32> {
    field_value(json, field)?.parse().ok()
}

fn extract_bool(json: &str, field: &str) -> Option<bool> {
    match field_value(json, field)?.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let unique = format!(
            "native-gui-prefs-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        );
        std::env::temp_dir().join(unique)
    }

    #[test]
    fn defaults_validate_and_are_not_dirty() {
        let prefs = Preferences::new();
        assert!(prefs.validate().is_ok());
        assert!(!prefs.is_dirty());
        assert_eq!(prefs.settings(), &Settings::default());
    }

    #[test]
    fn setters_update_draft_and_track_dirtiness() {
        let mut prefs = Preferences::new();
        prefs.set_theme(Theme::Dark);
        prefs.set_restore_session(false);
        prefs.set_word_wrap(false);
        prefs.set_telemetry(true);
        prefs.set_log_level(LogLevel::Debug);

        assert!(prefs.is_dirty());
        assert_eq!(prefs.settings().theme, Theme::Dark);
        assert!(!prefs.settings().restore_session);
        assert!(!prefs.settings().word_wrap);
        assert!(prefs.settings().telemetry);
        assert_eq!(prefs.settings().log_level, LogLevel::Debug);
        assert_eq!(prefs.saved().theme, Theme::System);
    }

    #[test]
    fn invalid_values_are_rejected_and_leave_the_draft_untouched() {
        let mut prefs = Preferences::new();
        let before = prefs.settings().clone();

        assert!(prefs.set_autosave_seconds(0).is_err());
        assert!(prefs.set_autosave_seconds(AUTOSAVE_MAX + 1).is_err());
        assert!(prefs.message.contains("Autosave"));
        assert_eq!(prefs.settings(), &before);

        assert!(prefs.set_font_size(FONT_SIZE_MIN - 1).is_err());
        assert!(prefs.set_font_size(FONT_SIZE_MAX + 1).is_err());
        assert!(prefs.message.contains("Font size"));

        assert!(prefs.set_recent_files(RECENT_FILES_MAX + 1).is_err());
        assert!(prefs.message.contains("Recent files"));

        assert_eq!(prefs.settings(), &before);
        assert!(!prefs.is_dirty());
    }

    #[test]
    fn reset_and_revert_restore_different_snapshots() {
        let mut prefs = Preferences::new();
        let defaults = Settings::default();

        prefs.set_theme(Theme::Dark);
        prefs.reset_defaults();
        assert_eq!(prefs.settings(), &defaults);
        assert!(!prefs.is_dirty(), "defaults equal the saved defaults here");
        assert!(prefs.message.contains("Defaults restored"));

        prefs.set_font_size(20).expect("valid font size");
        assert!(prefs.is_dirty());
        prefs.revert();
        assert!(!prefs.is_dirty());
        assert_eq!(prefs.settings(), &defaults);
        assert!(prefs.message.contains("Reverted"));
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = temp_path("roundtrip").join(FILE_NAME);
        let mut prefs = Preferences::new();
        prefs.set_theme(Theme::Dark);
        prefs.set_font_size(18).expect("valid font size");
        prefs.set_log_level(LogLevel::Info);
        assert!(prefs.is_dirty());

        prefs.save_to(&path).expect("save should succeed");
        assert!(!prefs.is_dirty(), "saving updates the saved snapshot");

        let mut reloaded = Preferences::new();
        assert_eq!(
            reloaded.load_from(&path).expect("load should succeed"),
            LoadOutcome::Loaded
        );
        assert_eq!(reloaded.settings(), prefs.settings());
        assert!(!reloaded.is_dirty());
        assert!(reloaded.message.contains("Loaded from"));

        fs::remove_dir_all(path.parent().expect("parent")).expect("cleanup");
    }

    #[test]
    fn missing_file_keeps_defaults() {
        let mut prefs = Preferences::new();
        let outcome = prefs
            .load_from(&temp_path("missing").join(FILE_NAME))
            .expect("missing files are not errors");
        assert_eq!(outcome, LoadOutcome::Missing);
        assert_eq!(prefs.settings(), &Settings::default());
        assert!(prefs.message.contains("No saved preferences"));
    }

    #[test]
    fn foreign_version_is_rejected_without_touching_the_draft() {
        let path = temp_path("foreign").join(FILE_NAME);
        let mut prefs = Preferences::new();
        prefs.set_theme(Theme::Dark);

        fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        fs::write(&path, "{\n  \"version\": 99\n}\n").expect("write foreign version");

        assert_eq!(
            prefs.load_from(&path).expect("foreign versions load"),
            LoadOutcome::ForeignVersion { found: 99 }
        );
        assert_eq!(
            prefs.settings().theme,
            Theme::Dark,
            "draft must be unchanged"
        );
        assert!(prefs.message.contains("not supported"));

        fs::remove_dir_all(path.parent().expect("parent")).expect("cleanup");
    }

    #[test]
    fn malformed_json_is_an_error() {
        let path = temp_path("malformed").join(FILE_NAME);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        fs::write(
            &path,
            "{\n  \"version\": 1,\n  \"theme\": \"Ultraviolet\"\n}\n",
        )
        .expect("write malformed");

        let mut prefs = Preferences::new();
        assert!(prefs.load_from(&path).is_err());

        fs::remove_dir_all(path.parent().expect("parent")).expect("cleanup");
    }

    #[test]
    fn failed_write_keeps_the_draft_dirty() {
        let blocker = temp_path("blocker");
        fs::write(&blocker, "not a directory").expect("write blocker file");
        let path = blocker.join(FILE_NAME);

        let mut prefs = Preferences::new();
        prefs.set_theme(Theme::Light);
        assert!(prefs.is_dirty());

        assert!(prefs.save_to(&path).is_err());
        assert!(prefs.is_dirty(), "saved snapshot must not advance");
        assert_eq!(prefs.saved().theme, Theme::System);

        fs::remove_file(&blocker).expect("cleanup");
    }

    #[test]
    fn advanced_section_toggles() {
        let mut prefs = Preferences::new();
        assert!(!prefs.advanced_expanded());
        assert!(prefs.toggle_advanced());
        assert!(prefs.advanced_expanded());
        assert!(!prefs.toggle_advanced());
    }

    #[test]
    fn default_path_uses_the_app_folder() {
        let path = Preferences::default_path(Path::new("/data"));
        assert!(path.ends_with(Path::new(APP_DIR).join(FILE_NAME)));
    }
}
