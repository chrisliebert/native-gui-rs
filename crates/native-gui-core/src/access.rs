//! Desktop accessibility semantics.
//!
//! Portable, backend-agnostic metadata describing how a widget should be
//! announced by assistive technology: an accessible name, an optional
//! description, the role derived from its [`WidgetKind`], a derived state
//! projection, and the action vocabulary of that role.
//!
//! The shared model is intentionally small and evidence-driven: nothing here
//! claims that a native accessibility tree exists yet. Each backend applies
//! the model through its own bridge (GTK AT-SPI properties, Win32
//! `WM_GETOBJECT`/`IAccessible`, Cocoa `NSAccessibility`) in follow-up
//! work; a backend whose bridge has not landed returns
//! [`crate::GuiError::UnsupportedCapability`] from the `Backend` setter
//! instead of silently ignoring the request. See
//! `docs/widget-expansion-roadmap.md` ("Desktop accessibility semantics
//!") for the design and the per-backend evidence requirements.

use crate::widgets::{WidgetKind, WidgetSpec};

/// Portable accessibility role derived from a widget kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccessibleRole {
    Window,
    Container,
    Dialog,
    Alert,
    Label,
    Button,
    CheckBox,
    RadioButton,
    Slider,
    SpinBox,
    ProgressBar,
    Separator,
    Group,
    TabList,
    Image,
    DatePicker,
    Link,
    TextInput,
    TextArea,
    ComboBox,
    List,
    Tree,
    Table,
    SplitPane,
    Canvas,
    Toolbar,
}

impl AccessibleRole {
    /// Maps a widget kind to its portable role.
    ///
    /// The match is exhaustive on purpose: adding a `WidgetKind` fails to
    /// compile until its role has been chosen.
    pub fn for_kind(kind: WidgetKind) -> Self {
        match kind {
            WidgetKind::Window => Self::Window,
            WidgetKind::Container => Self::Container,
            WidgetKind::Label => Self::Label,
            WidgetKind::Button => Self::Button,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton => Self::RadioButton,
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider => Self::Slider,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => Self::SpinBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => Self::Separator,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => Self::Group,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => Self::TabList,
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => Self::Image,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => Self::DatePicker,
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => Self::Link,
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView => Self::List,
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => Self::Tree,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => Self::SplitPane,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => Self::Dialog,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => Self::Alert,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => Self::TextInput,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => Self::TextArea,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => {
                Self::Canvas
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox => Self::CheckBox,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => Self::ComboBox,
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => Self::ProgressBar,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList => Self::List,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => Self::Table,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => Self::Canvas,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog => Self::Dialog,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog => Self::Dialog,
            WidgetKind::Toolbar => Self::Toolbar,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => Self::DatePicker,
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => Self::TextArea,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => Self::List,
        }
    }

    /// Stable lowercase identifier used by tests, diagnostics, and evidence
    /// dumps. Never localized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Container => "container",
            Self::Dialog => "dialog",
            Self::Alert => "alert",
            Self::Label => "label",
            Self::Button => "button",
            Self::CheckBox => "checkbox",
            Self::RadioButton => "radio",
            Self::Slider => "slider",
            Self::SpinBox => "spinbox",
            Self::ProgressBar => "progressbar",
            Self::Separator => "separator",
            Self::Group => "group",
            Self::TabList => "tablist",
            Self::Image => "image",
            Self::DatePicker => "datepicker",
            Self::Link => "link",
            Self::TextInput => "textinput",
            Self::TextArea => "textarea",
            Self::ComboBox => "combobox",
            Self::List => "list",
            Self::Tree => "tree",
            Self::Table => "table",
            Self::SplitPane => "splitpane",
            Self::Canvas => "canvas",
            Self::Toolbar => "toolbar",
        }
    }

    /// Actions assistive technology can invoke on this role.
    pub fn default_actions(self) -> &'static [AccessibleAction] {
        use AccessibleAction::*;
        const PRESS: [AccessibleAction; 1] = [Press];
        const TOGGLE_PRESS: [AccessibleAction; 2] = [Toggle, Press];
        const STEP: [AccessibleAction; 2] = [Increment, Decrement];
        const OPEN: [AccessibleAction; 1] = [Open];
        const SELECT: [AccessibleAction; 1] = [Select];
        const TREE: [AccessibleAction; 3] = [Select, Expand, Collapse];
        const EMPTY: [AccessibleAction; 0] = [];

        match self {
            Self::Button | Self::Link => &PRESS,
            Self::CheckBox => &TOGGLE_PRESS,
            Self::RadioButton => &PRESS,
            Self::Slider | Self::SpinBox => &STEP,
            Self::ComboBox => &OPEN,
            Self::List | Self::Table => &SELECT,
            Self::Tree => &TREE,
            _ => &EMPTY,
        }
    }
}

