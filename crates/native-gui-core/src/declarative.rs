#![allow(clippy::new_ret_no_self)]

use crate::artprov::IconRole;
pub use crate::layout::AlignSelf;
pub use crate::layout::{
    AlignContent, AlignItems, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
    LengthPercentage, LengthPercentageAuto, Rect, Size, Style,
};
use crate::{
    Backend, Color, ContainerDirection, ContainerWrap, GuiResult, Ui, WidgetId, WidgetKind,
};

/// A declarative representation of a UI widget tree.
pub struct Node<'a> {
    pub kind: WidgetKind,
    pub text: Option<String>,
    pub icon: Option<IconRole>,
    pub children: Vec<Node<'a>>,
    pub id_out: Option<&'a mut WidgetId>,
    pub bg_color: Option<Color>,
    pub style: Style,
    pub direction: Option<ContainerDirection>,
    pub wrap: Option<ContainerWrap>,
    pub gap: Option<i32>,
    pub padding: Option<i32>,
    pub align_self: Option<AlignSelf>,
    pub min_width: Option<f32>,
    pub max_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_height: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub flex_basis: Option<Dimension>,
    pub split_ratio: Option<u8>,
}

impl<'a> Node<'a> {
    pub fn new(kind: WidgetKind) -> Self {
        let mut style = Style::default();
        if matches!(kind, WidgetKind::Container | WidgetKind::Window) {
            style.align_items = Some(AlignItems::Stretch);
        }
        Self {
            kind,
            text: None,
            icon: None,
            children: Vec::new(),
            id_out: None,
            bg_color: None,
            style,
            direction: None,
            wrap: None,
            gap: None,
            padding: None,
            align_self: None,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            flex_shrink: None,
            flex_basis: None,
            split_ratio: None,
        }
    }

    /// Sets the split ratio percentage (0..=100) for `SplitPane` widgets.
    pub fn split_ratio(mut self, ratio: u8) -> Self {
        self.split_ratio = Some(ratio.min(100));
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Sets an optional stock-art icon.
    pub fn icon(mut self, icon: IconRole) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets or clears the stock-art icon with an optional value.
    pub fn optional_icon(mut self, icon: Option<IconRole>) -> Self {
        self.icon = icon;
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

    /// Alias for [`Self::bind_id`].
    pub fn bind(self, id_out: &'a mut WidgetId) -> Self {
        self.bind_id(id_out)
    }

    /// Renders this node tree into `ui` and optionally attaches the root to `parent`.
    pub fn mount<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        parent: Option<WidgetId>,
    ) -> GuiResult<WidgetId> {
        use crate::declarative::DeclarativeUi;
        let id = ui.render(self)?;
        if let Some(p) = parent {
            ui.attach(p, id)?;
        }
        Ok(id)
    }

    pub fn bg_color(mut self, color: Color) -> Self {
        self.bg_color = Some(color);
        self
    }

    /// Sets explicit logical-pixel layout dimensions.
    ///
    /// For windows, `render` also forwards both rounded dimensions to the
    /// backend before presentation. They must round to positive `i32` values.
    /// Other widget kinds retain flex-layout sizing.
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
        if self.gap.is_some() {
            let flow_gap = match direction {
                FlexDirection::Column | FlexDirection::ColumnReverse => {
                    self.style.gap.height.to_i32_pixels()
                }
                FlexDirection::Row | FlexDirection::RowReverse => {
                    self.style.gap.width.to_i32_pixels()
                }
            };
            self.gap = Some(flow_gap);
        }
        self
    }

    /// Sets container wrapping mode.
    pub fn wrap(mut self, wrap: ContainerWrap) -> Self {
        self.wrap = Some(wrap);
        self.style.flex_wrap = match wrap {
            ContainerWrap::NoWrap => FlexWrap::NoWrap,
            ContainerWrap::Wrap => FlexWrap::Wrap,
            ContainerWrap::WrapReverse => FlexWrap::WrapReverse,
        };
        self
    }

    /// Sets uniform flow gap in logical pixels.
    pub fn flow_gap(self, gap: i32) -> Self {
        let g = gap as f32;
        self.gap(g, g)
    }

    pub fn flex_grow(mut self, grow: f32) -> Self {
        self.style.flex_grow = grow;
        self
    }

    /// Wraps children onto new rows/lines when the container runs out of
    /// space on the main axis (`wrapsizer`).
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

    /// Sets the gap between items.
    ///
    /// For container widgets ([`Container`], [`GroupBox`]), this spacing is
    /// also forwarded to the backend container's flow spacing ([`Ui::set_container_gap`])
    /// during [`DeclarativeUi::render`]. This aligns native flow containers (such as
    /// GTK4, whose flow containers pack children into a `GtkBox` ignoring
    /// computed layout coordinates) with the shared layout model.
    pub fn gap(mut self, width: f32, height: f32) -> Self {
        let flow_gap = match self.direction {
            Some(ContainerDirection::Vertical) => height,
            Some(ContainerDirection::Horizontal) => width,
            None => {
                if self.style.flex_direction == FlexDirection::Column {
                    height
                } else if width > 0.0 {
                    width
                } else {
                    height
                }
            }
        };
        self.gap = Some(flow_gap.max(0.0).round() as i32);
        self.style.gap = Size {
            width: LengthPercentage::length(width),
            height: LengthPercentage::length(height),
        };
        self
    }

    /// Sets uniform padding across all sides.
    ///
    /// For container widgets ([`Container`], [`GroupBox`]), this inset is
    /// forwarded to the backend container properties ([`Ui::set_container_padding`])
    /// during [`DeclarativeUi::render`].
    pub fn padding(mut self, val: f32) -> Self {
        self.padding = Some(val.max(0.0).round() as i32);
        self.style.padding = Rect {
            left: LengthPercentage::length(val),
            right: LengthPercentage::length(val),
            top: LengthPercentage::length(val),
            bottom: LengthPercentage::length(val),
        };
        self
    }

    pub fn margin(mut self, val: f32) -> Self {
        self.style.margin = Rect {
            left: LengthPercentageAuto::length(val),
            right: LengthPercentageAuto::length(val),
            top: LengthPercentageAuto::length(val),
            bottom: LengthPercentageAuto::length(val),
        };
        self
    }

    /// Overrides cross-axis alignment for this child (equivalent to `wxALIGN_*` or `wxEXPAND`).
    pub fn align_self(mut self, align: AlignSelf) -> Self {
        self.align_self = Some(align);
        self.style.align_self = Some(align);
        self
    }

    /// Sets the minimum width in logical pixels (equivalent to `wxWindow::SetMinSize` / `wxSizer::SetItemMinSize`).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self.style.min_size.width = Dimension::Length(width);
        self
    }

    /// Sets the maximum width in logical pixels (equivalent to `wxWindow::SetMaxSize`).
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self.style.max_size.width = Dimension::Length(width);
        self
    }

    /// Sets the minimum height in logical pixels (equivalent to `wxWindow::SetMinSize` / `wxSizer::SetItemMinSize`).
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(height);
        self.style.min_size.height = Dimension::Length(height);
        self
    }

    /// Sets the maximum height in logical pixels (equivalent to `wxWindow::SetMaxSize`).
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self.style.max_size.height = Dimension::Length(height);
        self
    }

    /// Sets both minimum width and minimum height in logical pixels.
    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_width = Some(width);
        self.min_height = Some(height);
        self.style.min_size.width = Dimension::Length(width);
        self.style.min_size.height = Dimension::Length(height);
        self
    }

    /// Sets both maximum width and maximum height in logical pixels.
    pub fn max_size(mut self, width: f32, height: f32) -> Self {
        self.max_width = Some(width);
        self.max_height = Some(height);
        self.style.max_size.width = Dimension::Length(width);
        self.style.max_size.height = Dimension::Length(height);
        self
    }

    /// Sets the flex shrink factor (relative rate at which item shrinks when space is constrained).
    pub fn flex_shrink(mut self, shrink: f32) -> Self {
        self.flex_shrink = Some(shrink);
        self.style.flex_shrink = shrink;
        self
    }

    /// Sets the initial main-axis size of the item before space distribution.
    pub fn flex_basis(mut self, basis: Dimension) -> Self {
        self.flex_basis = Some(basis);
        self.style.flex_basis = basis;
        self
    }

    /// Sets the layout display model (e.g. `Display::Flex` or `Display::Grid`).
    pub fn display(mut self, display: Display) -> Self {
        self.style.display = display;
        self
    }

    /// Creates an expanding spacer (`Container` with `flex_grow = 1.0` and no children),
    /// equivalent to `wxSizer::AddStretchSpacer()`.
    pub fn spacer() -> Node<'static> {
        Spacer::new()
    }

    /// Alias for [`Node::spacer`], equivalent to `wxSizer::AddStretchSpacer()`.
    pub fn stretch_spacer() -> Node<'static> {
        Spacer::new()
    }

    /// Creates a CSS Grid container (`Container` with `display = Display::Grid`),
    /// equivalent to `wxGridBagSizer` or `wxFlexGridSizer`.
    pub fn grid() -> Node<'static> {
        Grid::new()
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
    /// Creates a flow container with horizontal direction and wrapping enabled.
    pub fn flow<'a>() -> Node<'a> {
        flow_container()
    }
    /// Creates a container configured for CSS Grid layout (`display = Display::Grid`),
    /// equivalent to `wxGridBagSizer` / `wxFlexGridSizer`.
    pub fn grid<'a>() -> Node<'a> {
        Grid::new()
    }
}

