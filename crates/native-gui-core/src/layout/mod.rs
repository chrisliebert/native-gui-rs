//! Native GUI owned layout types, geometry, and style specification (B-1084 / B-1080).
//!
//! Provides backend-agnostic layout structures that decouple the public API
//! and application authoring from external layout solvers like Taffy.
//!
//! # Architecture
//!
//! - [`Style`]: Full 24-field layout style configuration (flexbox, grid, sizing, insets).
//! - [`Size`], [`Rect`], [`Point`], [`LayoutRect`]: Coordinate and geometry abstractions.
//! - [`Dimension`], [`LengthPercentage`], [`LengthPercentageAuto`]: Layout sizing units.
//! - [`Display`], [`Position`], [`FlexDirection`], [`FlexWrap`], [`AlignItems`],
//!   [`AlignSelf`], [`AlignContent`], [`JustifyContent`]: Layout flow enums.
//! - [`AvailableSpace`]: Space constraints for intrinsic measurement.
//!
//! Temporary conversion traits ([`From`], [`TryFrom`]) bridge owned types to Taffy
//! internals during the phased migration (B-1084 -> B-1100).

use crate::error::{GuiError, GuiResult};

pub mod box_sizing;
pub mod flex;
pub mod grid;
pub mod tree;

pub use box_sizing::{
    apply_relative_offset, compute_box_sizing, resolve_absolute_position, resolve_box_constraints,
    resolve_dimension, resolve_inset, resolve_margin, resolve_padding, BoxConstraints,
    BoxDimensions, Measurer, TextMeasurementCache, MAX_LAYOUT_DEPTH, STRICT_TOLERANCE_PX,
};
pub use flex::{compute_flex, compute_multi_line_flex, compute_single_line_flex, FlexItem};
pub use grid::compute_grid;
pub use tree::{
    AvailableSpaceKey, CachedLayout, LayoutCacheKey, LayoutMetrics, LayoutNode, LayoutNodeId,
    LayoutTree,
};


/// Selection between layout calculation engines (B-1095 / B-1080).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LayoutEngine {
    /// Pinned external Taffy solver (default during phased migration).
    #[default]
    Taffy,
    /// Repository-owned native-GUI layout engine.
    Owned,
}

impl LayoutEngine {
    /// Determines the layout engine from the `NATIVE_GUI_LAYOUT_ENGINE` environment variable,
    /// falling back to the default (`Taffy`).
    pub fn from_env() -> Self {
        if let Ok(val) = std::env::var("NATIVE_GUI_LAYOUT_ENGINE") {
            if val.eq_ignore_ascii_case("owned") {
                return Self::Owned;
            }
        }
        Self::Taffy
    }
}

/// Available space passed to intrinsic measurement passes.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AvailableSpace {
    /// Definite available space in logical pixels.
    Definite(f32),
    /// Min-content sizing constraint.
    MinContent,
    /// Max-content sizing constraint.
    MaxContent,
}

impl AvailableSpace {
    /// Returns true if this available space is a definite dimension.
    pub fn is_definite(&self) -> bool {
        matches!(self, Self::Definite(_))
    }

    /// Converts to an optional definite length.
    pub fn into_option(self) -> Option<f32> {
        match self {
            Self::Definite(val) => Some(val),
            _ => None,
        }
    }
}

/// A 2D size with width and height components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Size<T> {
    pub width: T,
    pub height: T,
}

impl<T> Size<T> {
    /// Creates a new `Size` with given width and height.
    pub const fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}

impl<T: Copy> Size<T> {
    /// Creates a new `Size` with both dimensions set to the same value.
    pub fn all(value: T) -> Self {
        Self {
            width: value,
            height: value,
        }
    }
}

impl Size<Dimension> {
    /// Creates a size where both width and height are `Auto`.
    pub fn auto() -> Self {
        Self {
            width: Dimension::Auto,
            height: Dimension::Auto,
        }
    }

    /// Creates a size with explicit length in logical pixels.
    pub fn from_lengths(width: f32, height: f32) -> Self {
        Self {
            width: Dimension::Length(width),
            height: Dimension::Length(height),
        }
    }
}

impl Size<LengthPercentage> {
    /// Creates a zero size `(0.0, 0.0)`.
    pub fn zero() -> Self {
        Self {
            width: LengthPercentage::Length(0.0),
            height: LengthPercentage::Length(0.0),
        }
    }
}

impl Size<f32> {
    /// Creates a zero size.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };
}

/// A 2D point with x and y coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point<T> {
    pub x: T,
    pub y: T,
}

impl<T> Point<T> {
    /// Creates a new `Point`.
    pub const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }
}

impl Point<f32> {
    /// Creates a point at `(0.0, 0.0)`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
}

