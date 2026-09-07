use serde::{Deserialize, Serialize};

/// Opaque identifier for a widget instance managed by [`crate::Ui`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(pub u64);

/// Cross-platform widget kinds supported by the abstraction layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetKind {
    Window,
    Container,
    Label,
    Button,
    RadioButton,
    Slider,
    SpinBox,
    Separator,
    GroupBox,
    Tabs,
    Image,
    DatePicker,
    LinkLabel,
    ListView,
    TreeView,
    SplitPane,
    FileChooserDialog,
    AlertDialog,
    TextInput,
    TextArea,
    VulkanCanvas,
    Canvas,
    Checkbox,
    ComboBox,
    ProgressBar,
    DataList,
    DataGrid,
}

/// Direction used by container widgets to stack their children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContainerDirection {
    /// Stack children top-to-bottom.
    Vertical,
    /// Stack children left-to-right.
    Horizontal,
}

/// Alert severity for `WidgetKind::AlertDialog`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AlertLevel {
    Info,
    Warning,
    Error,
}

/// RGB background color used for widget styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Axis-aligned rectangle in logical canvas coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A single drawable element in a [`CanvasScene`].
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasPrimitive {
    Rect {
        rect: CanvasRect,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f32,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
        color: Color,
        width: f32,
    },
    Text {
        pos: (f32, f32),
        text: String,
        color: Color,
        size: f32,
    },
    Image {
        rect: CanvasRect,
        source: String,
    },
}

/// Logical drawing content for `WidgetKind::Canvas`.
///
/// Coordinates use logical pixels with a top-left origin; backends multiply by
/// the device scale factor for DPI-correct rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasScene {
    pub primitives: Vec<CanvasPrimitive>,
    pub logical_width: f32,
    pub logical_height: f32,
}

impl CanvasScene {
    pub fn new(logical_width: f32, logical_height: f32) -> Self {
        Self {
            primitives: Vec::new(),
            logical_width,
            logical_height,
        }
    }
}

impl Color {
    /// Creates a color from red, green, and blue channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Hierarchical item for `WidgetKind::TreeView` content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeItem {
    /// Display label for this node.
    pub label: String,
    /// Child nodes (empty for leaves).
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    /// Creates a leaf node.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            children: Vec::new(),
        }
    }

    /// Appends a child node.
    pub fn with_child(mut self, child: TreeItem) -> Self {
        self.children.push(child);
        self
    }

    /// Flattens the tree into display rows, indented by depth (first cut:
    /// tree views render as selectable indented rows).
    pub fn indented_rows(&self) -> Vec<String> {
        let mut rows = Vec::new();
        self.collect_rows(0, &mut rows);
        rows
    }

    fn collect_rows(&self, depth: usize, rows: &mut Vec<String>) {
        rows.push(format!("{}{}", "  ".repeat(depth), self.label));
        for child in &self.children {
            child.collect_rows(depth + 1, rows);
        }
    }
}

