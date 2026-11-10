//! Builder string catalogs, locale switching, and the persisted locale
//! choice (PLAN-010 / B-301).
//!
//! The builder routes every user-facing string through the shared i18n model
//! (`native_gui::i18n`, B-184) instead of hardcoding it. The catalog keys
//! live here so the GUI and both shipped catalogs cannot drift; the module
//! tests assert that every key resolves in every shipped locale with no
//! missing-key entries, and that dynamic values are direction-isolated for
//! RTL locales.
//!
//! RTL scope note: the builder shell lays out with flow containers and
//! absolute geometry, so it has no left/right assumptions to flip. What RTL
//! care exists is textual: [`render`] wraps dynamic values (paths, titles,
//! user text) in the B-184 directional isolate so they keep their reading
//! order inside a localized sentence. A mirrored shell layout belongs to the
//! platform layer and is out of scope here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use native_gui::i18n::{
    is_rtl_locale, isolate_text, Locale, Localizer, MessageCatalog, PluralCategory,
};

/// The locale the builder falls back to.
pub const DEFAULT_LOCALE: &str = "en";
/// Locales the builder ships catalogs for, in switcher order. The display
/// names are endonyms (a language menu names languages in their own
/// language).
pub const SHIPPED_LOCALES: [(&str, &str); 2] = [("en", "English"), ("de", "Deutsch")];

/// Every user-facing key the builder owns. The GUI refers to these
/// constants, so a renamed or deleted key fails to compile.
pub mod keys {
    // Window, menus, toolbar.
    pub const WINDOW_TITLE: &str = "builder.window.title";
    pub const MENU_FILE: &str = "builder.menu.file";
    pub const MENU_NEW_TAB: &str = "builder.menu.newTab";
    pub const MENU_OPEN: &str = "builder.menu.open";
    pub const MENU_SAVE: &str = "builder.menu.save";
    pub const MENU_CLOSE_TAB: &str = "builder.menu.closeTab";
    pub const MENU_TEMPLATES: &str = "builder.menu.templates";
    pub const MENU_EXIT: &str = "builder.menu.exit";
    pub const MENU_EDIT: &str = "builder.menu.edit";
    pub const MENU_UNDO: &str = "builder.menu.undo";
    pub const MENU_REDO: &str = "builder.menu.redo";
    pub const MENU_VIEW: &str = "builder.menu.view";
    pub const MENU_PREVIEW: &str = "builder.menu.preview";
    pub const MENU_TUTORIAL: &str = "builder.menu.tutorial";
    pub const MENU_LANGUAGE: &str = "builder.menu.language";
    pub const BTN_UNDO: &str = "builder.button.undo";
    pub const BTN_REDO: &str = "builder.button.redo";
    pub const BTN_OPEN: &str = "builder.button.open";
    pub const BTN_NEW_TAB: &str = "builder.button.newTab";
    pub const BTN_CLOSE_TAB: &str = "builder.button.closeTab";
    pub const BTN_APPLY_TEXT: &str = "builder.button.applyText";
    pub const BTN_TOGGLE_CHECKED: &str = "builder.button.toggleChecked";