/// A four-sided rect used for insets (padding, margin, inset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rect<T> {
    pub left: T,
    pub right: T,
    pub top: T,
    pub bottom: T,
}

impl<T> Rect<T> {
    /// Creates a new `Rect` with four explicit edges.
    pub const fn new(left: T, right: T, top: T, bottom: T) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }
}

impl<T: Copy> Rect<T> {
    /// Sets all four edges to the same value.
    pub fn all(value: T) -> Self {
        Self {
            left: value,
            right: value,
            top: value,
            bottom: value,
        }
    }

    /// Sets symmetric vertical and horizontal insets.
    pub fn symmetric(vertical: T, horizontal: T) -> Self {
        Self {
            left: horizontal,
            right: horizontal,
            top: vertical,
            bottom: vertical,
        }
    }
}

impl Rect<LengthPercentage> {
    /// Creates a zero rect with all edges at `Length(0.0)`.
    pub fn zero() -> Self {
        Self::all(LengthPercentage::Length(0.0))
    }
}

impl Rect<LengthPercentageAuto> {
    /// Creates a zero rect with all edges at `Length(0.0)`.
    pub fn zero() -> Self {
        Self::all(LengthPercentageAuto::Length(0.0))
    }

    /// Creates an auto rect with all edges at `Auto`.
    pub fn auto() -> Self {
        Self::all(LengthPercentageAuto::Auto)
    }
}

/// Computed layout rectangle in parent-local logical coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    /// Creates a new layout rectangle.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a zero-sized layout rectangle at `(0.0, 0.0)`.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Returns the top-left position.
    pub fn location(&self) -> Point<f32> {
        Point::new(self.x, self.y)
    }

    /// Returns the size.
    pub fn size(&self) -> Size<f32> {
        Size::new(self.width, self.height)
    }
}

/// Sizing dimension supporting auto, explicit length, or percentage.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Dimension {
    Auto,
    Length(f32),
    Percent(f32),
}

impl Dimension {
    /// Returns `Dimension::Auto`.
    pub const fn auto() -> Self {
        Self::Auto
    }

    /// Returns `Dimension::Length(px)`.
    pub const fn length(px: f32) -> Self {
        Self::Length(px)
    }

    /// Returns `Dimension::Percent(pct)` where `pct = 1.0` is 100%.
    pub const fn percent(pct: f32) -> Self {
        Self::Percent(pct)
    }

    /// Returns true if this dimension is `Auto`.
    pub fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Returns true if this dimension is an explicit `Length`.
    pub fn is_length(&self) -> bool {
        matches!(self, Self::Length(_))
    }

    /// Returns true if this dimension is a `Percent`.
    pub fn is_percent(&self) -> bool {
        matches!(self, Self::Percent(_))
    }