/// Convenience builder for an auto-wrapping flow layout container (`ContainerWrap::Wrap`).
pub fn flow_container<'a>() -> Node<'a> {
    Node::new(WidgetKind::Container)
        .flex_direction(FlexDirection::Row)
        .wrap(ContainerWrap::Wrap)
}

/// Convenience builder for layout spacers (`wxSizer::AddStretchSpacer` / `wxSizer::AddSpacer`).
pub struct Spacer;
impl Spacer {
    /// Creates an expanding spacer (`Container` with `flex_grow = 1.0` and no children),
    /// equivalent to `wxSizer::AddStretchSpacer()`.
    pub fn new<'a>() -> Node<'a> {
        Node::new(WidgetKind::Container).flex_grow(1.0)
    }

    /// Creates a fixed-size spacer with the specified logical width and height,
    /// equivalent to `wxSizer::AddSpacer(size)`.
    pub fn fixed<'a>(width: f32, height: f32) -> Node<'a> {
        Node::new(WidgetKind::Container).size(width, height)
    }
}

/// Convenience builder for CSS Grid layout containers (`wxGridBagSizer` / `wxFlexGridSizer`).
pub struct Grid;
impl Grid {
    /// Creates a container node configured for CSS Grid layout (`display = Display::Grid`).
    pub fn new<'a>() -> Node<'a> {
        let mut node = Node::new(WidgetKind::Container);
        node.style.display = Display::Grid;
        node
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

    pub fn with_icon<'a>(text: impl Into<String>, icon: IconRole) -> Node<'a> {
        Node::new(WidgetKind::Button).text(text).icon(icon)
    }
}

/// Extension trait to add declarative rendering to the `Ui` engine.
///
/// # GTK container layout contract
///
/// GTK flow containers (`Container`, `GroupBox`) lay their flow children out
/// natively using an internal `gtk::Box` container rather than placing each
/// child at layout-computed absolute coordinates. Because of this:
///
/// 1. Spacing between flow children is governed by the box spacing
///    ([`Ui::set_container_gap`]).
/// 2. Container insets are governed by the container's CSS padding
///    ([`Ui::set_container_padding`]).
///
/// During [`DeclarativeUi::render`], [`Node::padding`] and [`Node::gap`]
/// are forwarded directly to these backend container properties, ensuring that
/// the native GTK box and the shared layout agree on child spacing and
/// margins across all supported backends (Mock, GTK4, Win32).
pub trait DeclarativeUi {
    /// Renders a declarative [`Node`] tree into the `Ui` engine, creating and
    /// attaching widgets, applying styles, and forwarding explicit window
    /// dimensions and container spacing/padding to native backend properties.
    fn render<'a>(&mut self, node: &mut Node<'a>) -> GuiResult<WidgetId>;
}

fn native_window_size(style: &Style) -> GuiResult<Option<(i32, i32)>> {
    let dimension = |value: Dimension| match value {
        Dimension::Length(length) => {
            let rounded = f64::from(length.round());
            if !rounded.is_finite() || rounded < 1.0 || rounded > f64::from(i32::MAX) {
                return Err(crate::GuiError::Backend(
                    "Window length dimensions must round to positive i32 values".to_owned(),
                ));
            }
            Ok(Some(rounded as i32))
        }
        _ => Ok(None),
    };
    Ok(dimension(style.size.width)?.zip(dimension(style.size.height)?))
}

impl<B: Backend> DeclarativeUi for Ui<B> {
    fn render<'a>(&mut self, node: &mut Node<'a>) -> GuiResult<WidgetId> {
        let window_size = if node.kind == WidgetKind::Window {
            native_window_size(&node.style)?
        } else {
            None
        };
        let id = if let Some(ratio) = node.split_ratio {
            let text = node.text.clone();
            self.create_with(node.kind, |spec| {
                spec.text = text;
                spec.split_ratio = Some(ratio);
            })?
        } else {
            self.create(node.kind, node.text.as_deref())?
        };

        if let Some((width, height)) = window_size {
            self.set_size(id, width, height)?;
        }

        if let Some(id_out) = node.id_out.take() {
            *id_out = id;
        }

        if let Some(color) = node.bg_color {
            let _ = self.set_background_color(id, color);
        }

        if let Some(icon) = node.icon {
            let _ = self.set_icon(id, Some(icon));
        }

        if let Some(dir) = node.direction {
            let _ = self.set_container_direction(id, dir);
        }

        if let Some(wrap) = node.wrap {
            let _ = self.set_container_wrap(id, wrap);
        }

        // Forward declarative spacing to backend container properties.
        // GTK flow containers lay children out natively in a GtkBox ignoring
        // computed layout coordinates for flow children; Win32 and Mock also track
        // container_gap and container_padding on their specs. Forwarding ensures
        // declarative Node .padding() and .gap() reach the native container
        // controls (Ui::set_container_gap and Ui::set_container_padding).
        #[cfg(feature = "widgets-containers")]
        let is_flow_container = matches!(node.kind, WidgetKind::Container | WidgetKind::GroupBox);
        #[cfg(not(feature = "widgets-containers"))]
        let is_flow_container = matches!(node.kind, WidgetKind::Container);
        if is_flow_container {
            let flow_gap = match node.direction {
                Some(ContainerDirection::Vertical) => node.gap.or_else(|| {
                    let h = node.style.gap.height.to_i32_pixels();
                    if h > 0 {
                        Some(h)
                    } else {
                        None
                    }
                }),
                Some(ContainerDirection::Horizontal) => node.gap.or_else(|| {
                    let w = node.style.gap.width.to_i32_pixels();
                    if w > 0 {
                        Some(w)
                    } else {
                        None
                    }
                }),
                None => match node.style.flex_direction {
                    FlexDirection::Column | FlexDirection::ColumnReverse => {
                        node.gap.or_else(|| {
                            let h = node.style.gap.height.to_i32_pixels();
                            if h > 0 {
                                Some(h)
                            } else {
                                None
                            }
                        })
                    }
                    _ => node.gap.or_else(|| {
                        let w = node.style.gap.width.to_i32_pixels();
                        if w > 0 {
                            Some(w)
                        } else {
                            None
                        }
                    }),
                },
            };

            let flow_padding = node.padding.or_else(|| {
                let top = node.style.padding.top.to_i32_pixels();
                let left = node.style.padding.left.to_i32_pixels();
                if top > 0 {
                    Some(top)
                } else if left > 0 {
                    Some(left)
                } else {
                    None
                }
            });

            if let Some(gap) = flow_gap {
                let _ = self.set_container_gap(id, gap);
            }
            if let Some(pad) = flow_padding {
                let _ = self.set_container_padding(id, pad);
            }
        }

        // Synchronize explicit Node layout fields into node.style
        if let Some(align) = node.align_self {
            node.style.align_self = Some(align);
        }
        if let Some(mw) = node.min_width {
            node.style.min_size.width = Dimension::length(mw);
        }
        if let Some(mw) = node.max_width {
            node.style.max_size.width = Dimension::length(mw);
        }
        if let Some(mh) = node.min_height {
            node.style.min_size.height = Dimension::length(mh);
        }
        if let Some(mh) = node.max_height {
            node.style.max_size.height = Dimension::length(mh);
        }
        if let Some(shrink) = node.flex_shrink {
            node.style.flex_shrink = shrink;
        }
        if let Some(basis) = node.flex_basis {
            node.style.flex_basis = basis;
        }

        // Forward minimum sizes to backend/Ui layout engine
        if node.min_width.is_some() || node.min_height.is_some() {
            let min_w = node
                .min_width
                .map(|w| w.max(0.0).round() as i32)
                .unwrap_or(0);
            let min_h = node
                .min_height
                .map(|h| h.max(0.0).round() as i32)
                .unwrap_or(0);
            let _ = self.set_min_size(id, min_w, min_h);
        }

        // Apply layout style
        let _ = self.set_layout_style(id, node.style.clone());

        // Asymmetric padding: if the layout style specified asymmetric sides on an
        // auto-sized container, mirror the full rect to GTK flow padding as well.
        let auto_sized = node.style.size.width.is_auto() && node.style.size.height.is_auto();
        #[cfg(feature = "widgets-containers")]
        let is_flow_container = matches!(node.kind, WidgetKind::Container | WidgetKind::GroupBox);
        #[cfg(not(feature = "widgets-containers"))]
        let is_flow_container = matches!(node.kind, WidgetKind::Container);
        if auto_sized && is_flow_container {
            let style = &node.style;
            let padding = [
                style.padding.top.to_i32_pixels(),
                style.padding.right.to_i32_pixels(),
                style.padding.bottom.to_i32_pixels(),
                style.padding.left.to_i32_pixels(),
            ];
            let is_asymmetric =
                padding[0] != padding[1] || padding[0] != padding[2] || padding[0] != padding[3];
            if is_asymmetric && padding != [0; 4] {
                let _ = self.backend_mut().apply_flow_padding(id, padding);
            }
        }

        for child_node in &mut node.children {
            let child_id = self.render(child_node)?;
            self.attach(id, child_id)?;
        }
        Ok(id)
    }
}