    // Panels and status.
    pub const PANEL_INSPECTOR_EMPTY: &str = "builder.panel.inspectorEmpty";
    pub const PANEL_RECENTS_EMPTY: &str = "builder.panel.recentsEmpty";
    pub const STATUS_READY: &str = "builder.status.ready";
    pub const STATUS_UNDO: &str = "builder.status.undo";
    pub const STATUS_REDO: &str = "builder.status.redo";
    pub const STATUS_ARMED: &str = "builder.status.armed";
    pub const STATUS_SELECT_NODE_FIRST: &str = "builder.status.selectNodeFirst";
    pub const STATUS_TEXT_APPLIED: &str = "builder.status.textApplied";
    pub const STATUS_CHECKED_TOGGLED: &str = "builder.status.checkedToggled";
    pub const STATUS_NO_CHECKED: &str = "builder.status.noChecked";
    pub const STATUS_OPENED_TAB: &str = "builder.status.openedTab";
    pub const STATUS_OPENED: &str = "builder.status.opened";
    pub const STATUS_OPEN_FAILED: &str = "builder.status.openFailed";
    pub const STATUS_SAVED: &str = "builder.status.saved";
    pub const STATUS_SAVE_FAILED: &str = "builder.status.saveFailed";
    pub const STATUS_NEW_TAB: &str = "builder.status.newTab";
    pub const STATUS_CONFIRM_FAILED: &str = "builder.status.confirmFailed";
    pub const STATUS_KEPT: &str = "builder.status.kept";
    pub const STATUS_AUTOSAVE_DISCARDED: &str = "builder.status.autosaveDiscarded";
    pub const STATUS_AUTOSAVE_FAILED: &str = "builder.status.autosaveFailed";
    pub const STATUS_PREVIEW_OPENED: &str = "builder.status.previewOpened";
    pub const STATUS_PREVIEW_FAILED: &str = "builder.status.previewFailed";
    pub const STATUS_PREVIEW_UPTODATE: &str = "builder.status.previewUpToDate";
    pub const STATUS_TAB_ACTIVE: &str = "builder.status.tabActive";
    pub const STATUS_CLOSED: &str = "builder.status.closed";
    pub const STATUS_NO_RECENT: &str = "builder.status.noRecent";
    pub const STATUS_TEMPLATE_LOADED: &str = "builder.status.templateLoaded";
    pub const STATUS_UNKNOWN_TEMPLATE: &str = "builder.status.unknownTemplate";
    pub const STATUS_IGNORED_JOURNAL: &str = "builder.status.ignoredJournal";
    pub const STATUS_LANGUAGE: &str = "builder.status.language";
    pub const STATUS_LOCALE_IN_USE: &str = "builder.status.localeInUse";

    // Plurals used by status lines.
    pub const STATUS_SUMMARY_NODES: &str = "builder.summary.nodes";
    pub const STATUS_SUMMARY_UNDOABLE: &str = "builder.summary.undoable";
    pub const STATUS_SUMMARY_TABS: &str = "builder.summary.tabs";
    pub const STATUS_PREVIEW_REFRESHED: &str = "builder.summary.previewRefreshed";
    pub const RECOVERY_EDITS: &str = "builder.summary.recoveryEdits";

    // Dialogs and the recovery prompt.
    pub const DIALOG_CLOSE_TITLE: &str = "builder.dialog.closeTitle";
    pub const DIALOG_CLOSE_BODY: &str = "builder.dialog.closeBody";
    pub const DIALOG_EXIT_TITLE: &str = "builder.dialog.exitTitle";
    pub const DIALOG_EXIT_BODY: &str = "builder.dialog.exitBody";
    pub const RECOVERY_TITLE: &str = "builder.recovery.title";
    pub const RECOVERY_SUMMARY: &str = "builder.recovery.summary";
    pub const RECOVERY_BACKUP: &str = "builder.recovery.backup";
    pub const RECOVERY_NEVER_SAVED: &str = "builder.recovery.neverSaved";
    pub const RECOVERY_RECOVER: &str = "builder.recovery.recover";
    pub const RECOVERY_DISCARD: &str = "builder.recovery.discard";
    pub const RECOVERY_LATER: &str = "builder.recovery.later";

    // Inspector and shell notices.
    pub const INSPECTOR_NODE: &str = "builder.inspector.node";
    pub const INSPECTOR_KIND: &str = "builder.inspector.kind";
    pub const INSPECTOR_PARENT: &str = "builder.inspector.parent";
    pub const INSPECTOR_GEOMETRY: &str = "builder.inspector.geometry";
    pub const INSPECTOR_FLOW: &str = "builder.inspector.flow";
    pub const INSPECTOR_ROOT: &str = "builder.inspector.root";
    pub const NOTICE_PLACED: &str = "builder.notice.placed";
    pub const NOTICE_SELECTED: &str = "builder.notice.selected";
    pub const NOTICE_SELECTION_CLEARED: &str = "builder.notice.selectionCleared";
    pub const NOTICE_MOVED: &str = "builder.notice.moved";
    pub const NOTICE_RESIZED: &str = "builder.notice.resized";
    pub const NOTICE_EDITED: &str = "builder.notice.edited";
    pub const NOTICE_LOADED: &str = "builder.notice.loaded";
    pub const NOTICE_RECOVERED: &str = "builder.notice.recovered";
    pub const NOTICE_RESET: &str = "builder.notice.reset";
}

/// Builds a localizer with the default locale and every shipped catalog.
pub fn localizer() -> Localizer {
    let mut localizer = Localizer::new(Locale::parse(DEFAULT_LOCALE));
    for (tag, _) in SHIPPED_LOCALES {
        localizer.add_catalog(Locale::parse(tag), catalog(tag));
    }
    localizer
}