    /// Validates numeric values are finite.
    pub fn validate(&self) -> GuiResult<()> {
        match self {
            Self::Auto => Ok(()),
            Self::Length(v) | Self::Percent(v) => {
                if !v.is_finite() {
                    Err(GuiError::InvalidNumericInput)
                } else if *self == Self::Length(*v) && *v < 0.0 {
                    Err(GuiError::InvalidLayoutGeometry)
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl Default for Dimension {
    fn default() -> Self {
        Self::Auto
    }
}

/// Inset dimension supporting explicit length or percentage.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LengthPercentage {
    Length(f32),
    Percent(f32),
}

impl LengthPercentage {
    /// Returns `LengthPercentage::Length(px)`.
    pub const fn length(px: f32) -> Self {
        Self::Length(px)
    }

    /// Returns `LengthPercentage::Percent(pct)`.
    pub const fn percent(pct: f32) -> Self {
        Self::Percent(pct)
    }

    /// Returns true if this inset is an explicit `Length`.
    pub fn is_length(&self) -> bool {
        matches!(self, Self::Length(_))
    }

    /// Returns true if this inset is a `Percent`.
    pub fn is_percent(&self) -> bool {
        matches!(self, Self::Percent(_))
    }

    /// Returns the length in rounded integer pixels if this is an explicit `Length`, or 0 otherwise.
    pub fn to_i32_pixels(&self) -> i32 {
        match self {
            Self::Length(px) => px.max(0.0).round() as i32,
            _ => 0,
        }
    }

    /// Validates numeric values are finite and non-negative.
    pub fn validate(&self) -> GuiResult<()> {
        match self {
            Self::Length(v) | Self::Percent(v) => {
                if !v.is_finite() {
                    Err(GuiError::InvalidNumericInput)
                } else if *v < 0.0 {
                    Err(GuiError::InvalidLayoutGeometry)
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl Default for LengthPercentage {
    fn default() -> Self {
        Self::Length(0.0)
    }
}

/// Inset dimension supporting auto, length, or percentage.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum LengthPercentageAuto {
    Auto,
    Length(f32),
    Percent(f32),
}

impl LengthPercentageAuto {
    /// Returns `LengthPercentageAuto::Auto`.
    pub const fn auto() -> Self {
        Self::Auto
    }

    /// Returns `LengthPercentageAuto::Length(px)`.
    pub const fn length(px: f32) -> Self {
        Self::Length(px)
    }

    /// Returns `LengthPercentageAuto::Percent(pct)`.
    pub const fn percent(pct: f32) -> Self {
        Self::Percent(pct)
    }

    /// Returns true if this inset is `Auto`.
    pub fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Returns true if this inset is an explicit `Length`.
    pub fn is_length(&self) -> bool {
        matches!(self, Self::Length(_))
    }

    /// Returns true if this inset is a `Percent`.
    pub fn is_percent(&self) -> bool {
        matches!(self, Self::Percent(_))
    }

    /// Returns the length in rounded integer pixels if this is an explicit `Length`, or 0 otherwise.
    pub fn to_i32_pixels(&self) -> i32 {
        match self {
            Self::Length(px) => px.max(0.0).round() as i32,
            _ => 0,
        }
    }

    /// Validates numeric values are finite. (Margins may be negative where intentional).
    pub fn validate(&self) -> GuiResult<()> {
        match self {
            Self::Auto => Ok(()),
            Self::Length(v) | Self::Percent(v) => {
                if !v.is_finite() {
                    Err(GuiError::InvalidNumericInput)
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl Default for LengthPercentageAuto {
    fn default() -> Self {
        Self::Auto
    }
}

/// Container display mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Display {
    #[default]
    Flex,
    Grid,
    None,
}

/// Item positioning mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Position {
    #[default]
    Relative,
    Absolute,
}

/// Direction of primary layout axis for flex containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

impl FlexDirection {
    pub const ROW: Self = Self::Row;
    pub const COLUMN: Self = Self::Column;
    pub const ROW_REVERSE: Self = Self::RowReverse;
    pub const COLUMN_REVERSE: Self = Self::ColumnReverse;
}

/// Wrapping behavior along the flex axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

impl FlexWrap {
    pub const NO_WRAP: Self = Self::NoWrap;
    pub const WRAP: Self = Self::Wrap;
    pub const WRAP_REVERSE: Self = Self::WrapReverse;
}

/// Cross-axis alignment for items in flex or grid lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AlignItems {
    Start,
    End,
    Center,
    Baseline,
    Stretch,
}

impl AlignItems {
    pub const START: Self = Self::Start;
    pub const END: Self = Self::End;
    pub const CENTER: Self = Self::Center;
    pub const BASELINE: Self = Self::Baseline;
    pub const STRETCH: Self = Self::Stretch;
}

/// Cross-axis alignment override for individual items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AlignSelf {
    Start,
    End,
    Center,
    Baseline,
    Stretch,
}

impl AlignSelf {
    pub const START: Self = Self::Start;
    pub const END: Self = Self::End;
    pub const CENTER: Self = Self::Center;
    pub const BASELINE: Self = Self::Baseline;
    pub const STRETCH: Self = Self::Stretch;
}

/// Cross-axis distribution of wrapped flex lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AlignContent {
    Start,
    End,
    Center,
    Stretch,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl AlignContent {
    pub const START: Self = Self::Start;
    pub const END: Self = Self::End;
    pub const CENTER: Self = Self::Center;
    pub const STRETCH: Self = Self::Stretch;
    pub const SPACE_BETWEEN: Self = Self::SpaceBetween;
    pub const SPACE_AROUND: Self = Self::SpaceAround;
    pub const SPACE_EVENLY: Self = Self::SpaceEvenly;
}

/// Main-axis distribution of items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum JustifyContent {
    Start,
    End,
    Center,
    Stretch,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl JustifyContent {
    pub const START: Self = Self::Start;
    pub const END: Self = Self::End;
    pub const CENTER: Self = Self::Center;
    pub const STRETCH: Self = Self::Stretch;
    pub const SPACE_BETWEEN: Self = Self::SpaceBetween;
    pub const SPACE_AROUND: Self = Self::SpaceAround;
    pub const SPACE_EVENLY: Self = Self::SpaceEvenly;
}

/// Grid auto flow direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GridAutoFlow {
    #[default]
    Row,
    Column,
}

/// Grid track sizing function (B-1094).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TrackSizingFunction {
    Fixed(f32),
    Percent(f32),
    Flex(f32),
    Auto,
    MinMax(Box<TrackSizingFunction>, Box<TrackSizingFunction>),
}

/// Grid item coordinate placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GridPlacement {
    pub start: i16,
    pub span: u16,
}

impl GridPlacement {
    /// Creates a placement with 1-based start line and span count.
    pub const fn new(start: i16, span: u16) -> Self {
        Self { start, span }
    }
}

/// Complete layout style specification (B-1084 / B-1082).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Style {
    pub display: Display,
    pub position: Position,
    pub size: Size<Dimension>,
    pub min_size: Size<Dimension>,
    pub max_size: Size<Dimension>,
    pub aspect_ratio: Option<f32>,
    pub padding: Rect<LengthPercentage>,
    pub margin: Rect<LengthPercentageAuto>,
    pub inset: Rect<LengthPercentageAuto>,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Dimension,
    pub gap: Size<LengthPercentage>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,
    pub justify_items: Option<AlignItems>,
    pub justify_self: Option<AlignSelf>,
    pub align_content: Option<AlignContent>,
    pub justify_content: Option<JustifyContent>,
    pub grid_template_rows: Vec<TrackSizingFunction>,
    pub grid_template_columns: Vec<TrackSizingFunction>,
    pub grid_auto_rows: Vec<TrackSizingFunction>,
    pub grid_auto_columns: Vec<TrackSizingFunction>,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_row: GridPlacement,
    pub grid_column: GridPlacement,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            display: Display::Flex,
            position: Position::Relative,
            size: Size::auto(),
            min_size: Size::auto(),
            max_size: Size::auto(),
            aspect_ratio: None,
            padding: Rect::<LengthPercentage>::zero(),
            margin: Rect::<LengthPercentageAuto>::zero(),
            inset: Rect::auto(),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Dimension::Auto,
            gap: Size::zero(),
            align_items: None,
            align_self: None,
            justify_items: None,
            justify_self: None,
            align_content: None,
            justify_content: None,
            grid_template_rows: Vec::new(),
            grid_template_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_row: GridPlacement::default(),
            grid_column: GridPlacement::default(),
        }
    }
}

impl Style {
    /// Validates all numeric constraints and properties.
    pub fn validate(&self) -> GuiResult<()> {
        if let Some(ratio) = self.aspect_ratio {
            if !ratio.is_finite() || ratio <= 0.0 {
                return Err(GuiError::InvalidNumericInput);
            }
        }
        if !self.flex_grow.is_finite() || self.flex_grow < 0.0 {
            return Err(GuiError::InvalidNumericInput);
        }
        if !self.flex_shrink.is_finite() || self.flex_shrink < 0.0 {
            return Err(GuiError::InvalidNumericInput);
        }

        self.size.width.validate()?;
        self.size.height.validate()?;
        self.min_size.width.validate()?;
        self.min_size.height.validate()?;
        self.max_size.width.validate()?;
        self.max_size.height.validate()?;

        self.padding.left.validate()?;
        self.padding.right.validate()?;
        self.padding.top.validate()?;
        self.padding.bottom.validate()?;

        self.gap.width.validate()?;
        self.gap.height.validate()?;

        self.margin.left.validate()?;
        self.margin.right.validate()?;
        self.margin.top.validate()?;
        self.margin.bottom.validate()?;

        self.inset.left.validate()?;
        self.inset.right.validate()?;
        self.inset.top.validate()?;
        self.inset.bottom.validate()?;

        self.flex_basis.validate()?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Temporary Taffy Bridge Converters (B-1084 -> scheduled removal in B-1100)
// ---------------------------------------------------------------------------

impl From<AvailableSpace> for taffy::style::AvailableSpace {
    fn from(val: AvailableSpace) -> Self {
        match val {
            AvailableSpace::Definite(px) => taffy::style::AvailableSpace::Definite(px),
            AvailableSpace::MinContent => taffy::style::AvailableSpace::MinContent,
            AvailableSpace::MaxContent => taffy::style::AvailableSpace::MaxContent,
        }
    }
}

impl From<taffy::style::AvailableSpace> for AvailableSpace {
    fn from(val: taffy::style::AvailableSpace) -> Self {
        match val {
            taffy::style::AvailableSpace::Definite(px) => AvailableSpace::Definite(px),
            taffy::style::AvailableSpace::MinContent => AvailableSpace::MinContent,
            taffy::style::AvailableSpace::MaxContent => AvailableSpace::MaxContent,
        }
    }
}

impl<T, U> From<Size<T>> for taffy::geometry::Size<U>
where
    T: Into<U>,
{
    fn from(val: Size<T>) -> Self {
        taffy::geometry::Size {
            width: val.width.into(),
            height: val.height.into(),
        }
    }
}

impl<T, U> From<taffy::geometry::Size<T>> for Size<U>
where
    T: Into<U>,
{
    fn from(val: taffy::geometry::Size<T>) -> Self {
        Size {
            width: val.width.into(),
            height: val.height.into(),
        }
    }
}

impl<T, U> From<Point<T>> for taffy::geometry::Point<U>
where
    T: Into<U>,
{
    fn from(val: Point<T>) -> Self {
        taffy::geometry::Point {
            x: val.x.into(),
            y: val.y.into(),
        }
    }
}

impl<T, U> From<taffy::geometry::Point<T>> for Point<U>
where
    T: Into<U>,
{
    fn from(val: taffy::geometry::Point<T>) -> Self {
        Point {
            x: val.x.into(),
            y: val.y.into(),
        }
    }
}

impl<T, U> From<Rect<T>> for taffy::geometry::Rect<U>
where
    T: Into<U>,
{
    fn from(val: Rect<T>) -> Self {
        taffy::geometry::Rect {
            left: val.left.into(),
            right: val.right.into(),
            top: val.top.into(),
            bottom: val.bottom.into(),
        }
    }
}

impl<T, U> From<taffy::geometry::Rect<T>> for Rect<U>
where
    T: Into<U>,
{
    fn from(val: taffy::geometry::Rect<T>) -> Self {
        Rect {
            left: val.left.into(),
            right: val.right.into(),
            top: val.top.into(),
            bottom: val.bottom.into(),
        }
    }
}

impl From<Dimension> for taffy::style::Dimension {
    fn from(val: Dimension) -> Self {
        match val {
            Dimension::Auto => taffy::style::Dimension::auto(),
            Dimension::Length(px) => taffy::style::Dimension::length(px),
            Dimension::Percent(pct) => taffy::style::Dimension::percent(pct),
        }
    }
}

impl From<taffy::style::Dimension> for Dimension {
    fn from(val: taffy::style::Dimension) -> Self {
        match val.expand() {
            taffy::style::ExpandedDimension::Auto => Dimension::Auto,
            taffy::style::ExpandedDimension::Length(px) => Dimension::Length(px),
            taffy::style::ExpandedDimension::Percent(pct) => Dimension::Percent(pct),
            _ => Dimension::Auto,
        }
    }
}

impl From<LengthPercentage> for taffy::style::LengthPercentage {
    fn from(val: LengthPercentage) -> Self {
        match val {
            LengthPercentage::Length(px) => taffy::style::LengthPercentage::length(px),
            LengthPercentage::Percent(pct) => taffy::style::LengthPercentage::percent(pct),
        }
    }
}

impl From<taffy::style::LengthPercentage> for LengthPercentage {
    fn from(val: taffy::style::LengthPercentage) -> Self {
        match val.expand() {
            taffy::style::ExpandedLengthPercentage::Length(px) => LengthPercentage::Length(px),
            taffy::style::ExpandedLengthPercentage::Percent(pct) => LengthPercentage::Percent(pct),
            #[allow(unreachable_patterns)]
            _ => LengthPercentage::Length(0.0),
        }
    }
}

impl From<LengthPercentageAuto> for taffy::style::LengthPercentageAuto {
    fn from(val: LengthPercentageAuto) -> Self {
        match val {
            LengthPercentageAuto::Auto => taffy::style::LengthPercentageAuto::auto(),
            LengthPercentageAuto::Length(px) => taffy::style::LengthPercentageAuto::length(px),
            LengthPercentageAuto::Percent(pct) => taffy::style::LengthPercentageAuto::percent(pct),
        }
    }
}

impl From<taffy::style::LengthPercentageAuto> for LengthPercentageAuto {
    fn from(val: taffy::style::LengthPercentageAuto) -> Self {
        match val.expand() {
            taffy::style::ExpandedLengthPercentageAuto::Auto => LengthPercentageAuto::Auto,
            taffy::style::ExpandedLengthPercentageAuto::Length(px) => LengthPercentageAuto::Length(px),
            taffy::style::ExpandedLengthPercentageAuto::Percent(pct) => LengthPercentageAuto::Percent(pct),
            #[allow(unreachable_patterns)]
            _ => LengthPercentageAuto::Auto,
        }
    }
}

impl From<Display> for taffy::style::Display {
    fn from(val: Display) -> Self {
        match val {
            Display::Flex => taffy::style::Display::Flex,
            Display::Grid => taffy::style::Display::Grid,
            Display::None => taffy::style::Display::None,
        }
    }
}

impl TryFrom<taffy::style::Display> for Display {
    type Error = GuiError;

    fn try_from(val: taffy::style::Display) -> Result<Self, Self::Error> {
        match val {
            taffy::style::Display::Flex => Ok(Display::Flex),
            taffy::style::Display::Grid => Ok(Display::Grid),
            taffy::style::Display::None => Ok(Display::None),
            #[allow(unreachable_patterns)]
            _ => Err(GuiError::UnsupportedLayoutMode("block")),
        }
    }
}

impl From<Position> for taffy::style::Position {
    fn from(val: Position) -> Self {
        match val {
            Position::Relative => taffy::style::Position::Relative,
            Position::Absolute => taffy::style::Position::Absolute,
        }
    }
}

impl From<taffy::style::Position> for Position {
    fn from(val: taffy::style::Position) -> Self {
        match val {
            taffy::style::Position::Relative => Position::Relative,
            taffy::style::Position::Absolute => Position::Absolute,
        }
    }
}

impl From<FlexDirection> for taffy::style::FlexDirection {
    fn from(val: FlexDirection) -> Self {
        match val {
            FlexDirection::Row => taffy::style::FlexDirection::Row,
            FlexDirection::Column => taffy::style::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::style::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::style::FlexDirection::ColumnReverse,
        }
    }
}

impl From<taffy::style::FlexDirection> for FlexDirection {
    fn from(val: taffy::style::FlexDirection) -> Self {
        match val {
            taffy::style::FlexDirection::Row => FlexDirection::Row,
            taffy::style::FlexDirection::Column => FlexDirection::Column,
            taffy::style::FlexDirection::RowReverse => FlexDirection::RowReverse,
            taffy::style::FlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
        }
    }
}

impl From<FlexWrap> for taffy::style::FlexWrap {
    fn from(val: FlexWrap) -> Self {
        match val {
            FlexWrap::NoWrap => taffy::style::FlexWrap::NoWrap,
            FlexWrap::Wrap => taffy::style::FlexWrap::Wrap,
            FlexWrap::WrapReverse => taffy::style::FlexWrap::WrapReverse,
        }
    }
}

impl From<taffy::style::FlexWrap> for FlexWrap {
    fn from(val: taffy::style::FlexWrap) -> Self {
        match val {
            taffy::style::FlexWrap::NoWrap => FlexWrap::NoWrap,
            taffy::style::FlexWrap::Wrap => FlexWrap::Wrap,
            taffy::style::FlexWrap::WrapReverse => FlexWrap::WrapReverse,
        }
    }
}

impl From<Dimension> for taffy::style::LengthPercentageAuto {
    fn from(val: Dimension) -> Self {
        match val {
            Dimension::Auto => taffy::style::LengthPercentageAuto::auto(),
            Dimension::Length(px) => taffy::style::LengthPercentageAuto::length(px),
            Dimension::Percent(pct) => taffy::style::LengthPercentageAuto::percent(pct),
        }
    }
}

impl From<taffy::style::LengthPercentageAuto> for Dimension {
    fn from(val: taffy::style::LengthPercentageAuto) -> Self {
        match val.expand() {
            taffy::style::ExpandedLengthPercentageAuto::Auto => Dimension::Auto,
            taffy::style::ExpandedLengthPercentageAuto::Length(px) => Dimension::Length(px),
            taffy::style::ExpandedLengthPercentageAuto::Percent(pct) => Dimension::Percent(pct),
            #[allow(unreachable_patterns)]
            _ => Dimension::Auto,
        }
    }
}

impl From<AlignItems> for taffy::style::AlignItems {
    fn from(val: AlignItems) -> Self {
        match val {
            AlignItems::Start => taffy::style::AlignItems::START,
            AlignItems::End => taffy::style::AlignItems::END,
            AlignItems::Center => taffy::style::AlignItems::CENTER,
            AlignItems::Baseline => taffy::style::AlignItems::BASELINE,
            AlignItems::Stretch => taffy::style::AlignItems::STRETCH,
        }
    }
}

impl From<taffy::style::AlignItems> for AlignItems {
    fn from(val: taffy::style::AlignItems) -> Self {
        match val.keyword {
            taffy::style::AlignItemsKeyword::Start
            | taffy::style::AlignItemsKeyword::FlexStart
            | taffy::style::AlignItemsKeyword::SelfStart => AlignItems::Start,
            taffy::style::AlignItemsKeyword::End
            | taffy::style::AlignItemsKeyword::FlexEnd
            | taffy::style::AlignItemsKeyword::SelfEnd => AlignItems::End,
            taffy::style::AlignItemsKeyword::Center => AlignItems::Center,
            taffy::style::AlignItemsKeyword::Baseline => AlignItems::Baseline,
            taffy::style::AlignItemsKeyword::Stretch => AlignItems::Stretch,
        }
    }
}

impl From<AlignSelf> for taffy::style::AlignSelf {
    fn from(val: AlignSelf) -> Self {
        match val {
            AlignSelf::Start => taffy::style::AlignSelf::START,
            AlignSelf::End => taffy::style::AlignSelf::END,
            AlignSelf::Center => taffy::style::AlignSelf::CENTER,
            AlignSelf::Baseline => taffy::style::AlignSelf::BASELINE,
            AlignSelf::Stretch => taffy::style::AlignSelf::STRETCH,
        }
    }
}

impl From<taffy::style::AlignSelf> for AlignSelf {
    fn from(val: taffy::style::AlignSelf) -> Self {
        match val.keyword {
            taffy::style::AlignItemsKeyword::Start
            | taffy::style::AlignItemsKeyword::FlexStart
            | taffy::style::AlignItemsKeyword::SelfStart => AlignSelf::Start,
            taffy::style::AlignItemsKeyword::End
            | taffy::style::AlignItemsKeyword::FlexEnd
            | taffy::style::AlignItemsKeyword::SelfEnd => AlignSelf::End,
            taffy::style::AlignItemsKeyword::Center => AlignSelf::Center,
            taffy::style::AlignItemsKeyword::Baseline => AlignSelf::Baseline,
            taffy::style::AlignItemsKeyword::Stretch => AlignSelf::Stretch,
        }
    }
}

impl From<AlignContent> for taffy::style::AlignContent {
    fn from(val: AlignContent) -> Self {
        match val {
            AlignContent::Start => taffy::style::AlignContent::START,
            AlignContent::End => taffy::style::AlignContent::END,
            AlignContent::Center => taffy::style::AlignContent::CENTER,
            AlignContent::Stretch => taffy::style::AlignContent::STRETCH,
            AlignContent::SpaceBetween => taffy::style::AlignContent::SPACE_BETWEEN,
            AlignContent::SpaceAround => taffy::style::AlignContent::SPACE_AROUND,
            AlignContent::SpaceEvenly => taffy::style::AlignContent::SPACE_EVENLY,
        }
    }
}

impl From<taffy::style::AlignContent> for AlignContent {
    fn from(val: taffy::style::AlignContent) -> Self {
        match val.keyword {
            taffy::style::AlignContentKeyword::Start
            | taffy::style::AlignContentKeyword::FlexStart => AlignContent::Start,
            taffy::style::AlignContentKeyword::End
            | taffy::style::AlignContentKeyword::FlexEnd => AlignContent::End,
            taffy::style::AlignContentKeyword::Center => AlignContent::Center,
            taffy::style::AlignContentKeyword::Stretch => AlignContent::Stretch,
            taffy::style::AlignContentKeyword::SpaceBetween => AlignContent::SpaceBetween,
            taffy::style::AlignContentKeyword::SpaceAround => AlignContent::SpaceAround,
            taffy::style::AlignContentKeyword::SpaceEvenly => AlignContent::SpaceEvenly,
        }
    }
}

impl From<JustifyContent> for taffy::style::JustifyContent {
    fn from(val: JustifyContent) -> Self {
        match val {
            JustifyContent::Start => taffy::style::JustifyContent::START,
            JustifyContent::End => taffy::style::JustifyContent::END,
            JustifyContent::Center => taffy::style::JustifyContent::CENTER,
            JustifyContent::Stretch => taffy::style::JustifyContent::STRETCH,
            JustifyContent::SpaceBetween => taffy::style::JustifyContent::SPACE_BETWEEN,
            JustifyContent::SpaceAround => taffy::style::JustifyContent::SPACE_AROUND,
            JustifyContent::SpaceEvenly => taffy::style::JustifyContent::SPACE_EVENLY,
        }
    }
}

impl From<taffy::style::JustifyContent> for JustifyContent {
    fn from(val: taffy::style::JustifyContent) -> Self {
        match val.keyword {
            taffy::style::AlignContentKeyword::Start
            | taffy::style::AlignContentKeyword::FlexStart => JustifyContent::Start,
            taffy::style::AlignContentKeyword::End
            | taffy::style::AlignContentKeyword::FlexEnd => JustifyContent::End,
            taffy::style::AlignContentKeyword::Center => JustifyContent::Center,
            taffy::style::AlignContentKeyword::Stretch => JustifyContent::Stretch,
            taffy::style::AlignContentKeyword::SpaceBetween => JustifyContent::SpaceBetween,
            taffy::style::AlignContentKeyword::SpaceAround => JustifyContent::SpaceAround,
            taffy::style::AlignContentKeyword::SpaceEvenly => JustifyContent::SpaceEvenly,
        }
    }
}

impl From<&Style> for taffy::style::Style {
    fn from(s: &Style) -> Self {
        taffy::style::Style {
            display: s.display.into(),
            position: s.position.into(),
            size: s.size.into(),
            min_size: s.min_size.into(),
            max_size: s.max_size.into(),
            aspect_ratio: s.aspect_ratio,
            padding: s.padding.into(),
            margin: s.margin.into(),
            inset: s.inset.into(),
            flex_direction: s.flex_direction.into(),
            flex_wrap: s.flex_wrap.into(),
            flex_grow: s.flex_grow,
            flex_shrink: s.flex_shrink,
            flex_basis: s.flex_basis.into(),
            gap: s.gap.into(),
            align_items: s.align_items.map(Into::into),
            align_self: s.align_self.map(Into::into),
            justify_items: s.justify_items.map(Into::into),
            justify_self: s.justify_self.map(Into::into),
            align_content: s.align_content.map(Into::into),
            justify_content: s.justify_content.map(Into::into),
            ..Default::default()
        }
    }
}

impl From<Style> for taffy::style::Style {
    fn from(s: Style) -> Self {
        (&s).into()
    }
}

impl TryFrom<&taffy::style::Style> for Style {
    type Error = GuiError;

    fn try_from(ts: &taffy::style::Style) -> Result<Self, Self::Error> {
        let display = Display::try_from(ts.display)?;
        Ok(Style {
            display,
            position: ts.position.into(),
            size: ts.size.into(),
            min_size: ts.min_size.into(),
            max_size: ts.max_size.into(),
            aspect_ratio: ts.aspect_ratio,
            padding: ts.padding.into(),
            margin: ts.margin.into(),
            inset: ts.inset.into(),
            flex_direction: ts.flex_direction.into(),
            flex_wrap: ts.flex_wrap.into(),
            flex_grow: ts.flex_grow,
            flex_shrink: ts.flex_shrink,
            flex_basis: ts.flex_basis.into(),
            gap: ts.gap.into(),
            align_items: ts.align_items.map(Into::into),
            align_self: ts.align_self.map(Into::into),
            justify_items: ts.justify_items.map(Into::into),
            justify_self: ts.justify_self.map(Into::into),
            align_content: ts.align_content.map(Into::into),
            justify_content: ts.justify_content.map(Into::into),
            grid_template_rows: Vec::new(),
            grid_template_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_row: GridPlacement::default(),
            grid_column: GridPlacement::default(),
        })
    }
}

impl TryFrom<taffy::style::Style> for Style {
    type Error = GuiError;

    fn try_from(ts: taffy::style::Style) -> Result<Self, Self::Error> {
        Style::try_from(&ts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_style_defaults_and_validation() {
        let style = Style::default();
        assert_eq!(style.display, Display::Flex);
        assert_eq!(style.flex_grow, 0.0);
        assert_eq!(style.flex_shrink, 1.0);
        assert!(style.validate().is_ok());
    }

    #[test]
    fn test_style_validation_rejects_nan_and_negative_dimensions() {
        let mut style = Style::default();
        style.flex_grow = -1.0;
        assert_eq!(style.validate(), Err(GuiError::InvalidNumericInput));

        style.flex_grow = f32::NAN;
        assert_eq!(style.validate(), Err(GuiError::InvalidNumericInput));

        style = Style::default();
        style.size.width = Dimension::Length(-10.0);
        assert_eq!(style.validate(), Err(GuiError::InvalidLayoutGeometry));

        style = Style::default();
        style.aspect_ratio = Some(-2.0);
        assert_eq!(style.validate(), Err(GuiError::InvalidNumericInput));
    }

    #[test]
    fn test_taffy_conversion_roundtrip() {
        let mut style = Style::default();
        style.flex_direction = FlexDirection::Column;
        style.size.width = Dimension::Length(250.0);
        style.size.height = Dimension::Percent(0.5);
        style.padding = Rect::all(LengthPercentage::Length(12.0));
        style.gap = Size::all(LengthPercentage::Length(6.0));
        style.align_items = Some(AlignItems::Center);
        style.justify_content = Some(JustifyContent::SpaceBetween);

        let taffy_style: taffy::style::Style = (&style).into();
        let back: Style = Style::try_from(&taffy_style).expect("conversion succeeds");

        assert_eq!(back.flex_direction, FlexDirection::Column);
        assert_eq!(back.size.width, Dimension::Length(250.0));
        assert_eq!(back.size.height, Dimension::Percent(0.5));
        assert_eq!(back.padding.left, LengthPercentage::Length(12.0));
        assert_eq!(back.gap.width, LengthPercentage::Length(6.0));
        assert_eq!(back.align_items, Some(AlignItems::Center));
        assert_eq!(back.justify_content, Some(JustifyContent::SpaceBetween));
    }

    #[test]
    fn test_display_conversions() {
        assert_eq!(Display::try_from(taffy::style::Display::Flex).unwrap(), Display::Flex);
        assert_eq!(Display::try_from(taffy::style::Display::None).unwrap(), Display::None);
        assert_eq!(Display::try_from(taffy::style::Display::Grid).unwrap(), Display::Grid);
    }

    #[test]
    fn test_layout_rect_helpers() {
        let rect = LayoutRect::new(10.0, 20.0, 300.0, 200.0);
        assert_eq!(rect.location(), Point::new(10.0, 20.0));
        assert_eq!(rect.size(), Size::new(300.0, 200.0));
    }
}