/// Actions assistive technology can perform on a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibleAction {
    Press,
    Toggle,
    Increment,
    Decrement,
    Expand,
    Collapse,
    Open,
    Select,
}

impl AccessibleAction {
    /// Stable lowercase identifier used by tests and evidence dumps.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Toggle => "toggle",
            Self::Increment => "increment",
            Self::Decrement => "decrement",
            Self::Expand => "expand",
            Self::Collapse => "collapse",
            Self::Open => "open",
            Self::Select => "select",
        }
    }
}

/// Accessible metadata of one widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilitySpec {
    /// Accessible name announced by assistive technology. `None` means the
    /// native mapping falls back to the control's visible text where the
    /// platform derives one.
    pub name: Option<String>,
    /// Optional longer description announced after the name (for example
    /// help text for an icon-only button).
    pub description: Option<String>,
    /// Role derived from the widget kind when the widget was created.
    pub role: AccessibleRole,
}

impl AccessibilitySpec {
    /// Creates the default metadata for a widget kind.
    pub fn for_kind(kind: WidgetKind) -> Self {
        Self {
            name: None,
            description: None,
            role: AccessibleRole::for_kind(kind),
        }
    }
}

/// State projected from the shared widget spec at announcement time.
///
/// This is a derived view, not stored state: native bridges compute the same
/// facts from the live widget when they answer an accessibility query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessibilityState {
    /// Whether the widget accepts input (disabled widgets announce as
    /// unavailable).
    pub enabled: bool,
    /// Tri-state for checkable widgets; `None` when the concept does not
    /// apply.
    pub checked: Option<bool>,
    /// Whether any item/row is currently selected.
    pub selected: bool,
}

