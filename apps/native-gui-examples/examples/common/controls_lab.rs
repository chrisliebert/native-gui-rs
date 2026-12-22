//! Backend-agnostic catalog model for the controls-lab example pair.
//!
//! The lab is the high-density discovery surface for the portable widget set:
//! a searchable, categorized catalog plus a preview whose state the user can
//! drive programmatically. Everything here is pure Rust so the native
//! (`gui_controls_lab`) and headless (`mock_controls_lab`) entry points share
//! one model.

// Both entry points compile this module but each uses a different subset of
// the API, so per-target dead-code warnings are expected and not meaningful.
#![allow(dead_code)]

use native_gui::{UiEvent, WidgetKind};

/// Broad grouping used to organize the catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Text,
    Input,
    Choice,
    Data,
    Layout,
    Feedback,
    Drawing,
}

impl Category {
    /// Categories in display order.
    pub const ALL: [Category; 7] = [
        Category::Text,
        Category::Input,
        Category::Choice,
        Category::Data,
        Category::Layout,
        Category::Feedback,
        Category::Drawing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Text => "Text",
            Category::Input => "Input",
            Category::Choice => "Choice",
            Category::Data => "Data",
            Category::Layout => "Layout",
            Category::Feedback => "Feedback",
            Category::Drawing => "Drawing",
        }
    }
}

/// One portable widget kind in the catalog.
#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub kind: WidgetKind,
    pub name: &'static str,
    pub category: Category,
    pub description: &'static str,
}

/// Every portable widget kind, grouped by category.
pub const CATALOG: [CatalogEntry; 33] = [
    CatalogEntry {
        kind: WidgetKind::Window,
        name: "Window",
        category: Category::Layout,
        description: "Top-level native window",
    },
    CatalogEntry {
        kind: WidgetKind::Container,
        name: "Container",
        category: Category::Layout,
        description: "Groups and positions children",
    },
    CatalogEntry {
        kind: WidgetKind::Separator,
        name: "Separator",
        category: Category::Layout,
        description: "Horizontal or vertical rule",
    },
    CatalogEntry {
        kind: WidgetKind::GroupBox,
        name: "GroupBox",
        category: Category::Layout,
        description: "Titled border around content",
    },
    CatalogEntry {
        kind: WidgetKind::SplitPane,
        name: "SplitPane",
        category: Category::Layout,
        description: "Resizable two-pane divider",
    },
    CatalogEntry {
        kind: WidgetKind::Tabs,
        name: "Tabs",
        category: Category::Layout,
        description: "Switches between attached pages",
    },
    CatalogEntry {
        kind: WidgetKind::Label,
        name: "Label",
        category: Category::Text,
        description: "Static text",
    },
    CatalogEntry {
        kind: WidgetKind::LinkLabel,
        name: "LinkLabel",
        category: Category::Text,
        description: "Clickable link that emits LinkActivated",
    },
    CatalogEntry {
        kind: WidgetKind::TextInput,
        name: "TextInput",
        category: Category::Input,
        description: "Single-line text entry",
    },
    CatalogEntry {
        kind: WidgetKind::TextArea,
        name: "TextArea",
        category: Category::Input,
        description: "Multi-line text editor",
    },
    CatalogEntry {
        kind: WidgetKind::Slider,
        name: "Slider",
        category: Category::Input,
        description: "Numeric range control",
    },
    CatalogEntry {
        kind: WidgetKind::SpinBox,
        name: "SpinBox",
        category: Category::Input,
        description: "Stepper for integer values",
    },
    CatalogEntry {
        kind: WidgetKind::DatePicker,
        name: "DatePicker",
        category: Category::Input,
        description: "Calendar date entry",
    },
    CatalogEntry {
        kind: WidgetKind::Calendar,
        name: "Calendar",
        category: Category::Input,
        description: "Month view with selectable dates",
    },
    CatalogEntry {
        kind: WidgetKind::ComboBox,
        name: "ComboBox",
        category: Category::Input,
        description: "Editable drop-down list",
    },
    CatalogEntry {
        kind: WidgetKind::Button,
        name: "Button",
        category: Category::Choice,
        description: "Push button that emits Clicked",
    },
    CatalogEntry {
        kind: WidgetKind::Checkbox,
        name: "Checkbox",
        category: Category::Choice,
        description: "Two-state toggle",
    },
    CatalogEntry {
        kind: WidgetKind::RadioButton,
        name: "RadioButton",
        category: Category::Choice,
        description: "One-of-many option",
    },
    CatalogEntry {
        kind: WidgetKind::MultiSelect,
        name: "MultiSelect",
        category: Category::Choice,
        description: "Multiple choice selection list",
    },
    CatalogEntry {
        kind: WidgetKind::DataList,
        name: "DataList",
        category: Category::Data,
        description: "Simple selection list",
    },
    CatalogEntry {
        kind: WidgetKind::ListView,
        name: "ListView",
        category: Category::Data,
        description: "Multi-column row list",
    },
    CatalogEntry {
        kind: WidgetKind::DataGrid,
        name: "DataGrid",
        category: Category::Data,
        description: "Virtual table with headers",
    },
    CatalogEntry {
        kind: WidgetKind::TreeView,
        name: "TreeView",
        category: Category::Data,
        description: "Hierarchical rows",
    },
    CatalogEntry {
        kind: WidgetKind::ProgressBar,
        name: "ProgressBar",
        category: Category::Feedback,
        description: "Determinate progress indicator",
    },
    CatalogEntry {
        kind: WidgetKind::AlertDialog,
        name: "AlertDialog",
        category: Category::Feedback,
        description: "Severity-styled message dialog",
    },
    CatalogEntry {
        kind: WidgetKind::FileChooserDialog,
        name: "FileChooserDialog",
        category: Category::Feedback,
        description: "Native open/save picker",
    },
    CatalogEntry {
        kind: WidgetKind::ColorDialog,
        name: "ColorDialog",
        category: Category::Feedback,
        description: "Portable RGBA colour picker (native mappings pending)",
    },
    CatalogEntry {
        kind: WidgetKind::FontDialog,
        name: "FontDialog",
        category: Category::Feedback,
        description: "Portable font picker (native mappings pending)",
    },
    CatalogEntry {
        kind: WidgetKind::Toolbar,
        name: "Toolbar",
        category: Category::Layout,
        description: "Portable tool strip (Win32 and GTK native; Cocoa pending)",
    },
    CatalogEntry {
        kind: WidgetKind::Canvas,
        name: "Canvas",
        category: Category::Drawing,
        description: "Retained scene surface for custom drawing",
    },
    CatalogEntry {
        kind: WidgetKind::Image,
        name: "Image",
        category: Category::Drawing,
        description: "Raster image view",
    },
    CatalogEntry {
        kind: WidgetKind::VulkanCanvas,
        name: "VulkanCanvas",
        category: Category::Drawing,
        description: "GPU demo surface (GPU backends only)",
    },
    CatalogEntry {
        kind: WidgetKind::GpuCanvas,
        name: "GpuCanvas",
        category: Category::Drawing,
        description: "Portable GPU surface (Metal on Cocoa, Vulkan on Win32/GTK4)",
    },
];

