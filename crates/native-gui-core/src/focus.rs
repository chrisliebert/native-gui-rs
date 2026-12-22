//! Focus and tab-order model.
//!
//! Portable focusability (per-kind defaults plus a `WidgetSpec` override),
//! 2D directional projection navigation engine ([`FocusDirection::Up`],
//! [`FocusDirection::Down`], [`FocusDirection::Left`], [`FocusDirection::Right`]),
//! sequential tab traversal ([`FocusDirection::TabNext`], [`FocusDirection::TabPrev`]),
//! spatial candidate scoring, and focus ring styling metrics conforming to
//! platform guidelines and WCAG 2.4.7 / 2.4.11 / 2.4.13 requirements.
//!
//! See the `cap-002b-native-focus-contract.md` decision record for the normative contract.
#![allow(unexpected_cfgs)]

#[cfg(all(test, not(test_standalone)))]
use crate::widgets::abstractable_widget_types;
#[cfg(not(test_standalone))]
use crate::widgets::{CanvasRect, Color, WidgetId, WidgetKind, WidgetSpec};

#[cfg(test_standalone)]
pub use standalone_stubs::*;

#[cfg(test_standalone)]
mod standalone_stubs {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Color {
        pub r: u8,
        pub g: u8,
        pub b: u8,
    }

    impl Color {
        pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
            Self { r, g, b }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct CanvasRect {
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct WidgetId(pub u64);

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum WidgetKind {
        Window,
        Container,
        Label,
        Button,
        RadioButton,
        #[cfg(feature = "widgets-range")]
        Slider,
        #[cfg(feature = "widgets-range")]
        SpinBox,
        #[cfg(feature = "widgets-containers")]
        Separator,
        #[cfg(feature = "widgets-containers")]
        GroupBox,
        #[cfg(feature = "widgets-containers")]
        Tabs,
        #[cfg(feature = "widgets-media")]
        Image,
        #[cfg(feature = "widgets-pickers")]
        DatePicker,
        #[cfg(feature = "widgets-text")]
        LinkLabel,
        #[cfg(feature = "widgets-data")]
        ListView,
        #[cfg(feature = "widgets-data")]
        TreeView,
        #[cfg(feature = "widgets-containers")]
        SplitPane,
        #[cfg(feature = "widgets-pickers")]
        FileChooserDialog,
        #[cfg(feature = "widgets-containers")]
        AlertDialog,
        #[cfg(feature = "widgets-text")]
        TextInput,
        #[cfg(feature = "widgets-text")]
        TextArea,
        #[cfg(feature = "widgets-canvas")]
        VulkanCanvas,
        Checkbox,
        ComboBox,
        #[cfg(feature = "widgets-range")]
        ProgressBar,
        #[cfg(feature = "widgets-data")]
        DataList,
        #[cfg(feature = "widgets-data")]
        DataGrid,
        #[cfg(feature = "widgets-canvas")]
        Canvas,
        #[cfg(feature = "widgets-pickers")]
        ColorDialog,
        #[cfg(feature = "widgets-pickers")]
        FontDialog,
        Toolbar,
        #[cfg(feature = "widgets-pickers")]
        Calendar,
    }

    pub fn abstractable_widget_types() -> &'static [WidgetKind] {
        &[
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
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog,
            WidgetKind::Toolbar,
        ]
    }

    pub struct WidgetSpec {
        pub id: WidgetId,
        pub kind: WidgetKind,
        pub focusable: Option<bool>,
        pub enabled: bool,
        pub visible: bool,
    }

    impl WidgetSpec {
        pub fn new(id: WidgetId, kind: WidgetKind) -> Self {
            Self {
                id,
                kind,
                focusable: None,
                enabled: true,
                visible: true,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 1. Natural Focusability Vocabulary
// ---------------------------------------------------------------------------

/// Whether a widget kind is keyboard-focusable by default.
///
/// Layout, decoration, and static display kinds are not focusable;
/// interactive controls are. The match is exhaustive on purpose: adding a
/// `WidgetKind` fails to compile until its default has been chosen.
pub fn default_focusable(kind: WidgetKind) -> bool {
    match kind {
        WidgetKind::Window | WidgetKind::Container | WidgetKind::Label | WidgetKind::Toolbar => {
            false
        }
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Separator | WidgetKind::GroupBox | WidgetKind::SplitPane => false,
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar => false,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => false,
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image => false,
        WidgetKind::Button => true,
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput
        | WidgetKind::TextArea
        | WidgetKind::LinkLabel
        | WidgetKind::RichText => true,
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::DatePicker
        | WidgetKind::FileChooserDialog
        | WidgetKind::ColorDialog
        | WidgetKind::FontDialog
        | WidgetKind::Calendar => true,
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Tabs | WidgetKind::AlertDialog => true,
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataList
        | WidgetKind::DataGrid => true,
        #[cfg(feature = "widgets-choice")]
        WidgetKind::Checkbox
        | WidgetKind::RadioButton
        | WidgetKind::ComboBox
        | WidgetKind::MultiSelect => true,
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider | WidgetKind::SpinBox => true,
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas => true,
    }
}

/// Resolves a widget's focusability: the explicit `WidgetSpec.focusable`
/// override when present, otherwise the per-kind default.
pub fn is_focusable(spec: &WidgetSpec) -> bool {
    spec.focusable
        .unwrap_or_else(|| default_focusable(spec.kind))
}

// ---------------------------------------------------------------------------
// 2. Focus Direction & Geometry
// ---------------------------------------------------------------------------

/// Direction for keyboard, gamepad, and programmatic focus navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FocusDirection {
    /// Navigate upwards to the nearest spatial control in 2D layout.
    Up,
    /// Navigate downwards to the nearest spatial control in 2D layout.
    Down,
    /// Navigate leftwards to the nearest spatial control in 2D layout.
    Left,
    /// Navigate rightwards to the nearest spatial control in 2D layout.
    Right,
    /// Advance to the next eligible control in sequential tab / reading order.
    TabNext,
    /// Retreat to the preceding eligible control in sequential tab / reading order.
    TabPrev,
}

impl FocusDirection {
    /// Returns `true` if the direction is a 2D spatial movement (`Up`, `Down`, `Left`, `Right`).
    pub const fn is_directional(&self) -> bool {
        matches!(
            self,
            FocusDirection::Up
                | FocusDirection::Down
                | FocusDirection::Left
                | FocusDirection::Right
        )
    }

    /// Returns `true` if the direction is a 1D sequential movement (`TabNext`, `TabPrev`).
    pub const fn is_tab(&self) -> bool {
        matches!(self, FocusDirection::TabNext | FocusDirection::TabPrev)
    }

    /// Returns the opposite navigation direction.
    pub const fn opposite(&self) -> Self {
        match self {
            FocusDirection::Up => FocusDirection::Down,
            FocusDirection::Down => FocusDirection::Up,
            FocusDirection::Left => FocusDirection::Right,
            FocusDirection::Right => FocusDirection::Left,
            FocusDirection::TabNext => FocusDirection::TabPrev,
            FocusDirection::TabPrev => FocusDirection::TabNext,
        }
    }

    /// Returns the unit vector `(dx, dy)` corresponding to directional navigation,
    /// or `None` for sequential tab navigation.
    pub const fn unit_vector(&self) -> Option<(i32, i32)> {
        match self {
            FocusDirection::Up => Some((0, -1)),
            FocusDirection::Down => Some((0, 1)),
            FocusDirection::Left => Some((-1, 0)),
            FocusDirection::Right => Some((1, 0)),
            FocusDirection::TabNext | FocusDirection::TabPrev => None,
        }
    }
}

/// A 2D bounding rectangle in logical coordinates used for spatial focus calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct FocusRect {
    /// Left coordinate in parent/window space.
    pub x: i32,
    /// Top coordinate in parent/window space.
    pub y: i32,
    /// Width in logical pixels.
    pub width: i32,
    /// Height in logical pixels.
    pub height: i32,
}

impl FocusRect {
    /// Creates a new rectangle from position and dimensions.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Converts a [`CanvasRect`] into a [`FocusRect`].
    pub const fn from_canvas_rect(rect: CanvasRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }

    /// Converts this [`FocusRect`] into a [`CanvasRect`].
    pub const fn to_canvas_rect(&self) -> CanvasRect {
        CanvasRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }

    /// Returns the left edge coordinate.
    pub const fn left(&self) -> i32 {
        self.x
    }

    /// Returns the top edge coordinate.
    pub const fn top(&self) -> i32 {
        self.y
    }

    /// Returns the right edge coordinate (`x + width`).
    pub const fn right(&self) -> i32 {
        self.x + self.width
    }

    /// Returns the bottom edge coordinate (`y + height`).
    pub const fn bottom(&self) -> i32 {
        self.y + self.height
    }

    /// Returns the horizontal center point.
    pub fn center_x(&self) -> f64 {
        self.x as f64 + (self.width as f64 / 2.0)
    }

    /// Returns the vertical center point.
    pub fn center_y(&self) -> f64 {
        self.y as f64 + (self.height as f64 / 2.0)
    }

    /// Returns the `(x, y)` center coordinates.
    pub fn center(&self) -> (f64, f64) {
        (self.center_x(), self.center_y())
    }

    /// Returns `true` if the rectangle has non-positive area.
    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if the rectangle contains the given point.
    pub const fn contains_point(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }

    /// Returns `true` if this rectangle intersects `other`.
    pub const fn intersects(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }

    /// Returns the aspect ratio of the rectangle (`width / height`).
    /// If height is 0 or negative, returns 1.0.
    pub fn aspect_ratio(&self) -> f64 {
        if self.height > 0 {
            self.width as f64 / self.height as f64
        } else {
            1.0
        }
    }
}

/// A spatial node candidate for focus navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusCandidate<T = WidgetId> {
    /// Unique identifier of the candidate control.
    pub id: T,
    /// Spatial bounding box in logical coordinates.
    pub rect: FocusRect,
    /// Whether the candidate is currently eligible to receive focus.
    pub focusable: bool,
    /// Explicit tab index or order hint (lower values navigate first).
    pub tab_index: Option<i32>,
}

impl<T> FocusCandidate<T> {
    /// Creates a focusable candidate with natural tab order.
    pub fn new(id: T, rect: FocusRect) -> Self {
        Self {
            id,
            rect,
            focusable: true,
            tab_index: None,
        }
    }

