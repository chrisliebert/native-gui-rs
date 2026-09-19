//! Backend-agnostic core for the showcase example pair
//! (`gui_showcase` + `mock_showcase`).
//!
//! The showcase is the composed "see it all" application: one shell (menu
//! bar, toolbar, navigation, event log, status bar) plus one page per
//! capability family. This module owns the shared state, the page registry,
//! the environment-driven determinism contract, and the re-exports the two
//! entry points drive.
//!
//! Design: `docs/showcase-app-design.md` (SHOWCASE-001). Waves so far:
//! shell + Overview / Controls / Dialogs pages.

// Both entry points compile this module but each uses a different subset of
// the API, so per-target dead-code and unused-import warnings are expected
// and not meaningful.
#![allow(dead_code, unused_imports)]

#[path = "../background_jobs.rs"]
pub mod background_jobs;
pub mod i18n;
pub mod log;
pub mod pages;
pub mod persist;
pub mod shell;
pub mod sketch;

use native_gui_rs::state::Signal;
use native_gui_rs::{
    AlertLevel, Backend, FontDescriptor, GuiResult, Rgba, ThemeMode, TreeItem, Ui,
};

pub use log::EventLog;
pub use pages::PageIds;
pub use persist::{LoadOutcome, ShowcasePrefs, SCHEMA_VERSION};
pub use shell::{build, handle, switch_page, Shell, ShellFlow};

/// Page registry (three waves: first cut, data/layout/canvas/async,
/// input/look/a11y/declarative/gpu/evidence).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageId {
    Overview,
    Controls,
    Data,
    Layout,
    Canvas,
    Async,
    Input,
    Look,
    A11y,
    Declarative,
    Gpu,
    Evidence,
    Dialogs,
}

impl PageId {
    /// Pages in navigation order.
    pub const ALL: [PageId; 13] = [
        PageId::Overview,
        PageId::Controls,
        PageId::Data,
        PageId::Layout,
        PageId::Canvas,
        PageId::Async,
        PageId::Input,
        PageId::Look,
        PageId::A11y,
        PageId::Declarative,
        PageId::Gpu,
        PageId::Evidence,
        PageId::Dialogs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PageId::Overview => "Overview",
            PageId::Controls => "Controls",
            PageId::Data => "Data",
            PageId::Layout => "Layout",
            PageId::Canvas => "Canvas",
            PageId::Async => "Async",
            PageId::Input => "Input",
            PageId::Look => "Look & Feel",
            PageId::A11y => "A11y & i18n",
            PageId::Declarative => "Declarative",
            PageId::Gpu => "GPU",
            PageId::Evidence => "Evidence",
            PageId::Dialogs => "Dialogs",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            PageId::Overview => "overview",
            PageId::Controls => "controls",
            PageId::Data => "data",
            PageId::Layout => "layout",
            PageId::Canvas => "canvas",
            PageId::Async => "async",
            PageId::Input => "input",
            PageId::Look => "look",
            PageId::A11y => "a11y",
            PageId::Declarative => "declarative",
            PageId::Gpu => "gpu",
            PageId::Evidence => "evidence",
            PageId::Dialogs => "dialogs",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        PageId::ALL
            .iter()
            .copied()
            .find(|page| page.slug() == slug.trim().to_ascii_lowercase())
    }

    pub fn index(self) -> usize {
        PageId::ALL
            .iter()
            .position(|page| *page == self)
            .unwrap_or(0)
    }

    pub fn next(self) -> Self {
        PageId::ALL[(self.index() + 1) % PageId::ALL.len()]
    }

    pub fn prev(self) -> Self {
        PageId::ALL[(self.index() + PageId::ALL.len() - 1) % PageId::ALL.len()]
    }
}

/// Requested colour scheme from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeChoice::Light),
            "dark" => Some(ThemeChoice::Dark),
            _ => None,
        }
    }

    pub fn mode(self) -> ThemeMode {
        match self {
            ThemeChoice::Light => ThemeMode::Light,
            ThemeChoice::Dark => ThemeMode::Dark,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }
}