/// Selected entry + search/filter state + preview values of the lab.
#[derive(Debug, Clone)]
pub struct LabState {
    query: String,
    category: Option<Category>,
    selected: Option<usize>,
    text: String,
    value: i32,
    checked: bool,
    enabled: bool,
    visible: bool,
    log: Vec<String>,
}

impl Default for LabState {
    fn default() -> Self {
        Self::new()
    }
}

impl LabState {
    /// Default preview values, used for the initial state and `reset`.
    pub const DEFAULT_TEXT: &'static str = "Preview text";
    pub const DEFAULT_VALUE: i32 = 35;

    pub fn new() -> Self {
        Self {
            query: String::new(),
            category: None,
            selected: None,
            text: Self::DEFAULT_TEXT.to_owned(),
            value: Self::DEFAULT_VALUE,
            checked: true,
            enabled: true,
            visible: true,
            log: Vec::new(),
        }
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.trim().to_ascii_lowercase();
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_category(&mut self, category: Option<Category>) {
        self.category = category;
    }

    pub fn category(&self) -> Option<Category> {
        self.category
    }

    /// Catalog indices matching the current query + category filter.
    pub fn visible_entries(&self) -> Vec<usize> {
        CATALOG
            .iter()
            .enumerate()
            .filter(|(_, entry)| self.matches(entry))
            .map(|(index, _)| index)
            .collect()
    }

    fn matches(&self, entry: &CatalogEntry) -> bool {
        if let Some(category) = self.category {
            if entry.category != category {
                return false;
            }
        }
        if self.query.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {}",
            entry.name,
            entry.category.label(),
            entry.description
        )
        .to_ascii_lowercase();
        haystack.contains(&self.query)
    }