/// The catalog for one shipped locale tag (an unknown tag yields an empty
/// catalog, so callers can keep the fallback chain as the single behavior).
pub fn catalog(tag: &str) -> MessageCatalog {
    match tag {
        "de" => german(),
        _ => english(),
    }
}

/// Renders `key` with named values substituted: `{name}` placeholders in the
/// catalog text are replaced by the values. Dynamic values are wrapped in
/// the B-184 directional isolate when the text is genuinely mixed-direction:
/// the UI locale is right-to-left, or the value itself contains right-to-left
/// script. A left-to-right value inside a left-to-right sentence cannot be
/// reordered, so it is inserted as-is. Wrapping it anyway put U+2066/U+2069
/// into every status and inspector string, and Win32 controls draw those
/// invisible format characters as boxed "LRI"/"PDI" glyphs (B-1394).
pub fn render(localizer: &mut Localizer, key: &str, values: &[(&str, &str)]) -> String {
    let mut text = localizer.tr(key);
    for (name, value) in values {
        let placeholder = format!("{{{name}}}");
        if needs_direction_isolate(localizer.locale(), value) {
            let isolated = isolate_text(localizer.locale(), value);
            text = text.replace(&placeholder, &isolated);
        } else {
            text = text.replace(&placeholder, value);
        }
    }
    text
}

/// Whether a substituted value needs a directional isolate inside a sentence
/// in `locale`: always for RTL locales, otherwise only when the value carries
/// right-to-left script that could reorder the surrounding LTR sentence.
pub fn needs_direction_isolate(locale: &Locale, value: &str) -> bool {
    is_rtl_locale(locale) || value.chars().any(is_strong_rtl_char)
}

/// Strong right-to-left characters (Hebrew, Arabic, Syriac, Thaana, NKo,
/// Samaritan, Mandaic, their presentation forms, and the RTL SMP blocks), plus
/// explicit RTL marks and embeddings.
fn is_strong_rtl_char(c: char) -> bool {
    matches!(
        c as u32,
        0x0590..=0x08FF
            | 0xFB1D..=0xFDFF
            | 0xFE70..=0xFEFF
            | 0x10800..=0x10FFF
            | 0x1E800..=0x1EFFF
            | 0x200F
            | 0x202B
            | 0x202E
            | 0x2067
    )
}

/// Locale-aware number formatting with the active locale's separators.
pub fn number(localizer: &Localizer, value: f64, decimals: usize) -> String {
    localizer.format_number(value, decimals)
}

