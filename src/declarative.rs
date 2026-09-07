use crate::{Backend, Color, ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};
use taffy::style::{Style, FlexDirection, Dimension};

/// A declarative representation of a UI widget tree.
pub struct Node<'a> {
    pub kind: WidgetKind,
    pub text: Option<String>,
    pub children: Vec<Node<'a>>,
    pub id_out: Option<&'a mut WidgetId>,
    pub bg_color: Option<Color>,
    pub style: Style,
    pub direction: Option<ContainerDirection>,
}

impl<'a> Node<'a> {
    pub fn new(kind: WidgetKind) -> Self {
        Self {
            kind,
            text: None,
            children: Vec::new(),
            id_out: None,
            bg_color: None,
            style: Style::default(),
            direction: None,
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn child(mut self, child: Node<'a>) -> Self {
        self.children.push(child);
        self
    }

    pub fn bind_id(mut self, id_out: &'a mut WidgetId) -> Self {
        self.id_out = Some(id_out);
        self
    }

    pub fn bg_color(mut self, color: Color) -> Self {
        self.bg_color = Some(color);
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.style.size.width = Dimension::length(width);
        self.style.size.height = Dimension::length(height);
        self
    }

    pub fn flex_direction(mut self, direction: FlexDirection) -> Self {
        self.style.flex_direction = direction;
        if direction == FlexDirection::Row {
            self.direction = Some(ContainerDirection::Horizontal);
        } else if direction == FlexDirection::Column {
            self.direction = Some(ContainerDirection::Vertical);
        }
        self
    }

    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.style.flex_grow = grow;
        self
    }

    pub fn percent_size(mut self, width_pct: f32, height_pct: f32) -> Self {
        self.style.size.width = Dimension::percent(width_pct);
        self.style.size.height = Dimension::percent(height_pct);
        self
    }

    pub fn gap(mut self, width: f32, height: f32) -> Self {
        self.style.gap = taffy::geometry::Size {
            width: taffy::style::LengthPercentage::length(width),
            height: taffy::style::LengthPercentage::length(height),
        };
        self
    }

    pub fn padding(mut self, val: f32) -> Self {
        self.style.padding = taffy::geometry::Rect {
            left: taffy::style::LengthPercentage::length(val),
            right: taffy::style::LengthPercentage::length(val),
            top: taffy::style::LengthPercentage::length(val),
            bottom: taffy::style::LengthPercentage::length(val),
        };
        self
    }

    pub fn margin(mut self, val: f32) -> Self {
        self.style.margin = taffy::geometry::Rect {
            left: taffy::style::LengthPercentageAuto::length(val),
            right: taffy::style::LengthPercentageAuto::length(val),
            top: taffy::style::LengthPercentageAuto::length(val),
            bottom: taffy::style::LengthPercentageAuto::length(val),
        };
        self
    }
}

/// Helper builders for common widgets
pub struct Window;
impl Window {
    pub fn new<'a>(title: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::Window).text(title)
    }
}

pub struct Container;
impl Container {
    pub fn vertical<'a>() -> Node<'a> {
        Node::new(WidgetKind::Container).flex_direction(FlexDirection::Column)
    }
    pub fn horizontal<'a>() -> Node<'a> {
        Node::new(WidgetKind::Container).flex_direction(FlexDirection::Row)
    }
}

pub struct Label;
impl Label {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::Label).text(text)
    }
}

pub struct Button;
impl Button {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::Button).text(text)
    }
}

/// Extension trait to add declarative rendering to the `Ui` engine.
pub trait DeclarativeUi {
    fn render<'a>(&mut self, node: &mut Node<'a>) -> GuiResult<WidgetId>;
}