#[cfg(feature = "widgets-text")]
pub struct TextArea;
#[cfg(feature = "widgets-text")]
impl TextArea {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::TextArea).text(text)
    }
}

#[cfg(feature = "widgets-pickers")]
pub struct FileChooserDialog;
#[cfg(feature = "widgets-pickers")]
impl FileChooserDialog {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::FileChooserDialog).text(text)
    }
}

#[cfg(feature = "widgets-text")]
pub struct TextInput;
#[cfg(feature = "widgets-text")]
impl TextInput {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::TextInput).text(text)
    }
}

#[cfg(feature = "widgets-choice")]
pub struct Checkbox;
#[cfg(feature = "widgets-choice")]
impl Checkbox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::Checkbox).text(text)
    }
}

#[cfg(feature = "widgets-choice")]
pub struct RadioButton;
#[cfg(feature = "widgets-choice")]
impl RadioButton {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::RadioButton).text(text)
    }
}

#[cfg(feature = "widgets-range")]
pub struct Slider;
#[cfg(feature = "widgets-range")]
impl Slider {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Slider)
    }
}

#[cfg(feature = "widgets-range")]
pub struct SpinBox;
#[cfg(feature = "widgets-range")]
impl SpinBox {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::SpinBox)
    }
}

#[cfg(feature = "widgets-containers")]
pub struct Separator;
#[cfg(feature = "widgets-containers")]
impl Separator {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Separator)
    }
}

#[cfg(feature = "widgets-containers")]
pub struct GroupBox;
#[cfg(feature = "widgets-containers")]
impl GroupBox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::GroupBox).text(text)
    }
}

#[cfg(feature = "widgets-containers")]
pub struct Tabs;
#[cfg(feature = "widgets-containers")]
impl Tabs {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Tabs)
    }
}

#[cfg(feature = "widgets-media")]
pub struct Image;
#[cfg(feature = "widgets-media")]
impl Image {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::Image)
    }
}

#[cfg(feature = "widgets-pickers")]
pub struct DatePicker;
#[cfg(feature = "widgets-pickers")]
impl DatePicker {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::DatePicker)
    }
}

#[cfg(feature = "widgets-text")]
pub struct LinkLabel;
#[cfg(feature = "widgets-text")]
impl LinkLabel {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::LinkLabel).text(text)
    }
}

#[cfg(feature = "widgets-data")]
pub struct ListView;
#[cfg(feature = "widgets-data")]
impl ListView {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::ListView)
    }
}

#[cfg(feature = "widgets-data")]
pub struct TreeView;
#[cfg(feature = "widgets-data")]
impl TreeView {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::TreeView)
    }
}

#[cfg(feature = "widgets-containers")]
pub struct SplitPane;
#[cfg(feature = "widgets-containers")]
impl SplitPane {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::SplitPane)
    }

    pub fn with_ratio(ratio: u8) -> Node<'static> {
        Node::new(WidgetKind::SplitPane).split_ratio(ratio)
    }
}

#[cfg(feature = "widgets-containers")]
pub struct AlertDialog;
#[cfg(feature = "widgets-containers")]
impl AlertDialog {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::AlertDialog).text(text)
    }
}

#[cfg(feature = "widgets-canvas")]
pub struct VulkanCanvas;
#[cfg(feature = "widgets-canvas")]
impl VulkanCanvas {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::VulkanCanvas)
    }
}

#[cfg(feature = "widgets-canvas")]
pub struct GpuCanvas;
#[cfg(feature = "widgets-canvas")]
impl GpuCanvas {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::GpuCanvas)
    }
}

#[cfg(feature = "widgets-choice")]
pub struct ComboBox;
#[cfg(feature = "widgets-choice")]
impl ComboBox {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::ComboBox).text(text)
    }
}

#[cfg(feature = "widgets-choice")]
pub struct MultiSelect;
#[cfg(feature = "widgets-choice")]
impl MultiSelect {
    pub fn new<'a>(text: impl Into<String>) -> Node<'a> {
        Node::new(WidgetKind::MultiSelect).text(text)
    }
}

#[cfg(feature = "widgets-range")]
pub struct ProgressBar;
#[cfg(feature = "widgets-range")]
impl ProgressBar {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::ProgressBar)
    }
}

#[cfg(feature = "widgets-data")]
pub struct DataList;
#[cfg(feature = "widgets-data")]
impl DataList {
    pub fn new() -> Node<'static> {
        Node::new(WidgetKind::DataList)
    }
}