/// Determinism contract for capture lanes and smoke runs.
///
/// | Variable | Effect |
/// |---|---|
/// | `NGRS_SHOWCASE_PAGE` | open directly on a page slug |
/// | `NGRS_SHOWCASE_THEME` | pin `light` / `dark` where the lane supports it |
/// | `NGRS_SHOWCASE_SELF_DEMO` | seed a page with deterministic values |
/// | `NGRS_SHOWCASE_AUTOCLOSE_MS` | close after the delay |
/// | `NGRS_SHOWCASE_TOUR_MS` | reserved for the auto-advance tour (B-505) |
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShowcaseConfig {
    pub page: Option<PageId>,
    pub theme: Option<ThemeChoice>,
    pub autoclose_ms: Option<u64>,
    pub tour_ms: Option<u64>,
    pub self_demo: Option<String>,
}

impl ShowcaseConfig {
    pub fn from_env() -> Self {
        Self::from_sources(
            std::env::var("NGRS_SHOWCASE_PAGE").ok().as_deref(),
            std::env::var("NGRS_SHOWCASE_THEME").ok().as_deref(),
            std::env::var("NGRS_SHOWCASE_AUTOCLOSE_MS").ok().as_deref(),
            std::env::var("NGRS_SHOWCASE_SELF_DEMO").ok().as_deref(),
            std::env::var("NGRS_SHOWCASE_TOUR_MS").ok().as_deref(),
        )
    }

    /// Pure parser behind [`Self::from_env`]; unknown page/theme values are
    /// ignored (never an error), malformed durations fall back to `None`.
    pub fn from_sources(
        page: Option<&str>,
        theme: Option<&str>,
        autoclose: Option<&str>,
        self_demo: Option<&str>,
        tour: Option<&str>,
    ) -> Self {
        Self {
            page: page.and_then(PageId::from_slug),
            theme: theme.and_then(ThemeChoice::parse),
            autoclose_ms: autoclose.and_then(parse_ms),
            tour_ms: tour.and_then(parse_ms),
            self_demo: self_demo.map(|value| value.trim().to_owned()),
        }
    }
}

/// Parses a millisecond value; zero is treated as "disabled".
pub fn parse_ms(value: &str) -> Option<u64> {
    match value.trim().parse::<u64>() {
        Ok(0) | Err(_) => None,
        Ok(ms) => Some(ms),
    }
}

/// Demo rows behind the Data page (name, owner, status).
pub const DATA_ROWS: [(&str, &str, &str); 6] = [
    ("Design doc", "chris", "doc"),
    ("Release notes", "chris", "draft"),
    ("Widget matrix", "ana", "review"),
    ("Capture lanes", "sam", "blocked"),
    ("Book figures", "ana", "doc"),
    ("Backlog claims", "sam", "open"),
];

/// UI-side bookkeeping for the Async page (the worker itself only touches the
/// `UiProxy`; see [`background_jobs`]).
pub struct JobsState {
    /// The running job, when one is active.
    pub running: Option<background_jobs::RunningJob>,
    /// Human-readable job log shown on the page.
    pub log: Vec<String>,
    /// Whether a job is active (drives the Start/Cancel enablement).
    pub active: bool,
}

impl Default for JobsState {
    fn default() -> Self {
        Self {
            running: None,
            log: vec!["Press Start job to run a cancellable worker.".to_owned()],
            active: false,
        }
    }
}

/// Shared application state driven by the shell.
pub struct ShowcaseState {
    pub config: ShowcaseConfig,
    pub page: PageId,
    pub theme: ThemeChoice,
    pub log: EventLog,
    pub log_visible: bool,
    pub theme_note: String,
    pub counter: i32,
    pub checked: bool,
    pub radio_b: bool,
    pub combo_index: usize,
    pub slider: i32,
    pub spin: i32,
    pub date_iso: String,
    pub density_compact: bool,
    pub alert_level: usize,
    pub color: Rgba,
    pub font: FontDescriptor,
    pub last_selection: Option<String>,
    pub last_event: String,
    pub data_filter: String,
    pub data_note: String,
    pub grid_edits: u32,
    pub split_horizontal: bool,
    pub pen_color: Rgba,
    pub sketch: sketch::Sketch,
    pub canvas_last: Option<(f32, f32)>,
    pub canvas_drawing: bool,
    pub jobs: JobsState,
    pub locale_index: usize,
    pub input_focus: String,
    pub input_key: String,
    pub input_preedit: String,
    pub look_note: String,
    pub gpu_note: String,
    pub signal: Signal<i32>,
}

