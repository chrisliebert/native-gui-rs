/// Opaque identifier for a widget instance managed by [`crate::Ui`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(pub u64);

/// Cross-platform widget kinds supported by the abstraction layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    Window,
    Container,
    Label,
    Button,
    TextInput,
    TextArea,
    VulkanCanvas,
    Checkbox,
    ComboBox,
    ProgressBar,
    DataList,
    DataGrid,
}

/// Direction used by container widgets to stack their children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerDirection {
    /// Stack children top-to-bottom.
    Vertical,
    /// Stack children left-to-right.
    Horizontal,
}

/// RGB background color used for widget styling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    /// Creates a color from red, green, and blue channels.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// In-memory widget description shared between `Ui` and backends.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Optional background color.
    pub background_color: Option<Color>,
    /// Checked state for widgets that support it (e.g. `WidgetKind::Checkbox`).
    pub checked: bool,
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
            background_color: None,
            checked: false,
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

    /// Sets optional background color metadata for a widget.
    pub fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets the initial checked state for check-capable widgets.
    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checked = checked;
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
        assert!(!spec.checked);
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
    fn widget_spec_builder_sets_checked() {
        let spec = WidgetSpec::new(WidgetId(8), WidgetKind::Checkbox)
            .with_checked(true);

        assert!(spec.checked);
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
        assert!(list.contains(&WidgetKind::TextArea));
        assert!(list.contains(&WidgetKind::VulkanCanvas));
        assert!(list.contains(&WidgetKind::Checkbox));
        assert!(list.contains(&WidgetKind::ProgressBar));
        assert!(list.contains(&WidgetKind::DataList));
        assert!(list.contains(&WidgetKind::DataGrid));
        assert_eq!(list.len(), 12);
    }
}
