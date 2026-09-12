#![allow(clippy::new_ret_no_self)]

use crate::{Backend, Color, ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};
use taffy::style::{
    AlignContent, AlignItems, Dimension, FlexDirection, FlexWrap, JustifyContent, Style,
};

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

    /// Wraps children onto new rows/lines when the container runs out of
    /// space on the main axis (CAP-014 / `wrapsizer`).
    pub fn flex_wrap(mut self, wrap: FlexWrap) -> Self {
        self.style.flex_wrap = wrap;
        self
    }

    /// Cross-axis alignment of the children inside each line.
    pub fn align_items(mut self, align: AlignItems) -> Self {
        self.style.align_items = Some(align);
        self
    }

    /// Main-axis distribution of the children (e.g. `SpaceBetween`).
    pub fn justify_content(mut self, justify: JustifyContent) -> Self {
        self.style.justify_content = Some(justify);
        self
    }

    /// Distribution of wrapped lines on the cross axis.
    pub fn align_content(mut self, align: AlignContent) -> Self {
        self.style.align_content = Some(align);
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

/// Builds and attaches widgets imperatively from a terse declarative block.
///
/// The macro expands to `Ui::create` + `Ui::attach` calls (plus `set_text`
/// where text is given), so it adds no runtime machinery: the widget ids it
/// binds are ordinary `WidgetId` values in the caller's scope, creation runs
/// depth-first, and failures panic with a `ui!:` prefixed message (creation of
/// an unknown kind is a programming error, not a runtime condition).
///
/// Grammar:
/// - `window <id>: <title-expr> => { ...children... }` — the root window;
///   the title may be any expression.
/// - `label|button|checkbox|text_input|text_area <id>: "<literal>"`
/// - `progress_bar|slider <id>`
/// - `container <id>: { ...children... }`
/// - `any <id>: [<WidgetKind expr>]` — any widget kind without text.
///
/// ```
/// use native_gui_rs::backend::mock::MockBackend;
/// use native_gui_rs::{Ui, WidgetKind};
///
/// let mut ui = Ui::new(MockBackend::default());
///
/// native_gui_rs::ui! { ui =>
///     window root: "Demo" => {
///         label greeting: "Hello",
///         button go: "Click",
///         container form: {
///             text_input name: "Ada",
///             progress_bar progress,
///         },
///     }
/// }
///
/// assert_eq!(ui.widget_count(), 6);
/// assert_eq!(ui.widget(go).and_then(|spec| spec.text.as_deref()), Some("Click"));
/// assert_eq!(ui.widget(progress).and_then(|spec| spec.parent), Some(form));
/// # let _ = (root, greeting, name);
/// ```
#[macro_export]
macro_rules! ui {
    ( $ui:expr => window $root:ident : $title:expr => { $($children:tt)* } ) => {
        let $root = $ui
            .create($crate::WidgetKind::Window, Some($title))
            .expect("ui!: create Window");
        $crate::__ngrs_ui_children!($ui, $root, $($children)*);
    };
}

/// Internal recursion for [`ui!`]; not part of the public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __ngrs_ui_children {
    // Nothing left (empty list or a trailing comma).
    ( $ui:expr, $parent:ident ) => {};
    ( $ui:expr, $parent:ident, ) => {};
    // Consume the comma between two children.
    ( $ui:expr, $parent:ident, , $($rest:tt)* ) => {
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    // Leaf widgets with literal text.
    ( $ui:expr, $parent:ident, label $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Label, Some($text))
            .expect("ui!: create Label");
        $ui.attach($parent, $name).expect("ui!: attach Label");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, button $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Button, Some($text))
            .expect("ui!: create Button");
        $ui.attach($parent, $name).expect("ui!: attach Button");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, checkbox $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Checkbox, Some($text))
            .expect("ui!: create Checkbox");
        $ui.attach($parent, $name).expect("ui!: attach Checkbox");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_input $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::TextInput, Some($text))
            .expect("ui!: create TextInput");
        $ui.attach($parent, $name).expect("ui!: attach TextInput");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_area $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::TextArea, Some($text))
            .expect("ui!: create TextArea");
        $ui.attach($parent, $name).expect("ui!: attach TextArea");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    // Leaf widgets without text.
    ( $ui:expr, $parent:ident, progress_bar $name:ident $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::ProgressBar, None)
            .expect("ui!: create ProgressBar");
        $ui.attach($parent, $name).expect("ui!: attach ProgressBar");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, slider $name:ident $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Slider, None)
            .expect("ui!: create Slider");
        $ui.attach($parent, $name).expect("ui!: attach Slider");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    // Containers recurse into their own children first.
    ( $ui:expr, $parent:ident, container $name:ident : { $($children:tt)* } $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Container, None)
            .expect("ui!: create Container");
        $ui.attach($parent, $name).expect("ui!: attach Container");
        $crate::__ngrs_ui_children!($ui, $name, $($children)*);
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
    // Escape hatch: any widget kind without text.
    ( $ui:expr, $parent:ident, any $name:ident : [ $kind:expr ] $($rest:tt)* ) => {
        let $name = $ui
            .create($kind, None)
            .expect("ui!: create widget");
        $ui.attach($parent, $name).expect("ui!: attach widget");
        $crate::__ngrs_ui_children!($ui, $parent, $($rest)*);
    };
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

    #[test]
    fn ui_macro_builds_attaches_and_binds_a_tree() {
        use crate::backend::mock::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root: "Demo" => {
                label greeting: "Hello",
                button go: "Click",
                container form: {
                    text_input name: "Ada",
                    progress_bar progress,
                },
            }
        }

        assert_eq!(ui.widget_count(), 6);
        assert_eq!(
            ui.widget(root).map(|spec| spec.kind),
            Some(WidgetKind::Window)
        );
        assert_eq!(
            ui.widget(greeting).and_then(|spec| spec.text.as_deref()),
            Some("Hello")
        );
        assert_eq!(
            ui.widget(go).and_then(|spec| spec.text.as_deref()),
            Some("Click")
        );
        assert_eq!(
            ui.widget(form).map(|spec| spec.kind),
            Some(WidgetKind::Container)
        );
        assert_eq!(
            ui.widget(name).and_then(|spec| spec.text.as_deref()),
            Some("Ada")
        );
        assert_eq!(
            ui.widget(progress).map(|spec| spec.kind),
            Some(WidgetKind::ProgressBar)
        );

        assert_eq!(ui.widget(greeting).and_then(|spec| spec.parent), Some(root));
        assert_eq!(ui.widget(go).and_then(|spec| spec.parent), Some(root));
        assert_eq!(ui.widget(form).and_then(|spec| spec.parent), Some(root));
        assert_eq!(ui.widget(name).and_then(|spec| spec.parent), Some(form));
        assert_eq!(ui.widget(progress).and_then(|spec| spec.parent), Some(form));
    }

    #[test]
    fn ui_macro_supports_generic_kinds_and_empty_containers() {
        use crate::backend::mock::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root: "Demo" => {
                any sep: [WidgetKind::Separator],
                any slider: [WidgetKind::Slider],
                container empty: {},
                checkbox dark: "Dark mode",
            }
        }

        assert_eq!(ui.widget_count(), 5);
        assert_eq!(
            ui.widget(sep).map(|spec| spec.kind),
            Some(WidgetKind::Separator)
        );
        assert_eq!(
            ui.widget(slider).map(|spec| spec.kind),
            Some(WidgetKind::Slider)
        );
        assert_eq!(
            ui.widget(empty).map(|spec| spec.kind),
            Some(WidgetKind::Container)
        );
        assert_eq!(
            ui.widget(dark).and_then(|spec| spec.text.as_deref()),
            Some("Dark mode")
        );
        assert_eq!(ui.widget(sep).and_then(|spec| spec.parent), Some(root));
    }

    #[test]
    fn flex_wrap_reflows_children_on_resize() {
        use crate::backend::mock::MockBackend;
        use crate::Ui;
        use taffy::style::FlexWrap;

        let mut ui = Ui::new(MockBackend::default());
        let mut chip_a = WidgetId(0);
        let mut chip_b = WidgetId(0);
        let mut chip_c = WidgetId(0);
        let mut chip_d = WidgetId(0);
        let mut app = Window::new("Wrap").child(
            Container::horizontal()
                .flex_wrap(FlexWrap::Wrap)
                .percent_size(1.0, 1.0)
                .gap(8.0, 8.0)
                .child(Label::new("a").size(120.0, 40.0).bind_id(&mut chip_a))
                .child(Label::new("b").size(120.0, 40.0).bind_id(&mut chip_b))
                .child(Label::new("c").size(120.0, 40.0).bind_id(&mut chip_c))
                .child(Label::new("d").size(120.0, 40.0).bind_id(&mut chip_d)),
        );
        let root = ui.render(&mut app).expect("render declarative tree");
        drop(app);
        let chips = [chip_a, chip_b, chip_c, chip_d];

        let positions = |ui: &Ui<MockBackend>| -> Vec<(i32, i32)> {
            chips
                .iter()
                .map(|chip| {
                    ui.widget(*chip)
                        .and_then(|spec| spec.position)
                        .expect("laid out chip")
                })
                .collect()
        };

        // Narrow viewport: two chips per row, so chips c/d wrap below.
        ui.compute_layout(root, 260.0, 400.0)
            .expect("narrow layout should compute");
        let narrow = positions(&ui);
        assert_eq!(
            narrow[0].1, narrow[1].1,
            "first two chips share a row: {narrow:?}"
        );
        assert!(
            narrow[2].1 > narrow[1].1,
            "third chip wraps to a new row: {narrow:?}"
        );
        assert_eq!(
            narrow[2].1, narrow[3].1,
            "wrapped chips share the new row: {narrow:?}"
        );

        // Wide viewport: all four chips fit on one row again.
        ui.compute_layout(root, 700.0, 400.0)
            .expect("wide layout should compute");
        let wide = positions(&ui);
        assert!(
            wide.iter().all(|(_, y)| *y == wide[0].1),
            "all chips share one row when wide: {wide:?}"
        );
    }

    #[test]
    fn justify_content_and_align_items_shape_the_row() {
        use crate::backend::mock::MockBackend;
        use crate::Ui;
        use taffy::style::{AlignItems, JustifyContent};

        let mut ui = Ui::new(MockBackend::default());
        let mut container = WidgetId(0);
        let mut left = WidgetId(0);
        let mut right = WidgetId(0);
        let mut app = Window::new("Align").child(
            Container::horizontal()
                .justify_content(JustifyContent::SPACE_BETWEEN)
                .align_items(AlignItems::CENTER)
                .size(400.0, 80.0)
                .bind_id(&mut container)
                .child(Label::new("l").size(80.0, 20.0).bind_id(&mut left))
                .child(Label::new("r").size(80.0, 20.0).bind_id(&mut right)),
        );
        let root = ui.render(&mut app).expect("render declarative tree");
        drop(app);
        ui.compute_layout(root, 400.0, 80.0).expect("layout");

        let position = |ui: &Ui<MockBackend>, id: WidgetId| {
            ui.widget(id)
                .and_then(|spec| spec.position)
                .expect("position")
        };
        let container_pos = position(&ui, container);
        let left_pos = position(&ui, left);
        let right_pos = position(&ui, right);

        // SpaceBetween: the chips spread apart inside the 400 wide container.
        assert!(
            right_pos.0 - left_pos.0 >= 240,
            "space-between spreads the chips: left={left_pos:?} right={right_pos:?}"
        );
        assert!(
            left_pos.0 - container_pos.0 <= 1,
            "first chip starts at the container edge: {left_pos:?}"
        );
        // Center alignment: (80 - 20) / 2 = 30 from the container top.
        assert!(
            (left_pos.1 - container_pos.1 - 30).abs() <= 1,
            "chips are vertically centered: left={left_pos:?} container={container_pos:?}"
        );
        assert_eq!(left_pos.1, right_pos.1, "both chips share the center line");
    }
}