    /// Configures whether this candidate is eligible to receive focus.
    pub fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// Configures an explicit tab order index.
    pub fn with_tab_index(mut self, tab_index: i32) -> Self {
        self.tab_index = Some(tab_index);
        self
    }
}

// ---------------------------------------------------------------------------
// 3. 2D Directional Projection Navigation Engine
// ---------------------------------------------------------------------------

/// Detailed projection metric breakdown for spatial navigation ranking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusProjectionScore {
    /// Whether the candidate intersects the direct axial projection beam of the source rect.
    pub in_beam: bool,
    /// Distance along the primary axis of navigation.
    pub primary_distance: f64,
    /// Distance along the orthogonal axis (perpendicular to navigation direction).
    pub orthogonal_distance: f64,
    /// Projected overlap length along the orthogonal axis (0 if not in beam).
    pub overlap: f64,
    /// Overall weighted distance score (lower is better).
    pub weighted_score: f64,
}

impl FocusProjectionScore {
    /// Compares two projection scores: returns `true` if `self` is a better focus target than `other`.
    pub fn is_better_than(&self, other: &Self) -> bool {
        if self.in_beam != other.in_beam {
            return self.in_beam;
        }
        self.weighted_score < other.weighted_score
    }
}

/// Tuning parameters for spatial 2D projection scoring, including primary/orthogonal weights
/// and aspect-ratio distance weighting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectionOptions {
    /// Primary axis distance multiplier (default: 13.0).
    pub primary_weight: f64,
    /// Orthogonal axis distance multiplier for in-beam candidates (default: 1.0).
    pub orthogonal_weight_in_beam: f64,
    /// Orthogonal axis distance multiplier for off-beam candidates (default: 5.0).
    pub orthogonal_weight_off_beam: f64,
    /// Overlap bonus multiplier along orthogonal axis (default: 0.1).
    pub overlap_weight: f64,
    /// Penalty added for off-beam candidates (default: 1000.0).
    pub off_beam_penalty: f64,
    /// Aspect-ratio distance weighting exponent (default: 0.0 = neutral/unweighted,
    /// > 0 modulates orthogonal vs primary balance by aspect ratio).
    pub aspect_ratio_weight: f64,
}

impl Default for ProjectionOptions {
    fn default() -> Self {
        Self {
            primary_weight: 13.0,
            orthogonal_weight_in_beam: 1.0,
            orthogonal_weight_off_beam: 5.0,
            overlap_weight: 0.1,
            off_beam_penalty: 1000.0,
            aspect_ratio_weight: 0.0,
        }
    }
}

impl ProjectionOptions {
    /// Standard baseline projection options (aspect-ratio weighting disabled).
    pub const fn standard() -> Self {
        Self {
            primary_weight: 13.0,
            orthogonal_weight_in_beam: 1.0,
            orthogonal_weight_off_beam: 5.0,
            overlap_weight: 0.1,
            off_beam_penalty: 1000.0,
            aspect_ratio_weight: 0.0,
        }
    }

    /// Creates options with aspect-ratio distance weighting enabled.
    pub const fn with_aspect_ratio_weighting(weight: f64) -> Self {
        Self {
            primary_weight: 13.0,
            orthogonal_weight_in_beam: 1.0,
            orthogonal_weight_off_beam: 5.0,
            overlap_weight: 0.1,
            off_beam_penalty: 1000.0,
            aspect_ratio_weight: weight,
        }
    }

    /// Sets the aspect-ratio weighting exponent.
    pub fn with_aspect_ratio_weight(mut self, weight: f64) -> Self {
        self.aspect_ratio_weight = weight;
        self
    }
}

/// Computes the directional projection score from `source` to `target` in `direction`
/// with custom projection and aspect-ratio weighting options.
///
/// Returns `None` if `target` does not lie in the forward navigation half-plane or is degenerate.
pub fn compute_projection_score_options(
    source: &FocusRect,
    target: &FocusRect,
    direction: FocusDirection,
    options: &ProjectionOptions,
) -> Option<FocusProjectionScore> {
    if source.is_empty() || target.is_empty() {
        return None;
    }

    match direction {
        FocusDirection::Right => {
            // Must lie strictly to the right: center must advance, and left edge must not be behind source left
            if target.center_x() <= source.center_x() || target.left() < source.left() {
                return None;
            }

            let primary_distance = if target.left() >= source.right() {
                (target.left() - source.right()) as f64
            } else {
                target.center_x() - source.center_x()
            };

            let overlap_start = source.top().max(target.top());
            let overlap_end = source.bottom().min(target.bottom());
            let in_beam = overlap_end > overlap_start;
            let overlap = if in_beam {
                (overlap_end - overlap_start) as f64
            } else {
                0.0
            };

            let orthogonal_distance = if in_beam {
                (source.center_y() - target.center_y()).abs() * 0.5
            } else {
                let gap = if target.top() >= source.bottom() {
                    (target.top() - source.bottom()) as f64
                } else {
                    (source.top() - target.bottom()) as f64
                };
                gap + (source.center_y() - target.center_y()).abs() * 0.5
            };

            let ar = target.aspect_ratio();
            let ar_mod = if options.aspect_ratio_weight > 0.0 && ar > 0.0 {
                ar.powf(options.aspect_ratio_weight)
            } else {
                1.0
            };
            let effective_orthogonal = orthogonal_distance / ar_mod;

            let weighted_score = if in_beam {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_in_beam * effective_orthogonal
                    - (overlap * options.overlap_weight)
            } else {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_off_beam * effective_orthogonal
                    + options.off_beam_penalty
            };

            Some(FocusProjectionScore {
                in_beam,
                primary_distance,
                orthogonal_distance,
                overlap,
                weighted_score,
            })
        }
        FocusDirection::Left => {
            if target.center_x() >= source.center_x() || target.right() > source.right() {
                return None;
            }

            let primary_distance = if target.right() <= source.left() {
                (source.left() - target.right()) as f64
            } else {
                source.center_x() - target.center_x()
            };

            let overlap_start = source.top().max(target.top());
            let overlap_end = source.bottom().min(target.bottom());
            let in_beam = overlap_end > overlap_start;
            let overlap = if in_beam {
                (overlap_end - overlap_start) as f64
            } else {
                0.0
            };

            let orthogonal_distance = if in_beam {
                (source.center_y() - target.center_y()).abs() * 0.5
            } else {
                let gap = if target.top() >= source.bottom() {
                    (target.top() - source.bottom()) as f64
                } else {
                    (source.top() - target.bottom()) as f64
                };
                gap + (source.center_y() - target.center_y()).abs() * 0.5
            };

            let ar = target.aspect_ratio();
            let ar_mod = if options.aspect_ratio_weight > 0.0 && ar > 0.0 {
                ar.powf(options.aspect_ratio_weight)
            } else {
                1.0
            };
            let effective_orthogonal = orthogonal_distance / ar_mod;

            let weighted_score = if in_beam {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_in_beam * effective_orthogonal
                    - (overlap * options.overlap_weight)
            } else {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_off_beam * effective_orthogonal
                    + options.off_beam_penalty
            };

            Some(FocusProjectionScore {
                in_beam,
                primary_distance,
                orthogonal_distance,
                overlap,
                weighted_score,
            })
        }
        FocusDirection::Down => {
            if target.center_y() <= source.center_y() || target.top() < source.top() {
                return None;
            }

            let primary_distance = if target.top() >= source.bottom() {
                (target.top() - source.bottom()) as f64
            } else {
                target.center_y() - source.center_y()
            };

            let overlap_start = source.left().max(target.left());
            let overlap_end = source.right().min(target.right());
            let in_beam = overlap_end > overlap_start;
            let overlap = if in_beam {
                (overlap_end - overlap_start) as f64
            } else {
                0.0
            };

            let orthogonal_distance = if in_beam {
                (source.center_x() - target.center_x()).abs() * 0.5
            } else {
                let gap = if target.left() >= source.right() {
                    (target.left() - source.right()) as f64
                } else {
                    (source.left() - target.right()) as f64
                };
                gap + (source.center_x() - target.center_x()).abs() * 0.5
            };

            let ar = target.aspect_ratio();
            let ar_vert = if ar > 0.0 { 1.0 / ar } else { 1.0 };
            let ar_mod = if options.aspect_ratio_weight > 0.0 && ar_vert > 0.0 {
                ar_vert.powf(options.aspect_ratio_weight)
            } else {
                1.0
            };
            let effective_orthogonal = orthogonal_distance / ar_mod;

            let weighted_score = if in_beam {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_in_beam * effective_orthogonal
                    - (overlap * options.overlap_weight)
            } else {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_off_beam * effective_orthogonal
                    + options.off_beam_penalty
            };

            Some(FocusProjectionScore {
                in_beam,
                primary_distance,
                orthogonal_distance,
                overlap,
                weighted_score,
            })
        }
        FocusDirection::Up => {
            if target.center_y() >= source.center_y() || target.bottom() > source.bottom() {
                return None;
            }

            let primary_distance = if target.bottom() <= source.top() {
                (source.top() - target.bottom()) as f64
            } else {
                source.center_y() - target.center_y()
            };

            let overlap_start = source.left().max(target.left());
            let overlap_end = source.right().min(target.right());
            let in_beam = overlap_end > overlap_start;
            let overlap = if in_beam {
                (overlap_end - overlap_start) as f64
            } else {
                0.0
            };

            let orthogonal_distance = if in_beam {
                (source.center_x() - target.center_x()).abs() * 0.5
            } else {
                let gap = if target.left() >= source.right() {
                    (target.left() - source.right()) as f64
                } else {
                    (source.left() - target.right()) as f64
                };
                gap + (source.center_x() - target.center_x()).abs() * 0.5
            };

            let ar = target.aspect_ratio();
            let ar_vert = if ar > 0.0 { 1.0 / ar } else { 1.0 };
            let ar_mod = if options.aspect_ratio_weight > 0.0 && ar_vert > 0.0 {
                ar_vert.powf(options.aspect_ratio_weight)
            } else {
                1.0
            };
            let effective_orthogonal = orthogonal_distance / ar_mod;

            let weighted_score = if in_beam {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_in_beam * effective_orthogonal
                    - (overlap * options.overlap_weight)
            } else {
                options.primary_weight * primary_distance
                    + options.orthogonal_weight_off_beam * effective_orthogonal
                    + options.off_beam_penalty
            };

            Some(FocusProjectionScore {
                in_beam,
                primary_distance,
                orthogonal_distance,
                overlap,
                weighted_score,
            })
        }
        FocusDirection::TabNext | FocusDirection::TabPrev => None,
    }
}

/// Computes the directional projection score from `source` to `target` in `direction`
/// using default standard projection weights.
///
/// Returns `None` if `target` does not lie in the forward navigation half-plane or is degenerate.
pub fn compute_projection_score(
    source: &FocusRect,
    target: &FocusRect,
    direction: FocusDirection,
) -> Option<FocusProjectionScore> {
    compute_projection_score_options(source, target, direction, &ProjectionOptions::default())
}

