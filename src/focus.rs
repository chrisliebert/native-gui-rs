//! Focus and tab-order model (CAP-002, CAP-002b).
//!
//! Portable focusability (per-kind defaults plus a `WidgetSpec` override),
//! 2D directional projection navigation engine ([`FocusDirection::Up`],
//! [`FocusDirection::Down`], [`FocusDirection::Left`], [`FocusDirection::Right`]),
//! sequential tab traversal ([`FocusDirection::TabNext`], [`FocusDirection::TabPrev`]),
//! spatial candidate scoring, and focus ring styling metrics conforming to
//! platform guidelines and WCAG 2.4.7 / 2.4.11 / 2.4.13 requirements.
//!
//! See `docs/decisions/cap-002b-native-focus-contract.md` for the normative contract.

#[cfg(not(test_standalone))]
use crate::widgets::{abstractable_widget_types, CanvasRect, Color, WidgetId, WidgetKind, WidgetSpec};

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
        Checkbox,
        ComboBox,
        ProgressBar,
        DataList,
        DataGrid,
        Canvas,
        ColorDialog,
        FontDialog,
        Toolbar,
        Calendar,
    }

    pub fn abstractable_widget_types() -> &'static [WidgetKind] {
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
            WidgetKind::Canvas,
            WidgetKind::ColorDialog,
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
// 1. Natural Focusability Vocabulary (CAP-002 / CAP-002b §2.1)
// ---------------------------------------------------------------------------

/// Whether a widget kind is keyboard-focusable by default.
///
/// Layout, decoration, and static display kinds are not focusable;
/// interactive controls are. The match is exhaustive on purpose: adding a
/// `WidgetKind` fails to compile until its default has been chosen.
pub fn default_focusable(kind: WidgetKind) -> bool {
    match kind {
        WidgetKind::Window
        | WidgetKind::Container
        | WidgetKind::Label
        | WidgetKind::Separator
        | WidgetKind::GroupBox
        | WidgetKind::Image
        | WidgetKind::ProgressBar
        | WidgetKind::SplitPane
        | WidgetKind::VulkanCanvas
        | WidgetKind::Toolbar => false,
        WidgetKind::Button
        | WidgetKind::Checkbox
        | WidgetKind::RadioButton
        | WidgetKind::Slider
        | WidgetKind::SpinBox
        | WidgetKind::ComboBox
        | WidgetKind::TextInput
        | WidgetKind::TextArea
        | WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataList
        | WidgetKind::DataGrid
        | WidgetKind::Tabs
        | WidgetKind::DatePicker
        | WidgetKind::LinkLabel
        | WidgetKind::FileChooserDialog
        | WidgetKind::AlertDialog
        | WidgetKind::ColorDialog
        | WidgetKind::FontDialog
        | WidgetKind::Canvas
        | WidgetKind::Calendar => true,
    }
}

/// Resolves a widget's focusability: the explicit `WidgetSpec.focusable`
/// override when present, otherwise the per-kind default.
pub fn is_focusable(spec: &WidgetSpec) -> bool {
    spec.focusable
        .unwrap_or_else(|| default_focusable(spec.kind))
}

// ---------------------------------------------------------------------------
// 2. Focus Direction & Geometry (CAP-002b)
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
// 3. 2D Directional Projection Navigation Engine (CAP-002b)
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

/// Computes the directional projection score from `source` to `target` in `direction`.
///
/// Returns `None` if `target` does not lie in the forward navigation half-plane or is degenerate.
pub fn compute_projection_score(
    source: &FocusRect,
    target: &FocusRect,
    direction: FocusDirection,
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

            let weighted_score = if in_beam {
                13.0 * primary_distance + orthogonal_distance - (overlap * 0.1)
            } else {
                13.0 * primary_distance + 5.0 * orthogonal_distance + 1000.0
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

            let weighted_score = if in_beam {
                13.0 * primary_distance + orthogonal_distance - (overlap * 0.1)
            } else {
                13.0 * primary_distance + 5.0 * orthogonal_distance + 1000.0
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

            let weighted_score = if in_beam {
                13.0 * primary_distance + orthogonal_distance - (overlap * 0.1)
            } else {
                13.0 * primary_distance + 5.0 * orthogonal_distance + 1000.0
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

            let weighted_score = if in_beam {
                13.0 * primary_distance + orthogonal_distance - (overlap * 0.1)
            } else {
                13.0 * primary_distance + 5.0 * orthogonal_distance + 1000.0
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

/// Finds the next focus target in 2D spatial layout using directional beam projection.
///
/// If no candidate lies directly in the specified direction and `wrap_around` is `true`,
/// wraps to the opposite boundary of the layout.
pub fn find_next_focus_2d<'a, T: Clone>(
    current_rect: &FocusRect,
    candidates: &'a [FocusCandidate<T>],
    direction: FocusDirection,
    wrap_around: bool,
) -> Option<&'a FocusCandidate<T>> {
    if !direction.is_directional() || candidates.is_empty() {
        return None;
    }

    let mut best_candidate: Option<(&'a FocusCandidate<T>, FocusProjectionScore)> = None;

    for candidate in candidates {
        if !candidate.focusable || candidate.rect.is_empty() || &candidate.rect == current_rect {
            continue;
        }

        if let Some(score) = compute_projection_score(current_rect, &candidate.rect, direction) {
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
// 4. Focus Ring Styling Metrics & WCAG Conformance (CAP-002b)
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
            color: Color::rgb(255, 255, 255), // Pure White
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
            (WidgetKind::RadioButton, true),
            (WidgetKind::Slider, true),
            (WidgetKind::SpinBox, true),
            (WidgetKind::Separator, false),
            (WidgetKind::GroupBox, false),
            (WidgetKind::Tabs, true),
            (WidgetKind::Image, false),
            (WidgetKind::DatePicker, true),
            (WidgetKind::LinkLabel, true),
            (WidgetKind::ListView, true),
            (WidgetKind::TreeView, true),
            (WidgetKind::SplitPane, false),
            (WidgetKind::FileChooserDialog, true),
            (WidgetKind::AlertDialog, true),
            (WidgetKind::TextInput, true),
            (WidgetKind::TextArea, true),
            (WidgetKind::VulkanCanvas, false),
            (WidgetKind::Checkbox, true),
            (WidgetKind::ComboBox, true),
            (WidgetKind::ProgressBar, false),
            (WidgetKind::DataList, true),
            (WidgetKind::DataGrid, true),
            (WidgetKind::Canvas, true),
            (WidgetKind::ColorDialog, true),
            (WidgetKind::FontDialog, true),
            (WidgetKind::Toolbar, false),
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
        let c1 = FocusCandidate::new(WidgetId(1), FocusRect::new(10, 10, 40, 20))
            .with_tab_index(2);
        let c2 = FocusCandidate::new(WidgetId(2), FocusRect::new(60, 10, 40, 20))
            .with_tab_index(1);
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
}