impl<B: Backend> DeclarativeUi for Ui<B> {
    fn render<'a>(&mut self, node: &mut Node<'a>) -> GuiResult<WidgetId> {
        let id = self.create(node.kind, node.text.as_deref())?;
        
        if let Some(id_out) = node.id_out.take() {
            *id_out = id;
        }

        if let Some(color) = node.bg_color {
            let _ = self.set_background_color(id, color);
        }

        if let Some(dir) = node.direction {
            let _ = self.set_container_direction(id, dir);
        }

        // Apply flexbox style
        if let Some(&taffy_node) = self.taffy_nodes.get(&id) {
            let _ = self.taffy.set_style(taffy_node, node.style.clone());
        }

        for child_node in &mut node.children {
            let child_id = self.render(child_node)?;
            self.attach(id, child_id)?;
        }
        Ok(id)
    }
}

pub struct TextArea;
impl TextArea {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::TextArea).text(text)
    }
}

pub struct FileChooserDialog;
impl FileChooserDialog {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::FileChooserDialog).text(text)
    }
}

pub struct TextInput;
impl TextInput {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::TextInput).text(text)
    }
}

pub struct Checkbox;
impl Checkbox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::Checkbox).text(text)
    }
}

pub struct RadioButton;
impl RadioButton {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::RadioButton).text(text)
    }
}

pub struct Slider;
impl Slider {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Slider)
    }
}

pub struct SpinBox;
impl SpinBox {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::SpinBox)
    }
}

pub struct Separator;
impl Separator {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Separator)
    }
}

pub struct GroupBox;
impl GroupBox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::GroupBox).text(text)
    }
}

pub struct Tabs;
impl Tabs {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Tabs)
    }
}

pub struct Image;
impl Image {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Image)
    }
}

pub struct DatePicker;
impl DatePicker {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::DatePicker)
    }
}

pub struct LinkLabel;
impl LinkLabel {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::LinkLabel).text(text)
    }
}

pub struct ListView;
impl ListView {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::ListView)
    }
}

pub struct TreeView;
impl TreeView {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::TreeView)
    }
}

pub struct SplitPane;
impl SplitPane {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::SplitPane)
    }
}

pub struct AlertDialog;
impl AlertDialog {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::AlertDialog).text(text)
    }
}

pub struct VulkanCanvas;
impl VulkanCanvas {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::VulkanCanvas)
    }
}

pub struct ComboBox;
impl ComboBox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::ComboBox).text(text)
    }
}

pub struct ProgressBar;
impl ProgressBar {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::ProgressBar)
    }
}

pub struct DataList;
impl DataList {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::DataList)
    }
}

pub struct DataGrid;
impl DataGrid {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::DataGrid)
    }
}

pub struct Canvas;
impl Canvas {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Canvas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `WidgetKind` must be constructible through a declarative builder.
    #[test]
    fn every_widget_kind_has_a_builder() {
        let built = vec![
            Window::new("").kind,
            Container::vertical().kind,
            Label::new("").kind,
            Button::new("").kind,
            Checkbox::new("").kind,
            RadioButton::new("").kind,
            Slider::new().kind,
            SpinBox::new().kind,
            Separator::new().kind,
            GroupBox::new("").kind,
            Tabs::new().kind,
            Image::new().kind,
            DatePicker::new().kind,
            LinkLabel::new("").kind,
            ListView::new().kind,
            TreeView::new().kind,
            SplitPane::new().kind,
            FileChooserDialog::new("").kind,
            AlertDialog::new("").kind,
            TextInput::new("").kind,
            TextArea::new("").kind,
            VulkanCanvas::new().kind,
            ComboBox::new("").kind,
            ProgressBar::new().kind,
            DataList::new().kind,
            DataGrid::new().kind,
            Canvas::new().kind,
        ];

        let all = vec![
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
            WidgetKind::Canvas,
        ];

        for kind in all {
            assert!(
                built.contains(&kind),
                "missing declarative builder for {kind:?}"
            );
        }
    }

    /// Regression test: `TextArea` must build a `TextArea`, not a `TextInput`.
    #[test]
    fn text_area_builder_uses_text_area_kind() {
        assert_eq!(TextArea::new("").kind, WidgetKind::TextArea);
    }
}