/// Finds the next focus target in 2D spatial layout using directional beam projection
/// and standard default projection options.
///
/// If no candidate lies directly in the specified direction and `wrap_around` is `true`,
/// wraps to the opposite boundary of the layout.
pub fn find_next_focus_2d<'a, T: Clone>(
    current_rect: &FocusRect,
    candidates: &'a [FocusCandidate<T>],
    direction: FocusDirection,
    wrap_around: bool,
) -> Option<&'a FocusCandidate<T>> {
    find_next_focus_2d_options(
        current_rect,
        candidates,
        direction,
        wrap_around,
        &ProjectionOptions::default(),
    )
}

/// Finds the next focus target in 2D spatial layout using directional beam projection
/// with custom projection and aspect-ratio weighting options.
pub fn find_next_focus_2d_options<'a, T: Clone>(
    current_rect: &FocusRect,
    candidates: &'a [FocusCandidate<T>],
    direction: FocusDirection,
    wrap_around: bool,
    options: &ProjectionOptions,
) -> Option<&'a FocusCandidate<T>> {
    if !direction.is_directional() || candidates.is_empty() {
        return None;
    }

    let mut best_candidate: Option<(&'a FocusCandidate<T>, FocusProjectionScore)> = None;

    for candidate in candidates {
        if !candidate.focusable || candidate.rect.is_empty() || &candidate.rect == current_rect {
            continue;
        }

        if let Some(score) =
            compute_projection_score_options(current_rect, &candidate.rect, direction, options)
        {
            match &best_candidate {
                None => best_candidate = Some((candidate, score)),
                Some((_, best_score)) => {
                    if score.is_better_than(best_score) {
                        best_candidate = Some((candidate, score));
                    }
                }
            }
        }
    }

    if let Some((best, _)) = best_candidate {
        return Some(best);
    }

    // Wrap-around logic when no forward candidate was found
    if wrap_around {
        let eligible: Vec<&'a FocusCandidate<T>> = candidates
            .iter()
            .filter(|c| c.focusable && !c.rect.is_empty() && &c.rect != current_rect)
            .collect();

        if eligible.is_empty() {
            return None;
        }

        return match direction {
            FocusDirection::Right => {
                // Wrap to the leftmost eligible candidate (lowest x)
                eligible.into_iter().min_by_key(|c| c.rect.left())
            }
            FocusDirection::Left => {
                // Wrap to the rightmost eligible candidate (highest right)
                eligible.into_iter().max_by_key(|c| c.rect.right())
            }
            FocusDirection::Down => {
                // Wrap to the topmost eligible candidate (lowest y)
                eligible.into_iter().min_by_key(|c| c.rect.top())
            }
            FocusDirection::Up => {
                // Wrap to the bottommost eligible candidate (highest bottom)
                eligible.into_iter().max_by_key(|c| c.rect.bottom())
            }
            FocusDirection::TabNext | FocusDirection::TabPrev => None,
        };
    }

    None
}

/// Finds the next focus target in sequential tab / reading order.
///
/// Order precedence:
/// 1. Explicit `tab_index` ascending (e.g. `Some(1)`, `Some(2)`), followed by un-indexed controls.
/// 2. Geometric reading order: top-to-bottom, left-to-right.
pub fn find_next_focus_tab<'a, T: Clone + PartialEq>(
    current_id: Option<&T>,
    candidates: &'a [FocusCandidate<T>],
    direction: FocusDirection,
    wrap_around: bool,
) -> Option<&'a FocusCandidate<T>> {
    if !direction.is_tab() || candidates.is_empty() {
        return None;
    }

    let mut eligible: Vec<&'a FocusCandidate<T>> =
        candidates.iter().filter(|c| c.focusable).collect();

    if eligible.is_empty() {
        return None;
    }

    // Stable sort by explicit tab_index, then by geometric reading order (y row bucket, then x)
    eligible.sort_by(|a, b| {
        match (a.tab_index, b.tab_index) {
            (Some(idx_a), Some(idx_b)) => idx_a.cmp(&idx_b),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                // Reading order: group into 8px vertical bands to handle slight misalignments
                let row_a = a.rect.top() / 8;
                let row_b = b.rect.top() / 8;
                if row_a != row_b {
                    row_a.cmp(&row_b)
                } else {
                    a.rect.left().cmp(&b.rect.left())
                }
            }
        }
    });

    let current_index = current_id.and_then(|id| eligible.iter().position(|c| &c.id == id));

    match direction {
        FocusDirection::TabNext => match current_index {
            Some(idx) => {
                if idx + 1 < eligible.len() {
                    Some(eligible[idx + 1])
                } else if wrap_around {
                    Some(eligible[0])
                } else {
                    None
                }
            }
            None => eligible.first().copied(),
        },
        FocusDirection::TabPrev => match current_index {
            Some(idx) => {
                if idx > 0 {
                    Some(eligible[idx - 1])
                } else if wrap_around {
                    eligible.last().copied()
                } else {
                    None
                }
            }
            None => eligible.last().copied(),
        },
        _ => None,
    }
}

/// Unified focus navigation dispatch across 2D directional and 1D sequential modes.
pub fn find_next_focus<'a, T: Clone + PartialEq>(
    current_id: Option<&T>,
    current_rect: Option<&FocusRect>,
    candidates: &'a [FocusCandidate<T>],
    direction: FocusDirection,
    wrap_around: bool,
) -> Option<&'a FocusCandidate<T>> {
    if direction.is_tab() {
        find_next_focus_tab(current_id, candidates, direction, wrap_around)
    } else if direction.is_directional() {
        if let Some(rect) = current_rect {
            find_next_focus_2d(rect, candidates, direction, wrap_around)
        } else if let Some(id) = current_id {
            if let Some(candidate) = candidates.iter().find(|c| &c.id == id) {
                find_next_focus_2d(&candidate.rect, candidates, direction, wrap_around)
            } else {
                candidates.iter().find(|c| c.focusable)
            }
        } else {
            candidates.iter().find(|c| c.focusable)
        }
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// 4. Multi-Column Container Navigation & Acceleration
// ---------------------------------------------------------------------------

/// Boundary wrap-around mode for multi-column grid navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GridWrapMode {
    /// No wrapping: navigation stops at grid boundaries.
    #[default]
    None,
    /// Toroidal / axis wrap: navigation wraps around within the same row or column.
    /// Moving Right wraps to the start of the same row; moving Down wraps to the top of the same column.
    Axis,
    /// Linear / continuous reading-order wrap:
    /// Moving Right past the end of a row advances to the start of the next row.
    /// Moving Left past the start of a row retreats to the end of the previous row.
    /// Moving past the last/first row wraps to the other end of the grid.
    Flow,
}

/// Acceleration tracker for repeated directional navigation in multi-column grids and containers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridAccelerator {
    /// Number of consecutive directional steps required before acceleration activates.
    pub threshold: usize,
    /// Multiplier added to step distance per step above threshold.
    pub step_multiplier: usize,
    /// Maximum step jump allowed.
    pub max_step: usize,
    /// Current consecutive steps taken in `last_direction`.
    pub consecutive_count: usize,
    /// Direction of the previous navigation step.
    pub last_direction: Option<FocusDirection>,
}

impl Default for GridAccelerator {
    fn default() -> Self {
        Self {
            threshold: 2,
            step_multiplier: 1,
            max_step: 4,
            consecutive_count: 0,
            last_direction: None,
        }
    }
}

impl GridAccelerator {
    /// Creates an accelerator with specific threshold, multiplier, and max step limits.
    pub const fn new(threshold: usize, step_multiplier: usize, max_step: usize) -> Self {
        Self {
            threshold,
            step_multiplier,
            max_step,
            consecutive_count: 0,
            last_direction: None,
        }
    }

    /// Resets the acceleration state.
    pub fn reset(&mut self) {
        self.consecutive_count = 0;
        self.last_direction = None;
    }

    /// Records a navigation step in `direction` and returns the accelerated step distance
    /// (number of grid units to advance).
    pub fn record_step(&mut self, direction: FocusDirection) -> usize {
        if self.last_direction == Some(direction) {
            self.consecutive_count = self.consecutive_count.saturating_add(1);
        } else {
            self.last_direction = Some(direction);
            self.consecutive_count = 1;
        }

        self.current_step()
    }

    /// Returns the current step distance based on `consecutive_count`.
    pub fn current_step(&self) -> usize {
        if self.consecutive_count <= self.threshold {
            1
        } else {
            let extra = self.consecutive_count - self.threshold;
            let step = 1 + extra * self.step_multiplier;
            step.min(self.max_step).max(1)
        }
    }
}

/// A structured 2D multi-column container for deterministic grid navigation,
/// boundary wrapping, and accelerated directional stepping.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusGrid<T = WidgetId> {
    /// Number of columns in the grid.
    pub columns: usize,
    /// Number of rows in the grid.
    pub rows: usize,
    /// Cells arranged in row-major order (`index = row * columns + col`).
    pub cells: Vec<Option<FocusCandidate<T>>>,
    /// Boundary wrapping policy when reaching edges.
    pub wrap_mode: GridWrapMode,
    /// Optional navigation accelerator.
    pub accelerator: Option<GridAccelerator>,
}

impl<T: Clone + PartialEq> FocusGrid<T> {
    /// Creates a new empty focus grid with the specified dimensions.
    pub fn new(columns: usize, rows: usize) -> Self {
        let total = columns * rows;
        Self {
            columns,
            rows,
            cells: vec![None; total],
            wrap_mode: GridWrapMode::None,
            accelerator: None,
        }
    }

    /// Populates a grid from a list of candidates in row-major order.
    pub fn from_candidates(columns: usize, candidates: Vec<FocusCandidate<T>>) -> Self {
        let columns = columns.max(1);
        let rows = if candidates.is_empty() {
            0
        } else {
            candidates.len().div_ceil(columns)
        };
        let mut cells = vec![None; columns * rows];
        for (i, c) in candidates.into_iter().enumerate() {
            cells[i] = Some(c);
        }
        Self {
            columns,
            rows,
            cells,
            wrap_mode: GridWrapMode::None,
            accelerator: None,
        }
    }

    /// Configures the grid boundary wrap mode.
    pub fn with_wrap_mode(mut self, wrap_mode: GridWrapMode) -> Self {
        self.wrap_mode = wrap_mode;
        self
    }

    /// Enables navigation acceleration with the provided accelerator.
    pub fn with_accelerator(mut self, accelerator: GridAccelerator) -> Self {
        self.accelerator = Some(accelerator);
        self
    }

    /// Resets the internal accelerator if present.
    pub fn reset_accelerator(&mut self) {
        if let Some(ref mut accel) = self.accelerator {
            accel.reset();
        }
    }

    /// Sets the candidate at cell coordinate `(col, row)`.
    pub fn set_cell(&mut self, col: usize, row: usize, candidate: Option<FocusCandidate<T>>) {
        if col < self.columns && row < self.rows {
            self.cells[row * self.columns + col] = candidate;
        }
    }