fn english() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    for (key, text) in ENGLISH {
        catalog.insert(key, text);
    }
    catalog.insert_plural(
        keys::STATUS_SUMMARY_NODES,
        &[
            (PluralCategory::One, "{n} node"),
            (PluralCategory::Other, "{n} nodes"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_SUMMARY_UNDOABLE,
        &[
            (PluralCategory::One, "{n} undoable"),
            (PluralCategory::Other, "{n} undoable"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_SUMMARY_TABS,
        &[
            (PluralCategory::One, "{n} tab"),
            (PluralCategory::Other, "{n} tabs"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_PREVIEW_REFRESHED,
        &[
            (PluralCategory::One, "Preview auto-refreshed ({n} op)"),
            (PluralCategory::Other, "Preview auto-refreshed ({n} ops)"),
        ],
    );
    catalog.insert_plural(
        keys::RECOVERY_EDITS,
        &[
            (PluralCategory::One, "{n} committed edit"),
            (PluralCategory::Other, "{n} committed edits"),
        ],
    );
    catalog
}

fn german() -> MessageCatalog {
    let mut catalog = MessageCatalog::new();
    for (key, text) in GERMAN {
        catalog.insert(key, text);
    }
    catalog.insert_plural(
        keys::STATUS_SUMMARY_NODES,
        &[
            (PluralCategory::One, "{n} Knoten"),
            (PluralCategory::Other, "{n} Knoten"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_SUMMARY_UNDOABLE,
        &[
            (PluralCategory::One, "{n} rückgängig machbar"),
            (PluralCategory::Other, "{n} rückgängig machbar"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_SUMMARY_TABS,
        &[
            (PluralCategory::One, "{n} Tab"),
            (PluralCategory::Other, "{n} Tabs"),
        ],
    );
    catalog.insert_plural(
        keys::STATUS_PREVIEW_REFRESHED,
        &[
            (
                PluralCategory::One,
                "Vorschau automatisch aktualisiert ({n} Operation)",
            ),
            (
                PluralCategory::Other,
                "Vorschau automatisch aktualisiert ({n} Operationen)",
            ),
        ],
    );
    catalog.insert_plural(
        keys::RECOVERY_EDITS,
        &[
            (PluralCategory::One, "{n} übernommene Änderung"),
            (PluralCategory::Other, "{n} übernommene Änderungen"),
        ],
    );
    catalog
}

/// English (default) catalog text.
const ENGLISH: [(&str, &str); 79] = [
    (keys::WINDOW_TITLE, "WYSIWYG Designer"),
    (keys::MENU_FILE, "File"),
    (keys::MENU_NEW_TAB, "New Tab"),
    (keys::MENU_OPEN, "Open…"),
    (keys::MENU_SAVE, "Save"),
    (keys::MENU_CLOSE_TAB, "Close Tab"),
    (keys::MENU_TEMPLATES, "New from Template"),
    (keys::MENU_EXIT, "Exit"),
    (keys::MENU_EDIT, "Edit"),
    (keys::MENU_UNDO, "Undo"),
    (keys::MENU_REDO, "Redo"),
    (keys::MENU_VIEW, "View"),
    (keys::MENU_PREVIEW, "Run Preview"),
    (keys::MENU_TUTORIAL, "Tutorial: next tip"),
    (keys::MENU_LANGUAGE, "Language"),
    (keys::BTN_UNDO, "Undo"),
    (keys::BTN_REDO, "Redo"),
    (keys::BTN_OPEN, "Open…"),
    (keys::BTN_NEW_TAB, "New Tab"),
    (keys::BTN_CLOSE_TAB, "Close Tab"),
    (keys::BTN_APPLY_TEXT, "Apply Text"),
    (keys::BTN_TOGGLE_CHECKED, "Toggle Checked"),
    (keys::PANEL_INSPECTOR_EMPTY, "Select a node in the widget tree"),
    (keys::PANEL_RECENTS_EMPTY, "(no recent designs)"),
    (keys::STATUS_READY, "Ready"),
    (keys::STATUS_UNDO, "Undo"),
    (keys::STATUS_REDO, "Redo"),
    (keys::STATUS_ARMED, "Armed {kind}; click canvas to place"),
    (keys::STATUS_SELECT_NODE_FIRST, "Select a node first"),
    (keys::STATUS_TEXT_APPLIED, "Text applied to #{id}"),
    (keys::STATUS_CHECKED_TOGGLED, "Checked toggled on #{id}"),
    (keys::STATUS_NO_CHECKED, "#{id} has no checked state"),
    (keys::STATUS_OPENED_TAB, "Opened {path} as tab {index}"),
    (keys::STATUS_OPENED, "Opened {path}"),
    (keys::STATUS_OPEN_FAILED, "Open failed: {error}"),
    (keys::STATUS_SAVED, "Saved {path}"),
    (keys::STATUS_SAVE_FAILED, "Save failed: {error}"),
    (keys::STATUS_NEW_TAB, "New tab"),
    (keys::STATUS_CONFIRM_FAILED, "Confirm failed: {error}"),
    (keys::STATUS_KEPT, "Kept the current design"),
    (keys::STATUS_AUTOSAVE_DISCARDED, "Autosave discarded"),
    (keys::STATUS_AUTOSAVE_FAILED, "Autosave failed: {error}"),
    (keys::STATUS_PREVIEW_OPENED, "Preview window opened"),
    (keys::STATUS_PREVIEW_FAILED, "Preview failed: {error}"),
    (keys::STATUS_PREVIEW_UPTODATE, "Preview is up to date"),
    (keys::STATUS_TAB_ACTIVE, "Tab {index} active"),
    (keys::STATUS_CLOSED, "Closed {title}"),
    (keys::STATUS_NO_RECENT, "No recent design there"),
    (
        keys::STATUS_TEMPLATE_LOADED,
        "Template loaded: {name} — {description}",
    ),
    (keys::STATUS_UNKNOWN_TEMPLATE, "Unknown template"),
    (
        keys::STATUS_IGNORED_JOURNAL,
        "Ignored autosave journal v{version} (written by a newer build)",
    ),
    (keys::STATUS_LANGUAGE, "Language: {language}"),
    (keys::STATUS_LOCALE_IN_USE, "Already in that language"),
    (keys::DIALOG_CLOSE_TITLE, "Close tab with unsaved changes?"),
    (
        keys::DIALOG_CLOSE_BODY,
        "Closing this tab discards its unsaved changes; the autosave journal keeps the most recently active document recoverable.",
    ),
    (keys::DIALOG_EXIT_TITLE, "Exit with unsaved changes?"),
    (
        keys::DIALOG_EXIT_BODY,
        "One or more open designs have unsaved changes; exiting discards them. The autosave journal keeps the most recently active document recoverable on the next launch.",
    ),
    (keys::RECOVERY_TITLE, "Recover autosaved design?"),
    (
        keys::RECOVERY_SUMMARY,
        "An autosave journal from a previous session holds {edits}. Design: {origin}",
    ),
    (
        keys::RECOVERY_BACKUP,
        "(recovered from the last-good backup: the newest journal was unreadable)",
    ),
    (keys::RECOVERY_NEVER_SAVED, "(never saved)"),
    (keys::RECOVERY_RECOVER, "Recover autosave"),
    (keys::RECOVERY_DISCARD, "Discard autosave"),
    (keys::RECOVERY_LATER, "Later"),
    (keys::INSPECTOR_NODE, "Node #{id}"),
    (keys::INSPECTOR_KIND, "Kind: {kind}"),
    (keys::INSPECTOR_PARENT, "Parent: {parent}"),
    (
        keys::INSPECTOR_GEOMETRY,
        "x={x} y={y} w={width} h={height}",
    ),
    (keys::INSPECTOR_FLOW, "flow layout"),
    (keys::INSPECTOR_ROOT, "— (root)"),
    (keys::NOTICE_PLACED, "Placed #{id}"),
    (keys::NOTICE_SELECTED, "Selected #{id}"),
    (keys::NOTICE_SELECTION_CLEARED, "Selection cleared"),
    (keys::NOTICE_MOVED, "Moved #{id}"),
    (keys::NOTICE_RESIZED, "Resized #{id}"),
    (keys::NOTICE_EDITED, "Edited #{id}"),
    (keys::NOTICE_LOADED, "Opened design"),
    (keys::NOTICE_RECOVERED, "Recovered autosave"),
    (keys::NOTICE_RESET, "New design"),
];

/// German catalog text (same key order as the English list; the tests
/// enforce it so a new key cannot ship untranslated).
const GERMAN: [(&str, &str); 79] = [
    (keys::WINDOW_TITLE, "WYSIWYG-Designer"),
    (keys::MENU_FILE, "Datei"),
    (keys::MENU_NEW_TAB, "Neuer Tab"),
    (keys::MENU_OPEN, "Öffnen…"),
    (keys::MENU_SAVE, "Speichern"),
    (keys::MENU_CLOSE_TAB, "Tab schließen"),
    (keys::MENU_TEMPLATES, "Neu aus Vorlage"),
    (keys::MENU_EXIT, "Beenden"),
    (keys::MENU_EDIT, "Bearbeiten"),
    (keys::MENU_UNDO, "Rückgängig"),
    (keys::MENU_REDO, "Wiederholen"),
    (keys::MENU_VIEW, "Ansicht"),
    (keys::MENU_PREVIEW, "Vorschau starten"),
    (keys::MENU_TUTORIAL, "Tutorial: nächster Tipp"),
    (keys::MENU_LANGUAGE, "Sprache"),
    (keys::BTN_UNDO, "Rückgängig"),
    (keys::BTN_REDO, "Wiederholen"),
    (keys::BTN_OPEN, "Öffnen…"),
    (keys::BTN_NEW_TAB, "Neuer Tab"),
    (keys::BTN_CLOSE_TAB, "Tab schließen"),
    (keys::BTN_APPLY_TEXT, "Text anwenden"),
    (keys::BTN_TOGGLE_CHECKED, "Markierung umschalten"),
    (keys::PANEL_INSPECTOR_EMPTY, "Knoten im Widgetbaum auswählen"),
    (keys::PANEL_RECENTS_EMPTY, "(keine zuletzt verwendeten Entwürfe)"),
    (keys::STATUS_READY, "Bereit"),
    (keys::STATUS_UNDO, "Rückgängig"),
    (keys::STATUS_REDO, "Wiederholen"),
    (
        keys::STATUS_ARMED,
        "{kind} ausgewählt; zum Platzieren auf die Zeichenfläche klicken",
    ),
    (keys::STATUS_SELECT_NODE_FIRST, "Zuerst einen Knoten auswählen"),
    (keys::STATUS_TEXT_APPLIED, "Text auf #{id} angewendet"),
    (keys::STATUS_CHECKED_TOGGLED, "Markierung auf #{id} umgeschaltet"),
    (keys::STATUS_NO_CHECKED, "#{id} hat keine Markierung"),
    (keys::STATUS_OPENED_TAB, "{path} als Tab {index} geöffnet"),
    (keys::STATUS_OPENED, "{path} geöffnet"),
    (keys::STATUS_OPEN_FAILED, "Öffnen fehlgeschlagen: {error}"),
    (keys::STATUS_SAVED, "{path} gespeichert"),
    (keys::STATUS_SAVE_FAILED, "Speichern fehlgeschlagen: {error}"),
    (keys::STATUS_NEW_TAB, "Neuer Tab"),
    (keys::STATUS_CONFIRM_FAILED, "Bestätigung fehlgeschlagen: {error}"),
    (keys::STATUS_KEPT, "Aktueller Entwurf beibehalten"),
    (keys::STATUS_AUTOSAVE_DISCARDED, "Automatische Sicherung verworfen"),
    (
        keys::STATUS_AUTOSAVE_FAILED,
        "Automatische Sicherung fehlgeschlagen: {error}",
    ),
    (keys::STATUS_PREVIEW_OPENED, "Vorschaufenster geöffnet"),
    (keys::STATUS_PREVIEW_FAILED, "Vorschau fehlgeschlagen: {error}"),
    (keys::STATUS_PREVIEW_UPTODATE, "Vorschau ist aktuell"),
    (keys::STATUS_TAB_ACTIVE, "Tab {index} aktiv"),
    (keys::STATUS_CLOSED, "{title} geschlossen"),
    (keys::STATUS_NO_RECENT, "Kein zuletzt verwendeter Entwurf dort"),
    (
        keys::STATUS_TEMPLATE_LOADED,
        "Vorlage geladen: {name} — {description}",
    ),
    (keys::STATUS_UNKNOWN_TEMPLATE, "Unbekannte Vorlage"),
    (
        keys::STATUS_IGNORED_JOURNAL,
        "Automatische Sicherung v{version} ignoriert (von einer neueren Version geschrieben)",
    ),
    (keys::STATUS_LANGUAGE, "Sprache: {language}"),
    (keys::STATUS_LOCALE_IN_USE, "Bereits in dieser Sprache"),
    (
        keys::DIALOG_CLOSE_TITLE,
        "Tab mit ungespeicherten Änderungen schließen?",
    ),
    (
        keys::DIALOG_CLOSE_BODY,
        "Beim Schließen gehen die ungespeicherten Änderungen dieses Tabs verloren; die automatische Sicherung hält das zuletzt aktive Dokument wiederherstellbar.",
    ),
    (
        keys::DIALOG_EXIT_TITLE,
        "Mit ungespeicherten Änderungen beenden?",
    ),
    (
        keys::DIALOG_EXIT_BODY,
        "Ein oder mehrere offene Entwürfe haben ungespeicherte Änderungen; beim Beenden gehen sie verloren. Die automatische Sicherung hält das zuletzt aktive Dokument beim nächsten Start wiederherstellbar.",
    ),
    (
        keys::RECOVERY_TITLE,
        "Automatisch gesicherten Entwurf wiederherstellen?",
    ),
    (
        keys::RECOVERY_SUMMARY,
        "Eine automatische Sicherung aus einer früheren Sitzung enthält {edits}. Entwurf: {origin}",
    ),
    (
        keys::RECOVERY_BACKUP,
        "(aus der letzten intakten Sicherung wiederhergestellt: die neueste war unlesbar)",
    ),
    (keys::RECOVERY_NEVER_SAVED, "(nie gespeichert)"),
    (keys::RECOVERY_RECOVER, "Sicherung wiederherstellen"),
    (keys::RECOVERY_DISCARD, "Sicherung verwerfen"),
    (keys::RECOVERY_LATER, "Später"),
    (keys::INSPECTOR_NODE, "Knoten #{id}"),
    (keys::INSPECTOR_KIND, "Art: {kind}"),
    (keys::INSPECTOR_PARENT, "Übergeordnet: {parent}"),
    (
        keys::INSPECTOR_GEOMETRY,
        "x={x} y={y} w={width} h={height}",
    ),
    (keys::INSPECTOR_FLOW, "Fließlayout"),
    (keys::INSPECTOR_ROOT, "— (Wurzel)"),
    (keys::NOTICE_PLACED, "#{id} platziert"),
    (keys::NOTICE_SELECTED, "#{id} ausgewählt"),
    (keys::NOTICE_SELECTION_CLEARED, "Auswahl aufgehoben"),
    (keys::NOTICE_MOVED, "#{id} verschoben"),
    (keys::NOTICE_RESIZED, "#{id} skaliert"),
    (keys::NOTICE_EDITED, "#{id} bearbeitet"),
    (keys::NOTICE_LOADED, "Entwurf geöffnet"),
    (keys::NOTICE_RECOVERED, "Sicherung wiederhergestellt"),
    (keys::NOTICE_RESET, "Neuer Entwurf"),
];

/// The persisted locale choice (PLAN-010).
///
/// Mirrors the recents store: versioned envelope, atomic write (temp file
/// plus rename), corrupt files load as absent, and a store written by a newer
/// build is refused and never overwritten.
#[derive(Debug, Clone)]
pub struct LocaleStore {
    path: PathBuf,
    locale: Option<String>,
}

/// On-disk envelope for the builder settings the editor persists.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonSettings {
    schema: String,
    version: u32,
    #[serde(default)]
    locale: Option<String>,
}

/// Settings-store schema name.
pub const SETTINGS_SCHEMA: &str = "native-gui-builder-settings";
/// Settings-store version.
pub const SETTINGS_VERSION: u32 = 1;
/// File name inside the editor's app-data folder.
pub const SETTINGS_FILE_NAME: &str = "settings.json";

impl LocaleStore {
    /// The settings-store path under an app-data root, mirroring the
    /// `native-gui/wysiwyg-editor/` folder the other stores use.
    pub fn store_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir
            .join("native-gui")
            .join("wysiwyg-editor")
            .join(SETTINGS_FILE_NAME)
    }

    /// Loads the store at `path` (missing or corrupt files load as absent).
    pub fn load(path: PathBuf) -> Self {
        let settings = std::fs::read_to_string(&path)
            .ok()
            .and_then(|source| serde_json::from_str::<JsonSettings>(&source).ok())
            .filter(|json| json.schema == SETTINGS_SCHEMA && json.version <= SETTINGS_VERSION);
        Self {
            path,
            locale: settings.and_then(|json| json.locale),
        }
    }

    /// The persisted locale tag, when one was stored.
    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    /// Persists a locale choice (normalized through [`Locale`]).
    pub fn set_locale(&mut self, tag: &str) -> Result<(), String> {
        let normalized = Locale::parse(tag).tag().to_owned();
        self.locale = Some(normalized);
        self.persist()
    }

    /// Atomic write (temp file plus rename), like the journal.
    fn persist(&self) -> Result<(), String> {
        if let Some(version) = newer_on_disk(&self.path) {
            return Err(format!(
                "settings store was written by a newer build (v{version}); leaving it untouched"
            ));
        }
        let json = serde_json::to_string_pretty(&JsonSettings {
            schema: SETTINGS_SCHEMA.to_owned(),
            version: SETTINGS_VERSION,
            locale: self.locale.clone(),
        })
        .map_err(|err| format!("settings serialize: {err}"))?;
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
        }
        let mut temp = self.path.as_os_str().to_owned();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, json).map_err(|error| format!("{}: {error}", temp.display()))?;
        std::fs::rename(&temp, &self.path)
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }
}

/// The envelope version on disk when it is newer than this build supports.
fn newer_on_disk(path: &Path) -> Option<u32> {
    let source = std::fs::read_to_string(path).ok()?;
    let json: JsonSettings = serde_json::from_str(&source).ok()?;
    (json.version > SETTINGS_VERSION).then_some(json.version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::i18n::is_rtl_locale;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("native-gui-strings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn catalogs_cover_every_key_without_falling_back() {
        for (tag, _) in SHIPPED_LOCALES {
            let mut localizer = localizer();
            localizer.set_locale(Locale::parse(tag));
            for (key, _) in ENGLISH {
                let text = localizer.tr(key);
                assert_ne!(text, key, "{tag}: key {key} fell back to itself");
            }
            // Plural keys too: looking them up with counts must not miss.
            localizer.trn(keys::STATUS_SUMMARY_TABS, 2);
            localizer.trn(keys::STATUS_PREVIEW_REFRESHED, 3);
            localizer.trn(keys::RECOVERY_EDITS, 1);
            assert!(
                localizer.missing_keys().is_empty(),
                "{tag}: missing keys {:?}",
                localizer.missing_keys()
            );
        }
    }

    #[test]
    fn shipped_catalogs_declare_the_same_keys_in_the_same_order() {
        let english_keys: Vec<&str> = ENGLISH.iter().map(|(key, _)| *key).collect();
        let german_keys: Vec<&str> = GERMAN.iter().map(|(key, _)| *key).collect();
        assert_eq!(english_keys, german_keys, "key lists must not drift");
    }

    #[test]
    fn plural_forms_follow_the_active_locale() {
        let mut localizer = localizer();
        localizer.set_locale(Locale::parse("en"));
        assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 1), "1 tab");
        assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 3), "3 tabs");
        localizer.set_locale(Locale::parse("de"));
        assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 1), "1 Tab");
        assert_eq!(localizer.trn(keys::STATUS_SUMMARY_TABS, 3), "3 Tabs");
    }

    #[test]
    fn render_substitutes_named_values_and_isolates_rtl() {
        let mut localizer = localizer();
        let rendered = render(
            &mut localizer,
            keys::STATUS_SAVED,
            &[("path", "/designs/report.native-gui-design.json")],
        );
        // An LTR value in an LTR sentence cannot reorder, so it is inserted
        // without isolate controls (Win32 draws U+2066/U+2069 as boxed
        // "LRI"/"PDI" glyphs, B-1394).
        assert_eq!(rendered, "Saved /designs/report.native-gui-design.json");
        assert!(!rendered.contains('\u{2066}') && !rendered.contains('\u{2069}'));

        // An RTL value inside an LTR sentence still gets the LTR-context
        // isolate so it cannot reorder the surrounding text.
        let rendered = render(
            &mut localizer,
            keys::STATUS_SAVED,
            &[("path", "تقرير.json")],
        );
        assert!(
            rendered.contains('\u{2066}') && rendered.contains('\u{2069}'),
            "RTL value in LTR UI is isolated: {rendered}"
        );

        // An RTL locale resolves the same message through the fallback chain
        // (Arabic has no builder catalog yet) and switches to the RTL
        // isolate so a Latin path inside the sentence cannot reorder it.
        assert!(localizer.set_locale(Locale::parse("ar")));
        assert!(is_rtl_locale(localizer.locale()));
        let rendered = render(
            &mut localizer,
            keys::STATUS_SAVED,
            &[("path", "/designs/report.native-gui-design.json")],
        );
        assert!(
            rendered.contains('\u{2067}') && rendered.contains('\u{2069}'),
            "RTL values use the RTL isolate: {rendered}"
        );
        assert!(rendered.contains("/designs/report.native-gui-design.json"));
    }

    #[test]
    fn numbers_format_per_locale() {
        let mut localizer = localizer();
        assert_eq!(number(&localizer, 1234567.5, 2), "1,234,567.50");
        localizer.set_locale(Locale::parse("de"));
        assert_eq!(number(&localizer, 1234567.5, 2), "1.234.567,50");
    }

    #[test]
    fn locale_store_round_trips_and_refuses_newer_stores() {
        let dir = temp_dir("locale");
        let store_path = dir.join(SETTINGS_FILE_NAME);
        assert!(LocaleStore::load(store_path.clone()).locale().is_none());

        let mut store = LocaleStore::load(store_path.clone());
        store.set_locale("de-AT").expect("persist");
        assert_eq!(store.locale(), Some("de-at"), "tags normalize");
        let reloaded = LocaleStore::load(store_path.clone());
        assert_eq!(reloaded.locale(), Some("de-at"), "the choice persists");

        let newer = r#"{"schema":"native-gui-builder-settings","version":99,"locale":"fr"}"#;
        std::fs::write(&store_path, newer).expect("newer write");
        let mut newer_store = LocaleStore::load(store_path.clone());
        assert!(newer_store.locale().is_none(), "a newer store loads empty");
        assert!(
            newer_store.set_locale("en").is_err(),
            "a newer store is never overwritten"
        );
        assert_eq!(
            std::fs::read_to_string(&store_path).expect("read back"),
            newer
        );
    }

    #[test]
    fn store_path_lives_under_the_editor_app_data_folder() {
        let path = LocaleStore::store_path(Path::new("/home/user/.local/share"));
        assert!(
            path.ends_with("wysiwyg-editor/settings.json")
                || path.ends_with(r"wysiwyg-editor\settings.json")
        );
    }
}