impl ShowcaseState {
    pub fn new(config: ShowcaseConfig) -> Self {
        let mut state = Self {
            page: config.page.unwrap_or(PageId::Overview),
            theme: config.theme.unwrap_or(ThemeChoice::Light),
            config: config.clone(),
            log: EventLog::new(),
            log_visible: true,
            theme_note: "theme: light default".to_owned(),
            counter: 0,
            checked: true,
            radio_b: false,
            combo_index: 0,
            slider: 35,
            spin: 35,
            date_iso: "2026-09-19".to_owned(),
            density_compact: false,
            alert_level: 0,
            color: Rgba::rgb(0x3a, 0x7a, 0xfe),
            font: FontDescriptor {
                family: "Inter".to_owned(),
                size_pt: 12.0,
                weight: Default::default(),
                italic: false,
            },
            last_selection: None,
            last_event: "(none)".to_owned(),
            data_filter: String::new(),
            data_note: "select rows, copy, or paste to exercise the data widgets".to_owned(),
            grid_edits: 0,
            split_horizontal: true,
            pen_color: Rgba::rgb(0x1f, 0x2d, 0x3d),
            sketch: sketch::Sketch::new(),
            canvas_last: None,
            canvas_drawing: false,
            jobs: JobsState::default(),
            locale_index: 0,
            input_focus: "focus: (none)".to_owned(),
            input_key: "key: (none)".to_owned(),
            input_preedit: "preedit: (none)".to_owned(),
            look_note: "theme: light default".to_owned(),
            gpu_note: "GPU: not queried yet".to_owned(),
            signal: Signal::new(0),
        };
        if let Some(demo) = config.self_demo {
            state.apply_self_demo(&demo);
        }
        state
    }

    /// Deterministic page seeds used by capture lanes
    /// (`NGRS_SHOWCASE_SELF_DEMO=<slug>`).
    fn apply_self_demo(&mut self, demo: &str) {
        match demo {
            "controls" => {
                self.counter = 3;
                self.checked = false;
                self.combo_index = 1;
                self.slider = 80;
                self.spin = 80;
            }
            "data" => {
                self.data_filter = "doc".to_owned();
            }
            "layout" => {
                self.split_horizontal = false;
            }
            "canvas" => {
                self.sketch.stroke(24.0, 24.0, 220.0, 120.0, self.pen_color);
                self.sketch.stroke(24.0, 120.0, 220.0, 24.0, self.pen_color);
            }
            "dialogs" => {
                self.alert_level = 1;
                self.color = Rgba::rgb(0xd9, 0x53, 0x4f);
                self.font = FontDescriptor {
                    family: "JetBrains Mono".to_owned(),
                    size_pt: 14.0,
                    weight: Default::default(),
                    italic: false,
                };
            }
            _ => {}
        }
    }

    /// Applies a saved preferences document; environment overrides win.
    pub fn apply_prefs(&mut self, prefs: &ShowcasePrefs) {
        if self.config.page.is_none() {
            if let Some(page) = PageId::from_slug(&prefs.page) {
                self.page = page;
            }
        }
        if self.config.theme.is_none() {
            if let Some(theme) = ThemeChoice::parse(&prefs.theme) {
                self.theme = theme;
            }
        }
        self.log_visible = prefs.log_visible;
        self.density_compact = prefs.density == "compact";
    }

    /// Snapshots the persistence-relevant fields.
    pub fn prefs(&self) -> ShowcasePrefs {
        ShowcasePrefs {
            page: self.page.slug().to_owned(),
            theme: self.theme.as_str().to_owned(),
            density: if self.density_compact {
                "compact".to_owned()
            } else {
                "comfortable".to_owned()
            },
            log_visible: self.log_visible,
        }
    }