#[cfg(feature = "widgets-data")]
pub struct DataGrid;
#[cfg(feature = "widgets-data")]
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
/// Any node may carry an optional parenthesized attribute group right after
/// its id. Attributes are applied through the ordinary `Ui::set_*` calls and
/// map one-to-one onto them:
///
/// - `size: (width, height)` — [`Ui::set_size`]
/// - `tooltip: "<literal>"` — [`Ui::set_tooltip`]
/// - `enabled: <bool expr>` — [`Ui::set_enabled`]
/// - `checked: <bool expr>` — [`Ui::set_checked`] (checkbox / radio button)
/// - `value: <i32 expr>` — [`Ui::set_value`] (slider / spin box / progress bar)
/// - `direction: horizontal` or `direction: vertical` —
///   [`Ui::set_container_direction`] (container / group box / split pane)
/// - `gap: <i32 expr>` — [`Ui::set_container_gap`] (container / group box);
///   uniform spacing between flow children in logical pixels
/// - `padding: <i32 expr>` — [`Ui::set_container_padding`] (container /
///   group box); uniform inset between the container edges and its children
/// - `bg: <color expr>` — [`Ui::set_background_color`]
///
/// A setter that rejects the widget kind panics with a `ui!: <attribute>`
/// message, the same way an unknown kind does: a wrong attribute is a
/// programming error, not a runtime condition. `gap`/`padding` are uniform
/// flow-container spacing; in dynamic trees, [`Node::gap`] and [`Node::padding`]
/// forward flow spacing to backend container properties while configuring flexbox
/// layout styles.
///
/// # `ui!` versus `Node`
///
/// `ui!` builds a *static* tree once — the widgets an app always has — and
/// binds their ids for later updates and event matching. [`Node`] with
/// `DeclarativeUi::render` is the *dynamic* path: it re-renders a tree that
/// can vary per call and carries flexbox style (gap, padding, growth,
/// wrapping). Use `ui!` for the app skeleton and `Node` for content that
/// depends on runtime data.
///
/// ```
/// use native_gui_mock::MockBackend;
/// use native_gui_core::{Color, Ui, WidgetKind};
///
/// let mut ui = Ui::new(MockBackend::default());
///
/// native_gui_core::ui! { ui =>
///     window root: "Demo" => {
///         label greeting: "Hello",
///         button go: "Click",
///         container form: {
///             text_input name: "Ada",
///             progress_bar progress,
///         },
///         label status (tooltip: "Shows progress", size: (240, 24)): "Ready",
///         container panel (direction: horizontal, gap: 6, padding: 10, bg: Color::rgb(24, 28, 34)): {
///             slider zoom (value: 7),
///         },
///     }
/// }
///
/// assert_eq!(ui.widget_count(), 9);
/// assert_eq!(ui.widget(go).and_then(|spec| spec.text.as_deref()), Some("Click"));
/// assert_eq!(ui.widget(progress).and_then(|spec| spec.parent), Some(form));
/// assert_eq!(ui.widget(status).and_then(|spec| spec.tooltip.as_deref()), Some("Shows progress"));
/// assert_eq!(ui.widget(zoom).and_then(|spec| spec.value), Some(7));
/// assert_eq!(ui.widget(panel).and_then(|spec| spec.container_gap), Some(6));
/// assert_eq!(ui.widget(panel).and_then(|spec| spec.container_padding), Some(10));
/// # let _ = (root, greeting, name, panel);
/// ```
#[macro_export]
macro_rules! ui {
    ( $ui:expr => window $root:ident ( $($attrs:tt)* ) : $title:expr => { $($children:tt)* } ) => {
        let $root = $ui
            .create($crate::WidgetKind::Window, Some($title))
            .expect("ui!: create Window");
        $crate::__native_gui_ui_attrs!($ui, $root, $($attrs)*,);
        $crate::__native_gui_ui_children!($ui, $root, $($children)*);
    };
    ( $ui:expr => window $root:ident : $title:expr => { $($children:tt)* } ) => {
        let $root = $ui
            .create($crate::WidgetKind::Window, Some($title))
            .expect("ui!: create Window");
        $crate::__native_gui_ui_children!($ui, $root, $($children)*);
    };
}