/// In-memory widget description shared between `Ui` and backends.
/// (Not `Eq`: `CanvasScene` contains `f32` geometry.)
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetSpec {
    /// Unique widget identifier.
    pub id: WidgetId,
    /// The type of widget to create.
    pub kind: WidgetKind,
    /// Optional display text or initial value.
    pub text: Option<String>,
    /// Parent widget, if attached.
    pub parent: Option<WidgetId>,
    /// Container orientation (only meaningful for `WidgetKind::Container`).
    pub container_direction: Option<ContainerDirection>,
    /// Container vertical scroll setting.
    pub container_scroll_vertical: bool,
    /// Container horizontal scroll setting.
    pub container_scroll_horizontal: bool,
    /// Preferred widget size as `(width, height)` in logical pixels.
    pub size: Option<(i32, i32)>,
    /// Preferred widget position as `(x, y)` in logical pixels.
    pub position: Option<(i32, i32)>,
    /// Rows/items for list widgets.
    pub data_list_items: Vec<String>,
    /// Row-major cell values for data grid widgets.
    pub data_grid_rows: Vec<Vec<String>>,
    /// Hierarchical items for `WidgetKind::TreeView`.
    pub tree_items: Vec<TreeItem>,
    /// Logical drawing content (only meaningful for `WidgetKind::Canvas`).
    pub canvas_scene: Option<CanvasScene>,
    /// Optional background color.
    pub background_color: Option<Color>,
    /// Alert severity metadata (only meaningful for `WidgetKind::AlertDialog`).
    pub alert_level: Option<AlertLevel>,
    /// Optional checked state metadata.
    pub checked: Option<bool>,
    /// Optional enabled/disabled state metadata.
    pub enabled: Option<bool>,
    /// Optional numeric range metadata as `(min, max)`.
    pub range: Option<(i32, i32)>,
    /// Optional numeric step metadata.
    pub step: Option<i32>,
    /// Optional numeric value metadata.
    pub value: Option<i32>,
    /// Optional grouping metadata (radio-like widgets).
    pub group_name: Option<String>,
    /// Optional tab labels metadata (`WidgetKind::Tabs`).
    pub tab_items: Vec<String>,
    /// Optional selected item index metadata.
    pub selected_index: Option<usize>,
    /// Optional multi-selection indices metadata (list/tree widgets).
    pub selected_indices: Vec<usize>,
    /// Row drag source metadata: rows of this list/tree can be dragged out.
    pub row_drag_source: bool,
    /// Row drop target metadata: rows can be dropped onto this list/tree.
    pub row_drop_target: bool,
    /// Optional image source metadata.
    pub image_source: Option<String>,
    /// Optional date metadata (`YYYY-MM-DD`).
    pub date_value: Option<String>,
    /// Optional link URL metadata.
    pub link_url: Option<String>,
    /// Optional tooltip text metadata.
    pub tooltip: Option<String>,
    /// Optional split ratio metadata (`0..=100`).
    pub split_ratio: Option<u8>,
}

impl WidgetSpec {
    /// Creates a new widget specification.
    ///
    /// Container widgets default to vertical stacking.
    pub fn new(id: WidgetId, kind: WidgetKind) -> Self {
        Self {
            id,
            kind,
            text: None,
            parent: None,
            container_direction: if kind == WidgetKind::Container {
                Some(ContainerDirection::Vertical)
            } else {
                None
            },
            container_scroll_vertical: false,
            container_scroll_horizontal: false,
            size: None,
            position: None,
            data_list_items: Vec::new(),
            data_grid_rows: Vec::new(),
            tree_items: Vec::new(),
            canvas_scene: None,
            background_color: None,
            alert_level: if kind == WidgetKind::AlertDialog {
                Some(AlertLevel::Info)
            } else {
                None
            },
            checked: None,
            enabled: None,
            range: None,
            step: None,
            value: None,
            group_name: None,
            tab_items: Vec::new(),
            selected_index: None,
            selected_indices: Vec::new(),
            row_drag_source: false,
            row_drop_target: false,
            image_source: None,
            date_value: None,
            link_url: None,
            tooltip: None,
            split_ratio: None,
        }
    }

    /// Sets the widget text.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Sets the parent widget identifier.
    pub fn with_parent(mut self, parent: WidgetId) -> Self {
        self.parent = Some(parent);
        self
    }

    /// Sets container direction metadata.
    pub fn with_container_direction(mut self, direction: ContainerDirection) -> Self {
        self.container_direction = Some(direction);
        self
    }

    /// Enables/disables container scrolling metadata.
    pub fn with_container_scroll(mut self, vertical: bool, horizontal: bool) -> Self {
        self.container_scroll_vertical = vertical;
        self.container_scroll_horizontal = horizontal;
        self
    }

    /// Sets preferred size metadata for a widget.
    pub fn with_size(mut self, width: i32, height: i32) -> Self {
        self.size = Some((width, height));
        self
    }

    /// Sets preferred position metadata for a widget.
    pub fn with_position(mut self, x: i32, y: i32) -> Self {
        self.position = Some((x, y));
        self
    }