    /// Status-bar line.
    pub fn status_line(&self) -> String {
        format!(
            "Showcase · page: {} · backend: {} · {} · {}",
            self.page.label(),
            native_gui_rs::app::backend_name(),
            self.log.summary(),
            self.theme_note
        )
    }

    /// Controls page summary line.
    pub fn controls_summary(&self) -> String {
        format!(
            "counter: {} · checkbox: {} · radio: {} · combo: Option {}",
            self.counter,
            if self.checked { "on" } else { "off" },
            if self.radio_b { "B" } else { "A" },
            ["A", "B", "C"][self.combo_index.min(2)]
        )
    }

    /// Controls page value line.
    pub fn value_summary(&self) -> String {
        format!(
            "slider: {} · spin: {} · date: {}",
            self.slider, self.spin, self.date_iso
        )
    }

    /// Filtered rows for the Data page list (name matches name/owner/status).
    pub fn data_list_rows(&self) -> Vec<String> {
        let needle = self.data_filter.trim().to_ascii_lowercase();
        DATA_ROWS
            .iter()
            .filter(|(name, owner, status)| {
                needle.is_empty()
                    || name.to_ascii_lowercase().contains(&needle)
                    || owner.to_ascii_lowercase().contains(&needle)
                    || status.to_ascii_lowercase().contains(&needle)
            })
            .map(|(name, owner, status)| format!("{name} · {owner} · {status}"))
            .collect()
    }

    /// Grid rows for the Data page (row number + the three columns).
    pub fn data_grid_rows(&self) -> Vec<Vec<String>> {
        DATA_ROWS
            .iter()
            .enumerate()
            .map(|(index, (name, owner, status))| {
                vec![
                    (index + 1).to_string(),
                    (*name).to_owned(),
                    (*owner).to_owned(),
                    (*status).to_owned(),
                ]
            })
            .collect()
    }

    /// Tree nodes for the Data page.
    pub fn tree_items(&self) -> Vec<TreeItem> {
        fn node(label: &str, children: Vec<TreeItem>) -> TreeItem {
            TreeItem {
                label: label.to_owned(),
                children,
            }
        }
        vec![node(
            "Showcase",
            vec![
                node(
                    "Pages",
                    vec![node("Controls", vec![]), node("Data", vec![])],
                ),
                node("Evidence", vec![node("mock_showcase", vec![])]),
            ],
        )]
    }

    /// Canvas page status line.
    pub fn canvas_summary(&self) -> String {
        format!(
            "inked pixels: {} · undo: {} · redo: {}",
            self.sketch.inked_pixels(),
            if self.sketch.can_undo() { "yes" } else { "no" },
            if self.sketch.can_redo() { "yes" } else { "no" }
        )
    }

    /// Dialogs page colour line.
    pub fn dialogs_color_text(&self) -> String {
        format!(
            "colour: #{:02x}{:02x}{:02x}",
            self.color.r, self.color.g, self.color.b
        )
    }

    /// Dialogs page font line.
    pub fn dialogs_font_text(&self) -> String {
        format!("font: {} {:.1} pt", self.font.family, self.font.size_pt)
    }

    /// Current alert severity.
    pub fn alert_level(&self) -> AlertLevel {
        match self.alert_level {
            1 => AlertLevel::Warning,
            2 => AlertLevel::Error,
            _ => AlertLevel::Info,
        }
    }