/// Internal recursion for [`ui!`]; not part of the public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_ui_children {
    // Nothing left (empty list or a trailing comma).
    ( $ui:expr, $parent:ident ) => {};
    ( $ui:expr, $parent:ident, ) => {};
    // Consume the comma between two children.
    ( $ui:expr, $parent:ident, , $($rest:tt)* ) => {
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Leaf widgets with literal text and an attribute group.
    ( $ui:expr, $parent:ident, label $name:ident ( $($attrs:tt)* ) : $text:literal $($rest:tt)* ) => {
        $crate::__native_gui_ui_leaf!($ui, $parent, Label, $name, $text, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, button $name:ident ( $($attrs:tt)* ) : $text:literal $($rest:tt)* ) => {
        $crate::__native_gui_ui_leaf!($ui, $parent, Button, $name, $text, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, checkbox $name:ident ( $($attrs:tt)* ) : $text:literal $($rest:tt)* ) => {
        $crate::__native_gui_ui_leaf!($ui, $parent, Checkbox, $name, $text, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_input $name:ident ( $($attrs:tt)* ) : $text:literal $($rest:tt)* ) => {
        $crate::__native_gui_ui_leaf!($ui, $parent, TextInput, $name, $text, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_area $name:ident ( $($attrs:tt)* ) : $text:literal $($rest:tt)* ) => {
        $crate::__native_gui_ui_leaf!($ui, $parent, TextArea, $name, $text, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Textless leaf widgets with an attribute group.
    ( $ui:expr, $parent:ident, progress_bar $name:ident ( $($attrs:tt)* ) $($rest:tt)* ) => {
        $crate::__native_gui_ui_plain_leaf!($ui, $parent, ProgressBar, $name, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, slider $name:ident ( $($attrs:tt)* ) $($rest:tt)* ) => {
        $crate::__native_gui_ui_plain_leaf!($ui, $parent, Slider, $name, $($attrs)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Leaf widgets with literal text.
    ( $ui:expr, $parent:ident, label $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Label, Some($text))
            .expect("ui!: create Label");
        $ui.attach($parent, $name).expect("ui!: attach Label");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, button $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Button, Some($text))
            .expect("ui!: create Button");
        $ui.attach($parent, $name).expect("ui!: attach Button");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, checkbox $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Checkbox, Some($text))
            .expect("ui!: create Checkbox");
        $ui.attach($parent, $name).expect("ui!: attach Checkbox");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_input $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::TextInput, Some($text))
            .expect("ui!: create TextInput");
        $ui.attach($parent, $name).expect("ui!: attach TextInput");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, text_area $name:ident : $text:literal $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::TextArea, Some($text))
            .expect("ui!: create TextArea");
        $ui.attach($parent, $name).expect("ui!: attach TextArea");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Leaf widgets without text.
    ( $ui:expr, $parent:ident, progress_bar $name:ident $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::ProgressBar, None)
            .expect("ui!: create ProgressBar");
        $ui.attach($parent, $name).expect("ui!: attach ProgressBar");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    ( $ui:expr, $parent:ident, slider $name:ident $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Slider, None)
            .expect("ui!: create Slider");
        $ui.attach($parent, $name).expect("ui!: attach Slider");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Containers with an attribute group recurse into their children first.
    ( $ui:expr, $parent:ident, container $name:ident ( $($attrs:tt)* ) : { $($children:tt)* } $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Container, None)
            .expect("ui!: create Container");
        $ui.attach($parent, $name).expect("ui!: attach Container");
        $crate::__native_gui_ui_attrs!($ui, $name, $($attrs)*,);
        $crate::__native_gui_ui_children!($ui, $name, $($children)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Containers recurse into their own children first.
    ( $ui:expr, $parent:ident, container $name:ident : { $($children:tt)* } $($rest:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::Container, None)
            .expect("ui!: create Container");
        $ui.attach($parent, $name).expect("ui!: attach Container");
        $crate::__native_gui_ui_children!($ui, $name, $($children)*);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Escape hatch with an attribute group.
    ( $ui:expr, $parent:ident, any $name:ident ( $($attrs:tt)* ) : [ $kind:expr ] $($rest:tt)* ) => {
        let $name = $ui
            .create($kind, None)
            .expect("ui!: create widget");
        $ui.attach($parent, $name).expect("ui!: attach widget");
        $crate::__native_gui_ui_attrs!($ui, $name, $($attrs)*,);
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
    // Escape hatch: any widget kind without text.
    ( $ui:expr, $parent:ident, any $name:ident : [ $kind:expr ] $($rest:tt)* ) => {
        let $name = $ui
            .create($kind, None)
            .expect("ui!: create widget");
        $ui.attach($parent, $name).expect("ui!: attach widget");
        $crate::__native_gui_ui_children!($ui, $parent, $($rest)*);
    };
}

/// Internal helper for [`ui!`]: creates one leaf with literal text, attaches
/// it, and applies its attribute group. Not part of the public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_ui_leaf {
    ( $ui:expr, $parent:ident, $kind:ident, $name:ident, $text:expr, $($attrs:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::$kind, Some($text))
            .expect(concat!("ui!: create ", stringify!($kind)));
        $ui.attach($parent, $name)
            .expect(concat!("ui!: attach ", stringify!($kind)));
        $crate::__native_gui_ui_attrs!($ui, $name, $($attrs)*,);
    };
}

/// Internal helper for [`ui!`]: creates one textless leaf, attaches it, and
/// applies its attribute group. Not part of the public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_ui_plain_leaf {
    ( $ui:expr, $parent:ident, $kind:ident, $name:ident, $($attrs:tt)* ) => {
        let $name = $ui
            .create($crate::WidgetKind::$kind, None)
            .expect(concat!("ui!: create ", stringify!($kind)));
        $ui.attach($parent, $name)
            .expect(concat!("ui!: attach ", stringify!($kind)));
        $crate::__native_gui_ui_attrs!($ui, $name, $($attrs)*,);
    };
}

/// Internal attribute application for [`ui!`] nodes; not part of the public
/// API. Consumes a comma-separated attribute list in any order; a trailing
/// comma is optional.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_ui_attrs {
    ( $ui:expr, $name:ident, ) => {};
    // Consume the separator between two attributes (also a trailing comma).
    ( $ui:expr, $name:ident, , $($rest:tt)* ) => {
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, size: ( $width:expr, $height:expr ) $($rest:tt)* ) => {
        $ui.set_size($name, $width, $height).expect("ui!: size");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, tooltip: $text:literal , $($rest:tt)* ) => {
        $ui.set_tooltip($name, $text).expect("ui!: tooltip");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, enabled: $enabled:expr , $($rest:tt)* ) => {
        $ui.set_enabled($name, $enabled).expect("ui!: enabled");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, checked: $checked:expr , $($rest:tt)* ) => {
        $ui.set_checked($name, $checked).expect("ui!: checked");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, value: $value:expr , $($rest:tt)* ) => {
        $ui.set_value($name, $value).expect("ui!: value");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, direction: horizontal , $($rest:tt)* ) => {
        $ui.set_container_direction($name, $crate::ContainerDirection::Horizontal)
            .expect("ui!: direction");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, direction: vertical , $($rest:tt)* ) => {
        $ui.set_container_direction($name, $crate::ContainerDirection::Vertical)
            .expect("ui!: direction");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, gap: $gap:expr , $($rest:tt)* ) => {
        $ui.set_container_gap($name, $gap).expect("ui!: gap");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, padding: $padding:expr , $($rest:tt)* ) => {
        $ui.set_container_padding($name, $padding)
            .expect("ui!: padding");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
    ( $ui:expr, $name:ident, bg: $color:expr , $($rest:tt)* ) => {
        $ui.set_background_color($name, $color).expect("ui!: bg");
        $crate::__native_gui_ui_attrs!($ui, $name, $($rest)*);
    };
}

/// Builds, populates, and attaches a window menu bar from a terse block.
///
/// Submenus and items are declared with ids that become ordinary `MenuId` /
/// `MenuItemId` values in the caller's scope, so `Ui::on_menu_item_selected`
/// and event matching work exactly as with the imperative calls.
///
/// Grammar:
/// - `menu! { <ui> => <window-id>: ...entries... }` — attaches the bar to the
///   window; the bar id stays internal (`__native_gui_menu_bar`).
/// - `menu! { <ui> => <window-id> as <bar-id>: ...entries... }` — also binds
///   the bar id (for example to reuse it through `Ui::attach_context_menu`).
/// - Submenu: `<id> "<label>" { ...items... }`, comma-separated; a trailing
///   comma is allowed.
/// - Item: `<id> "<label>"` or `<id> "<label>" @ "<shortcut>"`; the
///   shortcut registers exactly like [`Ui::add_menu_item_with_shortcut`].
///
/// ```
/// use native_gui_mock::MockBackend;
/// use native_gui_core::Ui;
///
/// let mut ui = Ui::new(MockBackend::default());
///
/// native_gui_core::ui! { ui => window root: "Menus" => { label body: "hi", } }
/// native_gui_core::menu! { ui => root:
///     file "File" {
///         new "New" @ "Ctrl+N",
///         quit "Quit" @ "Ctrl+Q",
///     },
///     help "Help" {
///         about "About",
///     },
/// }
///
/// assert_eq!(ui.backend().menus.get(&file).map(Vec::len), Some(2));
/// assert_eq!(ui.backend().menu_shortcuts.get(&new).map(String::as_str), Some("Ctrl+N"));
/// # let _ = (root, quit, help, about);
/// ```
#[macro_export]
macro_rules! menu {
    ( $ui:expr => $window:ident as $bar:ident : $($entries:tt)* ) => {
        let $bar = $ui.create_menu().expect("menu!: create menu bar");
        $crate::__native_gui_menu_entries!($ui, $bar, $($entries)*);
        $ui.attach_menu_to_window($window, $bar)
            .expect("menu!: attach menu bar to window");
    };
    ( $ui:expr => $window:ident : $($entries:tt)* ) => {
        let __native_gui_menu_bar = $ui.create_menu().expect("menu!: create menu bar");
        $crate::__native_gui_menu_entries!($ui, __native_gui_menu_bar, $($entries)*);
        $ui.attach_menu_to_window($window, __native_gui_menu_bar)
            .expect("menu!: attach menu bar to window");
    };
}

/// Internal recursion for [`menu!`]: one submenu per entry. Not part of the
/// public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_menu_entries {
    ( $ui:expr, $bar:ident, ) => {};
    ( $ui:expr, $bar:ident, , $($rest:tt)* ) => {
        $crate::__native_gui_menu_entries!($ui, $bar, $($rest)*);
    };
    ( $ui:expr, $bar:ident, $submenu:ident $label:literal { $($items:tt)* } $($rest:tt)* ) => {
        let $submenu = $ui
            .add_submenu($bar, $label)
            .expect("menu!: add submenu");
        $crate::__native_gui_menu_items!($ui, $submenu, $($items)*);
        $crate::__native_gui_menu_entries!($ui, $bar, $($rest)*);
    };
}

/// Internal recursion for [`menu!`]: one item per entry, with an optional
/// `@ "shortcut"`. Not part of the public API.
#[doc(hidden)]
#[macro_export]
macro_rules! __native_gui_menu_items {
    ( $ui:expr, $menu:ident, ) => {};
    ( $ui:expr, $menu:ident, , $($rest:tt)* ) => {
        $crate::__native_gui_menu_items!($ui, $menu, $($rest)*);
    };
    ( $ui:expr, $menu:ident, $item:ident $label:literal @ $shortcut:literal $($rest:tt)* ) => {
        let $item = $ui
            .add_menu_item_with_shortcut($menu, $label, Some($shortcut))
            .expect("menu!: add menu item");
        $crate::__native_gui_menu_items!($ui, $menu, $($rest)*);
    };
    ( $ui:expr, $menu:ident, $item:ident $label:literal $($rest:tt)* ) => {
        let $item = $ui
            .add_menu_item($menu, $label)
            .expect("menu!: add menu item");
        $crate::__native_gui_menu_items!($ui, $menu, $($rest)*);
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarative_window_size_reaches_backend_before_show() {
        let mut ui = Ui::new(crate::test_support::MockBackend::default());
        let mut node = Window::new("Sized").size(1100.4, 760.6);
        let window = ui.render(&mut node).unwrap();
        assert_eq!(ui.widget(window).unwrap().size, Some((1100, 761)));
        assert_eq!(ui.backend().created[&window].size, Some((1100, 761)));
        assert_eq!(ui.backend().size_writes[&window], 1);
        assert!(ui.backend().shown.is_empty());
        ui.show(window).unwrap();
        assert!(ui.backend().shown.contains(&window));
    }

    #[test]
    fn declarative_window_invalid_length_does_not_create_widgets() {
        for invalid in [0.0, -1.0, 0.1, f32::NAN, f32::INFINITY, i32::MAX as f32] {
            for (width, height) in [(invalid, 760.0), (1100.0, invalid)] {
                let mut ui = Ui::new(crate::test_support::MockBackend::default());
                let mut output = WidgetId(999);
                let mut node = Window::new("Invalid")
                    .size(width, height)
                    .bind_id(&mut output);
                assert!(matches!(
                    ui.render(&mut node),
                    Err(crate::GuiError::Backend(_))
                ));
                assert_eq!(ui.widget_count(), 0);
                assert!(ui.backend().created.is_empty());
                drop(node);
                assert_eq!(output, WidgetId(999));
            }
        }
    }

    #[test]
    fn declarative_window_relative_sizes_and_child_lengths_keep_layout_semantics() {
        let mut ui = Ui::new(crate::test_support::MockBackend::default());
        let mut child = WidgetId(0);
        let mut node =
            Window::new("Auto").child(Label::new("Child").size(80.0, 20.0).bind_id(&mut child));
        let window = ui.render(&mut node).unwrap();
        assert_eq!(ui.widget(window).unwrap().size, None);
        assert_eq!(ui.widget(child).unwrap().size, None);
        assert!(ui.backend().size_writes.is_empty());

        let mut relative = Window::new("Relative").percent_size(0.8, 0.8);
        let relative_window = ui.render(&mut relative).unwrap();
        assert_eq!(ui.widget(relative_window).unwrap().size, None);
        assert!(ui.backend().size_writes.is_empty());

        let mut mixed = Window::new("Mixed");
        mixed.style.size.width = Dimension::length(1100.0);
        let mixed_window = ui.render(&mut mixed).unwrap();
        assert_eq!(ui.widget(mixed_window).unwrap().size, None);
        assert!(ui.backend().size_writes.is_empty());
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn declarative_container_stretches_nested_rows_across_their_parent() {
        let mut ui = Ui::new(crate::test_support::MockBackend::default());
        let mut column_id = WidgetId(0);
        let mut row_id = WidgetId(0);
        let mut button_id = WidgetId(0);
        let mut grid_id = WidgetId(0);
        let mut node = Window::new("Nested layout").size(400.0, 300.0).child(
            Container::vertical()
                .flex_grow(1.0)
                .bind_id(&mut column_id)
                .child(
                    Container::horizontal()
                        .min_height(30.0)
                        .bind_id(&mut row_id)
                        .child(Button::new("Open").size(80.0, 30.0).bind_id(&mut button_id)),
                )
                .child(DataGrid::new().flex_grow(1.0).bind_id(&mut grid_id)),
        );
        let window = ui.render(&mut node).unwrap();
        ui.set_layout_root(window).unwrap();
        ui.compute_layout(window, 400.0, 300.0).unwrap();

        let column = ui.layout_rect(column_id).unwrap();
        let row = ui.layout_rect(row_id).unwrap();
        let button = ui.layout_rect(button_id).unwrap();
        let grid = ui.layout_rect(grid_id).unwrap();
        assert_eq!(column.width, 400.0);
        assert_eq!(row.width, column.width);
        assert_eq!(row.height, 30.0);
        assert_eq!(button.width, 80.0);
        assert!(grid.y >= row.y + row.height, "row={row:?}, grid={grid:?}");
        assert_eq!(
            ui.layout_style(column_id).unwrap().align_items,
            Some(AlignItems::Stretch)
        );
    }

    /// Every `WidgetKind` must be constructible through a declarative builder.
    #[test]
    fn every_widget_kind_has_a_builder() {
        let built = vec![
            Window::new("").kind,
            Container::vertical().kind,
            Label::new("").kind,
            Button::new("").kind,
            #[cfg(feature = "widgets-choice")]
            Checkbox::new("").kind,
            #[cfg(feature = "widgets-choice")]
            RadioButton::new("").kind,
            #[cfg(feature = "widgets-range")]
            Slider::new().kind,
            #[cfg(feature = "widgets-range")]
            SpinBox::new().kind,
            #[cfg(feature = "widgets-containers")]
            Separator::new().kind,
            #[cfg(feature = "widgets-containers")]
            GroupBox::new("").kind,
            #[cfg(feature = "widgets-containers")]
            Tabs::new().kind,
            #[cfg(feature = "widgets-media")]
            Image::new().kind,
            #[cfg(feature = "widgets-pickers")]
            DatePicker::new().kind,
            #[cfg(feature = "widgets-text")]
            LinkLabel::new("").kind,
            #[cfg(feature = "widgets-data")]
            ListView::new().kind,
            #[cfg(feature = "widgets-data")]
            TreeView::new().kind,
            #[cfg(feature = "widgets-containers")]
            SplitPane::new().kind,
            #[cfg(feature = "widgets-pickers")]
            FileChooserDialog::new("").kind,
            #[cfg(feature = "widgets-containers")]
            AlertDialog::new("").kind,
            #[cfg(feature = "widgets-text")]
            TextInput::new("").kind,
            #[cfg(feature = "widgets-text")]
            TextArea::new("").kind,
            #[cfg(feature = "widgets-canvas")]
            VulkanCanvas::new().kind,
            #[cfg(feature = "widgets-canvas")]
            GpuCanvas::new().kind,
            #[cfg(feature = "widgets-choice")]
            ComboBox::new("").kind,
            #[cfg(feature = "widgets-range")]
            ProgressBar::new().kind,
            #[cfg(feature = "widgets-data")]
            DataList::new().kind,
            #[cfg(feature = "widgets-data")]
            DataGrid::new().kind,
        ];

        let all = vec![
            WidgetKind::Window,
            WidgetKind::Container,
            WidgetKind::Label,
            WidgetKind::Button,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton,
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs,
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker,
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel,
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView,
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::GpuCanvas,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox,
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList,
            #[cfg(feature = "widgets-data")]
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
    #[cfg(feature = "widgets-text")]
    #[test]
    fn text_area_builder_uses_text_area_kind() {
        assert_eq!(TextArea::new("").kind, WidgetKind::TextArea);
    }

    #[cfg(all(feature = "widgets-text", feature = "widgets-range"))]
    #[test]
    fn ui_macro_builds_attaches_and_binds_a_tree() {
        use crate::test_support::MockBackend;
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
    #[cfg(all(feature = "widgets-containers", feature = "widgets-choice"))]
    fn ui_macro_supports_generic_kinds_and_empty_containers() {
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root: "Demo" => {
                any sep: [WidgetKind::Separator],
                any label: [WidgetKind::Label],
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
            ui.widget(label).map(|spec| spec.kind),
            Some(WidgetKind::Label)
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

    /// Per-node attribute groups apply through the `Ui::set_*` calls.
    #[test]
    fn ui_macro_applies_attribute_groups() {
        use crate::test_support::MockBackend;
        use crate::{Color, ContainerDirection, Ui};

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root (size: (900, 600)): "Attr demo" => {
                label greeting (tooltip: "Tip", size: (120, 24)): "Hello",
                button go (enabled: false): "Click",
                checkbox flag (checked: true): "Flag",
                progress_bar load (value: 40),
                container row (direction: horizontal, gap: 6, padding: 10, bg: Color::rgb(20, 30, 40)): {
                    slider zoom (value: 7),
                },
                any badge (size: (10, 10), tooltip: "pinned"): [WidgetKind::Label],
            }
        }

        assert_eq!(ui.widget(root).and_then(|spec| spec.size), Some((900, 600)));
        assert_eq!(
            ui.widget(greeting).and_then(|spec| spec.tooltip.as_deref()),
            Some("Tip")
        );
        assert_eq!(
            ui.widget(greeting).and_then(|spec| spec.size),
            Some((120, 24))
        );
        assert_eq!(ui.widget(go).and_then(|spec| spec.enabled), Some(false));
        assert_eq!(ui.widget(flag).and_then(|spec| spec.checked), Some(true));
        assert_eq!(ui.widget(load).and_then(|spec| spec.value), Some(40));
        assert_eq!(
            ui.widget(row).and_then(|spec| spec.container_direction),
            Some(ContainerDirection::Horizontal)
        );
        assert_eq!(
            ui.widget(row).and_then(|spec| spec.background_color),
            Some(Color::rgb(20, 30, 40))
        );
        assert_eq!(ui.widget(row).and_then(|spec| spec.container_gap), Some(6));
        assert_eq!(
            ui.widget(row).and_then(|spec| spec.container_padding),
            Some(10)
        );
        assert_eq!(ui.widget(zoom).and_then(|spec| spec.value), Some(7));
        assert_eq!(
            ui.widget(badge).and_then(|spec| spec.tooltip.as_deref()),
            Some("pinned")
        );
        // Attribute groups do not disturb tree wiring.
        assert_eq!(ui.widget(zoom).and_then(|spec| spec.parent), Some(row));
        assert_eq!(ui.widget(load).and_then(|spec| spec.parent), Some(root));
    }

    /// `gap`/`padding` clamp negatives to zero through the shared
    /// setters, so a macro-authored tree cannot smuggle in invalid spacing.
    #[test]
    fn ui_macro_gap_and_padding_clamp_negatives() {
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root: "Clamp" => {
                container row (gap: -4, padding: -9): {
                    label body: "Body",
                },
            }
        }

        assert_eq!(ui.widget(row).and_then(|spec| spec.container_gap), Some(0));
        assert_eq!(
            ui.widget(row).and_then(|spec| spec.container_padding),
            Some(0)
        );
    }

    /// A single attribute needs no trailing comma; several need only
    /// the separators between them.
    #[test]
    fn ui_macro_accepts_optional_trailing_comma_in_attributes() {
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui =>
            window root: "Attr demo" => {
                label one (tooltip: "single"): "One",
                label two (size: (80, 20), tooltip: "pair"): "Two",
            }
        }

        assert_eq!(
            ui.widget(one).and_then(|spec| spec.tooltip.as_deref()),
            Some("single")
        );
        assert_eq!(ui.widget(two).and_then(|spec| spec.size), Some((80, 20)));
        assert_eq!(
            ui.widget(two).and_then(|spec| spec.tooltip.as_deref()),
            Some("pair")
        );
    }

    /// `menu!` builds the submenu/item structure, registers
    /// shortcuts, attaches the bar, and binds ids the event loop can match.
    #[test]
    fn menu_macro_builds_attaches_and_binds_menu_ids() {
        use crate::test_support::MockBackend;
        use crate::{MenuItemId, Ui, UiEvent};

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui => window root: "Menus" => { label _body: "hi", } }
        crate::menu! { ui => root:
            file "File" {
                new "New" @ "Ctrl+N",
                open "Open",
            },
            edit "Edit" {
                _copy "Copy",
            },
        }

        // Structure: two submenus on the bar, each with its own items.
        let menus = &ui.backend().menus;
        assert_eq!(menus.get(&file).map(Vec::len), Some(2));
        assert_eq!(menus.get(&edit).map(Vec::len), Some(1));
        assert_eq!(
            menus.get(&file).map(|items| items[0]),
            Some(MenuItemId(new.0))
        );
        // Only the `@`-annotated item carries an accelerator.
        assert_eq!(
            ui.backend().menu_shortcuts.get(&new).map(String::as_str),
            Some("Ctrl+N")
        );
        assert_eq!(ui.backend().menu_shortcuts.get(&open), None);

        // Bound ids round-trip through the ordinary event loop.
        ui.backend_mut().push_event(UiEvent::MenuItemSelected {
            menu_id: file,
            item_id: new,
        });
        let mut seen = false;
        let dispatched = ui
            .dispatch_events(|event| {
                if let UiEvent::MenuItemSelected { menu_id, item_id } = event {
                    seen = menu_id == file && item_id == new;
                }
            })
            .expect("dispatch should succeed");
        assert!(
            dispatched == 1 && seen,
            "menu! ids match the dispatched event"
        );
    }

    /// The `as` form also binds the bar so it can double as a context
    /// menu.
    #[test]
    fn menu_macro_binds_the_bar_when_named() {
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        crate::ui! { ui => window root: "Menus" => { label body: "hi", } }
        crate::menu! { ui => root as bar:
            _file "File" {
                _new "New",
            },
        }

        ui.attach_context_menu(body, bar)
            .expect("named bar can be reused as a context menu");
        assert_eq!(ui.backend().context_menus.get(&body), Some(&bar));
    }

    #[test]
    fn flex_wrap_reflows_children_on_resize() {
        use crate::layout::FlexWrap;
        use crate::test_support::MockBackend;
        use crate::Ui;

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
        use crate::layout::{AlignItems, JustifyContent};
        use crate::test_support::MockBackend;
        use crate::Ui;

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

    /// Declarative Node `.padding()` and `.gap()` must be forwarded to
    /// backend container properties (`Ui::set_container_padding` / `Ui::set_container_gap`),
    /// aligning with the GTK flow container layout contract and Mock/Win32 specs.
    #[test]
    #[cfg(feature = "widgets-containers")]
    fn declarative_node_forwards_gap_and_padding_to_backend_container_properties() {
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let mut col_id = WidgetId(0);
        let mut row_id = WidgetId(0);
        let mut group_id = WidgetId(0);
        let mut plain_id = WidgetId(0);
        let mut zero_id = WidgetId(0);

        let mut app = Window::new("Spacing Test").child(
            Container::vertical()
                .bind_id(&mut col_id)
                .padding(12.0)
                .gap(8.0, 8.0)
                .child(
                    Container::horizontal()
                        .bind_id(&mut row_id)
                        .padding(6.0)
                        .gap(14.0, 4.0)
                        .child(Label::new("Item")),
                )
                .child(
                    GroupBox::new("Settings")
                        .bind_id(&mut group_id)
                        .padding(10.0)
                        .gap(5.0, 5.0)
                        .child(Button::new("Save")),
                )
                .child(Container::vertical().bind_id(&mut plain_id))
                .child(
                    Container::vertical()
                        .bind_id(&mut zero_id)
                        .padding(0.0)
                        .gap(0.0, 0.0),
                ),
        );

        let _ = ui
            .render(&mut app)
            .expect("render declarative spacing tree");

        // Vertical container forwards padding and vertical gap.
        assert_eq!(
            ui.widget(col_id).and_then(|spec| spec.container_padding),
            Some(12),
            "declarative Node .padding() forwards to spec container_padding"
        );
        assert_eq!(
            ui.widget(col_id).and_then(|spec| spec.container_gap),
            Some(8),
            "declarative Node .gap() forwards to spec container_gap"
        );

        // Horizontal container forwards horizontal gap.
        assert_eq!(
            ui.widget(row_id).and_then(|spec| spec.container_padding),
            Some(6)
        );
        assert_eq!(
            ui.widget(row_id).and_then(|spec| spec.container_gap),
            Some(14)
        );

        // GroupBox forwards both properties.
        assert_eq!(
            ui.widget(group_id).and_then(|spec| spec.container_padding),
            Some(10)
        );
        assert_eq!(
            ui.widget(group_id).and_then(|spec| spec.container_gap),
            Some(5)
        );

        // Containers without explicit spacing keep None (historical defaults).
        assert_eq!(
            ui.widget(plain_id).and_then(|spec| spec.container_padding),
            None
        );
        assert_eq!(
            ui.widget(plain_id).and_then(|spec| spec.container_gap),
            None
        );

        // Explicit 0 spacing forwards Some(0).
        assert_eq!(
            ui.widget(zero_id).and_then(|spec| spec.container_padding),
            Some(0)
        );
        assert_eq!(
            ui.widget(zero_id).and_then(|spec| spec.container_gap),
            Some(0)
        );
    }

    /// Changing `flex_direction` after `.gap(w, h)` updates the main-axis
    /// flow gap forwarded to backend container properties.
    #[test]
    fn declarative_node_flex_direction_updates_flow_gap() {
        use crate::layout::FlexDirection;
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let mut col_id = WidgetId(0);
        let mut row_id = WidgetId(0);

        let mut app = Window::new("Direction Gap").child(
            Node::new(WidgetKind::Container)
                .gap(10.0, 20.0)
                .flex_direction(FlexDirection::Column)
                .bind_id(&mut col_id)
                .child(
                    Node::new(WidgetKind::Container)
                        .gap(10.0, 20.0)
                        .flex_direction(FlexDirection::Row)
                        .bind_id(&mut row_id),
                ),
        );

        let _ = ui.render(&mut app).expect("render direction gap tree");

        assert_eq!(
            ui.widget(col_id).and_then(|spec| spec.container_gap),
            Some(20),
            "column flex_direction uses height gap (20)"
        );
        assert_eq!(
            ui.widget(row_id).and_then(|spec| spec.container_gap),
            Some(10),
            "row flex_direction uses width gap (10)"
        );
    }

    /// `align_self`, `flex_shrink`, and `flex_basis` roundtrip into layout style.
    #[test]
    fn declarative_node_align_self_and_flex_properties_roundtrip() {
        use crate::layout::{AlignSelf, Dimension};
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let mut child_id = WidgetId(0);

        let mut app = Window::new("Flex Child Test").child(
            Container::horizontal().child(
                Button::new("Target")
                    .bind_id(&mut child_id)
                    .align_self(AlignSelf::END)
                    .flex_shrink(0.25)
                    .flex_basis(Dimension::length(80.0)),
            ),
        );

        let _ = ui.render(&mut app).expect("render flex child tree");

        let style = ui.layout_style(child_id).expect("layout style exists");

        assert_eq!(
            style.align_self,
            Some(AlignSelf::END),
            "align_self is applied to layout style"
        );
        assert_eq!(
            style.flex_shrink, 0.25,
            "flex_shrink is applied to layout style"
        );
        assert_eq!(
            style.flex_basis,
            Dimension::length(80.0),
            "flex_basis is applied to layout style"
        );
    }

    /// `min_width`, `max_width`, `min_height`, and `max_height` configure layout
    /// styles and forward minimums to `Ui::set_min_size`.
    #[test]
    fn declarative_node_min_max_size_and_set_min_size_forwarding() {
        use crate::layout::Dimension;
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let mut child1_id = WidgetId(0);
        let mut child2_id = WidgetId(0);

        let mut app = Window::new("Size Bounds Test").child(
            Container::vertical()
                .child(
                    Label::new("Item 1")
                        .bind_id(&mut child1_id)
                        .min_width(120.0)
                        .min_height(60.0)
                        .max_width(300.0)
                        .max_height(200.0),
                )
                .child(
                    Label::new("Item 2")
                        .bind_id(&mut child2_id)
                        .min_size(80.0, 40.0)
                        .max_size(250.0, 150.0),
                ),
        );

        let _ = ui.render(&mut app).expect("render size bounds tree");

        // Forwarding to Ui minimums
        assert_eq!(
            ui.min_size(child1_id),
            Ok((120, 60)),
            "child1 min size forwarded to Ui::set_min_size"
        );
        assert_eq!(
            ui.min_size(child2_id),
            Ok((80, 40)),
            "child2 min size forwarded to Ui::set_min_size"
        );

        // Verification on layout style for child 1
        let s1 = ui.layout_style(child1_id).expect("s1 exists");
        assert_eq!(s1.min_size.width, Dimension::length(120.0));
        assert_eq!(s1.min_size.height, Dimension::length(60.0));
        assert_eq!(s1.max_size.width, Dimension::length(300.0));
        assert_eq!(s1.max_size.height, Dimension::length(200.0));

        // Verification on layout style for child 2
        let s2 = ui.layout_style(child2_id).expect("s2 exists");
        assert_eq!(s2.min_size.width, Dimension::length(80.0));
        assert_eq!(s2.min_size.height, Dimension::length(40.0));
        assert_eq!(s2.max_size.width, Dimension::length(250.0));
        assert_eq!(s2.max_size.height, Dimension::length(150.0));
    }

    /// `Spacer` and `Grid` helpers construct valid layout nodes, and expanding spacers
    /// distribute free space like `wxSizer::AddStretchSpacer`.
    #[test]
    fn declarative_spacer_and_grid_helpers() {
        use crate::layout::{Dimension, Display};
        use crate::test_support::MockBackend;
        use crate::Ui;

        // Static node construction assertions
        let stretch = Spacer::new();
        assert_eq!(stretch.kind, WidgetKind::Container);
        assert_eq!(stretch.style.flex_grow, 1.0);
        assert!(stretch.children.is_empty());

        let node_spacer = Node::spacer();
        assert_eq!(node_spacer.kind, WidgetKind::Container);
        assert_eq!(node_spacer.style.flex_grow, 1.0);

        let fixed_spacer = Spacer::fixed(50.0, 20.0);
        assert_eq!(fixed_spacer.kind, WidgetKind::Container);
        assert_eq!(fixed_spacer.style.size.width, Dimension::length(50.0));
        assert_eq!(fixed_spacer.style.size.height, Dimension::length(20.0));

        let grid_node = Grid::new();
        assert_eq!(grid_node.kind, WidgetKind::Container);
        assert_eq!(grid_node.style.display, Display::Grid);

        let container_grid = Container::grid();
        assert_eq!(container_grid.kind, WidgetKind::Container);
        assert_eq!(container_grid.style.display, Display::Grid);

        let n_grid = Node::grid();
        assert_eq!(n_grid.kind, WidgetKind::Container);
        assert_eq!(n_grid.style.display, Display::Grid);

        // Layout expansion test: stretch spacer pushes second button to right edge
        let mut ui = Ui::new(MockBackend::default());
        let mut left_btn = WidgetId(0);
        let mut right_btn = WidgetId(0);

        let mut app = Window::new("Spacer Layout").child(
            Container::horizontal()
                .size(400.0, 50.0)
                .child(Button::new("Left").size(50.0, 30.0).bind_id(&mut left_btn))
                .child(Spacer::new())
                .child(
                    Button::new("Right")
                        .size(50.0, 30.0)
                        .bind_id(&mut right_btn),
                ),
        );

        let root = ui.render(&mut app).expect("render spacer tree");
        drop(app);
        ui.compute_layout(root, 400.0, 50.0)
            .expect("compute layout");

        let left_pos = ui
            .widget(left_btn)
            .and_then(|w| w.position)
            .expect("left pos");
        let right_pos = ui
            .widget(right_btn)
            .and_then(|w| w.position)
            .expect("right pos");

        assert_eq!(left_pos.0, 0, "left button starts at 0");
        assert!(
            right_pos.0 >= 350,
            "stretch spacer pushed right button to container end: right_x={}",
            right_pos.0
        );
    }

    /// `align_self` overrides container alignment on the cross axis.
    #[test]
    fn declarative_align_self_positions_child_on_cross_axis() {
        use crate::layout::AlignSelf;
        use crate::test_support::MockBackend;
        use crate::Ui;

        let mut ui = Ui::new(MockBackend::default());
        let mut top_id = WidgetId(0);
        let mut bottom_id = WidgetId(0);

        let mut app = Window::new("Cross Axis Align").child(
            Container::horizontal()
                .size(300.0, 100.0)
                .child(
                    Label::new("Top")
                        .size(60.0, 20.0)
                        .align_self(AlignSelf::START)
                        .bind_id(&mut top_id),
                )
                .child(
                    Label::new("Bottom")
                        .size(60.0, 20.0)
                        .align_self(AlignSelf::END)
                        .bind_id(&mut bottom_id),
                ),
        );

        let root = ui.render(&mut app).expect("render cross axis tree");
        drop(app);
        ui.compute_layout(root, 300.0, 100.0)
            .expect("compute layout");

        let top_pos = ui.widget(top_id).and_then(|w| w.position).expect("top pos");
        let bottom_pos = ui
            .widget(bottom_id)
            .and_then(|w| w.position)
            .expect("bottom pos");

        assert_eq!(top_pos.1, 0, "align_self: START places widget at top (y=0)");
        assert_eq!(
            bottom_pos.1, 80,
            "align_self: END places widget at bottom (y=100-20=80)"
        );
    }
}
