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
    Checkbox,
    ComboBox,
    ProgressBar,
}

/// Direction used by container widgets to stack their children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerDirection {
    /// Stack children top-to-bottom.
    Vertical,
    /// Stack children left-to-right.
    Horizontal,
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
    /// Preferred widget size as `(width, height)` in logical pixels.
    pub size: Option<(i32, i32)>,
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
            size: None,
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

    /// Sets preferred size metadata for a widget.
    pub fn with_size(mut self, width: i32, height: i32) -> Self {
        self.size = Some((width, height));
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
        WidgetKind::Checkbox,
        WidgetKind::ComboBox,
        WidgetKind::ProgressBar,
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
        assert_eq!(spec.size, None);
    }

    #[test]
    fn widget_spec_builder_sets_size() {
        let spec = WidgetSpec::new(WidgetId(5), WidgetKind::Button)
            .with_size(120, 44);

        assert_eq!(spec.size, Some((120, 44)));
    }

    #[test]
    fn container_defaults_to_vertical_direction() {
        let spec = WidgetSpec::new(WidgetId(2), WidgetKind::Container);
        assert_eq!(spec.container_direction, Some(ContainerDirection::Vertical));
    }

    #[test]
    fn abstractable_widget_types_contains_expected_kinds() {
        let list = abstractable_widget_types();
        assert!(list.contains(&WidgetKind::Window));
        assert!(list.contains(&WidgetKind::Button));
        assert!(list.contains(&WidgetKind::Checkbox));
        assert!(list.contains(&WidgetKind::ProgressBar));
        assert_eq!(list.len(), 8);
    }
}