    /// Applies the requested theme mode, recording the lane's real answer in
    /// [`Self::theme_note`] instead of assuming success.
    pub fn apply_theme<B: Backend>(&mut self, ui: &mut Ui<B>) {
        match ui.set_theme_mode(self.theme.mode()) {
            Ok(()) => self.theme_note = format!("theme: {} applied", self.theme.as_str()),
            Err(error) => {
                self.theme_note =
                    format!("theme: {} not applied here ({error})", self.theme.as_str())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_registry_is_consistent() {
        assert_eq!(PageId::ALL.len(), 13);
        for (index, page) in PageId::ALL.iter().enumerate() {
            assert_eq!(page.index(), index);
            assert_eq!(PageId::from_slug(page.slug()), Some(*page));
            assert!(!page.label().is_empty());
        }
        assert_eq!(PageId::from_slug("Controls"), Some(PageId::Controls));
        assert_eq!(PageId::from_slug("nope"), None);
        assert_eq!(PageId::Dialogs.next(), PageId::Overview);
        assert_eq!(PageId::Overview.prev(), PageId::Dialogs);
    }

    #[test]
    fn config_parses_sources_and_ignores_bad_values() {
        let config = ShowcaseConfig::from_sources(
            Some("dialogs"),
            Some("DARK"),
            Some("2500"),
            Some("dialogs"),
            Some("0"),
        );
        assert_eq!(config.page, Some(PageId::Dialogs));
        assert_eq!(config.theme, Some(ThemeChoice::Dark));
        assert_eq!(config.autoclose_ms, Some(2500));
        assert_eq!(config.self_demo.as_deref(), Some("dialogs"));
        assert_eq!(config.tour_ms, None, "zero disables the tour");

        let fallback =
            ShowcaseConfig::from_sources(Some("missing"), Some("neon"), Some("soon"), None, None);
        assert_eq!(fallback.page, None);
        assert_eq!(fallback.theme, None);
        assert_eq!(fallback.autoclose_ms, None);
    }

    #[test]
    fn state_seeds_self_demo_and_round_trips_prefs() {
        let mut state = ShowcaseState::new(ShowcaseConfig::from_sources(
            None,
            Some("dark"),
            None,
            Some("controls"),
            None,
        ));
        assert_eq!(state.slider, 80);
        assert!(!state.checked);
        assert_eq!(state.theme, ThemeChoice::Dark);

        state.page = PageId::Dialogs;
        state.log_visible = false;
        state.density_compact = true;
        let prefs = state.prefs();
        assert_eq!(prefs.page, "dialogs");
        assert_eq!(prefs.theme, "dark");
        assert_eq!(prefs.density, "compact");
        assert!(!prefs.log_visible);

        let mut restored = ShowcaseState::new(ShowcaseConfig::default());
        restored.apply_prefs(&prefs);
        assert_eq!(restored.page, PageId::Dialogs);
        assert_eq!(restored.theme, ThemeChoice::Dark);
        assert!(restored.density_compact);
        assert!(!restored.log_visible);

        // Environment overrides win over saved preferences.
        let mut pinned = ShowcaseState::new(ShowcaseConfig::from_sources(
            Some("overview"),
            Some("light"),
            None,
            None,
            None,
        ));
        pinned.apply_prefs(&prefs);
        assert_eq!(pinned.page, PageId::Overview);
        assert_eq!(pinned.theme, ThemeChoice::Light);
    }

    #[test]
    fn status_and_dialog_texts_report_state() {
        let state = ShowcaseState::new(ShowcaseConfig::default());
        let status = state.status_line();
        assert!(status.contains("page: Overview"));
        assert!(status.contains("backend: mock"));
        assert!(state.controls_summary().contains("radio: A"));
        assert!(state.dialogs_color_text().starts_with("colour: #"));
        assert!(state.dialogs_font_text().contains("Inter"));
        assert_eq!(state.alert_level(), AlertLevel::Info);
    }

    #[test]
    fn data_helpers_filter_and_shape_rows() {
        let mut state = ShowcaseState::new(ShowcaseConfig::default());
        assert_eq!(state.data_list_rows().len(), DATA_ROWS.len());
        assert_eq!(state.data_grid_rows().len(), DATA_ROWS.len());
        assert!(!state.tree_items().is_empty());
        assert!(state.canvas_summary().contains("inked pixels: 0"));

        state.data_filter = "doc".to_owned();
        assert_eq!(state.data_list_rows().len(), 2);
        state.data_filter = "DOC".to_owned();
        assert_eq!(
            state.data_list_rows().len(),
            2,
            "filter is case-insensitive"
        );

        state.sketch.stroke(10.0, 10.0, 40.0, 10.0, state.pen_color);
        assert!(state.canvas_summary().contains("undo: yes"));
    }
}