    /// Retrieves the candidate at cell coordinate `(col, row)`.
    pub fn get_cell(&self, col: usize, row: usize) -> Option<&FocusCandidate<T>> {
        if col < self.columns && row < self.rows {
            self.cells[row * self.columns + col].as_ref()
        } else {
            None
        }
    }

    /// Returns `true` if the cell at `(col, row)` exists and is focusable.
    pub fn is_cell_focusable(&self, col: usize, row: usize) -> bool {
        self.get_cell(col, row).is_some_and(|c| c.focusable)
    }

    /// Finds the `(col, row)` coordinates of a candidate by its ID.
    pub fn find_position(&self, id: &T) -> Option<(usize, usize)> {
        for row in 0..self.rows {
            for col in 0..self.columns {
                if let Some(candidate) = &self.cells[row * self.columns + col] {
                    if &candidate.id == id {
                        return Some((col, row));
                    }
                }
            }
        }
        None
    }

    /// Navigates from `current_id` in `direction` using a specified step distance and grid wrap mode.
    ///
    /// Skips empty or non-focusable cells along the path to find the next valid focusable candidate.
    pub fn navigate_step(
        &self,
        current_id: &T,
        direction: FocusDirection,
        step: usize,
    ) -> Option<&FocusCandidate<T>> {
        let (start_col, start_row) = self.find_position(current_id)?;
        self.navigate_from_coords(start_col, start_row, direction, step)
    }

    /// Navigates from `current_id` in `direction` applying the internal accelerator if configured.
    pub fn navigate_accelerated(
        &mut self,
        current_id: &T,
        direction: FocusDirection,
    ) -> Option<&FocusCandidate<T>> {
        let step = if let Some(ref mut accel) = self.accelerator {
            accel.record_step(direction)
        } else {
            1
        };

        self.navigate_step(current_id, direction, step)
    }