impl AccessibilityState {
    /// Projects the accessible state from a widget spec.
    pub fn of(spec: &WidgetSpec) -> Self {
        Self {
            enabled: spec.enabled.unwrap_or(true),
            checked: spec.checked,
            selected: spec.selected_index.is_some() || !spec.selected_indices.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{abstractable_widget_types, WidgetId};

    #[test]
    fn every_widget_kind_maps_to_the_expected_role() {
        let expected = [
            (WidgetKind::Window, AccessibleRole::Window),
            (WidgetKind::Container, AccessibleRole::Container),
            (WidgetKind::Label, AccessibleRole::Label),
            (WidgetKind::Button, AccessibleRole::Button),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::RadioButton, AccessibleRole::RadioButton),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::Slider, AccessibleRole::Slider),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::SpinBox, AccessibleRole::SpinBox),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::Separator, AccessibleRole::Separator),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::GroupBox, AccessibleRole::Group),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::Tabs, AccessibleRole::TabList),
            #[cfg(feature = "widgets-media")]
            (WidgetKind::Image, AccessibleRole::Image),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::DatePicker, AccessibleRole::DatePicker),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::LinkLabel, AccessibleRole::Link),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::ListView, AccessibleRole::List),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::TreeView, AccessibleRole::Tree),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::SplitPane, AccessibleRole::SplitPane),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::FileChooserDialog, AccessibleRole::Dialog),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::AlertDialog, AccessibleRole::Alert),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::TextInput, AccessibleRole::TextInput),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::TextArea, AccessibleRole::TextArea),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::VulkanCanvas, AccessibleRole::Canvas),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::GpuCanvas, AccessibleRole::Canvas),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::Checkbox, AccessibleRole::CheckBox),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::ComboBox, AccessibleRole::ComboBox),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::ProgressBar, AccessibleRole::ProgressBar),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::DataList, AccessibleRole::List),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::DataGrid, AccessibleRole::Table),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::Canvas, AccessibleRole::Canvas),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::ColorDialog, AccessibleRole::Dialog),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::FontDialog, AccessibleRole::Dialog),
            (WidgetKind::Toolbar, AccessibleRole::Toolbar),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::Calendar, AccessibleRole::DatePicker),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::MultiSelect, AccessibleRole::List),
        ];

        // Canary: the table must stay in lockstep with the abstractable set.
        assert_eq!(expected.len(), abstractable_widget_types().len());
        for (kind, role) in expected {
            assert_eq!(AccessibleRole::for_kind(kind), role, "role for {kind:?}");
        }
    }

    #[test]
    fn role_identifiers_are_stable_and_unique() {
        let roles = [
            AccessibleRole::Window,
            AccessibleRole::Container,
            AccessibleRole::Dialog,
            AccessibleRole::Alert,
            AccessibleRole::Label,
            AccessibleRole::Button,
            AccessibleRole::CheckBox,
            AccessibleRole::RadioButton,
            AccessibleRole::Slider,
            AccessibleRole::SpinBox,
            AccessibleRole::ProgressBar,
            AccessibleRole::Separator,
            AccessibleRole::Group,
            AccessibleRole::TabList,
            AccessibleRole::Image,
            AccessibleRole::DatePicker,
            AccessibleRole::Link,
            AccessibleRole::TextInput,
            AccessibleRole::TextArea,
            AccessibleRole::ComboBox,
            AccessibleRole::List,
            AccessibleRole::Tree,
            AccessibleRole::Table,
            AccessibleRole::SplitPane,
            AccessibleRole::Canvas,
            AccessibleRole::Toolbar,
        ];

        let mut seen = std::collections::HashSet::new();
        for role in roles {
            let id = role.as_str();
            assert!(!id.is_empty(), "empty role id for {role:?}");
            assert!(seen.insert(id), "duplicate role id {id}");
        }
    }

    #[test]
    fn default_actions_follow_role_semantics() {
        assert_eq!(
            AccessibleRole::Button.default_actions(),
            [AccessibleAction::Press]
        );
        assert_eq!(
            AccessibleRole::CheckBox.default_actions(),
            [AccessibleAction::Toggle, AccessibleAction::Press]
        );
        assert_eq!(
            AccessibleRole::Slider.default_actions(),
            [AccessibleAction::Increment, AccessibleAction::Decrement]
        );
        assert_eq!(
            AccessibleRole::Tree.default_actions(),
            [
                AccessibleAction::Select,
                AccessibleAction::Expand,
                AccessibleAction::Collapse
            ]
        );
        assert!(AccessibleRole::Label.default_actions().is_empty());
        assert!(AccessibleRole::Window.default_actions().is_empty());
    }

    #[test]
    fn state_projection_reflects_widget_spec() {
        let mut spec = WidgetSpec::new(WidgetId(1), WidgetKind::Button);
        let state = AccessibilityState::of(&spec);
        assert!(state.enabled);
        assert_eq!(state.checked, None);
        assert!(!state.selected);

        spec.enabled = Some(false);
        spec.checked = Some(true);
        spec.selected_indices = vec![2];
        let state = AccessibilityState::of(&spec);
        assert!(!state.enabled);
        assert_eq!(state.checked, Some(true));
        assert!(state.selected);
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn accessibility_spec_defaults_track_the_widget_kind() {
        let spec = AccessibilitySpec::for_kind(WidgetKind::DataGrid);
        assert_eq!(spec.role, AccessibleRole::Table);
        assert_eq!(spec.name, None);
        assert_eq!(spec.description, None);
    }
}