    /// Rows for the entry list, in catalog order.
    pub fn visible_rows(&self) -> Vec<String> {
        self.visible_entries()
            .iter()
            .map(|&index| {
                let entry = &CATALOG[index];
                format!("{}  ·  {}", entry.name, entry.description)
            })
            .collect()
    }

    /// Selects a row of the filtered list.
    pub fn select_row(&mut self, row: usize) {
        self.selected = self.visible_entries().get(row).copied();
    }

    /// Selects a kind directly (used by tests and scenario scripts).
    pub fn select_kind(&mut self, kind: WidgetKind) -> bool {
        match CATALOG.iter().position(|entry| entry.kind == kind) {
            Some(index) => {
                self.selected = Some(index);
                true
            }
            None => false,
        }
    }

    pub fn selected_entry(&self) -> Option<&'static CatalogEntry> {
        self.selected.map(|index| &CATALOG[index])
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_value(&mut self, value: i32) {
        self.value = value;
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    pub fn checked(&self) -> bool {
        self.checked
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Restores the default preview values, keeping the current selection.
    pub fn reset(&mut self) {
        let selected = self.selected;
        *self = Self::new();
        self.selected = selected;
    }

    /// Formats a dispatched event for the event log; returns `true` when the
    /// event was recognized (and therefore logged).
    pub fn record_event(&mut self, event: &UiEvent) -> bool {
        let description = match event {
            UiEvent::Clicked { widget_id } => format!("clicked   widget={}", widget_id.0),
            UiEvent::Toggled { widget_id, checked } => {
                format!("toggled   widget={} checked={checked}", widget_id.0)
            }
            UiEvent::TextChanged { widget_id, text } => {
                format!("text      widget={} \"{text}\"", widget_id.0)
            }
            UiEvent::TextSubmitted { widget_id, text } => {
                format!("submit    widget={} \"{text}\"", widget_id.0)
            }
            UiEvent::ValueChanged { widget_id, value } => {
                format!("value     widget={} {value}", widget_id.0)
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index,
            } => format!(
                "select    widget={} index={:?} {:?}",
                widget_id.0, index, selected
            ),
            UiEvent::Activated { widget_id, index } => {
                format!("activate  widget={} index={:?}", widget_id.0, index)
            }
            UiEvent::MenuItemSelected { menu_id, item_id } => {
                format!("menu      menu={} item={}", menu_id.0, item_id.0)
            }
            UiEvent::WindowResized { width, height, .. } => {
                if *width <= 0 || *height <= 0 {
                    return false;
                }
                format!("resize    {width}x{height}")
            }
            UiEvent::WindowClosed { widget_id } => format!("closed    widget={}", widget_id.0),
            _ => return false,
        };
        self.log.push(description);
        if self.log.len() > 12 {
            self.log.remove(0);
        }
        true
    }

    pub fn log(&self) -> &[String] {
        &self.log
    }

    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    /// Status line used by both entry points.
    pub fn status_line(&self) -> String {
        match self.selected_entry() {
            Some(entry) => format!(
                "{} · {} · {}",
                entry.name,
                entry.category.label(),
                entry.description
            ),
            None => "Select a widget to preview it".to_owned(),
        }
    }

    /// Compact summary printed by the mock walkthrough.
    pub fn summary(&self) -> String {
        format!(
            "{} entries, {} visible, text={:?} value={} checked={} enabled={} visible={} log={}",
            CATALOG.len(),
            self.visible_entries().len(),
            self.text,
            self.value,
            self.checked,
            self.enabled,
            self.visible,
            self.log.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::{MenuId, MenuItemId, WidgetId};

    #[test]
    fn catalog_covers_every_portable_kind() {
        let kinds = native_gui::abstractable_widget_types();
        assert_eq!(CATALOG.len(), kinds.len());
        for kind in kinds {
            assert!(
                CATALOG.iter().any(|entry| entry.kind == *kind),
                "catalog is missing {kind:?}"
            );
        }
    }

    #[test]
    fn category_filter_narrows_to_that_group() {
        let mut lab = LabState::new();
        lab.set_category(Some(Category::Data));
        let rows = lab.visible_rows();
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| !row.contains("Button")));
        assert!(rows.iter().any(|row| row.contains("DataList")));

        lab.set_category(Some(Category::Layout));
        assert_eq!(lab.visible_rows().len(), 7);
    }

    #[test]
    fn search_is_case_insensitive_and_combines_with_category() {
        let mut lab = LabState::new();
        lab.set_query("SLIDER");
        assert_eq!(lab.visible_rows().len(), 1);
        assert!(lab.visible_rows()[0].contains("Slider"));

        lab.set_category(Some(Category::Data));
        assert!(lab.visible_rows().is_empty());

        lab.set_category(Some(Category::Input));
        assert_eq!(lab.visible_rows().len(), 1);

        lab.set_query("");
        assert_eq!(lab.visible_rows().len(), 7);
    }

    #[test]
    fn selection_maps_through_the_filter() {
        let mut lab = LabState::new();
        lab.set_category(Some(Category::Data));
        lab.select_row(1);
        assert_eq!(
            lab.selected_entry().map(|entry| entry.name),
            Some("ListView")
        );
        lab.select_row(99);
        assert!(lab.selected_entry().is_none());
    }

    #[test]
    fn select_kind_finds_catalog_entries() {
        let mut lab = LabState::new();
        assert!(lab.select_kind(WidgetKind::Canvas));
        assert_eq!(lab.selected_entry().map(|entry| entry.name), Some("Canvas"));
        assert_eq!(
            lab.status_line(),
            "Canvas · Drawing · Retained scene surface for custom drawing"
        );
    }

    #[test]
    fn reset_keeps_the_selection_but_restores_defaults() {
        let mut lab = LabState::new();
        assert!(lab.select_kind(WidgetKind::Slider));
        lab.set_query("sli");
        lab.set_text("changed");
        lab.set_value(90);
        lab.set_checked(false);
        lab.set_enabled(false);
        lab.set_visible(false);

        lab.reset();

        assert_eq!(lab.query(), "");
        assert_eq!(lab.text(), LabState::DEFAULT_TEXT);
        assert_eq!(lab.value(), LabState::DEFAULT_VALUE);
        assert!(lab.checked());
        assert!(lab.enabled());
        assert!(lab.visible());
        assert_eq!(lab.selected_entry().map(|entry| entry.name), Some("Slider"));
        assert!(lab.log().is_empty());
    }

    #[test]
    fn event_log_formats_entries_and_bounds_history() {
        let mut lab = LabState::new();
        let widget_id = WidgetId(7);
        assert!(lab.record_event(&UiEvent::Clicked { widget_id }));
        assert!(lab.record_event(&UiEvent::TextChanged {
            widget_id,
            text: "hello".to_owned(),
        }));
        assert!(lab.record_event(&UiEvent::ValueChanged {
            widget_id,
            value: 42,
        }));
        assert!(lab.record_event(&UiEvent::MenuItemSelected {
            menu_id: MenuId(1),
            item_id: MenuItemId(2),
        }));
        assert!(!lab.record_event(&UiEvent::ProgressChanged {
            widget_id,
            value: 0.5,
        }));

        assert_eq!(lab.log().len(), 4);
        assert!(lab.log()[0].contains("clicked"));
        assert!(lab.log()[1].contains("\"hello\""));
        assert!(lab.log()[2].contains("42"));
        assert!(lab.log()[3].contains("menu"));

        for _ in 0..20 {
            lab.record_event(&UiEvent::Clicked { widget_id });
        }
        assert_eq!(lab.log().len(), 12);
    }

    #[test]
    fn summary_reports_filter_and_preview_state() {
        let mut lab = LabState::new();
        lab.set_query("grid");
        let summary = lab.summary();
        assert!(summary.contains(&format!("{} entries", CATALOG.len())));
        assert!(summary.contains("1 visible"));
        assert!(summary.contains("value=35"));
    }

    #[test]
    fn suppresses_zero_dimension_window_resize() {
        let mut lab = LabState::new();
        let widget_id = WidgetId(1);
        assert!(!lab.record_event(&UiEvent::WindowResized {
            widget_id,
            width: 0,
            height: 0,
        }));
        assert!(!lab.record_event(&UiEvent::WindowResized {
            widget_id,
            width: 0,
            height: 600,
        }));
        assert!(!lab.record_event(&UiEvent::WindowResized {
            widget_id,
            width: 800,
            height: 0,
        }));
        assert!(!lab.record_event(&UiEvent::WindowResized {
            widget_id,
            width: -1,
            height: -1,
        }));
        assert!(lab.record_event(&UiEvent::WindowResized {
            widget_id,
            width: 900,
            height: 620,
        }));
        assert_eq!(lab.log(), &["resize    900x620".to_string()]);
    }
}