    /// Navigates from `(start_col, start_row)` in `direction` by `step` units.
    pub fn navigate_from_coords(
        &self,
        start_col: usize,
        start_row: usize,
        direction: FocusDirection,
        step: usize,
    ) -> Option<&FocusCandidate<T>> {
        if self.columns == 0 || self.rows == 0 || step == 0 {
            return None;
        }

        match direction {
            FocusDirection::Right => match self.wrap_mode {
                GridWrapMode::None => {
                    let target_col = (start_col + step).min(self.columns - 1);
                    if target_col == start_col {
                        return None;
                    }
                    if self.is_cell_focusable(target_col, start_row) {
                        return self.get_cell(target_col, start_row);
                    }
                    for c in (start_col + 1..=target_col).rev() {
                        if self.is_cell_focusable(c, start_row) {
                            return self.get_cell(c, start_row);
                        }
                    }
                    for c in (target_col + 1)..self.columns {
                        if self.is_cell_focusable(c, start_row) {
                            return self.get_cell(c, start_row);
                        }
                    }
                    None
                }
                GridWrapMode::Axis => {
                    let target_col = (start_col + step) % self.columns;
                    if target_col != start_col && self.is_cell_focusable(target_col, start_row) {
                        return self.get_cell(target_col, start_row);
                    }
                    for offset in 1..self.columns {
                        let c = (start_col + step + offset) % self.columns;
                        if c != start_col && self.is_cell_focusable(c, start_row) {
                            return self.get_cell(c, start_row);
                        }
                    }
                    None
                }
                GridWrapMode::Flow => {
                    let total = self.columns * self.rows;
                    let start_idx = start_row * self.columns + start_col;
                    let target_idx = (start_idx + step) % total;
                    let tr = target_idx / self.columns;
                    let tc = target_idx % self.columns;
                    if target_idx != start_idx && self.is_cell_focusable(tc, tr) {
                        return self.get_cell(tc, tr);
                    }
                    for offset in 1..total {
                        let idx = (start_idx + step + offset) % total;
                        if idx == start_idx {
                            continue;
                        }
                        let r = idx / self.columns;
                        let c = idx % self.columns;
                        if self.is_cell_focusable(c, r) {
                            return self.get_cell(c, r);
                        }
                    }
                    None
                }
            },
            FocusDirection::Left => match self.wrap_mode {
                GridWrapMode::None => {
                    if start_col == 0 {
                        return None;
                    }
                    let target_col = start_col.saturating_sub(step);
                    if self.is_cell_focusable(target_col, start_row) {
                        return self.get_cell(target_col, start_row);
                    }
                    for c in (target_col..start_col).rev() {
                        if self.is_cell_focusable(c, start_row) {
                            return self.get_cell(c, start_row);
                        }
                    }
                    None
                }
                GridWrapMode::Axis => {
                    let step_rem = step % self.columns;
                    let target_col = (start_col + self.columns - step_rem) % self.columns;
                    if target_col != start_col && self.is_cell_focusable(target_col, start_row) {
                        return self.get_cell(target_col, start_row);
                    }
                    for offset in 1..self.columns {
                        let c =
                            (target_col + self.columns - (offset % self.columns)) % self.columns;
                        if c != start_col && self.is_cell_focusable(c, start_row) {
                            return self.get_cell(c, start_row);
                        }
                    }
                    None
                }
                GridWrapMode::Flow => {
                    let total = self.columns * self.rows;
                    let start_idx = start_row * self.columns + start_col;
                    let step_rem = step % total;
                    let target_idx = (start_idx + total - step_rem) % total;
                    let tr = target_idx / self.columns;
                    let tc = target_idx % self.columns;
                    if target_idx != start_idx && self.is_cell_focusable(tc, tr) {
                        return self.get_cell(tc, tr);
                    }
                    for offset in 1..total {
                        let idx = (target_idx + total - (offset % total)) % total;
                        if idx == start_idx {
                            continue;
                        }
                        let r = idx / self.columns;
                        let c = idx % self.columns;
                        if self.is_cell_focusable(c, r) {
                            return self.get_cell(c, r);
                        }
                    }
                    None
                }
            },
            FocusDirection::Down => match self.wrap_mode {
                GridWrapMode::None => {
                    let target_row = (start_row + step).min(self.rows - 1);
                    if target_row == start_row {
                        return None;
                    }
                    if self.is_cell_focusable(start_col, target_row) {
                        return self.get_cell(start_col, target_row);
                    }
                    for r in (start_row + 1..=target_row).rev() {
                        if self.is_cell_focusable(start_col, r) {
                            return self.get_cell(start_col, r);
                        }
                    }
                    for r in (target_row + 1)..self.rows {
                        if self.is_cell_focusable(start_col, r) {
                            return self.get_cell(start_col, r);
                        }
                    }
                    None
                }
                GridWrapMode::Axis | GridWrapMode::Flow => {
                    let target_row = (start_row + step) % self.rows;
                    if target_row != start_row && self.is_cell_focusable(start_col, target_row) {
                        return self.get_cell(start_col, target_row);
                    }
                    for offset in 1..self.rows {
                        let r = (start_row + step + offset) % self.rows;
                        if r != start_row && self.is_cell_focusable(start_col, r) {
                            return self.get_cell(start_col, r);
                        }
                    }
                    None
                }
            },
            FocusDirection::Up => match self.wrap_mode {
                GridWrapMode::None => {
                    if start_row == 0 {
                        return None;
                    }
                    let target_row = start_row.saturating_sub(step);
                    if self.is_cell_focusable(start_col, target_row) {
                        return self.get_cell(start_col, target_row);
                    }
                    for r in (target_row..start_row).rev() {
                        if self.is_cell_focusable(start_col, r) {
                            return self.get_cell(start_col, r);
                        }
                    }
                    None
                }
                GridWrapMode::Axis | GridWrapMode::Flow => {
                    let step_rem = step % self.rows;
                    let target_row = (start_row + self.rows - step_rem) % self.rows;
                    if target_row != start_row && self.is_cell_focusable(start_col, target_row) {
                        return self.get_cell(start_col, target_row);
                    }
                    for offset in 1..self.rows {
                        let r = (target_row + self.rows - (offset % self.rows)) % self.rows;
                        if r != start_row && self.is_cell_focusable(start_col, r) {
                            return self.get_cell(start_col, r);
                        }
                    }
                    None
                }
            },
            FocusDirection::TabNext => {
                let total = self.columns * self.rows;
                let start_idx = start_row * self.columns + start_col;
                for offset in 1..total {
                    let idx = start_idx + offset;
                    if idx >= total && self.wrap_mode == GridWrapMode::None {
                        return None;
                    }
                    let wrapped_idx = idx % total;
                    let r = wrapped_idx / self.columns;
                    let c = wrapped_idx % self.columns;
                    if self.is_cell_focusable(c, r) {
                        return self.get_cell(c, r);
                    }
                }
                None
            }
            FocusDirection::TabPrev => {
                let total = self.columns * self.rows;
                let start_idx = start_row * self.columns + start_col;
                for offset in 1..total {
                    if start_idx < offset && self.wrap_mode == GridWrapMode::None {
                        return None;
                    }
                    let wrapped_idx = (start_idx + total - (offset % total)) % total;
                    let r = wrapped_idx / self.columns;
                    let c = wrapped_idx % self.columns;
                    if self.is_cell_focusable(c, r) {
                        return self.get_cell(c, r);
                    }
                }
                None
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Directional Focus Trap Primitives
// ---------------------------------------------------------------------------

/// Policy governing boundary containment behavior when focus navigation
/// reaches the boundary edge of a focus trap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FocusTrapBoundaryPolicy {
    /// Focus wraps around to the opposite edge within the trap.
    #[default]
    Wrap,
    /// Focus clamps at the boundary element within the trap (no change in focused target).
    Clamp,
    /// Navigation stops; returns None, leaving focus on the current element without wrapping.
    Stop,
}

/// The result outcome of navigating within a directional focus trap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusTrapOutcome<'a, T> {
    /// Focus moved forward to a new candidate within the trap.
    Moved(&'a FocusCandidate<T>),
    /// Focus reached the trap boundary and wrapped to the opposite side within the trap.
    Wrapped(&'a FocusCandidate<T>),
    /// Focus reached the trap boundary and was clamped to the boundary candidate.
    Clamped(&'a FocusCandidate<T>),
    /// Focus reached the trap boundary and was stopped (no eligible target).
    Stopped,
    /// Navigation exited the trap via an explicitly allowed exit direction.
    Exited(&'a FocusCandidate<T>),
}

impl<'a, T> FocusTrapOutcome<'a, T> {
    /// Returns the target candidate if navigation produced one (whether moved, wrapped, clamped, or exited).
    pub fn candidate(&self) -> Option<&'a FocusCandidate<T>> {
        match self {
            Self::Moved(c) | Self::Wrapped(c) | Self::Clamped(c) | Self::Exited(c) => Some(c),
            Self::Stopped => None,
        }
    }
}

/// Directional focus trap primitive that confines keyboard and spatial focus navigation
/// to an enclosed container, dialog, or subset of widgets.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusTrap<T = WidgetId> {
    /// Optional container identifier associated with this trap.
    pub container_id: Option<T>,
    /// Optional spatial bounding rectangle of the trap in logical coordinates.
    pub bounds: Option<FocusRect>,
    /// List of widget IDs belonging to the trapped scope.
    pub members: Vec<T>,
    /// Boundary policy applied when navigating at the trap's edge.
    pub boundary_policy: FocusTrapBoundaryPolicy,
    /// Directions that are permitted to escape the trap (e.g. Tab out or Down out).
    pub exit_directions: Vec<FocusDirection>,
    /// Whether the trap is currently active.
    pub active: bool,
}

impl<T: Clone + PartialEq> FocusTrap<T> {
    /// Creates an active focus trap with the specified member IDs and default Wrap policy.
    pub fn new(members: Vec<T>) -> Self {
        Self {
            container_id: None,
            bounds: None,
            members,
            boundary_policy: FocusTrapBoundaryPolicy::Wrap,
            exit_directions: Vec::new(),
            active: true,
        }
    }

    /// Associates a container ID with this trap.
    pub fn with_container_id(mut self, container_id: T) -> Self {
        self.container_id = Some(container_id);
        self
    }

    /// Sets the spatial bounding box enclosing the trap.
    pub fn with_bounds(mut self, bounds: FocusRect) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Configures the boundary policy (Wrap, Clamp, Stop).
    pub fn with_boundary_policy(mut self, policy: FocusTrapBoundaryPolicy) -> Self {
        self.boundary_policy = policy;
        self
    }

    /// Adds an allowed exit direction to allow directional escape.
    pub fn with_exit_direction(mut self, direction: FocusDirection) -> Self {
        if !self.exit_directions.contains(&direction) {
            self.exit_directions.push(direction);
        }
        self
    }

    /// Sets whether the trap is active.
    pub fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Activates the focus trap.
    pub fn activate(&mut self) {
        self.active = true;
    }

    /// Deactivates the focus trap.
    pub fn deactivate(&mut self) {
        self.active = false;
    }

    /// Returns `true` if `id` is a member of this trap or lies within its spatial bounds.
    pub fn contains_candidate(&self, candidate: &FocusCandidate<T>) -> bool {
        if self.members.contains(&candidate.id) {
            return true;
        }
        if let Some(bounds) = self.bounds {
            if bounds.contains_point(candidate.rect.x, candidate.rect.y)
                || bounds.intersects(&candidate.rect)
            {
                return true;
            }
        }
        false
    }

    /// Returns `true` if `id` is explicitly in `self.members`.
    pub fn contains_id(&self, id: &T) -> bool {
        self.members.contains(id)
    }

    /// Returns `true` if navigation in `direction` is trapped (not in `exit_directions`).
    pub fn is_direction_trapped(&self, direction: FocusDirection) -> bool {
        self.active && !self.exit_directions.contains(&direction)
    }

    /// Navigates within or out of the focus trap according to directional policies.
    pub fn navigate<'a>(
        &self,
        current_id: &T,
        current_rect: &FocusRect,
        candidates: &'a [FocusCandidate<T>],
        direction: FocusDirection,
    ) -> FocusTrapOutcome<'a, T> {
        // If inactive or current control not in trap, normal navigation
        if !self.active || !self.contains_id(current_id) {
            let next = find_next_focus(
                Some(current_id),
                Some(current_rect),
                candidates,
                direction,
                false,
            );
            return match next {
                Some(c) => FocusTrapOutcome::Moved(c),
                None => FocusTrapOutcome::Stopped,
            };
        }

        // Check if direction is an allowed exit direction
        if self.exit_directions.contains(&direction) {
            let next = find_next_focus(
                Some(current_id),
                Some(current_rect),
                candidates,
                direction,
                false,
            );
            return match next {
                Some(c) => {
                    if self.contains_id(&c.id) {
                        FocusTrapOutcome::Moved(c)
                    } else {
                        FocusTrapOutcome::Exited(c)
                    }
                }
                None => FocusTrapOutcome::Stopped,
            };
        }

        // Direction is trapped! Filter candidates to those within the trap
        let trapped_candidates: Vec<FocusCandidate<T>> = candidates
            .iter()
            .filter(|c| self.contains_candidate(c))
            .cloned()
            .collect();

        // 1. Try finding next candidate within the trap without wrap
        if let Some(next) = find_next_focus(
            Some(current_id),
            Some(current_rect),
            &trapped_candidates,
            direction,
            false,
        ) {
            if let Some(original) = candidates.iter().find(|c| c.id == next.id) {
                return FocusTrapOutcome::Moved(original);
            }
        }

        // 2. No forward candidate inside the trap: apply boundary policy
        match self.boundary_policy {
            FocusTrapBoundaryPolicy::Wrap => {
                if let Some(wrapped) = find_next_focus(
                    Some(current_id),
                    Some(current_rect),
                    &trapped_candidates,
                    direction,
                    true,
                ) {
                    if let Some(original) = candidates.iter().find(|c| c.id == wrapped.id) {
                        return FocusTrapOutcome::Wrapped(original);
                    }
                }
                FocusTrapOutcome::Stopped
            }
            FocusTrapBoundaryPolicy::Clamp => {
                if let Some(curr) = candidates.iter().find(|c| &c.id == current_id) {
                    FocusTrapOutcome::Clamped(curr)
                } else {
                    FocusTrapOutcome::Stopped
                }
            }
            FocusTrapBoundaryPolicy::Stop => FocusTrapOutcome::Stopped,
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Focus Ring Styling Metrics & WCAG Conformance
// ---------------------------------------------------------------------------

/// Visual style pattern for focus indicator borders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FocusRingStyle {
    /// Standard continuous solid border.
    #[default]
    Solid,
    /// Dotted indicator (e.g. classic Win32 `DrawFocusRect`).
    Dotted,
    /// Dashed indicator.
    Dashed,
    /// High-contrast double-ring (inner white ring, outer dark ring) for WCAG 2.4.11 / 2.4.13.
    DoubleRing,
}

/// Metrics and styling parameters for rendering a native-grade visual focus ring
/// conforming to platform guidelines and WCAG 2.4.7 / 2.4.11 / 2.4.13 requirements.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusRingMetrics {
    /// Border thickness of the focus ring in pixels.
    pub thickness: f32,
    /// Distance (gap) between the widget outer boundary and the focus ring.
    /// Positive values place the ring outside the widget; negative values inset it.
    pub offset: f32,
    /// Corner rounding radius for rounded focus rings in pixels.
    pub corner_radius: f32,
    /// Primary stroke color of the focus ring.
    pub color: Color,
    /// Optional secondary contrasting color (used for dual-tone high-contrast rings or dotted alternating pixels).
    pub secondary_color: Option<Color>,
    /// Visual pattern of the focus indicator.
    pub style: FocusRingStyle,
}

impl Default for FocusRingMetrics {
    fn default() -> Self {
        Self::gtk()
    }
}

impl FocusRingMetrics {
    /// Preset conforming to modern Windows 11 Fluent Design guidelines (2px solid accent ring with 1px margin).
    pub const fn win32() -> Self {
        Self {
            thickness: 2.0,
            offset: 1.0,
            corner_radius: 4.0,
            color: Color::rgb(0, 103, 192), // Windows 11 Accent Blue
            secondary_color: None,
            style: FocusRingStyle::Solid,
        }
    }

    /// Preset conforming to classic Windows Win32 `DrawFocusRect` (1px dotted black outline, 0px offset).
    pub const fn win32_classic() -> Self {
        Self {
            thickness: 1.0,
            offset: 0.0,
            corner_radius: 0.0,
            color: Color::rgb(0, 0, 0),
            secondary_color: None,
            style: FocusRingStyle::Dotted,
        }
    }

    /// Preset conforming to Linux GTK4 / GNOME Adwaita guidelines (2px solid accent ring with 2px offset).
    pub const fn gtk() -> Self {
        Self {
            thickness: 2.0,
            offset: 2.0,
            corner_radius: 4.0,
            color: Color::rgb(53, 132, 228), // Adwaita Blue
            secondary_color: None,
            style: FocusRingStyle::Solid,
        }
    }

    /// Preset conforming to macOS AppKit / Cocoa focus halo standards (3px prominent halo with 1px offset).
    pub const fn cocoa() -> Self {
        Self {
            thickness: 3.0,
            offset: 1.0,
            corner_radius: 5.0,
            color: Color::rgb(10, 132, 255), // Apple System Blue
            secondary_color: None,
            style: FocusRingStyle::Solid,
        }
    }

    /// Preset conforming to WCAG 2.4.11 / 2.4.13 High Contrast requirements (dual-tone contrasting double ring).
    pub const fn high_contrast() -> Self {
        Self {
            thickness: 3.0,
            offset: 2.0,
            corner_radius: 4.0,
            color: Color::rgb(255, 255, 255),           // Pure White
            secondary_color: Some(Color::rgb(0, 0, 0)), // Pure Black
            style: FocusRingStyle::DoubleRing,
        }
    }

    /// Sets the stroke thickness in pixels.
    pub fn with_thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness;
        self
    }

    /// Sets the offset gap from the widget boundary.
    pub fn with_offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the corner rounding radius.
    pub fn with_corner_radius(mut self, corner_radius: f32) -> Self {
        self.corner_radius = corner_radius;
        self
    }

    /// Sets the primary stroke color.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets an optional secondary contrasting color.
    pub fn with_secondary_color(mut self, secondary: Color) -> Self {
        self.secondary_color = Some(secondary);
        self
    }

    /// Sets the visual style pattern.
    pub fn with_style(mut self, style: FocusRingStyle) -> Self {
        self.style = style;
        self
    }

    /// Computes the outer bounding rectangle enclosing the entire focus ring.
    pub fn compute_outer_bounds(&self, widget_bounds: FocusRect) -> FocusRect {
        let expansion = (self.offset + self.thickness).ceil() as i32;
        FocusRect::new(
            widget_bounds.x - expansion,
            widget_bounds.y - expansion,
            widget_bounds.width + (2 * expansion),
            widget_bounds.height + (2 * expansion),
        )
    }

    /// Computes the inner edge rectangle enclosed by the focus ring.
    pub fn compute_inner_bounds(&self, widget_bounds: FocusRect) -> FocusRect {
        let offset_px = self.offset.round() as i32;
        FocusRect::new(
            widget_bounds.x - offset_px,
            widget_bounds.y - offset_px,
            widget_bounds.width + (2 * offset_px),
            widget_bounds.height + (2 * offset_px),
        )
    }

    /// Computes the midline stroke rectangle used for rendering lines/borders.
    pub fn compute_ring_rect(&self, widget_bounds: FocusRect) -> FocusRect {
        let half_thickness = self.thickness / 2.0;
        let dist = (self.offset + half_thickness).round() as i32;
        FocusRect::new(
            widget_bounds.x - dist,
            widget_bounds.y - dist,
            widget_bounds.width + (2 * dist),
            widget_bounds.height + (2 * dist),
        )
    }

    /// Calculates the WCAG 2.1 relative luminance of an sRGB color ($0.0 \le L \le 1.0$).
    pub fn relative_luminance(color: Color) -> f64 {
        fn linearize(channel: u8) -> f64 {
            let v = channel as f64 / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linearize(color.r) + 0.7152 * linearize(color.g) + 0.0722 * linearize(color.b)
    }

    /// Computes the WCAG 2.1 contrast ratio between two colors ($1.0 \le \text{ratio} \le 21.0$).
    pub fn contrast_ratio(c1: Color, c2: Color) -> f64 {
        let l1 = Self::relative_luminance(c1);
        let l2 = Self::relative_luminance(c2);
        let (lighter, darker) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Returns `true` if the focus ring color achieves at least a 3.0:1 contrast ratio
    /// against the provided background color (WCAG 2.1 Success Criterion 1.4.11 / 2.4.11).
    pub fn meets_wcag_contrast(&self, background: Color) -> bool {
        Self::contrast_ratio(self.color, background) >= 3.0
    }
}

// ---------------------------------------------------------------------------
// 5. Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_focusable_covers_every_widget_kind() {
        let expected = [
            (WidgetKind::Window, false),
            (WidgetKind::Container, false),
            (WidgetKind::Label, false),
            (WidgetKind::Button, true),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::RadioButton, true),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::Slider, true),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::SpinBox, true),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::Separator, false),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::GroupBox, false),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::Tabs, true),
            #[cfg(feature = "widgets-media")]
            (WidgetKind::Image, false),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::DatePicker, true),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::LinkLabel, true),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::ListView, true),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::TreeView, true),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::SplitPane, false),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::FileChooserDialog, true),
            #[cfg(feature = "widgets-containers")]
            (WidgetKind::AlertDialog, true),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::TextInput, true),
            #[cfg(feature = "widgets-text")]
            (WidgetKind::TextArea, true),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::VulkanCanvas, false),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::GpuCanvas, false),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::Checkbox, true),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::ComboBox, true),
            #[cfg(feature = "widgets-range")]
            (WidgetKind::ProgressBar, false),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::DataList, true),
            #[cfg(feature = "widgets-data")]
            (WidgetKind::DataGrid, true),
            #[cfg(feature = "widgets-canvas")]
            (WidgetKind::Canvas, true),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::ColorDialog, true),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::FontDialog, true),
            (WidgetKind::Toolbar, false),
            #[cfg(feature = "widgets-pickers")]
            (WidgetKind::Calendar, true),
            #[cfg(feature = "widgets-choice")]
            (WidgetKind::MultiSelect, true),
        ];

        // Canary: the table must stay in lockstep with the abstractable set.
        assert_eq!(expected.len(), abstractable_widget_types().len());
        for (kind, focusable) in expected {
            assert_eq!(default_focusable(kind), focusable, "default for {kind:?}");
        }
    }

    #[test]
    fn explicit_override_wins_over_the_per_kind_default() {
        let mut label = WidgetSpec::new(WidgetId(1), WidgetKind::Label);
        assert!(!is_focusable(&label));
        label.focusable = Some(true);
        assert!(is_focusable(&label));

        let mut button = WidgetSpec::new(WidgetId(2), WidgetKind::Button);
        assert!(is_focusable(&button));
        button.focusable = Some(false);
        assert!(!is_focusable(&button));

        #[cfg(all(feature = "widgets-canvas", not(test_standalone)))]
        {
            for kind in [
                WidgetKind::VulkanCanvas,
                WidgetKind::MetalCanvas,
                WidgetKind::GpuCanvas,
            ] {
                let mut canvas = WidgetSpec::new(WidgetId(3), kind);
                assert!(!is_focusable(&canvas), "{kind:?} defaults to non-focusable");
                canvas.focusable = Some(true);
                assert!(is_focusable(&canvas), "{kind:?} can opt into focus");
                canvas.focusable = Some(false);
                assert!(!is_focusable(&canvas), "{kind:?} can opt back out");
            }
        }
    }

    #[test]
    fn focus_direction_properties_and_invariants() {
        assert!(FocusDirection::Up.is_directional());
        assert!(FocusDirection::Down.is_directional());
        assert!(FocusDirection::Left.is_directional());
        assert!(FocusDirection::Right.is_directional());
        assert!(!FocusDirection::TabNext.is_directional());
        assert!(!FocusDirection::TabPrev.is_directional());

        assert!(FocusDirection::TabNext.is_tab());
        assert!(FocusDirection::TabPrev.is_tab());
        assert!(!FocusDirection::Up.is_tab());

        assert_eq!(FocusDirection::Up.opposite(), FocusDirection::Down);
        assert_eq!(FocusDirection::Down.opposite(), FocusDirection::Up);
        assert_eq!(FocusDirection::Left.opposite(), FocusDirection::Right);
        assert_eq!(FocusDirection::Right.opposite(), FocusDirection::Left);
        assert_eq!(FocusDirection::TabNext.opposite(), FocusDirection::TabPrev);
        assert_eq!(FocusDirection::TabPrev.opposite(), FocusDirection::TabNext);

        assert_eq!(FocusDirection::Up.unit_vector(), Some((0, -1)));
        assert_eq!(FocusDirection::Down.unit_vector(), Some((0, 1)));
        assert_eq!(FocusDirection::Left.unit_vector(), Some((-1, 0)));
        assert_eq!(FocusDirection::Right.unit_vector(), Some((1, 0)));
        assert_eq!(FocusDirection::TabNext.unit_vector(), None);
    }

    #[test]
    fn focus_rect_geometry_and_queries() {
        let r = FocusRect::new(10, 20, 100, 50);
        assert_eq!(r.left(), 10);
        assert_eq!(r.top(), 20);
        assert_eq!(r.right(), 110);
        assert_eq!(r.bottom(), 70);
        assert_eq!(r.center_x(), 60.0);
        assert_eq!(r.center_y(), 45.0);
        assert_eq!(r.center(), (60.0, 45.0));
        assert!(!r.is_empty());

        assert!(r.contains_point(10, 20));
        assert!(r.contains_point(109, 69));
        assert!(!r.contains_point(110, 70));
        assert!(!r.contains_point(9, 20));

        let intersecting = FocusRect::new(50, 40, 80, 60);
        assert!(r.intersects(&intersecting));
        assert!(intersecting.intersects(&r));

        let disjoint = FocusRect::new(200, 200, 30, 30);
        assert!(!r.intersects(&disjoint));

        let empty = FocusRect::new(0, 0, 0, 0);
        assert!(empty.is_empty());
    }

    #[test]
    fn directional_2d_horizontal_row_navigation() {
        // Layout: [Btn1 (10..60)] -- [Btn2 (80..130)] -- [Btn3 (150..200)] all at y=20..50
        let b1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 20, 50, 30));
        let b2 = FocusCandidate::new(WidgetId(2), FocusRect::new(80, 20, 50, 30));
        let b3 = FocusCandidate::new(WidgetId(3), FocusRect::new(150, 20, 50, 30));
        let candidates = [b1.clone(), b2.clone(), b3.clone()];

        // Moving Right: b1 -> b2 -> b3
        let next_from_b1 = find_next_focus_2d(&b1.rect, &candidates, FocusDirection::Right, false);
        assert_eq!(next_from_b1.map(|c| c.id), Some(WidgetId(2)));

        let next_from_b2 = find_next_focus_2d(&b2.rect, &candidates, FocusDirection::Right, false);
        assert_eq!(next_from_b2.map(|c| c.id), Some(WidgetId(3)));

        let next_from_b3_no_wrap =
            find_next_focus_2d(&b3.rect, &candidates, FocusDirection::Right, false);
        assert_eq!(next_from_b3_no_wrap, None);

        // Moving Right with wrap-around: b3 wraps back to b1
        let next_from_b3_wrap =
            find_next_focus_2d(&b3.rect, &candidates, FocusDirection::Right, true);
        assert_eq!(next_from_b3_wrap.map(|c| c.id), Some(WidgetId(1)));

        // Moving Left: b3 -> b2 -> b1
        let prev_from_b3 = find_next_focus_2d(&b3.rect, &candidates, FocusDirection::Left, false);
        assert_eq!(prev_from_b3.map(|c| c.id), Some(WidgetId(2)));

        let prev_from_b2 = find_next_focus_2d(&b2.rect, &candidates, FocusDirection::Left, false);
        assert_eq!(prev_from_b2.map(|c| c.id), Some(WidgetId(1)));

        // Moving Left with wrap-around: b1 wraps to b3
        let prev_from_b1_wrap =
            find_next_focus_2d(&b1.rect, &candidates, FocusDirection::Left, true);
        assert_eq!(prev_from_b1_wrap.map(|c| c.id), Some(WidgetId(3)));
    }

    #[test]
    fn directional_2d_vertical_column_navigation() {
        // Layout: [Row1 (y=10..40)], [Row2 (y=60..90)], [Row3 (y=110..140)] all at x=10..100
        let r1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 90, 30));
        let r2 = FocusCandidate::new(WidgetId(2), FocusRect::new(10, 60, 90, 30));
        let r3 = FocusCandidate::new(WidgetId(3), FocusRect::new(10, 110, 90, 30));
        let candidates = [r1.clone(), r2.clone(), r3.clone()];

        // Moving Down: r1 -> r2 -> r3
        let next_down_1 = find_next_focus_2d(&r1.rect, &candidates, FocusDirection::Down, false);
        assert_eq!(next_down_1.map(|c| c.id), Some(WidgetId(2)));

        let next_down_2 = find_next_focus_2d(&r2.rect, &candidates, FocusDirection::Down, false);
        assert_eq!(next_down_2.map(|c| c.id), Some(WidgetId(3)));

        // Wrap around downwards: r3 wraps to r1
        let next_down_3_wrap =
            find_next_focus_2d(&r3.rect, &candidates, FocusDirection::Down, true);
        assert_eq!(next_down_3_wrap.map(|c| c.id), Some(WidgetId(1)));

        // Moving Up: r3 -> r2 -> r1
        let next_up_3 = find_next_focus_2d(&r3.rect, &candidates, FocusDirection::Up, false);
        assert_eq!(next_up_3.map(|c| c.id), Some(WidgetId(2)));

        // Wrap around upwards: r1 wraps to r3
        let next_up_1_wrap = find_next_focus_2d(&r1.rect, &candidates, FocusDirection::Up, true);
        assert_eq!(next_up_1_wrap.map(|c| c.id), Some(WidgetId(3)));
    }

    #[test]
    fn directional_2d_grid_navigation() {
        // 2x2 Grid:
        // [A (10, 10, 40, 40)]  [B (70, 10, 40, 40)]
        // [C (10, 70, 40, 40)]  [D (70, 70, 40, 40)]
        let a = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 40, 40));
        let b = FocusCandidate::new(WidgetId(2), FocusRect::new(70, 10, 40, 40));
        let c = FocusCandidate::new(WidgetId(3), FocusRect::new(10, 70, 40, 40));
        let d = FocusCandidate::new(WidgetId(4), FocusRect::new(70, 70, 40, 40));
        let grid = [a.clone(), b.clone(), c.clone(), d.clone()];

        // From A: Right -> B, Down -> C
        assert_eq!(
            find_next_focus_2d(&a.rect, &grid, FocusDirection::Right, false).map(|x| x.id),
            Some(WidgetId(2))
        );
        assert_eq!(
            find_next_focus_2d(&a.rect, &grid, FocusDirection::Down, false).map(|x| x.id),
            Some(WidgetId(3))
        );

        // From B: Left -> A, Down -> D
        assert_eq!(
            find_next_focus_2d(&b.rect, &grid, FocusDirection::Left, false).map(|x| x.id),
            Some(WidgetId(1))
        );
        assert_eq!(
            find_next_focus_2d(&b.rect, &grid, FocusDirection::Down, false).map(|x| x.id),
            Some(WidgetId(4))
        );

        // From C: Up -> A, Right -> D
        assert_eq!(
            find_next_focus_2d(&c.rect, &grid, FocusDirection::Up, false).map(|x| x.id),
            Some(WidgetId(1))
        );
        assert_eq!(
            find_next_focus_2d(&c.rect, &grid, FocusDirection::Right, false).map(|x| x.id),
            Some(WidgetId(4))
        );

        // From D: Up -> B, Left -> C
        assert_eq!(
            find_next_focus_2d(&d.rect, &grid, FocusDirection::Up, false).map(|x| x.id),
            Some(WidgetId(2))
        );
        assert_eq!(
            find_next_focus_2d(&d.rect, &grid, FocusDirection::Left, false).map(|x| x.id),
            Some(WidgetId(3))
        );
    }

    #[test]
    fn directional_beam_projection_prefers_in_beam_over_diagonal() {
        // Source: S at (10, 10, 50, 30)
        // Candidate 1 (In beam, farther): (120, 10, 50, 30) - shares Y interval [10, 40]
        // Candidate 2 (Off beam / diagonal, closer Euclidean distance): (70, 70, 50, 30)
        let s = FocusRect::new(10, 10, 50, 30);
        let in_beam = FocusCandidate::new(WidgetId(1), FocusRect::new(120, 10, 50, 30));
        let off_beam = FocusCandidate::new(WidgetId(2), FocusRect::new(70, 70, 50, 30));
        let candidates = [off_beam.clone(), in_beam.clone()];

        let target = find_next_focus_2d(&s, &candidates, FocusDirection::Right, false);
        assert_eq!(
            target.map(|c| c.id),
            Some(WidgetId(1)),
            "In-beam projection must win over diagonal target"
        );
    }

    #[test]
    fn directional_navigation_skips_unfocusable_candidates() {
        let b1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 50, 30));
        let b2_disabled =
            FocusCandidate::new(WidgetId(2), FocusRect::new(80, 10, 50, 30)).with_focusable(false);
        let b3 = FocusCandidate::new(WidgetId(3), FocusRect::new(150, 10, 50, 30));
        let candidates = [b1.clone(), b2_disabled, b3.clone()];

        let next = find_next_focus_2d(&b1.rect, &candidates, FocusDirection::Right, false);
        assert_eq!(
            next.map(|c| c.id),
            Some(WidgetId(3)),
            "Must jump over disabled/unfocusable candidate"
        );
    }

    #[test]
    fn tab_navigation_sequence_and_wrap_around() {
        let c1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 40, 20));
        let c2 = FocusCandidate::new(WidgetId(2), FocusRect::new(60, 10, 40, 20));
        let c3 = FocusCandidate::new(WidgetId(3), FocusRect::new(10, 40, 40, 20));
        let candidates = [c1.clone(), c2.clone(), c3.clone()];

        // Natural reading order: c1 -> c2 -> c3
        let t1 = find_next_focus_tab(
            Some(&WidgetId(1)),
            &candidates,
            FocusDirection::TabNext,
            true,
        );
        assert_eq!(t1.map(|c| c.id), Some(WidgetId(2)));

        let t2 = find_next_focus_tab(
            Some(&WidgetId(2)),
            &candidates,
            FocusDirection::TabNext,
            true,
        );
        assert_eq!(t2.map(|c| c.id), Some(WidgetId(3)));

        // Wrap around to first
        let t3 = find_next_focus_tab(
            Some(&WidgetId(3)),
            &candidates,
            FocusDirection::TabNext,
            true,
        );
        assert_eq!(t3.map(|c| c.id), Some(WidgetId(1)));

        // Backward tab: c1 wraps to c3
        let prev = find_next_focus_tab(
            Some(&WidgetId(1)),
            &candidates,
            FocusDirection::TabPrev,
            true,
        );
        assert_eq!(prev.map(|c| c.id), Some(WidgetId(3)));
    }

    #[test]
    fn tab_navigation_explicit_tab_indices_take_priority() {
        let c1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 40, 20)).with_tab_index(2);
        let c2 = FocusCandidate::new(WidgetId(2), FocusRect::new(60, 10, 40, 20)).with_tab_index(1);
        let candidates = [c1.clone(), c2.clone()];

        // Explicit tab index 1 (c2) navigates before tab index 2 (c1)
        let first = find_next_focus_tab(None, &candidates, FocusDirection::TabNext, true);
        assert_eq!(first.map(|c| c.id), Some(WidgetId(2)));

        let second = find_next_focus_tab(
            Some(&WidgetId(2)),
            &candidates,
            FocusDirection::TabNext,
            true,
        );
        assert_eq!(second.map(|c| c.id), Some(WidgetId(1)));
    }

    #[test]
    fn focus_ring_metrics_presets_and_bounds() {
        let win = FocusRingMetrics::win32();
        assert_eq!(win.thickness, 2.0);
        assert_eq!(win.offset, 1.0);
        assert_eq!(win.style, FocusRingStyle::Solid);

        let classic = FocusRingMetrics::win32_classic();
        assert_eq!(classic.style, FocusRingStyle::Dotted);
        assert_eq!(classic.thickness, 1.0);

        let gtk = FocusRingMetrics::gtk();
        assert_eq!(gtk.thickness, 2.0);
        assert_eq!(gtk.offset, 2.0);

        let cocoa = FocusRingMetrics::cocoa();
        assert_eq!(cocoa.thickness, 3.0);
        assert_eq!(cocoa.offset, 1.0);

        let hc = FocusRingMetrics::high_contrast();
        assert_eq!(hc.style, FocusRingStyle::DoubleRing);
        assert!(hc.secondary_color.is_some());

        // Bounds calculations
        let widget = FocusRect::new(20, 30, 100, 40);
        let outer = gtk.compute_outer_bounds(widget);
        // gtk: offset = 2.0, thickness = 2.0 -> expansion = 4
        assert_eq!(outer, FocusRect::new(16, 26, 108, 48));

        let inner = gtk.compute_inner_bounds(widget);
        // offset = 2.0 -> inner expansion = 2
        assert_eq!(inner, FocusRect::new(18, 28, 104, 44));

        let stroke = gtk.compute_ring_rect(widget);
        // dist = round(2.0 + 1.0) = 3
        assert_eq!(stroke, FocusRect::new(17, 27, 106, 46));
    }

    #[test]
    fn focus_ring_wcag_luminance_and_contrast() {
        let white = Color::rgb(255, 255, 255);
        let black = Color::rgb(0, 0, 0);

        let lum_white = FocusRingMetrics::relative_luminance(white);
        let lum_black = FocusRingMetrics::relative_luminance(black);
        assert!((lum_white - 1.0).abs() < 1e-4);
        assert!(lum_black.abs() < 1e-4);

        // Maximum contrast ratio 21:1
        let ratio_bw = FocusRingMetrics::contrast_ratio(white, black);
        assert!((ratio_bw - 21.0).abs() < 0.1);

        // Identical colors have contrast 1:1
        let ratio_same = FocusRingMetrics::contrast_ratio(white, white);
        assert!((ratio_same - 1.0).abs() < 1e-4);

        // High contrast preset meets WCAG AA on black and white backgrounds
        let hc = FocusRingMetrics::high_contrast();
        assert!(hc.meets_wcag_contrast(black));

        let win = FocusRingMetrics::win32();
        assert!(win.meets_wcag_contrast(white));
    }

    #[test]
    fn aspect_ratio_calculation_and_distance_weighting() {
        let square = FocusRect::new(0, 0, 50, 50);
        let wide = FocusRect::new(0, 0, 200, 50);
        let tall = FocusRect::new(0, 0, 50, 200);

        assert!((square.aspect_ratio() - 1.0).abs() < 1e-6);
        assert!((wide.aspect_ratio() - 4.0).abs() < 1e-6);
        assert!((tall.aspect_ratio() - 0.25).abs() < 1e-6);

        // Aspect ratio with zero or negative height falls back to 1.0
        let zero_h = FocusRect::new(0, 0, 100, 0);
        assert!((zero_h.aspect_ratio() - 1.0).abs() < 1e-6);

        // Scenario: Source control at (0, 0, 50, 50)
        // Two candidates to the right:
        // Candidate 1 (narrow tall button): at (100, 60, 20, 50), off-beam, AR = 0.4
        // Candidate 2 (wide card): at (100, 70, 200, 40), off-beam, AR = 5.0
        let source = FocusRect::new(0, 0, 50, 50);
        let tall_cand = FocusCandidate::new(WidgetId(1), FocusRect::new(100, 60, 20, 50));
        let wide_cand = FocusCandidate::new(WidgetId(2), FocusRect::new(100, 70, 200, 40));
        let candidates = [tall_cand.clone(), wide_cand.clone()];

        // With standard options (aspect_ratio_weight = 0.0), tall candidate has slightly lower orthogonal gap (55 vs 60)
        let unweighted = find_next_focus_2d_options(
            &source,
            &candidates,
            FocusDirection::Right,
            false,
            &ProjectionOptions::standard(),
        );
        assert_eq!(unweighted.map(|c| c.id), Some(WidgetId(1)));

        // With aspect-ratio weighting (aspect_ratio_weight = 1.0), wide candidate's orthogonal penalty
        // is divided by 5.0, making it win over tall candidate!
        let weighted = find_next_focus_2d_options(
            &source,
            &candidates,
            FocusDirection::Right,
            false,
            &ProjectionOptions::with_aspect_ratio_weighting(1.0),
        );
        assert_eq!(weighted.map(|c| c.id), Some(WidgetId(2)));
    }

    #[test]
    fn grid_multi_column_navigation_and_wrap_modes() {
        // 3 columns x 3 rows grid:
        // [1, 2, 3]
        // [4, 5, 6]
        // [7, 8, 9]
        let mut candidates = Vec::new();
        for id in 1..=9 {
            let row = (id - 1) / 3;
            let col = (id - 1) % 3;
            candidates.push(FocusCandidate::new(
                WidgetId(id),
                FocusRect::new(col as i32 * 60, row as i32 * 40, 50, 30),
            ));
        }

        // Test GridWrapMode::None (default)
        let grid_none = FocusGrid::from_candidates(3, candidates.clone());
        assert_eq!(grid_none.columns, 3);
        assert_eq!(grid_none.rows, 3);

        // Within boundaries
        assert_eq!(
            grid_none
                .navigate_step(&WidgetId(1), FocusDirection::Right, 1)
                .map(|c| c.id),
            Some(WidgetId(2))
        );
        assert_eq!(
            grid_none
                .navigate_step(&WidgetId(1), FocusDirection::Down, 1)
                .map(|c| c.id),
            Some(WidgetId(4))
        );

        // Clamping at boundaries (None mode)
        assert_eq!(
            grid_none.navigate_step(&WidgetId(3), FocusDirection::Right, 1),
            None
        );
        assert_eq!(
            grid_none.navigate_step(&WidgetId(1), FocusDirection::Left, 1),
            None
        );
        assert_eq!(
            grid_none.navigate_step(&WidgetId(7), FocusDirection::Down, 1),
            None
        );
        assert_eq!(
            grid_none.navigate_step(&WidgetId(2), FocusDirection::Up, 1),
            None
        );

        // Test GridWrapMode::Axis (toroidal within row/column)
        let grid_axis = grid_none.clone().with_wrap_mode(GridWrapMode::Axis);
        assert_eq!(
            grid_axis
                .navigate_step(&WidgetId(3), FocusDirection::Right, 1)
                .map(|c| c.id),
            Some(WidgetId(1)),
            "Row wraps back to column 0 in Axis mode"
        );
        assert_eq!(
            grid_axis
                .navigate_step(&WidgetId(1), FocusDirection::Left, 1)
                .map(|c| c.id),
            Some(WidgetId(3)),
            "Row wraps back to column 2 in Axis mode"
        );
        assert_eq!(
            grid_axis
                .navigate_step(&WidgetId(8), FocusDirection::Down, 1)
                .map(|c| c.id),
            Some(WidgetId(2)),
            "Column wraps back to row 0 in Axis mode"
        );
        assert_eq!(
            grid_axis
                .navigate_step(&WidgetId(2), FocusDirection::Up, 1)
                .map(|c| c.id),
            Some(WidgetId(8)),
            "Column wraps back to bottom row in Axis mode"
        );

        // Test GridWrapMode::Flow (continuous reading order)
        let grid_flow = grid_none.clone().with_wrap_mode(GridWrapMode::Flow);
        assert_eq!(
            grid_flow
                .navigate_step(&WidgetId(3), FocusDirection::Right, 1)
                .map(|c| c.id),
            Some(WidgetId(4)),
            "End of row wraps to beginning of next row in Flow mode"
        );
        assert_eq!(
            grid_flow
                .navigate_step(&WidgetId(4), FocusDirection::Left, 1)
                .map(|c| c.id),
            Some(WidgetId(3)),
            "Start of row wraps to end of previous row in Flow mode"
        );
        assert_eq!(
            grid_flow
                .navigate_step(&WidgetId(9), FocusDirection::Right, 1)
                .map(|c| c.id),
            Some(WidgetId(1)),
            "End of grid wraps to first item in Flow mode"
        );
        assert_eq!(
            grid_flow
                .navigate_step(&WidgetId(1), FocusDirection::Left, 1)
                .map(|c| c.id),
            Some(WidgetId(9)),
            "Start of grid wraps to last item in Flow mode"
        );
    }

    #[test]
    fn grid_navigation_acceleration() {
        let mut accel = GridAccelerator::new(2, 2, 6);
        assert_eq!(accel.current_step(), 1);

        // First press Right
        assert_eq!(accel.record_step(FocusDirection::Right), 1);
        // Second press Right (hits threshold 2)
        assert_eq!(accel.record_step(FocusDirection::Right), 1);
        // Third press Right (accelerates: 1 + 1*2 = 3)
        assert_eq!(accel.record_step(FocusDirection::Right), 3);
        // Fourth press Right (accelerates: 1 + 2*2 = 5)
        assert_eq!(accel.record_step(FocusDirection::Right), 5);
        // Fifth press Right (caps at max_step 6)
        assert_eq!(accel.record_step(FocusDirection::Right), 6);

        // Direction change to Down resets consecutive count
        assert_eq!(accel.record_step(FocusDirection::Down), 1);

        // Accelerated grid navigation across a 6x6 grid
        let mut candidates = Vec::new();
        for id in 1..=36 {
            let row = (id - 1) / 6;
            let col = (id - 1) % 6;
            candidates.push(FocusCandidate::new(
                WidgetId(id),
                FocusRect::new(col as i32 * 50, row as i32 * 50, 40, 40),
            ));
        }

        let mut grid = FocusGrid::from_candidates(6, candidates)
            .with_accelerator(GridAccelerator::new(1, 2, 4));

        // Start at Widget 1 (col 0, row 0)
        // Step 1: step = 1 -> moves to Widget 2 (col 1, row 0)
        let n1 = grid.navigate_accelerated(&WidgetId(1), FocusDirection::Right);
        assert_eq!(n1.map(|c| c.id), Some(WidgetId(2)));

        // Step 2: consecutive = 2 > threshold 1 -> step = 1 + 1*2 = 3 -> moves from Widget 2 by 3 to Widget 5 (col 4, row 0)!
        let n2 = grid.navigate_accelerated(&WidgetId(2), FocusDirection::Right);
        assert_eq!(n2.map(|c| c.id), Some(WidgetId(5)));
    }

    #[test]
    fn grid_skips_unfocusable_and_empty_cells() {
        // 3x3 grid:
        // [1 (enabled), 2 (disabled), 3 (empty/None)]
        // [4 (enabled), 5 (enabled),  6 (enabled)]
        let mut grid = FocusGrid::new(3, 3);
        grid.set_cell(
            0,
            0,
            Some(FocusCandidate::new(
                WidgetId(1),
                FocusRect::new(0, 0, 40, 30),
            )),
        );
        grid.set_cell(
            1,
            0,
            Some(
                FocusCandidate::new(WidgetId(2), FocusRect::new(50, 0, 40, 30))
                    .with_focusable(false),
            ),
        );
        grid.set_cell(2, 0, None); // empty cell

        grid.set_cell(
            0,
            1,
            Some(FocusCandidate::new(
                WidgetId(4),
                FocusRect::new(0, 40, 40, 30),
            )),
        );
        grid.set_cell(
            1,
            1,
            Some(FocusCandidate::new(
                WidgetId(5),
                FocusRect::new(50, 40, 40, 30),
            )),
        );

        // In None mode, moving Right from 1 cannot land on 2 (disabled) or 3 (empty), returns None
        assert_eq!(
            grid.navigate_step(&WidgetId(1), FocusDirection::Right, 1),
            None
        );

        // In Flow mode, moving Right from 1 skips disabled 2 and empty 3, wrapping to row 1 col 0 (Widget 4)!
        let grid_flow = grid.clone().with_wrap_mode(GridWrapMode::Flow);
        assert_eq!(
            grid_flow
                .navigate_step(&WidgetId(1), FocusDirection::Right, 1)
                .map(|c| c.id),
            Some(WidgetId(4))
        );
    }

    #[test]
    fn directional_focus_trap_containment_and_policies() {
        // Layout:
        // Dialog trap contains controls [1, 2, 3]
        // Outside the dialog is control 4
        let c1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 40, 20));
        let c2 = FocusCandidate::new(WidgetId(2), FocusRect::new(60, 10, 40, 20));
        let c3 = FocusCandidate::new(WidgetId(3), FocusRect::new(110, 10, 40, 20));
        let c4 = FocusCandidate::new(WidgetId(4), FocusRect::new(200, 10, 40, 20)); // outside trap
        let candidates = [c1.clone(), c2.clone(), c3.clone(), c4.clone()];

        // 1. Wrap policy (default): moving Right from c3 wraps to c1 within trap, ignoring c4
        let trap_wrap = FocusTrap::new(vec![WidgetId(1), WidgetId(2), WidgetId(3)])
            .with_boundary_policy(FocusTrapBoundaryPolicy::Wrap);

        let out1 = trap_wrap.navigate(&WidgetId(2), &c2.rect, &candidates, FocusDirection::Right);
        assert_eq!(out1, FocusTrapOutcome::Moved(&c3));

        let out2 = trap_wrap.navigate(&WidgetId(3), &c3.rect, &candidates, FocusDirection::Right);
        assert_eq!(out2, FocusTrapOutcome::Wrapped(&c1));

        let out_tab_prev =
            trap_wrap.navigate(&WidgetId(1), &c1.rect, &candidates, FocusDirection::TabPrev);
        assert_eq!(out_tab_prev, FocusTrapOutcome::Wrapped(&c3));

        // 2. Clamp policy: moving Right from c3 clamps at c3
        let trap_clamp = trap_wrap
            .clone()
            .with_boundary_policy(FocusTrapBoundaryPolicy::Clamp);
        let out_clamp =
            trap_clamp.navigate(&WidgetId(3), &c3.rect, &candidates, FocusDirection::Right);
        assert_eq!(out_clamp, FocusTrapOutcome::Clamped(&c3));

        // 3. Stop policy: moving Right from c3 returns Stopped
        let trap_stop = trap_wrap
            .clone()
            .with_boundary_policy(FocusTrapBoundaryPolicy::Stop);
        let out_stop =
            trap_stop.navigate(&WidgetId(3), &c3.rect, &candidates, FocusDirection::Right);
        assert_eq!(out_stop, FocusTrapOutcome::Stopped);

        // 4. Directional Exit: allow escaping Right
        let trap_exit = trap_wrap.clone().with_exit_direction(FocusDirection::Right);
        let out_exit =
            trap_exit.navigate(&WidgetId(3), &c3.rect, &candidates, FocusDirection::Right);
        assert_eq!(out_exit, FocusTrapOutcome::Exited(&c4));

        // 5. Inactive trap allows unconstrained navigation
        let mut trap_inactive = trap_wrap.clone();
        trap_inactive.deactivate();
        let out_inactive =
            trap_inactive.navigate(&WidgetId(3), &c3.rect, &candidates, FocusDirection::Right);
        assert_eq!(out_inactive, FocusTrapOutcome::Moved(&c4));
    }
}