    /// Sets list items for `WidgetKind::DataList`.
    pub fn with_data_list_items(mut self, items: impl IntoIterator<Item = String>) -> Self {
        self.data_list_items = items.into_iter().collect();
        self
    }

    /// Sets row-major data for `WidgetKind::DataGrid`.
    pub fn with_data_grid_rows(
        mut self,
        rows: impl IntoIterator<Item = Vec<String>>,
    ) -> Self {
        self.data_grid_rows = rows.into_iter().collect();
        self
    }

    /// Sets hierarchical items for `WidgetKind::TreeView`.
    pub fn with_tree_items(mut self, items: impl IntoIterator<Item = TreeItem>) -> Self {
        self.tree_items = items.into_iter().collect();
        self
    }

    /// Sets logical drawing content for `WidgetKind::Canvas`.
    pub fn with_canvas_scene(mut self, scene: CanvasScene) -> Self {
        self.canvas_scene = Some(scene);
        self
    }

    /// Sets optional background color metadata for a widget.
    pub fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets alert severity metadata for `WidgetKind::AlertDialog`.
    pub fn with_alert_level(mut self, level: AlertLevel) -> Self {
        self.alert_level = Some(level);
        self
    }

    /// Sets optional checked state metadata.
    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Sets optional enabled/disabled state metadata.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = Some(enabled);
        self
    }

    /// Sets numeric range metadata.
    pub fn with_range(mut self, min: i32, max: i32) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Sets numeric step metadata.
    pub fn with_step(mut self, step: i32) -> Self {
        self.step = Some(step);
        self
    }

    /// Sets numeric value metadata.
    pub fn with_value(mut self, value: i32) -> Self {
        self.value = Some(value);
        self
    }

    /// Sets multi-selection indices metadata.
    pub fn with_selected_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        self.selected_indices = indices.into_iter().collect();
        self
    }

    /// Marks this widget's rows as a drag source.
    pub fn with_row_drag_source(mut self, enabled: bool) -> Self {
        self.row_drag_source = enabled;
        self
    }

    /// Marks this widget's rows as a drop target.
    pub fn with_row_drop_target(mut self, enabled: bool) -> Self {
        self.row_drop_target = enabled;
        self
    }

    /// Sets grouping metadata.
    pub fn with_group_name(mut self, name: impl Into<String>) -> Self {
        self.group_name = Some(name.into());
        self
    }

    /// Sets tab labels metadata.
    pub fn with_tab_items(mut self, items: impl IntoIterator<Item = String>) -> Self {
        self.tab_items = items.into_iter().collect();
        self
    }

    /// Sets selected index metadata.
    pub fn with_selected_index(mut self, selected_index: usize) -> Self {
        self.selected_index = Some(selected_index);
        self
    }

    /// Sets image source metadata.
    pub fn with_image_source(mut self, source: impl Into<String>) -> Self {
        self.image_source = Some(source.into());
        self
    }

    /// Sets date metadata (`YYYY-MM-DD`).
    pub fn with_date_value(mut self, date: impl Into<String>) -> Self {
        self.date_value = Some(date.into());
        self
    }

    /// Sets link URL metadata.
    pub fn with_link_url(mut self, url: impl Into<String>) -> Self {
        self.link_url = Some(url.into());
        self
    }

    /// Sets tooltip text metadata.
    pub fn with_tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Sets split ratio metadata (`0..=100`).
    pub fn with_split_ratio(mut self, ratio: u8) -> Self {
        self.split_ratio = Some(ratio.min(100));
        self
    }
}

/// Returns the set of widgets intended to be portable across backends.
pub fn abstractable_widget_types() -> &'static [WidgetKind] {
    // This list is intentionally limited to controls that map cleanly to both
    // Windows Win32 controls and GTK4 widgets without requiring custom drawing.
    &[
        WidgetKind::Window,
        WidgetKind::Container,
        WidgetKind::Label,
        WidgetKind::Button,
        WidgetKind::RadioButton,
        WidgetKind::Slider,
        WidgetKind::SpinBox,
        WidgetKind::Separator,
        WidgetKind::GroupBox,
        WidgetKind::Tabs,
        WidgetKind::Image,
        WidgetKind::DatePicker,
        WidgetKind::LinkLabel,
        WidgetKind::ListView,
        WidgetKind::TreeView,
        WidgetKind::SplitPane,
        WidgetKind::FileChooserDialog,
        WidgetKind::AlertDialog,
        WidgetKind::TextInput,
        WidgetKind::TextArea,
        WidgetKind::VulkanCanvas,
        WidgetKind::Checkbox,
        WidgetKind::ComboBox,
        WidgetKind::ProgressBar,
        WidgetKind::DataList,
        WidgetKind::DataGrid,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_spec_builder_sets_fields() {
        let id = WidgetId(1);
        let parent = WidgetId(9);
        let spec = WidgetSpec::new(id, WidgetKind::Button)
            .with_text("Click me")
            .with_parent(parent);

        assert_eq!(spec.id, id);
        assert_eq!(spec.kind, WidgetKind::Button);
        assert_eq!(spec.text.as_deref(), Some("Click me"));
        assert_eq!(spec.parent, Some(parent));
        assert_eq!(spec.container_direction, None);
        assert!(!spec.container_scroll_vertical);
        assert!(!spec.container_scroll_horizontal);
        assert_eq!(spec.size, None);
        assert_eq!(spec.position, None);
        assert_eq!(spec.data_list_items, Vec::<String>::new());
        assert_eq!(spec.data_grid_rows, Vec::<Vec<String>>::new());
        assert_eq!(spec.background_color, None);
        assert_eq!(spec.alert_level, None);
        assert_eq!(spec.checked, None);
        assert_eq!(spec.range, None);
        assert_eq!(spec.step, None);
        assert_eq!(spec.value, None);
        assert_eq!(spec.group_name, None);
        assert_eq!(spec.tab_items, Vec::<String>::new());
        assert_eq!(spec.selected_index, None);
        assert_eq!(spec.image_source, None);
        assert_eq!(spec.date_value, None);
        assert_eq!(spec.link_url, None);
        assert_eq!(spec.tooltip, None);
        assert_eq!(spec.split_ratio, None);

        let spec = spec.with_tooltip("Helpful hint");
        assert_eq!(spec.tooltip.as_deref(), Some("Helpful hint"));
    }

    #[test]
    fn widget_spec_builder_sets_size() {
        let spec = WidgetSpec::new(WidgetId(5), WidgetKind::Button)
            .with_size(120, 44);

        assert_eq!(spec.size, Some((120, 44)));
    }

    #[test]
    fn widget_spec_builder_sets_position() {
        let spec = WidgetSpec::new(WidgetId(7), WidgetKind::Button)
            .with_position(32, 48);

        assert_eq!(spec.position, Some((32, 48)));
    }

    #[test]
    fn widget_spec_builder_sets_background_color() {
        let color = Color::rgb(24, 42, 64);
        let spec = WidgetSpec::new(WidgetId(6), WidgetKind::Label)
            .with_background_color(color);

        assert_eq!(spec.background_color, Some(color));
    }

    #[test]
    fn widget_spec_builder_sets_data_items() {
        let list_spec = WidgetSpec::new(WidgetId(10), WidgetKind::DataList)
            .with_data_list_items(vec!["A".to_owned(), "B".to_owned()]);
        assert_eq!(list_spec.data_list_items, vec!["A".to_owned(), "B".to_owned()]);

        let grid_spec = WidgetSpec::new(WidgetId(11), WidgetKind::DataGrid)
            .with_data_grid_rows(vec![
                vec!["r1c1".to_owned(), "r1c2".to_owned()],
                vec!["r2c1".to_owned(), "r2c2".to_owned()],
            ]);
        assert_eq!(
            grid_spec.data_grid_rows,
            vec![
                vec!["r1c1".to_owned(), "r1c2".to_owned()],
                vec!["r2c1".to_owned(), "r2c2".to_owned()],
            ]
        );
    }

    #[test]
    fn container_defaults_to_vertical_direction() {
        let spec = WidgetSpec::new(WidgetId(2), WidgetKind::Container);
        assert_eq!(spec.container_direction, Some(ContainerDirection::Vertical));
        assert!(!spec.container_scroll_vertical);
        assert!(!spec.container_scroll_horizontal);
    }

    #[test]
    fn container_builder_sets_scroll_flags() {
        let spec = WidgetSpec::new(WidgetId(3), WidgetKind::Container)
            .with_container_scroll(true, false);
        assert!(spec.container_scroll_vertical);
        assert!(!spec.container_scroll_horizontal);
    }

    #[test]
    fn abstractable_widget_types_contains_expected_kinds() {
        let list = abstractable_widget_types();
        assert!(list.contains(&WidgetKind::Window));
        assert!(list.contains(&WidgetKind::Button));
        assert!(list.contains(&WidgetKind::RadioButton));
        assert!(list.contains(&WidgetKind::Slider));
        assert!(list.contains(&WidgetKind::SpinBox));
        assert!(list.contains(&WidgetKind::Separator));
        assert!(list.contains(&WidgetKind::GroupBox));
        assert!(list.contains(&WidgetKind::Tabs));
        assert!(list.contains(&WidgetKind::Image));
        assert!(list.contains(&WidgetKind::DatePicker));
        assert!(list.contains(&WidgetKind::LinkLabel));
        assert!(list.contains(&WidgetKind::ListView));
        assert!(list.contains(&WidgetKind::TreeView));
        assert!(list.contains(&WidgetKind::SplitPane));
        assert!(list.contains(&WidgetKind::FileChooserDialog));
        assert!(list.contains(&WidgetKind::AlertDialog));
        assert!(list.contains(&WidgetKind::TextArea));
        assert!(list.contains(&WidgetKind::VulkanCanvas));
        assert!(list.contains(&WidgetKind::Checkbox));
        assert!(list.contains(&WidgetKind::ProgressBar));
        assert!(list.contains(&WidgetKind::DataList));
        assert!(list.contains(&WidgetKind::DataGrid));
        assert_eq!(list.len(), 26);
    }

    #[test]
    fn alert_dialog_defaults_to_info_level() {
        let spec = WidgetSpec::new(WidgetId(12), WidgetKind::AlertDialog);
        assert_eq!(spec.alert_level, Some(AlertLevel::Info));
    }

    #[test]
    fn alert_dialog_builder_sets_level() {
        let spec = WidgetSpec::new(WidgetId(13), WidgetKind::AlertDialog)
            .with_alert_level(AlertLevel::Error);
        assert_eq!(spec.alert_level, Some(AlertLevel::Error));
    }

    #[test]
    fn extended_builder_metadata_sets_fields() {
        let spec = WidgetSpec::new(WidgetId(14), WidgetKind::Slider)
            .with_checked(true)
            .with_range(1, 10)
            .with_step(2)
            .with_value(7)
            .with_group_name("group-a")
            .with_tab_items(vec!["One".to_owned(), "Two".to_owned()])
            .with_selected_index(1)
            .with_image_source("./assets/icon.png")
            .with_date_value("2026-03-06")
            .with_link_url("https://example.com")
            .with_split_ratio(80);

        assert_eq!(spec.checked, Some(true));
        assert_eq!(spec.range, Some((1, 10)));
        assert_eq!(spec.step, Some(2));
        assert_eq!(spec.value, Some(7));
        assert_eq!(spec.group_name.as_deref(), Some("group-a"));
        assert_eq!(spec.tab_items, vec!["One".to_owned(), "Two".to_owned()]);
        assert_eq!(spec.selected_index, Some(1));
        assert_eq!(spec.image_source.as_deref(), Some("./assets/icon.png"));
        assert_eq!(spec.date_value.as_deref(), Some("2026-03-06"));
        assert_eq!(spec.link_url.as_deref(), Some("https://example.com"));
        assert_eq!(spec.split_ratio, Some(80));
    }
}
