use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::access::AccessibilitySpec;
use crate::artprov::{ArtCapabilities, IconRole, IconSize, StockIcon};
#[cfg(feature = "async")]
use crate::async_ui::{
    TaskAbortReason, TaskCommand, TaskDrainReport, TaskEvent, UiProxy, DEFAULT_TASK_QUEUE_CAPACITY,
};
use crate::displays::DisplayCapabilities;
#[cfg(feature = "displays")]
use crate::displays::DisplayInfo;
use crate::drag::{
    normalize_kinds, DragCapabilities, DragPayloadKind, DragSourceOptions, DragTargetOptions,
    DropEffect,
};
use crate::error::{GuiError, GuiResult};
use crate::events::{AccessibleNotification, UiEvent};
use crate::image_resource::{
    checked_total_bytes, ImageData, ImageResourceCapabilities, ImageResourceId,
};
use crate::layout::{LayoutNodeId, LayoutTree};
use crate::menus::{MenuId, MenuItemId};
use crate::motion::{ActiveMotion, MotionCapabilities, MotionId, MotionSpec, MOTION_TICK_CADENCE};
use crate::pickers::{ColorDialogData, FontDescriptor, FontDialogData};
#[cfg(feature = "routes")]
use crate::routes::Routes;
use crate::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use crate::timer::{TimerCapabilities, TimerId, TimerSpec, TimerStopPolicy};
use crate::toolbar::{self, ToolId, ToolUpdate, ToolbarItem, ToolbarOrientation};
use crate::tray::{TrayIconId, TrayIconSpec};
#[cfg(feature = "widgets-data")]
use crate::widgets::{diff_rows, ColumnSizingMode, GridCellAttr};

/// Upper bound on how many leading virtual-model rows are snapshotted when
/// `Ui::set_data_grid_model` installs a model, keeping column auto-sizing
/// bounded even for 15k+ row virtual grids.
#[cfg(feature = "widgets-data")]
const MODEL_COLUMN_SIZING_SAMPLE_ROWS: usize = 200;
use crate::widgets::{
    AlertLevel, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, ClipboardImage, Color,
    ColumnSpec, ContainerDirection, ContainerWrap, FileChooserMode, GpuDegradationPolicy,
    GpuSurfaceCapabilities, ImageFit, LabelAlignment, LabelWrap, RichTextImage, RowDelta, RowKey,
    RowSet, ScrollPolicy, TextRun, TreeItem, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};
use crate::windowing::{
    DialogOptions, ShowEffect, Stacking, WindowCapabilities, WindowFocusPolicy, WindowOptions,
    WindowPlacement, WindowRole, WindowShape,
};

type LayoutUpdate = (WidgetId, Option<(i32, i32)>, Option<(i32, i32)>);

/// Native handle information for a `WidgetKind::VulkanCanvas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VulkanCanvasHandle {
    /// Win32 native handles.
    Win32 { hwnd: usize, hinstance: usize },
    /// Wayland native handles.
    Wayland { surface: usize, display: usize },
    /// X11 native handles.
    X11 { window: u64, display: usize },
    /// Mock backend token.
    Mock { token: usize },
}

/// Native handle information for a `WidgetKind::MetalCanvas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetalCanvasHandle {
    /// AppKit `NSView` pointer.
    pub ns_view: usize,
    /// AppKit `CAMetalLayer` pointer.
    pub ca_metal_layer: usize,
    /// System default `MTLDevice` pointer.
    pub mtl_device: usize,
}

/// Control-flow answer for the UI event runners (`*_with` variants).
///
/// [`LoopFlow::Continue`] keeps the runner going; [`LoopFlow::Exit`] stops
/// it after the current event. The `native-gui` facade's `app` module mirrors these
/// values as `app::AppFlow` for its `App` trait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LoopFlow {
    /// Keep dispatching events (the default).
    #[default]
    Continue,
    /// Stop the runner after this event.
    Exit,
}

/// Why a bounded UI run stopped.
///
/// Returned by [`Ui::run_bounded`] and [`Ui::run_bounded_with`], the
/// autoclose-aware runners a capture or smoke harness uses to let an app end
/// its own run instead of being killed by the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStop {
    /// The runner saw [`UiEvent::WindowClosed`].
    WindowClosed,
    /// The handler answered [`LoopFlow::Exit`].
    Exit,
    /// The autoclose budget elapsed first; the window is still open.
    TimedOut,
}

/// Style modifiers for a single styled text measurement.
///
/// Used by [`TextMeasure::measure_text_style`] so callers such as
/// `Ui::auto_size_data_grid_columns` can measure headers and cells with the
/// same weight, slant, and point size the backend paints them with.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextMeasureStyle {
    /// Draw with a bold face.
    pub bold: bool,
    /// Draw with an italic face.
    pub italic: bool,
    /// Explicit point size override; `None` uses the widget's active font size.
    pub font_size_pt: Option<f32>,
}

impl TextMeasureStyle {
    /// Creates a neutral style that matches the widget's active font.
    pub const fn new() -> Self {
        Self {
            bold: false,
            italic: false,
            font_size_pt: None,
        }
    }

    /// Sets the bold weight flag.
    pub const fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Sets the italic slant flag.
    pub const fn italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Sets an explicit point size override.
    pub const fn font_size_pt(mut self, size: Option<f32>) -> Self {
        self.font_size_pt = size;
        self
    }
}

/// Deterministic proportional-text size approximation for lanes that do not
/// expose per-string native metrics (Mock, Web, TUI, and defensive fallback).
///
/// Mirrors the active point size and style flags so theme typography changes
/// (for example 13 pt to 18 pt) scale the result proportionally.
pub fn approximate_text_measure(
    text: &str,
    style: TextMeasureStyle,
    base_font_size_pt: f32,
) -> crate::layout::Size<f32> {
    let base = if base_font_size_pt.is_finite() && base_font_size_pt > 0.0 {
        base_font_size_pt
    } else {
        13.0
    };
    let pt = style
        .font_size_pt
        .filter(|size| size.is_finite() && *size > 0.0)
        .unwrap_or(base);
    let px = pt * (96.0 / 72.0);
    let bold = if style.bold { 1.06 } else { 1.0 };
    let italic = if style.italic { 1.03 } else { 1.0 };
    let width = text.chars().count() as f32 * px * 0.60 * bold * italic;
    let height = (px * 1.25).ceil();
    crate::layout::Size::new(width, height)
}

/// Measures text for the shared layout pass (TEXT-004).
///
/// [`Backend`] inherits this trait so the shared layout can ask a lane
/// for a widget's natural text dimensions without widening the backend
/// contract's own method surface.
pub trait TextMeasure {
    /// Measures the logical dimensions of a text-bearing widget given the available space (TEXT-004).
    fn measure_text(
        &self,
        widget_id: crate::widgets::WidgetId,
        known_dimensions: crate::layout::Size<Option<f32>>,
        available_space: crate::layout::Size<crate::layout::AvailableSpace>,
    ) -> Option<crate::layout::Size<f32>>;

    /// Measures a single string using `widget_id`'s active font (theme
    /// typography, DPI, explicit font) plus optional `style` modifiers.
    ///
    /// Returns logical pixels. The default reports `None`, letting callers
    /// fall back to [`approximate_text_measure`].
    fn measure_text_style(
        &self,
        widget_id: crate::widgets::WidgetId,
        text: &str,
        style: TextMeasureStyle,
    ) -> Option<crate::layout::Size<f32>> {
        let _ = (widget_id, text, style);
        None
    }
}

/// The input path actually exercised by an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Simulated,
    SemanticNative,
    HardwareNative,
}

/// Per-widget support for an E2E operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    Supported { mode: InputMode },
    Unsupported { reason: String },
}

/// Independently queried actions and observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Click,
    TypeText,
    Check,
    Text,
    Checked,
    Press,
    Select,
    SetValue,
    Scroll,
    DragTo,
    Close,
    Screenshot,
}

impl Operation {
    /// Stable identifier used by unsupported-operation errors.
    pub fn name(self) -> &'static str {
        match self {
            Self::Click => "e2e.click",
            Self::TypeText => "e2e.type_text",
            Self::Check => "e2e.check",
            Self::Text => "e2e.text",
            Self::Checked => "e2e.checked",
            Self::Press => "e2e.press",
            Self::Select => "e2e.select",
            Self::SetValue => "e2e.set_value",
            Self::Scroll => "e2e.scroll",
            Self::DragTo => "e2e.drag_to",
            Self::Close => "e2e.close",
            Self::Screenshot => "e2e.screenshot",
        }
    }
}

/// Backend contract implemented by platform-specific renderers.
///
/// # Method Groups
///
/// The trait carries 170 items: 167 methods declared here, the two inherited
/// [`TextMeasure`] methods (`measure_text` and `measure_text_style`), and the
/// [`Self::NativeHandle`] associated type. They fall into seventeen subsystems;
/// the groups are stable, and a new method joins an existing group or argues
/// for a new one (see `docs/guides/backend-development.md` section 10 for the
/// expansion governance and Chapter 17 of the book for the narrative
/// walkthrough).
///
/// | Group | Items | Covers |
/// |---|---|---|
/// | Lifecycle & hierarchy | 8 | create, attach child, reparent, show/hide, remove, enable, activate |
/// | Menus & menu items | 10 | menu structure, attachment, item enablement/labels, dynamic insert/remove |
/// | Text & input properties | 13 | text, label alignment/wrap, text selection, completion, placeholder, password mode, rich-text runs/images, monospace, explicit font, live selection readback, native spell checking |
/// | Value & selection properties | 9 | checked, value/range/step, tab labels, selected index/indices, link URL, external URL launcher |
/// | Layout, containers & flow | 16 | size/min size/layout size/client extent, natural size, compressed-size floor, position, flow padding, container direction/wrap/scroll/gap/padding, split divider thickness & ratio |
/// | Collections, grids & trees | 18 | list items, runtime combo-box items, list columns/rows, per-row art-provider icons, selection clearing, anchor/scroll/end visibility, row drag, grid rows/model/metrics/selection, row deltas, tree items |
/// | Calendar & date | 5 | selected dates, bounds, first day of week, selection mode, date value |
/// | Presentation & tool strips | 10 | background, tooltip, alert level, image source/fit, toolbar items/orientation, typed image resources |
/// | System tray & status icons | 6 | tray icon lifecycle, pixels, tooltip, context menu, visibility |
/// | Dialogs & windowing | 12 | confirm dialog, function-style file dialog, close guard, file-chooser mode, color/font dialog data, window min size/resizable, extended window capabilities/options, center on owner, popup dismissal |
/// | Clipboard, drops & data directory | 9 | clipboard text/image, paste image, app data directory, file/URL/text drop targets, MIME drag capabilities/source/target options |
/// | Focus & accessibility | 5 | focus/focusable, accessible name/description, post notification |
/// | Theming & stock art | 9 | theme apply/override/capabilities, system mode/high contrast, stock-art icon set/query, art capabilities |
/// | Events, tasks & lane introspection | 10 | event polling/blocking, wake hook, advanced-control hosting, backend name, timer and motion capabilities/start/scoped start/cancel |
/// | Canvas, GPU & displays | 10 | scenes/surfaces, demo cube, GPU fallback/surface capabilities, display capabilities/enumeration/scale |
/// | Native handles & text measurement | 6 | Vulkan/Metal/GPU canvas native handles and associated type, top-level window handle, inherited `measure_text` / `measure_text_style` |
/// | Screenshot & E2E adapters | 14 | window/widget capture, native readbacks and simulated input, E2E capability/actions/poll |
///
/// # Maintenance
///
/// The counts are verified mechanically - from the repository root:
///
/// ```text
/// python -c "import re;s=open('crates/native-gui-core/src/ui.rs',encoding='utf-8').read();b=s.split('\npub trait Backend: TextMeasure {',1)[1].split('\n}\n',1)[0];t=s.split('\npub trait TextMeasure {',1)[1].split('\n}\n',1)[0];f=lambda x:len(re.findall(r'(?m)^    (?:unsafe )?fn \w+',x));a=len(re.findall(r'(?m)^    type \w+',b));print('Backend %d fns + %d assoc type + %d supertrait fn = %d trait items'%(f(b),a,f(t),f(b)+a+f(t)))"
/// ```
///
/// It must print `Backend 167 fns + 1 assoc type + 2 supertrait fn = 170
/// trait items`; adding, removing, or renaming a method updates this
/// inventory (count and table) in the same commit - see "Backend work" in
/// `CONTRIBUTING.md`.
///
/// # Operational contract (Pre / Post / Inv)
///
/// Every method obeys the same operational semantics; the deterministic
/// contract tests in `tests/functional_flow.rs` and the unit
/// tests in this module pin them:
///
/// - **Pre-conditions.** The widget id names a live widget; a kind-restricted
///   operation is offered only when the kind is inside the property's
///   [`WidgetProperty::applicable_kinds`] row; validated values reject before
///   any mutation (`min <= max`, positive sizes/steps, finite canvas
///   extents, `start <= end`).
/// - **Post-conditions.** A successful call mirrors the new value on the
///   shared [`WidgetSpec`] exactly once and forwards the same value to the
///   native control; an unrelated widget and unrelated native handles are
///   never touched. A refused call is transactional: the shared spec and the
///   backend record are byte-identical to the pre-call state.
/// - **Invariants.** Parent links form a strict acyclic forest (single
///   parentage); [`WidgetId`]s are monotonic and never reused, including
///   after removal; a removed widget takes its whole subtree with it
///   ([`Ui::remove`]); and the shared spec stays in exact sync with the
///   native value the backend reports (the Mock lane asserts full spec
///   equality).
///
/// # FFI memory boundary and ownership
///
/// Chapter 17's first structural invariant (lossless strings, bounded
/// closures) is asserted here so every lane implements the same seam; the
/// digest lives in `docs/reference/architecture.md`:
///
/// - **String encodings.** Every `&str`/`String` crossing this trait is Rust
///   UTF-8, and a lane transcodes it losslessly to its native format at the
///   call site: Win32 builds UTF-16 (NUL-terminated) buffers through its
///   `to_wide` helper, GTK consumes UTF-8 through gtk-rs (which owns the
///   native conversion), and Cocoa builds `NSString`s from UTF-8. Borrowed
///   text is strictly call-scoped: a lane must copy whatever it retains,
///   no borrowed pointer outlives the call, and the [`WidgetSpec`] on the
///   shared side stays the authoritative text.
/// - **Closure lifetimes.** The trait takes and retains no closures.
///   Application callbacks are `'static` values registered on [`Ui`]
///   ([`Ui::on_window_close`], [`Ui::on_window_resize`],
///   [`Ui::on_menu_item_selected`], the `run_until_closed*` handlers), owned
///   by the `Ui` and dispatched from its staged event pump - never invoked
///   directly inside a native signal handler. A lane that reaches a native
///   event loop bridges through state owned for the widget's lifetime (GTK
///   `Rc<RefCell<...>>` captures, Win32 window properties plus
///   `WM_BRIDGED_*` messages), so the native loop can never dispatch into
///   freed application state and no application closure is stored in a
///   `WNDPROC` or a native delegate.
/// - **Ownership and release.** [`Ui`] owns the widget tree and every value
///   through [`WidgetSpec`]; a lane's per-widget state is an implementation
///   record keyed by [`WidgetId`] (never a second source of truth, see the
///   coherence invariant above), and every `remove` path releases the
///   native handles, models, brushes, and parked properties it allocated.
pub trait Backend: TextMeasure {
    /// Creates a native widget from a shared specification.
    ///
    /// `spec` is borrowed for the duration of the call: the lane copies
    /// every value it retains (strings included - see the trait's FFI memory
    /// boundary section), while `Ui` keeps owning the authoritative spec.
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
    /// Creates a native menu container.
    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()>;
    /// Creates a submenu under `parent_id`.
    ///
    /// `slot_id` names the submenu's row inside the parent's ordered list;
    /// it is minted from the item-id space so a submenu
    /// row can never be mistaken for a real item, and lanes that record
    /// order (Mock) store it next to the items.
    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()>;
    /// Creates a native menu item under an existing menu.
    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()>;
    /// Attaches a menu to a window.
    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()>;
    /// Attaches a menu as a right-click context menu on a widget.
    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()>;
    /// Sets text/value-like content for a widget.
    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()>;
    /// Sets horizontal alignment for a `Label`.
    ///
    /// Lanes without a native alignment mapping report the typed
    /// `label_alignment` capability error.
    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        let _ = (widget_id, alignment);
        Err(GuiError::UnsupportedCapability(
            "label_alignment".to_owned(),
        ))
    }
    /// Sets line wrapping for a `Label`.
    ///
    /// Lanes without the requested wrapping behavior report the typed
    /// `label_wrap` capability error.
    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let _ = (widget_id, wrap);
        Err(GuiError::UnsupportedCapability("label_wrap".to_owned()))
    }
    /// Reads the native text selection as ordered Unicode character offsets.
    /// Unlike WidgetSpec's last programmatic selection, this reflects mouse
    /// selection and caret navigation in the live text control.
    fn text_selection(&self, _widget_id: WidgetId) -> GuiResult<(usize, usize)> {
        Err(GuiError::UnsupportedCapability("text_selection".to_owned()))
    }

    /// Selects a character range (start inclusive, end exclusive) in a text
    /// control.
    ///
    /// Backends without a native text-selection mapping report
    /// [`GuiError::UnsupportedWidget`] instead of silently dropping the
    /// call, so per-lane coverage stays accurate.
    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        let _ = (widget_id, start, end);
        Err(GuiError::UnsupportedWidget("set_text_selection"))
    }
    /// Sets the completion/suggestion item list for a `TextInput`.
    ///
    /// `items` is the full suggestion list; lanes filter it for the current
    /// text (case-insensitive prefix by default) and own their popup.
    /// Backends without a completion mapping report
    /// [`GuiError::UnsupportedCapability`] with the `"text_completion"`
    /// identifier instead of silently ignoring the request.
    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let _ = (widget_id, items);
        Err(GuiError::UnsupportedCapability(
            "text_completion".to_owned(),
        ))
    }
    /// Sets checked state for check-capable widgets.
    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()>;
    /// Sets numeric value for value-capable widgets.
    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()>;
    /// Sets numeric range for widgets supporting min/max semantics.
    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()>;
    /// Sets numeric step for widgets supporting step semantics.
    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()>;
    /// Sets selected index for widgets exposing item/page selection.
    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()>;
    /// Sets page labels for a tabs widget.
    ///
    /// Labels follow the attached pages in attach order. Backends relabel
    /// pages they have already applied (Win32 strip items, GTK notebook
    /// pages, Cocoa tab-view items) and use the labels for pages attached
    /// later; pages without a label keep the backend placeholder header.
    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()>;
    /// Sets multiple selected indices for multi-select list/tree widgets.
    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()>;
    /// Enables/disables row drag-source and drop-target behavior on a row widget.
    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()>;
    /// Reports support for the additive text/custom-MIME drag surface.
    fn drag_capabilities(&self) -> DragCapabilities {
        DragCapabilities::none()
    }
    /// Configures text/custom-MIME payloads offered by a source.
    fn set_drag_source_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragSourceOptions,
    ) -> GuiResult<()> {
        let _ = widget_id;
        if let Some(kind) = options.kinds.first() {
            let capability = match kind {
                DragPayloadKind::Text => "drag_text",
                DragPayloadKind::Custom { .. } => "drag_custom_mime",
            };
            return Err(GuiError::UnsupportedCapability(capability.to_owned()));
        }
        Ok(())
    }
    /// Configures accepted payloads and the target's requested drop effect.
    fn set_drag_target_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragTargetOptions,
    ) -> GuiResult<()> {
        let _ = widget_id;
        if let Some(kind) = options.kinds.first() {
            let capability = match kind {
                DragPayloadKind::Text => "drag_text",
                DragPayloadKind::Custom { .. } => "drag_custom_mime",
            };
            return Err(GuiError::UnsupportedCapability(capability.to_owned()));
        }
        if options.effect != DropEffect::None {
            return Err(GuiError::UnsupportedCapability("drop_feedback".to_owned()));
        }
        Ok(())
    }
    /// Enables/disables accepting external file drops from the OS shell.
    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let _ = (widget_id, enabled);
        Ok(())
    }
    /// Enables/disables drop target support for files, URLs, and text.
    fn set_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        self.set_file_drop_target(widget_id, enabled)
    }
    /// Sets preferred dimensions for widgets.
    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()>;
    /// Records a layout size floor for a widget.
    ///
    /// Forwarded by [`Ui::set_min_size`]. Backends with a native flow layout
    /// consult the recorded minimum as a lower bound when they place
    /// auto-sized children, so a widget the app sized with a minimum never
    /// lays out smaller than that floor. Lanes that place every child from
    /// the shared computed layout keep this default no-op, because the shared
    /// layout pass already honours `set_min_size`; `(0, 0)` clears the floor.
    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let _ = (widget_id, width, height);
        Ok(())
    }
    /// Applies computed layout dimensions and GTK-style expansion semantics.
    ///
    /// Backends with native flow layouts can use the expansion flags while
    /// retaining `set_size`'s explicit-size behavior. The default preserves
    /// existing backend behavior.
    fn set_layout_size(
        &mut self,
        widget_id: WidgetId,
        width: i32,
        height: i32,
        expand_width: bool,
        expand_height: bool,
    ) -> GuiResult<()> {
        let _ = (expand_width, expand_height);
        self.set_size(widget_id, width, height)
    }
    /// Natural (preferred) size of a leaf widget, when the backend can
    /// measure it. `Ui::compute_layout` seeds layout leaf styles with this so
    /// auto-sized rows and labels get real heights instead of measuring
    /// zero; `None` keeps the node's flex style untouched.
    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let _ = widget_id;
        None
    }
    /// Smallest size, `(width, height)` in logical pixels, a visible leaf
    /// may be compressed to when its window is too small for its natural
    /// content.
    ///
    /// `Ui::compute_layout` resets every non-root `min_size` to the app's own
    /// minimum so natural sizes stay a shrinkable basis and rows compress to
    /// the window. That suits lanes that can paint a control at any size. A
    /// lane with quantized geometry (the TUI cell grid paints every widget
    /// in whole cells) returns a floor here so compressed siblings cannot
    /// land on the same cells and overprint each other or lose their labels.
    /// The height floor always applies; the width floor applies only in row
    /// parents, the same rule that seeds a leaf's natural width. `None`
    /// (the default) keeps the shrink-to-zero behaviour.
    fn min_compressed_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let _ = widget_id;
        None
    }
    /// Mirrors a declarative container's flexbox padding (`[top, right,
    /// bottom, left]`, logical pixels) onto lanes whose containers lay their
    /// children out natively (GTK boxes). Lanes that place children
    /// from the computed layout already honour the computed layout style and keep this
    /// default no-op. The declarative gap is deliberately not mirrored: a
    /// native box cannot shrink controls below their native minimum, so a
    /// wide layout gap would push trailing controls out of their row; apps
    /// opt in with `Ui::set_container_gap`.
    fn apply_flow_padding(&mut self, widget_id: WidgetId, padding: [i32; 4]) -> GuiResult<()> {
        let _ = (widget_id, padding);
        Ok(())
    }
    /// Hosts an advanced-control family inside `host` and reports the
    /// runtime capability record for that family.
    ///
    /// The default refuses with a typed error, so a lane never silently
    /// pretends to host a family; Mock and Win32 override this behind the
    /// family's Cargo feature.
    fn host_advanced_control(
        &mut self,
        host: WidgetId,
        family: crate::advanced::AdvancedFamily,
    ) -> GuiResult<crate::advanced::AdvancedHostCapabilities> {
        let _ = (host, family);
        Err(GuiError::UnsupportedCapability(
            "advanced_control".to_owned(),
        ))
    }
    /// Sets items for a data list widget.
    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()>;
    /// Replaces a `ComboBox`'s options after creation (found while dogfooding).
    /// Must not emit `SelectionChanged`. The default reports
    /// `UnsupportedCapability("combo_box_items")`; options given at creation
    /// (`Ui::create_combo_box`) work on every lane.
    fn set_combo_box_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let _ = (widget_id, items);
        Err(GuiError::UnsupportedCapability(
            "combo_box_items".to_owned(),
        ))
    }
    /// Sets column headers for the columned list contract.
    ///
    /// The default reports the typed [`GuiError::UnsupportedCapability`]
    /// with the `"list_view_columns"` identifier, so a lane without a
    /// columned mapping fails loudly instead of silently rendering a flat
    /// list. Lanes override this when their mapping lands and must keep the
    /// documented cell rule (`list_rows[r][c]` under column `c`).
    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        let _ = (widget_id, columns);
        Err(GuiError::UnsupportedCapability(
            "list_view_columns".to_owned(),
        ))
    }
    /// Sets row cells for the columned list contract.
    ///
    /// Same capability contract as [`Self::set_list_columns`].
    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let _ = (widget_id, rows);
        Err(GuiError::UnsupportedCapability(
            "list_view_columns".to_owned(),
        ))
    }
    /// Clears the native selection of a row widget.
    ///
    /// The default reports the typed [`GuiError::UnsupportedCapability`]
    /// with the `"clear_selection"` identifier, so `Ui::clear_selection` and
    /// a keyed apply that must drop a removed selection fail loudly instead
    /// of leaving the native selection out of sync with the model.
    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let _ = widget_id;
        Err(GuiError::UnsupportedCapability(
            "clear_selection".to_owned(),
        ))
    }
    /// Reports the index of the topmost visible row of a row widget, when the
    /// lane can observe its scroll position (capability
    /// `"scroll_anchor"`).
    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let _ = widget_id;
        Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()))
    }
    /// Scrolls a row widget so `index` is its topmost visible row.
    ///
    /// Same capability contract as [`Self::visible_anchor_index`]: a lane
    /// that cannot restore the anchor reports the typed `"scroll_anchor"`
    /// refusal and the shared model skips re-anchoring instead of guessing.
    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let _ = (widget_id, index);
        Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()))
    }
    /// Reports whether the last row of a row widget is currently visible
    /// (follow-tail detection): `true` when the lane can observe the
    /// scroll position and the bottom-most row lies inside the viewport.
    ///
    /// Same capability contract as [`Self::visible_anchor_index`]: a lane
    /// without the `"scroll_anchor"` capability reports the typed refusal,
    /// and a widget with no rows answers `false` (nothing is at the end).
    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let _ = widget_id;
        Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned()))
    }
    /// Applies incremental row operations to a row widget.
    ///
    /// Backends implement this to avoid full table reconstruction on single-cell
    /// edits, inserts, removes, or moves. The default implementation returns
    /// `Err(GuiError::UnsupportedCapability("row_delta".to_owned()))`.
    fn apply_row_delta(
        &mut self,
        widget_id: WidgetId,
        ops: &[crate::widgets::RowOp],
    ) -> GuiResult<()> {
        let _ = (widget_id, ops);
        Err(GuiError::UnsupportedCapability("row_delta".to_owned()))
    }
    /// Sets row-major cell data for a data grid widget (legacy string matrix).
    ///
    /// The matrix is shared as one [`Arc`] between the manager's spec and the
    /// backend, so neither keeps a private resident copy.
    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()>;
    /// Sets a virtual data model for a data grid widget.
    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()>;
    /// Sets the height of a specific row in a data grid widget.
    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()>;
    /// Sets the width of a specific column in a data grid widget.
    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()>;
    /// Sets the number of frozen rows and columns in a data grid widget.
    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()>;
    /// Sets the selected cells for a DataGrid.
    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()>;
    /// Sets hierarchical items for a tree view widget.
    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()>;
    /// Sets preferred position for widgets.
    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()>;
    /// Applies a computed layout position.
    ///
    /// Backends with native flow containers may let those containers place
    /// children instead of translating the position into manual offsets.
    /// The default preserves existing backend behavior.
    fn set_layout_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        self.set_position(widget_id, x, y)
    }
    /// Sets background color for a widget.
    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()>;
    /// Sets alert severity for an alert dialog widget.
    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()>;
    /// Sets image source for image-capable widgets.
    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()>;

    /// Reports support for bounded in-memory RGBA image resources.
    fn image_resource_capabilities(&self) -> ImageResourceCapabilities {
        ImageResourceCapabilities::none()
    }
    /// Loads a UI-allocated image resource into this backend.
    ///
    /// The default refuses explicitly so a backend without a pixel provider
    /// never reports a success-shaped no-op.
    fn load_image_resource(
        &mut self,
        _resource: ImageResourceId,
        _data: &ImageData,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "image_resource_rgba".to_owned(),
        ))
    }
    /// Releases an image resource previously loaded into this backend.
    fn release_image_resource(&mut self, _resource: ImageResourceId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "image_resource_rgba".to_owned(),
        ))
    }

    /// Sets how an image scales into its bounds.
    ///
    /// The default returns a typed capability error so a backend without an
    /// image surface never silently ignores the request.
    fn set_image_fit(&mut self, _widget_id: WidgetId, _fit: ImageFit) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("set_image_fit".to_owned()))
    }

    /// Sets what a `FileChooserDialog` lets the user pick.
    ///
    /// The default returns a typed capability error so a backend that cannot
    /// present a folder picker never silently shows the wrong dialog.
    fn set_file_chooser_mode(
        &mut self,
        _widget_id: WidgetId,
        _mode: FileChooserMode,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "file_chooser_pick_folder".to_owned(),
        ))
    }
    /// Sets the stock-art icon rendered beside a button's label.
    ///
    /// `None` clears the icon. The default reports the typed unsupported
    /// error: a lane without a button-art mapping must refuse instead of
    /// silently leaving a text-only button behind.
    fn set_icon(&mut self, _widget_id: WidgetId, _icon: Option<IconRole>) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_icon"))
    }
    /// Applies colour-dialog preferences to a live `ColorDialog`.
    ///
    /// The default reports the typed unsupported error: a lane that cannot
    /// present the native chooser must refuse instead of pretending the
    /// preferences took effect.
    fn set_color_dialog_data(
        &mut self,
        _widget_id: WidgetId,
        _data: &ColorDialogData,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("color_dialog"))
    }
    /// Applies font-dialog preferences to a live `FontDialog`.
    ///
    /// The default reports the typed unsupported error: a lane that cannot
    /// present the native chooser must refuse instead of pretending the
    /// preferences took effect.
    fn set_font_dialog_data(
        &mut self,
        _widget_id: WidgetId,
        _data: &FontDialogData,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("font_dialog"))
    }
    /// Replaces the tools of a `Toolbar` widget.
    ///
    /// The default reports the typed unsupported error: a lane that has not
    /// composed the native toolbar refuses instead of pretending the items
    /// took effect. GTK/Win32/Cocoa compositions land later.
    fn set_toolbar_items(&mut self, _widget_id: WidgetId, _items: &[ToolbarItem]) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("toolbar"))
    }
    /// Sets the orientation of a `Toolbar` widget.
    ///
    /// The default reports the typed unsupported error for the same reason as
    /// [`Backend::set_toolbar_items`]; a lane whose native control is
    /// horizontal-only reports `UnsupportedCapability("toolbar_vertical")`
    /// for a vertical request once its composition lands.
    fn set_toolbar_orientation(
        &mut self,
        _widget_id: WidgetId,
        _orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("toolbar"))
    }
    /// Sets selected dates for a calendar widget.
    fn set_calendar_selected_dates(
        &mut self,
        _widget_id: WidgetId,
        _dates: &[CalendarDate],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("calendar"))
    }
    /// Sets selectable bounds for a calendar widget.
    fn set_calendar_bounds(
        &mut self,
        _widget_id: WidgetId,
        _min_date: Option<CalendarDate>,
        _max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("calendar"))
    }
    /// Sets the first day of the week convention for a calendar widget.
    fn set_calendar_first_day_of_week(
        &mut self,
        _widget_id: WidgetId,
        _first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("calendar"))
    }
    /// Sets the selection mode for a calendar widget.
    fn set_calendar_selection_mode(
        &mut self,
        _widget_id: WidgetId,
        _mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("calendar"))
    }
    /// Sets date value (`YYYY-MM-DD`) for date-capable widgets.
    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()>;
    /// Sets URL for link-capable widgets.
    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()>;
    /// Sets stacking direction for container widgets.
    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()>;
    /// Sets wrap behavior for container widgets.
    fn set_container_wrap(&mut self, widget_id: WidgetId, wrap: ContainerWrap) -> GuiResult<()> {
        let _ = (widget_id, wrap);
        Ok(())
    }
    /// Sets scroll capability for container widgets.
    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()>;
    /// Sets the uniform spacing between a flow container's children.
    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()>;
    /// Sets the uniform inset between a container's edges and its children.
    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()>;
    /// Draws a built-in colored 3D cube demo into a Vulkan canvas widget.
    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Creates a backend-native degraded replacement for an unavailable
    /// Vulkan canvas. Backends must refuse rather than fabricate a fallback.
    fn create_gpu_fallback(
        &mut self,
        _spec: &WidgetSpec,
        _policy: GpuDegradationPolicy,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "gpu_degradation_fallback".to_owned(),
        ))
    }
    /// Sets the scene content for a `WidgetKind::Canvas` widget.
    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &crate::CanvasScene,
    ) -> GuiResult<()>;
    /// Sets the raster surface painted beneath a `WidgetKind::Canvas` scene.
    /// Backends without an implementation return a typed error.
    fn set_canvas_surface(
        &mut self,
        _widget_id: WidgetId,
        _surface: &crate::CanvasSurface,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_canvas_surface"))
    }
    /// Returns backend-native handle information for a Vulkan canvas widget.
    type NativeHandle;
    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>;
    /// Returns backend-native handle information for a Metal canvas widget.
    fn metal_canvas_handle(&self, _widget_id: WidgetId) -> GuiResult<MetalCanvasHandle> {
        Err(GuiError::UnsupportedCapability("metal_surface".to_owned()))
    }
    /// Returns the platform-native window/view handle backing a GPU canvas widget
    /// (`VulkanCanvas`, `MetalCanvas`, or `GpuCanvas`).
    fn native_canvas_window_handle(
        &self,
        _widget_id: WidgetId,
    ) -> GuiResult<crate::window_handle::NativeWindowHandle> {
        Err(GuiError::UnsupportedCapability(
            "native_canvas_window_handle".to_owned(),
        ))
    }
    /// Returns the widget's live native `(logical_w, logical_h, phys_w, phys_h)` client extent,
    /// returning `Some((0.0, 0.0, 0, 0))` when minimized or collapsed, or `None` when
    /// `Ui::layout_rect` + `widget_scale_factor` should be used.
    fn widget_client_extent(&self, _widget_id: WidgetId) -> Option<(f32, f32, u32, u32)> {
        None
    }
    /// Returns the native divider thickness in logical pixels for a `SplitPane`.
    fn split_pane_divider_thickness(&self, _widget_id: WidgetId) -> i32 {
        0
    }
    /// Updates the first-pane share (`0..=100`) on a `SplitPane`.
    fn set_split_ratio(&mut self, _widget_id: WidgetId, _ratio: u8) -> GuiResult<()> {
        Ok(())
    }
    /// Adds a child widget to a parent widget.
    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()>;
    /// Reparents an existing child to a new parent.
    fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        self.add_child(new_parent, child)
    }
    /// Makes a widget visible.
    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Hides a widget without removing it.
    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Removes a widget and its native counterpart.
    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Enables or disables a widget.
    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()>;
    /// Programmatically activates a clickable widget, as if it were clicked.
    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()>;
    /// Returns the backend's short identifier (e.g. "mock", "win32", "gtk", "cocoa").
    fn backend_name(&self) -> &'static str {
        "unknown"
    }

    /// Captures a screenshot of the specified window as RGBA pixels.
    fn capture_window_rgba(
        &self,
        _widget_id: WidgetId,
        _include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        Err(GuiError::UnsupportedWidget("capture_window_rgba"))
    }

    /// Captures a screenshot of the specified widget as RGBA pixels.
    fn capture_widget_rgba(&self, _widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        Err(GuiError::UnsupportedWidget("capture_widget_rgba"))
    }

    /// Reads live text for a widget (E2E readback).
    fn native_read_text(&self, _widget_id: WidgetId) -> GuiResult<Option<String>> {
        Ok(None)
    }

    /// Reads live checked state for a checkbox (E2E readback).
    fn native_read_checked(&self, _widget_id: WidgetId) -> GuiResult<Option<bool>> {
        Ok(None)
    }

    /// Native click simulation (E2E).
    fn native_click(&self, _widget_id: WidgetId) -> GuiResult<bool> {
        Ok(false)
    }

    /// Native type text simulation (E2E).
    fn native_type_text(&self, _widget_id: WidgetId, _text: &str) -> GuiResult<bool> {
        let _ = _text;
        Ok(false)
    }

    /// Native close simulation (E2E).
    fn native_close(&self, _widget_id: WidgetId) -> GuiResult<bool> {
        Ok(false)
    }

    /// Services a bounded native-work slice; unverified adapters refuse it.
    fn e2e_capability(&self, _widget_id: WidgetId, _operation: Operation) -> GuiResult<Capability> {
        Ok(Capability::Unsupported {
            reason: "This backend has no E2E adapter".into(),
        })
    }

    fn e2e_click(&mut self, _widget_id: WidgetId) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("e2e.click"))
    }

    fn e2e_type_text(&mut self, _widget_id: WidgetId, _text: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("e2e.type_text"))
    }

    fn e2e_check(&mut self, _widget_id: WidgetId, _checked: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("e2e.check"))
    }

    fn e2e_text(&self, _widget_id: WidgetId) -> GuiResult<String> {
        Err(GuiError::UnsupportedWidget("e2e.text"))
    }

    fn e2e_checked(&self, _widget_id: WidgetId) -> GuiResult<bool> {
        Err(GuiError::UnsupportedWidget("e2e.checked"))
    }

    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        Err(GuiError::UnsupportedWidget("e2e.poll"))
    }
    /// Writes text to the platform clipboard.
    ///
    /// Default: no-op — the `Ui` layer keeps an in-memory mirror so paste
    /// still works. Native backends override this with real OS clipboard
    /// writes (GTK today; Win32 tracked).
    fn set_clipboard_text(&mut self, _text: &str) -> GuiResult<()> {
        Ok(())
    }
    /// Reads text from the platform clipboard, when the backend can provide
    /// it synchronously. `Ok(None)` means "unavailable" — callers fall back
    /// to the `Ui`-level in-memory mirror.
    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        Ok(None)
    }
    /// Reads an image from the platform clipboard, returning RGBA pixels and PNG bytes.
    fn paste_image_from_clipboard(&mut self) -> GuiResult<Option<ClipboardImage>> {
        Ok(None)
    }
    /// Returns the platform-specific application data directory.
    fn data_dir(&self) -> GuiResult<PathBuf>;
    /// Sets tooltip text for a widget.
    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()>;
    /// Applies an accessible name to a widget.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`]; a backend
    /// without a native accessibility bridge must not silently ignore the
    /// request. GTK, Win32 and Cocoa apply the model in their own bridges.
    fn set_accessible_name(&mut self, _widget_id: WidgetId, _name: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "accessible name".to_owned(),
        ))
    }
    /// Applies an accessible description to a widget.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] (see
    /// [`Backend::set_accessible_name`]).
    fn set_accessible_description(
        &mut self,
        _widget_id: WidgetId,
        _description: &str,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "accessible description".to_owned(),
        ))
    }
    /// Posts a dynamic accessibility update for a widget.
    ///
    /// The default is deliberately best-effort: some native controls announce
    /// programmatic updates themselves, and notification delivery is not a
    /// portable capability result. Backends may override this to post native
    /// assistive-technology notifications.
    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        let _ = (widget_id, notification);
        Ok(())
    }
    /// Moves keyboard focus to a widget.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`]; a backend
    /// without a native focus mapping must not silently ignore the request.
    /// GTK/Win32/Cocoa application lands.
    fn set_focus(&mut self, _widget_id: WidgetId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("focus".to_owned()))
    }
    /// Applies the focusable flag so native traversal can honor the override.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] (see
    /// [`Backend::set_focus`]).
    fn set_focusable(&mut self, _widget_id: WidgetId, _focusable: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("focusable".to_owned()))
    }
    /// Applies a resolved theme so native controls can restyle.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`]; a backend
    /// without a native theming mapping must not silently ignore the request.
    /// GTK/Win32/Cocoa application lands.
    fn set_theme(&mut self, _theme: &Theme) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("theme".to_owned()))
    }
    /// Applies a per-widget theme override.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] (see
    /// [`Backend::set_theme`]).
    fn set_theme_override(
        &mut self,
        _widget_id: WidgetId,
        _theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("theme override".to_owned()))
    }
    /// Clears the per-widget theme overrides.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] (see
    /// [`Backend::set_theme`]).
    fn clear_theme_overrides(&mut self, _widget_id: WidgetId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("theme override".to_owned()))
    }
    /// Reports the backend's system light/dark detection support.
    ///
    /// Default: [`ThemeCapabilities::none`] — a capability query, so an
    /// safe default instead of the typed error used by setters.
    fn theme_capabilities(&self) -> ThemeCapabilities {
        ThemeCapabilities::none()
    }
    /// Returns the OS light/dark preference when the backend can detect it;
    /// `None` means unknown or unsupported.
    ///
    /// Change notifications arrive as [`UiEvent::ThemeChanged`].
    fn system_theme_mode(&self) -> Option<ThemeMode> {
        None
    }
    /// Returns whether the OS high-contrast accessibility mode is active.
    fn system_high_contrast(&self) -> bool {
        false
    }
    /// Reports the lane's native stock-art support.
    ///
    /// The portable renderer ([`Ui::stock_icon`]) is library-owned art and is
    /// available on every backend; this describes the optional OS-native
    /// lookup served by [`Backend::native_stock_icon`]. Default: no native
    /// art, so the capability query stays accurate without a typed error.
    fn art_capabilities(&self) -> ArtCapabilities {
        ArtCapabilities::none()
    }
    /// Resolves an OS-native stock icon for a role and DPI variant.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] — a lane without
    /// a native mapping must not fabricate art or return a placeholder.
    /// Apps that want platform-independent art use [`Ui::stock_icon`] instead.
    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        Err(crate::artprov::unsupported_native_icon(
            role,
            size,
            "no native mapping on this backend",
        ))
    }
    /// Reports the lane's display-metric support.
    ///
    /// Capability query: [`DisplayCapabilities::none`] is a safe default
    /// (no detection) instead of the typed error used by setters.
    fn display_capabilities(&self) -> DisplayCapabilities {
        DisplayCapabilities::none()
    }
    /// Reports host GPU surface and degradation support.
    ///
    /// The default advertises no GPU integration. A capability means the
    /// backend can provide its documented host contract, not that a
    /// third-party renderer or device driver is installed.
    fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        GpuSurfaceCapabilities::none()
    }
    /// Enumerates connected displays.
    ///
    /// Default: returns [`GuiError::UnsupportedCapability`] — a lane that
    /// cannot enumerate must not fabricate monitor geometry. DPI/monitor
    /// transitions arrive as [`UiEvent::DisplayChanged`] when
    /// [`Backend::display_capabilities`] advertises `dpi_change_events`.
    #[cfg(feature = "displays")]
    fn displays(&self) -> GuiResult<Vec<DisplayInfo>> {
        Err(GuiError::UnsupportedCapability(
            "display_metrics".to_owned(),
        ))
    }
    /// Returns the primary display; derived from [`Backend::displays`].
    #[cfg(feature = "displays")]
    fn primary_display(&self) -> GuiResult<Option<DisplayInfo>> {
        Ok(self.displays()?.into_iter().find(|display| display.primary))
    }
    /// Reports the display scale factor (relative to 96 DPI) of the display
    /// hosting `widget_id`.
    ///
    /// [`Ui`] uses the value to project incoming pointer input: a lane that
    /// receives physical pixels from the OS (Win32 under Per-Monitor v2)
    /// reports the window's effective DPI divided by 96, and every
    /// [`UiEvent::PointerDown`], [`UiEvent::PointerMove`], and
    /// [`UiEvent::PointerUp`] the app observes has been divided by it, so a
    /// physical `(125, 250)` on a 125 % display arrives as the logical
    /// `(100, 200)` the layout engine lays the widget out against. Lanes that already
    /// receive logical coordinates (GTK4 gestures, Cocoa points) report `1.0`,
    /// making the projection the identity.
    ///
    /// Default: `1.0` — a neutral identity for a lane that does not report
    /// scaling, so the projection is a no-op rather than a guess. A lane must
    /// report `1.0` unless its pointer events really are in physical pixels.
    fn widget_scale_factor(&self, _widget_id: WidgetId) -> f64 {
        1.0
    }
    /// Blocks until the next UI event is available.
    ///
    /// Unlike `poll_event`, this parks the thread inside the platform's
    /// event system instead of busy-polling.
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
    /// Blocks until the next UI event is available and returns it.
    fn wait_event(&mut self) -> GuiResult<UiEvent>;
    /// Returns a thread-safe callback that wakes this backend's event loop.
    ///
    /// `Ui::task_proxy` embeds it into every [`UiProxy`] so a command posted
    /// from a worker thread promptly interrupts a blocked `wait_event`; the
    /// transport marker itself is an internal `UiEvent::TasksPending` that
    /// `Ui` consumes while draining. Backends without a wake hook return
    /// `None` (the default); queued commands then apply at the next organic
    /// event.
    fn wake_handle(&self) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        None
    }
    /// Shows a modal Yes/No confirm dialog; the answer is delivered as
    /// `UiEvent::DialogResponse { token, confirmed }`.
    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()>;

    /// Shows a native file dialog described by `request` (dogfood report
    /// #5). The answer must arrive later as
    /// `UiEvent::FileDialogResponse { token, paths }` (empty `paths` when
    /// cancelled). The default reports
    /// `UnsupportedCapability("file_dialog")`, so existing backends keep
    /// compiling; use the `FileChooserDialog` widget there.
    fn show_file_dialog(
        &mut self,
        token: u64,
        request: &crate::file_dialog::FileDialog,
    ) -> GuiResult<()> {
        let _ = (token, request);
        Err(GuiError::UnsupportedCapability("file_dialog".to_owned()))
    }

    /// Returns the platform handles of a realized top-level window
    /// (found while dogfooding).
    ///
    /// The default reports `UnsupportedCapability("native_window_handle")`,
    /// so existing backends keep compiling. Backends return an error rather
    /// than a placeholder when the window is not realized yet.
    fn native_window_handle(
        &self,
        window_id: WidgetId,
    ) -> GuiResult<crate::window_handle::NativeWindowHandle> {
        let _ = window_id;
        Err(GuiError::UnsupportedCapability(
            "native_window_handle".to_owned(),
        ))
    }

    /// Enables or disables close-request interception for a window.
    ///
    /// While guarded, an OS close request (the X button, Alt+F4, the system
    /// menu) emits [`UiEvent::CloseRequested`] and the window stays open; the
    /// app approves a close by lifting the guard and removing the window.
    /// Default: [`GuiError::UnsupportedCapability`] — a lane without close
    /// interception must not silently close.
    fn set_close_guard(&mut self, _widget_id: WidgetId, _guarded: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_close_guard".to_owned(),
        ))
    }
    /// Reports the window features this backend can apply exactly.
    ///
    /// Native backends default to no extended-window support until their
    /// implementation has runtime evidence.
    fn window_capabilities(&self) -> WindowCapabilities {
        WindowCapabilities::none()
    }
    /// Applies options to an existing top-level window.
    ///
    /// The default permits the portable default options and refuses every
    /// extended behavior that a backend has not implemented.
    fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        let _ = widget_id;
        if *options == WindowOptions::default() {
            Ok(())
        } else {
            Err(GuiError::UnsupportedCapability("window_options".to_owned()))
        }
    }
    /// Hides a popup without synthesizing a user-dismissal event.
    fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.hide(widget_id)
    }
    /// Reports timer operations implemented by this backend.
    fn timer_capabilities(&self) -> TimerCapabilities {
        TimerCapabilities::none()
    }
    /// Reports support for timer-driven motions.
    ///
    /// Native backends without a motion implementation inherit an explicit
    /// false capability; `Ui::start_motion` then refuses with `ui_motion`.
    fn motion_capabilities(&self) -> MotionCapabilities {
        MotionCapabilities::none()
    }
    /// Starts a one-shot or repeating timer with a `Ui`-allocated id.
    fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        let _ = (timer, spec);
        Err(GuiError::UnsupportedCapability("ui_timer".to_owned()))
    }
    /// Starts a timer whose lifecycle is tied to one widget.
    fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        let _ = (timer, widget_id, spec, stop_policy);
        Err(GuiError::UnsupportedCapability("widget_timer".to_owned()))
    }
    /// Cancels a live timer id.
    fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        let _ = timer;
        Err(GuiError::UnsupportedCapability("ui_timer".to_owned()))
    }

    /// Enables or disables a menu item.
    ///
    /// State-dependent commands (Undo, Redo, Clear) grey out instead of
    /// looking actionable. Default: [`GuiError::UnsupportedCapability`] —
    /// a lane without a mapping must not claim the item changed.
    fn set_menu_item_enabled(&mut self, _item_id: MenuItemId, _enabled: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_menu_item_enabled".to_owned(),
        ))
    }

    /// Relabels an existing menu item.
    ///
    /// State-driven menus (recent-file lists, session lists, plugin menus)
    /// relabel rows in place instead of rebuilding the whole bar. Default:
    /// [`GuiError::UnsupportedCapability`] — a lane without a mapping must
    /// not pretend the label changed.
    fn set_menu_item_text(&mut self, _item_id: MenuItemId, _text: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "dynamic_menu_items".to_owned(),
        ))
    }

    /// Inserts a menu item at `index` inside an existing menu; an index past the end
    /// appends.
    fn insert_menu_item(
        &mut self,
        _menu_id: MenuId,
        _item_id: MenuItemId,
        _index: usize,
        _text: &str,
        _shortcut: Option<&str>,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "dynamic_menu_items".to_owned(),
        ))
    }

    /// Removes a menu item from its menu.
    fn remove_menu_item(&mut self, _item_id: MenuItemId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "dynamic_menu_items".to_owned(),
        ))
    }

    /// Detaches a submenu from its parent and drops it.
    fn remove_submenu(&mut self, _submenu_id: MenuId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "dynamic_menu_items".to_owned(),
        ))
    }

    /// Sets the minimum dimensions for a top-level window.
    ///
    /// Backends without window minimum size support report
    /// [`GuiError::UnsupportedCapability`].
    fn set_window_min_size(&mut self, _widget_id: WidgetId, _w: u32, _h: u32) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_window_min_size".to_owned(),
        ))
    }

    /// Sets whether a top-level window can be resized by the user.
    ///
    /// Backends without resizable control report
    /// [`GuiError::UnsupportedCapability`].
    fn set_resizable(&mut self, _widget_id: WidgetId, _resizable: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("set_resizable".to_owned()))
    }

    /// Sets placeholder/hint text on a text input widget.
    fn set_placeholder_text(&mut self, _widget_id: WidgetId, _text: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_placeholder_text".to_owned(),
        ))
    }

    /// Enables or disables native password/secret masking on a `TextInput` widget (#117).
    fn set_password_mode(&mut self, _widget_id: WidgetId, _enabled: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_password_mode".to_owned(),
        ))
    }

    /// Centers `window` over `owner`, clamped to the active monitor work area (#119).
    fn center_window_on(&mut self, _window: WidgetId, _owner: WidgetId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "center_window_on".to_owned(),
        ))
    }

    /// Opens an already-validated external `http://` or `https://` URL in the
    /// system browser without blocking the UI thread (#121).
    fn open_external_url(&self, url: &str) -> GuiResult<()> {
        default_open_external_url(url)
    }

    /// Sets styled text runs for a rich text widget.
    fn set_rich_text_runs(&mut self, _widget_id: WidgetId, _runs: &[TextRun]) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability(
            "set_rich_text_runs".to_owned(),
        ))
    }

    /// Sets inline images for a rich text widget.
    fn set_rich_text_images(
        &mut self,
        _widget_id: WidgetId,
        _images: &[RichTextImage],
    ) -> GuiResult<()> {
        Ok(())
    }

    /// Turns the text control's built-in spell checking on or off
    /// (MD-PERF follow-up). Only flags the native control already provides
    /// are flipped; lanes without one report the typed unsupported error.
    fn set_spell_check(&mut self, _widget_id: WidgetId, _enabled: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("spell_check".to_owned()))
    }

    /// Sets monospace font rendering for text-bearing widgets.
    fn set_monospace(&mut self, _widget_id: WidgetId, _monospace: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_monospace"))
    }

    /// Sets an explicit widget font descriptor (`None` clears back to the active theme font).
    fn set_font(&mut self, _widget_id: WidgetId, _font: Option<&FontDescriptor>) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_font"))
    }

    /// Sets per-row stock-art icons for list controls (`DataList`, `ListView`).
    fn set_row_icons(
        &mut self,
        _widget_id: WidgetId,
        _icons: &[Option<IconRole>],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_row_icons"))
    }

    /// Creates a native system tray icon from a specification.
    ///
    /// Backends without system tray support return [`GuiError::UnsupportedCapability`].
    fn create_tray_icon(&mut self, _spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }

    /// Destroys a native system tray icon by id.
    fn destroy_tray_icon(&mut self, _id: TrayIconId) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }

    /// Sets or updates the tooltip text for a system tray icon.
    fn set_tray_icon_tooltip(&mut self, _id: TrayIconId, _tooltip: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }

    /// Attaches or detaches a context menu for a system tray icon.
    fn set_tray_icon_menu(&mut self, _id: TrayIconId, _menu: Option<MenuId>) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }

    /// Shows or hides a system tray icon.
    fn set_tray_icon_visible(&mut self, _id: TrayIconId, _visible: bool) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }

    /// Replaces the icon pixels of a system tray icon.
    ///
    /// `None` restores the platform default image. The payload uses the same
    /// portable encoding as [`TrayIconSpec::icon_bytes`]; a backend that can
    /// create icons but cannot swap their pixels keeps this default and
    /// returns [`GuiError::UnsupportedCapability`] instead of reporting
    /// success for an icon it did not change.
    fn set_tray_icon_icon(
        &mut self,
        _id: TrayIconId,
        _icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("tray_icon".to_owned()))
    }
}

type WindowResizeCallback = Box<dyn FnMut(i32, i32)>;
type AutoLayoutFn<B> = fn(&mut Ui<B>, WidgetId, f32, f32) -> GuiResult<()>;

/// Fallback minimum height for a `Tabs` widget strip, ensuring empty
/// tab pages do not collapse the tab bar to zero height when the backend does not
/// provide a natural size measurement.
pub const MIN_TABS_HEIGHT: f32 = 30.0;

/// Cross-platform UI manager over a concrete backend implementation.
pub struct Ui<B: Backend> {
    backend: B,
    widgets: HashMap<WidgetId, WidgetSpec>,
    /// Adjacency index: parent id to its live children in registration order,
    /// maintained on every edge mutation (`create_with` with a configured
    /// parent, `attach`, `reparent`, `remove`) so subtree teardown visits
    /// each parent-child edge exactly once - O(N) - instead of rescanning
    /// the whole widget map per node. A child appears at
    /// most once, under at most one parent.
    children_index: HashMap<WidgetId, Vec<WidgetId>>,
    /// Branch roots whose subtree style seeding must be (re)applied by the
    /// next `compute_layout` pass. `invalidate_layout`
    /// keeps the schedule ancestor-free with an O(D) parent-chain walk, so
    /// the pass visits each invalidated branch exactly once and clean
    /// branches keep their layout caches, natural sizes, and geometry.
    layout_dirty: std::collections::HashSet<WidgetId>,
    /// Set when an imperative `set_position` moved a widget outside the layout
    /// engine. A warm pass must still write computed geometry back then, so
    /// the spec does not keep an app position the flow pass owns.
    layout_geometry_overridden: bool,
    /// Last applied keyed rows per widget (`set_rows_keyed`): the
    /// diff baseline for the next keyed apply.
    keyed_rows: HashMap<WidgetId, Vec<RowSet>>,
    /// Selected row keys per widget (`set_rows_keyed`).
    /// `set_selected_index`/`set_selected_indices` map their indices to keys
    /// while keyed rows are present, so a later apply can follow the
    /// selection by identity. Kept outside `WidgetSpec` so the
    /// spec/native-record mirror invariant stays exact.
    keyed_selection: HashMap<WidgetId, Vec<RowKey>>,
    menus: HashMap<MenuId, Vec<MenuItemId>>,
    menu_item_to_menu: HashMap<MenuItemId, MenuId>,
    /// Parent link for every submenu, so `remove_submenu` can detach it
    /// from the owning bar.
    menu_parents: HashMap<MenuId, MenuId>,
    /// Row slot minted for each submenu, kept out of the item-id space used
    /// by real items.
    submenu_slots: HashMap<MenuId, MenuItemId>,
    next_id: u64,
    next_menu_id: u64,
    next_menu_item_id: u64,
    next_dialog_token: u64,
    next_tray_icon_id: u64,
    next_timer_id: u64,
    next_motion_id: u64,
    next_image_resource_id: u64,
    image_resources: HashMap<ImageResourceId, usize>,
    image_resource_bytes: usize,
    motions: HashMap<MotionId, ActiveMotion>,
    motion_timers: HashMap<TimerId, MotionId>,
    tray_icons: HashMap<TrayIconId, TrayIconSpec>,
    on_window_close: HashMap<WidgetId, Vec<Box<dyn FnMut()>>>,
    on_window_resize: HashMap<WidgetId, Vec<WindowResizeCallback>>,
    on_menu_item_selected: HashMap<MenuItemId, Vec<Box<dyn FnMut()>>>,
    clipboard: Option<String>,
    /// Widget that currently holds keyboard focus; updated by
    /// programmatic focus and by `UiEvent::FocusChanged`.
    focused: Option<WidgetId>,
    /// Active theme tokens.
    theme: Theme,
    /// Per-widget theme overrides recorded by `set_theme_override`.
    theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    /// Windows whose declarative layout is recomputed on resize events.
    layout_roots: HashSet<WidgetId>,
    /// Widgets currently hidden via `hide` or `set_visible`.
    hidden_widgets: HashSet<WidgetId>,
    /// Last client size each layout root was laid out at, so
    /// pending invalidations can be flushed before the next event wait.
    layout_root_sizes: HashMap<WidgetId, (f32, f32)>,
    /// Layout minimums recorded by `set_min_size`; `seed_branch`
    /// re-applies them on every pass.
    min_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Declared DataGrid columns (`set_data_grid_columns`, dogfood report
    /// #6): the header is rendered as native row 0 and data rows are 0-based.
    data_grid_columns: HashMap<WidgetId, Vec<ColumnSpec>>,
    /// Data rows last set through `set_data_grid_data_rows`, kept so a later
    /// column change can re-render header + data.
    data_grid_data: HashMap<WidgetId, Vec<Vec<String>>>,
    /// Bounded leading-row snapshot of a virtual `DataGridModel`, used by
    /// `auto_size_data_grid_columns` when no resident data rows exist.
    #[cfg(feature = "widgets-data")]
    data_grid_model_rows: HashMap<WidgetId, Vec<Vec<String>>>,
    /// Sparse `GridCellAttr` snapshot captured when a virtual
    /// `DataGridModel` is installed, so column auto-sizing honors cell weight,
    /// slant, and point-size overrides.
    #[cfg(feature = "widgets-data")]
    data_grid_cell_attrs: HashMap<WidgetId, HashMap<(usize, usize), GridCellAttr>>,
    /// Preferred width constraints recorded by `set_preferred_width`.
    preferred_widths: HashMap<WidgetId, u32>,
    /// Minimum window sizes recorded by `set_window_min_size`.
    window_min_sizes: HashMap<WidgetId, (u32, u32)>,
    /// Window resizable flags recorded by `set_resizable`.
    window_resizable: HashMap<WidgetId, bool>,
    /// Last successfully applied window options.
    window_options: HashMap<WidgetId, WindowOptions>,
    /// Dialog options recorded by `create_dialog` (#119).
    dialog_options: HashMap<WidgetId, DialogOptions>,
    /// Drag-and-drop payload formats registered with each source and target.
    drag_sources: HashMap<WidgetId, DragSourceOptions>,
    drag_targets: HashMap<WidgetId, DragTargetOptions>,
    /// Degradation mode selected when a Vulkan canvas was created without a
    /// native surface.
    gpu_degraded: HashMap<WidgetId, GpuDegradationPolicy>,
    gpu_degradation_policy: GpuDegradationPolicy,
    /// Repository-owned layout tree.
    pub layout_tree: LayoutTree,
    /// Mapping of WidgetId to owned LayoutNodeId.
    pub layout_nodes: std::collections::HashMap<WidgetId, LayoutNodeId>,
    /// Reverse mapping of LayoutNodeId to WidgetId for measurement callbacks.
    layout_node_widgets: std::collections::HashMap<LayoutNodeId, WidgetId>,
    /// App-requested explicit size axes (`set_size`, `spec.size`, or `set_layout_style`),
    /// distinguishing pinned axes from `seed_branch`-seeded natural sizes.
    explicit_size_axes: std::collections::HashMap<WidgetId, (bool, bool)>,
    /// Live first/second pane pixel shares captured from `SplitPaneMoved` events so
    /// subsequent `compute_layout` passes preserve user-dragged divider positions.
    split_pane_pixel_shares: std::collections::HashMap<WidgetId, (f32, f32)>,
    /// Auto-layout hook installed once layout sizing, container flow, or
    /// explicit layout roots are used so minimal apps that never configure
    /// layout do not statically link the full solver in `show`/`pre_dispatch`.
    auto_layout_fn: Option<AutoLayoutFn<B>>,
    /// Lifecycle events produced by `drain_task_commands`; the event
    /// functions return them before backend events.
    pending_events: VecDeque<UiEvent>,
    /// Lazily created background-command channel: shared proxy + receiver.
    #[cfg(feature = "async")]
    task_channel: Option<(UiProxy, std::sync::mpsc::Receiver<TaskCommand>)>,
    #[cfg(feature = "async")]
    #[allow(clippy::type_complexity)]
    task_completions: Option<(
        std::sync::mpsc::Sender<(crate::async_ui::TaskId, Box<dyn std::any::Any + Send>)>,
        std::sync::mpsc::Receiver<(crate::async_ui::TaskId, Box<dyn std::any::Any + Send>)>,
    )>,
    #[cfg(feature = "async")]
    #[allow(clippy::type_complexity)]
    task_callbacks: std::collections::HashMap<
        crate::async_ui::TaskId,
        Box<dyn FnOnce(&mut Ui<B>, Box<dyn std::any::Any + Send>) -> GuiResult<()>>,
    >,
    #[cfg(feature = "async")]
    task_handles: std::collections::HashMap<crate::async_ui::TaskId, crate::async_ui::TaskHandle>,
    /// Next advanced operation id; allocated by the
    /// feature-gated advanced facades.
    #[cfg(any(feature = "property-grid", feature = "webview"))]
    pub(crate) next_operation_id: u64,
    /// Pending advanced operations, allocated by the facade.
    pub(crate) pending_operations: std::collections::HashSet<crate::advanced::OperationId>,
    /// Property grids composed by `Ui::create_property_grid`.
    #[cfg(feature = "property-grid")]
    pub(crate) property_grids: crate::property_grid::PropertyGridRegistry,
    /// Styled text documents created by `Ui::create_styled_text`.
    #[cfg(feature = "styled-text")]
    pub(crate) styled_texts: crate::styled_text::StyledTextRegistry,
    /// WebViews created by `Ui::create_webview`.
    #[cfg(feature = "webview")]
    pub(crate) webviews: crate::webview::WebViewRegistry,
}

impl<B: Backend> Ui<B> {
    /// Creates a new UI manager using the given backend.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            widgets: HashMap::new(),
            children_index: HashMap::new(),
            layout_dirty: std::collections::HashSet::new(),
            layout_geometry_overridden: false,
            keyed_rows: HashMap::new(),
            keyed_selection: HashMap::new(),
            menus: HashMap::new(),
            menu_item_to_menu: HashMap::new(),
            menu_parents: HashMap::new(),
            submenu_slots: HashMap::new(),
            next_id: 1,
            next_menu_id: 1,
            next_menu_item_id: 1,
            next_dialog_token: 1,
            next_tray_icon_id: 1,
            next_timer_id: 1,
            next_motion_id: 1,
            next_image_resource_id: 1,
            image_resources: HashMap::new(),
            image_resource_bytes: 0,
            motions: HashMap::new(),
            motion_timers: HashMap::new(),
            tray_icons: HashMap::new(),
            on_window_close: HashMap::new(),
            on_window_resize: HashMap::new(),
            layout_roots: HashSet::new(),
            hidden_widgets: HashSet::new(),
            min_sizes: HashMap::new(),
            data_grid_columns: HashMap::new(),
            data_grid_data: HashMap::new(),
            #[cfg(feature = "widgets-data")]
            data_grid_model_rows: HashMap::new(),
            #[cfg(feature = "widgets-data")]
            data_grid_cell_attrs: HashMap::new(),
            preferred_widths: HashMap::new(),
            window_min_sizes: HashMap::new(),
            window_resizable: HashMap::new(),
            window_options: HashMap::new(),
            dialog_options: HashMap::new(),
            drag_sources: HashMap::new(),
            drag_targets: HashMap::new(),
            layout_root_sizes: HashMap::new(),
            gpu_degraded: HashMap::new(),
            gpu_degradation_policy: GpuDegradationPolicy::StrictFail,
            on_menu_item_selected: HashMap::new(),
            clipboard: None,
            focused: None,
            theme: Theme::light(),
            theme_overrides: HashMap::new(),
            layout_tree: LayoutTree::new(),
            layout_nodes: std::collections::HashMap::new(),
            layout_node_widgets: std::collections::HashMap::new(),
            explicit_size_axes: std::collections::HashMap::new(),
            split_pane_pixel_shares: std::collections::HashMap::new(),
            auto_layout_fn: None,
            pending_events: VecDeque::new(),
            #[cfg(any(feature = "property-grid", feature = "webview"))]
            next_operation_id: 1,
            pending_operations: std::collections::HashSet::new(),
            #[cfg(feature = "property-grid")]
            property_grids: Default::default(),
            #[cfg(feature = "styled-text")]
            styled_texts: Default::default(),
            #[cfg(feature = "webview")]
            webviews: Default::default(),
            #[cfg(feature = "async")]
            task_channel: None,
            #[cfg(feature = "async")]
            task_completions: None,
            #[cfg(feature = "async")]
            task_callbacks: std::collections::HashMap::new(),
            #[cfg(feature = "async")]
            task_handles: std::collections::HashMap::new(),
        }
    }

    /// Returns an immutable reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Consumes `Ui` and returns the owned backend.
    pub fn into_backend(self) -> B {
        self.backend
    }

    /// Creates a widget from a configured [`WidgetSpec`].
    ///
    /// The `Ui` allocates the identifier and keeps it authoritative: a closure
    /// that writes `spec.id` cannot break the bookkeeping. `configure` may set
    /// creation-time-only fields — `toolbar_orientation` (Win32 applies
    /// `CCS_VERT` when the native control is created), toolbar items, colors,
    /// size, position, `selected_index`, `parent` — that the `set_*` accessors
    /// can only update after creation; the `set_*` path stays the live-update
    /// route.
    pub fn create_with(
        &mut self,
        kind: WidgetKind,
        configure: impl FnOnce(&mut WidgetSpec),
    ) -> GuiResult<WidgetId> {
        let id = WidgetId(self.next_id);
        self.next_id += 1;

        let mut spec = WidgetSpec::new(id, kind);
        configure(&mut spec);
        spec.id = id;

        if let Some(ref text) = spec.text {
            Self::reject_embedded_nul(text)?;
        }
        if let Some(ref placeholder) = spec.placeholder_text {
            Self::reject_embedded_nul(placeholder)?;
        }
        if let Some(ref tooltip) = spec.tooltip {
            Self::reject_embedded_nul(tooltip)?;
        }
        if let Some(ref source) = spec.image_source {
            Self::reject_embedded_nul(source)?;
        }

        // A parent configured at creation time joins the adjacency index
        // exactly like an `attach` would. Validate it before the
        // backend allocates anything: a bad parent must not leave an orphan
        // widget or an edge no widget owns.
        let configured_parent = spec.parent;
        if let Some(parent) = configured_parent {
            if !self.widgets.contains_key(&parent) {
                return Err(GuiError::WidgetNotFound(parent.0));
            }
            if self.widget_depth(parent) + 1 >= crate::layout::box_sizing::MAX_LAYOUT_DEPTH {
                return Err(GuiError::Backend(
                    "maximum layout recursion depth exceeded".to_string(),
                ));
            }
        }

        let (is_gpu_canvas, capability_name) = match spec.kind {
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas => (true, "vulkan_surface"),
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas => (true, "metal_surface"),
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::GpuCanvas => (true, "gpu_surface"),
            _ => (false, ""),
        };
        let gpu_capabilities = if is_gpu_canvas {
            self.backend.gpu_surface_capabilities()
        } else {
            GpuSurfaceCapabilities::none()
        };
        let gpu_degraded = match spec.kind {
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas => !gpu_capabilities.vulkan_surface,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas => !gpu_capabilities.metal_surface,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::GpuCanvas => {
                !gpu_capabilities.vulkan_surface && !gpu_capabilities.metal_surface
            }
            _ => false,
        };
        if gpu_degraded {
            match self.gpu_degradation_policy {
                GpuDegradationPolicy::StrictFail => {
                    return Err(GuiError::UnsupportedCapability(capability_name.to_owned()));
                }
                policy => {
                    if !gpu_capabilities.supports("gpu_degradation_fallback") {
                        return Err(GuiError::UnsupportedCapability(
                            "gpu_degradation_fallback".to_owned(),
                        ));
                    }
                    self.backend.create_gpu_fallback(&spec, policy)?;
                    self.gpu_degraded.insert(id, policy);
                }
            }
        } else {
            self.backend.create_widget(&spec)?;
        }
        let container_direction = spec.container_direction;
        let container_wrap = spec.container_wrap;
        let container_scroll_vertical = spec.container_scroll_vertical;
        let container_scroll_horizontal = spec.container_scroll_horizontal;
        self.widgets.insert(id, spec);

        let mut owned_style = crate::layout::Style::default();
        // An unset direction follows every native backend's default (GTK,
        // Win32, Cocoa, Web and TUI stack a Container or GroupBox vertically;
        // only a SplitPane defaults to side-by-side panes). The layout
        // style's own default is CSS's `row`, so without this an app that
        // never called `set_container_direction` was stacked natively on GTK
        // but crushed into one row by `compute_layout` on Win32 and Cocoa,
        // which apply the computed geometry (`gui_widget_background_colors`
        // captures, Figure 12.2).
        let direction = container_direction.or(match kind {
            WidgetKind::Container => Some(ContainerDirection::Vertical),
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => Some(ContainerDirection::Vertical),
            _ => None,
        });
        if let Some(direction) = direction {
            owned_style.flex_direction = match direction {
                ContainerDirection::Horizontal => crate::layout::FlexDirection::Row,
                ContainerDirection::Vertical => crate::layout::FlexDirection::Column,
            };
        }
        if let Some(wrap) = container_wrap {
            owned_style.flex_wrap = match wrap {
                ContainerWrap::NoWrap => crate::layout::FlexWrap::NoWrap,
                ContainerWrap::Wrap => crate::layout::FlexWrap::Wrap,
                ContainerWrap::WrapReverse => crate::layout::FlexWrap::WrapReverse,
            };
        }
        // SplitPane panes fill the pane on the cross axis like a Container's
        // children (dogfooding: a padded Container in a SplitPane kept
        // its padding-only height instead of stretching).
        // Tabs pages fill the Tabs height the same way; see
        // `style_tab_page` for their width.
        #[cfg(feature = "widgets-containers")]
        let is_stretch_container = matches!(
            kind,
            WidgetKind::Container | WidgetKind::Window | WidgetKind::SplitPane | WidgetKind::Tabs
        );
        #[cfg(not(feature = "widgets-containers"))]
        let is_stretch_container = matches!(kind, WidgetKind::Container | WidgetKind::Window);
        if is_stretch_container {
            owned_style.align_items = Some(crate::layout::AlignItems::Stretch);
        }
        let is_intrinsic_leaf = match kind {
            WidgetKind::Button => true,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => true,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox | WidgetKind::RadioButton => true,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => true,
            _ => false,
        };
        if is_intrinsic_leaf {
            owned_style.align_self = Some(crate::layout::AlignSelf::Start);
        }
        if self.hidden_widgets.contains(&id) {
            owned_style.display = crate::layout::Display::None;
        }
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::SplitPane {
            let divider = self.backend.split_pane_divider_thickness(id).max(0) as f32;
            if divider > 0.0 {
                let len = crate::layout::LengthPercentage::length(divider);
                owned_style.gap = crate::layout::Size {
                    width: len,
                    height: len,
                };
            }
        }
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::Tabs {
            let min_tabs_h = self.min_tabs_height(id);
            owned_style.min_size.height = crate::layout::Dimension::length(min_tabs_h);
        }

        let owned_node = self.layout_tree.create_node(owned_style);
        if container_scroll_vertical || container_scroll_horizontal {
            let _ = self.layout_tree.set_scroll(
                owned_node,
                container_scroll_vertical,
                container_scroll_horizontal,
            );
        }
        self.layout_nodes.insert(id, owned_node);
        self.layout_node_widgets.insert(owned_node, id);

        if let Some(parent) = configured_parent {
            // The native lane must actually parent the control: GTK and Cocoa
            // build it unparented at creation, so recording the edge without
            // this call left a widget the lane could never show.
            if let Err(error) = self.backend.add_child(parent, id) {
                self.discard_failed_create(id);
                return Err(error);
            }
            self.record_parent_edge(parent, id);
        }

        // A creation-time size request (`WidgetSpec::with_size` and friends)
        // pins the layout style exactly like `Ui::set_size` does, so
        // spec-configured and imperatively sized widgets lay out the same.
        if let Some((width, height)) = self.widgets.get(&id).and_then(|spec| spec.size) {
            self.sync_layout_size(id, width, height);
        }

        // A fresh node still needs its `min_size` reset and its leaf natural
        // size seeded.
        self.invalidate_layout(id);

        Ok(id)
    }

    /// Creates a widget and returns its identifier.
    ///
    /// `text` is optional and interpreted by each widget/backend.
    pub fn create(&mut self, kind: WidgetKind, text: Option<&str>) -> GuiResult<WidgetId> {
        self.create_with(kind, |spec| {
            if let Some(value) = text {
                spec.text = Some(value.to_owned());
            }
        })
    }

    /// Creates a new menu and returns its identifier.
    pub fn create_menu(&mut self) -> GuiResult<MenuId> {
        let menu_id = MenuId(self.next_menu_id);
        self.next_menu_id += 1;
        self.backend.create_menu(menu_id)?;
        self.menus.insert(menu_id, Vec::new());
        Ok(menu_id)
    }

    pub fn add_submenu(&mut self, parent_id: MenuId, text: &str) -> GuiResult<MenuId> {
        Self::reject_embedded_nul(text)?;
        let submenu_id = MenuId(self.next_menu_id);
        self.next_menu_id += 1;
        let slot_id = MenuItemId(self.next_menu_item_id);
        self.next_menu_item_id += 1;
        self.backend
            .add_submenu(parent_id, submenu_id, slot_id, text)?;
        self.menus.insert(submenu_id, Vec::new());
        // Track where the submenu hangs and hold its slot in the parent's
        // ordered item list so index math and removal stay correct.
        self.menu_parents.insert(submenu_id, parent_id);
        self.submenu_slots.insert(submenu_id, slot_id);
        if let Some(items) = self.menus.get_mut(&parent_id) {
            items.push(slot_id);
        }
        Ok(submenu_id)
    }

    /// Adds an item to an existing menu.
    pub fn add_menu_item(&mut self, menu_id: MenuId, text: &str) -> GuiResult<MenuItemId> {
        self.add_menu_item_with_shortcut(menu_id, text, None)
    }

    /// Adds an item to an existing menu with an optional keyboard shortcut.
    pub fn add_menu_item_with_shortcut(
        &mut self,
        menu_id: MenuId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<MenuItemId> {
        Self::reject_embedded_nul(text)?;
        if let Some(shortcut_text) = shortcut {
            Self::reject_embedded_nul(shortcut_text)?;
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }

        let item_id = MenuItemId(self.next_menu_item_id);
        self.next_menu_item_id += 1;

        self.backend
            .create_menu_item(menu_id, item_id, text, shortcut)?;

        if let Some(items) = self.menus.get_mut(&menu_id) {
            items.push(item_id);
        }
        self.menu_item_to_menu.insert(item_id, menu_id);
        Ok(item_id)
    }

    /// Attaches a menu to a window widget.
    pub fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        self.ensure_window(window_id, WidgetProperty::WindowCallback)?;
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        self.backend.attach_menu_to_window(window_id, menu_id)
    }

    /// Enables or disables a menu item so state-dependent commands (Undo,
    /// Redo, Clear) grey out instead of looking actionable.
    ///
    /// Backends without a native mapping return
    /// [`GuiError::UnsupportedCapability`] instead of a silent no-op.
    pub fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        if !self.menu_item_to_menu.contains_key(&item_id) {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.backend.set_menu_item_enabled(item_id, enabled)
    }

    /// Relabels a menu item in place.
    ///
    /// State-driven menus (a recent-files list, session lists, plugin menus)
    /// update existing rows instead of closing and rebuilding the bar. The
    /// item must already exist; a lane without a native mapping answers the
    /// typed `dynamic_menu_items` capability error.
    pub fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(text)?;
        if !self.menu_item_to_menu.contains_key(&item_id) {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.backend.set_menu_item_text(item_id, text)
    }

    /// Inserts an item into an existing menu at `index`.
    ///
    /// An index past the end appends, matching the slice-insert rule the
    /// bookkeeping uses, so a stale index can never panic a lane.
    pub fn insert_menu_item(
        &mut self,
        menu_id: MenuId,
        index: usize,
        text: &str,
    ) -> GuiResult<MenuItemId> {
        self.insert_menu_item_with_shortcut(menu_id, index, text, None)
    }

    /// Inserts an item with an optional keyboard shortcut at `index`.
    pub fn insert_menu_item_with_shortcut(
        &mut self,
        menu_id: MenuId,
        index: usize,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<MenuItemId> {
        Self::reject_embedded_nul(text)?;
        if let Some(shortcut_text) = shortcut {
            Self::reject_embedded_nul(shortcut_text)?;
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }

        let item_id = MenuItemId(self.next_menu_item_id);
        self.next_menu_item_id += 1;
        let position = match self.menus.get(&menu_id) {
            Some(items) => index.min(items.len()),
            None => index,
        };

        self.backend
            .insert_menu_item(menu_id, item_id, position, text, shortcut)?;

        if let Some(items) = self.menus.get_mut(&menu_id) {
            items.insert(position, item_id);
        }
        self.menu_item_to_menu.insert(item_id, menu_id);
        Ok(item_id)
    }

    /// Removes a menu item from its menu.
    ///
    /// Any `on_menu_item_selected` callback registered for the item is
    /// dropped with it, so a stale row cannot fire into a dead handler.
    pub fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let Some(menu_id) = self.menu_item_to_menu.get(&item_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };

        self.backend.remove_menu_item(item_id)?;

        if let Some(items) = self.menus.get_mut(&menu_id) {
            items.retain(|item| *item != item_id);
        }
        self.menu_item_to_menu.remove(&item_id);
        self.on_menu_item_selected.remove(&item_id);
        Ok(())
    }

    /// Detaches a submenu from its parent and drops it.
    ///
    /// The submenu's own rows and their callbacks go with it, mirroring
    /// `remove_menu_item`. Menus created with `create_menu` have no parent
    /// and are rejected.
    pub fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        let Some(parent_id) = self.menu_parents.get(&submenu_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };

        self.backend.remove_submenu(submenu_id)?;

        if let Some(slot) = self.submenu_slots.remove(&submenu_id) {
            if let Some(items) = self.menus.get_mut(&parent_id) {
                items.retain(|item| *item != slot);
            }
        }
        // Walk the detached subtree so nested submenus leave the bookkeeping
        // with their parent instead of dangling.
        let mut detached = vec![submenu_id];
        let mut index = 0;
        while index < detached.len() {
            let current = detached[index];
            index += 1;
            for (child, parent) in &self.menu_parents {
                if *parent == current {
                    detached.push(*child);
                }
            }
        }
        for menu_id in detached {
            self.menu_parents.remove(&menu_id);
            for item in self.menus.remove(&menu_id).unwrap_or_default() {
                self.menu_item_to_menu.remove(&item);
                self.on_menu_item_selected.remove(&item);
            }
        }
        Ok(())
    }

    /// Attaches a menu as a right-click context menu on any widget.
    ///
    /// Selecting an entry emits the usual `UiEvent::MenuItemSelected` with the
    /// same `MenuId`/`MenuItemId` pair that the menu bar would produce.
    pub fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        self.backend.attach_context_menu(widget_id, menu_id)
    }

    // System tray & status icons

    /// Creates a system tray icon with the given tooltip.
    ///
    /// The icon starts on the platform default image; pass pixels with
    /// [`Ui::create_tray_icon_with_icon`] or update them later with
    /// [`Ui::set_tray_icon_icon`].
    pub fn create_tray_icon(&mut self, tooltip: &str) -> GuiResult<TrayIconId> {
        self.create_tray_icon_with_icon_bytes(tooltip, None)
    }

    /// Creates a system tray icon with the given tooltip and icon pixels.
    ///
    /// `icon_bytes` travels to the backend through
    /// [`TrayIconSpec::icon_bytes`], so the payload uses the shared encoding
    /// contract documented there: a square straight-alpha RGBA raster, or an
    /// encoded container the lane recognises. Cocoa decodes either; Win32
    /// consumes the RGBA raster. A lane that cannot decode the payload fails
    /// this call rather than silently showing an image the application never
    /// asked for.
    pub fn create_tray_icon_with_icon(
        &mut self,
        tooltip: &str,
        icon_bytes: Vec<u8>,
    ) -> GuiResult<TrayIconId> {
        self.create_tray_icon_with_icon_bytes(tooltip, Some(icon_bytes))
    }

    fn create_tray_icon_with_icon_bytes(
        &mut self,
        tooltip: &str,
        icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<TrayIconId> {
        Self::reject_embedded_nul(tooltip)?;
        let id = TrayIconId(self.next_tray_icon_id);
        self.next_tray_icon_id += 1;
        let mut spec = TrayIconSpec::new(id, tooltip);
        spec.icon_bytes = icon_bytes;
        self.backend.create_tray_icon(&spec)?;
        self.tray_icons.insert(id, spec);
        Ok(id)
    }

    /// Destroys a system tray icon by id.
    pub fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.backend.destroy_tray_icon(id)?;
        self.tray_icons.remove(&id);
        Ok(())
    }

    /// Updates the hover tooltip for a system tray icon.
    pub fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(tooltip)?;
        self.backend.set_tray_icon_tooltip(id, tooltip)?;
        if let Some(spec) = self.tray_icons.get_mut(&id) {
            spec.tooltip = tooltip.to_owned();
        }
        Ok(())
    }

    /// Attaches or detaches a context menu for a system tray icon.
    pub fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        if let Some(menu_id) = menu {
            if !self.menus.contains_key(&menu_id) {
                return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
            }
        }
        self.backend.set_tray_icon_menu(id, menu)?;
        if let Some(spec) = self.tray_icons.get_mut(&id) {
            spec.menu = menu;
        }
        Ok(())
    }

    /// Shows or hides a system tray icon.
    pub fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        self.backend.set_tray_icon_visible(id, visible)?;
        if let Some(spec) = self.tray_icons.get_mut(&id) {
            spec.visible = visible;
        }
        Ok(())
    }

    /// Replaces the icon pixels of a system tray icon.
    ///
    /// `None` restores the platform default image. The stored specification is
    /// only updated once the backend accepted the new payload, so a lane that
    /// cannot swap icon pixels reports
    /// [`GuiError::UnsupportedCapability`] and leaves the icon unchanged.
    pub fn set_tray_icon_icon(
        &mut self,
        id: TrayIconId,
        icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<()> {
        self.backend.set_tray_icon_icon(id, icon_bytes.clone())?;
        if let Some(spec) = self.tray_icons.get_mut(&id) {
            spec.icon_bytes = icon_bytes;
        }
        Ok(())
    }

    /// Returns the specification of a registered system tray icon, if present.
    pub fn tray_icon(&self, id: TrayIconId) -> Option<&TrayIconSpec> {
        self.tray_icons.get(&id)
    }

    /// Returns a map of all currently registered system tray icons.
    pub fn tray_icons(&self) -> &HashMap<TrayIconId, TrayIconSpec> {
        &self.tray_icons
    }

    /// Shows a modal Yes/No confirm dialog and returns a token identifying
    /// it. The answer arrives as `UiEvent::DialogResponse { token, confirmed }`
    /// from the event queue. When a focused widget or window is available, its
    /// assistive technology receives an announcement before the modal backend
    /// call begins.
    pub fn show_confirm_dialog(&mut self, title: &str, message: &str) -> GuiResult<u64> {
        Self::reject_embedded_nul(title)?;
        Self::reject_embedded_nul(message)?;
        let announcement_target = self
            .focused
            .filter(|widget_id| self.widgets.contains_key(widget_id))
            .or_else(|| {
                self.widgets
                    .iter()
                    .find(|(_, spec)| spec.kind == WidgetKind::Window)
                    .map(|(widget_id, _)| *widget_id)
            });
        if let Some(widget_id) = announcement_target {
            self.backend.post_accessible_notification(
                widget_id,
                AccessibleNotification::Announcement(format!("{title}. {message}")),
            )?;
        }
        let token = self.next_dialog_token;
        self.next_dialog_token = self.next_dialog_token.saturating_add(1);
        self.backend.show_confirm_dialog(token, title, message)?;
        Ok(token)
    }

    /// Opens a native file dialog without creating a widget (dogfood report
    /// #5) and returns a token. The answer arrives as
    /// [`UiEvent::FileDialogResponse`] `{ token, paths }`; `paths` is empty
    /// when the user cancelled. Lanes without a function-style dialog report
    /// `GuiError::UnsupportedCapability("file_dialog")` (Win32 and Cocoa
    /// today); the `FileChooserDialog` widget keeps working everywhere.
    ///
    /// ```
    /// use native_gui_core::file_dialog::FileDialog;
    /// # fn demo<B: native_gui_core::ui::Backend>(ui: &mut native_gui_core::ui::Ui<B>) -> native_gui_core::error::GuiResult<()> {
    /// let token = ui.show_file_dialog(
    ///     FileDialog::save()
    ///         .title("Save jobs")
    ///         .filter("JSON", &["*.json"])
    ///         .suggested_name("jobs.json"),
    /// )?;
    /// // later: UiEvent::FileDialogResponse { token, paths } => ...
    /// # let _ = token; Ok(())
    /// # }
    /// ```
    pub fn show_file_dialog(&mut self, request: crate::file_dialog::FileDialog) -> GuiResult<u64> {
        request.validate()?;
        let token = self.next_dialog_token;
        self.backend.show_file_dialog(token, &request)?;
        self.next_dialog_token = self.next_dialog_token.saturating_add(1);
        Ok(token)
    }

    /// Returns the platform handles of a top-level window, for interop with
    /// renderers and native APIs (found while dogfooding).
    ///
    /// The window must exist and be realized (shown at least once). Backends
    /// without support (Mock, TUI, Web, and currently Win32/Cocoa unless they
    /// implement it) return [`GuiError::UnsupportedCapability`]. See also
    /// `Ui::window_handle` behind the `raw-window-handle` feature.
    pub fn native_window_handle(
        &self,
        window_id: WidgetId,
    ) -> GuiResult<crate::window_handle::NativeWindowHandle> {
        let spec = self
            .widgets
            .get(&window_id)
            .ok_or(GuiError::WidgetNotFound(window_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("native_window_handle"));
        }
        self.backend.native_window_handle(window_id)
    }

    /// Returns the platform handles of a GPU canvas widget (`VulkanCanvas`,
    /// `MetalCanvas`, or `GpuCanvas`).
    pub fn native_canvas_window_handle(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<crate::window_handle::NativeWindowHandle> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(feature = "widgets-canvas")]
        let is_gpu_canvas = matches!(
            spec.kind,
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas
        );
        #[cfg(not(feature = "widgets-canvas"))]
        let is_gpu_canvas = false;
        if !is_gpu_canvas {
            return Err(GuiError::UnsupportedWidget("native_canvas_window_handle"));
        }
        self.backend.native_canvas_window_handle(widget_id)
    }

    /// Returns a `raw-window-handle` 0.6 view of a GPU canvas widget
    /// (`VulkanCanvas`, `MetalCanvas`, or `GpuCanvas`) implementing
    /// `HasWindowHandle` and `HasDisplayHandle`.
    #[cfg(feature = "raw-window-handle")]
    pub fn canvas_window_handle(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<crate::window_handle::UiWindowHandle<'_>> {
        self.native_canvas_window_handle(widget_id)
            .map(crate::window_handle::UiWindowHandle::new)
    }

    /// Returns a `raw-window-handle` 0.6 view of a top-level window that
    /// implements `HasWindowHandle` and `HasDisplayHandle`.
    ///
    /// The result borrows the `Ui`, so the window cannot be removed while it
    /// is in use. Requires the `raw-window-handle` feature.
    ///
    /// ```ignore
    /// let handle = ui.window_handle(window)?;
    /// let surface = wgpu_instance.create_surface(handle)?; // any rwh 0.6 consumer
    /// ```
    #[cfg(feature = "raw-window-handle")]
    pub fn window_handle(
        &self,
        window_id: WidgetId,
    ) -> GuiResult<crate::window_handle::UiWindowHandle<'_>> {
        self.native_window_handle(window_id)
            .map(crate::window_handle::UiWindowHandle::new)
    }

    /// Enables or disables close-request interception for a window (GH-056).
    ///
    /// A guarded window reports [`UiEvent::CloseRequested`] instead of
    /// closing; the app answers the request (for example through
    /// [`Ui::show_confirm_dialog`]) and approves a close by disabling the
    /// guard and calling [`Ui::remove`]. Lanes without interception return
    /// [`GuiError::UnsupportedCapability`].
    pub fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::CloseGuard)?;
        self.backend.set_close_guard(widget_id, guarded)
    }

    /// Reports timer operations available on this backend.
    pub fn timer_capabilities(&self) -> TimerCapabilities {
        self.backend.timer_capabilities()
    }

    /// Reports timer-driven motion support on this backend.
    pub fn motion_capabilities(&self) -> MotionCapabilities {
        self.backend.motion_capabilities()
    }

    /// Starts a linear motion driven by the backend's timer event loop.
    ///
    /// Coalesced ticks use a bounded 16 ms cadence. The first tick is at
    /// `min(duration, 16 ms)` and completion is reported at the first tick at
    /// or after `duration`. Zero duration is invalid; exhausted motion/timer
    /// IDs and a backend deadline that overflows its clock return errors
    /// without registering a motion.
    pub fn start_motion(&mut self, widget_id: WidgetId, spec: MotionSpec) -> GuiResult<MotionId> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        spec.validate()?;
        if !self.backend.motion_capabilities().motions {
            return Err(GuiError::UnsupportedCapability("ui_motion".to_owned()));
        }

        let timer_capabilities = self.backend.timer_capabilities();
        if !timer_capabilities.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        if !timer_capabilities.widget_timers {
            return Err(GuiError::UnsupportedCapability("widget_timer".to_owned()));
        }

        let motion = MotionId(self.next_motion_id);
        let next_motion_id =
            self.next_motion_id
                .checked_add(1)
                .ok_or(GuiError::ResourceExhausted {
                    operation: "motion id allocation",
                    code: None,
                })?;
        let timer = self.allocate_timer_id()?;
        self.backend.start_widget_timer(
            timer,
            widget_id,
            TimerSpec {
                first_delay: spec.duration.min(MOTION_TICK_CADENCE),
                interval: Some(MOTION_TICK_CADENCE),
                coalesce: true,
            },
            TimerStopPolicy::Remove,
        )?;

        self.next_motion_id = next_motion_id;
        self.motions.insert(
            motion,
            ActiveMotion {
                timer,
                widget_id,
                spec,
            },
        );
        self.motion_timers.insert(timer, motion);
        Ok(motion)
    }

    /// Cancels a live motion and purges any not-yet-delivered progress events.
    pub fn cancel_motion(&mut self, motion: MotionId) -> GuiResult<()> {
        let active = self
            .motions
            .get(&motion)
            .copied()
            .ok_or_else(|| GuiError::Backend(format!("Motion not found: {}", motion.0)))?;
        self.backend.cancel_timer(active.timer)?;
        self.motions.remove(&motion);
        self.motion_timers.remove(&active.timer);
        self.purge_motion_events(motion, active.timer);
        Ok(())
    }

    /// Starts a one-shot or repeating timer on the UI event loop.
    pub fn start_timer(&mut self, spec: TimerSpec) -> GuiResult<TimerId> {
        spec.validate()?;
        if !self.backend.timer_capabilities().timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        let timer = self.allocate_timer_id()?;
        self.backend.start_timer(timer, spec)?;
        Ok(timer)
    }

    /// Starts a timer whose lifecycle follows a widget's removal/hide policy.
    pub fn start_widget_timer(
        &mut self,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<TimerId> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        spec.validate()?;
        let capabilities = self.backend.timer_capabilities();
        if !capabilities.timers {
            return Err(GuiError::UnsupportedCapability("ui_timer".to_owned()));
        }
        if !capabilities.widget_timers {
            return Err(GuiError::UnsupportedCapability("widget_timer".to_owned()));
        }
        let timer = self.allocate_timer_id()?;
        self.backend
            .start_widget_timer(timer, widget_id, spec, stop_policy)?;
        Ok(timer)
    }

    /// Cancels a live timer; unknown, cancelled, or fired ids use the backend's
    /// `Timer not found: {id}` error convention.
    pub fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.backend.cancel_timer(timer)
    }

    fn allocate_timer_id(&mut self) -> GuiResult<TimerId> {
        let timer = TimerId(self.next_timer_id);
        self.next_timer_id =
            self.next_timer_id
                .checked_add(1)
                .ok_or(GuiError::ResourceExhausted {
                    operation: "timer id allocation",
                    code: None,
                })?;
        Ok(timer)
    }

    /// Reports the extended window features available from this backend.
    pub fn window_capabilities(&self) -> WindowCapabilities {
        self.backend.window_capabilities()
    }

    /// Validates and applies portable options to a top-level window.
    pub fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: WindowOptions,
    ) -> GuiResult<()> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_options"));
        }

        self.validate_window_options(widget_id, &options)?;
        self.backend.set_window_options(widget_id, &options)?;
        self.window_options.insert(widget_id, options);
        Ok(())
    }

    /// Returns the options last applied to a window, or the portable defaults.
    pub fn window_options(&self, widget_id: WidgetId) -> GuiResult<WindowOptions> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("window_options"));
        }
        Ok(self
            .window_options
            .get(&widget_id)
            .copied()
            .unwrap_or_default())
    }

    /// Hides an active popup at the backend without reporting a user-dismissal event.
    ///
    /// User- and OS-initiated dismissals arrive separately as
    /// [`UiEvent::PopupDismissed`].
    pub fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("dismiss_popup"));
        }
        if self
            .window_options
            .get(&widget_id)
            .is_none_or(|options| options.role != WindowRole::Popup)
        {
            return Err(GuiError::Backend(format!(
                "Widget {} is not a popup window",
                widget_id.0
            )));
        }
        if !self.backend.window_capabilities().anchored_popups {
            return Err(GuiError::UnsupportedCapability("window_popup".to_owned()));
        }
        self.backend.dismiss_popup(widget_id)?;
        self.hidden_widgets.insert(widget_id);
        Ok(())
    }

    fn validate_window_options(
        &self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        if !options.opacity.is_finite() || !(0.0..=1.0).contains(&options.opacity) {
            return Err(GuiError::Backend(
                "Window opacity must be finite and between 0.0 and 1.0".to_owned(),
            ));
        }
        if let WindowShape::Rounded { radius } = options.shape {
            if radius <= 0 {
                return Err(GuiError::Backend(
                    "Rounded window radius must be positive".to_owned(),
                ));
            }
        }
        if let WindowPlacement::Anchored {
            widget_id: anchor, ..
        } = options.placement
        {
            if !self.widgets.contains_key(&anchor) {
                return Err(GuiError::WidgetNotFound(anchor.0));
            }
            if anchor == widget_id {
                return Err(GuiError::Backend(
                    "A window cannot be anchored to itself".to_owned(),
                ));
            }
        }
        if let Some(owner) = options.transient_for {
            let owner_spec = self
                .widgets
                .get(&owner)
                .ok_or(GuiError::WidgetNotFound(owner.0))?;
            if owner == widget_id || owner_spec.kind != WidgetKind::Window {
                return Err(GuiError::UnsupportedWidget("window_transient"));
            }
            let mut cursor = Some(owner);
            while let Some(current) = cursor {
                if current == widget_id {
                    return Err(GuiError::Backend(
                        "Transient window ownership cannot form a cycle".to_owned(),
                    ));
                }
                cursor = self
                    .window_options
                    .get(&current)
                    .and_then(|parent| parent.transient_for);
            }
        }

        let capabilities = self.backend.window_capabilities();
        if options.role == WindowRole::Popup && !capabilities.anchored_popups {
            return Err(GuiError::UnsupportedCapability("window_popup".to_owned()));
        }
        if options.role == WindowRole::Splash
            && (!capabilities.undecorated
                || !capabilities.always_on_top
                || options.decorations
                || options.stacking != Stacking::AlwaysOnTop
                || options.focus != WindowFocusPolicy::NoTake)
        {
            return Err(GuiError::UnsupportedCapability("window_splash".to_owned()));
        }
        if options.dismiss_on_focus_loss && !capabilities.popup_focus_dismissal {
            return Err(GuiError::UnsupportedCapability(
                "window_popup_focus_dismiss".to_owned(),
            ));
        }
        if options.transient_for.is_some() && !capabilities.transient_ownership {
            return Err(GuiError::UnsupportedCapability(
                "window_transient".to_owned(),
            ));
        }
        if !options.decorations && !capabilities.undecorated {
            return Err(GuiError::UnsupportedCapability(
                "window_undecorated".to_owned(),
            ));
        }
        if options.stacking == Stacking::AlwaysOnTop && !capabilities.always_on_top {
            return Err(GuiError::UnsupportedCapability(
                "window_always_on_top".to_owned(),
            ));
        }
        if options.opacity < 1.0 && !capabilities.uniform_translucency {
            return Err(GuiError::UnsupportedCapability(
                "window_translucent".to_owned(),
            ));
        }
        if matches!(options.shape, WindowShape::Rounded { .. }) && !capabilities.shape_rounded {
            return Err(GuiError::UnsupportedCapability(
                "window_shape_rounded".to_owned(),
            ));
        }
        for effect in [options.show_effect, options.hide_effect] {
            match effect {
                ShowEffect::None => {}
                ShowEffect::Fade { .. } if !capabilities.show_fade => {
                    return Err(GuiError::UnsupportedCapability(
                        "window_show_fade".to_owned(),
                    ));
                }
                ShowEffect::Slide { .. } if !capabilities.show_slide => {
                    return Err(GuiError::UnsupportedCapability(
                        "window_show_slide".to_owned(),
                    ));
                }
                _ => {}
            }
        }
        if options.role == WindowRole::Popup
            && (!matches!(options.placement, WindowPlacement::Anchored { .. })
                || options.transient_for.is_none())
        {
            return Err(GuiError::Backend(
                "Popup windows require an anchor and a transient owner".to_owned(),
            ));
        }
        if options.dismiss_on_focus_loss && options.role != WindowRole::Popup {
            return Err(GuiError::Backend(
                "Focus-loss dismissal is only valid for popup windows".to_owned(),
            ));
        }
        Ok(())
    }

    /// Updates text content for a widget.
    ///
    /// An embedded NUL is rejected before the spec or the backend changes.
    /// Native string APIs (`SetWindowTextW`, GTK C strings, `NSString`)
    /// truncate at the first NUL, so accepting one would store a suffix the
    /// control never shows.
    pub fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(text)?;
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let kind = spec.kind;
        let previous_text = spec.text.replace(text.to_owned());
        let previous_selection = spec.text_selection;
        if let Some((start, end)) = spec.text_selection {
            let len = text.chars().count();
            spec.text_selection = Some((start.min(len), end.min(len)));
        }
        if let Err(error) = self.backend.set_text(widget_id, text) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.text = previous_text;
                spec.text_selection = previous_selection;
            }
            return Err(error);
        }
        if previous_text.as_deref() != Some(text) && Self::is_text_sized_kind(kind) {
            if let Some(&node) = self.layout_nodes.get(&widget_id) {
                if let Ok(rev) = self.layout_tree.node(node).map(|n| n.measurement_revision()) {
                    let _ = self.layout_tree.set_measurement_revision(node, rev + 1);
                }
            }
            self.invalidate_layout(widget_id);
        }
        self.backend
            .post_accessible_notification(widget_id, AccessibleNotification::TextChanged)
    }

    /// Sets horizontal alignment for a label.
    ///
    /// The value is stored only after the backend accepts it, so a lane
    /// without this mapping leaves the shared spec unchanged.
    pub fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::LabelAlignment)?;
        self.backend.set_label_alignment(widget_id, alignment)?;
        self.widgets
            .get_mut(&widget_id)
            .expect("widget spec remains present during setter")
            .label_alignment = alignment;
        Ok(())
    }

    /// Sets the line-wrapping mode for a label.
    ///
    /// The value is stored only after the backend accepts it, so an
    /// unsupported wrapping mode leaves the shared spec unchanged.
    pub fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let previous_wrap = {
            let spec = self.widget_spec(widget_id)?;
            spec.ensure_property(WidgetProperty::LabelWrap)?;
            spec.label_wrap
        };
        self.backend.set_label_wrap(widget_id, wrap)?;
        self.widgets
            .get_mut(&widget_id)
            .expect("widget spec remains present during setter")
            .label_wrap = wrap;
        if previous_wrap != wrap {
            if let Some(&node) = self.layout_nodes.get(&widget_id) {
                if let Ok(rev) = self.layout_tree.node(node).map(|n| n.measurement_revision()) {
                    let _ = self.layout_tree.set_measurement_revision(node, rev + 1);
                }
            }
            self.invalidate_layout(widget_id);
        }
        Ok(())
    }

    /// Reads the live text selection, in Unicode characters (not bytes/UTF-16).
    pub fn text_selection(&self, widget_id: WidgetId) -> GuiResult<(usize, usize)> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.ensure_property(WidgetProperty::TextSelection)?;
        self.backend.text_selection(widget_id)
    }

    /// Selects a character range in a text control.
    ///
    /// Offsets are character positions (Unicode scalar values): `start`
    /// inclusive, `end` exclusive, so `(0, 0)` places a caret at the start.
    /// The range is mirrored in the widget spec and forwarded to the
    /// backend's native selection mapping (`TextInput`, `TextArea`, `RichText`).
    pub fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        if start > end {
            return Err(GuiError::Backend(
                "Text selection start must be <= end".to_owned(),
            ));
        }
        self.require_property(widget_id, WidgetProperty::TextSelection)?;
        self.backend.set_text_selection(widget_id, start, end)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.text_selection = Some((start, end));
        }
        Ok(())
    }

    /// Sets the completion/suggestion item list for a `TextInput`.
    ///
    /// The shared model stores the full list and the backend applies it to
    /// its native completion source; the lane owns filtering and its popup
    /// (see `docs/widget-expansion-roadmap.md`, "TextInput completion").
    /// The call is transactional: the shared spec records `items` only after
    /// the backend accepted them, so a lane without a completion mapping
    /// (typed [`GuiError::UnsupportedCapability`] with the `"text_completion"`
    /// identifier) leaves the model exactly as it was.
    pub fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::TextCompletion)?;
        self.backend.set_text_completion_items(widget_id, items)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.completion_items = items.to_vec();
        }
        Ok(())
    }

    /// Sets placeholder/hint text on a `TextInput` widget.
    ///
    /// An embedded NUL is rejected before the spec or the backend changes:
    /// cue-banner APIs (`EM_SETCUEBANNER`, GTK placeholder, AppKit
    /// `setPlaceholderString:`) truncate at the first NUL.
    pub fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(text)?;
        let spec = self.require_property(widget_id, WidgetProperty::PlaceholderText)?;
        let previous = spec.placeholder_text.clone();
        spec.placeholder_text = if text.is_empty() {
            None
        } else {
            Some(text.to_owned())
        };
        if let Err(error) = self.backend.set_placeholder_text(widget_id, text) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.placeholder_text = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Enables or disables native password/secret masking on a `TextInput`
    /// widget (issue #117).
    ///
    /// When enabled, typed and pasted text is visually masked by the native
    /// control while `Ui::text` and `UiEvent::TextChanged` continue to carry
    /// the real unmasked value.
    pub fn set_password_mode(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::PasswordMode)?;
        let previous = spec.password_mode;
        spec.password_mode = enabled;
        if let Err(error) = self.backend.set_password_mode(widget_id, enabled) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.password_mode = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Returns whether `TextInput` `widget_id` has password masking enabled.
    pub fn is_password_mode(&self, widget_id: WidgetId) -> bool {
        self.widgets
            .get(&widget_id)
            .is_some_and(|spec| spec.password_mode)
    }

    /// Sets monospace font rendering on a supported widget (`TextArea`, `TextInput`, `Label`,
    /// `RichText`).
    pub fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::Monospace)?;
        self.backend.set_monospace(widget_id, monospace)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.monospace = monospace;
        }
        Ok(())
    }

    /// Sets an explicit font family, size, weight, and slant on a supported widget (`Label`, `Button`, `TextInput`, `TextArea`).
    ///
    /// Passing `None` clears the custom font back to the active theme/platform default.
    pub fn set_font(
        &mut self,
        widget_id: WidgetId,
        font: Option<&FontDescriptor>,
    ) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::Font)?;
        if let Some(descriptor) = font {
            descriptor
                .validate()
                .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
        let previous = self
            .widgets
            .get(&widget_id)
            .and_then(|spec| spec.font.clone());
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.font = font.cloned();
        }
        if let Err(error) = self.backend.set_font(widget_id, font) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.font = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets per-row [`IconRole`] icons on a `DataList` or `ListView` widget.
    ///
    /// Each slot aligns by row index (`None` omits an icon for that row); passing
    /// an empty slice clears all row icons.
    pub fn set_row_icons(
        &mut self,
        widget_id: WidgetId,
        icons: &[Option<IconRole>],
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::RowIcons)?;
        let previous = std::mem::replace(&mut spec.row_icons, icons.to_vec());
        if let Err(error) = self.backend.set_row_icons(widget_id, icons) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.row_icons = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Enables or disables the native control's built-in spell checking on a
    /// `TextArea` or `RichText` (NSTextView continuous checking, RichEdit
    /// `IMF_SPELLCHECKING`). No dictionary engine is bundled: lanes whose
    /// control has no built-in checker (GTK4 `GtkTextView`, TUI, Web) return
    /// [`GuiError::UnsupportedCapability`].
    pub fn set_spell_check(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        #[cfg(feature = "widgets-text")]
        let is_text = matches!(spec.kind, WidgetKind::TextArea | WidgetKind::RichText);
        #[cfg(not(feature = "widgets-text"))]
        let is_text = {
            let _ = spec;
            false
        };
        if !is_text {
            return Err(GuiError::UnsupportedWidget("set_spell_check"));
        }
        self.backend.set_spell_check(widget_id, enabled)
    }

    /// Sets styled text runs on a `RichText` widget.
    pub fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::RichTextRuns)?;
        self.backend.set_rich_text_runs(widget_id, runs)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.rich_text_runs = runs.to_vec();
        }
        Ok(())
    }

    /// Sets inline images on a `RichText` widget.
    pub fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[RichTextImage],
    ) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::RichTextImages)?;
        self.backend.set_rich_text_images(widget_id, images)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.rich_text_images = images.to_vec();
        }
        Ok(())
    }

    /// Updates checked state for a widget that supports it.
    pub fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::Checked)?;
        let previous = spec.checked;
        spec.checked = Some(checked);
        if let Err(error) = self.backend.set_checked(widget_id, checked) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.checked = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets numeric value for widgets that support it.
    pub fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::Value)?;
        let previous = spec.value;
        spec.value = Some(value);
        if let Err(error) = self.backend.set_value(widget_id, value) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.value = previous;
            }
            return Err(error);
        }
        self.backend
            .post_accessible_notification(widget_id, AccessibleNotification::ValueChanged)
    }

    /// Sets numeric range for widgets that support it.
    pub fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        if min > max {
            return Err(GuiError::Backend(
                "Widget range min must be <= max".to_owned(),
            ));
        }

        let spec = self.require_property(widget_id, WidgetProperty::Range)?;
        let previous = spec.range;
        spec.range = Some((min, max));
        if let Err(error) = self.backend.set_range(widget_id, min, max) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.range = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets step value for widgets that support it.
    pub fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        if step <= 0 {
            return Err(GuiError::Backend("Widget step must be positive".to_owned()));
        }

        let spec = self.require_property(widget_id, WidgetProperty::Step)?;
        let previous = spec.step;
        spec.step = Some(step);
        if let Err(error) = self.backend.set_step(widget_id, step) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.step = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets selected index for widgets that support item/page selection.
    ///
    /// On a widget with keyed rows, the index is also mapped to its
    /// [`RowKey`] so a later [`Self::set_rows_keyed`] follows the selection
    /// by identity instead of by position.
    pub fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::SelectedIndex)?;
        let previous = spec.selected_index;
        spec.selected_index = Some(index);
        if let Err(error) = self.backend.set_selected_index(widget_id, index) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.selected_index = previous;
            }
            return Err(error);
        }
        self.record_keyed_selection(widget_id, &[index]);
        Ok(())
    }

    /// Sets page labels for a tabs widget.
    ///
    /// Labels follow the attached pages in attach order; pages without a
    /// label keep the backend placeholder header. The WYSIWYG inspector and
    /// app code can now drive `WidgetSpec.tab_items` at runtime.
    pub fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        for item in items {
            Self::reject_embedded_nul(item)?;
        }
        let spec = self.require_property(widget_id, WidgetProperty::TabItems)?;
        let previous = spec.tab_items.clone();
        spec.tab_items = items.to_vec();
        self.invalidate_layout(widget_id);
        if let Err(error) = self.backend.set_tab_items(widget_id, items) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.tab_items = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Resolves the dynamic minimum height floor for a `Tabs` widget strip.
    ///
    /// If the backend provides a positive natural height for the widget (e.g.
    /// measured tab strip typography, platform theme metrics, or DPI-scaled tab buttons),
    /// that height is used as the floor. Otherwise, falls back to [`MIN_TABS_HEIGHT`] (30.0 pt).
    pub fn min_tabs_height(&self, widget_id: WidgetId) -> f32 {
        self.backend
            .natural_size(widget_id)
            .map(|(_, h)| h as f32)
            .filter(|h| *h > 0.0)
            .unwrap_or(MIN_TABS_HEIGHT)
    }

    /// Alias for [`Self::min_tabs_height`] for ergonomic naming.
    pub fn tabs_min_height(&self, widget_id: WidgetId) -> f32 {
        self.min_tabs_height(widget_id)
    }

    /// Sets multiple selected indices for multi-select list/tree widgets.
    ///
    /// On a widget with keyed rows, the indices are also mapped to
    /// their [`RowKey`]s so a later [`Self::set_rows_keyed`] keeps the
    /// surviving members selected.
    pub fn set_selected_indices(
        &mut self,
        widget_id: WidgetId,
        indices: &[usize],
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::SelectedIndices)?;
        let previous = spec.selected_indices.clone();
        spec.selected_indices = indices.to_vec();
        if let Err(error) = self.backend.set_selected_indices(widget_id, indices) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.selected_indices = previous;
            }
            return Err(error);
        }
        self.record_keyed_selection(widget_id, indices);
        Ok(())
    }

    /// Enables/disables row drag-source and drop-target behavior on a row
    /// widget (ListView/DataList/DataGrid/TreeView).
    ///
    /// Drags started from a source widget emit `UiEvent::DragStarted` with the
    /// dragged row indices; dropping onto a target emits `UiEvent::Dropped`
    /// with the hit-tested `target_index` and the `source_indices`.
    pub fn set_row_drag(
        &mut self,
        widget_id: WidgetId,
        source: bool,
        target: bool,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::RowDrag)?;
        let previous_source = spec.row_drag_source;
        let previous_target = spec.row_drop_target;
        spec.row_drag_source = source;
        spec.row_drop_target = target;
        if let Err(error) = self.backend.set_row_drag(widget_id, source, target) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.row_drag_source = previous_source;
                spec.row_drop_target = previous_target;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Configures an additive text/custom-MIME drag source.
    ///
    /// MIME values are normalized to lowercase and duplicate kinds are
    /// removed while preserving preference order. Existing row drags remain
    /// configured independently through [`Self::set_row_drag`].
    pub fn set_drag_source(
        &mut self,
        widget_id: WidgetId,
        mut options: DragSourceOptions,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        options.kinds = normalize_kinds(options.kinds)?;
        let capabilities = self.backend.drag_capabilities();
        for kind in &options.kinds {
            if !capabilities.supports_kind(kind) {
                let identifier = match kind {
                    DragPayloadKind::Text => "drag_text",
                    DragPayloadKind::Custom { .. } => "drag_custom_mime",
                };
                return Err(GuiError::UnsupportedCapability(identifier.to_owned()));
            }
        }
        self.backend.set_drag_source_options(widget_id, &options)?;
        self.drag_sources.insert(widget_id, options);
        Ok(())
    }

    /// Configures accepted text/custom-MIME kinds and the requested drop effect.
    ///
    /// This is separate from [`Self::set_drop_target`], which retains its
    /// existing boolean file/URL/text API.
    pub fn set_drag_target_options(
        &mut self,
        widget_id: WidgetId,
        mut options: DragTargetOptions,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        options.kinds = normalize_kinds(options.kinds)?;
        let capabilities = self.backend.drag_capabilities();
        for kind in &options.kinds {
            if !capabilities.supports_kind(kind) {
                let identifier = match kind {
                    DragPayloadKind::Text => "drag_text",
                    DragPayloadKind::Custom { .. } => "drag_custom_mime",
                };
                return Err(GuiError::UnsupportedCapability(identifier.to_owned()));
            }
        }
        if options.effect != DropEffect::None && !capabilities.drop_feedback {
            return Err(GuiError::UnsupportedCapability("drop_feedback".to_owned()));
        }
        self.backend.set_drag_target_options(widget_id, &options)?;
        self.drag_targets.insert(widget_id, options);
        Ok(())
    }

    /// Reports support for text, custom-MIME, feedback, and preview operations.
    pub fn drag_capabilities(&self) -> DragCapabilities {
        self.backend.drag_capabilities()
    }

    /// Enables/disables accepting external file drops from the OS shell.
    ///
    /// When enabled, files dragged and dropped from native shell file managers
    /// (e.g. Windows Explorer, macOS Finder, GNOME Files/Nautilus) emit
    /// `UiEvent::FilesDropped { widget_id, paths }`.
    pub fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        self.set_drop_target(widget_id, enabled)
    }

    /// Enables or disables drop target support on a widget for files, URLs, and text.
    ///
    /// When enabled, dropping files emits [`UiEvent::FilesDropped`], dropping
    /// URLs emits [`UiEvent::UrlsDropped`], and dropping plain text emits
    /// [`UiEvent::TextDropped`]. When dropped onto text widgets (such as
    /// [`WidgetKind::RichText`] or [`WidgetKind::TextArea`]), the drop event
    /// includes the character caret offset where the drop occurred.
    pub fn set_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }

        self.backend.set_drop_target(widget_id, enabled)?;
        let spec = self
            .widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.file_drop_target = enabled;
        Ok(())
    }

    /// Sets preferred dimensions for a widget.
    ///
    /// The request is written into the widget's layout style as well as the
    /// spec and the backend, mirroring [`Self::set_container_direction`], so
    /// a later `compute_layout` pass honours it instead of rewriting it with
    /// the computed value (imperative and declarative authoring must produce
    /// the same result).
    pub fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if width <= 0 || height <= 0 {
            return Err(GuiError::Backend("Widget size must be positive".to_owned()));
        }

        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let previous_size = spec.size;
        spec.size = Some((width, height));
        if let Err(error) = self.backend.set_size(widget_id, width, height) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.size = previous_size;
            }
            return Err(error);
        }
        self.sync_layout_size(widget_id, width, height);
        self.enable_auto_layout();
        if self.layout_roots.contains(&widget_id) {
            self.layout_root_sizes
                .insert(widget_id, (width as f32, height as f32));
            self.invalidate_layout(widget_id);
        }
        Ok(())
    }

    /// Sets how much of its parent container's spare main-axis space a
    /// widget absorbs on each layout pass.
    ///
    /// This is the imperative counterpart of the declarative
    /// [`crate::declarative::Node::flex_grow`]: `0.0` (the default) keeps
    /// the widget at its requested or natural size, while positive factors
    /// split the remaining space between growing siblings proportionally. A
    /// [`Self::set_size`] request becomes the widget's basis, so a pinned
    /// pane still grows when its window is enlarged. The main axis is the
    /// parent's [`ContainerDirection`]; layout roots registered with
    /// [`Self::set_layout_root`] apply the change on their next resize, and
    /// [`Self::compute_layout`] applies it immediately.
    pub fn set_flex_grow(&mut self, widget_id: WidgetId, grow: f32) -> GuiResult<()> {
        if !grow.is_finite() || grow < 0.0 {
            return Err(GuiError::Backend(
                "Flex grow must be a finite, non-negative number".to_owned(),
            ));
        }
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.enable_auto_layout();
        if let Some(&lnode) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut lstyle) = self.layout_tree.style(lnode).cloned() {
                if lstyle.flex_grow != grow {
                    lstyle.flex_grow = grow;
                    let _ = self.layout_tree.set_style(lnode, lstyle);
                    self.invalidate_layout(widget_id);
                }
            }
        }
        Ok(())
    }

    /// Returns the flex-grow factor set by [`Self::set_flex_grow`].
    pub fn flex_grow(&self, widget_id: WidgetId) -> GuiResult<f32> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let node = self
            .layout_nodes
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        self.layout_tree.style(*node).map(|style| style.flex_grow)
    }

    /// Sets the smallest size layout passes may give a widget.
    ///
    /// Unlike [`Self::set_size`], which pins both axes, a minimum leaves the
    /// widget free to stretch across its parent's cross axis and, with
    /// [`Self::set_flex_grow`], along the main axis - the usual way to keep a
    /// designed size for a pane while letting it fill a larger window. A `0`
    /// component leaves that axis unconstrained; `(0, 0)` clears the minimum.
    /// Applies on the next [`Self::compute_layout`] or layout-root resize.
    ///
    /// The floor is recorded on the shared model and forwarded to the backend
    /// so lanes that own their automatic layout (Win32) honour it too, not
    /// just the shared pass.
    pub fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if width < 0 || height < 0 {
            return Err(GuiError::Backend(
                "Minimum size must not be negative".to_owned(),
            ));
        }
        if !self.widgets.contains_key(&widget_id) || !self.layout_nodes.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.enable_auto_layout();
        self.backend.set_min_size(widget_id, width, height)?;
        let previous = if width == 0 && height == 0 {
            self.min_sizes.remove(&widget_id)
        } else {
            self.min_sizes.insert(widget_id, (width, height))
        };
        if previous.unwrap_or((0, 0)) != (width, height) {
            self.invalidate_layout(widget_id);
        }
        Ok(())
    }

    /// Returns the minimum recorded by [`Self::set_min_size`], `(0, 0)` when
    /// none is set.
    pub fn min_size(&self, widget_id: WidgetId) -> GuiResult<(i32, i32)> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(self.min_sizes.get(&widget_id).copied().unwrap_or((0, 0)))
    }

    /// Sets a width-only constraint on a widget's layout node, leaving its
    /// height unconstrained.
    ///
    /// This allows panels and inspectors (such as in `gui_photo_gallery`)
    /// to fix their width without having to re-pin their height to match
    /// their container when the window resizes.
    pub fn set_preferred_width(&mut self, widget_id: WidgetId, width: u32) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.enable_auto_layout();
        let Some(&lnode) = self.layout_nodes.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if let Ok(mut lstyle) = self.layout_tree.style(lnode).cloned() {
            if width == 0 {
                self.preferred_widths.remove(&widget_id);
                lstyle.min_size.width = crate::layout::Dimension::length(0.0);
                lstyle.min_size.height = crate::layout::Dimension::Auto;
            } else {
                self.preferred_widths.insert(widget_id, width);
                lstyle.min_size.width = crate::layout::Dimension::length(width as f32);
                lstyle.min_size.height = crate::layout::Dimension::Auto;
            }
            let _ = self.layout_tree.set_style(lnode, lstyle);
        }

        self.invalidate_layout(widget_id);
        Ok(())
    }

    /// Returns the preferred width set by [`Self::set_preferred_width`], or `None` if not set.
    pub fn preferred_width(&self, widget_id: WidgetId) -> GuiResult<Option<u32>> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(self.preferred_widths.get(&widget_id).copied())
    }

    /// Sets the layout style on a widget using Native GUI-owned layout types.
    ///
    /// Validates all numeric constraints (finite numbers, non-negative factors and dimensions)
    /// before applying the style and schedules an incremental layout invalidation pass.
    pub fn set_layout_style(
        &mut self,
        widget_id: WidgetId,
        style: crate::layout::Style,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let Some(&lnode) = self.layout_nodes.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        self.enable_auto_layout();
        style.validate()?;
        let explicit_axes = (!style.size.width.is_auto(), !style.size.height.is_auto());
        self.layout_tree.set_style(lnode, style)?;
        if explicit_axes.0 || explicit_axes.1 {
            self.explicit_size_axes.insert(widget_id, explicit_axes);
        } else {
            self.explicit_size_axes.remove(&widget_id);
        }
        self.invalidate_layout(widget_id);
        Ok(())
    }

    /// Returns the current layout style of a widget as an native-gui-owned
    /// [`crate::layout::Style`].
    pub fn layout_style(&self, widget_id: WidgetId) -> GuiResult<crate::layout::Style> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let Some(&node) = self.layout_nodes.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        self.layout_tree.style(node).cloned()
    }

    /// Returns the computed layout rectangle for a widget in parent-local coordinates.
    pub fn layout_rect(&self, widget_id: WidgetId) -> GuiResult<crate::layout::LayoutRect> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let Some(&node) = self.layout_nodes.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let rect = self.layout_tree.layout(node)?;
        self.parent_local_layout_rect(widget_id, rect)
    }

    /// Returns the widget's live physical client size `(width, height)` in pixels,
    /// returning `(0, 0)` when minimized or collapsed.
    pub fn widget_physical_size(&self, widget_id: WidgetId) -> GuiResult<(u32, u32)> {
        let (_, _, pw, ph) = self.widget_client_extent(widget_id)?;
        Ok((pw, ph))
    }

    /// Returns both logical client dimensions and physical pixel dimensions
    /// `(logical_w, logical_h, phys_w, phys_h)` for a widget (e.g. GPU canvas),
    /// returning all zeros when minimized or collapsed.
    pub fn widget_client_extent(&self, widget_id: WidgetId) -> GuiResult<(f32, f32, u32, u32)> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if let Some(extent) = self.backend.widget_client_extent(widget_id) {
            return Ok(extent);
        }
        let scale = self.backend.widget_scale_factor(widget_id).max(0.5);
        match self.layout_rect(widget_id) {
            Ok(rect) if rect.width > 0.0 && rect.height > 0.0 => {
                let pw = (rect.width as f64 * scale).round().max(0.0) as u32;
                let ph = (rect.height as f64 * scale).round().max(0.0) as u32;
                if pw == 0 || ph == 0 {
                    Ok((0.0, 0.0, 0, 0))
                } else {
                    Ok((rect.width, rect.height, pw, ph))
                }
            }
            _ => Ok((0.0, 0.0, 0, 0)),
        }
    }

    /// Renders the computed layout of `root` and its descendants as an
    /// indented text tree, one widget per line: id, kind, text, the
    /// parent-local rect from the last [`Self::compute_layout`], and flags
    /// for hidden widgets, `flex_grow`, and app minimum sizes. A debugging
    /// aid for "why is this row zero pixels tall?" (found while dogfooding);
    /// the format is for humans and may change.
    ///
    /// ```
    /// # use native_gui_core::ui::Ui;
    /// # use native_gui_core::widgets::WidgetKind;
    /// # fn demo<B: native_gui_core::ui::Backend>(ui: &mut Ui<B>) -> native_gui_core::error::GuiResult<()> {
    /// let window = ui.create(WidgetKind::Window, Some("Main"))?;
    /// ui.compute_layout(window, 640.0, 480.0)?;
    /// eprintln!("{}", ui.debug_layout(window)?);
    /// # Ok(())
    /// # }
    /// ```
    pub fn debug_layout(&self, root: WidgetId) -> GuiResult<String> {
        use std::fmt::Write as _;
        if !self.widgets.contains_key(&root) {
            return Err(GuiError::WidgetNotFound(root.0));
        }
        let mut out = String::new();
        let mut stack = vec![(root, 0usize)];
        while let Some((id, depth)) = stack.pop() {
            let Some(spec) = self.widgets.get(&id) else {
                continue;
            };
            let _ = write!(
                out,
                "{:indent$}#{} {:?}",
                "",
                id.0,
                spec.kind,
                indent = depth * 2
            );
            if let Some(text) = spec.text.as_deref().filter(|text| !text.is_empty()) {
                let short: String = text.chars().take(32).collect();
                let ellipsis = if text.chars().count() > 32 { "…" } else { "" };
                let _ = write!(out, " {short:?}{ellipsis}");
            }
            match self.layout_rect(id) {
                Ok(rect) => {
                    let _ = write!(
                        out,
                        " @({}, {}) {}x{}",
                        rect.x, rect.y, rect.width, rect.height
                    );
                    if !self.is_effectively_hidden(id) && (rect.width <= 0.0 || rect.height <= 0.0)
                    {
                        out.push_str(" [ZERO-SIZE]");
                    }
                }
                Err(_) => out.push_str(" @(no layout node)"),
            }
            if self.is_effectively_hidden(id) {
                out.push_str(" [hidden]");
            }
            if let Some(&node) = self.layout_nodes.get(&id) {
                if let Ok(style) = self.layout_tree.style(node) {
                    if style.flex_grow > 0.0 {
                        let _ = write!(out, " grow={}", style.flex_grow);
                    }
                }
            }
            if let Some((w, h)) = self.min_sizes.get(&id) {
                let _ = write!(out, " min={w}x{h}");
            }
            out.push('\n');
            if let Some(children) = self.children_index.get(&id) {
                for child in children.iter().rev() {
                    stack.push((*child, depth + 1));
                }
            }
        }
        Ok(out)
    }

    fn parent_local_layout_rect(
        &self,
        widget_id: WidgetId,
        rect: crate::layout::LayoutRect,
    ) -> GuiResult<crate::layout::LayoutRect> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let Some(parent_id) = spec.parent else {
            return Ok(rect);
        };
        let parent_node = self
            .layout_nodes
            .get(&parent_id)
            .ok_or(GuiError::WidgetNotFound(parent_id.0))?;
        let parent_rect = self.layout_tree.layout(*parent_node)?;
        Ok(crate::layout::LayoutRect::new(
            rect.x - parent_rect.x,
            rect.y - parent_rect.y,
            rect.width,
            rect.height,
        ))
    }

    /// Sets the minimum dimensions for a top-level window.
    ///
    /// Returns [`GuiError::UnsupportedWidget`] if `widget_id` is not a window.
    pub fn set_window_min_size(
        &mut self,
        widget_id: WidgetId,
        width: u32,
        height: u32,
    ) -> GuiResult<()> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_min_size"));
        }
        self.window_min_sizes.insert(widget_id, (width, height));
        self.backend.set_window_min_size(widget_id, width, height)
    }

    /// Returns the minimum size set on a window via [`Self::set_window_min_size`],
    /// or derived from its layout root content minimum.
    pub fn window_min_size(&self, widget_id: WidgetId) -> GuiResult<Option<(u32, u32)>> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_min_size"));
        }
        if let Some(&min) = self.window_min_sizes.get(&widget_id) {
            return Ok(Some(min));
        }
        // Derive from children content minimums if it is a layout root
        if self.layout_roots.contains(&widget_id) {
            if let Some(children) = self.children_index.get(&widget_id) {
                let mut max_min_w: u32 = 0;
                let mut max_min_h: u32 = 0;
                for &child in children {
                    let (cw, ch) = self.min_sizes.get(&child).copied().unwrap_or((0, 0));
                    let pw = self.preferred_widths.get(&child).copied().unwrap_or(0);
                    let w = (cw as u32).max(pw);
                    let h = ch as u32;
                    max_min_w = max_min_w.max(w);
                    max_min_h = max_min_h.max(h);
                }
                if max_min_w > 0 || max_min_h > 0 {
                    return Ok(Some((max_min_w, max_min_h)));
                }
            }
        }
        Ok(None)
    }

    /// Returns only the explicit minimum size set on a window via [`Self::set_window_min_size`].
    pub fn explicit_window_min_size(&self, widget_id: WidgetId) -> GuiResult<Option<(u32, u32)>> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_min_size"));
        }
        Ok(self.window_min_sizes.get(&widget_id).copied())
    }

    /// Sets whether a top-level window can be resized by the user.
    ///
    /// Returns [`GuiError::UnsupportedWidget`] if `widget_id` is not a window.
    pub fn set_resizable(&mut self, widget_id: WidgetId, resizable: bool) -> GuiResult<()> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_resizable"));
        }
        self.window_resizable.insert(widget_id, resizable);
        self.backend.set_resizable(widget_id, resizable)
    }

    /// Returns whether a window is resizable. Defaults to `true`.
    pub fn is_resizable(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_resizable"));
        }
        Ok(self
            .window_resizable
            .get(&widget_id)
            .copied()
            .unwrap_or(true))
    }

    /// Alias for [`Self::is_resizable`].
    pub fn resizable(&self, widget_id: WidgetId) -> GuiResult<bool> {
        self.is_resizable(widget_id)
    }

    /// Returns backend-native handle information for a Vulkan canvas widget.
    pub fn native_handle(&self, widget_id: WidgetId) -> GuiResult<B::NativeHandle> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::NativeHandle)?;

        self.backend.native_handle(widget_id)
    }

    /// Returns backend-native handle information for a Vulkan canvas widget.
    pub fn vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<B::NativeHandle> {
        self.native_handle(widget_id)
    }

    /// Returns backend-native handle information for a Metal canvas widget.
    pub fn metal_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<MetalCanvasHandle> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::MetalHandle)?;

        self.backend.metal_canvas_handle(widget_id)
    }

    /// Validates choice items for `ComboBox`/`MultiSelect` (found while dogfooding):
    /// every item must be non-empty after trimming and must not contain `|`
    /// (the legacy creation-text separator) or NUL.
    fn validate_choice_items<S: AsRef<str>>(items: &[S]) -> GuiResult<Vec<String>> {
        items
            .iter()
            .map(|item| {
                let item = item.as_ref();
                if item.trim().is_empty() {
                    return Err(GuiError::Backend(
                        "choice items must not be empty".to_owned(),
                    ));
                }
                if item.contains('|') || item.contains('\0') {
                    return Err(GuiError::Backend(format!(
                        "choice item {item:?} must not contain '|' or NUL"
                    )));
                }
                Ok(item.trim().to_owned())
            })
            .collect()
    }

    /// Creates a `ComboBox` with typed options (found while dogfooding),
    /// replacing the legacy `create(WidgetKind::ComboBox, Some("A|B|C"))`
    /// form (still accepted, but deprecated in the docs). Works on every lane.
    /// The first option is selected.
    #[cfg(feature = "widgets-choice")]
    pub fn create_combo_box<S: AsRef<str>>(&mut self, items: &[S]) -> GuiResult<WidgetId> {
        let items = Self::validate_choice_items(items)?;
        self.create(WidgetKind::ComboBox, Some(&items.join("|")))
    }

    /// Replaces the options of a choice widget from a slice (dogfood report
    /// #7). `ComboBox` goes through `Backend::set_combo_box_items` (supported
    /// across Mock, GTK, Win32, Cocoa, Web, and TUI when `widgets-choice` is
    /// enabled), keeping the selected index in `Ui`'s model when it is still in
    /// range and otherwise selecting the first option, silently. `MultiSelect`,
    /// `DataList` and `ListView` forward to [`Self::set_data_list_items`].
    pub fn set_items<S: AsRef<str>>(&mut self, widget_id: WidgetId, items: &[S]) -> GuiResult<()> {
        #[cfg(feature = "widgets-choice")]
        let kind = self.widget_spec(widget_id)?.kind;
        #[cfg(not(feature = "widgets-choice"))]
        let _ = self.widget_spec(widget_id)?;

        #[cfg(feature = "widgets-choice")]
        if kind == WidgetKind::ComboBox {
            let items = Self::validate_choice_items(items)?;
            self.backend.set_combo_box_items(widget_id, &items)?;
            let previous = self
                .widgets
                .get(&widget_id)
                .and_then(|spec| spec.selected_index);
            let selected = match previous {
                Some(index) if index < items.len() => Some(index),
                _ if items.is_empty() => None,
                _ => Some(0),
            };
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.text = Some(items.join("|"));
                spec.selected_index = selected;
            }
            return Ok(());
        }

        #[cfg(feature = "widgets-choice")]
        let is_multi_select = kind == WidgetKind::MultiSelect;
        #[cfg(not(feature = "widgets-choice"))]
        let is_multi_select = false;

        let items: Vec<String> = if is_multi_select {
            Self::validate_choice_items(items)?
        } else {
            items.iter().map(|item| item.as_ref().to_owned()).collect()
        };
        self.set_data_list_items(widget_id, &items)
    }

    /// The options of a choice widget: a `ComboBox`/`MultiSelect`'s options
    /// (parsed from the creation text, or the last [`Self::set_items`]), or a
    /// `DataList`/`ListView`'s items.
    pub fn items(&self, widget_id: WidgetId) -> GuiResult<Vec<String>> {
        let spec = self.widget_spec(widget_id)?;
        Ok(match spec.kind {
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox | WidgetKind::MultiSelect if spec.data_list_items.is_empty() => {
                spec.text
                    .as_deref()
                    .unwrap_or("")
                    .split('|')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            }
            _ => spec.data_list_items.clone(),
        })
    }

    /// Sets items for a data list widget.
    #[cfg(any(feature = "widgets-data", feature = "widgets-choice"))]
    pub fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        // Store only after the lane accepts the write, so a refusal leaves the
        // shared model and the native record in agreement.
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataListItems)?;
        self.backend.set_data_list_items(widget_id, items)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.data_list_items = items.to_vec();
        }
        Ok(())
    }

    #[cfg(not(any(feature = "widgets-data", feature = "widgets-choice")))]
    pub fn set_data_list_items(
        &mut self,
        _widget_id: WidgetId,
        _items: &[String],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_list_items"))
    }

    /// Replaces the column headers of a columned list.
    ///
    /// Validates the widget kind through the shared applicability table
    /// (`ListView` only), records the columns on the spec, and forwards to
    /// the backend. Passing an empty slice returns the widget to the
    /// shipped single-column row contract, where rows come from
    /// [`Self::set_data_list_items`]. A lane without a columned mapping
    /// reports the typed `UnsupportedCapability("list_view_columns")`
    /// refusal (native mappings are follow-ups).
    #[cfg(feature = "widgets-data")]
    pub fn set_list_columns(
        &mut self,
        widget_id: WidgetId,
        columns: &[ColumnSpec],
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ListViewColumns)?;
        let previous = spec.list_columns.clone();
        spec.list_columns = columns.to_vec();
        if let Err(error) = self.backend.set_list_columns(widget_id, columns) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.list_columns = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_list_columns(
        &mut self,
        _widget_id: WidgetId,
        _columns: &[ColumnSpec],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_list_columns"))
    }

    /// Replaces the row cells of a columned list.
    ///
    /// Row `r`, cell `c` renders column `c`'s header with the text
    /// `rows[r][c]`; missing trailing cells render empty and cells beyond
    /// the column count are ignored. Shares the kind guard and the lane
    /// capability refusal with [`Self::set_list_columns`].
    #[cfg(feature = "widgets-data")]
    pub fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ListViewRows)?;
        let previous = spec.list_rows.clone();
        spec.list_rows = rows.to_vec();
        if let Err(error) = self.backend.set_list_rows(widget_id, rows) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.list_rows = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_list_rows(&mut self, _widget_id: WidgetId, _rows: &[Vec<String>]) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_list_rows"))
    }

    /// Applies a keyed row update to a row widget.
    ///
    /// Identity is the application-owned [`RowKey`]: the submitted vector
    /// defines display order, cells replace verbatim, and the returned
    /// [`RowDelta`] classifies what changed. Equal keys, order, and cells are
    /// a free no-op (no backend call at all). Duplicate keys are rejected
    /// with `GuiError::Backend("duplicate row key")` before anything is
    /// touched, and a lane that cannot drop a removed selection reports the
    /// typed `UnsupportedCapability("clear_selection")` refusal, also before
    /// the rows change.
    ///
    /// The selection follows the *key* the widget kept (recorded when
    /// [`Self::set_selected_index`]/[`Self::set_selected_indices`] ran on
    /// keyed rows): an index move writes the new index and emits one
    /// `SelectionChanged` carrying it; a removed key clears the selection
    /// and emits the clear through [`Self::clear_selection`]. The scroll
    /// anchor follows the same rule through the lane's `scroll_anchor`
    /// capability; a lane that cannot report it is skipped rather than
    /// guessed.
    ///
    /// Keyed bookkeeping tracks keyed applies; calling the plain population
    /// setters in between resets the baseline, so the next keyed apply
    /// reports everything it writes as inserted. `TreeView` keeps its flat
    /// indented-row contract for this cut.
    #[cfg(feature = "widgets-data")]
    pub fn set_rows_keyed(&mut self, widget_id: WidgetId, rows: &[RowSet]) -> GuiResult<RowDelta> {
        let plain_selected_index = self
            .require_property(widget_id, WidgetProperty::KeyedRows)?
            .selected_index;
        // Diff against a borrowed baseline: the no-op path is common (an app
        // re-applying its model each tick) and previously cloned the whole
        // table before discovering there was nothing to do.
        let delta = match self.keyed_rows.get(&widget_id) {
            Some(previous) => diff_rows(previous, rows)?,
            None => diff_rows(&[], rows)?,
        };
        if delta.is_noop() {
            return Ok(delta);
        }

        let tracked_selection = self
            .keyed_selection
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();

        // Read the pre-apply scroll anchor through the lane's capability
        // before touching rows; a refusal skips re-anchoring.
        let anchor_key = match self.visible_anchor(widget_id) {
            Ok(anchor) => anchor,
            Err(GuiError::UnsupportedCapability(_)) => None,
            Err(error) => return Err(error),
        };

        // Resolve the old anchor position and the index-only selection
        // fallback against the stored baseline without cloning it; only a
        // real change needs the new baseline copy.
        let (anchor_old_index, selection_keys) = {
            let previous = self.keyed_rows.get(&widget_id);
            let anchor_old_index = anchor_key.and_then(|key| {
                previous.and_then(|old_rows| old_rows.iter().position(|row| row.key == key))
            });
            // The selection follows the remembered keys; a selection made
            // before keyed rows existed falls back to the previous rows'
            // keys, so an index-only selection is preserved too.
            let selection_keys = if tracked_selection.is_empty() {
                plain_selected_index
                    .and_then(|index| previous.and_then(|rows| rows.get(index)))
                    .map(|row| vec![row.key])
                    .unwrap_or_default()
            } else {
                tracked_selection
            };
            (anchor_old_index, selection_keys)
        };
        let selection_indices: Vec<usize> = selection_keys
            .iter()
            .filter_map(|key| rows.iter().position(|row| row.key == *key))
            .collect();
        let multi_select = self
            .widget(widget_id)
            .is_some_and(|spec| !spec.selected_indices.is_empty());
        let selection_removed = !selection_keys.is_empty() && selection_indices.is_empty();

        // Try applying incremental delta ops first if available
        let mut applied_incrementally = false;
        if let Some(previous) = self.keyed_rows.get(&widget_id) {
            if let Some(ops) = crate::widgets::diff_row_ops(previous, rows, &delta) {
                match self.backend.apply_row_delta(widget_id, &ops) {
                    Ok(()) => {
                        if let Some(spec) = self.widgets.get_mut(&widget_id) {
                            match spec.kind {
                                WidgetKind::DataGrid => {
                                    let grid_rows = Arc::make_mut(&mut spec.data_grid_rows);
                                    crate::widgets::apply_row_ops_to_cells(grid_rows, &ops);
                                }
                                WidgetKind::DataList => {
                                    crate::widgets::apply_row_ops_to_items(
                                        &mut spec.data_list_items,
                                        &ops,
                                    );
                                }
                                WidgetKind::ListView => {
                                    if !spec.list_columns.is_empty() {
                                        crate::widgets::apply_row_ops_to_cells(
                                            &mut spec.list_rows,
                                            &ops,
                                        );
                                    } else {
                                        crate::widgets::apply_row_ops_to_items(
                                            &mut spec.data_list_items,
                                            &ops,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(baseline) = self.keyed_rows.get_mut(&widget_id) {
                            crate::widgets::apply_row_ops_to_rows(baseline, &ops);
                        }
                        applied_incrementally = true;
                    }
                    Err(GuiError::UnsupportedCapability(_)) => {}
                    Err(error) => return Err(error),
                }
            }
        }

        if !applied_incrementally {
            // Apply the rows to the backend first. On failure (backend refusal),
            // return Err with rows, selection, anchor, and keyed baseline all unchanged.
            match self.widget(widget_id).map(|spec| spec.kind) {
                Some(WidgetKind::DataList) => {
                    let items: Vec<String> = rows.iter().map(RowSet::text).collect();
                    self.set_data_list_items(widget_id, &items)?;
                }
                Some(WidgetKind::ListView) => {
                    // A columned ListView renders `list_rows`, not the
                    // single-column `data_list_items` contract; keyed rows must
                    // feed the model the lane actually shows.
                    let columned = self
                        .widget(widget_id)
                        .is_some_and(|spec| !spec.list_columns.is_empty());
                    if columned {
                        let cells: Vec<Vec<String>> =
                            rows.iter().map(|row| row.cells.clone()).collect();
                        self.set_list_rows(widget_id, &cells)?;
                    } else {
                        let items: Vec<String> = rows.iter().map(RowSet::text).collect();
                        self.set_data_list_items(widget_id, &items)?;
                    }
                }
                Some(WidgetKind::DataGrid) => {
                    // Build the shared cell matrix directly: the previous path
                    // cloned every cell into a temporary and `set_data_grid_rows`
                    // cloned it again.
                    let cells: Arc<Vec<Vec<String>>> =
                        Arc::new(rows.iter().map(|row| row.cells.clone()).collect());
                    self.set_data_grid_rows_shared(widget_id, cells)?;
                }
                _ => return Err(GuiError::UnsupportedWidget("set_rows_keyed")),
            }

            // Move the keyed rows baseline now that the backend write succeeded,
            // so that selection setters (which call record_keyed_selection) look up
            // indices against the new row set.
            self.keyed_rows.insert(widget_id, rows.to_vec());
        }

        if selection_removed {
            // A refused clear leaves rows and selection untouched.
            self.clear_selection(widget_id)?;
        } else if !selection_keys.is_empty() {
            if multi_select {
                let current: Vec<usize> = self
                    .widget(widget_id)
                    .map(|spec| spec.selected_indices.clone())
                    .unwrap_or_default();
                if current != selection_indices {
                    self.set_selected_indices(widget_id, &selection_indices)?;
                    self.pending_events
                        .push_back(UiEvent::MultiSelectionChanged {
                            widget_id,
                            indices: selection_indices.clone(),
                        });
                }
            } else if let Some(&index) = selection_indices.first() {
                let current = self.widget(widget_id).and_then(|spec| spec.selected_index);
                if current != Some(index) {
                    self.set_selected_index(widget_id, index)?;
                    self.pending_events.push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected: rows.get(index).map(RowSet::text),
                        index: Some(index),
                    });
                }
            }
        }

        // Re-anchor the topmost visible row: by key when it survived, else
        // clamped from its previous index. A lane that refuses the scroll is
        // reported instead of dropped.
        if let Some(key) = anchor_key {
            if !rows.is_empty() {
                let new_index = rows
                    .iter()
                    .position(|row| row.key == key)
                    .or(anchor_old_index)
                    .map(|index| index.min(rows.len() - 1));
                if let Some(index) = new_index {
                    // A refused restoration is reported, not dropped -
                    // the apply otherwise left rows written and the viewport
                    // silently off-anchor.
                    self.backend.scroll_to_row(widget_id, index)?;
                }
            }
        }

        let surviving: Vec<RowKey> = selection_keys
            .iter()
            .copied()
            .filter(|key| rows.iter().any(|row| row.key == *key))
            .collect();
        if surviving.is_empty() {
            self.keyed_selection.remove(&widget_id);
        } else {
            self.keyed_selection.insert(widget_id, surviving);
        }

        Ok(delta)
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_rows_keyed(
        &mut self,
        _widget_id: WidgetId,
        _rows: &[RowSet],
    ) -> GuiResult<RowDelta> {
        Err(GuiError::UnsupportedWidget("set_rows_keyed"))
    }

    /// Clears the selection of a row widget.
    ///
    /// Clears the shared index and multi-selection state, drops the keyed
    /// selection, asks the backend to clear its native selection (the
    /// `"clear_selection"` capability; lanes without a mapping report the
    /// typed refusal), and emits one
    /// `UiEvent::SelectionChanged { selected: None, index: None }` when a
    /// selection was actually cleared, so observers never miss a silent
    /// reset. The backend is consulted before the shared model changes, so a
    /// refused call leaves the previous selection untouched.
    pub fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let had_selection = {
            let spec = self.require_property(widget_id, WidgetProperty::ClearSelection)?;
            spec.selected_index.is_some() || !spec.selected_indices.is_empty()
        };
        self.backend.clear_selection(widget_id)?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.selected_index = None;
            spec.selected_indices.clear();
        }
        self.keyed_selection.remove(&widget_id);
        if had_selection {
            self.pending_events.push_back(UiEvent::SelectionChanged {
                widget_id,
                selected: None,
                index: None,
            });
        }
        Ok(())
    }

    /// Returns the application-owned key of a keyed row widget's topmost
    /// visible row.
    ///
    /// The backend reports the anchor row's index through the
    /// `"scroll_anchor"` capability; a lane that cannot observe its scroll
    /// position returns the typed [`GuiError::UnsupportedCapability`]
    /// refusal, and a widget without keyed rows answers `None`.
    pub fn visible_anchor(&self, widget_id: WidgetId) -> GuiResult<Option<RowKey>> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::VisibleAnchor)?;
        let index = self.backend.visible_anchor_index(widget_id)?;
        Ok(index.and_then(|index| {
            self.keyed_rows
                .get(&widget_id)
                .and_then(|rows| rows.get(index))
                .map(|row| row.key)
        }))
    }

    /// Reports whether the last row of a keyed row widget is currently
    /// visible (follow-tail detection).
    ///
    /// Forwarded to the backend's [`Backend::rows_end_visible`] capability
    /// (the same `"scroll_anchor"` family as
    /// [`Self::visible_anchor`]): a lane that cannot observe its scroll
    /// position reports the typed [`GuiError::UnsupportedCapability`]
    /// refusal, and a widget whose rows are all above the viewport answers
    /// `false`.
    pub fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::VisibleAnchor)?;
        self.backend.rows_end_visible(widget_id)
    }

    /// Scrolls a row widget so `index` is the topmost visible row.
    ///
    /// Forwarded to the backend's [`Backend::scroll_to_row`] capability
    /// (the same `"scroll_anchor"` family as [`Self::visible_anchor`]). A
    /// lane that cannot move the viewport reports the typed
    /// [`GuiError::UnsupportedCapability`] refusal.
    pub fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::VisibleAnchor)?;
        self.backend.scroll_to_row(widget_id, index)
    }

    /// Returns the keyed selection of a row widget, if any.
    ///
    /// Populated when [`Self::set_selected_index`]/[`Self::set_selected_indices`]
    /// run on a widget with keyed rows, and kept in step by
    /// [`Self::set_rows_keyed`] and [`Self::clear_selection`]. For a
    /// multi-selection this reports the lowest-index surviving member.
    pub fn selected_row_key(&self, widget_id: WidgetId) -> Option<RowKey> {
        self.keyed_selection
            .get(&widget_id)
            .and_then(|keys| keys.first().copied())
    }

    /// Maps selection indices to row keys for a widget with keyed rows,
    /// so a later [`Self::set_rows_keyed`] follows the selection by
    /// identity. Out-of-range indices record nothing.
    fn record_keyed_selection(&mut self, widget_id: WidgetId, indices: &[usize]) {
        let Some(rows) = self.keyed_rows.get(&widget_id) else {
            return;
        };
        let keys: Vec<RowKey> = indices
            .iter()
            .filter_map(|index| rows.get(*index))
            .map(|row| row.key)
            .collect();
        if keys.is_empty() {
            self.keyed_selection.remove(&widget_id);
        } else {
            self.keyed_selection.insert(widget_id, keys);
        }
    }

    /// Sets row-major cell values for a data grid widget.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: &[Vec<String>],
    ) -> GuiResult<()> {
        self.set_data_grid_rows_shared(widget_id, Arc::new(rows.to_vec()))
    }

    /// Declares a `DataGrid`'s columns separately from its data (dogfood
    /// report #6), so the header is no longer data row 0 by convention.
    ///
    /// The header row is rendered natively as row 0 (on every lane), data
    /// rows set with [`Self::set_data_grid_data_rows`] follow it, and
    /// [`Self::data_grid_data_row`] maps the raw row of a
    /// `SelectionChanged`/`GridCellClicked`/`Activated` event back to a
    /// 0-based data index. Column widths are applied best-effort: lanes that
    /// report `UnsupportedCapability` for `set_data_grid_col_width` keep
    /// their default widths. Passing an empty slice removes the header.
    ///
    /// Non-breaking: grids that never call this keep the raw
    /// [`Self::set_data_grid_rows`] behaviour.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_columns(
        &mut self,
        widget_id: WidgetId,
        columns: &[ColumnSpec],
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridRows)?;
        if columns.is_empty() {
            self.data_grid_columns.remove(&widget_id);
        } else {
            self.data_grid_columns.insert(widget_id, columns.to_vec());
        }
        let data = self
            .data_grid_data
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        self.set_data_grid_data_rows(widget_id, &data)?;
        for (index, column) in columns.iter().enumerate() {
            if let Some(width) = column.width {
                match self.set_data_grid_col_width(widget_id, index, width) {
                    Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(())
    }

    /// Auto-sizes a `DataGrid`'s columns from the active font/DPI measurements,
    /// honoring `ColumnSpec::min_width` and distributing leftover viewport width
    /// across columns with `ColumnSpec::flex_grow > 0.0` (issues #120 and #135).
    #[cfg(feature = "widgets-data")]
    pub fn auto_size_data_grid_columns(
        &mut self,
        widget_id: WidgetId,
        mode: ColumnSizingMode,
    ) -> GuiResult<()> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::DataGridColWidth)?;
        let Some(columns) = self.data_grid_columns.get(&widget_id).cloned() else {
            return Ok(());
        };
        if columns.is_empty() {
            return Ok(());
        };
        let cached_rows = self
            .data_grid_data
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        let (rows, using_virtual_model) = if !cached_rows.is_empty() {
            (cached_rows, false)
        } else if self.data_grid_data.contains_key(&widget_id) {
            // Explicit data rows exist but are empty (or the first row is
            // empty). Do not fall back to a previously installed model's
            // snapshot; `set_data_grid_data_rows` cleared the model baseline.
            (Vec::new(), false)
        } else if let Some(model_rows) = self.data_grid_model_rows.get(&widget_id) {
            if !model_rows.is_empty() {
                (model_rows.clone(), true)
            } else {
                (
                    self.widgets
                        .get(&widget_id)
                        .map(|spec| spec.data_grid_rows.as_ref().clone())
                        .unwrap_or_default(),
                    false,
                )
            }
        } else {
            (
                self.widgets
                    .get(&widget_id)
                    .map(|spec| spec.data_grid_rows.as_ref().clone())
                    .unwrap_or_default(),
                false,
            )
        };
        let sample_limit = match mode {
            ColumnSizingMode::Header => 0,
            ColumnSizingMode::HeaderAndSample { max_sample } => max_sample.min(rows.len()),
            ColumnSizingMode::AllContent => rows.len(),
        };
        let data_row_offset = usize::from(using_virtual_model);
        let cell_attrs = self
            .data_grid_cell_attrs
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();

        // Resolve the grid's effective base point size so theme typography and
        // per-widget FontSize overrides scale the measured column widths.
        let mut base_font_pt = self.theme.typography.body_size;
        if let Some(overrides) = self.theme_overrides.get(&widget_id) {
            for theme_override in overrides {
                if let ThemeOverride::FontSize(size) = theme_override {
                    if size.is_finite() && *size > 0.0 {
                        base_font_pt = *size;
                    }
                }
            }
        }
        if !base_font_pt.is_finite() || base_font_pt <= 0.0 {
            base_font_pt = 13.0;
        }

        let resolve_style = |style: TextMeasureStyle| TextMeasureStyle {
            font_size_pt: Some(
                style
                    .font_size_pt
                    .filter(|size| size.is_finite() && *size > 0.0)
                    .unwrap_or(base_font_pt),
            ),
            ..style
        };
        let measure_px = |text: &str, style: TextMeasureStyle| -> i32 {
            let style = resolve_style(style);
            let measured = self
                .backend
                .measure_text_style(widget_id, text, style)
                .map(|size| size.width)
                .unwrap_or_else(|| {
                    approximate_text_measure(text, style, base_font_pt).width
                });
            measured.ceil().max(0.0) as i32
        };

        // Header text is measured as bold (its painted weight), while data
        // cells use any virtual-model GridCellAttr overrides. Padding includes
        // horizontal cell insets and the sort-indicator allowance.
        let header_pad = 28i32;
        let cell_pad = 16i32;
        let mut widths: Vec<i32> = Vec::with_capacity(columns.len());
        for (col_idx, col) in columns.iter().enumerate() {
            let mut header_text = col.title.clone();
            if using_virtual_model {
                if let Some(model_header) = rows
                    .first()
                    .and_then(|row| row.get(col_idx))
                    .filter(|text| !text.is_empty())
                {
                    header_text = model_header.clone();
                }
            }
            let mut header_style = TextMeasureStyle::new().bold(true);
            if let Some(attr) = cell_attrs.get(&(0, col_idx)) {
                if attr.font_italic {
                    header_style = header_style.italic(true);
                }
                if let Some(size) = attr.font_size {
                    header_style = header_style.font_size_pt(Some(f32::from(size)));
                }
            }
            let mut w = measure_px(&header_text, header_style) + header_pad;
            for (sample_idx, row) in rows
                .iter()
                .skip(data_row_offset)
                .take(sample_limit)
                .enumerate()
            {
                if let Some(cell) = row.get(col_idx) {
                    let raw_row = data_row_offset + sample_idx;
                    let attr = cell_attrs.get(&(raw_row, col_idx));
                    let style = TextMeasureStyle {
                        bold: attr.is_some_and(|attr| attr.font_bold),
                        italic: attr.is_some_and(|attr| attr.font_italic),
                        font_size_pt: attr.and_then(|attr| attr.font_size).map(f32::from),
                    };
                    w = w.max(measure_px(cell, style) + cell_pad);
                }
            }
            if let Some(explicit) = col.width {
                w = w.max(explicit);
            }
            if let Some(min_w) = col.min_width {
                w = w.max(min_w);
            }
            widths.push(w.max(24));
        }

        // Distribute leftover viewport width across columns with `flex_grow > 0`.
        let viewport_w = self
            .layout_rect(widget_id)
            .ok()
            .map(|r| r.width.floor() as i32)
            .filter(|&w| w > 0)
            .or_else(|| self.widgets.get(&widget_id).and_then(|s| s.size.map(|(w, _)| w)))
            .unwrap_or(0);
        let total_flex: f32 = columns.iter().map(|c| c.flex_grow.max(0.0)).sum();
        if total_flex > 0.0 && viewport_w > 0 {
            let used: i32 = widths.iter().sum();
            let leftover = (viewport_w - used).max(0);
            if leftover > 0 {
                let mut remaining = leftover;
                let last_flex = columns.iter().rposition(|c| c.flex_grow > 0.0);
                for (i, col) in columns.iter().enumerate() {
                    if col.flex_grow <= 0.0 {
                        continue;
                    }
                    let share = if Some(i) == last_flex {
                        remaining
                    } else {
                        ((leftover as f32) * (col.flex_grow / total_flex)).floor() as i32
                    };
                    let add = share.min(remaining).max(0);
                    widths[i] += add;
                    remaining -= add;
                }
            }
        }

        for (index, width) in widths.into_iter().enumerate() {
            match self.set_data_grid_col_width(widget_id, index, width) {
                Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Sets a `DataGrid`'s data rows (0-based), rendering the header from
    /// [`Self::set_data_grid_columns`] above them when columns are declared.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_data_rows(
        &mut self,
        widget_id: WidgetId,
        rows: &[Vec<String>],
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridRows)?;
        let mut native = Vec::with_capacity(rows.len() + 1);
        if let Some(columns) = self.data_grid_columns.get(&widget_id) {
            native.push(columns.iter().map(|column| column.title.clone()).collect());
        }
        native.extend(rows.iter().cloned());
        self.set_data_grid_rows_shared(widget_id, Arc::new(native))?;
        self.data_grid_data.insert(widget_id, rows.to_vec());
        #[cfg(feature = "widgets-data")]
        {
            self.data_grid_model_rows.remove(&widget_id);
            self.data_grid_cell_attrs.remove(&widget_id);
        }
        Ok(())
    }

    /// The declared columns of a `DataGrid` (empty when none).
    #[cfg(feature = "widgets-data")]
    pub fn data_grid_columns(&self, widget_id: WidgetId) -> &[ColumnSpec] {
        self.data_grid_columns
            .get(&widget_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Maps a raw grid row (as reported by `SelectionChanged`,
    /// `GridCellClicked`, `GridSelectionChanged` or `Activated`) to a 0-based
    /// data row: `None` for the header row. Without declared columns the raw
    /// row is returned unchanged.
    #[cfg(feature = "widgets-data")]
    pub fn data_grid_data_row(&self, widget_id: WidgetId, raw_row: usize) -> Option<usize> {
        if self.data_grid_columns.contains_key(&widget_id) {
            raw_row.checked_sub(1)
        } else {
            Some(raw_row)
        }
    }

    /// Highlights one whole data row (0-based; header-aware) or clears the
    /// highlight with `None` - the one-call form of building a
    /// `(row, col)` list for [`Self::set_data_grid_selection`].
    #[cfg(feature = "widgets-data")]
    pub fn select_data_grid_row(
        &mut self,
        widget_id: WidgetId,
        data_row: Option<usize>,
    ) -> GuiResult<()> {
        let header = usize::from(self.data_grid_columns.contains_key(&widget_id));
        let columns = self
            .data_grid_columns
            .get(&widget_id)
            .map(Vec::len)
            .or_else(|| {
                self.widgets
                    .get(&widget_id)
                    .and_then(|spec| spec.data_grid_rows.first().map(Vec::len))
            })
            .unwrap_or(0);
        let selection: Vec<(usize, usize)> = match data_row {
            Some(row) => (0..columns).map(|col| (row + header, col)).collect(),
            None => Vec::new(),
        };
        self.set_data_grid_selection(widget_id, &selection)
    }

    /// Installs an already-shared row matrix on the spec and the backend,
    /// skipping the second copy a `&[Vec<String>]` round-trip costs.
    #[cfg(feature = "widgets-data")]
    fn set_data_grid_rows_shared(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        // Same ordering as `set_data_list_items`: the spec mirrors a write the
        // lane actually accepted.
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridRows)?;
        self.backend
            .set_data_grid_rows(widget_id, Arc::clone(&rows))?;
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.data_grid_rows = rows;
        }
        self.data_grid_model_rows.remove(&widget_id);
        self.data_grid_cell_attrs.remove(&widget_id);
        Ok(())
    }

    /// Sets a virtual data model for a data grid widget.
    ///
    /// Captures a bounded snapshot of leading already-resident model rows and
    /// per-cell style attributes (at most [`MODEL_COLUMN_SIZING_SAMPLE_ROWS`])
    /// before moving the model into the backend, so
    /// `auto_size_data_grid_columns` can size eager virtual grids without
    /// blocking or triggering fetches on lazy models.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridModel)?;
        let sample_rows = model.row_count().min(MODEL_COLUMN_SIZING_SAMPLE_ROWS);
        let sample_cols = model.col_count();
        let mut snapshot_rows = Vec::new();
        let mut attrs = HashMap::new();
        for row in 0..sample_rows {
            // Lazy models answer residency without fetching. Do not turn
            // model installation into a row fetch or placeholder snapshot.
            if !model.is_row_resident(row) {
                break;
            }
            let mut cells = Vec::with_capacity(sample_cols);
            for col in 0..sample_cols {
                cells.push(model.value_at(row, col));
                if let Some(attr) = model.get_attr(row, col) {
                    if attr.font_bold || attr.font_italic || attr.font_size.is_some() {
                        attrs.insert((row, col), attr);
                    }
                }
            }
            snapshot_rows.push(cells);
        }
        self.backend.set_data_grid_model(widget_id, model)?;
        self.data_grid_data.remove(&widget_id);
        self.data_grid_model_rows.insert(widget_id, snapshot_rows);
        self.data_grid_cell_attrs.insert(widget_id, attrs);
        Ok(())
    }

    /// Sets the height of a specific row in a data grid widget.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridRowHeight)?;
        self.backend
            .set_data_grid_row_height(widget_id, row, height)
    }

    /// Sets the width of a specific column in a data grid widget.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridColWidth)?;
        self.backend.set_data_grid_col_width(widget_id, col, width)
    }

    /// Sets the number of frozen rows and columns in a data grid widget.
    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DataGridFrozenPanes)?;
        self.backend
            .set_data_grid_frozen_panes(widget_id, rows, cols)
    }

    #[cfg(feature = "widgets-data")]
    pub fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::DataGridSelection)?;
        self.backend.set_data_grid_selection(widget_id, selection)
    }

    /// Sets hierarchical items for a tree view widget.
    #[cfg(feature = "widgets-data")]
    pub fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::TreeItems)?;
        let previous = spec.tree_items.clone();
        spec.tree_items = items.to_vec();
        if let Err(error) = self.backend.set_tree_items(widget_id, items) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.tree_items = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_rows(
        &mut self,
        _widget_id: WidgetId,
        _rows: &[Vec<String>],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_rows"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_columns(
        &mut self,
        _widget_id: WidgetId,
        _columns: &[ColumnSpec],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_columns"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_data_rows(
        &mut self,
        _widget_id: WidgetId,
        _rows: &[Vec<String>],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_data_rows"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn data_grid_columns(&self, _widget_id: WidgetId) -> &[ColumnSpec] {
        &[]
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn data_grid_data_row(&self, _widget_id: WidgetId, _raw_row: usize) -> Option<usize> {
        None
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn select_data_grid_row(
        &mut self,
        _widget_id: WidgetId,
        _data_row: Option<usize>,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("select_data_grid_row"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_model(
        &mut self,
        _widget_id: WidgetId,
        _model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_model"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_row_height(
        &mut self,
        _widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_row_height"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_col_width(
        &mut self,
        _widget_id: WidgetId,
        _col: usize,
        _width: i32,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_col_width"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_frozen_panes(
        &mut self,
        _widget_id: WidgetId,
        _rows: usize,
        _cols: usize,
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_frozen_panes"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_data_grid_selection(
        &mut self,
        _widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_data_grid_selection"))
    }

    #[cfg(not(feature = "widgets-data"))]
    pub fn set_tree_items(&mut self, _widget_id: WidgetId, _items: &[TreeItem]) -> GuiResult<()> {
        Err(GuiError::UnsupportedWidget("set_tree_items"))
    }

    /// Sets the current scene for a canvas widget.
    pub fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &crate::CanvasScene,
    ) -> GuiResult<()> {
        if !scene.logical_width.is_finite()
            || !scene.logical_height.is_finite()
            || scene.logical_width <= 0.0
            || scene.logical_height <= 0.0
        {
            return Err(GuiError::Backend(
                "Canvas scene logical size must be finite and positive".to_owned(),
            ));
        }

        #[cfg(feature = "widgets-canvas")]
        let gpu_canvas_fallback =
            self.gpu_degraded.get(&widget_id) == Some(&GpuDegradationPolicy::Canvas2DFallback);
        let spec = self
            .widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(feature = "widgets-canvas")]
        let skip_property_check = matches!(
            spec.kind,
            WidgetKind::VulkanCanvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas
        ) && gpu_canvas_fallback;
        #[cfg(not(feature = "widgets-canvas"))]
        let skip_property_check = false;
        if !skip_property_check {
            spec.ensure_property(WidgetProperty::CanvasScene)?;
        }
        let previous = spec.canvas_scene.clone();
        spec.canvas_scene = Some(scene.clone());
        if let Err(error) = self.backend.set_canvas_scene(widget_id, scene) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.canvas_scene = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the raster surface painted beneath a canvas widget's scene.
    ///
    /// The surface is clipped to the widget and composited over the canvas
    /// background, so transparent pixels display as the background while the
    /// stored buffer keeps its alpha. Replacing the surface repaints it
    /// immediately; full typed image resources remain the scope.
    pub fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &crate::CanvasSurface,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::CanvasSurface)?;
        let previous = spec.canvas_surface.clone();
        spec.canvas_surface = Some(surface.clone());
        if let Err(error) = self.backend.set_canvas_surface(widget_id, surface) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.canvas_surface = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Copies a widget's content into the shared clipboard.
    ///
    /// Supported kinds: `DataList`/`ListView` (rows joined with newlines),
    /// `DataGrid` (rows serialized), and text widgets (`TextInput`,
    /// `TextArea`, `Label`). The text is mirrored in the `Ui` and forwarded
    /// to the backend's platform clipboard where supported (GTK today;
    /// Win32 tracked).
    pub fn copy_to_clipboard(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::CopyToClipboard)?;

        let content = match spec.kind {
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList | WidgetKind::ListView => spec.data_list_items.join("\n"),
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => serialize_data_grid_rows(&spec.data_grid_rows),
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput | WidgetKind::TextArea => spec.text.clone().unwrap_or_default(),
            WidgetKind::Label => spec.text.clone().unwrap_or_default(),
            _ => return Err(GuiError::UnsupportedWidget("copy_to_clipboard")),
        };

        self.clipboard = Some(content.clone());
        self.backend.set_clipboard_text(&content)
    }

    /// Pastes the shared clipboard into a widget.
    ///
    /// Supported kinds: `DataList`/`ListView`, `DataGrid`, and text widgets
    /// (`TextInput`, `TextArea`, `Label` — a label's text is replaced).
    /// Prefers the backend's platform clipboard (GTK reads the OS
    /// clipboard); falls back to the in-memory `Ui` mirror.
    pub fn paste_from_clipboard(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let platform_text = self.backend.clipboard_text()?;
        let clipboard = platform_text
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| self.clipboard.clone().unwrap_or_default());

        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::PasteFromClipboard)?;
        let kind = spec.kind;

        match kind {
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList | WidgetKind::ListView => {
                let items = parse_data_list_items(&clipboard);
                self.set_data_list_items(widget_id, &items)
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => {
                let rows = parse_data_grid_rows(&clipboard);
                self.set_data_grid_rows(widget_id, &rows)
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput | WidgetKind::TextArea => self.set_text(widget_id, &clipboard),
            WidgetKind::Label => self.set_text(widget_id, &clipboard),
            _ => Err(GuiError::UnsupportedWidget("paste_from_clipboard")),
        }
    }

    /// Pastes an image from the platform clipboard, returning raw RGBA pixels and encoded PNG bytes.
    pub fn paste_image_from_clipboard(&mut self) -> GuiResult<Option<ClipboardImage>> {
        self.backend.paste_image_from_clipboard()
    }

    /// Sets preferred position for a widget.
    pub fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let previous = spec.position;
        spec.position = Some((x, y));
        if let Err(error) = self.backend.set_position(widget_id, x, y) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.position = previous;
            }
            return Err(error);
        }
        // The engine still owns flow geometry; the next pass must restore it
        // even when the root layout cache is warm.
        self.layout_geometry_overridden = true;
        Ok(())
    }

    /// Sets background color for a widget.
    pub fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let previous = spec.background_color;
        spec.background_color = Some(color);
        if let Err(error) = self.backend.set_background_color(widget_id, color) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.background_color = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets alert severity for an alert dialog widget.
    pub fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::AlertLevel)?;
        let previous = spec.alert_level;
        spec.alert_level = Some(level);
        if let Err(error) = self.backend.set_alert_level(widget_id, level) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.alert_level = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets image source for an image widget.
    pub fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(source)?;
        let spec = self.require_property(widget_id, WidgetProperty::ImageSource)?;
        let previous = spec.image_source.clone();
        spec.image_source = Some(source.to_owned());
        if let Err(error) = self.backend.set_image_source(widget_id, source) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.image_source = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Reports bounded in-memory RGBA image-resource support on this backend.
    pub fn image_resource_capabilities(&self) -> ImageResourceCapabilities {
        self.backend.image_resource_capabilities()
    }

    /// Loads validated RGBA8 pixels as a resource owned by this `Ui`.
    ///
    /// Image dimensions must be positive, the buffer must contain exactly
    /// four bytes per pixel, each image is limited to 64 MiB, and all live
    /// images together are limited to 256 MiB. Encoded formats and filesystem
    /// paths are not accepted.
    pub fn load_image_resource(&mut self, data: &ImageData) -> GuiResult<ImageResourceId> {
        data.validate()?;
        if !self.backend.image_resource_capabilities().rgba {
            return Err(GuiError::UnsupportedCapability(
                "image_resource_rgba".to_owned(),
            ));
        }

        let bytes = data.byte_len();
        let total_bytes = checked_total_bytes(self.image_resource_bytes, bytes)?;
        let resource = ImageResourceId(self.next_image_resource_id);
        let next_id =
            self.next_image_resource_id
                .checked_add(1)
                .ok_or(GuiError::ResourceExhausted {
                    operation: "image resource id allocation",
                    code: None,
                })?;

        self.backend.load_image_resource(resource, data)?;
        self.image_resources.insert(resource, bytes);
        self.image_resource_bytes = total_bytes;
        self.next_image_resource_id = next_id;
        Ok(resource)
    }

    /// Returns whether `resource` is still live in this UI's registry.
    pub fn image_resource_is_live(&self, resource: ImageResourceId) -> bool {
        self.image_resources.contains_key(&resource)
    }

    /// Releases a live image resource from its backend and this UI.
    ///
    /// Unknown and already-released identifiers return a deterministic
    /// backend error. A refused backend release leaves the UI registry intact.
    pub fn release_image_resource(&mut self, resource: ImageResourceId) -> GuiResult<()> {
        let bytes = self
            .image_resources
            .get(&resource)
            .copied()
            .ok_or_else(|| {
                GuiError::Backend(format!("Image resource not found: {}", resource.0))
            })?;
        if !self.backend.image_resource_capabilities().rgba {
            return Err(GuiError::UnsupportedCapability(
                "image_resource_rgba".to_owned(),
            ));
        }

        self.backend.release_image_resource(resource)?;
        self.image_resources.remove(&resource);
        self.image_resource_bytes -= bytes;
        Ok(())
    }

    /// Sets how an image scales into its bounds.
    ///
    /// Validates the widget kind, records the mode on the shared spec, then
    /// forwards to the backend so unsupported lanes report a typed error.
    pub fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ImageFit)?;
        let previous = spec.image_fit;
        spec.image_fit = fit;
        if let Err(error) = self.backend.set_image_fit(widget_id, fit) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.image_fit = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets what a `FileChooserDialog` lets the user pick.
    ///
    /// Validates the widget kind, records the mode on the shared spec, then
    /// forwards to the backend so an unsupported picker reports a typed
    /// error instead of showing the wrong dialog.
    pub fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::FileChooserMode)?;
        let previous = spec.file_chooser_mode;
        spec.file_chooser_mode = mode;
        if let Err(error) = self.backend.set_file_chooser_mode(widget_id, mode) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.file_chooser_mode = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the stock-art icon rendered beside a button's label.
    ///
    /// Validates the widget kind (`Button` and `FileChooserDialog`), records
    /// the role on the shared spec, then forwards to the backend, which
    /// resolves it through the portable art provider for the active theme;
    /// `None` clears the icon. Lanes that cannot render button art report
    /// the typed unsupported error instead of silently dropping the call.
    pub fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ButtonIcon)?;
        let previous = spec.icon;
        spec.icon = icon;
        if let Err(error) = self.backend.set_icon(widget_id, icon) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.icon = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the preferences of a colour-dialog widget.
    ///
    /// Validates the widget kind, applies the shared data rules (the
    /// [`crate::MAX_CUSTOM_COLORS`] palette cap), records the data on the
    /// shared spec, and forwards to the backend. Native lanes without a
    /// mapping for the chooser report the typed unsupported error from the
    /// backend default, so a caller never believes the preferences applied.
    pub fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: ColorDialogData,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ColorDialogData)?;
        data.validate()
            .map_err(|error| GuiError::Backend(error.to_string()))?;

        let previous = spec.color_dialog_data.clone();
        spec.color_dialog_data = Some(data.clone());
        if let Err(error) = self.backend.set_color_dialog_data(widget_id, &data) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.color_dialog_data = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the preferences of a font-dialog widget.
    ///
    /// Validates the widget kind and the shared data rules (finite,
    /// non-inverted size range), records the data on the shared spec, and
    /// forwards to the backend. Native lanes without a mapping for the
    /// chooser report the typed unsupported error from the backend default.
    pub fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: FontDialogData,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::FontDialogData)?;
        data.validate()
            .map_err(|error| GuiError::Backend(error.to_string()))?;

        let previous = spec.font_dialog_data.clone();
        spec.font_dialog_data = Some(data.clone());
        if let Err(error) = self.backend.set_font_dialog_data(widget_id, &data) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.font_dialog_data = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Replaces the rows of a toolbar widget.
    ///
    /// Validates the widget kind and the shared model rules (unique tool ids,
    /// radio groups anchored on a checkable owner) before anything is
    /// recorded, so a rejected list leaves the previous rows untouched. The
    /// accepted list is stored on the shared spec and forwarded to the
    /// backend; lanes without a native toolbar report the typed unsupported
    /// error (composes them).
    pub fn set_toolbar_items(
        &mut self,
        widget_id: WidgetId,
        items: Vec<ToolbarItem>,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ToolbarItems)?;
        toolbar::validate_toolbar_items(&items)
            .map_err(|error| GuiError::Backend(error.to_string()))?;

        let previous = spec.toolbar_items.clone();
        spec.toolbar_items = items.clone();
        if let Err(error) = self.backend.set_toolbar_items(widget_id, &items) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.toolbar_items = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the stacking orientation of a toolbar widget.
    pub fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ToolbarOrientation)?;
        let previous = spec.toolbar_orientation;
        spec.toolbar_orientation = orientation;
        if let Err(error) = self.backend.set_toolbar_orientation(widget_id, orientation) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.toolbar_orientation = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Applies a programmatic checked-state change to a toolbar tool.
    ///
    /// Radio exclusivity is enforced by the shared rules: checking a member
    /// unchecks the other members of its group. This is the programmatic
    /// path, so it never emits `ToolToggled`/`ToolActivated` events — the
    /// tools whose state actually changed are returned in toolbar order
    /// (empty for a no-op), which is what an application mirrors into its own
    /// model. Non-checkable tools report the typed model error.
    pub fn set_tool_state(
        &mut self,
        widget_id: WidgetId,
        tool_id: ToolId,
        checked: bool,
    ) -> GuiResult<Vec<(ToolId, bool)>> {
        let spec = self.require_property(widget_id, WidgetProperty::ToolbarItems)?;
        let mut updated_items = spec.toolbar_items.clone();
        let changes = toolbar::set_tool_state(&mut updated_items, tool_id, checked)
            .map_err(|error| GuiError::Backend(error.to_string()))?;
        if !changes.is_empty() {
            self.backend.set_toolbar_items(widget_id, &updated_items)?;
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.toolbar_items = updated_items;
            }
        }
        Ok(changes)
    }

    /// Patches one toolbar tool in place: label, tooltip, icon,
    /// display mode, enabled/visible state, and the dropdown flag.
    ///
    /// `checked` is deliberately not part of [`ToolUpdate`]; use
    /// [`Ui::set_tool_state`] so radio exclusivity and the silent-programmatic
    /// rule apply. The patched list is forwarded to the backend like
    /// [`Ui::set_toolbar_items`].
    pub fn update_tool(
        &mut self,
        widget_id: WidgetId,
        tool_id: ToolId,
        update: ToolUpdate,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ToolbarItems)?;
        toolbar::apply_tool_update(&mut spec.toolbar_items, tool_id, &update)
            .map_err(|error| GuiError::Backend(error.to_string()))?;
        let items = spec.toolbar_items.clone();
        self.backend.set_toolbar_items(widget_id, &items)
    }

    /// Sets the selected dates of a calendar widget.
    pub fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        {
            self.require_property(widget_id, WidgetProperty::CalendarDates)?;
            for date in dates {
                if !date.is_valid() {
                    return Err(GuiError::Backend(format!(
                        "Invalid calendar date: {}-{}-{}",
                        date.year, date.month, date.day
                    )));
                }
            }
        }
        self.backend.set_calendar_selected_dates(widget_id, dates)?;
        self.require_property(widget_id, WidgetProperty::CalendarDates)?
            .calendar_selected_dates = dates.to_vec();
        Ok(())
    }

    /// Sets selectable date bounds for a calendar widget.
    pub fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        {
            self.require_property(widget_id, WidgetProperty::CalendarBounds)?;
            if let Some(min) = min_date {
                if !min.is_valid() {
                    return Err(GuiError::Backend(format!(
                        "Invalid minimum calendar date: {}-{}-{}",
                        min.year, min.month, min.day
                    )));
                }
            }
            if let Some(max) = max_date {
                if !max.is_valid() {
                    return Err(GuiError::Backend(format!(
                        "Invalid maximum calendar date: {}-{}-{}",
                        max.year, max.month, max.day
                    )));
                }
            }
            if let (Some(min), Some(max)) = (min_date, max_date) {
                if min > max {
                    return Err(GuiError::Backend(
                        "Minimum calendar date must not exceed maximum date".to_owned(),
                    ));
                }
            }
        }
        self.backend
            .set_calendar_bounds(widget_id, min_date, max_date)?;
        let spec = self.require_property(widget_id, WidgetProperty::CalendarBounds)?;
        spec.calendar_min_date = min_date;
        spec.calendar_max_date = max_date;
        Ok(())
    }

    /// Sets the first day of the week convention for a calendar widget.
    pub fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::CalendarFirstDayOfWeek)?;
        self.backend
            .set_calendar_first_day_of_week(widget_id, first_day)?;
        self.require_property(widget_id, WidgetProperty::CalendarFirstDayOfWeek)?
            .calendar_first_day_of_week = first_day;
        Ok(())
    }

    /// Sets the selection mode for a calendar widget.
    pub fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        self.require_property(widget_id, WidgetProperty::CalendarSelectionMode)?;
        self.backend.set_calendar_selection_mode(widget_id, mode)?;
        let spec = self.require_property(widget_id, WidgetProperty::CalendarSelectionMode)?;
        spec.calendar_selection_mode = mode;
        spec.calendar_selected_dates.clear();
        Ok(())
    }

    /// Sets date value (`YYYY-MM-DD`) for a date picker widget.
    pub fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::DateValue)?;
        let previous = spec.date_value.clone();
        spec.date_value = Some(iso_date.to_owned());
        if let Err(error) = self.backend.set_date_value(widget_id, iso_date) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.date_value = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Creates a secondary/dialog window configured from `options` (issue #119).
    ///
    /// Handles logical client sizing, optional minimum window size, close-guard
    /// (hide-on-close reusable dialog pattern), resizable flag, and capability-gated
    /// `transient_for` ownership. Starts hidden; call [`Self::present_dialog`]
    /// to show, center (when requested), and focus it.
    pub fn create_dialog(
        &mut self,
        owner: WidgetId,
        options: DialogOptions,
    ) -> GuiResult<WidgetId> {
        if !self.widgets.contains_key(&owner) {
            return Err(GuiError::WidgetNotFound(owner.0));
        }
        let dialog = self.create(WidgetKind::Window, Some(&options.title))?;
        self.set_size(dialog, options.size.0, options.size.1)?;
        if let Some((min_w, min_h)) = options.min_size {
            match self.set_window_min_size(dialog, min_w, min_h) {
                Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
                Err(error) => return Err(error),
            }
        }
        match self.set_resizable(dialog, options.resizable) {
            Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
            Err(error) => return Err(error),
        }
        if options.close_guard {
            self.set_close_guard(dialog, true)?;
        }
        if self.window_capabilities().transient_ownership {
            let win_opts = WindowOptions {
                transient_for: Some(owner),
                ..WindowOptions::default()
            };
            match self.set_window_options(dialog, win_opts) {
                Ok(()) | Err(GuiError::UnsupportedCapability(_)) => {}
                Err(error) => return Err(error),
            }
        }
        self.set_layout_root(dialog)?;
        self.hide(dialog)?;
        self.dialog_options.insert(dialog, options);
        Ok(dialog)
    }

    /// Centers `window` over `owner`, clamped to the active monitor work area
    /// when supported by the backend (issue #119).
    pub fn center_window_on(&mut self, window: WidgetId, owner: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&window) {
            return Err(GuiError::WidgetNotFound(window.0));
        }
        if !self.widgets.contains_key(&owner) {
            return Err(GuiError::WidgetNotFound(owner.0));
        }
        match self.backend.center_window_on(window, owner) {
            Ok(()) => Ok(()),
            Err(GuiError::UnsupportedCapability(_)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Shows, optionally centers on its owner, and focuses a dialog created via
    /// [`Self::create_dialog`] (or any window) (issue #119).
    pub fn present_dialog(&mut self, dialog: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&dialog) {
            return Err(GuiError::WidgetNotFound(dialog.0));
        }
        let center_owner = self
            .dialog_options
            .get(&dialog)
            .filter(|opts| opts.center_on_owner)
            .and_then(|_| {
                self.window_options
                    .get(&dialog)
                    .and_then(|opts| opts.transient_for)
            });
        self.show(dialog)?;
        if let Some(owner) = center_owner {
            let _ = self.center_window_on(dialog, owner);
        }
        let _ = self.focus(dialog);
        Ok(())
    }

    /// Validates and opens an external `http://` or `https://` URL in the
    /// system default browser without blocking the UI thread (issue #121).
    pub fn open_external_url(&self, url: &str) -> GuiResult<()> {
        validate_external_url(url)?;
        self.backend.open_external_url(url)
    }

    /// Sets opt-in automatic browser launching on `WidgetKind::LinkLabel`
    /// activation (issue #121). Defaults to `false` for backwards compatibility.
    pub fn set_link_auto_open(&mut self, widget_id: WidgetId, auto_open: bool) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::LinkAutoOpen)?;
        spec.link_auto_open = auto_open;
        Ok(())
    }

    /// Sets URL for a link label widget.
    pub fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::LinkUrl)?;
        let previous = spec.link_url.clone();
        spec.link_url = Some(url.to_owned());
        if let Err(error) = self.backend.set_link_url(widget_id, url) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.link_url = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets stacking direction for a container widget.
    pub fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ContainerDirection)?;
        let previous = spec.container_direction;
        spec.container_direction = Some(direction);
        if let Err(error) = self.backend.set_container_direction(widget_id, direction) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.container_direction = previous;
            }
            return Err(error);
        }
        self.enable_auto_layout();
        // Keep the layout tree in sync so `compute_layout` agrees with the
        // native auto-layout direction (imperative and declarative authoring
        // must produce the same result).
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                style.flex_direction = match direction {
                    ContainerDirection::Horizontal => crate::layout::FlexDirection::Row,
                    ContainerDirection::Vertical => crate::layout::FlexDirection::Column,
                };
                let _ = self.layout_tree.set_style(node, style);
            }
        }
        // The children's natural-width rule follows the parent's direction,
        // so a direction change reschedules the subtree.
        self.invalidate_layout(widget_id);
        Ok(())
    }

    /// Sets wrap behavior for a container widget (`Container`, `GroupBox`, `SplitPane`).
    pub fn set_container_wrap(
        &mut self,
        widget_id: WidgetId,
        wrap: ContainerWrap,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ContainerWrap)?;
        let previous = spec.container_wrap;
        spec.container_wrap = Some(wrap);
        if let Err(error) = self.backend.set_container_wrap(widget_id, wrap) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.container_wrap = previous;
            }
            return Err(error);
        }
        self.enable_auto_layout();
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                style.flex_wrap = match wrap {
                    ContainerWrap::NoWrap => crate::layout::FlexWrap::NoWrap,
                    ContainerWrap::Wrap => crate::layout::FlexWrap::Wrap,
                    ContainerWrap::WrapReverse => crate::layout::FlexWrap::WrapReverse,
                };
                let _ = self.layout_tree.set_style(node, style);
            }
        }
        self.invalidate_layout(widget_id);
        Ok(())
    }

    /// Creates a flow container with horizontal direction, wrapping enabled,
    /// and the specified uniform gap between children (`Container`).
    pub fn create_flow_container(
        &mut self,
        parent: Option<WidgetId>,
        gap: i32,
    ) -> GuiResult<WidgetId> {
        let id = self.create(WidgetKind::Container, None)?;
        self.set_container_direction(id, ContainerDirection::Horizontal)?;
        self.set_container_wrap(id, ContainerWrap::Wrap)?;
        self.set_container_gap(id, gap)?;
        if let Some(p) = parent {
            self.attach(p, id)?;
        }
        Ok(id)
    }

    /// Sets the uniform spacing between a flow container's children, in
    /// logical pixels (`Container`, `GroupBox`). Negative values clamp to 0.
    ///
    /// The shared model keeps the layout tree in sync (both axes) so
    /// `compute_layout` and the native auto-layout agree, mirroring
    /// [`Ui::set_container_direction`]. Lanes that position children through
    /// the computed layout honour this directly; lanes with native boxes map
    /// it to their own spacing (GTK box `spacing`).
    pub fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ContainerGap)?;
        let previous = spec.container_gap;
        let gap = gap.max(0);
        spec.container_gap = Some(gap);
        self.enable_auto_layout();
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                let length = crate::layout::LengthPercentage::length(gap as f32);
                style.gap = crate::layout::Size {
                    width: length,
                    height: length,
                };
                let _ = self.layout_tree.set_style(node, style);
            }
        }
        if let Err(error) = self.backend.set_container_gap(widget_id, gap) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.container_gap = previous;
            }
            if let Some(&node) = self.layout_nodes.get(&widget_id) {
                if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                    let prev_gap = previous.unwrap_or(0);
                    let length = crate::layout::LengthPercentage::length(prev_gap as f32);
                    style.gap = crate::layout::Size {
                        width: length,
                        height: length,
                    };
                    let _ = self.layout_tree.set_style(node, style);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the uniform inset between a flow container's edges and its flow
    /// children, in logical pixels (`Container`, `GroupBox`). Negative values
    /// clamp to 0.
    pub fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ContainerPadding)?;
        let previous = spec.container_padding;
        let padding = padding.max(0);
        spec.container_padding = Some(padding);
        self.enable_auto_layout();
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                let length = crate::layout::LengthPercentage::length(padding as f32);
                style.padding = crate::layout::Rect {
                    left: length,
                    right: length,
                    top: length,
                    bottom: length,
                };
                let _ = self.layout_tree.set_style(node, style);
            }
        }
        if let Err(error) = self.backend.set_container_padding(widget_id, padding) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.container_padding = previous;
            }
            if let Some(&node) = self.layout_nodes.get(&widget_id) {
                if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                    let prev_pad = previous.unwrap_or(0);
                    let length = crate::layout::LengthPercentage::length(prev_pad as f32);
                    style.padding = crate::layout::Rect {
                        left: length,
                        right: length,
                        top: length,
                        bottom: length,
                    };
                    let _ = self.layout_tree.set_style(node, style);
                }
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets scroll configuration for a container widget.
    pub fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let spec = self.require_property(widget_id, WidgetProperty::ContainerScroll)?;
        let previous_vert = spec.container_scroll_vertical;
        let previous_horiz = spec.container_scroll_horizontal;
        spec.container_scroll_vertical = vertical;
        spec.container_scroll_horizontal = horizontal;
        if let Err(error) = self
            .backend
            .set_container_scroll(widget_id, vertical, horizontal)
        {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.container_scroll_vertical = previous_vert;
                spec.container_scroll_horizontal = previous_horiz;
            }
            return Err(error);
        }
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            let _ = self.layout_tree.set_scroll(node, vertical, horizontal);
            // A vertical scroll container with `flex_grow > 0` defaults to
            // `flex_basis = 0` so it scrolls internally instead of pushing
            // sibling footers off-screen (issue #118).
            if vertical {
                if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                    if style.flex_grow > 0.0
                        && matches!(style.flex_basis, crate::layout::Dimension::Auto)
                    {
                        style.flex_basis = crate::layout::Dimension::length(0.0);
                        let _ = self.layout_tree.set_style(node, style);
                    }
                }
            }
        }
        if (previous_vert, previous_horiz) != (vertical, horizontal) {
            self.invalidate_layout(widget_id);
        }
        Ok(())
    }

    /// Creates a scrollable container with ergonomic form defaults (issue #118).
    ///
    /// Vertical scrolling containers automatically use `flex_basis = 0` when
    /// grown inside a bounded parent and default attached children to
    /// `flex_shrink = 0` so form rows keep their natural height.
    pub fn create_scroll_container(
        &mut self,
        direction: ContainerDirection,
        policy: ScrollPolicy,
    ) -> GuiResult<WidgetId> {
        let id = self.create(WidgetKind::Container, None)?;
        self.set_container_direction(id, direction)?;
        let (vertical, horizontal) = match policy {
            ScrollPolicy::None => (false, false),
            ScrollPolicy::VerticalOnly => (true, false),
            ScrollPolicy::HorizontalOnly => (false, true),
            ScrollPolicy::Both => (true, true),
        };
        self.set_container_scroll(id, vertical, horizontal)?;
        Ok(id)
    }

    /// Sets the first-pane share (`0..=100`) on a [`WidgetKind::SplitPane`] at runtime.
    #[cfg(feature = "widgets-containers")]
    pub fn set_split_ratio(&mut self, widget_id: WidgetId, ratio: u8) -> GuiResult<()> {
        let clamped = ratio.min(100);
        let spec = self.require_property(widget_id, WidgetProperty::SplitRatio)?;
        let previous = spec.split_ratio;
        spec.split_ratio = Some(clamped);
        if let Err(error) = self.backend.set_split_ratio(widget_id, clamped) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.split_ratio = previous;
            }
            return Err(error);
        }
        self.split_pane_pixel_shares.remove(&widget_id);
        self.invalidate_layout(widget_id);
        Ok(())
    }

    /// Synchronizes `Ui`'s layout model with a [`UiEvent::SplitPaneMoved`] event without
    /// snapping the user-dragged divider back or oscillating on `compute_layout`.
    ///
    /// Returns `Ok(true)` if the layout changed and should be recomputed, or `Ok(false)`
    /// for stale pre-layout extents or movements within the 2 px deadband.
    #[cfg(feature = "widgets-containers")]
    pub fn sync_split_pane_moved(
        &mut self,
        split_id: WidgetId,
        position: i32,
        extent: i32,
    ) -> GuiResult<bool> {
        let spec = self.require_property(split_id, WidgetProperty::SplitRatio)?;
        if extent <= 0 || position <= 0 {
            return Ok(false);
        }
        let horizontal =
            spec.container_direction.unwrap_or(ContainerDirection::Horizontal)
                == ContainerDirection::Horizontal;
        let visible_children: Vec<WidgetId> = self
            .children_index
            .get(&split_id)
            .map(|children| {
                children
                    .iter()
                    .copied()
                    .filter(|id| !self.is_effectively_hidden(*id))
                    .collect()
            })
            .unwrap_or_default();
        if visible_children.len() != 2 {
            return Ok(false);
        }
        let (first, second) = (visible_children[0], visible_children[1]);
        if let Ok(split_rect) = self.layout_rect(split_id) {
            let split_extent = if horizontal {
                split_rect.width
            } else {
                split_rect.height
            };
            if split_extent <= 0.0 || (split_extent - extent as f32).abs() > split_extent * 0.15 {
                return Ok(false);
            }
        }
        let divider = self.backend.split_pane_divider_thickness(split_id).max(0) as f32;
        let min_for = |id: WidgetId| -> f32 {
            let (mw, mh) = self.min_sizes.get(&id).copied().unwrap_or((0, 0));
            (if horizontal { mw } else { mh }).max(1) as f32
        };
        let min_first = min_for(first);
        let min_second = min_for(second);
        let avail = (extent as f32 - divider).max(min_first + min_second);
        let target_pos = (position as f32).clamp(min_first, (avail - min_second).max(min_first));
        if let Ok(rect) = self.layout_rect(first) {
            let current = if horizontal { rect.width } else { rect.height };
            if (current - target_pos).abs() <= 2.0 {
                return Ok(false);
            }
        }
        let second_pos = (avail - target_pos).max(1.0);
        let ratio_u8 = ((target_pos / avail.max(1.0)) * 100.0)
            .round()
            .clamp(1.0, 99.0) as u8;
        if let Some(spec) = self.widgets.get_mut(&split_id) {
            spec.split_ratio = Some(ratio_u8);
        }
        self.split_pane_pixel_shares
            .insert(split_id, (target_pos.max(1.0), second_pos));
        self.invalidate_layout(split_id);
        Ok(true)
    }

    /// Draws the built-in colored cube demo into a `WidgetKind::VulkanCanvas`.
    pub fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.widget_spec(widget_id)?
            .ensure_property(WidgetProperty::DrawDemoCube)?;
        self.backend.draw_demo_cube(widget_id)
    }

    fn enable_auto_layout(&mut self) {
        self.auto_layout_fn = Some(Self::compute_layout);
    }

    /// Computes and applies layout for `root_id`.
    ///
    /// The pass is bounded by the strict topological dirty flags maintained
    /// by `invalidate_layout`: only the scheduled branches are re-seeded,
    /// clean branches keep their layout caches and are never re-measured, and
    /// native geometry is written only for widgets whose computed values
    /// changed. An unchanged pass performs no measurements and no writes
    /// while still applying any layout the tree reports as changed.
    pub fn compute_layout(&mut self, root_id: WidgetId, width: f32, height: f32) -> GuiResult<()> {
        self.enable_auto_layout();
        let Some(root_owned_node) = self.layout_nodes.get(&root_id).copied() else {
            return Err(GuiError::WidgetNotFound(root_id.0));
        };
        if self.layout_roots.contains(&root_id) {
            self.layout_root_sizes.insert(root_id, (width, height));
        }

        let root_width = crate::layout::Dimension::length(width);
        let root_height = crate::layout::Dimension::length(height);
        if let Ok(mut style) = self.layout_tree.style(root_owned_node).cloned() {
            if style.size.width != root_width || style.size.height != root_height {
                style.size.width = root_width;
                style.size.height = root_height;
                let _ = self.layout_tree.set_style(root_owned_node, style);
            }
        }

        if self
            .widgets
            .get(&root_id)
            .is_some_and(|spec| spec.kind == WidgetKind::Window)
        {
            if let Ok(mut root_style) = self.layout_tree.style(root_owned_node).cloned() {
                // Value-guard the normalization: rewriting an unchanged style
                // bumps `style_revision` and re-dirties the root, which would
                // defeat the layout cache on every pass.
                if root_style.align_items != Some(crate::layout::AlignItems::Stretch) {
                    root_style.align_items = Some(crate::layout::AlignItems::Stretch);
                    let _ = self.layout_tree.set_style(root_owned_node, root_style);
                }
            }
            let children: Vec<LayoutNodeId> = self
                .layout_tree
                .children(root_owned_node)
                .map(|c| c.to_vec())
                .unwrap_or_default();
            for child in children {
                // Check before cloning: most children are already normalized,
                // and a 10k-child window would otherwise clone 10k Styles
                // (304 B each) on every pass.
                let needs_normalizing = self.layout_tree.style(child).is_ok_and(|style| {
                    style.size.width == crate::layout::Dimension::Auto
                        && style.size.height == crate::layout::Dimension::Auto
                        && style.flex_grow == 0.0
                });
                if !needs_normalizing {
                    continue;
                }
                if let Ok(mut style) = self.layout_tree.style(child).cloned() {
                    style.flex_grow = 1.0;
                    style.align_self = Some(crate::layout::AlignSelf::Stretch);
                    style.min_size.width = crate::layout::Dimension::length(0.0);
                    style.min_size.height = crate::layout::Dimension::length(0.0);
                    let _ = self.layout_tree.set_style(child, style);
                }
            }
        }

        let scheduled: Vec<WidgetId> = std::mem::take(&mut self.layout_dirty).into_iter().collect();
        let mut pending: std::collections::HashSet<WidgetId> = std::collections::HashSet::new();
        for widget_id in scheduled {
            if self.chain_reaches_root(widget_id, root_id) {
                pending.insert(widget_id);
            } else {
                self.layout_dirty.insert(widget_id);
            }
        }
        if !pending.is_empty() {
            let boundaries: Vec<WidgetId> = pending
                .iter()
                .copied()
                .filter(|widget_id| !self.has_scheduled_ancestor(*widget_id, &pending))
                .collect();
            for branch_root in boundaries {
                self.seed_branch(branch_root, root_id);
            }
        }

        let available_space = crate::layout::Size {
            width: crate::layout::AvailableSpace::Definite(width),
            height: crate::layout::AvailableSpace::Definite(height),
        };

        let cache_hits_before = self.layout_tree.metrics().cache_hits;
        let backend = &self.backend;
        let widgets = &self.widgets;
        let layout_node_widgets = &self.layout_node_widgets;
        if let Err(err) = self.layout_tree.compute_layout_with_measure(
            root_owned_node,
            available_space,
            |node_id, known, avail| {
                let widget_id = layout_node_widgets.get(&node_id).copied()?;
                let spec = widgets.get(&widget_id)?;
                if spec.kind == WidgetKind::Label && spec.label_wrap != LabelWrap::None {
                    if let Some(measured) = backend.measure_text(widget_id, known, avail) {
                        return Some(measured);
                    }
                    let (w, h) = backend.natural_size(widget_id)?;
                    return Some(crate::layout::Size::new(
                        if known.width.is_some() { w as f32 } else { 0.0 },
                        h as f32,
                    ));
                }
                None
            },
        ) {
            self.layout_dirty.extend(pending);
            return Err(err);
        }

        // A root cache hit means no style or measurement revision in the
        // subtree changed, so the cached geometry is already applied: skip
        // the whole-tree write-back scan unless an
        // imperative `set_position` left a spec position the engine owns.
        if self.layout_tree.metrics().cache_hits == cache_hits_before
            || self.layout_geometry_overridden
        {
            let mut widget_updates: Vec<LayoutUpdate> = Vec::new();
            for (id, node) in &self.layout_nodes {
                if *id == root_id {
                    continue;
                }
                if let Ok(layout) = self.layout_tree.layout(*node) {
                    let layout = self.parent_local_layout_rect(*id, layout)?;
                    let is_hidden = self.is_effectively_hidden(*id);
                    let (w, h) = if is_hidden {
                        (0, 0)
                    } else {
                        (layout.width as i32, layout.height as i32)
                    };
                    let (x, y) = (layout.x as i32, layout.y as i32);
                    let spec = self.widgets.get(id);
                    let size_changed = if is_hidden {
                        spec.is_some_and(|spec| spec.size != Some((0, 0)))
                    } else {
                        w > 0 && h > 0 && spec.is_some_and(|spec| spec.size != Some((w, h)))
                    };
                    let position_changed =
                        !is_hidden && spec.is_some_and(|spec| spec.position != Some((x, y)));
                    if size_changed || position_changed {
                        widget_updates.push((
                            *id,
                            size_changed.then_some((w, h)),
                            position_changed.then_some((x, y)),
                        ));
                    }
                }
            }
            // Native coordinate conversion can depend on the parent's current size.
            self.sort_layout_updates_parent_first(&mut widget_updates);
            for (id, size, position) in widget_updates {
                if let Some((w, h)) = size {
                    let (expand_width, expand_height) = self.computed_layout_expansion(id);
                    self.apply_computed_size(id, w, h, expand_width, expand_height);
                }
                if let Some((x, y)) = position {
                    self.apply_computed_position(id, x, y);
                }
            }
            self.layout_geometry_overridden = false;
        }
        Ok(())
    }

    fn sort_layout_updates_parent_first(&self, updates: &mut [LayoutUpdate]) {
        // `sort_by_cached_key` computes each depth once instead of walking
        // the parent chain on every comparison. Tie-break by
        // `widget_id.0` so sibling order (such as `SplitPane` panes) never
        // depends on `HashMap` iteration order.
        updates.sort_by_cached_key(|(widget_id, _, _)| {
            let mut depth = 0;
            let mut parent = self.widgets.get(widget_id).and_then(|spec| spec.parent);
            while let Some(parent_id) = parent {
                depth += 1;
                parent = self.widgets.get(&parent_id).and_then(|spec| spec.parent);
            }
            (depth, widget_id.0)
        });
    }

    /// Schedules a widget's branch for style seeding at the next layout pass.
    ///
    /// The propagation is strictly topological: the parent chain is walked
    /// only until an ancestor is already scheduled for a subtree recompute
    /// (that branch subsumes this widget), so one invalidation costs `O(D)`
    /// parent hops in the depth of the invalidated branch - never a
    /// whole-tree scan - and the schedule stays ancestor-free. Clean
    /// branches keep their layout caches, seeded leaf styles, and applied
    /// geometry.
    fn invalidate_layout(&mut self, widget_id: WidgetId) {
        let mut cursor = Some(widget_id);
        while let Some(id) = cursor {
            if self.layout_dirty.contains(&id) {
                return;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        self.layout_dirty.insert(widget_id);
    }

    /// Pins an app-requested size into the widget's layout style.
    ///
    /// [`Self::set_size`] and creation-time `spec.size` requests take this
    /// path so `compute_layout` and the native auto-layout agree, and
    /// `seed_branch` stops re-seeding a natural size over the request (an
    /// explicit axis is never `auto`). Value-guarded so a no-op never
    /// clears layout caches.
    fn sync_layout_size(&mut self, widget_id: WidgetId, width: i32, height: i32) {
        self.explicit_size_axes.insert(widget_id, (true, true));
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                let size = crate::layout::Size {
                    width: crate::layout::Dimension::length(width as f32),
                    height: crate::layout::Dimension::length(height as f32),
                };
                if style.size != size {
                    style.size = size;
                    let _ = self.layout_tree.set_style(node, style);
                }
            }
        }
    }

    fn is_text_sized_kind(kind: WidgetKind) -> bool {
        if matches!(kind, WidgetKind::Label | WidgetKind::Button) {
            return true;
        }
        #[cfg(feature = "widgets-text")]
        if kind == WidgetKind::LinkLabel {
            return true;
        }
        #[cfg(feature = "widgets-choice")]
        if matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
            return true;
        }
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::AlertDialog {
            return true;
        }
        #[cfg(feature = "widgets-pickers")]
        if matches!(
            kind,
            WidgetKind::FileChooserDialog | WidgetKind::ColorDialog | WidgetKind::FontDialog
        ) {
            return true;
        }
        false
    }

    /// Applies one layout pass's computed size to the spec and the backend
    /// without re-pinning layout styles.
    ///
    /// Computed geometry is pass output, not an app request: routing it
    /// through [`Self::set_size`] would pin it into the layout style and stop
    /// auto axes from being re-seeded with natural sizes on later passes.
    fn apply_computed_size(
        &mut self,
        widget_id: WidgetId,
        width: i32,
        height: i32,
        expand_width: bool,
        expand_height: bool,
    ) {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return;
        };
        spec.size = Some((width, height));
        let _ = self
            .backend
            .set_layout_size(widget_id, width, height, expand_width, expand_height);
    }

    fn apply_computed_position(&mut self, widget_id: WidgetId, x: i32, y: i32) {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return;
        };
        spec.position = Some((x, y));
        let _ = self.backend.set_layout_position(widget_id, x, y);
    }

    fn computed_layout_expansion(&self, widget_id: WidgetId) -> (bool, bool) {
        let Some(&node) = self.layout_nodes.get(&widget_id) else {
            return (false, false);
        };
        let Ok(style) = self.layout_tree.style(node) else {
            return (false, false);
        };
        let Ok(Some(parent)) = self.layout_tree.parent(node) else {
            return (false, false);
        };
        let Ok(parent_style) = self.layout_tree.style(parent) else {
            return (false, false);
        };
        let horizontal_main_axis = matches!(
            parent_style.flex_direction,
            crate::layout::FlexDirection::Row | crate::layout::FlexDirection::RowReverse
        );
        let cross_axis_stretches = style
            .align_self
            .or_else(|| {
                parent_style
                    .align_items
                    .map(crate::layout::flex::to_align_self)
            })
            .unwrap_or(crate::layout::AlignSelf::Stretch)
            == crate::layout::AlignSelf::Stretch;
        let width_auto = style.size.width == crate::layout::Dimension::Auto;
        let height_auto = style.size.height == crate::layout::Dimension::Auto;
        let grow = style.flex_grow > 0.0;
        let expand_width = matches!(style.size.width, crate::layout::Dimension::Percent(_))
            || (horizontal_main_axis && grow)
            || (!horizontal_main_axis && width_auto && cross_axis_stretches);
        let expand_height = matches!(style.size.height, crate::layout::Dimension::Percent(_))
            || (!horizontal_main_axis && grow)
            || (horizontal_main_axis && height_auto && cross_axis_stretches);
        (expand_width, expand_height)
    }

    /// Whether `widget_id` lies inside the subtree of `root_id` (following
    /// parent links), deciding which scheduled branches a pass consumes.
    fn chain_reaches_root(&self, widget_id: WidgetId, root_id: WidgetId) -> bool {
        let mut cursor = Some(widget_id);
        while let Some(id) = cursor {
            if id == root_id {
                return true;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        false
    }

    /// Whether an ancestor of `widget_id` is already in the scheduled set,
    /// so its subtree walk subsumes this widget.
    fn has_scheduled_ancestor(
        &self,
        widget_id: WidgetId,
        scheduled: &std::collections::HashSet<WidgetId>,
    ) -> bool {
        let mut cursor = self.widgets.get(&widget_id).and_then(|spec| spec.parent);
        while let Some(id) = cursor {
            if scheduled.contains(&id) {
                return true;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        false
    }

    /// Applies the pass's style seeding to one scheduled branch.
    ///
    /// The rules are the ones the earlier whole-tree sweep used: every
    /// non-root node's `min_size` resets to zero (those natural sizes stay a
    /// shrinkable basis, so rows compress to the window instead of
    /// overflowing it), and a leaf's natural size is seeded for the axes
    /// whose styles are still automatic - heights always, widths only in row
    /// parents so a leaf in a column still stretches across the column.
    /// Backend measurement is skipped when no axis would take a value, and
    /// every style write is value-guarded so a no-op never clears layout
    /// caches.
    fn seed_branch(&mut self, branch_root: WidgetId, layout_root: WidgetId) {
        let mut stack = vec![branch_root];
        // Visible row containers in visit (pre-) order and the nodes that
        // got a quantized-lane floor; see the pass after the loop.
        let mut row_containers = Vec::new();
        let mut floored = HashSet::new();
        let mut toolbar_host_candidates = Vec::new();
        #[cfg(feature = "widgets-containers")]
        let mut split_panes = Vec::new();
        while let Some(id) = stack.pop() {
            if let Some(children) = self.children_index.get(&id) {
                stack.extend(children.iter().copied());
            }
            if id == layout_root {
                continue;
            }
            let Some(&node) = self.layout_nodes.get(&id) else {
                continue;
            };
            let is_leaf = self
                .layout_tree
                .children(node)
                .map(|children| children.is_empty())
                .unwrap_or(true);
            let Ok(style) = self.layout_tree.style(node).cloned() else {
                continue;
            };
            #[cfg(feature = "widgets-containers")]
            if self
                .widgets
                .get(&id)
                .is_some_and(|spec| spec.kind == WidgetKind::SplitPane)
            {
                split_panes.push(id);
            }
            // A leaf's natural width is seeded only in a row parent - the
            // same rule the old parent-direction map applied.
            let parent_row = self
                .layout_tree
                .parent(node)
                .ok()
                .flatten()
                .and_then(|parent| self.layout_tree.style(parent).ok())
                .is_some_and(|style| {
                    matches!(
                        style.flex_direction,
                        crate::layout::FlexDirection::Row
                            | crate::layout::FlexDirection::RowReverse
                    )
                });
            let is_hidden = self.is_effectively_hidden(id);
            // A SplitPane pane fills its pane on both axes, so its natural
            // size is never pinned (found while dogfooding).
            #[cfg(feature = "widgets-containers")]
            let in_split_pane = self
                .widgets
                .get(&id)
                .and_then(|spec| spec.parent)
                .and_then(|parent| self.widgets.get(&parent))
                .is_some_and(|parent| parent.kind == WidgetKind::SplitPane);
            #[cfg(not(feature = "widgets-containers"))]
            let in_split_pane = false;
            let is_intrinsic_control = self.widgets.get(&id).is_some_and(|spec| match spec.kind {
                WidgetKind::Button => true,
                #[cfg(feature = "widgets-pickers")]
                WidgetKind::DatePicker => true,
                #[cfg(feature = "widgets-choice")]
                WidgetKind::Checkbox | WidgetKind::RadioButton => true,
                #[cfg(feature = "widgets-range")]
                WidgetKind::SpinBox => true,
                _ => false,
            });
            let is_single_line_field = self.widgets.get(&id).is_some_and(|spec| {
                #[cfg(feature = "widgets-text")]
                if spec.kind == WidgetKind::TextInput {
                    return true;
                }
                #[cfg(feature = "widgets-choice")]
                if spec.kind == WidgetKind::ComboBox {
                    return true;
                }
                let _ = spec;
                false
            });
            let is_wrapped_column_label = !parent_row
                && self
                    .widgets
                    .get(&id)
                    .is_some_and(|spec| spec.kind == WidgetKind::Label && spec.label_wrap != LabelWrap::None);
            let is_toolbar = self
                .widgets
                .get(&id)
                .is_some_and(|spec| spec.kind == WidgetKind::Toolbar);
            let (explicit_w, explicit_h) = self
                .explicit_size_axes
                .get(&id)
                .copied()
                .unwrap_or((false, false));
            let auto_w_eligible =
                !explicit_w && !matches!(style.size.width, crate::layout::Dimension::Percent(_));
            let auto_h_eligible =
                !explicit_h && !matches!(style.size.height, crate::layout::Dimension::Percent(_));
            let wants_width =
                !in_split_pane && (parent_row || is_intrinsic_control) && auto_w_eligible;
            let wants_height =
                !in_split_pane && !is_wrapped_column_label && auto_h_eligible;
            let natural = if !is_hidden && is_leaf && (wants_width || wants_height || is_toolbar) {
                self.backend.natural_size(id)
            } else {
                None
            };
            let is_chrome_toolbar = !is_hidden && is_toolbar && matches!(natural, Some((_, 0)));
            let mut next = style;
            let mut changed = false;
            let expected_display = if is_hidden || is_chrome_toolbar {
                crate::layout::Display::None
            } else {
                crate::layout::Display::Flex
            };
            if next.display != expected_display {
                next.display = expected_display;
                changed = true;
            }
            // App minimums (`set_min_size`) and preferred width (`set_preferred_width`) survive the
            // reset.
            let (app_min_width, app_min_height) =
                self.min_sizes.get(&id).copied().unwrap_or((0, 0));
            let min_width = if let Some(&pref_w) = self.preferred_widths.get(&id) {
                pref_w as f32
            } else {
                app_min_width as f32
            };
            // Quantized lanes (TUI) keep a visible leaf at least as large as
            // its paint unit, so compression never overprints (r6b review).
            // An explicit app size caps the floor: the floor only stops the
            // pass compressing a leaf below what it asked for.
            let compressed_floor = if is_leaf && !is_hidden {
                self.backend.min_compressed_size(id).map(|(w, h)| {
                    let cap = |floor: i32, dim: crate::layout::Dimension| match dim {
                        crate::layout::Dimension::Length(px) => floor.min(px.max(0.0) as i32),
                        _ => floor,
                    };
                    (cap(w, next.size.width), cap(h, next.size.height))
                })
            } else {
                None
            };
            let is_non_chrome_toolbar = is_toolbar && !is_chrome_toolbar;
            let is_button = self
                .widgets
                .get(&id)
                .is_some_and(|spec| spec.kind == WidgetKind::Button);
            // Keep button/toolbar rows from compressing below their direct
            // control's floor (issue #110, #112). Single-line Labels opt in
            // per backend via `Backend::min_compressed_size` (Web, TUI, Win32)
            // so backends without a compression floor keep compressing labels.
            if (is_button && (compressed_floor.is_some() || !in_split_pane))
                || (is_non_chrome_toolbar && !in_split_pane)
            {
                floored.insert(node);
            }
            if !is_leaf
                && !is_hidden
                && matches!(
                    next.flex_direction,
                    crate::layout::FlexDirection::Row | crate::layout::FlexDirection::RowReverse
                )
            {
                row_containers.push(node);
            }
            let min_width = match compressed_floor {
                Some((floor, _)) if parent_row && !in_split_pane => {
                    min_width.max(floor.max(0) as f32)
                }
                _ => min_width,
            };
            let owned_min_w = crate::layout::Dimension::length(min_width);
            if next.min_size.width != owned_min_w {
                next.min_size.width = owned_min_w;
                changed = true;
            }
            #[cfg(feature = "widgets-containers")]
            let is_tabs = self.widgets.get(&id).map(|s| s.kind) == Some(WidgetKind::Tabs);
            #[cfg(not(feature = "widgets-containers"))]
            let is_tabs = false;

            if self.preferred_widths.contains_key(&id) && app_min_height == 0 && !is_tabs {
                if next.min_size.height != crate::layout::Dimension::Auto {
                    next.min_size.height = crate::layout::Dimension::Auto;
                    changed = true;
                }
            } else {
                let min_height = if is_tabs {
                    self.min_tabs_height(id)
                } else {
                    0.0
                }
                .max(app_min_height as f32);
                let has_natural_height_floor =
                    is_single_line_field || is_non_chrome_toolbar || is_button;
                let min_height = if is_leaf
                    && !is_hidden
                    && !in_split_pane
                    && has_natural_height_floor
                    && app_min_height == 0
                {
                    if let Some((_, nat_h)) = natural {
                        if nat_h > 0 {
                            let floor = match next.size.height {
                                crate::layout::Dimension::Length(px) => {
                                    nat_h.min(px.max(0.0) as i32)
                                }
                                _ => nat_h,
                            };
                            min_height.max(floor.max(0) as f32)
                        } else {
                            min_height
                        }
                    } else {
                        min_height
                    }
                } else {
                    min_height
                };
                // Quantized lanes (TUI) keep a visible leaf at least as tall
                // as their paint unit, so compression never overprints.
                let min_height = match compressed_floor {
                    Some((_, floor)) => min_height.max(floor.max(0) as f32),
                    None => min_height,
                };
                let owned_min_h = crate::layout::Dimension::length(min_height);
                if next.min_size.height != owned_min_h {
                    next.min_size.height = owned_min_h;
                    changed = true;
                }
            }
            if is_wrapped_column_label
                && auto_h_eligible
                && next.size.height != crate::layout::Dimension::Auto
            {
                next.size.height = crate::layout::Dimension::Auto;
                changed = true;
            }
            if !parent_row
                && !is_intrinsic_control
                && auto_w_eligible
                && is_leaf
                && next.size.width != crate::layout::Dimension::Auto
            {
                next.size.width = crate::layout::Dimension::Auto;
                changed = true;
            }
            if let Some((natural_width, natural_height)) = natural {
                if wants_width {
                    let dim = crate::layout::Dimension::length(natural_width as f32);
                    if next.size.width != dim {
                        next.size.width = dim;
                        changed = true;
                    }
                }
                if wants_height {
                    let dim = crate::layout::Dimension::length(natural_height as f32);
                    if next.size.height != dim {
                        next.size.height = dim;
                        changed = true;
                    }
                }
            }
            if changed {
                let _ = self.layout_tree.set_style(node, next);
            }
            if !is_hidden
                && !explicit_w
                && !explicit_h
                && self
                    .widgets
                    .get(&id)
                    .is_some_and(|spec| spec.kind == WidgetKind::Container)
            {
                toolbar_host_candidates.push(id);
            }
        }
        // Collapse pure chrome-toolbar host containers bottom-up so hosts wrapping a
        // window-owned NSToolbar leave no empty row or parent container gap.
        for host_id in toolbar_host_candidates.into_iter().rev() {
            let Some(children) = self.children_index.get(&host_id) else {
                continue;
            };
            let mut saw_visible_child = false;
            let mut all_chrome_hidden = true;
            for &child in children {
                if self.is_effectively_hidden(child) {
                    continue;
                }
                saw_visible_child = true;
                let is_chrome_kind = self.widgets.get(&child).is_some_and(|spec| {
                    matches!(spec.kind, WidgetKind::Toolbar | WidgetKind::Container)
                });
                let child_none = self
                    .layout_nodes
                    .get(&child)
                    .and_then(|n| self.layout_tree.style(*n).ok())
                    .is_some_and(|s| s.display == crate::layout::Display::None);
                if !is_chrome_kind || !child_none {
                    all_chrome_hidden = false;
                    break;
                }
            }
            if saw_visible_child && all_chrome_hidden {
                if let Some(&host_node) = self.layout_nodes.get(&host_id) {
                    if let Ok(mut host_style) = self.layout_tree.style(host_node).cloned() {
                        if host_style.display != crate::layout::Display::None {
                            host_style.display = crate::layout::Display::None;
                            let _ = self.layout_tree.set_style(host_node, host_style);
                        }
                    }
                }
            }
        }
        // Sync SplitPane divider gap and ratio shares across its two non-hidden panes.
        #[cfg(feature = "widgets-containers")]
        for split_id in split_panes {
            let divider = self.backend.split_pane_divider_thickness(split_id).max(0) as f32;
            let gap_len = crate::layout::LengthPercentage::length(divider);
            if let Some(&split_node) = self.layout_nodes.get(&split_id) {
                if let Ok(mut s_style) = self.layout_tree.style(split_node).cloned() {
                    if s_style.gap.width != gap_len || s_style.gap.height != gap_len {
                        s_style.gap = crate::layout::Size {
                            width: gap_len,
                            height: gap_len,
                        };
                        let _ = self.layout_tree.set_style(split_node, s_style);
                    }
                }
            }
            let ratio_shares = self.split_pane_pixel_shares.get(&split_id).copied().or_else(|| {
                self.widgets
                    .get(&split_id)
                    .and_then(|spec| spec.split_ratio)
                    .map(|r| {
                        let first = r.clamp(1, 99) as f32;
                        (first, (100.0 - first).max(1.0))
                    })
            });
            if let Some((first_share, second_share)) = ratio_shares {
                let visible_panes: Vec<WidgetId> = self
                    .children_index
                    .get(&split_id)
                    .map(|children| {
                        children
                            .iter()
                            .copied()
                            .filter(|c| !self.is_effectively_hidden(*c))
                            .collect()
                    })
                    .unwrap_or_default();
                if visible_panes.len() == 2 {
                    let total_share = (first_share + second_share).max(1.0);
                    for (pane_id, share) in [
                        (visible_panes[0], first_share),
                        (visible_panes[1], second_share),
                    ] {
                        let (ew, eh) = self
                            .explicit_size_axes
                            .get(&pane_id)
                            .copied()
                            .unwrap_or((false, false));
                        let horizontal = self
                            .widgets
                            .get(&split_id)
                            .and_then(|s| s.container_direction)
                            .unwrap_or(ContainerDirection::Horizontal)
                            == ContainerDirection::Horizontal;
                        let axis_explicit = if horizontal { ew } else { eh };
                        if axis_explicit {
                            continue;
                        }
                        if let Some(&pane_node) = self.layout_nodes.get(&pane_id) {
                            if let Ok(mut p_style) = self.layout_tree.style(pane_node).cloned() {
                                let basis = crate::layout::Dimension::percent(share / total_share);
                                if p_style.flex_grow != share
                                    || p_style.flex_shrink != 1.0
                                    || p_style.flex_basis != basis
                                {
                                    p_style.flex_grow = share;
                                    p_style.flex_shrink = 1.0;
                                    p_style.flex_basis = basis;
                                    let _ = self.layout_tree.set_style(pane_node, p_style);
                                }
                            }
                        }
                    }
                }
            }
        }
        // A row of buttons (a toolbar, an action row) must not be compressed
        // below its tallest button's floor plus its vertical padding, or the
        // quantized painter clips the whole row away (r7: the TUI Text
        // Editor toolbar went blank). Only direct button children count, so
        // the floor never spreads to the rows that contain a toolbar.
        for node in row_containers.into_iter().rev() {
            let Ok(children) = self.layout_tree.children(node).map(|c| c.to_vec()) else {
                continue;
            };
            let mut tallest = None::<f32>;
            for child in children {
                if !floored.contains(&child) {
                    continue;
                }
                if let Ok(style) = self.layout_tree.style(child) {
                    if let crate::layout::Dimension::Length(h) = style.min_size.height {
                        tallest = Some(tallest.unwrap_or(0.0).max(h));
                    }
                }
            }
            let Some(tallest) = tallest else {
                continue;
            };
            let Ok(mut style) = self.layout_tree.style(node).cloned() else {
                continue;
            };
            let pad = |value: crate::layout::LengthPercentage| match value {
                crate::layout::LengthPercentage::Length(px) => px.max(0.0),
                crate::layout::LengthPercentage::Percent(_) => 0.0,
            };
            let mut floor = tallest + pad(style.padding.top) + pad(style.padding.bottom);
            if let crate::layout::Dimension::Length(px) = style.size.height {
                floor = floor.min(px.max(0.0));
            }
            let current = match style.min_size.height {
                crate::layout::Dimension::Length(px) => px,
                _ => 0.0,
            };
            if floor > current {
                style.min_size.height = crate::layout::Dimension::length(floor);
                let _ = self.layout_tree.set_style(node, style);
            }
        }
    }

    /// Attaches `child` beneath `parent` in the UI tree.
    ///
    /// # Contract (Pre / Post / Inv)
    ///
    /// - **Pre:** both ids are live and attaching does not close a parent
    ///   cycle (self-parentage counts as a one-node cycle).
    /// - **Post:** `child`'s parent pointer is `parent` and the backend
    ///   mirror was asked to attach the same pair. On any error the shared
    ///   model is untouched, so a refused call never leaves a partial edge.
    /// - **Inv:** parent links stay acyclic. `Ui::remove` cascades and
    ///   `focus_chain_enabled` walks rely on this to terminate.
    ///   Depth is bounded by the layout engine (`MAX_LAYOUT_DEPTH = 128`).
    ///   Attaching a leaf child short-circuits cycle validation in O(1);
    ///   attaching an internal subtree walks ancestors in O(depth).
    pub fn attach(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&parent) {
            return Err(GuiError::WidgetNotFound(parent.0));
        }
        if !self.widgets.contains_key(&child) {
            return Err(GuiError::WidgetNotFound(child.0));
        }
        if self.creates_parent_cycle(child, parent) {
            return Err(GuiError::Backend(
                "cannot create a widget parent cycle".to_owned(),
            ));
        }
        if self.widget_depth(parent) + self.widget_subtree_height(child)
            >= crate::layout::box_sizing::MAX_LAYOUT_DEPTH
        {
            return Err(GuiError::Backend(
                "maximum layout recursion depth exceeded".to_string(),
            ));
        }

        // Attach natively first: a lane that refuses (an invalid parent kind,
        // a lost native handle) must leave the shared model untouched, so the
        // app can retry or reparent without a phantom edge.
        self.backend.add_child(parent, child)?;
        self.record_parent_edge(parent, child);
        Ok(())
    }

    /// Rolls back a widget whose creation-time attachment the backend
    /// refused, so a failed create leaves no phantom widget in the model.
    fn discard_failed_create(&mut self, id: WidgetId) {
        let _ = self.backend.remove(id);
        if let Some(node) = self.layout_nodes.remove(&id) {
            self.layout_node_widgets.remove(&node);
            let _ = self.layout_tree.remove_node(node);
        }
        self.explicit_size_axes.remove(&id);
        self.widgets.remove(&id);
        self.gpu_degraded.remove(&id);
        self.layout_dirty.remove(&id);
        self.hidden_widgets.remove(&id);
    }

    /// Records an already-attached parent edge in the shared model and layout
    /// tree, then schedules the child's branch for style seeding.
    ///
    /// Used after the backend accepted the attachment, so the model never
    /// claims an edge the lane refused.
    fn record_parent_edge(&mut self, parent: WidgetId, child: WidgetId) {
        // Move the child's edge in the adjacency index: release the previous
        // parent's entry before recording the new one, so re-attaching or
        // moving a widget never leaves a stale or duplicated edge.
        if let Some(previous) = self.widgets.get(&child).and_then(|spec| spec.parent) {
            self.detach_child_edge(previous, child);
        }

        if let Some(child_spec) = self.widgets.get_mut(&child) {
            child_spec.parent = Some(parent);
        }
        self.children_index.entry(parent).or_default().push(child);
        if let (Some(&parent_node), Some(&child_node)) = (
            self.layout_nodes.get(&parent),
            self.layout_nodes.get(&child),
        ) {
            let _ = self.layout_tree.attach_child(parent_node, child_node);
        }
        #[cfg(feature = "widgets-containers")]
        if self
            .widgets
            .get(&parent)
            .is_some_and(|spec| matches!(spec.kind, WidgetKind::Tabs | WidgetKind::SplitPane))
        {
            if self
                .widgets
                .get(&parent)
                .is_some_and(|spec| spec.kind == WidgetKind::Tabs)
            {
                self.style_tab_page(child);
            } else {
                self.invalidate_layout(parent);
            }
        }
        // Children attached inside a vertical scroll container default to
        // `flex_shrink = 0.0` so rows never crush to 1 px (issue #118).
        if self
            .widgets
            .get(&parent)
            .is_some_and(|spec| spec.container_scroll_vertical)
        {
            if let Some(&child_node) = self.layout_nodes.get(&child) {
                if let Ok(mut style) = self.layout_tree.style(child_node).cloned() {
                    if style.flex_shrink == 1.0 {
                        style.flex_shrink = 0.0;
                        let _ = self.layout_tree.set_style(child_node, style);
                    }
                }
            }
        }
        // The new parent's direction can wake an auto axis of the child's
        // leaves.
        self.invalidate_layout(child);
    }

    /// Lays a `Tabs` page out at the full width of its `Tabs`.
    ///
    /// Only one page is visible at a time, but the shared layout tree keeps
    /// every page as a flex child of the `Tabs` row. With the default style
    /// the pages split the width between them and shrank to fit, and lanes
    /// that draw page content from the computed geometry (TUI, and the
    /// children of Win32's natively sized pages) squeezed every control onto
    /// the first few rows: overprinted checkboxes in the Preferences General
    /// tab. Each page now takes the whole box (`100%` on both axes, no
    /// shrink), so its children keep their natural heights; pages
    /// after the first sit beyond the visible area in the shared tree, which
    /// no lane uses for the page box itself, since every lane places the
    /// selected page in its own tab body.
    #[cfg(feature = "widgets-containers")]
    fn style_tab_page(&mut self, page: WidgetId) {
        let Some(&node) = self.layout_nodes.get(&page) else {
            return;
        };
        let Ok(mut style) = self.layout_tree.style(node).cloned() else {
            return;
        };
        let mut changed = false;
        if style.size.width == crate::layout::Dimension::Auto {
            style.size.width = crate::layout::Dimension::percent(1.0);
            changed = true;
        }
        if style.size.height == crate::layout::Dimension::Auto {
            style.size.height = crate::layout::Dimension::percent(1.0);
            changed = true;
        }
        if style.flex_shrink != 0.0 {
            style.flex_shrink = 0.0;
            changed = true;
        }
        if changed {
            let _ = self.layout_tree.set_style(node, style);
        }
    }

    /// Reparents an existing child to a new parent.
    ///
    /// Refuses self-reparenting and any move that would close a parent cycle;
    /// a refused call leaves the previous parent edge in place.
    pub fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        if child == new_parent {
            return Err(GuiError::Backend(
                "cannot reparent a widget to itself".to_owned(),
            ));
        }

        if !self.widgets.contains_key(&child) {
            return Err(GuiError::WidgetNotFound(child.0));
        }
        if !self.widgets.contains_key(&new_parent) {
            return Err(GuiError::WidgetNotFound(new_parent.0));
        }

        if self.creates_parent_cycle(child, new_parent) {
            return Err(GuiError::Backend(
                "cannot create a widget parent cycle".to_owned(),
            ));
        }
        if self.widget_depth(new_parent) + self.widget_subtree_height(child)
            >= crate::layout::box_sizing::MAX_LAYOUT_DEPTH
        {
            return Err(GuiError::Backend(
                "maximum layout recursion depth exceeded".to_string(),
            ));
        }

        // Same ordering as `attach`: the lane decides first, the shared model
        // records only what the lane actually did.
        self.backend.reparent(child, new_parent)?;
        self.record_parent_edge(new_parent, child);
        Ok(())
    }

    /// Returns `true` when making `child` a child of `new_parent` would close
    /// a parent cycle (walking up from `new_parent` reaches `child`).
    ///
    /// This is the single source of truth for the acyclic-parentage invariant
    /// shared by [`Ui::attach`] and [`Ui::reparent`].
    fn creates_parent_cycle(&self, child: WidgetId, new_parent: WidgetId) -> bool {
        if child == new_parent {
            return true;
        }
        // If child has no children in the index, it cannot be an ancestor of any node.
        if self.children_index.get(&child).is_none_or(|c| c.is_empty()) {
            return false;
        }
        let mut cursor = Some(new_parent);
        while let Some(id) = cursor {
            if id == child {
                return true;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        false
    }

    /// Returns the tree depth of `widget_id` (0 for root with no parent, 1 for child of root, etc.).
    pub fn widget_depth(&self, widget_id: WidgetId) -> usize {
        let mut depth = 0;
        let mut parent = self.widgets.get(&widget_id).and_then(|spec| spec.parent);
        while let Some(parent_id) = parent {
            depth += 1;
            parent = self.widgets.get(&parent_id).and_then(|spec| spec.parent);
        }
        depth
    }

    /// Returns the height of the subtree rooted at `widget_id` (1 for a leaf, 1 + max(child heights)).
    pub fn widget_subtree_height(&self, widget_id: WidgetId) -> usize {
        let mut max_child_height = 0;
        if let Some(children) = self.children_index.get(&widget_id) {
            for &child in children {
                max_child_height = max_child_height.max(self.widget_subtree_height(child));
            }
        }
        1 + max_child_height
    }

    /// Removes one parent-child edge from the adjacency index, dropping the
    /// parent's key once it has no children left.
    fn detach_child_edge(&mut self, parent: WidgetId, child: WidgetId) {
        let became_empty = match self.children_index.get_mut(&parent) {
            Some(children) => {
                if let Some(pos) = children.iter().position(|&id| id == child) {
                    children.remove(pos);
                }
                children.is_empty()
            }
            None => false,
        };
        if became_empty {
            self.children_index.remove(&parent);
        }
        if let Some(&child_node) = self.layout_nodes.get(&child) {
            let _ = self.layout_tree.detach_child(child_node);
        }
    }

    /// Shows a widget, typically a top-level window.
    pub fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let announcement = self.widgets.get(&widget_id).and_then(|spec| {
            #[cfg(feature = "widgets-containers")]
            let is_alert = spec.kind == WidgetKind::AlertDialog;
            #[cfg(not(feature = "widgets-containers"))]
            let is_alert = false;
            is_alert
                .then(|| {
                    spec.accessibility
                        .name
                        .clone()
                        .or_else(|| spec.text.clone())
                })
                .flatten()
        });
        self.hidden_widgets.remove(&widget_id);
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                if style.display != crate::layout::Display::Flex {
                    style.display = crate::layout::Display::Flex;
                    let _ = self.layout_tree.set_style(node, style);
                }
            }
        }
        self.invalidate_layout(widget_id);
        if self.widgets.get(&widget_id).map(|s| s.kind) == Some(WidgetKind::Window) {
            self.layout_roots.insert(widget_id);
            if let Some((w, h)) = self.widgets.get(&widget_id).and_then(|spec| spec.size) {
                self.layout_root_sizes
                    .insert(widget_id, (w as f32, h as f32));
                if let Some(compute) = self.auto_layout_fn {
                    let _ = compute(self, widget_id, w as f32, h as f32);
                }
            }
        }
        self.backend.show(widget_id)?;
        if let Some(text) = announcement {
            self.backend.post_accessible_notification(
                widget_id,
                AccessibleNotification::Announcement(text),
            )?;
        }
        Ok(())
    }

    /// Hides a widget without removing it from the tree.
    pub fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        for popup in self.transient_popups(widget_id) {
            self.hide(popup)?;
        }
        self.hidden_widgets.insert(widget_id);
        if let Some(&node) = self.layout_nodes.get(&widget_id) {
            if let Ok(mut style) = self.layout_tree.style(node).cloned() {
                if style.display != crate::layout::Display::None {
                    style.display = crate::layout::Display::None;
                    let _ = self.layout_tree.set_style(node, style);
                }
            }
        }
        self.invalidate_layout(widget_id);
        self.backend.hide(widget_id)
    }

    /// Sets whether a widget is visible or hidden.
    ///
    /// Hidden widgets are given `display: Display::None` in the layout tree so
    /// they do not occupy layout space during `compute_layout`.
    pub fn set_visible(&mut self, widget_id: WidgetId, visible: bool) -> GuiResult<()> {
        if visible {
            self.show(widget_id)
        } else {
            self.hide(widget_id)
        }
    }

    /// Whether the widget is currently visible (not hidden via [`Self::hide`]).
    pub fn is_visible(&self, widget_id: WidgetId) -> bool {
        self.widgets.contains_key(&widget_id) && !self.is_effectively_hidden(widget_id)
    }

    /// Whether the widget is effectively hidden, either directly via [`Self::hide`]
    /// or by having an ancestor that is hidden.
    pub fn is_effectively_hidden(&self, widget_id: WidgetId) -> bool {
        // Most UIs never hide anything; avoid walking the parent chain for
        // every widget on every layout pass.
        if self.hidden_widgets.is_empty() {
            return false;
        }
        let mut cursor = Some(widget_id);
        while let Some(id) = cursor {
            if self.hidden_widgets.contains(&id) {
                return true;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        false
    }

    fn transient_popups(&self, owner: WidgetId) -> Vec<WidgetId> {
        let mut popups: Vec<_> = self
            .window_options
            .iter()
            .filter_map(|(widget_id, options)| {
                (options.transient_for == Some(owner)).then_some(*widget_id)
            })
            .collect();
        popups.sort_by_key(|widget_id| widget_id.0);
        popups
    }

    /// Captures a screenshot of the specified window as top-down RGBA pixels.
    ///
    /// Validates that `window_id` exists and is a [`WidgetKind::Window`], then forwards
    /// to the backend implementation.
    pub fn capture_window_rgba(
        &self,
        window_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(spec) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        if !spec.kind.is_window_like() {
            return Err(GuiError::UnsupportedWidget("capture_window"));
        }
        self.backend
            .capture_window_rgba(window_id, include_decorations)
    }

    /// Captures a screenshot of the specified widget as top-down RGBA pixels.
    ///
    /// Validates that `widget_id` exists, then forwards to the backend implementation.
    pub fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.capture_widget_rgba(widget_id)
    }

    /// Reads live text for a widget (E2E readback).
    ///
    /// Validates `widget_id`, attempts live backend readback, and gracefully falls
    /// back to the cached `spec.text` if the backend returns `Ok(None)`.
    pub fn native_read_text(&self, widget_id: WidgetId) -> GuiResult<Option<String>> {
        let Some(spec) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        match self.backend.native_read_text(widget_id)? {
            Some(live) => Ok(Some(live)),
            None => Ok(spec.text.clone()),
        }
    }

    /// Reads live checked state for a checkbox/radio widget (E2E readback).
    ///
    /// Validates `widget_id`, attempts live backend readback, and gracefully falls
    /// back to the cached `spec.checked` if the backend returns `Ok(None)`.
    pub fn native_read_checked(&self, widget_id: WidgetId) -> GuiResult<Option<bool>> {
        let Some(spec) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        match self.backend.native_read_checked(widget_id)? {
            Some(live) => Ok(Some(live)),
            None => Ok(spec.checked),
        }
    }

    /// Simulates a native click on an actionable widget (E2E action).
    ///
    /// Validates `widget_id` and forwards to the backend implementation.
    pub fn native_click(&self, widget_id: WidgetId) -> GuiResult<bool> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.native_click(widget_id)
    }

    /// Simulates native text input on an editable widget (E2E action).
    ///
    /// Validates `widget_id` and forwards to the backend implementation.
    pub fn native_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<bool> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let handled = self.backend.native_type_text(widget_id, text)?;
        if handled {
            spec.text = Some(text.to_owned());
            let _ = self.backend.set_text(widget_id, text);
        }
        Ok(handled)
    }

    /// Removes a widget (and, recursively, its descendants) from the UI tree.
    ///
    /// The child walk follows the adjacency index (`children_index`), so
    /// tearing down a subtree of size `N` visits each parent-child edge
    /// exactly once: `O(N)` in the subtree size, independent of the total
    /// widget count. Descendants are still removed first
    /// so no child outlives its parent, and index edges are only released
    /// after a removal has actually succeeded, so a backend refusal leaves
    /// the surviving edges intact for a retry.
    pub fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }

        // Snapshot and clear this node's children from the index in one O(1) pass.
        // This avoids quadratic sibling scanning.
        let children = self.children_index.remove(&widget_id).unwrap_or_default();
        let mut all_children = children;
        for popup in self.transient_popups(widget_id) {
            if !all_children.contains(&popup) {
                all_children.push(popup);
            }
        }

        if let Some(&p_node) = self.layout_nodes.get(&widget_id) {
            let _ = self.layout_tree.detach_all_children(p_node);
        }

        for (idx, &child_id) in all_children.iter().enumerate() {
            if let Err(err) = self.remove(child_id) {
                // Restore surviving tail on failure to maintain retryability
                let surviving: Vec<WidgetId> = all_children[idx..].to_vec();
                self.children_index.insert(widget_id, surviving);
                return Err(err);
            }
        }

        self.backend.remove(widget_id)?;
        self.remove_widget_motions(widget_id);

        // The node is gone: release its parent edge and drop its (by now
        // empty) child list from the index.
        if let Some(parent) = self.widgets.get(&widget_id).and_then(|spec| spec.parent) {
            self.detach_child_edge(parent, widget_id);
        }
        self.children_index.remove(&widget_id);
        self.widgets.remove(&widget_id);
        self.gpu_degraded.remove(&widget_id);
        if let Some(node) = self.layout_nodes.remove(&widget_id) {
            self.layout_node_widgets.remove(&node);
            let _ = self.layout_tree.remove_node(node);
        }
        self.explicit_size_axes.remove(&widget_id);
        self.layout_dirty.remove(&widget_id);
        self.keyed_rows.remove(&widget_id);
        self.keyed_selection.remove(&widget_id);
        self.layout_roots.remove(&widget_id);
        self.hidden_widgets.remove(&widget_id);
        self.min_sizes.remove(&widget_id);
        self.preferred_widths.remove(&widget_id);
        self.window_min_sizes.remove(&widget_id);
        self.data_grid_columns.remove(&widget_id);
        self.data_grid_data.remove(&widget_id);
        #[cfg(feature = "widgets-data")]
        {
            self.data_grid_model_rows.remove(&widget_id);
            self.data_grid_cell_attrs.remove(&widget_id);
        }
        self.window_resizable.remove(&widget_id);
        self.window_options.remove(&widget_id);
        self.drag_sources.remove(&widget_id);
        self.drag_targets.remove(&widget_id);
        self.layout_root_sizes.remove(&widget_id);
        // Registered callbacks and theme overrides are keyed by widget id;
        // dropping them here keeps repeated dialog/multi-window teardown from
        // retaining every closed window's closures.
        self.on_window_close.remove(&widget_id);
        self.on_window_resize.remove(&widget_id);
        self.theme_overrides.remove(&widget_id);
        #[cfg(feature = "property-grid")]
        self.property_grids.forget(widget_id);
        #[cfg(feature = "styled-text")]
        self.styled_texts.forget(widget_id);
        #[cfg(feature = "webview")]
        self.webviews.forget(widget_id);
        if self.focused == Some(widget_id) {
            self.focused = None;
        }
        Ok(())
    }

    /// Enables or disables a widget.
    pub fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        let previous = spec.enabled;
        spec.enabled = Some(enabled);
        if let Err(error) = self.backend.set_enabled(widget_id, enabled) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.enabled = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Programmatically activates a clickable widget (button, file chooser,
    /// link label) exactly as if the user clicked it.
    pub fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.activate(widget_id)
    }

    /// Returns the platform-specific application data directory
    /// (XDG data home on Linux, `%APPDATA%` on Windows, the temp directory on
    /// the Mock backend). Apps should persist their state under a
    /// subdirectory of this path instead of the current working directory.
    pub fn app_data_dir(&self) -> GuiResult<PathBuf> {
        self.backend.data_dir()
    }

    /// Sets tooltip text for a widget.
    pub fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(text)?;
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let previous = spec.tooltip.clone();
        spec.tooltip = Some(text.to_owned());
        if let Err(error) = self.backend.set_tooltip(widget_id, text) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.tooltip = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the accessible name announced by assistive technology.
    ///
    /// Updates the shared spec and forwards to the backend; a backend whose
    /// native accessibility bridge has not landed returns
    /// [`GuiError::UnsupportedCapability`] instead of silently ignoring the
    /// request.
    pub fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        Self::reject_embedded_nul(name)?;
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let previous = spec.accessibility.name.clone();
        spec.accessibility.name = Some(name.to_owned());
        if let Err(error) = self.backend.set_accessible_name(widget_id, name) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.accessibility.name = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Sets the accessible description announced after the name.
    pub fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        Self::reject_embedded_nul(description)?;
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let previous = spec.accessibility.description.clone();
        spec.accessibility.description = Some(description.to_owned());
        if let Err(error) = self
            .backend
            .set_accessible_description(widget_id, description)
        {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.accessibility.description = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Returns the accessibility metadata of a widget, when it exists.
    pub fn accessibility(&self, widget_id: WidgetId) -> Option<&AccessibilitySpec> {
        self.widget(widget_id).map(|spec| &spec.accessibility)
    }

    /// Marks a widget as focusable (or not) for tab traversal.
    pub fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(spec) = self.widgets.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let previous = spec.focusable;
        spec.focusable = Some(focusable);
        if let Err(error) = self.backend.set_focusable(widget_id, focusable) {
            if let Some(spec) = self.widgets.get_mut(&widget_id) {
                spec.focusable = previous;
            }
            return Err(error);
        }
        Ok(())
    }

    /// Returns whether a widget is focusable, respecting per-kind defaults.
    pub fn is_focusable(&self, widget_id: WidgetId) -> Option<bool> {
        self.widget(widget_id).map(crate::focus::is_focusable)
    }

    /// Moves keyboard focus to a widget.
    ///
    /// Any existing widget can receive programmatic focus; traversal
    /// ([`Self::focus_next`], [`Self::focus_previous`]) visits focusable,
    /// enabled widgets only. The previous focus is reported as
    /// `UiEvent::FocusChanged { focused: false }` by backends that can report
    /// focus (Mock and Win32 report every programmatic change; GTK and Cocoa
    /// emit the focus-in/out transitions they observe).
    pub fn focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.set_focus(widget_id)?;
        self.focused = Some(widget_id);
        self.backend
            .post_accessible_notification(widget_id, AccessibleNotification::FocusChanged)
    }

    /// Returns the widget that currently holds keyboard focus, when known.
    pub fn focused(&self) -> Option<WidgetId> {
        self.focused
    }

    /// Focus candidates in tab order: focusable widgets whose own and
    /// ancestors' `enabled` flags allow input, in creation order (which is
    /// also `WidgetId` order).
    pub fn focus_order(&self) -> Vec<WidgetId> {
        let mut ids: Vec<WidgetId> = self.widgets.keys().copied().collect();
        ids.sort_by_key(|id| id.0);
        ids.retain(|id| {
            let popup_takes_focus = self.window_options.get(id).is_some_and(|options| {
                options.role == WindowRole::Popup && options.focus == WindowFocusPolicy::Take
            });
            self.widgets.get(id).is_some_and(|spec| {
                (crate::focus::is_focusable(spec) || popup_takes_focus)
                    && self.focus_chain_enabled(*id)
            })
        });
        ids
    }

    /// Returns focus candidates in 2D spatial reading order (top-to-bottom, left-to-right).
    ///
    /// Unlike [`Self::focus_order`], which returns candidates in monotonic `WidgetId`
    /// creation order, `spatial_focus_order` queries layout coordinates and partitions
    /// widgets into visual row bands (using vertical tolerance threshold), sorting
    /// primary by row band and secondary by horizontal offset `x`.
    ///
    /// This ensures accessible Tab navigation strictly conforms to WCAG 2.1 reading order
    /// in auto-wrapping flex containers (`ContainerWrap::Wrap`) and multi-row forms.
    pub fn spatial_focus_order(&self) -> Vec<WidgetId> {
        let candidates = self.focus_order();
        if candidates.len() <= 1 {
            return candidates;
        }

        let mut with_pos: Vec<(WidgetId, f32, f32)> = candidates
            .into_iter()
            .map(|id| {
                if let Some(spec) = self.widgets.get(&id) {
                    if let Some((x, y)) = spec.position {
                        return (id, x as f32, y as f32);
                    }
                }
                if let Ok(rect) = self.layout_rect(id) {
                    (id, rect.x, rect.y)
                } else {
                    (id, 0.0, 0.0)
                }
            })
            .collect();

        const ROW_TOLERANCE: f32 = 12.0;
        with_pos.sort_by(|a, b| {
            let row_a = (a.2 / ROW_TOLERANCE).floor() as i32;
            let row_b = (b.2 / ROW_TOLERANCE).floor() as i32;
            if row_a != row_b {
                row_a.cmp(&row_b)
            } else {
                a.1.total_cmp(&b.1).then_with(|| a.0 .0.cmp(&b.0 .0))
            }
        });

        with_pos.into_iter().map(|(id, _, _)| id).collect()
    }

    fn focus_chain_enabled(&self, widget_id: WidgetId) -> bool {
        let mut cursor = Some(widget_id);
        while let Some(id) = cursor {
            let Some(spec) = self.widgets.get(&id) else {
                return false;
            };
            if spec.enabled == Some(false) {
                return false;
            }
            cursor = spec.parent;
        }
        true
    }

    /// Moves focus to the next focus candidate, wrapping at the end.
    ///
    /// Returns the newly focused widget, or `None` when nothing is
    /// focusable.
    pub fn focus_next(&mut self) -> GuiResult<Option<WidgetId>> {
        self.focus_step(1)
    }

    /// Moves focus to the previous focus candidate, wrapping at the start.
    pub fn focus_previous(&mut self) -> GuiResult<Option<WidgetId>> {
        self.focus_step(-1)
    }

    fn focus_step(&mut self, direction: isize) -> GuiResult<Option<WidgetId>> {
        let order = self.focus_order();
        if order.is_empty() {
            self.focused = None;
            return Ok(None);
        }
        let next = match self
            .focused
            .and_then(|current| order.iter().position(|id| *id == current))
        {
            Some(position) => {
                let len = order.len() as isize;
                let target = (position as isize + direction).rem_euclid(len) as usize;
                order[target]
            }
            None if direction >= 0 => order[0],
            None => *order.last().expect("order is not empty"),
        };
        self.focus(next)?;
        Ok(Some(next))
    }

    /// Replaces the active theme.
    ///
    /// Switches to the given theme.
    ///
    /// The resolved theme is stored on the `Ui` record only after the backend
    /// accepts it; on failure the previous theme is preserved.
    pub fn set_theme(&mut self, theme: Theme) -> GuiResult<()> {
        self.backend.set_theme(&theme)?;
        self.theme = theme;
        Ok(())
    }

    /// Switches to the built-in light or dark theme.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) -> GuiResult<()> {
        self.set_theme(Theme::for_mode(mode))
    }

    /// Returns the active theme.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Returns the active theme mode.
    pub fn theme_mode(&self) -> ThemeMode {
        self.theme.mode
    }

    /// Returns the backend's system theme detection capabilities.
    pub fn theme_capabilities(&self) -> ThemeCapabilities {
        self.backend.theme_capabilities()
    }

    /// Reports the active backend's GPU host-surface capabilities.
    pub fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        self.backend.gpu_surface_capabilities()
    }

    /// Tests a standard GPU-surface capability identifier. Unknown identifiers
    /// return `false`.
    pub fn supports_capability(&self, capability: &str) -> bool {
        self.gpu_surface_capabilities().supports(capability)
    }

    /// Selects the policy for future Vulkan canvas creations whose backend
    /// does not advertise a Vulkan surface.
    pub fn set_gpu_degradation_policy(&mut self, policy: GpuDegradationPolicy) {
        self.gpu_degradation_policy = policy;
    }

    /// Returns whether `widget_id` was created through a GPU degradation
    /// path. Unknown ids and native Vulkan canvases return `false`.
    pub fn is_gpu_degraded(&self, widget_id: WidgetId) -> bool {
        self.gpu_degraded.contains_key(&widget_id)
    }

    /// Returns the backend's display-metric capabilities.
    pub fn display_capabilities(&self) -> DisplayCapabilities {
        self.backend.display_capabilities()
    }

    /// Enumerates the connected displays.
    ///
    /// On lanes that cannot enumerate this returns the typed
    /// [`GuiError::UnsupportedCapability`]; check [`Ui::display_capabilities`]
    /// first when the app has a fallback path. DPI/monitor transitions arrive
    /// as [`UiEvent::DisplayChanged`].
    #[cfg(feature = "displays")]
    pub fn displays(&self) -> GuiResult<Vec<DisplayInfo>> {
        self.backend.displays()
    }

    /// Returns the primary display, or `None` when enumeration
    /// succeeds but reports no primary.
    #[cfg(feature = "displays")]
    pub fn primary_display(&self) -> GuiResult<Option<DisplayInfo>> {
        self.backend.primary_display()
    }

    /// Projects a pointer coordinate from the display's native pixel space
    /// into logical (96-DPI) coordinates for `widget_id`.
    ///
    /// [`Ui`] already applies this to every [`UiEvent::PointerDown`],
    /// [`UiEvent::PointerMove`], and [`UiEvent::PointerUp`] it dispatches, so
    /// app code never needs to call it for event coordinates: they arrive in
    /// the logical space this returns. It stays public for the other sources
    /// of a raw position — a drag payload, a native handle, a scripted
    /// physical coordinate — where the scaling still has to be inverted
    /// explicitly to line the value up with layout targets.
    ///
    /// It resolves the widget's display scale through
    /// [`Backend::widget_scale_factor`] and inverts the OS scaling matrix via
    /// [`crate::logical_pointer_projection`]. On lanes that report a scale of
    /// `1.0` (GTK4, Cocoa, Mock without a scaled display fixture) the
    /// projection is the identity; on a 125 % Win32 display a physical
    /// `(125, 250)` maps to logical `(100, 200)`.
    pub fn logical_pointer_projection(&self, widget_id: WidgetId, x: f32, y: f32) -> (f32, f32) {
        let scale = self.backend.widget_scale_factor(widget_id);
        crate::logical_pointer_projection(x, y, scale)
    }

    /// Returns the OS light/dark preference when the backend can detect it.
    pub fn system_theme_mode(&self) -> Option<ThemeMode> {
        self.backend.system_theme_mode()
    }

    /// Returns whether the OS high-contrast accessibility mode is active.
    pub fn system_high_contrast(&self) -> bool {
        self.backend.system_high_contrast()
    }

    /// Resolves a portable stock icon at the 96 dpi baseline.
    ///
    /// The icon's palette follows the active theme (light/dark), so callers
    /// re-resolve after [`Ui::set_theme_mode`]; see
    /// [`Ui::stock_icon_at_scale`] for DPI variants.
    pub fn stock_icon(&self, role: IconRole, size: IconSize) -> StockIcon {
        self.stock_icon_at_scale(role, size, 1)
    }

    /// Resolves a portable stock icon at an explicit DPI scale factor.
    ///
    /// `scale` models the display density (1 = 96 dpi, 2 = 200 %, …) and is
    /// clamped to `1..=4`; the raster edge is `size.pixels() * scale`.
    ///
    /// Every call re-rasterizes the glyph (there is no cache), so resolve an
    /// icon once and reuse the returned value when drawing it repeatedly.
    pub fn stock_icon_at_scale(&self, role: IconRole, size: IconSize, scale: u32) -> StockIcon {
        crate::artprov::render_stock_icon(role, size, self.theme.mode, scale)
    }

    /// Resolves an OS-native stock icon when the lane provides one.
    ///
    /// Lanes without a native mapping return the typed
    /// [`GuiError::UnsupportedCapability`]; portable art is always available
    /// through [`Ui::stock_icon`].
    pub fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        self.backend.native_stock_icon(role, size)
    }

    /// Returns the lane's native stock-art capabilities.
    pub fn art_capabilities(&self) -> ArtCapabilities {
        self.backend.art_capabilities()
    }

    /// Adds a theme override for one widget.
    ///
    /// The override is stored on the `Ui` record only after the backend accepts
    /// it, so a refusing backend never leaves a phantom override.
    pub fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.set_theme_override(widget_id, theme_override)?;
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    /// Returns the theme overrides registered for a widget.
    pub fn theme_overrides(&self, widget_id: WidgetId) -> &[ThemeOverride] {
        self.theme_overrides
            .get(&widget_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Clears all theme overrides for a widget.
    pub fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.backend.clear_theme_overrides(widget_id)?;
        self.theme_overrides.remove(&widget_id);
        Ok(())
    }

    /// Returns a cloneable handle for posting commands from worker threads.
    ///
    /// The first call creates one bounded command channel for this `Ui`
    /// (capacity [`DEFAULT_TASK_QUEUE_CAPACITY`]) wired to the backend's wake
    /// hook; later calls return clones of the same handle. See the
    /// [`crate::async_ui`] module docs for the worker/UI-thread contract.
    #[cfg(feature = "async")]
    pub fn task_proxy(&mut self) -> UiProxy {
        if self.task_channel.is_none() {
            let (proxy, receiver) =
                UiProxy::new(self.backend.wake_handle(), DEFAULT_TASK_QUEUE_CAPACITY);
            self.task_channel = Some((proxy, receiver));
        }
        self.task_channel
            .as_ref()
            .map(|(proxy, _)| proxy.clone())
            .expect("task channel initialized above")
    }

    /// Tears the `Ui` down explicitly and returns how many queued
    /// background-task commands were discarded unapplied.
    ///
    /// Dropping a `Ui` (or [`Ui::into_backend`]) has the same effect — `Ui`
    /// deliberately has no `Drop` impl so `into_backend` can move the backend
    /// out; the channel receiver drops with it (see the drop contract in
    /// [`crate::async_ui`]): the command channel closes, every
    /// [`UiProxy`] clone then reports [`crate::TaskSendError::Closed`], and
    /// commands still queued are discarded without being applied. Call
    /// `shutdown` after the final [`Ui::drain_task_commands`] when you need
    /// to know whether any worker commit was lost.
    #[cfg(feature = "async")]
    pub fn shutdown(mut self) -> usize {
        self.discard_pending_tasks()
    }

    #[cfg(feature = "async")]
    fn discard_pending_tasks(&mut self) -> usize {
        let mut discarded = 0;
        if let Some((_, receiver)) = self.task_channel.take() {
            while receiver.try_recv().is_ok() {
                discarded += 1;
            }
        }
        self.task_callbacks.clear();
        self.task_handles.clear();
        self.task_completions = None;
        discarded
    }

    /// Applies queued background-task commands in FIFO order.
    ///
    /// Widget commands go through the same `set_*` paths as direct calls, so
    /// shared specs and native widgets stay in sync; a command for a removed
    /// widget is rejected instead of panicking and emits a
    /// [`TaskEvent::Aborted`] dead-letter notification, so a teardown race
    /// can never swallow a worker's commit silently. Lifecycle
    /// commands queue `UiEvent::Task` notifications for the next `wait_event`
    /// / `poll_event` call. The event functions call this automatically; call
    /// it directly before screenshots or assertions.
    #[cfg(feature = "async")]
    pub fn drain_task_commands(&mut self) -> TaskDrainReport {
        let mut report = TaskDrainReport::default();

        let mut queued = Vec::new();
        if let Some((_, receiver)) = &self.task_channel {
            while let Ok(command) = receiver.try_recv() {
                queued.push(command);
            }
        }

        for command in queued {
            match &command {
                TaskCommand::SetText { widget_id, text } => {
                    let result = self.set_text(*widget_id, text);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetValue { widget_id, value } => {
                    let result = self.set_value(*widget_id, *value);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetChecked { widget_id, checked } => {
                    let result = self.set_checked(*widget_id, *checked);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetEnabled { widget_id, enabled } => {
                    let result = self.set_enabled(*widget_id, *enabled);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetVisible { widget_id, visible } => {
                    let result = self.set_visible(*widget_id, *visible);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetDataListItems { widget_id, items } => {
                    let result = self.set_data_list_items(*widget_id, items);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::SetDataGridRows { widget_id, rows } => {
                    let result = self.set_data_grid_rows(*widget_id, rows);
                    self.note_task_outcome(&command, result, &mut report);
                }
                TaskCommand::Progress { task, value } => {
                    self.pending_events
                        .push_back(UiEvent::Task(TaskEvent::Progress {
                            task: *task,
                            value: *value,
                        }));
                    report.applied += 1;
                }
                TaskCommand::Finished { task } => {
                    self.pending_events
                        .push_back(UiEvent::Task(TaskEvent::Finished { task: *task }));
                    report.applied += 1;
                }
                TaskCommand::Failed { task, message } => {
                    self.pending_events
                        .push_back(UiEvent::Task(TaskEvent::Failed {
                            task: *task,
                            message: message.clone(),
                        }));
                    report.applied += 1;
                }
            }
        }

        self.drain_task_callbacks();

        report
    }

    /// Drains and invokes any pending typed task completion callbacks.
    #[cfg(feature = "async")]
    pub fn drain_task_callbacks(&mut self) {
        let mut completed = Vec::new();
        if let Some((_, rx)) = &self.task_completions {
            while let Ok(item) = rx.try_recv() {
                completed.push(item);
            }
        }

        for (task_id, payload) in completed {
            if let Some(handle) = self.task_handles.remove(&task_id) {
                handle.mark_finished();
            }
            if let Some(callback) = self.task_callbacks.remove(&task_id) {
                let _ = callback(self, payload);
            }
        }
    }

    /// Spawns a background worker thread and delivers its typed return value to
    /// `callback` on the UI thread when complete.
    ///
    /// This pattern mimics Tauri's `invoke()`, eliminating manual `TaskId`
    /// maps and custom task events. If the task is cancelled via [`crate::async_ui::TaskHandle::cancel`],
    /// the completion callback is skipped.
    /// Attempts to spawn a background worker thread and deliver its typed return value
    /// to `callback` on the UI thread when complete.
    ///
    /// If thread creation fails (e.g. OS thread resource exhaustion), returns
    /// `GuiError::ResourceExhausted` and cleans up task bookkeeping.
    ///
    /// If `worker` panics, the panic is caught and isolated: `callback` is safely dropped
    /// without executing, the `TaskHandle` is marked finished, and `UiEvent::Task(TaskEvent::Failed)`
    /// is dispatched on the UI thread, preventing permanent callback or memory leaks.
    #[cfg(feature = "async")]
    pub fn try_spawn_task_with_callback<T, W, C>(
        &mut self,
        worker: W,
        callback: C,
    ) -> GuiResult<crate::async_ui::TaskHandle>
    where
        T: Send + 'static,
        W: FnOnce(crate::async_ui::TaskToken) -> T + Send + 'static,
        C: FnOnce(&mut Ui<B>, T) -> GuiResult<()> + 'static,
    {
        let token = self.task_proxy().start_task();
        let task_id = token.id();

        if self.task_completions.is_none() {
            self.task_completions = Some(std::sync::mpsc::channel());
        }
        let sender = self.task_completions.as_ref().unwrap().0.clone();
        let wake = self.backend.wake_handle();

        let token_for_worker = token.clone();
        let token_for_check = token.clone();

        self.task_callbacks.insert(
            task_id,
            Box::new(
                move |ui: &mut Ui<B>, boxed: Box<dyn std::any::Any + Send>| {
                    if token_for_check.is_cancelled() {
                        return Ok(());
                    }
                    if let Ok(res) = boxed.downcast::<Result<T, String>>() {
                        match *res {
                            Ok(val) => callback(ui, val),
                            Err(panic_msg) => {
                                ui.pending_events.push_back(UiEvent::Task(
                                    crate::async_ui::TaskEvent::Failed {
                                        task: task_id,
                                        message: format!("worker panicked: {panic_msg}"),
                                    },
                                ));
                                Ok(())
                            }
                        }
                    } else {
                        Ok(())
                    }
                },
            ),
        );

        let handle = crate::async_ui::TaskHandle::new(token);
        self.task_handles.insert(task_id, handle.clone());

        let spawn_res = std::thread::Builder::new()
            .name(format!("task-{}", task_id.0))
            .spawn(move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                    worker(token_for_worker)
                }));
                let payload: Box<dyn std::any::Any + Send> = match outcome {
                    Ok(val) => Box::new(Ok::<T, String>(val)),
                    Err(panic_err) => {
                        let msg = if let Some(s) = panic_err.downcast_ref::<&str>() {
                            s.to_string()
                        } else if let Some(s) = panic_err.downcast_ref::<String>() {
                            s.clone()
                        } else {
                            "worker panicked with unknown payload".to_string()
                        };
                        Box::new(Err::<T, String>(msg))
                    }
                };
                let _ = sender.send((task_id, payload));
                if let Some(wake) = wake {
                    wake();
                }
            });

        if let Err(_err) = spawn_res {
            self.task_callbacks.remove(&task_id);
            self.task_handles.remove(&task_id);
            return Err(GuiError::ResourceExhausted {
                operation: "spawn_task_with_callback thread creation",
                code: None,
            });
        }

        Ok(handle)
    }

    /// Spawns a background worker thread and delivers its typed return value to
    /// `callback` on the UI thread when complete.
    ///
    /// This pattern mimics Tauri's `invoke()`, eliminating manual `TaskId`
    /// maps and custom task events. If the task is cancelled via [`crate::async_ui::TaskHandle::cancel`],
    /// the completion callback is skipped.
    ///
    /// If the worker panics, the panic is caught and isolated: the callback is dropped without
    /// executing, the handle is marked finished, and a `TaskEvent::Failed` is dispatched.
    #[cfg(feature = "async")]
    pub fn spawn_task_with_callback<T, W, C>(
        &mut self,
        worker: W,
        callback: C,
    ) -> crate::async_ui::TaskHandle
    where
        T: Send + 'static,
        W: FnOnce(crate::async_ui::TaskToken) -> T + Send + 'static,
        C: FnOnce(&mut Ui<B>, T) -> GuiResult<()> + 'static,
    {
        self.try_spawn_task_with_callback(worker, callback)
            .expect("spawn_task_with_callback failed to spawn thread")
    }

    /// Records one command's outcome, emitting the dead-letter event for
    /// widget commands that did not apply: counting them
    /// in `rejected` alone hid teardown races from applications.
    #[cfg(feature = "async")]
    fn note_task_outcome(
        &mut self,
        command: &TaskCommand,
        result: GuiResult<()>,
        report: &mut TaskDrainReport,
    ) {
        match result {
            Ok(()) => report.applied += 1,
            Err(error) => {
                report.rejected += 1;
                if let Some((widget_id, kind)) = command.widget_target() {
                    let reason = if self.widgets.contains_key(&widget_id) {
                        TaskAbortReason::Refused(error)
                    } else {
                        TaskAbortReason::WidgetRemoved
                    };
                    self.pending_events
                        .push_back(UiEvent::Task(TaskEvent::Aborted {
                            widget_id,
                            command: kind,
                            reason,
                        }));
                }
            }
        }
    }

    /// Blocks until the next UI event arrives, without busy-looping.
    ///
    /// Queued background-task commands are applied first (FIFO); their
    /// lifecycle notifications are returned before backend events whenever
    /// both are ready. The internal `TasksPending` wake marker is consumed
    /// here and never surfaces to application code.
    pub fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            #[cfg(feature = "async")]
            self.drain_task_commands();
            self.flush_layout_roots();
            if let Some(event) = self.pending_events.pop_front() {
                if let Some(event) = self.translate_motion_event(event)? {
                    let event = self.project_pointer(event);
                    self.pre_dispatch(&event);
                    return Ok(event);
                }
                continue;
            }

            let event = self.backend.wait_event()?;
            if matches!(event, UiEvent::TasksPending) {
                continue;
            }

            // Commands posted while we were blocked outrank the event we
            // just observed: return their notifications first and keep the
            // backend event queued for the next call.
            #[cfg(feature = "async")]
            self.drain_task_commands();
            if let Some(task_event) = self.pending_events.pop_front() {
                self.pending_events.push_back(event);
                let task_event = self.project_pointer(task_event);
                self.pre_dispatch(&task_event);
                return Ok(task_event);
            }
            if let Some(event) = self.translate_motion_event(event)? {
                let event = self.project_pointer(event);
                self.pre_dispatch(&event);
                return Ok(event);
            }
        }
    }

    /// Polls one event, applying queued background-task commands first.
    ///
    /// Returns `None` when neither task notifications nor backend events are
    /// pending. The internal `TasksPending` wake marker is consumed here.
    pub fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        loop {
            #[cfg(feature = "async")]
            self.drain_task_commands();
            self.flush_layout_roots();
            if let Some(event) = self.pending_events.pop_front() {
                if let Some(event) = self.translate_motion_event(event)? {
                    let event = self.project_pointer(event);
                    self.pre_dispatch(&event);
                    return Ok(Some(event));
                }
                continue;
            }

            match self.backend.poll_event()? {
                Some(UiEvent::TasksPending) => continue,
                Some(event) => {
                    if let Some(event) = self.translate_motion_event(event)? {
                        let event = self.project_pointer(event);
                        self.pre_dispatch(&event);
                        return Ok(Some(event));
                    }
                }
                None => return Ok(None),
            }
        }
    }

    fn translate_motion_event(&mut self, event: UiEvent) -> GuiResult<Option<UiEvent>> {
        let UiEvent::TimerFired {
            timer,
            elapsed,
            missed,
        } = event
        else {
            return Ok(Some(event));
        };
        let Some(motion) = self.motion_timers.get(&timer).copied() else {
            return Ok(Some(UiEvent::TimerFired {
                timer,
                elapsed,
                missed,
            }));
        };
        let Some(active) = self.motions.get(&motion).copied() else {
            self.motion_timers.remove(&timer);
            return Ok(None);
        };

        let finished = elapsed >= active.spec.duration;
        let progress = if finished {
            1.0
        } else {
            let ratio = elapsed.as_secs_f64() / active.spec.duration.as_secs_f64();
            (ratio as f32).min(f32::from_bits(1.0_f32.to_bits() - 1))
        };

        if finished {
            self.backend.cancel_timer(timer)?;
            self.motions.remove(&motion);
            self.motion_timers.remove(&timer);
            self.pending_events.push_front(UiEvent::MotionFinished {
                motion,
                widget_id: active.widget_id,
            });
        }

        Ok(Some(UiEvent::MotionTicked {
            motion,
            widget_id: active.widget_id,
            progress,
        }))
    }

    fn purge_motion_events(&mut self, motion: MotionId, timer: TimerId) {
        self.pending_events.retain(|event| match event {
            UiEvent::TimerFired { timer: queued, .. } => *queued != timer,
            UiEvent::MotionTicked { motion: queued, .. }
            | UiEvent::MotionFinished { motion: queued, .. } => *queued != motion,
            _ => true,
        });
    }

    fn remove_widget_motions(&mut self, widget_id: WidgetId) {
        let removed: Vec<_> = self
            .motions
            .iter()
            .filter_map(|(motion, active)| {
                (active.widget_id == widget_id).then_some((*motion, active.timer))
            })
            .collect();
        for (motion, timer) in &removed {
            self.motions.remove(motion);
            self.motion_timers.remove(timer);
        }
        self.pending_events.retain(|event| match event {
            UiEvent::TimerFired { timer, .. } => !removed.iter().any(|(_, queued)| queued == timer),
            UiEvent::MotionTicked {
                widget_id: queued, ..
            }
            | UiEvent::MotionFinished {
                widget_id: queued, ..
            } => *queued != widget_id,
            _ => true,
        });
    }

    /// Projects a pointer event's coordinates onto the logical (96-DPI) space
    /// every app hit-tests against.
    ///
    /// Applied once per event, on the single path out of `Ui` — every
    /// `wait_event`/`poll_event` return and therefore every dispatch API and
    /// runner. Non-pointer events pass through untouched. See
    /// [`UiEvent::PointerDown`] for the contract and
    /// [`Self::logical_pointer_projection`] for the conversion itself.
    fn project_pointer(&mut self, mut event: UiEvent) -> UiEvent {
        if let UiEvent::PopupDismissed { widget_id, .. } = &event {
            self.hidden_widgets.insert(*widget_id);
        }
        match &mut event {
            UiEvent::PointerDown {
                widget_id, x, y, ..
            }
            | UiEvent::PointerMove { widget_id, x, y }
            | UiEvent::PointerUp {
                widget_id, x, y, ..
            }
            | UiEvent::PointerScroll {
                widget_id, x, y, ..
            } => self.project_axes(*widget_id, x, y),
            _ => {}
        }
        event
    }

    /// Projects one pointer position onto the logical space.
    fn project_axes(&self, widget_id: WidgetId, x: &mut f32, y: &mut f32) {
        let (logical_x, logical_y) = self.logical_pointer_projection(widget_id, *x, *y);
        *x = logical_x;
        *y = logical_y;
    }

    /// Drains queued events, running registered callbacks and invoking `handler`.
    ///
    /// Returns the number of dispatched events.
    pub fn dispatch_events<F>(&mut self, mut handler: F) -> GuiResult<usize>
    where
        F: FnMut(UiEvent),
    {
        let mut dispatched = 0;
        while let Some(event) = self.poll_event()? {
            self.dispatch_event(event, &mut handler);
            dispatched += 1;
        }
        Ok(dispatched)
    }

    /// Drains queued events, running registered callbacks and invoking
    /// `handler` with `&mut Ui` so it can mutate widgets inline.
    ///
    /// Returns the number of dispatched events. Each event gets the same
    /// pre-handler treatment as [`Self::dispatch_events`] — layout-root
    /// recompute, focus bookkeeping, then the callbacks registered through
    /// `Ui::on_*` — and only then `handler` runs. Returning
    /// [`LoopFlow::Exit`] stops the drain early; events produced by the
    /// handler are queued, never dropped, and are delivered in the same
    /// drain (see [`Self::run_until_closed_with`] for the ordering and
    /// reentrancy rules).
    pub fn dispatch_events_with<F>(&mut self, mut handler: F) -> GuiResult<usize>
    where
        F: FnMut(&mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        let mut dispatched = 0;
        while let Some(event) = self.poll_event()? {
            dispatched += 1;
            if handler(self, event)? == LoopFlow::Exit {
                break;
            }
        }
        Ok(dispatched)
    }

    /// Runs the application event loop until a `WindowClosed` event arrives.
    ///
    /// Blocks efficiently (no 16 ms sleep loop): `wait_event` parks the
    /// backend until an event is ready. Each event gets the same treatment
    /// as in [`Self::dispatch_events`] — layout-root recompute, registered
    /// callbacks, then `handler`.
    pub fn run_until_closed<F>(&mut self, mut handler: F) -> GuiResult<()>
    where
        F: FnMut(UiEvent),
    {
        loop {
            let event = self.wait_event()?;
            let closed = matches!(event, UiEvent::WindowClosed { .. });
            self.dispatch_event(event, &mut handler);
            if closed {
                return Ok(());
            }
        }
    }

    /// Runs the application event loop until a `WindowClosed` event arrives,
    /// handing `handler` both the UI and the event so it can mutate widgets
    /// inline.
    ///
    /// Blocks efficiently (no poll loop): `wait_event` parks the backend
    /// until an event is ready. Each event gets the same pre-handler
    /// treatment as [`Self::dispatch_events`] — layout-root recompute, focus
    /// bookkeeping, then the callbacks registered through `Ui::on_*` — and
    /// only then `handler` runs with `&mut Ui`. Returning
    /// [`LoopFlow::Exit`] stops the loop early; `WindowClosed` always stops
    /// it after the handler has seen the event.
    ///
    /// # Reentrancy and ordering
    ///
    /// - A handler may call any `Ui` API; re-entering this runner or
    ///   [`Self::dispatch_events_with`] is prevented at compile time by the
    ///   `&mut Ui` borrow.
    /// - Registered callbacks run before the handler for the same event,
    ///   exactly like [`Self::dispatch_events`].
    /// - Events produced by a handler (for example `Ui::activate` on the
    ///   Mock backend) are queued, never dropped, and are delivered on
    ///   subsequent iterations; a handler that unconditionally produces
    ///   events keeps the loop busy, so guards belong in app code.
    pub fn run_until_closed_with<F>(&mut self, mut handler: F) -> GuiResult<()>
    where
        F: FnMut(&mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        loop {
            let event = self.wait_event()?;
            let closed = matches!(event, UiEvent::WindowClosed { .. });
            let flow = handler(self, event)?;
            if closed || flow == LoopFlow::Exit {
                return Ok(());
            }
        }
    }

    /// Runs the application event loop until it closes, with an optional
    /// autoclose budget.
    ///
    /// `budget == None` is exactly [`Self::run_until_closed`]: the loop parks
    /// in `wait_event` with no polling and returns once a
    /// [`UiEvent::WindowClosed`] arrives. With `Some(budget)` the loop polls
    /// ([`Self::poll_event`] plus a [`crate::autoclose::BOUNDED_POLL_INTERVAL`]
    /// sleep) and returns as soon as one of three things happens: the window
    /// closed, the handler answered [`LoopFlow::Exit`], or the budget elapsed
    /// — see [`RunStop`] for which.
    ///
    /// This is the library half of the `NATIVE_GUI_<APP>_AUTOCLOSE_MS` contract the
    /// example-level hook established: an unattended capture run must
    /// end by itself, because the runner's `TERM` can only ever be reported as
    /// a hang. The budget itself is resolved by
    /// [`crate::autoclose::from_env`], which the `native-gui` facade's `app::run`
    /// calls for you.
    ///
    /// # Ordering
    ///
    /// The same pre-handler treatment as [`Self::dispatch_events`] applies
    /// (layout-root recompute, focus bookkeeping, then the callbacks
    /// registered through `Ui::on_*`), and events produced by the handler are
    /// queued rather than dropped — except that a stop leaves anything still
    /// queued undelivered, exactly like [`Self::run_until_closed`].
    pub fn run_bounded<F>(&mut self, budget: Option<Duration>, mut handler: F) -> GuiResult<RunStop>
    where
        F: FnMut(UiEvent),
    {
        self.run_bounded_with(budget, |_ui, event| {
            handler(event);
            Ok(LoopFlow::Continue)
        })
    }

    /// [`Self::run_until_closed_with`], bounded by an optional autoclose
    /// budget.
    ///
    /// Drop-in for the `&mut Ui` runner: without a budget it forwards to
    /// [`Self::run_until_closed_with`] unchanged, so the blocking,
    /// callback-first semantics stay the library's. With a budget it drives
    /// the public [`Self::dispatch_events_with`] pump and stops on the first
    /// of a [`UiEvent::WindowClosed`], a [`LoopFlow::Exit`] from the handler,
    /// or the elapsed budget, reporting which through [`RunStop`].
    pub fn run_bounded_with<F>(
        &mut self,
        budget: Option<Duration>,
        mut handler: F,
    ) -> GuiResult<RunStop>
    where
        F: FnMut(&mut Ui<B>, UiEvent) -> GuiResult<LoopFlow>,
    {
        let Some(budget) = budget else {
            self.run_until_closed_with(handler)?;
            return Ok(RunStop::WindowClosed);
        };

        let started = Instant::now();
        loop {
            let mut stop = None;
            self.dispatch_events_with(|ui, event| {
                let closed = matches!(event, UiEvent::WindowClosed { .. });
                let flow = handler(ui, event)?;
                if closed {
                    stop = Some(RunStop::WindowClosed);
                } else if flow == LoopFlow::Exit {
                    stop = Some(RunStop::Exit);
                }
                if stop.is_some() {
                    return Ok(LoopFlow::Exit);
                }
                Ok(LoopFlow::Continue)
            })?;

            if let Some(stop) = stop {
                return Ok(stop);
            }
            if started.elapsed() >= budget {
                return Ok(RunStop::TimedOut);
            }
            std::thread::sleep(crate::autoclose::BOUNDED_POLL_INTERVAL);
        }
    }

    /// Runs the application event loop with typed message routing.
    ///
    /// Each event is translated through `routes` (ignore-by-default); when a
    /// route matches, `handler` receives the typed message with `&mut Ui`.
    /// Registered `Ui::on_*` callbacks still run first, exactly like
    /// [`Self::run_until_closed_with`]. The loop ends after the handler sees
    /// a `WindowClosed` event, or early when the handler returns
    /// [`LoopFlow::Exit`].
    #[cfg(feature = "routes")]
    pub fn run_routed<M, F>(&mut self, routes: &Routes<M>, mut handler: F) -> GuiResult<()>
    where
        M: Clone + 'static,
        F: FnMut(&mut Ui<B>, M) -> GuiResult<LoopFlow>,
    {
        self.run_until_closed_with(|ui, event| match routes.translate(&event) {
            Some(message) => handler(ui, message),
            None => Ok(LoopFlow::Continue),
        })
    }

    /// Drains queued events with typed message routing.
    ///
    /// Like [`Self::dispatch_events_with`], but each event is translated
    /// through `routes` first. Returns the number of dispatched events
    /// (routed or ignored).
    #[cfg(feature = "routes")]
    pub fn dispatch_routed<M, F>(&mut self, routes: &Routes<M>, mut handler: F) -> GuiResult<usize>
    where
        M: Clone + 'static,
        F: FnMut(&mut Ui<B>, M) -> GuiResult<LoopFlow>,
    {
        self.dispatch_events_with(|ui, event| match routes.translate(&event) {
            Some(message) => handler(ui, message),
            None => Ok(LoopFlow::Continue),
        })
    }

    fn dispatch_event<F>(&mut self, event: UiEvent, handler: &mut F)
    where
        F: FnMut(UiEvent),
    {
        handler(event);
    }

    /// Work shared by every dispatch path: layout recompute for layout
    /// roots, focus bookkeeping, and registered callbacks.
    pub fn pre_dispatch(&mut self, event: &UiEvent) {
        if let UiEvent::WindowResized {
            widget_id,
            width,
            height,
        } = event
        {
            if self.layout_roots.contains(widget_id) {
                if let Some(compute) = self.auto_layout_fn {
                    let _ = compute(self, *widget_id, *width as f32, *height as f32);
                }
            }
        }
        if let UiEvent::FocusChanged { widget_id, focused } = event {
            if *focused {
                self.focused = Some(*widget_id);
            } else if self.focused == Some(*widget_id) {
                self.focused = None;
            }
        }
        #[cfg(feature = "widgets-pickers")]
        if let UiEvent::ColorSelected {
            widget_id,
            color: Some(color),
        } = event
        {
            if let Some(spec) = self.widgets.get_mut(widget_id) {
                if spec.kind == WidgetKind::ColorDialog {
                    spec.color_dialog_data
                        .get_or_insert_with(|| ColorDialogData::new(*color))
                        .remember_accepted(*color);
                }
            }
        }
        #[cfg(feature = "widgets-pickers")]
        if let UiEvent::FontSelected {
            widget_id,
            selection: Some((descriptor, effects)),
        } = event
        {
            if let Some(spec) = self.widgets.get_mut(widget_id) {
                if spec.kind == WidgetKind::FontDialog {
                    let data = spec
                        .font_dialog_data
                        .get_or_insert_with(|| FontDialogData::new(descriptor.clone()));
                    data.effects = *effects;
                    // The shared clamp keeps the stored preference inside the
                    // configured range even if a lane returns an unclamped
                    // descriptor.
                    let size = data.clamp_size(descriptor.size_pt);
                    data.initial = FontDescriptor {
                        size_pt: size,
                        ..descriptor.clone()
                    };
                }
            }
        }
        self.mirror_user_value(event);
        if let UiEvent::ToolToggled {
            widget_id,
            tool_id,
            checked,
        } = event
        {
            // User toggles arrive from the native control (or the Mock
            // injector); mirroring the reported state means the shared model
            // never fights the user's last action, so a later
            // `set_tool_state` only reports real differences.
            if let Some(spec) = self.widgets.get_mut(widget_id) {
                if spec.kind == WidgetKind::Toolbar {
                    if let Some(tool) = toolbar::find_tool_mut(&mut spec.toolbar_items, *tool_id) {
                        tool.checked = *checked;
                    }
                }
            }
        }
        #[cfg(feature = "widgets-text")]
        if let UiEvent::LinkActivated { widget_id, url } = event {
            if self
                .widgets
                .get(widget_id)
                .is_some_and(|spec| spec.link_auto_open)
            {
                let target = if url.is_empty() {
                    self.widgets
                        .get(widget_id)
                        .and_then(|spec| spec.link_url.as_deref())
                } else {
                    Some(url.as_str())
                };
                if let Some(target_url) = target {
                    let _ = self.open_external_url(target_url);
                }
            }
        }
        #[cfg(feature = "property-grid")]
        self.observe_property_grid_event(event);
        #[cfg(feature = "styled-text")]
        self.observe_styled_text_event(event);
        #[cfg(feature = "webview")]
        self.observe_webview_event(event);
        self.dispatch_registered_callbacks(event);
    }

    /// Queues an event produced by the shared layer; it is delivered before
    /// the next backend event.
    #[cfg(any(feature = "property-grid", feature = "styled-text"))]
    pub(crate) fn queue_event(&mut self, event: UiEvent) {
        self.pending_events.push_back(event);
    }

    /// Observes an event for the UI's internal bookkeeping.
    pub fn observe_event(&mut self, event: &UiEvent) {
        self.pre_dispatch(event);
    }

    /// Mirrors values the *user* changed into the shared spec, so the live
    /// getters ([`Self::text`], [`Self::is_checked`],
    /// [`Self::selected_index`], [`Self::value`], [`Self::date_value`]) report
    /// what the native control shows rather than the last programmatic write.
    fn mirror_user_value(&mut self, event: &UiEvent) {
        match event {
            UiEvent::TextChanged { widget_id, text }
            | UiEvent::TextSubmitted { widget_id, text } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    #[cfg(feature = "widgets-text")]
                    let is_text_input = matches!(
                        spec.kind,
                        WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
                    );
                    #[cfg(not(feature = "widgets-text"))]
                    let is_text_input = false;
                    if is_text_input {
                        spec.text = Some(text.clone());
                    }
                }
            }
            UiEvent::Toggled { widget_id, checked } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    if spec.ensure_property(WidgetProperty::Checked).is_ok() {
                        spec.checked = Some(*checked);
                    }
                }
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } => {
                let mirrored = match self.widgets.get_mut(widget_id) {
                    Some(spec) if spec.ensure_property(WidgetProperty::SelectedIndex).is_ok() => {
                        spec.selected_index = *index;
                        true
                    }
                    _ => false,
                };
                if mirrored {
                    if let Some(index) = index {
                        self.record_keyed_selection(*widget_id, &[*index]);
                    }
                }
            }
            UiEvent::MultiSelectionChanged { widget_id, indices } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    if spec
                        .ensure_property(WidgetProperty::SelectedIndices)
                        .is_ok()
                    {
                        spec.selected_indices = indices.clone();
                    }
                }
            }
            UiEvent::ValueChanged { widget_id, value } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    if spec.ensure_property(WidgetProperty::Value).is_ok() {
                        spec.value = Some(*value);
                    }
                }
            }
            UiEvent::DateChanged {
                widget_id,
                iso_date,
            } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    spec.date_value = Some(iso_date.clone());
                }
            }
            _ => {}
        }
    }

    /// The live text of a widget: the user's latest edit for text controls
    /// (mirrored from `TextChanged`/`TextSubmitted` during dispatch), else
    /// the last value written with [`Self::set_text`] or at creation.
    ///
    /// Returns `""` for a widget that never had text.
    pub fn text(&self, widget_id: WidgetId) -> GuiResult<&str> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        Ok(spec.text.as_deref().unwrap_or(""))
    }

    /// The live checked state of a check-capable widget (`Checkbox`,
    /// `RadioButton`, …), kept in sync with user `Toggled` events.
    ///
    /// Returns `false` when the state was never set or reported.
    pub fn is_checked(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::Checked)?;
        Ok(spec.checked.unwrap_or(false))
    }

    /// The live selected index of a selection widget (`ComboBox`,
    /// `ListView`, `DataList`, `Tabs`, …), kept in sync with user
    /// `SelectionChanged` events. `None` means nothing is selected.
    pub fn selected_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::SelectedIndex)?;
        Ok(spec.selected_index)
    }

    /// The live selected indices of a multi-selection widget, kept in sync
    /// with user `MultiSelectionChanged` events.
    pub fn selected_indices(&self, widget_id: WidgetId) -> GuiResult<&[usize]> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::SelectedIndices)?;
        Ok(&spec.selected_indices)
    }

    /// The live numeric value of a range widget (`Slider`, `SpinBox`,
    /// `ProgressBar`), kept in sync with user `ValueChanged` events.
    pub fn value(&self, widget_id: WidgetId) -> GuiResult<Option<i32>> {
        let spec = self.widget_spec(widget_id)?;
        spec.ensure_property(WidgetProperty::Value)?;
        Ok(spec.value)
    }

    /// The live ISO date of a date widget, kept in sync with user
    /// `DateChanged` events.
    pub fn date_value(&self, widget_id: WidgetId) -> GuiResult<Option<&str>> {
        let spec = self.widget_spec(widget_id)?;
        Ok(spec.date_value.as_deref())
    }

    /// Registers a callback triggered when the given window closes.
    pub fn on_window_close<F>(&mut self, window_id: WidgetId, callback: F) -> GuiResult<()>
    where
        F: FnMut() + 'static,
    {
        self.ensure_window(window_id, WidgetProperty::WindowCallback)?;
        self.on_window_close
            .entry(window_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    /// Registers a callback triggered when the given window is resized.
    pub fn on_window_resize<F>(&mut self, window_id: WidgetId, callback: F) -> GuiResult<()>
    where
        F: FnMut(i32, i32) + 'static,
    {
        self.ensure_window(window_id, WidgetProperty::WindowCallback)?;
        self.on_window_resize
            .entry(window_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    /// Registers a window whose declarative layout is kept in sync with the
    /// native window automatically.
    ///
    /// Whenever `dispatch_events` sees a `UiEvent::WindowResized` for
    /// `window_id`, `compute_layout` runs with the new dimensions before
    /// user handlers. App code no longer needs manual resize plumbing to
    /// keep computed layouts correct.
    ///
    /// Multiple windows can be registered simultaneously. Calling
    /// `set_layout_root` adds `window_id` to the registered layout roots.
    pub fn set_layout_root(&mut self, window_id: WidgetId) -> GuiResult<()> {
        self.add_layout_root(window_id)
    }

    /// Adds a window to the set of registered layout roots.
    ///
    /// Secondary windows and dialogs can be added so they also automatically
    /// recompute layout on resize without clobbering other windows.
    pub fn add_layout_root(&mut self, window_id: WidgetId) -> GuiResult<()> {
        self.ensure_window(window_id, WidgetProperty::LayoutRoot)?;
        self.enable_auto_layout();
        self.layout_roots.insert(window_id);
        if let Some((w, h)) = self.widgets.get(&window_id).and_then(|spec| spec.size) {
            self.layout_root_sizes
                .insert(window_id, (w as f32, h as f32));
            self.invalidate_layout(window_id);
        }
        Ok(())
    }

    /// Returns whether any layout roots have pending layout invalidations.
    pub fn has_dirty_layout(&self) -> bool {
        !self.layout_dirty.is_empty()
    }

    /// Returns whether `widget_id` is in the pending layout invalidation schedule.
    pub fn is_layout_dirty(&self, widget_id: WidgetId) -> bool {
        self.layout_dirty.contains(&widget_id)
    }

    /// Re-runs layout for every layout root that has pending invalidations.
    ///
    /// Called before each event poll/wait, so widgets shown, hidden,
    /// re-sized or re-attached since the last pass - inside a handler or
    /// after `dispatch_events` returned - are laid out at the root's last
    /// known size instead of waiting for the next window resize. Free when
    /// nothing is scheduled; roots that were never laid out are skipped.
    pub fn flush_layout_roots(&mut self) {
        let Some(compute) = self.auto_layout_fn else {
            return;
        };
        if self.layout_dirty.is_empty() {
            return;
        }
        let pending: Vec<(WidgetId, (f32, f32))> = self
            .layout_root_sizes
            .iter()
            .filter(|(root, _)| self.layout_roots.contains(root))
            .filter(|(root, _)| {
                self.layout_dirty
                    .iter()
                    .any(|widget_id| self.chain_reaches_root(*widget_id, **root))
            })
            .map(|(root, size)| (*root, *size))
            .collect();
        for (root, (width, height)) in pending {
            let _ = compute(self, root, width, height);
        }
    }

    /// Synchronously runs a layout pass on any layout roots with pending invalidations.
    ///
    /// Equivalent to [`Self::flush_layout_roots`].
    pub fn compute_layout_if_dirty(&mut self) {
        self.flush_layout_roots();
    }

    /// Removes a window from the set of registered layout roots.
    /// Returns `true` if the window was registered.
    pub fn remove_layout_root(&mut self, window_id: WidgetId) -> bool {
        self.layout_roots.remove(&window_id)
    }

    /// Returns `true` if the given window is currently a registered layout root.
    pub fn is_layout_root(&self, window_id: WidgetId) -> bool {
        self.layout_roots.contains(&window_id)
    }

    /// Returns the set of currently registered layout roots.
    pub fn layout_roots(&self) -> &HashSet<WidgetId> {
        &self.layout_roots
    }

    /// Registers a callback triggered when a menu item is selected.
    pub fn on_menu_item_selected<F>(&mut self, item_id: MenuItemId, callback: F) -> GuiResult<()>
    where
        F: FnMut() + 'static,
    {
        if !self.menu_item_to_menu.contains_key(&item_id) {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }

        self.on_menu_item_selected
            .entry(item_id)
            .or_default()
            .push(Box::new(callback));
        Ok(())
    }

    /// Native string APIs truncate at the first NUL. Reject before the spec
    /// or a backend buffer is built so the stored text cannot diverge from
    /// the control.
    fn reject_embedded_nul(text: &str) -> GuiResult<()> {
        if text.contains('\0') {
            Err(GuiError::Backend(
                "text cannot contain an embedded NUL".to_owned(),
            ))
        } else {
            Ok(())
        }
    }

    /// Looks up a widget by id, returning the shared typed error when missing.
    pub(crate) fn widget_spec(&self, widget_id: WidgetId) -> GuiResult<&WidgetSpec> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    /// Looks a widget up mutably and rejects `property` when its kind is
    /// outside the row's applicability.
    ///
    /// This is the shared entry point for every kind guard in `Ui`: the
    /// allowed kinds live in [`WidgetProperty::applicable_kinds`], never in
    /// the setter body.
    fn require_property(
        &mut self,
        widget_id: WidgetId,
        property: WidgetProperty,
    ) -> GuiResult<&mut WidgetSpec> {
        let spec = self
            .widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.ensure_property(property)?;
        Ok(spec)
    }

    /// Validates that `widget_id` is a window.
    fn ensure_window(&self, widget_id: WidgetId, property: WidgetProperty) -> GuiResult<()> {
        self.widget_spec(widget_id)?.ensure_property(property)
    }

    fn dispatch_registered_callbacks(&mut self, event: &UiEvent) {
        match event {
            UiEvent::WindowClosed { widget_id } => {
                if let Some(callbacks) = self.on_window_close.get_mut(widget_id) {
                    for callback in callbacks.iter_mut() {
                        callback();
                    }
                }
            }
            UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } => {
                if let Some(callbacks) = self.on_window_resize.get_mut(widget_id) {
                    for callback in callbacks.iter_mut() {
                        callback(*width, *height);
                    }
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if let Some(callbacks) = self.on_menu_item_selected.get_mut(item_id) {
                    for callback in callbacks.iter_mut() {
                        callback();
                    }
                }
            }
            _ => {}
        }
    }

    /// Returns a widget specification by identifier.
    pub fn widget(&self, widget_id: WidgetId) -> Option<&WidgetSpec> {
        self.widgets.get(&widget_id)
    }

    #[doc(hidden)]
    pub fn e2e_widget_specs(&self) -> impl Iterator<Item = &WidgetSpec> {
        self.widgets.values()
    }

    #[doc(hidden)]
    pub fn e2e_dispatch_one<F>(&mut self, handler: &mut F) -> GuiResult<Option<LoopFlow>>
    where
        F: FnMut(&mut Self, UiEvent) -> GuiResult<LoopFlow>,
    {
        #[cfg(feature = "async")]
        self.drain_task_commands();
        let event = match self.pending_events.pop_front() {
            Some(event) => Some(event),
            None => self.backend.e2e_poll_event()?,
        };
        let Some(event) = event else {
            return Ok(None);
        };
        let Some(event) = self.translate_motion_event(event)? else {
            return Ok(Some(LoopFlow::Continue));
        };
        let event = self.project_pointer(event);
        if matches!(event, UiEvent::TasksPending) {
            return Ok(Some(LoopFlow::Continue));
        }
        match &event {
            UiEvent::TextChanged { widget_id, text } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    spec.text = Some(text.clone());
                }
            }
            UiEvent::Toggled { widget_id, checked } => {
                if let Some(spec) = self.widgets.get_mut(widget_id) {
                    spec.checked = Some(*checked);
                }
            }
            _ => {}
        }
        self.pre_dispatch(&event);
        handler(self, event).map(Some)
    }

    /// Returns the number of known widgets.
    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }
}

#[cfg(feature = "widgets-data")]
fn serialize_data_grid_rows(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|row| row.join("\t"))
        .collect::<Vec<String>>()
        .join("\n")
}

#[cfg(feature = "widgets-data")]
fn parse_data_list_items(content: &str) -> Vec<String> {
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

#[cfg(feature = "widgets-data")]
fn parse_data_grid_rows(content: &str) -> Vec<Vec<String>> {
    content
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').map(ToOwned::to_owned).collect())
        .collect()
}

/// Validates that `url` is a safe `http://` or `https://` URL with no control
/// characters, embedded whitespace, or leading argument-injection dashes (#121).
pub fn validate_external_url(url: &str) -> GuiResult<()> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(GuiError::Backend("refused empty external URL".to_owned()));
    }
    if trimmed.starts_with('-') {
        return Err(GuiError::Backend(
            "refused external URL starting with '-'".to_owned(),
        ));
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(GuiError::Backend(
            "refused external URL containing control or whitespace characters".to_owned(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(after) = lower.strip_prefix("https://") {
        after
    } else if let Some(after) = lower.strip_prefix("http://") {
        after
    } else {
        return Err(GuiError::Backend(
            "refused external URL: only http:// and https:// schemes are allowed".to_owned(),
        ));
    };
    if rest.is_empty() {
        return Err(GuiError::Backend(
            "refused external URL missing host".to_owned(),
        ));
    }
    Ok(())
}

fn default_open_external_url(url: &str) -> GuiResult<()> {
    validate_external_url(url)?;
    #[cfg(target_os = "macos")]
    {
        let owned = url.trim().to_owned();
        std::thread::Builder::new()
            .name("ng-open-url".to_owned())
            .spawn(move || {
                let _ = std::process::Command::new("open")
                    .arg(&owned)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            })
            .map_err(|error| GuiError::Backend(format!("failed to spawn URL launcher: {error}")))?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let owned = url.trim().to_owned();
        std::thread::Builder::new()
            .name("ng-open-url".to_owned())
            .spawn(move || {
                let _ = std::process::Command::new("xdg-open")
                    .arg(&owned)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            })
            .map_err(|error| GuiError::Backend(format!("failed to spawn URL launcher: {error}")))?;
        return Ok(());
    }
    #[cfg(not(unix))]
    {
        let _ = url;
        Err(GuiError::UnsupportedCapability(
            "open_external_url".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::access::AccessibleRole;
    use crate::events::{AccessibleNotification, UiEvent};
    use crate::pickers::Rgba;
    use crate::test_support::MockBackend;
    use crate::theme::{Theme, ThemeMode, ThemeOverride};

    use super::*;

    #[test]
    fn backend_inventory_matches_declarations_and_group_totals() {
        let raw_source = include_str!("ui.rs");
        let source = raw_source.replace("\r\n", "\n");
        let body = |declaration| {
            source
                .split_once(declaration)
                .unwrap()
                .1
                .split_once("\n}\n")
                .unwrap()
                .0
        };
        let backend = body("\npub trait Backend: TextMeasure {");
        let methods = |body: &str| {
            body.lines()
                .filter(|line| line.starts_with("    fn ") || line.starts_with("    unsafe fn "))
                .count()
        };
        let declared = methods(backend);
        let associated = backend
            .lines()
            .filter(|line| line.starts_with("    type "))
            .count();
        let inherited = methods(body("\npub trait TextMeasure {"));
        let total = declared + associated + inherited;
        assert!(source.contains(&format!(
            "/// The trait carries {total} items: {declared} methods declared here"
        )));
        assert!(source.contains(&format!(
            "/// It must print `Backend {declared} fns + {associated} assoc type + {inherited} supertrait fn = {total}"
        )));
        let table = source
            .split_once("/// | Group | Items | Covers |")
            .unwrap()
            .1
            .split_once("/// # Maintenance")
            .unwrap()
            .0;
        let grouped: usize = table
            .lines()
            .filter_map(|line| line.split('|').nth(2)?.trim().parse::<usize>().ok())
            .sum();
        assert_eq!(grouped, total);
    }

    #[test]
    fn create_attach_show_happy_path() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Main"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        ui.attach(window, button).expect("attach should succeed");
        ui.show(window).expect("window should show");

        assert_eq!(ui.widget_count(), 2);
        assert_eq!(ui.widget(button).and_then(|s| s.parent), Some(window));
        assert_eq!(ui.backend().shown, vec![window]);
    }

    #[test]
    fn set_text_for_unknown_widget_fails() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let err = ui
            .set_text(WidgetId(999), "Nope")
            .expect_err("unknown widget should return error");

        assert_eq!(err, GuiError::WidgetNotFound(999));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn set_text_updates_text_area() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let text_area = ui
            .create(WidgetKind::TextArea, Some("line 1"))
            .expect("text area should be created");

        ui.set_text(text_area, "line 1\nline 2")
            .expect("set_text should update text area");

        assert_eq!(
            ui.widget(text_area).and_then(|spec| spec.text.as_deref()),
            Some("line 1\nline 2")
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn set_text_and_placeholder_reject_embedded_nul_without_mutating_spec() {
        let mut ui = Ui::new(MockBackend::default());
        let input = ui
            .create(WidgetKind::TextInput, Some("visible"))
            .expect("text input should be created");
        ui.set_placeholder_text(input, "hint")
            .expect("placeholder should be accepted");

        let err = ui
            .set_text(input, "visible\0hidden")
            .expect_err("embedded NUL must be rejected");
        assert!(
            matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")),
            "unexpected error: {err:?}"
        );
        assert_eq!(
            ui.widget(input).and_then(|spec| spec.text.as_deref()),
            Some("visible"),
            "a rejected set_text must not store the truncated suffix"
        );

        let err = ui
            .set_placeholder_text(input, "hint\0hidden")
            .expect_err("embedded NUL must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));
        assert_eq!(
            ui.widget(input)
                .and_then(|spec| spec.placeholder_text.as_deref()),
            Some("hint")
        );
    }

    #[test]
    fn comprehensive_embedded_nul_rejection_and_transactional_rollback() {
        let mut ui = Ui::new(MockBackend::default());
        // Creation text rejection
        let err = ui
            .create(WidgetKind::Label, Some("visible\0hidden"))
            .expect_err("embedded NUL in creation text must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));

        let label = ui
            .create(WidgetKind::Label, Some("status"))
            .expect("clean label");
        #[cfg(feature = "widgets-media")]
        let img = ui.create(WidgetKind::Image, None).expect("clean image");
        let tabs = ui.create(WidgetKind::Tabs, None).expect("clean tabs");

        // Tooltip rejection
        let err = ui
            .set_tooltip(label, "info\0hidden")
            .expect_err("embedded NUL in tooltip must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));
        assert_eq!(ui.widget(label).and_then(|s| s.tooltip.as_deref()), None);

        // Image source rejection
        #[cfg(feature = "widgets-media")]
        {
            let err = ui
                .set_image_source(img, "art\0hidden.png")
                .expect_err("embedded NUL in image source must be rejected");
            assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));
            assert_eq!(ui.widget(img).and_then(|s| s.image_source.as_deref()), None);
        }

        // Tab items rejection
        let err = ui
            .set_tab_items(tabs, &["Tab 1".to_owned(), "Tab 2\0hidden".to_owned()])
            .expect_err("embedded NUL in tab items must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));
        assert!(ui.widget(tabs).unwrap().tab_items.is_empty());

        // Confirm dialog rejection
        let err = ui
            .show_confirm_dialog("Delete?\0hidden", "Are you sure?")
            .expect_err("embedded NUL in dialog title must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));

        // Menu rejection
        let menu = ui.create_menu().expect("menu");
        let err = ui
            .add_submenu(menu, "Sub\0hidden")
            .expect_err("embedded NUL in submenu must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));

        let err = ui
            .add_menu_item(menu, "Item\0hidden")
            .expect_err("embedded NUL in menu item must be rejected");
        assert!(matches!(err, GuiError::Backend(ref msg) if msg.contains("NUL")));
    }

    #[test]
    fn unsupported_label_presentation_setters_are_transactional() {
        let mut ui = Ui::new(CustomMeasuringBackend::default());
        let label = ui
            .create(WidgetKind::Label, Some("status"))
            .expect("label should be created");
        let before = ui.widget(label).cloned().expect("label spec");

        assert_eq!(
            ui.set_label_alignment(label, LabelAlignment::Center),
            Err(GuiError::UnsupportedCapability(
                "label_alignment".to_owned()
            ))
        );
        assert_eq!(
            ui.set_label_wrap(label, LabelWrap::Word),
            Err(GuiError::UnsupportedCapability("label_wrap".to_owned()))
        );

        assert_eq!(ui.widget(label), Some(&before));
        assert_eq!(ui.backend().created.get(&label), Some(&before));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn canvas_surface_round_trips_and_rejects_other_kinds() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");
        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        let mut pixels = vec![0u8; 4 * 4 * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        let surface = crate::CanvasSurface::from_rgba(4, 4, pixels).expect("valid surface");
        assert_eq!(surface.width(), 4);
        assert_eq!(surface.height(), 4);
        assert_eq!(surface.pixels().len(), 64);

        ui.set_canvas_surface(canvas, &surface)
            .expect("canvas accepts a surface");
        assert_eq!(
            ui.widget(canvas)
                .and_then(|spec| spec.canvas_surface.as_ref()),
            Some(&surface)
        );
        assert_eq!(ui.backend().last_canvas_surface(), Some(&surface));

        let err = ui
            .set_canvas_surface(button, &surface)
            .expect_err("only canvases accept surfaces");
        assert_eq!(err, GuiError::UnsupportedWidget("set_canvas_surface"));

        assert!(crate::CanvasSurface::from_rgba(4, 4, vec![0; 63]).is_err());
        assert!(crate::CanvasSurface::from_rgba(0, 4, Vec::new()).is_err());
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn canvas_scene_rejects_invalid_logical_size() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");

        let invalid = crate::CanvasScene {
            logical_width: 0.0,
            logical_height: 10.0,
            primitives: vec![],
        };

        let err = ui
            .set_canvas_scene(canvas, &invalid)
            .expect_err("canvas scenes must have positive finite logical dimensions");

        assert_eq!(
            err,
            GuiError::Backend("Canvas scene logical size must be finite and positive".to_owned())
        );
    }

    #[test]
    fn vulkan_canvas_handle_requires_vulkan_canvas_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        let err = ui
            .native_handle(button)
            .expect_err("non-vulkan widget should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("native_handle"));
    }

    #[test]
    fn gpu_capabilities_are_queryable_and_unknown_names_are_false() {
        let ui = Ui::new(MockBackend::default());
        let capabilities = ui.gpu_surface_capabilities();

        assert_eq!(capabilities, GpuSurfaceCapabilities::all());
        assert!(ui.supports_capability("vulkan_surface"));
        assert!(ui.supports_capability("gpu_surface"));
        assert!(ui.supports_capability("gpu_degradation_fallback"));
        assert!(!ui.supports_capability("unknown_gpu_capability"));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn unavailable_vulkan_canvas_strictly_fails_with_typed_capability_error() {
        let mut backend = MockBackend::default();
        let mut capabilities = GpuSurfaceCapabilities::all();
        capabilities.vulkan_surface = false;
        backend.set_gpu_surface_capabilities(capabilities);
        let mut ui = Ui::new(backend);

        assert_eq!(
            ui.create(WidgetKind::VulkanCanvas, None),
            Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()))
        );
        assert_eq!(ui.widget_count(), 0);
        assert!(!ui.is_gpu_degraded(WidgetId(1)));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn gpu_diagnostic_placeholder_policy_is_deterministic_in_mock() {
        let mut backend = MockBackend::default();
        let mut capabilities = GpuSurfaceCapabilities::all();
        capabilities.vulkan_surface = false;
        backend.set_gpu_surface_capabilities(capabilities);
        let mut ui = Ui::new(backend);
        ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);

        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("Mock should simulate a diagnostic placeholder");
        assert!(ui.is_gpu_degraded(canvas));
        assert_eq!(
            ui.backend().gpu_fallbacks.get(&canvas),
            Some(&GpuDegradationPolicy::DiagnosticPlaceholder)
        );
        assert_eq!(
            ui.vulkan_canvas_handle(canvas),
            Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()))
        );
        assert_eq!(
            ui.draw_demo_cube(canvas),
            Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()))
        );
        ui.remove(canvas).expect("remove degraded widget");
        assert!(!ui.is_gpu_degraded(canvas));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn gpu_canvas_fallback_accepts_canvas_scenes_and_refuses_without_support() {
        let mut backend = MockBackend::default();
        let mut capabilities = GpuSurfaceCapabilities::all();
        capabilities.vulkan_surface = false;
        backend.set_gpu_surface_capabilities(capabilities);
        let mut ui = Ui::new(backend);
        ui.set_gpu_degradation_policy(GpuDegradationPolicy::Canvas2DFallback);

        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("Mock should simulate the 2D fallback");
        let scene = crate::CanvasScene {
            logical_width: 80.0,
            logical_height: 60.0,
            primitives: Vec::new(),
        };
        ui.set_canvas_scene(canvas, &scene)
            .expect("the 2D fallback accepts a canvas scene");
        assert_eq!(ui.backend().last_canvas_scene(), Some(&scene));

        let mut no_fallback = GpuSurfaceCapabilities::all();
        no_fallback.vulkan_surface = false;
        no_fallback.diagnostic_placeholder = false;
        no_fallback.headless_emulation = false;
        let mut backend = MockBackend::default();
        backend.set_gpu_surface_capabilities(no_fallback);
        let mut ui = Ui::new(backend);
        ui.set_gpu_degradation_policy(GpuDegradationPolicy::Canvas2DFallback);
        assert_eq!(
            ui.create(WidgetKind::VulkanCanvas, None),
            Err(GuiError::UnsupportedCapability(
                "gpu_degradation_fallback".to_owned()
            ))
        );
        assert_eq!(ui.widget_count(), 0);
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn vulkan_canvas_handle_returns_backend_handle() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("vulkan canvas should be created");

        let handle = ui
            .native_handle(canvas)
            .expect("native handle should be returned");

        assert_eq!(handle, canvas.0 as usize);
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn draw_demo_cube_requires_vulkan_canvas_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .draw_demo_cube(label)
            .expect_err("non-vulkan widget should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("draw_demo_cube"));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn draw_demo_cube_accepts_vulkan_canvas_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("vulkan canvas should be created");

        ui.draw_demo_cube(canvas)
            .expect("draw demo cube should succeed for canvas");
    }

    #[test]
    fn dispatch_events_processes_backend_queue() {
        let mut backend = MockBackend::default();
        backend.push_event(UiEvent::Clicked {
            widget_id: WidgetId(1),
        });
        backend.push_event(UiEvent::WindowClosed {
            widget_id: WidgetId(1),
        });

        let mut ui = Ui::new(backend);
        let mut seen = Vec::new();

        let count = ui
            .dispatch_events(|event| seen.push(event))
            .expect("dispatch should succeed");

        assert_eq!(count, 2);
        assert_eq!(
            seen,
            vec![
                UiEvent::Clicked {
                    widget_id: WidgetId(1),
                },
                UiEvent::WindowClosed {
                    widget_id: WidgetId(1),
                },
            ]
        );
    }

    #[test]
    fn dispatch_events_with_hands_ui_to_handler_and_preserves_order() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Runner"))
            .expect("window should be created");
        let label = ui
            .create(WidgetKind::Label, Some("before"))
            .expect("label should be created");
        ui.attach(window, label).expect("attach label");
        ui.show(window).expect("show window");

        // Registered callbacks must run before the handler for the same
        // event, exactly like `dispatch_events` does.
        let order = Rc::new(RefCell::new(Vec::new()));
        let callback_order = Rc::clone(&order);
        ui.on_window_close(window, move || {
            callback_order.borrow_mut().push("callback");
        })
        .expect("register close callback");

        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: label });
        ui.backend_mut()
            .push_event(UiEvent::WindowClosed { widget_id: window });

        let handler_order = Rc::clone(&order);
        let dispatched = ui
            .dispatch_events_with(|ui, event| {
                handler_order.borrow_mut().push(match &event {
                    UiEvent::Clicked { .. } => "click",
                    UiEvent::WindowClosed { .. } => "close",
                    _ => "other",
                });
                if matches!(event, UiEvent::Clicked { .. }) {
                    ui.set_text(label, "mutated")?;
                }
                Ok(LoopFlow::Continue)
            })
            .expect("dispatch should succeed");

        assert_eq!(dispatched, 2);
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("mutated"),
            "the handler mutates widgets inline"
        );
        assert_eq!(&*order.borrow(), &["click", "callback", "close"]);
    }

    #[test]
    fn run_until_closed_with_can_mutate_and_exit_early() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Runner"))
            .expect("window should be created");
        let label = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("label should be created");
        ui.attach(window, label).expect("attach label");
        ui.show(window).expect("show window");

        // No WindowClosed is queued: the loop must stop on `LoopFlow::Exit`
        // alone (and would otherwise block on `wait_event`).
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: label });
        let mut seen = 0;
        ui.run_until_closed_with(|ui, event| {
            if matches!(event, UiEvent::Clicked { .. }) {
                seen += 1;
                ui.set_text(label, "clicked")?;
                return Ok(LoopFlow::Exit);
            }
            Ok(LoopFlow::Continue)
        })
        .expect("runner should stop on Exit");

        assert_eq!(seen, 1);
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("clicked")
        );
    }

    #[test]
    fn run_bounded_without_a_budget_matches_the_unbounded_runner() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Bounded"))
            .expect("window should be created");
        ui.show(window).expect("show window");
        ui.backend_mut()
            .push_event(UiEvent::WindowClosed { widget_id: window });

        let stop = ui
            .run_bounded_with(None, |_ui, _event| Ok(LoopFlow::Continue))
            .expect("runner should stop on the queued close");

        assert_eq!(stop, RunStop::WindowClosed);
    }

    #[test]
    fn run_bounded_with_stops_on_exit_and_on_the_budget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Bounded"))
            .expect("window should be created");
        ui.show(window).expect("show window");
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });

        let exit = ui
            .run_bounded_with(Some(Duration::from_secs(5)), |_ui, event| {
                Ok(if matches!(event, UiEvent::Clicked { .. }) {
                    LoopFlow::Exit
                } else {
                    LoopFlow::Continue
                })
            })
            .expect("runner should stop on Exit");
        assert_eq!(exit, RunStop::Exit, "an explicit exit beats the budget");

        // Nothing is queued on the Mock backend, so only the budget can end
        // this run — the capture-host case the bound exists for.
        let started = Instant::now();
        let timed_out = ui
            .run_bounded_with(Some(Duration::from_millis(20)), |_ui, _event| {
                panic!("no event should arrive")
            })
            .expect("runner should return once the budget elapses");
        assert_eq!(timed_out, RunStop::TimedOut);
        assert!(
            started.elapsed() >= Duration::from_millis(20),
            "the budget, not an event, ended the run"
        );
    }

    #[test]
    fn run_bounded_with_returns_immediately_on_a_zero_budget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Bounded"))
            .expect("window should be created");
        ui.show(window).expect("show window");

        let started = Instant::now();
        let stop = ui
            .run_bounded_with(Some(Duration::ZERO), |_ui, _event| {
                panic!("no event should arrive")
            })
            .expect("runner should return at once");
        assert_eq!(stop, RunStop::TimedOut);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "a zero budget never sleeps through a poll interval"
        );
    }

    #[test]
    fn run_bounded_dispatches_events_and_reports_the_timeout() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Bounded"))
            .expect("window should be created");
        ui.show(window).expect("show window");
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });

        let mut seen = 0;
        let stop = ui
            .run_bounded(Some(Duration::from_millis(20)), |_event| seen += 1)
            .expect("runner should return once the budget elapses");

        assert_eq!(stop, RunStop::TimedOut, "the queued click is not a close");
        assert_eq!(seen, 1, "queued events are still dispatched");
    }

    #[test]
    fn pointer_events_are_projected_onto_the_logical_space() {
        use crate::displays::{DisplayInfo, DisplayRect};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Pointer"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Button, Some("target"))
            .expect("target should be created");
        ui.attach(window, canvas).expect("attach canvas");
        ui.show(window).expect("show window");

        // No display fixture: the lane reports the identity, so logical
        // coordinates arrive untouched.
        ui.backend_mut().push_event(UiEvent::PointerMove {
            widget_id: canvas,
            x: 100.0,
            y: 200.0,
        });
        assert_eq!(
            ui.poll_event().expect("poll should succeed"),
            Some(UiEvent::PointerMove {
                widget_id: canvas,
                x: 100.0,
                y: 200.0,
            })
        );

        // A 125 % display fixture makes the Mock simulate a physical-pixel
        // lane: every pointer event is divided before the app sees it, so
        // hit-testing lines up with the logical layout targets.
        ui.backend_mut().set_displays(vec![DisplayInfo::new(
            1,
            "mock-primary",
            DisplayRect::new(0, 0, 1920, 1080),
            DisplayRect::new(0, 0, 1920, 1040),
            1.25,
            true,
        )]);
        for (physical, logical) in [
            (
                UiEvent::PointerDown {
                    widget_id: canvas,
                    x: 125.0,
                    y: 250.0,
                    button: 0,
                },
                (100.0, 200.0),
            ),
            (
                UiEvent::PointerMove {
                    widget_id: canvas,
                    x: 250.0,
                    y: 375.0,
                },
                (200.0, 300.0),
            ),
            (
                UiEvent::PointerUp {
                    widget_id: canvas,
                    x: 62.5,
                    y: 0.0,
                    button: 0,
                },
                (50.0, 0.0),
            ),
            (
                UiEvent::PointerScroll {
                    widget_id: canvas,
                    x: 250.0,
                    y: 125.0,
                    delta_x: -0.5,
                    delta_y: 1.0,
                    ctrl: true,
                    shift: false,
                    alt: false,
                },
                (200.0, 100.0),
            ),
        ] {
            ui.backend_mut().push_event(physical);
            let delivered = ui
                .poll_event()
                .expect("poll should succeed")
                .expect("the pushed event should be delivered");
            let (x, y) = match delivered {
                UiEvent::PointerDown { x, y, .. }
                | UiEvent::PointerMove { x, y, .. }
                | UiEvent::PointerUp { x, y, .. } => (x, y),
                UiEvent::PointerScroll {
                    x,
                    y,
                    delta_x,
                    delta_y,
                    ctrl,
                    shift,
                    alt,
                    ..
                } => {
                    assert_eq!((delta_x, delta_y), (-0.5, 1.0), "scroll deltas are unscaled");
                    assert_eq!((ctrl, shift, alt), (true, false, false));
                    (x, y)
                }
                other => panic!("unexpected event: {other:?}"),
            };
            assert_eq!(
                (x, y),
                logical,
                "physical input maps onto the logical space"
            );
        }

        // Non-pointer events are never touched, even with a scaled fixture.
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 800,
            height: 600,
        });
        assert_eq!(
            ui.poll_event().expect("poll should succeed"),
            Some(UiEvent::WindowResized {
                widget_id: window,
                width: 800,
                height: 600,
            })
        );
    }

    #[test]
    fn pointer_projection_applies_once_per_event_on_every_delivery_path() {
        use crate::displays::{DisplayInfo, DisplayRect};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Pointer"))
            .expect("window should be created");
        let canvas = ui
            .create(WidgetKind::Button, Some("target"))
            .expect("target should be created");
        ui.attach(window, canvas).expect("attach canvas");
        ui.show(window).expect("show window");
        ui.backend_mut().set_displays(vec![DisplayInfo::new(
            1,
            "mock-primary",
            DisplayRect::new(0, 0, 1920, 1080),
            DisplayRect::new(0, 0, 1920, 1040),
            2.0,
            true,
        )]);

        ui.backend_mut().push_event(UiEvent::PointerMove {
            widget_id: canvas,
            x: 200.0,
            y: 100.0,
        });

        let mut seen = Vec::new();
        let dispatched = ui
            .dispatch_events(|event| seen.push(event))
            .expect("dispatch should succeed");

        assert_eq!(dispatched, 1);
        assert_eq!(
            seen,
            vec![UiEvent::PointerMove {
                widget_id: canvas,
                x: 100.0,
                y: 50.0,
            }],
            "a 200 % display divides exactly once"
        );
        assert_eq!(
            ui.logical_pointer_projection(canvas, 200.0, 100.0),
            (100.0, 50.0),
            "the event path and the explicit projection agree"
        );
    }

    #[test]
    fn handler_produced_events_are_delivered_not_dropped() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Runner"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Go"))
            .expect("button should be created");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: button });

        // `Ui::activate` queues a new `Clicked` event while the handler runs;
        // the drain must deliver it on a later iteration instead of losing
        // it, and must terminate once the queue empties.
        let mut produced = false;
        let mut clicks = 0;
        let dispatched = ui
            .dispatch_events_with(|ui, event| {
                if matches!(event, UiEvent::Clicked { .. }) {
                    clicks += 1;
                    if !produced {
                        produced = true;
                        ui.activate(button)?;
                    }
                }
                Ok(LoopFlow::Continue)
            })
            .expect("dispatch should succeed");

        assert_eq!(clicks, 2, "the handler-produced click is delivered");
        assert_eq!(dispatched, 2);
    }

    #[test]
    #[cfg(feature = "routes")]
    fn dispatch_routed_translates_messages_and_keeps_callback_order() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Routed"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Go"))
            .expect("button should be created");
        let label = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("label should be created");
        ui.attach(window, button).expect("attach button");
        ui.attach(window, label).expect("attach label");
        ui.show(window).expect("show window");

        // Registered callbacks run before the routed handler.
        let order = Rc::new(RefCell::new(Vec::new()));
        let callback_order = Rc::clone(&order);
        ui.on_window_close(window, move || {
            callback_order.borrow_mut().push("callback");
        })
        .expect("register close callback");

        let mut routes = Routes::new();
        routes.on(button, "go");
        routes.on_event(window, |event| match event {
            UiEvent::WindowClosed { .. } => Some("closed"),
            _ => None,
        });

        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: button });
        // Unrouted events never reach the handler.
        ui.backend_mut().push_event(UiEvent::Toggled {
            widget_id: label,
            checked: true,
        });
        ui.backend_mut()
            .push_event(UiEvent::WindowClosed { widget_id: window });

        let handler_order = Rc::clone(&order);
        let dispatched = ui
            .dispatch_routed(&routes, |ui, message| {
                handler_order.borrow_mut().push(message);
                if message == "go" {
                    ui.set_text(label, "clicked")?;
                }
                Ok(LoopFlow::Continue)
            })
            .expect("routed dispatch should succeed");

        assert_eq!(dispatched, 3, "every event is drained");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("clicked"),
            "the routed handler updates widgets inline"
        );
        assert_eq!(&*order.borrow(), &["go", "callback", "closed"]);
    }

    #[test]
    #[cfg(feature = "routes")]
    fn run_routed_hands_typed_messages_and_stops_on_exit() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Routed"))
            .expect("window should be created");
        let button = ui
            .create(WidgetKind::Button, Some("Quit"))
            .expect("button should be created");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        let mut routes = Routes::new();
        routes.on(button, "quit");

        // No WindowClosed is queued: the loop must stop on `LoopFlow::Exit`
        // alone (and would otherwise block on `wait_event`).
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: button });
        let mut messages = Vec::new();
        ui.run_routed(&routes, |_ui, message| {
            messages.push(message);
            Ok(LoopFlow::Exit)
        })
        .expect("routed runner should stop on Exit");

        assert_eq!(messages, vec!["quit"]);
    }

    #[test]
    fn register_window_callback_requires_window_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("not a window"))
            .expect("button should be created");

        let err = ui
            .on_window_close(button, || {})
            .expect_err("non-window should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("window_callback"));
    }

    #[test]
    fn computed_layout_updates_apply_parent_frames_before_descendants() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let root = ui.create(WidgetKind::Container, None).expect("root");
        let keypad = ui.create(WidgetKind::Container, None).expect("keypad");
        let row = ui.create(WidgetKind::Container, None).expect("row");
        let button = ui.create(WidgetKind::Button, Some("7")).expect("button");
        ui.attach(window, root).expect("attach root");
        ui.attach(root, keypad).expect("attach keypad");
        ui.attach(keypad, row).expect("attach row");
        ui.attach(row, button).expect("attach button");

        let mut updates = vec![
            (button, Some((40, 30)), Some((0, 0))),
            (row, Some((200, 40)), Some((0, 0))),
            (keypad, Some((200, 160)), Some((0, 0))),
            (root, Some((300, 300)), Some((0, 0))),
        ];
        ui.sort_layout_updates_parent_first(&mut updates);

        assert_eq!(
            updates.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(),
            vec![root, keypad, row, button]
        );

        ui.set_container_direction(root, ContainerDirection::Vertical)
            .expect("root direction");
        ui.set_container_padding(root, 16).expect("root padding");
        ui.set_container_direction(keypad, ContainerDirection::Vertical)
            .expect("keypad direction");
        ui.set_flex_grow(keypad, 1.0).expect("keypad grows");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        ui.set_flex_grow(row, 1.0).expect("row grows");
        ui.set_min_size(button, 28, 28).expect("button minimum");
        ui.set_flex_grow(button, 1.0).expect("button grows");
        ui.compute_layout(window, 318.0, 322.0)
            .expect("compute nested layout");

        assert_eq!(ui.layout_rect(keypad).unwrap().x, 16.0);
        assert_eq!(ui.layout_rect(keypad).unwrap().y, 16.0);
        assert_eq!(ui.layout_rect(row).unwrap().x, 0.0);
        assert_eq!(ui.layout_rect(row).unwrap().y, 0.0);
        assert_eq!(ui.layout_rect(button).unwrap().x, 0.0);
        assert_eq!(ui.layout_rect(button).unwrap().y, 0.0);
    }

    #[test]
    fn set_layout_root_recomputes_layout_on_window_resize() {
        use crate::layout::{Dimension, Size, Style};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("w"))
            .expect("window created");
        let button = ui
            .create(WidgetKind::Button, Some("b"))
            .expect("button created");
        ui.attach(window, button).expect("attached");

        if let Some(&node) = ui.layout_nodes.get(&button) {
            let style = Style {
                size: Size {
                    width: Dimension::length(40.0),
                    height: Dimension::length(20.0),
                },
                ..Default::default()
            };
            let _ = ui.layout_tree.set_style(node, style);
        }

        ui.set_layout_root(window).expect("layout root set");

        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 640,
            height: 480,
        });
        let count = ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(count, 1);
        assert_eq!(ui.widget(button).and_then(|spec| spec.size), Some((40, 20)));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn computed_layout_expansion_tracks_percent_flex_and_stretch() {
        use crate::layout::{Dimension, Size};

        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Notepad layout"))
            .expect("window created");
        let root = ui
            .create(WidgetKind::Container, None)
            .expect("root container created");
        let editor = ui
            .create(WidgetKind::TextArea, None)
            .expect("editor created");
        let status = ui.create(WidgetKind::Label, None).expect("status created");
        ui.attach(window, root).expect("attach root");
        ui.attach(root, editor).expect("attach editor");
        ui.attach(root, status).expect("attach status");
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .expect("set vertical flow");

        let root_node = ui.layout_nodes[&root];
        let mut root_style = ui.layout_tree.style(root_node).unwrap().clone();
        root_style.size = Size {
            width: Dimension::percent(1.0),
            height: Dimension::percent(1.0),
        };
        ui.layout_tree.set_style(root_node, root_style).unwrap();

        let editor_node = ui.layout_nodes[&editor];
        let mut editor_style = ui.layout_tree.style(editor_node).unwrap().clone();
        editor_style.flex_grow = 1.0;
        ui.layout_tree.set_style(editor_node, editor_style).unwrap();

        ui.compute_layout(window, 740.0, 850.0)
            .expect("compute Notepad layout");

        assert_eq!(ui.computed_layout_expansion(root), (true, true));
        assert_eq!(
            ui.computed_layout_expansion(editor),
            (true, true),
            "the editor stretches across the column and grows vertically"
        );
        assert_eq!(
            ui.computed_layout_expansion(status),
            (true, false),
            "a status label stretches across the column without taking spare height"
        );
        assert_eq!(ui.widget(root).and_then(|spec| spec.size), Some((740, 850)));
    }

    #[test]
    fn set_layout_root_rejects_non_window_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("b"))
            .expect("button created");
        let err = ui.set_layout_root(button).expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_layout_root"));
    }

    #[test]
    fn set_flex_grow_lets_sized_panes_fill_a_resized_layout_root() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let row = ui.create(WidgetKind::Container, None).expect("row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        let sidebar = ui.create(WidgetKind::Container, None).expect("sidebar");
        let content = ui.create(WidgetKind::Container, None).expect("content");
        ui.attach(window, row).expect("attach row");
        ui.attach(row, sidebar).expect("attach sidebar");
        ui.attach(row, content).expect("attach content");
        ui.set_size(sidebar, 200, 100).expect("sidebar size");
        ui.set_size(content, 400, 100).expect("content size");
        ui.set_layout_root(window).expect("layout root");

        ui.compute_layout(window, 600.0, 400.0)
            .expect("initial layout");
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((400, 100))
        );

        // Without grow the pinned pane ignores the extra window width.
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 1000,
            height: 400,
        });
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((400, 100))
        );

        ui.set_flex_grow(content, 1.0).expect("grow");
        assert_eq!(ui.flex_grow(content), Ok(1.0));
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 1200,
            height: 400,
        });
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(
            ui.widget(sidebar).and_then(|spec| spec.size),
            Some((200, 100))
        );
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((1000, 100))
        );
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.position),
            Some((200, 0))
        );

        assert!(ui.set_flex_grow(content, -1.0).is_err());
        assert!(ui.set_flex_grow(content, f32::NAN).is_err());
        assert_eq!(
            ui.set_flex_grow(WidgetId(9_999), 1.0),
            Err(GuiError::WidgetNotFound(9_999))
        );
    }

    #[test]
    fn set_min_size_keeps_a_floor_while_panes_stretch_with_the_window() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        let row = ui.create(WidgetKind::Container, None).expect("row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        let sidebar = ui.create(WidgetKind::Container, None).expect("sidebar");
        let content = ui.create(WidgetKind::Container, None).expect("content");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, row).expect("attach row");
        ui.attach(row, sidebar).expect("attach sidebar");
        ui.attach(row, content).expect("attach content");
        ui.set_min_size(sidebar, 180, 0).expect("sidebar min");
        ui.set_min_size(content, 300, 200).expect("content min");
        ui.set_flex_grow(row, 1.0).expect("row grows");
        ui.set_flex_grow(content, 1.0).expect("content grows");
        assert_eq!(ui.min_size(content), Ok((300, 200)));
        ui.set_layout_root(window).expect("layout root");

        // No pin: the row stretches across the column and the content pane
        // takes the width the sidebar's floor leaves.
        ui.compute_layout(window, 900.0, 500.0).expect("layout");
        assert_eq!(
            ui.widget(sidebar).and_then(|spec| spec.size),
            Some((180, 500))
        );
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((720, 500))
        );

        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 1400,
            height: 800,
        });
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((1220, 800))
        );

        // Shrinking below the floors keeps them instead of collapsing panes.
        ui.compute_layout(window, 300.0, 100.0).expect("shrunk");
        assert_eq!(
            ui.widget(sidebar).and_then(|spec| spec.size.map(|s| s.0)),
            Some(180)
        );
        assert_eq!(
            ui.widget(content).and_then(|spec| spec.size),
            Some((300, 200))
        );

        ui.set_min_size(sidebar, 0, 0).expect("clear");
        assert_eq!(ui.min_size(sidebar), Ok((0, 0)));
        assert!(ui.set_min_size(sidebar, -1, 0).is_err());
        assert_eq!(
            ui.set_min_size(WidgetId(9_999), 1, 1),
            Err(GuiError::WidgetNotFound(9_999))
        );
    }

    #[test]
    fn layout_roots_flush_pending_invalidations_before_the_next_event_wait() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        let panel = ui.create(WidgetKind::Container, None).expect("panel");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, panel).expect("attach panel");
        ui.set_flex_grow(panel, 1.0).expect("panel grows");
        ui.hide(panel).expect("hide panel");
        ui.set_layout_root(window).expect("layout root");
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 500,
            height: 300,
        });
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(ui.widget(panel).and_then(|spec| spec.size), Some((0, 0)));

        // Revealing the panel outside any handler schedules a pass that the
        // next pump runs at the root's last size - no resize needed.
        ui.show(panel).expect("show panel");
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(
            ui.widget(panel).and_then(|spec| spec.size),
            Some((500, 300))
        );

        // A window that is not a layout root keeps the opt-in behavior.
        ui.remove_layout_root(window);
        ui.hide(panel).expect("hide again");
        ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(
            ui.widget(panel).and_then(|spec| spec.size),
            Some((500, 300))
        );
    }

    #[test]
    fn show_hide_schedules_layout_pass() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let panel = ui.create(WidgetKind::Container, None).expect("panel");
        ui.attach(window, panel).expect("attach panel");
        ui.set_layout_root(window).expect("layout root");
        ui.compute_layout(window, 500.0, 300.0)
            .expect("initial layout");
        assert!(!ui.has_dirty_layout(), "layout clean after compute");

        // Hiding the panel marks layout dirty
        ui.hide(panel).expect("hide panel");
        assert!(ui.is_layout_dirty(panel));
        assert!(ui.has_dirty_layout());

        // Flushing recomputes and cleans dirty state
        ui.compute_layout_if_dirty();
        assert!(!ui.has_dirty_layout(), "layout clean after flush");

        // Showing the panel marks layout dirty again
        ui.show(panel).expect("show panel");
        assert!(ui.is_layout_dirty(panel));
        assert!(ui.has_dirty_layout());

        // Flushing recomputes and cleans dirty state
        ui.compute_layout_if_dirty();
        assert!(!ui.has_dirty_layout(), "layout clean after second flush");
    }

    #[test]
    fn set_preferred_width_constrains_width_only() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let root = ui.create(WidgetKind::Container, None).expect("root");
        ui.set_container_direction(root, ContainerDirection::Horizontal)
            .expect("row");
        let inspector = ui.create(WidgetKind::Container, None).expect("inspector");
        let content = ui.create(WidgetKind::Container, None).expect("content");
        ui.attach(window, root).expect("attach root");
        ui.attach(root, inspector).expect("attach inspector");
        ui.attach(root, content).expect("attach content");
        ui.set_flex_grow(content, 1.0).expect("content grows");

        ui.set_preferred_width(inspector, 240)
            .expect("set preferred width");
        assert_eq!(ui.preferred_width(inspector), Ok(Some(240)));

        ui.set_layout_root(window).expect("layout root");
        ui.compute_layout(window, 800.0, 600.0)
            .expect("compute layout");

        let (inspector_w, inspector_h) = ui.widget(inspector).unwrap().size.unwrap();
        assert_eq!(inspector_w, 240);
        // Inspector height is not pinned; it stretches to the container height (600)
        assert_eq!(inspector_h, 600);

        // Window resize re-runs layout; inspector width stays 240, height stretches to 700 without re-pinning
        ui.compute_layout(window, 1000.0, 700.0)
            .expect("recompute layout");
        let (inspector_w2, inspector_h2) = ui.widget(inspector).unwrap().size.unwrap();
        assert_eq!(inspector_w2, 240);
        assert_eq!(inspector_h2, 700);

        // Clearing preferred width
        ui.set_preferred_width(inspector, 0)
            .expect("clear preferred width");
        assert_eq!(ui.preferred_width(inspector), Ok(None));
    }

    #[test]
    fn window_min_size_and_resizable_api() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let button = ui.create(WidgetKind::Button, Some("b")).expect("button");

        // Reject non-window widgets
        let err = ui
            .set_window_min_size(button, 400, 300)
            .expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_window_min_size"));

        let err = ui.window_min_size(button).expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_window_min_size"));

        let err = ui
            .set_resizable(button, false)
            .expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_resizable"));

        let err = ui.is_resizable(button).expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_resizable"));

        // Default resizable is true
        assert_eq!(ui.is_resizable(window), Ok(true));
        assert_eq!(ui.resizable(window), Ok(true));

        // MockBackend returns UnsupportedCapability default stubs for both APIs
        let res = ui.set_window_min_size(window, 400, 300);
        assert_eq!(
            res,
            Err(GuiError::UnsupportedCapability(
                "set_window_min_size".to_owned()
            ))
        );
        assert_eq!(ui.explicit_window_min_size(window), Ok(Some((400, 300))));
        assert_eq!(ui.window_min_size(window), Ok(Some((400, 300))));

        let res = ui.set_resizable(window, false);
        assert_eq!(
            res,
            Err(GuiError::UnsupportedCapability("set_resizable".to_owned()))
        );
        assert_eq!(ui.is_resizable(window), Ok(false));

        // Derived content min size from layout root child
        let window2 = ui.create(WidgetKind::Window, Some("w2")).expect("window 2");
        let child = ui.create(WidgetKind::Container, None).expect("child");
        ui.attach(window2, child).expect("attach child");
        ui.set_min_size(child, 320, 240).expect("child min");
        ui.set_layout_root(window2).expect("layout root");
        assert_eq!(ui.window_min_size(window2), Ok(Some((320, 240))));
    }

    #[test]
    fn multiple_layout_roots_recompute_layout_independently_on_window_resize() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window1 = ui
            .create(WidgetKind::Window, Some("w1"))
            .expect("window1 created");
        let btn1 = ui
            .create(WidgetKind::Button, Some("b1"))
            .expect("btn1 created");
        ui.attach(window1, btn1).expect("attached");

        let window2 = ui
            .create(WidgetKind::Window, Some("w2"))
            .expect("window2 created");
        let btn2 = ui
            .create(WidgetKind::Button, Some("b2"))
            .expect("btn2 created");
        ui.attach(window2, btn2).expect("attached");

        if let Some(&node) = ui.layout_nodes.get(&btn1) {
            let style = crate::layout::Style {
                size: crate::layout::Size {
                    width: crate::layout::Dimension::length(50.0),
                    height: crate::layout::Dimension::length(25.0),
                },
                ..Default::default()
            };
            let _ = ui.layout_tree.set_style(node, style);
        }

        if let Some(&node) = ui.layout_nodes.get(&btn2) {
            let style = crate::layout::Style {
                size: crate::layout::Size {
                    width: crate::layout::Dimension::length(70.0),
                    height: crate::layout::Dimension::length(35.0),
                },
                ..Default::default()
            };
            let _ = ui.layout_tree.set_style(node, style);
        }

        ui.set_layout_root(window1)
            .expect("window1 layout root set");
        ui.add_layout_root(window2)
            .expect("window2 layout root added");

        assert!(ui.is_layout_root(window1));
        assert!(ui.is_layout_root(window2));
        assert_eq!(ui.layout_roots().len(), 2);

        // Resize window1: only window1 layout is recomputed
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window1,
            width: 800,
            height: 600,
        });
        let count = ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(count, 1);
        assert_eq!(ui.widget(btn1).and_then(|spec| spec.size), Some((50, 25)));
        assert_eq!(ui.widget(btn2).and_then(|spec| spec.size), None);

        // Resize window2: window2 layout is recomputed
        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window2,
            width: 400,
            height: 300,
        });
        let count = ui.dispatch_events(|_| {}).expect("dispatch");
        assert_eq!(count, 1);
        assert_eq!(ui.widget(btn2).and_then(|spec| spec.size), Some((70, 35)));

        // Remove window2 as layout root
        assert!(ui.remove_layout_root(window2));
        assert!(!ui.is_layout_root(window2));
        assert!(ui.is_layout_root(window1));
        assert_eq!(ui.layout_roots().len(), 1);
        assert!(!ui.remove_layout_root(window2));

        // Removing the window widget cleans up layout_roots
        ui.remove(window1).expect("removed");
        assert!(!ui.is_layout_root(window1));
        assert!(ui.layout_roots().is_empty());
    }

    #[test]
    fn add_layout_root_rejects_non_window_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("b"))
            .expect("button created");
        let err = ui.add_layout_root(button).expect_err("non-window rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_layout_root"));
    }

    /// `(size writes, position writes)` recorded for one widget
    /// (layout-bound assertions).
    fn widget_write_counts(backend: &MockBackend, id: WidgetId) -> (usize, usize) {
        (
            backend.size_writes.get(&id).copied().unwrap_or(0),
            backend.position_writes.get(&id).copied().unwrap_or(0),
        )
    }

    #[test]
    fn layout_pass_is_bounded_to_the_invalidated_branch() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let left = ui
            .create(WidgetKind::Container, Some("left"))
            .expect("left");
        let right = ui
            .create(WidgetKind::Container, Some("right"))
            .expect("right");
        let l1 = ui.create(WidgetKind::Label, Some("l1")).expect("l1");
        let r1 = ui.create(WidgetKind::Label, Some("r1")).expect("r1");
        ui.attach(window, left).expect("attach left");
        ui.attach(window, right).expect("attach right");
        ui.attach(left, l1).expect("attach l1");
        ui.attach(right, r1).expect("attach r1");

        ui.compute_layout(window, 400.0, 300.0).expect("first pass");
        assert!(ui.layout_dirty.is_empty(), "the pass consumes the schedule");

        // Nothing scheduled: the pass measures nothing and writes nothing -
        // the invalidated branch was recomputed exactly once.
        let probes = ui
            .backend()
            .natural_size_probes
            .load(std::sync::atomic::Ordering::Relaxed);
        let r1_writes = widget_write_counts(ui.backend(), r1);
        ui.compute_layout(window, 400.0, 300.0)
            .expect("steady pass");
        assert_eq!(
            ui.backend()
                .natural_size_probes
                .load(std::sync::atomic::Ordering::Relaxed),
            probes,
            "an unchanged pass performs no backend measurements"
        );
        assert_eq!(widget_write_counts(ui.backend(), r1), r1_writes);
        assert!(ui.layout_dirty.is_empty());

        // One new leaf under `left` measures exactly that leaf; the untouched
        // `right` branch keeps its geometry and is never measured.
        let l2 = ui.create(WidgetKind::Label, Some("l2")).expect("l2");
        ui.attach(left, l2).expect("attach l2");
        ui.compute_layout(window, 400.0, 300.0)
            .expect("branch pass");
        assert_eq!(
            ui.backend()
                .natural_size_probes
                .load(std::sync::atomic::Ordering::Relaxed),
            probes + 1,
            "only the invalidated leaf is measured"
        );
        assert_eq!(
            widget_write_counts(ui.backend(), r1),
            r1_writes,
            "the untouched branch is not rewritten"
        );
        let (l2_sizes, l2_positions) = widget_write_counts(ui.backend(), l2);
        assert!(
            l2_sizes + l2_positions > 0,
            "the new leaf receives its geometry"
        );
        assert!(ui.layout_dirty.is_empty());
    }

    #[test]
    fn layout_schedule_is_topological_and_ancestor_free() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let left = ui
            .create(WidgetKind::Container, Some("left"))
            .expect("left");
        let inner = ui
            .create(WidgetKind::Container, Some("inner"))
            .expect("inner");
        let l1 = ui.create(WidgetKind::Label, Some("l1")).expect("l1");
        let right = ui
            .create(WidgetKind::Container, Some("right"))
            .expect("right");
        let r1 = ui.create(WidgetKind::Label, Some("r1")).expect("r1");
        ui.attach(window, left).expect("attach left");
        ui.attach(window, right).expect("attach right");
        ui.attach(left, inner).expect("attach inner");
        ui.attach(inner, l1).expect("attach l1");
        ui.attach(right, r1).expect("attach r1");
        ui.compute_layout(window, 400.0, 300.0).expect("first pass");
        assert!(ui.layout_dirty.is_empty());

        // Scheduling a container and then a descendant keeps the schedule
        // ancestor-free: the descendant is subsumed by the scheduled branch
        // (the O(D) short-circuit), so it never becomes a second walk root.
        ui.set_container_direction(left, ContainerDirection::Horizontal)
            .expect("direction");
        assert!(ui.layout_dirty.contains(&left));
        ui.set_container_direction(inner, ContainerDirection::Horizontal)
            .expect("inner direction");
        assert_eq!(
            ui.layout_dirty.len(),
            1,
            "descendant invalidations are subsumed by the scheduled branch"
        );

        let dirty_nodes = |ui: &Ui<MockBackend>| -> usize {
            ui.layout_nodes
                .values()
                .filter(|node| ui.layout_tree.is_dirty(**node).unwrap_or(false))
                .count()
        };
        assert!(
            dirty_nodes(&ui) > 0,
            "the direction change dirtied layout nodes"
        );

        ui.compute_layout(window, 400.0, 300.0).expect("pass");
        assert!(ui.layout_dirty.is_empty(), "the pass consumes the schedule");
        assert_eq!(
            dirty_nodes(&ui),
            0,
            "layout recomputes and clears every dirty node"
        );
    }

    #[test]
    fn layout_passes_still_apply_resizes_and_write_only_changes() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let left = ui
            .create(WidgetKind::Container, Some("left"))
            .expect("left");
        let right = ui
            .create(WidgetKind::Container, Some("right"))
            .expect("right");
        ui.attach(window, left).expect("attach left");
        ui.attach(window, right).expect("attach right");
        ui.compute_layout(window, 400.0, 300.0).expect("first pass");

        let write_total = |ui: &Ui<MockBackend>| -> usize {
            ui.backend()
                .size_writes
                .values()
                .chain(ui.backend().position_writes.values())
                .sum()
        };
        let before = write_total(&ui);
        ui.compute_layout(window, 800.0, 300.0)
            .expect("resize pass");
        let after_resize = write_total(&ui);
        assert!(
            after_resize > before,
            "a resize still recomputes and applies changed geometry"
        );
        ui.compute_layout(window, 800.0, 300.0)
            .expect("repeat pass");
        assert_eq!(
            write_total(&ui),
            after_resize,
            "repeating the same pass writes nothing"
        );
    }

    #[test]
    fn layout_schedule_drops_removed_widgets() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        ui.compute_layout(window, 100.0, 100.0).expect("pass");
        assert!(ui.layout_dirty.is_empty());

        let label = ui.create(WidgetKind::Label, Some("l")).expect("label");
        ui.attach(window, label).expect("attach");
        assert!(ui.layout_dirty.contains(&label));
        ui.remove(label).expect("remove");
        assert!(
            ui.layout_dirty.is_empty(),
            "a removed widget leaves no schedule entry"
        );
    }

    #[test]
    fn keyed_rows_preserve_selection_and_reanchor_by_key() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::DataList, Some("rows")).expect("list");
        let first = [
            RowSet::new(1, &["Backlog"]),
            RowSet::new(2, &["Doing"]),
            RowSet::new(3, &["Done"]),
        ];
        let delta = ui.set_rows_keyed(list, &first).expect("first apply");
        assert_eq!(
            delta,
            RowDelta {
                inserted: 3,
                updated: 0,
                removed: 0,
                moved: 0,
                unchanged: 0,
            }
        );
        assert_eq!(
            ui.widget(list).expect("spec").data_list_items,
            vec!["Backlog".to_owned(), "Doing".to_owned(), "Done".to_owned()]
        );

        // Identical rows are free: empty delta with no row write.
        let writes = ui.backend().row_writes.get(&list).copied().unwrap_or(0);
        let delta = ui.set_rows_keyed(list, &first).expect("no-op apply");
        assert!(delta.is_noop());
        assert_eq!(
            ui.backend().row_writes.get(&list).copied().unwrap_or(0),
            writes,
            "a no-op keyed apply performs no backend write"
        );

        // Select key 2 through the index path and pin the top visible row to
        // key 1; a reorder must follow both by identity.
        ui.set_selected_index(list, 1).expect("select");
        assert_eq!(ui.selected_row_key(list), Some(RowKey(2)));
        ui.backend_mut().scroll_anchors.insert(list, 0);
        let reordered = [
            RowSet::new(3, &["Done"]),
            RowSet::new(1, &["Backlog"]),
            RowSet::new(2, &["Doing"]),
        ];
        let delta = ui.set_rows_keyed(list, &reordered).expect("reorder");
        assert_eq!(
            delta,
            RowDelta {
                inserted: 0,
                updated: 0,
                removed: 0,
                moved: 3,
                unchanged: 0,
            }
        );
        assert_eq!(
            ui.widget(list).expect("spec").selected_index,
            Some(2),
            "the selection follows its key to the new index"
        );
        assert_eq!(ui.selected_row_key(list), Some(RowKey(2)));
        assert_eq!(
            ui.backend().scroll_requests,
            vec![(list, 1)],
            "the anchor key re-anchors at its new index"
        );
        let event = ui.poll_event().expect("poll").expect("selection event");
        assert_eq!(
            event,
            UiEvent::SelectionChanged {
                widget_id: list,
                selected: Some("Doing".to_owned()),
                index: Some(2),
            }
        );
        assert_eq!(ui.visible_anchor(list).expect("anchor"), Some(RowKey(1)));

        // Removing the selected key clears it, emits the clear, and records
        // the lane's native clear.
        let without_doing = [RowSet::new(3, &["Done"]), RowSet::new(1, &["Backlog"])];
        let delta = ui
            .set_rows_keyed(list, &without_doing)
            .expect("remove selected");
        assert_eq!(delta.removed, 1);
        assert_eq!(ui.widget(list).expect("spec").selected_index, None);
        assert_eq!(ui.selected_row_key(list), None);
        assert_eq!(ui.backend().selection_clears, vec![list]);
        let event = ui.poll_event().expect("poll").expect("clear event");
        assert_eq!(
            event,
            UiEvent::SelectionChanged {
                widget_id: list,
                selected: None,
                index: None,
            }
        );

        // Duplicate keys reject the apply without touching rows or selection.
        let before = ui.widget(list).cloned();
        assert_eq!(
            ui.set_rows_keyed(list, &[RowSet::new(5, &["x"]), RowSet::new(5, &["y"])]),
            Err(GuiError::Backend("duplicate row key".to_owned()))
        );
        assert_eq!(ui.widget(list), before.as_ref());
    }

    #[test]
    fn keyed_rows_filter_multi_selection_by_key() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::ListView, Some("rows")).expect("list");
        let rows = [
            RowSet::new(1, &["a"]),
            RowSet::new(2, &["b"]),
            RowSet::new(3, &["c"]),
        ];
        ui.set_rows_keyed(list, &rows).expect("apply");
        ui.set_selected_indices(list, &[0, 2])
            .expect("multi select");

        // Key 3 is dropped: key 1 survives at index 0, and the multi event
        // reports the filtered index set exactly once.
        let delta = ui
            .set_rows_keyed(list, &[RowSet::new(1, &["a"]), RowSet::new(2, &["b"])])
            .expect("apply");
        assert_eq!(delta.removed, 1);
        assert_eq!(ui.widget(list).expect("spec").selected_indices, vec![0]);
        let event = ui.poll_event().expect("poll").expect("multi event");
        assert_eq!(
            event,
            UiEvent::MultiSelectionChanged {
                widget_id: list,
                indices: vec![0],
            }
        );

        // A direct clear empties the selection and emits the clear shape.
        ui.set_selected_index(list, 0).expect("select");
        ui.clear_selection(list).expect("clear");
        assert_eq!(ui.widget(list).expect("spec").selected_index, None);
        assert_eq!(
            ui.widget(list).expect("spec").selected_indices,
            Vec::<usize>::new()
        );
        assert_eq!(ui.selected_row_key(list), None);
        let event = ui.poll_event().expect("poll").expect("clear event");
        assert_eq!(
            event,
            UiEvent::SelectionChanged {
                widget_id: list,
                selected: None,
                index: None,
            }
        );
    }

    #[test]
    fn keyed_rows_cover_grids_and_reject_other_kinds() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let grid = ui.create(WidgetKind::DataGrid, Some("grid")).expect("grid");
        let delta = ui
            .set_rows_keyed(grid, &[RowSet::new(1, &["r1c1", "r1c2"])])
            .expect("apply");
        assert_eq!(delta.inserted, 1);
        assert_eq!(
            ui.widget(grid)
                .expect("spec")
                .data_grid_rows
                .as_ref()
                .clone(),
            vec![vec!["r1c1".to_owned(), "r1c2".to_owned()]]
        );
        // A widget without keyed rows has no anchor to report, and nothing
        // is scrolled when no anchor is observable.
        assert_eq!(ui.visible_anchor(grid).expect("anchor"), None);
        assert!(ui.backend().scroll_requests.is_empty());

        let button = ui.create(WidgetKind::Button, Some("b")).expect("button");
        assert_eq!(
            ui.set_rows_keyed(button, &[RowSet::new(1, &["x"])])
                .expect_err("button rejected"),
            GuiError::UnsupportedWidget("set_rows_keyed")
        );
        assert_eq!(
            ui.clear_selection(button).expect_err("button rejected"),
            GuiError::UnsupportedWidget("clear_selection")
        );
        assert_eq!(
            ui.visible_anchor(button).expect_err("button rejected"),
            GuiError::UnsupportedWidget("visible_anchor")
        );
        assert_eq!(
            ui.scroll_to_row(button, 0).expect_err("button rejected"),
            GuiError::UnsupportedWidget("visible_anchor")
        );
    }

    #[test]
    fn scroll_to_row_moves_the_mock_anchor() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let list = ui.create(WidgetKind::DataList, None).expect("list");
        ui.set_data_list_items(list, &["a".into(), "b".into(), "c".into()])
            .expect("items");
        ui.scroll_to_row(list, 2).expect("scroll");
        assert_eq!(
            ui.backend().scroll_requests,
            vec![(list, 2)],
            "Ui::scroll_to_row is recorded on the mock"
        );
        assert_eq!(
            ui.backend().visible_anchor_index(list).expect("anchor"),
            Some(2)
        );
    }

    #[test]
    fn keyed_rows_feed_a_columned_list_view_through_list_rows() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui
            .create(WidgetKind::ListView, Some("Files"))
            .expect("list");
        ui.set_list_columns(list, &[ColumnSpec::new("Name"), ColumnSpec::new("Size")])
            .expect("columns");

        let delta = ui
            .set_rows_keyed(
                list,
                &[
                    RowSet::new(1, &["a.txt", "12 KB"]),
                    RowSet::new(2, &["b.txt", "8 KB"]),
                ],
            )
            .expect("keyed rows");
        assert_eq!(delta.inserted, 2);

        // The columned lane renders `list_rows`; the single-column model must
        // not be the one updated behind its back.
        let spec = ui.widget(list).expect("spec");
        assert_eq!(
            spec.list_rows,
            vec![
                vec!["a.txt".to_owned(), "12 KB".to_owned()],
                vec!["b.txt".to_owned(), "8 KB".to_owned()],
            ]
        );
        assert!(spec.data_list_items.is_empty());

        // Selection follows the keyed rows as usual.
        ui.set_selected_index(list, 1).expect("select");
        assert_eq!(ui.selected_row_key(list), Some(RowKey(2)));

        // A no-column ListView keeps the single-column contract.
        let plain = ui
            .create(WidgetKind::ListView, Some("Plain"))
            .expect("plain list");
        ui.set_rows_keyed(plain, &[RowSet::new(7, &["only"])])
            .expect("plain keyed rows");
        assert_eq!(
            ui.widget(plain).expect("spec").data_list_items,
            vec!["only".to_owned()]
        );
        assert!(ui.widget(plain).expect("spec").list_rows.is_empty());
    }

    #[test]
    fn list_columns_and_rows_update_spec_and_mock_record() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui
            .create(WidgetKind::ListView, Some("Files"))
            .expect("list");
        let columns = [
            ColumnSpec::new("Name"),
            ColumnSpec::new("Size").with_width(80),
        ];
        ui.set_list_columns(list, &columns).expect("columns");
        ui.set_list_rows(list, &[vec!["a.txt".to_owned(), "12 KB".to_owned()]])
            .expect("rows");

        let spec = ui.widget(list).expect("spec");
        assert_eq!(spec.list_columns, columns);
        assert_eq!(
            spec.list_rows,
            vec![vec!["a.txt".to_owned(), "12 KB".to_owned()]]
        );
        let native = ui.backend().created.get(&list).expect("native record");
        assert_eq!(native.list_columns, columns);

        // The columned contract is ListView-only; other kinds keep the
        // typed guard and leave the model untouched.
        let button = ui.create(WidgetKind::Button, Some("b")).expect("button");
        assert_eq!(
            ui.set_list_columns(button, &columns)
                .expect_err("button rejected"),
            GuiError::UnsupportedWidget("set_list_columns")
        );
        assert_eq!(
            ui.set_list_rows(button, &[]).expect_err("button rejected"),
            GuiError::UnsupportedWidget("set_list_rows")
        );
        assert!(ui.widget(button).expect("spec").list_columns.is_empty());
    }

    #[test]
    fn menu_item_callback_requires_existing_item() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let err = ui
            .on_menu_item_selected(MenuItemId(999), || {})
            .expect_err("unknown menu item should be rejected");

        assert_eq!(
            err,
            GuiError::Backend("Menu item not found: 999".to_owned())
        );
    }

    #[test]
    fn add_menu_item_with_shortcut_registers_backend_shortcut() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let menu = ui.create_menu().expect("menu should be created");
        let item = ui
            .add_menu_item_with_shortcut(menu, "Quit", Some("Ctrl+Q"))
            .expect("menu item should be created");

        assert_eq!(
            ui.backend().menu_shortcuts.get(&item).cloned(),
            Some("Ctrl+Q".to_owned())
        );
    }

    #[test]
    fn set_selected_indices_supports_multi_select_lists() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::ListView, None).expect("list created");
        ui.set_selected_indices(list, &[0, 2])
            .expect("multi select set");
        assert_eq!(ui.widget(list).unwrap().selected_indices, vec![0, 2]);

        let button = ui
            .create(WidgetKind::Button, Some("b"))
            .expect("button created");
        let err = ui
            .set_selected_indices(button, &[0])
            .expect_err("button rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_selected_indices"));
    }

    #[test]
    fn set_tree_items_populates_tree_view_and_rejects_others() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let tree = ui.create(WidgetKind::TreeView, None).expect("tree created");
        let items = vec![
            TreeItem::new("Documents").with_child(TreeItem::new("Archive")),
            TreeItem::new("Downloads"),
        ];
        ui.set_tree_items(tree, &items).expect("tree items set");
        assert_eq!(ui.widget(tree).unwrap().tree_items, items);
        assert_eq!(
            items[0].indented_rows(),
            vec!["Documents".to_owned(), "  Archive".to_owned()]
        );

        let button = ui
            .create(WidgetKind::Button, Some("b"))
            .expect("button created");
        let err = ui
            .set_tree_items(button, &items)
            .expect_err("button rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_tree_items"));
    }

    #[test]
    fn set_container_direction_rejects_non_container() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        let err = ui
            .set_container_direction(button, ContainerDirection::Horizontal)
            .expect_err("non-container should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("set_container_direction"));
    }

    #[test]
    fn set_container_scroll_rejects_non_container() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        let err = ui
            .set_container_scroll(button, true, false)
            .expect_err("non-container should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("set_container_scroll"));
    }

    #[test]
    fn set_container_gap_and_padding_update_spec_and_layout() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let container = ui
            .create(WidgetKind::Container, None)
            .expect("container should be created");

        ui.set_container_gap(container, 6).expect("set gap");
        ui.set_container_padding(container, 10)
            .expect("set padding");
        assert_eq!(
            ui.widget(container).and_then(|spec| spec.container_gap),
            Some(6)
        );
        assert_eq!(
            ui.widget(container).and_then(|spec| spec.container_padding),
            Some(10)
        );

        // The layout tree stays in sync for `compute_layout` (parity
        // with `set_container_direction`).
        let node = ui
            .layout_nodes
            .get(&container)
            .copied()
            .expect("layout node");
        let style = ui.layout_tree.style(node).expect("layout style").clone();
        assert_eq!(
            style.gap.width,
            crate::layout::LengthPercentage::length(6.0)
        );
        assert_eq!(
            style.gap.height,
            crate::layout::LengthPercentage::length(6.0)
        );
        assert_eq!(
            style.padding.left,
            crate::layout::LengthPercentage::length(10.0)
        );
        assert_eq!(
            style.padding.bottom,
            crate::layout::LengthPercentage::length(10.0)
        );

        // Negative values clamp to zero instead of erroring.
        ui.set_container_gap(container, -4).expect("clamped gap");
        ui.set_container_padding(container, -9)
            .expect("clamped padding");
        assert_eq!(
            ui.widget(container).and_then(|spec| spec.container_gap),
            Some(0)
        );
        assert_eq!(
            ui.widget(container).and_then(|spec| spec.container_padding),
            Some(0)
        );
        let style = ui.layout_tree.style(node).expect("layout style").clone();
        assert_eq!(
            style.gap.width,
            crate::layout::LengthPercentage::length(0.0)
        );
        assert_eq!(
            style.padding.top,
            crate::layout::LengthPercentage::length(0.0)
        );
    }

    #[test]
    fn set_container_gap_and_padding_reject_non_container() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("button"))
            .expect("button should be created");

        assert!(matches!(
            ui.set_container_gap(button, 4),
            Err(GuiError::UnsupportedWidget("set_container_gap"))
        ));
        assert!(matches!(
            ui.set_container_padding(button, 4),
            Err(GuiError::UnsupportedWidget("set_container_padding"))
        ));

        #[cfg(feature = "widgets-containers")]
        {
            // SplitPane keeps its ratio semantics and stays outside the row.
            let split = ui
                .create(WidgetKind::SplitPane, None)
                .expect("split pane should be created");
            assert!(matches!(
                ui.set_container_gap(split, 4),
                Err(GuiError::UnsupportedWidget("set_container_gap"))
            ));
        }
    }

    #[test]
    fn set_container_scroll_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let container = ui
            .create(WidgetKind::Container, None)
            .expect("container should be created");

        ui.set_container_scroll(container, true, true)
            .expect("set container scroll should succeed");

        let Some(spec) = ui.widget(container) else {
            panic!("container spec should exist");
        };
        assert!(spec.container_scroll_vertical);
        assert!(spec.container_scroll_horizontal);
    }

    #[test]
    fn set_size_accepts_non_button_widget() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        ui.set_size(label, 120, 40)
            .expect("set size should support non-button widgets");
        assert_eq!(ui.widget(label).and_then(|spec| spec.size), Some((120, 40)));
    }

    #[test]
    fn set_size_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        ui.set_size(button, 140, 44)
            .expect("set size should succeed");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.size),
            Some((140, 44))
        );
        assert_eq!(
            ui.backend().created.get(&button).and_then(|spec| spec.size),
            Some((140, 44))
        );
    }

    #[test]
    fn set_size_rejects_non_positive_dimensions() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        let err = ui
            .set_size(button, 0, 44)
            .expect_err("non-positive size should be rejected");

        assert_eq!(
            err,
            GuiError::Backend("Widget size must be positive".to_owned())
        );
    }

    /// An app-requested size must survive a `compute_layout`
    /// pass instead of losing to layout's computed value (the
    /// `gui_photo_gallery` tile overwrite). The column parent stretches
    /// auto-sized children on the cross axis, so without the layout sync the
    /// request would be recomputed away.
    #[test]
    fn set_size_survives_a_compute_layout_pass() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui
            .create(WidgetKind::Container, Some("column"))
            .expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        let tile = ui.create(WidgetKind::Label, Some("tile")).expect("tile");
        ui.attach(window, column).expect("attach column");
        ui.attach(column, tile).expect("attach tile");

        ui.set_size(tile, 160, 120).expect("tile size");
        ui.compute_layout(window, 800.0, 600.0).expect("pass");

        assert_eq!(
            ui.widget(tile).and_then(|spec| spec.size),
            Some((160, 120)),
            "the spec keeps the requested size through the pass"
        );
        assert_eq!(
            ui.backend().created.get(&tile).and_then(|spec| spec.size),
            Some((160, 120)),
            "the backend receives the requested size, not a rewrite"
        );
        let node = *ui.layout_nodes.get(&tile).expect("layout node");
        let layout = ui.layout_tree.layout(node).expect("layout");
        assert_eq!(
            (layout.width, layout.height),
            (160.0, 120.0),
            "layout computes the requested size, so later passes agree"
        );
    }

    /// Imperative `set_size`, spec-based `create_with` and
    /// declarative `Node::size` authoring must produce the same result.
    #[test]
    #[cfg(all(feature = "declarative", feature = "widgets-media"))]
    fn size_authoring_paths_lay_out_alike() {
        use crate::declarative::{DeclarativeUi, Image as NodeImage, Window as NodeWindow};

        // Imperative and spec-based authoring side by side.
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui
            .create(WidgetKind::Container, Some("column"))
            .expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        ui.attach(window, column).expect("attach column");

        let imperative = ui.create(WidgetKind::Image, None).expect("imperative");
        ui.attach(column, imperative).expect("attach imperative");
        ui.set_size(imperative, 160, 120).expect("imperative size");

        let spec_based = ui
            .create_with(WidgetKind::Image, |spec| spec.size = Some((160, 120)))
            .expect("spec-based");
        ui.attach(column, spec_based).expect("attach spec-based");

        // Declarative authoring writes the layout style directly.
        let mut node_ui = Ui::new(MockBackend::default());
        let mut declarative = WidgetId(0);
        let mut tree = NodeWindow::new("w").child(
            crate::declarative::Container::vertical().child(
                NodeImage::new()
                    .size(160.0, 120.0)
                    .bind_id(&mut declarative),
            ),
        );
        let node_root = node_ui.render(&mut tree).expect("render");
        drop(tree);

        ui.compute_layout(window, 800.0, 600.0)
            .expect("imperative pass");
        node_ui
            .compute_layout(node_root, 800.0, 600.0)
            .expect("declarative pass");

        let layout_size = |ui: &Ui<MockBackend>, id: WidgetId| {
            let node = *ui.layout_nodes.get(&id).expect("layout node");
            let layout = ui.layout_tree.layout(node).expect("layout");
            (layout.width, layout.height)
        };

        for id in [imperative, spec_based] {
            assert_eq!(
                ui.widget(id).and_then(|spec| spec.size),
                Some((160, 120)),
                "imperative and spec-based requests keep their size"
            );
            assert_eq!(layout_size(&ui, id), (160.0, 120.0));
        }
        assert_eq!(
            node_ui.widget(declarative).and_then(|spec| spec.size),
            Some((160, 120)),
            "the declarative leaf lands on the same spec size"
        );
        assert_eq!(
            layout_size(&node_ui, declarative),
            (160.0, 120.0),
            "the declarative leaf lands on the same layout geometry"
        );
    }

    /// Computed geometry is pass output, not an app request - an
    /// auto-sized leaf must keep recomputing with the window instead of
    /// having the last pass's size pinned into its layout style.
    #[test]
    fn computed_sizes_do_not_pin_auto_axes_into_layout() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let label = ui
            .create(WidgetKind::Label, Some("stretch"))
            .expect("label");
        ui.attach(window, label).expect("attach");

        ui.compute_layout(window, 800.0, 600.0).expect("first pass");
        let node = *ui.layout_nodes.get(&label).expect("layout node");
        let first = ui.layout_tree.layout(node).expect("layout");
        assert_eq!((first.width, first.height), (800.0, 600.0));

        ui.compute_layout(window, 800.0, 300.0)
            .expect("shorter pass");
        let second = ui.layout_tree.layout(node).expect("layout");
        assert_eq!(
            second.height, 300.0,
            "the auto leaf follows the window on the next pass"
        );
    }

    #[test]
    fn set_position_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Move"))
            .expect("button should be created");

        ui.set_position(button, 18, 26)
            .expect("set position should succeed");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.position),
            Some((18, 26))
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&button)
                .and_then(|spec| spec.position),
            Some((18, 26))
        );
    }

    #[test]
    fn set_background_color_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        let color = Color::rgb(12, 34, 56);

        ui.set_background_color(label, color)
            .expect("set background color should succeed");

        assert_eq!(
            ui.widget(label).and_then(|spec| spec.background_color),
            Some(color)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&label)
                .and_then(|spec| spec.background_color),
            Some(color)
        );
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn set_alert_level_rejects_non_alert_dialog() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_alert_level(label, AlertLevel::Warning)
            .expect_err("non-alert widget should be rejected");

        assert_eq!(err, GuiError::UnsupportedWidget("set_alert_level"));
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn set_alert_level_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let alert = ui
            .create(WidgetKind::AlertDialog, Some("Something happened"))
            .expect("alert should be created");

        ui.set_alert_level(alert, AlertLevel::Error)
            .expect("set alert level should succeed");

        assert_eq!(
            ui.widget(alert).and_then(|spec| spec.alert_level),
            Some(AlertLevel::Error)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&alert)
                .and_then(|spec| spec.alert_level),
            Some(AlertLevel::Error)
        );
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn set_data_list_items_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let data_list = ui
            .create(WidgetKind::DataList, None)
            .expect("data list should be created");
        let items = vec!["Alpha".to_owned(), "Beta".to_owned()];

        ui.set_data_list_items(data_list, &items)
            .expect("set data list items should succeed");

        assert_eq!(
            ui.widget(data_list)
                .map(|spec| spec.data_list_items.clone())
                .unwrap_or_default(),
            items
        );
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn set_tab_items_updates_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let tabs = ui
            .create(WidgetKind::Tabs, None)
            .expect("tabs should be created");
        let labels = vec!["General".to_owned(), "Editor".to_owned()];

        ui.set_tab_items(tabs, &labels)
            .expect("set tab items should succeed");

        assert_eq!(
            ui.widget(tabs)
                .map(|spec| spec.tab_items.clone())
                .unwrap_or_default(),
            labels
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&tabs)
                .map(|spec| spec.tab_items.clone())
                .unwrap_or_default(),
            labels
        );
    }

    #[test]
    fn set_tab_items_rejects_unsupported_kind() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("Not tabs"))
            .expect("label should be created");

        assert!(matches!(
            ui.set_tab_items(label, &["Nope".to_owned()]),
            Err(GuiError::UnsupportedWidget("set_tab_items"))
        ));
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn test_containers_widgets_and_setters_contract() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let sep = ui.create(WidgetKind::Separator, None).expect("separator");
        assert_eq!(ui.widget(sep).map(|s| s.kind), Some(WidgetKind::Separator));

        let group = ui
            .create(WidgetKind::GroupBox, Some("Options"))
            .expect("group");
        assert_eq!(ui.widget(group).map(|s| s.kind), Some(WidgetKind::GroupBox));

        let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs");
        assert_eq!(ui.widget(tabs).map(|s| s.kind), Some(WidgetKind::Tabs));
        ui.set_tab_items(tabs, &["Tab A".to_string(), "Tab B".to_string()])
            .expect("tab items");
        assert_eq!(
            ui.widget(tabs).unwrap().tab_items,
            vec!["Tab A".to_string(), "Tab B".to_string()]
        );
        ui.set_selected_index(tabs, 1).expect("selected index");
        assert_eq!(ui.widget(tabs).unwrap().selected_index, Some(1));

        let split = ui
            .create_with(WidgetKind::SplitPane, |s| {
                s.split_ratio = Some(70);
                s.container_direction = Some(ContainerDirection::Horizontal);
            })
            .expect("split pane");
        assert_eq!(
            ui.widget(split).map(|s| s.kind),
            Some(WidgetKind::SplitPane)
        );
        assert_eq!(ui.widget(split).and_then(|s| s.split_ratio), Some(70));

        let alert = ui
            .create(WidgetKind::AlertDialog, Some("Caution"))
            .expect("alert");
        assert_eq!(
            ui.widget(alert).map(|s| s.kind),
            Some(WidgetKind::AlertDialog)
        );
        ui.set_alert_level(alert, AlertLevel::Warning)
            .expect("alert level");
        assert_eq!(
            ui.widget(alert).and_then(|s| s.alert_level),
            Some(AlertLevel::Warning)
        );
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn data_grid_clipboard_round_trip() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let source = ui
            .create(WidgetKind::DataGrid, None)
            .expect("source grid should be created");
        let target = ui
            .create(WidgetKind::DataGrid, None)
            .expect("target grid should be created");

        let rows = vec![
            vec!["A1".to_owned(), "B1".to_owned()],
            vec!["A2".to_owned(), "B2".to_owned()],
        ];
        ui.set_data_grid_rows(source, &rows)
            .expect("source rows should be set");

        ui.copy_to_clipboard(source).expect("copy should succeed");
        ui.paste_from_clipboard(target)
            .expect("paste should succeed");

        assert_eq!(
            ui.widget(target)
                .map(|spec| spec.data_grid_rows.as_ref().clone())
                .unwrap_or_default(),
            rows
        );
    }

    #[test]
    fn clipboard_rejects_unsupported_widgets() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("nope"))
            .expect("button should be created");

        let err = ui
            .copy_to_clipboard(button)
            .expect_err("non-clipboard widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("copy_to_clipboard"));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn clipboard_round_trips_text_widgets_and_labels() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("0"))
            .expect("label should be created");
        let input = ui
            .create(WidgetKind::TextInput, None)
            .expect("input should be created");

        ui.set_text(label, "42 + 7").expect("label text");

        ui.copy_to_clipboard(label).expect("copy should succeed");
        ui.paste_from_clipboard(input)
            .expect("paste should succeed");
        assert_eq!(
            ui.widget(input).and_then(|spec| spec.text.clone()),
            Some("42 + 7".to_owned())
        );

        // Pasting back into a label replaces its text (calculator use case).
        ui.set_text(input, "clear").expect("input text");
        ui.copy_to_clipboard(input).expect("copy from input");
        ui.paste_from_clipboard(label).expect("paste into label");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.clone()),
            Some("clear".to_owned())
        );
    }

    #[test]
    fn create_all_tier_widget_kinds_on_mock_backend() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let kinds = [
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
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog,
        ];

        for kind in kinds {
            let id = ui
                .create(kind, Some("demo"))
                .expect("new widget kind should be creatable");
            assert_eq!(ui.widget(id).map(|spec| spec.kind), Some(kind));
        }
    }

    /// `create_with` carries a full creation-time spec to the backend
    /// and keeps the `Ui`-allocated id authoritative.
    #[test]
    fn create_with_applies_creation_time_spec_and_keeps_the_allocated_id() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let id = ui
            .create_with(WidgetKind::Toolbar, |spec| {
                // The allocated id is authoritative, so a stray write is ignored.
                spec.id = WidgetId(9_999);
                spec.text = Some("Strip".to_owned());
                spec.toolbar_orientation = ToolbarOrientation::Vertical;
                spec.toolbar_items = vec![ToolbarItem::tool(ToolId(1), "New")];
                spec.background_color = Some(Color::rgb(10, 20, 30));
                spec.selected_index = Some(2);
            })
            .expect("spec-based creation succeeds on Mock");

        assert_ne!(id, WidgetId(9_999), "the Ui allocates the id");
        let spec = ui.widget(id).expect("the spec is stored");
        assert_eq!(spec.text.as_deref(), Some("Strip"));
        assert_eq!(spec.toolbar_orientation, ToolbarOrientation::Vertical);
        assert_eq!(spec.toolbar_items.len(), 1);
        assert_eq!(spec.background_color, Some(Color::rgb(10, 20, 30)));
        assert_eq!(spec.selected_index, Some(2));

        // The backend receives the same configured spec at creation time.
        let recorded = ui
            .backend()
            .created
            .get(&id)
            .expect("the Mock backend records the created spec");
        assert_eq!(recorded.toolbar_orientation, ToolbarOrientation::Vertical);
        assert_eq!(recorded.toolbar_items.len(), 1);
        assert_eq!(recorded.background_color, Some(Color::rgb(10, 20, 30)));
    }

    /// Text selection is mirrored in the spec and forwarded to the
    /// backend, and non-text kinds are rejected with the operation name.
    #[test]
    #[cfg(feature = "widgets-text")]
    fn set_text_selection_records_on_text_controls_only() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let input = ui
            .create(WidgetKind::TextInput, Some("report.txt"))
            .expect("input");
        let area = ui.create(WidgetKind::TextArea, None).expect("area");
        let button = ui.create(WidgetKind::Button, Some("OK")).expect("button");
        let rich = ui
            .create(WidgetKind::RichText, Some("🦀 alpha"))
            .expect("rich");
        ui.set_text_selection(rich, 2, 7)
            .expect("RichText supports selection jumps");
        assert_eq!(ui.widget(rich).unwrap().text_selection, Some((2, 7)));
        assert!(matches!(
            ui.text_selection(rich),
            Err(GuiError::UnsupportedCapability(_))
        ));
        assert!(matches!(
            ui.text_selection(button),
            Err(GuiError::UnsupportedWidget(_))
        ));
        assert_eq!(
            ui.text_selection(WidgetId(u64::MAX)),
            Err(GuiError::WidgetNotFound(u64::MAX))
        );
        ui.set_spell_check(rich, true)
            .expect("native checking flag forwarded");
        assert_eq!(ui.backend().spell_check.get(&rich), Some(&true));
        assert!(matches!(
            ui.set_spell_check(button, true),
            Err(GuiError::UnsupportedWidget(_))
        ));

        ui.set_text_selection(input, 0, 6)
            .expect("selection applies to text inputs");
        ui.set_text_selection(area, 2, 4)
            .expect("selection applies to text areas");

        assert_eq!(
            ui.widget(input).and_then(|spec| spec.text_selection),
            Some((0, 6))
        );
        assert_eq!(
            ui.widget(area).and_then(|spec| spec.text_selection),
            Some((2, 4))
        );
        // The Mock backend records the same range on its created spec.
        assert_eq!(
            ui.backend()
                .created
                .get(&input)
                .and_then(|spec| spec.text_selection),
            Some((0, 6))
        );

        let err = ui
            .set_text_selection(button, 0, 1)
            .expect_err("buttons have no text selection");
        assert_eq!(err, GuiError::UnsupportedWidget("set_text_selection"));

        let err = ui
            .set_text_selection(input, 4, 2)
            .expect_err("reversed ranges are rejected");
        assert_eq!(
            err,
            GuiError::Backend("Text selection start must be <= end".to_owned())
        );
    }

    /// The icon role is mirrored in the spec and
    /// forwarded to the backend for button-capable kinds, cleared by `None`,
    /// and non-button kinds are rejected with the operation name.
    #[test]
    fn set_font_validates_and_records_on_supported_widgets() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("Preview"))
            .expect("label");
        let window = ui.create(WidgetKind::Window, Some("Win")).expect("window");
        let font = FontDescriptor::new("Helvetica", 16.0);

        ui.set_font(label, Some(&font)).expect("set font");
        assert_eq!(ui.widget(label).unwrap().font.as_ref(), Some(&font));

        ui.set_font(label, None).expect("clear font");
        assert_eq!(ui.widget(label).unwrap().font, None);

        let invalid = FontDescriptor::new("", 12.0);
        assert!(ui.set_font(label, Some(&invalid)).is_err());
        assert_eq!(
            ui.set_font(window, Some(&font)),
            Err(GuiError::UnsupportedWidget("set_font"))
        );
    }

    #[cfg(feature = "widgets-data")]
    #[test]
    fn set_row_icons_records_on_list_widgets_only() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::DataList, None).expect("list");
        let view = ui.create(WidgetKind::ListView, None).expect("view");
        let label = ui.create(WidgetKind::Label, Some("Text")).expect("label");
        let icons = vec![Some(IconRole::Folder), Some(IconRole::File), None];

        ui.set_row_icons(list, &icons).expect("datalist icons");
        ui.set_row_icons(view, &icons).expect("listview icons");
        assert_eq!(ui.widget(list).unwrap().row_icons, icons);
        assert_eq!(ui.widget(view).unwrap().row_icons, icons);
        assert_eq!(
            ui.set_row_icons(label, &icons),
            Err(GuiError::UnsupportedWidget("set_row_icons"))
        );
    }

    #[test]
    fn set_icon_records_on_button_capable_widgets_only() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui.create(WidgetKind::Button, Some("Save")).expect("button");
        #[cfg(feature = "widgets-pickers")]
        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("Open File..."))
            .expect("chooser");
        let label = ui.create(WidgetKind::Label, Some("status")).expect("label");

        ui.set_icon(button, Some(IconRole::Save))
            .expect("buttons accept a role");
        #[cfg(feature = "widgets-pickers")]
        ui.set_icon(chooser, Some(IconRole::Open))
            .expect("file chooser buttons accept a role");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.icon),
            Some(IconRole::Save)
        );
        #[cfg(feature = "widgets-pickers")]
        assert_eq!(
            ui.widget(chooser).and_then(|spec| spec.icon),
            Some(IconRole::Open)
        );
        // The Mock backend records the same role on its created spec.
        assert_eq!(
            ui.backend().created.get(&button).and_then(|spec| spec.icon),
            Some(IconRole::Save)
        );

        ui.set_icon(button, None).expect("None clears the role");
        assert_eq!(ui.widget(button).and_then(|spec| spec.icon), None);
        assert_eq!(
            ui.backend().created.get(&button).and_then(|spec| spec.icon),
            None
        );

        let err = ui
            .set_icon(label, Some(IconRole::Save))
            .expect_err("labels have no button art");
        assert_eq!(err, GuiError::UnsupportedWidget("set_icon"));
    }

    #[test]
    fn data_grid_metric_overrides_record_and_reject_non_grids() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, None).expect("window");
        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");

        ui.set_data_grid_col_width(grid, 0, 220)
            .expect("width records");
        ui.set_data_grid_row_height(grid, 1, 40)
            .expect("height records");
        assert_eq!(
            ui.backend().data_grid_col_widths.get(&(grid, 0)),
            Some(&220)
        );
        assert_eq!(
            ui.backend().data_grid_row_heights.get(&(grid, 1)),
            Some(&40)
        );

        // Non-positive values clear the override.
        ui.set_data_grid_col_width(grid, 0, 0)
            .expect("width clears");
        assert_eq!(ui.backend().data_grid_col_widths.get(&(grid, 0)), None);

        // The kind guard mirrors the other grid setters.
        assert!(matches!(
            ui.set_data_grid_col_width(window, 0, 100),
            Err(GuiError::UnsupportedWidget("set_data_grid_col_width"))
        ));
        assert!(matches!(
            ui.set_data_grid_row_height(window, 0, 30),
            Err(GuiError::UnsupportedWidget("set_data_grid_row_height"))
        ));
    }

    #[test]
    fn display_metrics_fixture_records_capabilities_and_change_events() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        // Safe default: no capabilities, no fabricated geometry.
        assert_eq!(ui.display_capabilities(), DisplayCapabilities::none());
        assert!(matches!(
            ui.displays(),
            Err(GuiError::UnsupportedCapability(ref capability)) if capability == "display_metrics"
        ));

        let primary = DisplayInfo::new(
            1,
            "mock-primary",
            crate::DisplayRect::new(0, 0, 1920, 1080),
            crate::DisplayRect::new(0, 0, 1920, 1040),
            1.0,
            true,
        );
        let secondary = DisplayInfo::new(
            2,
            "mock-secondary",
            crate::DisplayRect::new(1920, 0, 1280, 1024),
            crate::DisplayRect::new(1920, 0, 1280, 984),
            1.25,
            false,
        );
        ui.backend_mut()
            .set_displays(vec![primary.clone(), secondary.clone()]);
        assert!(ui.display_capabilities().enumeration);
        assert_eq!(
            ui.displays().expect("fixture enumerates"),
            vec![primary.clone(), secondary.clone()]
        );
        assert_eq!(
            ui.primary_display().expect("primary query"),
            Some(primary.clone())
        );

        // Injection advertises the event support and queues the typed event.
        ui.backend_mut().inject_display_change(secondary.clone());
        assert!(ui.display_capabilities().dpi_change_events);
        assert_eq!(
            ui.poll_event().expect("poll"),
            Some(UiEvent::DisplayChanged {
                display: secondary.clone()
            })
        );

        // Explicit capability control stays available for hostile fixtures.
        ui.backend_mut()
            .set_display_capabilities(DisplayCapabilities::none());
        assert_eq!(ui.display_capabilities(), DisplayCapabilities::none());
        assert_eq!(
            ui.displays().expect("fixture still enumerates"),
            vec![primary, secondary]
        );
    }

    #[test]
    fn numeric_and_metadata_setters_update_widget_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        #[cfg(feature = "widgets-range")]
        let slider = {
            let s = ui
                .create(WidgetKind::Slider, Some("slider"))
                .expect("slider should be created");
            ui.set_range(s, 0, 200).expect("range set");
            ui.set_step(s, 5).expect("step set");
            ui.set_value(s, 55).expect("value set");
            s
        };

        #[cfg(feature = "widgets-containers")]
        let tabs = {
            let tabs = ui
                .create(WidgetKind::Tabs, Some("tabs"))
                .expect("tabs should be created");
            ui.set_selected_index(tabs, 0).expect("selected index set");
            tabs
        };

        #[cfg(feature = "widgets-media")]
        let image = {
            let img = ui
                .create(WidgetKind::Image, None)
                .expect("image should be created");
            ui.set_image_source(img, "./assets/icon.png")
                .expect("image source set");
            img
        };

        #[cfg(feature = "widgets-pickers")]
        let date = ui
            .create(WidgetKind::DatePicker, None)
            .expect("date picker should be created");
        #[cfg(feature = "widgets-pickers")]
        ui.set_date_value(date, "2026-03-06")
            .expect("date value set");

        #[cfg(feature = "widgets-text")]
        let link = ui
            .create(WidgetKind::LinkLabel, Some("Open docs"))
            .expect("link label should be created");
        #[cfg(feature = "widgets-text")]
        ui.set_link_url(link, "https://example.com")
            .expect("link url set");

        #[cfg(feature = "widgets-range")]
        {
            assert_eq!(
                ui.widget(slider).and_then(|spec| spec.range),
                Some((0, 200))
            );
            assert_eq!(ui.widget(slider).and_then(|spec| spec.step), Some(5));
            assert_eq!(ui.widget(slider).and_then(|spec| spec.value), Some(55));
        }
        #[cfg(feature = "widgets-containers")]
        assert_eq!(
            ui.widget(tabs).and_then(|spec| spec.selected_index),
            Some(0)
        );
        #[cfg(feature = "widgets-media")]
        assert_eq!(
            ui.widget(image)
                .and_then(|spec| spec.image_source.as_deref()),
            Some("./assets/icon.png")
        );
        #[cfg(feature = "widgets-pickers")]
        assert_eq!(
            ui.widget(date).and_then(|spec| spec.date_value.as_deref()),
            Some("2026-03-06")
        );
        #[cfg(feature = "widgets-text")]
        assert_eq!(
            ui.widget(link).and_then(|spec| spec.link_url.as_deref()),
            Some("https://example.com")
        );
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn set_checked_updates_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let checkbox = ui
            .create(WidgetKind::Checkbox, Some("I agree"))
            .expect("checkbox should be created");

        ui.set_checked(checkbox, true)
            .expect("set_checked should succeed");

        assert_eq!(
            ui.widget(checkbox).and_then(|spec| spec.checked),
            Some(true)
        );
    }

    #[test]
    fn set_value_rejects_unsupported_kind() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_value(label, 5)
            .expect_err("non-value widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_value"));
    }

    #[test]
    #[cfg(feature = "widgets-range")]
    fn set_value_updates_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .expect("progress bar should be created");

        ui.set_value(progress, 42)
            .expect("set_value should succeed");

        assert_eq!(ui.widget(progress).and_then(|spec| spec.value), Some(42));
    }

    #[test]
    #[cfg(feature = "widgets-range")]
    fn set_range_rejects_inverted_bounds() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let slider = ui
            .create(WidgetKind::Slider, None)
            .expect("slider should be created");

        let err = ui
            .set_range(slider, 10, 5)
            .expect_err("inverted range should be rejected");
        assert_eq!(
            err,
            GuiError::Backend("Widget range min must be <= max".to_owned())
        );
    }

    #[test]
    #[cfg(feature = "widgets-range")]
    fn set_step_rejects_non_positive_value() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let slider = ui
            .create(WidgetKind::Slider, None)
            .expect("slider should be created");

        let err = ui
            .set_step(slider, 0)
            .expect_err("non-positive step should be rejected");
        assert_eq!(
            err,
            GuiError::Backend("Widget step must be positive".to_owned())
        );
    }

    #[test]
    fn set_selected_index_rejects_unsupported_kind() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_selected_index(label, 0)
            .expect_err("non-selection widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_selected_index"));
    }

    #[test]
    fn set_data_grid_rows_rejects_non_grid() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_data_grid_rows(label, &[vec!["x".to_owned()]])
            .expect_err("non-grid widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_data_grid_rows"));
    }

    #[test]
    fn set_data_grid_rows_updates_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("grid should be created");

        let rows = vec![vec!["A".to_owned(), "B".to_owned()]];
        ui.set_data_grid_rows(grid, &rows)
            .expect("set_data_grid_rows should succeed");

        assert_eq!(
            ui.widget(grid)
                .map(|spec| spec.data_grid_rows.as_ref().clone())
                .unwrap_or_default(),
            rows
        );
    }

    #[test]
    #[cfg(feature = "widgets-media")]
    fn set_image_source_rejects_non_image() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_image_source(label, "./icon.png")
            .expect_err("non-image widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_image_source"));
    }

    #[test]
    #[cfg(not(feature = "widgets-media"))]
    fn image_setters_return_unsupported_when_media_is_compiled_out() {
        let mut ui = Ui::new(MockBackend::default());
        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        assert_eq!(
            ui.set_image_source(label, "./icon.png"),
            Err(GuiError::UnsupportedWidget("set_image_source"))
        );
        assert_eq!(
            ui.set_image_fit(label, ImageFit::Contain),
            Err(GuiError::UnsupportedWidget("set_image_fit"))
        );
    }

    #[test]
    #[cfg(feature = "widgets-media")]
    fn set_image_fit_round_trips_and_rejects_non_image() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let image = ui
            .create(WidgetKind::Image, None)
            .expect("image should be created");
        assert_eq!(
            ui.widget(image).map(|spec| spec.image_fit),
            Some(ImageFit::Contain),
            "the default preserves the existing letterbox behavior"
        );

        ui.set_image_fit(image, ImageFit::Cover)
            .expect("set_image_fit should succeed");
        assert_eq!(
            ui.widget(image).map(|spec| spec.image_fit),
            Some(ImageFit::Cover)
        );
        assert_eq!(
            ui.backend().created.get(&image).map(|spec| spec.image_fit),
            Some(ImageFit::Cover),
            "the backend records the mode too"
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        let err = ui
            .set_image_fit(label, ImageFit::Fill)
            .expect_err("non-image widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_image_fit"));
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn set_file_chooser_mode_round_trips_and_rejects_non_chooser() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
            .expect("chooser should be created");
        assert_eq!(
            ui.widget(chooser).map(|spec| spec.file_chooser_mode),
            Some(FileChooserMode::OpenFile),
            "the default keeps the open-file dialog"
        );

        ui.set_file_chooser_mode(chooser, FileChooserMode::PickFolder)
            .expect("set_file_chooser_mode should succeed");
        assert_eq!(
            ui.widget(chooser).map(|spec| spec.file_chooser_mode),
            Some(FileChooserMode::PickFolder)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&chooser)
                .map(|spec| spec.file_chooser_mode),
            Some(FileChooserMode::PickFolder),
            "the backend records the mode too"
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        assert_eq!(
            ui.set_file_chooser_mode(label, FileChooserMode::PickFolder)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_file_chooser_mode")
        );
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn set_color_dialog_data_round_trips_and_rejects_non_dialogs() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let dialog = ui
            .create(WidgetKind::ColorDialog, Some("Pick colour…"))
            .expect("colour dialog should be created");
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.color_dialog_data.as_ref()),
            None,
            "a fresh dialog carries no preferences"
        );

        let mut data = ColorDialogData::new(Rgba::new(4, 5, 6, 255));
        data.push_custom(Rgba::new(7, 8, 9, 255)).unwrap();
        ui.set_color_dialog_data(dialog, data.clone())
            .expect("set_color_dialog_data should succeed");
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.color_dialog_data.as_ref()),
            Some(&data)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&dialog)
                .and_then(|spec| spec.color_dialog_data.as_ref()),
            Some(&data),
            "the backend records the preferences too"
        );

        // The shared palette cap is enforced before anything is recorded.
        let mut oversized = data.clone();
        for index in 0..=crate::MAX_CUSTOM_COLORS {
            oversized.custom.push(Rgba::new(index as u8, 0, 0, 255));
        }
        let error = ui.set_color_dialog_data(dialog, oversized).unwrap_err();
        assert!(
            matches!(error, GuiError::Backend(ref message) if message.contains("at most 16 are supported")),
            "unexpected error: {error:?}"
        );
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.color_dialog_data.as_ref()),
            Some(&data),
            "a rejected update leaves the stored preferences untouched"
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        assert_eq!(
            ui.set_color_dialog_data(label, ColorDialogData::default())
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_color_dialog_data")
        );
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn set_font_dialog_data_round_trips_and_rejects_non_dialogs() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let dialog = ui
            .create(WidgetKind::FontDialog, Some("Pick font…"))
            .expect("font dialog should be created");
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.font_dialog_data.as_ref()),
            None,
            "a fresh dialog carries no preferences"
        );

        let mut data = FontDialogData::new(FontDescriptor::new("Inter", 12.0));
        data.min_size_pt = Some(9.0);
        data.max_size_pt = Some(24.0);
        ui.set_font_dialog_data(dialog, data.clone())
            .expect("set_font_dialog_data should succeed");
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.font_dialog_data.as_ref()),
            Some(&data)
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&dialog)
                .and_then(|spec| spec.font_dialog_data.as_ref()),
            Some(&data),
            "the backend records the preferences too"
        );

        // The shared range validation runs before anything is recorded.
        let mut inverted = data.clone();
        inverted.min_size_pt = Some(30.0);
        inverted.max_size_pt = Some(20.0);
        let error = ui.set_font_dialog_data(dialog, inverted).unwrap_err();
        assert!(
            matches!(error, GuiError::Backend(ref message) if message.contains("inverted")),
            "unexpected error: {error:?}"
        );
        assert_eq!(
            ui.widget(dialog)
                .and_then(|spec| spec.font_dialog_data.as_ref()),
            Some(&data),
            "a rejected update leaves the stored preferences untouched"
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        assert_eq!(
            ui.set_font_dialog_data(
                label,
                FontDialogData::new(FontDescriptor::new("Inter", 12.0))
            )
            .unwrap_err(),
            GuiError::UnsupportedWidget("set_font_dialog_data")
        );
    }

    #[test]
    fn toolbar_setters_round_trip_and_reject_other_kinds() {
        use crate::toolbar::ToolSpec;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let toolbar = ui
            .create(WidgetKind::Toolbar, Some("Main"))
            .expect("toolbar should be created");
        assert!(ui.widget(toolbar).unwrap().toolbar_items.is_empty());
        assert_eq!(
            ui.widget(toolbar).unwrap().toolbar_orientation,
            ToolbarOrientation::Horizontal
        );

        let items = vec![
            ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New")),
            ToolbarItem::Separator,
            ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Bold").with_checkable()),
        ];
        ui.set_toolbar_items(toolbar, items.clone())
            .expect("set_toolbar_items should succeed");
        assert_eq!(ui.widget(toolbar).unwrap().toolbar_items, items);
        assert_eq!(
            ui.backend()
                .created
                .get(&toolbar)
                .map(|spec| spec.toolbar_items.clone()),
            Some(items.clone()),
            "the backend records the rows too"
        );

        ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical)
            .expect("set_toolbar_orientation should succeed");
        assert_eq!(
            ui.widget(toolbar).unwrap().toolbar_orientation,
            ToolbarOrientation::Vertical
        );

        // Model rules run before anything is recorded, and the programmatic
        // state change reports the changed tools without emitting events.
        let dangling = vec![ToolbarItem::Tool(
            ToolSpec::new(ToolId(3), "Center").with_radio_group(ToolId(9)),
        )];
        let error = ui.set_toolbar_items(toolbar, dangling).unwrap_err();
        assert!(
            matches!(error, GuiError::Backend(ref message) if message.contains("radio group")),
            "unexpected error: {error:?}"
        );
        assert_eq!(ui.widget(toolbar).unwrap().toolbar_items, items);
        assert_eq!(
            ui.set_tool_state(toolbar, ToolId(1), true).unwrap_err(),
            GuiError::Backend(crate::toolbar::ToolbarError::NotCheckable(ToolId(1)).to_string())
        );
        assert_eq!(
            ui.set_tool_state(toolbar, ToolId(2), true).unwrap(),
            vec![(ToolId(2), true)]
        );
        ui.update_tool(toolbar, ToolId(1), ToolUpdate::new().with_label("New file"))
            .unwrap();
        assert_eq!(
            crate::toolbar::find_tool(&ui.widget(toolbar).unwrap().toolbar_items, ToolId(1))
                .map(|tool| tool.label.clone()),
            Some("New file".to_owned())
        );
        assert!(
            ui.poll_event().expect("poll_event").is_none(),
            "no events were emitted"
        );

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");
        assert_eq!(
            ui.set_toolbar_items(label, items.clone()).unwrap_err(),
            GuiError::UnsupportedWidget("set_toolbar_items")
        );
        assert_eq!(
            ui.set_toolbar_orientation(label, ToolbarOrientation::Horizontal)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_toolbar_orientation")
        );
        assert_eq!(
            ui.update_tool(label, ToolId(1), ToolUpdate::new()),
            Err(GuiError::UnsupportedWidget("set_toolbar_items"))
        );
    }

    #[test]
    fn set_date_value_rejects_non_date_picker() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_date_value(label, "2026-09-07")
            .expect_err("non-date widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_date_value"));
    }

    #[test]
    fn set_link_url_rejects_non_link_label() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("label"))
            .expect("label should be created");

        let err = ui
            .set_link_url(label, "https://example.com")
            .expect_err("non-link widget should be rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_link_url"));
    }

    #[test]
    fn set_container_direction_updates_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let container = ui
            .create(WidgetKind::Container, None)
            .expect("container should be created");

        ui.set_container_direction(container, ContainerDirection::Horizontal)
            .expect("set_container_direction should succeed");

        assert_eq!(
            ui.widget(container)
                .and_then(|spec| spec.container_direction),
            Some(ContainerDirection::Horizontal)
        );
        // The layout tree follows the imperative API so a later
        // `compute_layout` cannot silently stack the container.
        let node = *ui.layout_nodes.get(&container).expect("layout node");
        let style = ui.layout_tree.style(node).expect("style");
        assert_eq!(style.flex_direction, crate::layout::FlexDirection::Row);

        ui.set_container_direction(container, ContainerDirection::Vertical)
            .expect("set_container_direction should succeed");
        let style = ui.layout_tree.style(node).expect("style");
        assert_eq!(style.flex_direction, crate::layout::FlexDirection::Column);
    }

    #[test]
    fn unset_container_direction_stacks_vertically_like_native_backends() {
        // Figure 12.2 regression: Win32 and Cocoa apply `compute_layout`
        // geometry, so a Container with no explicit direction must stack its
        // children the way GTK/Win32/Cocoa/Web/TUI do natively, not as a row.
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        let first = ui.create(WidgetKind::Button, Some("first")).expect("first");
        let second = ui
            .create(WidgetKind::Button, Some("second"))
            .expect("second");
        ui.attach(window, container).expect("attach container");
        ui.attach(container, first).expect("attach first");
        ui.attach(container, second).expect("attach second");
        for widget in [
            container,
            ui.create(WidgetKind::GroupBox, Some("g")).expect("group"),
        ] {
            let node = *ui.layout_nodes.get(&widget).expect("layout node");
            let style = ui.layout_tree.style(node).expect("style");
            assert_eq!(style.flex_direction, crate::layout::FlexDirection::Column);
        }
        let split = ui.create(WidgetKind::SplitPane, None).expect("split");
        let node = *ui.layout_nodes.get(&split).expect("layout node");
        let style = ui.layout_tree.style(node).expect("style");
        assert_eq!(style.flex_direction, crate::layout::FlexDirection::Row);

        ui.compute_layout(window, 420.0, 380.0).expect("layout");
        let a = ui.layout_rect(first).expect("first rect");
        let b = ui.layout_rect(second).expect("second rect");
        assert!(
            b.y >= a.y + a.height,
            "children of an unset-direction container overlap or share a row: {a:?} vs {b:?}"
        );
    }

    #[test]
    fn set_tooltip_updates_spec_and_backend() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui
            .create(WidgetKind::Button, Some("Run"))
            .expect("button should be created");

        ui.set_tooltip(button, "Run the build")
            .expect("set_tooltip should succeed");

        assert_eq!(
            ui.widget(button).and_then(|spec| spec.tooltip.as_deref()),
            Some("Run the build")
        );
        assert_eq!(
            ui.backend()
                .created
                .get(&button)
                .and_then(|spec| spec.tooltip.as_deref()),
            Some("Run the build")
        );
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn set_accessible_metadata_updates_spec_and_backend() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let canvas = ui
            .create(WidgetKind::Canvas, None)
            .expect("canvas should be created");

        assert_eq!(
            ui.accessibility(canvas).map(|spec| spec.role),
            Some(AccessibleRole::Canvas)
        );

        ui.set_accessible_name(canvas, "Live chart")
            .expect("set_accessible_name should succeed");
        ui.set_accessible_description(canvas, "Renders throughput over time")
            .expect("set_accessible_description should succeed");

        let spec = ui.widget(canvas).expect("widget spec");
        assert_eq!(spec.accessibility.name.as_deref(), Some("Live chart"));
        assert_eq!(
            spec.accessibility.description.as_deref(),
            Some("Renders throughput over time")
        );

        let mock_spec = ui.backend().created.get(&canvas).expect("mock spec");
        assert_eq!(mock_spec.accessibility.name.as_deref(), Some("Live chart"));
        assert_eq!(
            mock_spec.accessibility.description.as_deref(),
            Some("Renders throughput over time")
        );

        let err = ui
            .set_accessible_name(WidgetId(9999), "missing")
            .expect_err("missing widget should fail");
        assert_eq!(err, GuiError::WidgetNotFound(9999));
    }

    #[test]
    #[cfg(all(feature = "widgets-containers", feature = "widgets-text"))]
    fn dynamic_accessible_updates_are_forwarded_to_the_backend() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Notifications"))
            .expect("window");
        let input = ui
            .create(WidgetKind::TextInput, Some("Initial"))
            .expect("text input");
        #[cfg(feature = "widgets-range")]
        let slider = ui.create(WidgetKind::Slider, None).expect("slider");
        let alert = ui
            .create(WidgetKind::AlertDialog, Some("Saved"))
            .expect("alert dialog");
        ui.attach(window, input).expect("attach input");
        #[cfg(feature = "widgets-range")]
        ui.attach(window, slider).expect("attach slider");
        ui.attach(window, alert).expect("attach alert");

        ui.set_text(input, "Updated").expect("update text");
        #[cfg(feature = "widgets-range")]
        ui.set_value(slider, 42).expect("update value");
        ui.focus(input).expect("move focus");
        ui.show(alert).expect("show alert widget");
        ui.show_confirm_dialog("Continue?", "Save first?")
            .expect("show confirm dialog");

        #[cfg(feature = "widgets-range")]
        let expected_notifications = vec![
            (input, AccessibleNotification::TextChanged),
            (slider, AccessibleNotification::ValueChanged),
            (input, AccessibleNotification::FocusChanged),
            (
                alert,
                AccessibleNotification::Announcement("Saved".to_owned()),
            ),
            (
                input,
                AccessibleNotification::Announcement("Continue?. Save first?".to_owned()),
            ),
        ];
        #[cfg(not(feature = "widgets-range"))]
        let expected_notifications = vec![
            (input, AccessibleNotification::TextChanged),
            (input, AccessibleNotification::FocusChanged),
            (
                alert,
                AccessibleNotification::Announcement("Saved".to_owned()),
            ),
            (
                input,
                AccessibleNotification::Announcement("Continue?. Save first?".to_owned()),
            ),
        ];
        assert_eq!(
            ui.backend().posted_accessible_notifications,
            expected_notifications,
        );

        let err = ui
            .set_text(WidgetId(9999), "missing")
            .expect_err("unknown widget is rejected");
        assert_eq!(err, GuiError::WidgetNotFound(9999));
        #[cfg(feature = "widgets-range")]
        assert_eq!(ui.backend().posted_accessible_notifications.len(), 5);
        #[cfg(not(feature = "widgets-range"))]
        assert_eq!(ui.backend().posted_accessible_notifications.len(), 4);
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn focus_traversal_visits_focusable_widgets_in_creation_order() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Form")).expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        let label = ui.create(WidgetKind::Label, Some("Name")).expect("label");
        let name = ui.create(WidgetKind::TextInput, None).expect("text input");
        let save = ui.create(WidgetKind::Button, Some("Save")).expect("button");
        ui.attach(window, container).expect("attach container");
        ui.attach(container, label).expect("attach label");
        ui.attach(container, name).expect("attach input");
        ui.attach(container, save).expect("attach button");

        assert_eq!(ui.focused(), None);
        assert_eq!(ui.focus_next().expect("focus"), Some(name));
        assert_eq!(ui.focused(), Some(name));
        assert_eq!(ui.focus_next().expect("focus"), Some(save));
        assert_eq!(
            ui.focus_next().expect("focus"),
            Some(name),
            "traversal wraps to the start"
        );
        assert_eq!(
            ui.focus_previous().expect("focus"),
            Some(save),
            "backwards traversal wraps too"
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn focus_traversal_skips_disabled_widgets_and_their_children() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, None).expect("window");
        let first = ui
            .create(WidgetKind::Button, Some("First"))
            .expect("button");
        let group = ui.create(WidgetKind::Container, None).expect("container");
        let nested = ui
            .create(WidgetKind::TextInput, Some("Nested"))
            .expect("text_input");
        let last = ui.create(WidgetKind::Button, Some("Last")).expect("button");
        ui.attach(window, first).expect("attach first");
        ui.attach(window, group).expect("attach group");
        ui.attach(group, nested).expect("attach nested");
        ui.attach(window, last).expect("attach last");

        assert_eq!(ui.focus_next().expect("focus"), Some(first));
        assert_eq!(ui.focus_next().expect("focus"), Some(nested));
        assert_eq!(ui.focus_next().expect("focus"), Some(last));

        ui.set_enabled(group, false).expect("disable group");
        ui.focus(first).expect("focus first");
        assert_eq!(
            ui.focus_next().expect("focus"),
            Some(last),
            "disabled subtree is skipped"
        );

        ui.set_enabled(group, true).expect("enable group");
        ui.focus(first).expect("focus first");
        assert_eq!(ui.focus_next().expect("focus"), Some(nested));
    }

    #[test]
    fn set_focusable_updates_spec_and_backend_and_validates() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, None).expect("window");
        let label = ui.create(WidgetKind::Label, Some("Static")).expect("label");
        assert_eq!(ui.is_focusable(label), Some(false));

        ui.set_focusable(label, true)
            .expect("label becomes focusable");
        assert_eq!(ui.is_focusable(label), Some(true));
        assert_eq!(ui.widget(label).and_then(|spec| spec.focusable), Some(true));
        assert_eq!(
            ui.backend()
                .created
                .get(&label)
                .and_then(|spec| spec.focusable),
            Some(true)
        );

        let order = ui.focus_order();
        assert!(order.contains(&label), "override joins the traversal order");
        assert!(!order.contains(&window), "window stays out of the order");

        let err = ui
            .set_focusable(WidgetId(9999), true)
            .expect_err("unknown widget rejected");
        assert_eq!(err, GuiError::WidgetNotFound(9999));
    }

    #[test]
    fn focus_reports_changes_and_clears_on_remove() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, None).expect("window");
        let first = ui
            .create(WidgetKind::Button, Some("First"))
            .expect("button");
        let second = ui
            .create(WidgetKind::Button, Some("Second"))
            .expect("button");
        ui.attach(window, first).expect("attach first");
        ui.attach(window, second).expect("attach second");

        ui.focus(first).expect("focus first");
        assert_eq!(ui.backend().focused, Some(first));
        ui.focus(second).expect("focus second");
        assert_eq!(ui.backend().focused, Some(second));

        let mut events = Vec::new();
        ui.dispatch_events(|event| events.push(event))
            .expect("dispatch");
        let reported: Vec<(WidgetId, bool)> = events
            .iter()
            .filter_map(|event| match event {
                UiEvent::FocusChanged { widget_id, focused } => Some((*widget_id, *focused)),
                _ => None,
            })
            .collect();
        assert_eq!(
            reported,
            vec![(first, true), (first, false), (second, true)]
        );
        assert_eq!(
            ui.focused(),
            Some(second),
            "dispatch keeps the Ui record in sync"
        );

        ui.remove(second).expect("remove focused widget");
        assert_eq!(
            ui.focused(),
            None,
            "removing the focused widget clears focus"
        );

        let err = ui
            .focus(WidgetId(4242))
            .expect_err("unknown widget rejected");
        assert_eq!(err, GuiError::WidgetNotFound(4242));
    }

    #[test]
    fn focus_next_without_candidates_reports_none() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        ui.create(WidgetKind::Window, None).expect("window");
        assert_eq!(ui.focus_next().expect("focus"), None);
        assert_eq!(ui.focused(), None);
    }

    #[test]
    fn set_theme_and_mode_update_record_and_backend() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        assert_eq!(ui.theme_mode(), ThemeMode::Light);
        assert_eq!(ui.backend().theme, None);

        ui.set_theme_mode(ThemeMode::Dark)
            .expect("theme mode should apply");
        assert_eq!(ui.theme_mode(), ThemeMode::Dark);
        assert_eq!(
            ui.backend().theme.as_ref().map(|theme| theme.mode),
            Some(ThemeMode::Dark)
        );

        let custom = Theme::light();
        ui.set_theme(custom.clone()).expect("theme should apply");
        assert_eq!(ui.theme(), &custom);
        assert_eq!(ui.backend().theme.as_ref(), Some(&custom));
    }

    #[test]
    fn theme_overrides_round_trip_and_clear() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let button = ui.create(WidgetKind::Button, Some("Go")).expect("button");
        assert!(ui.theme_overrides(button).is_empty());

        ui.set_theme_override(button, ThemeOverride::Padding(12))
            .expect("padding override should apply");
        ui.set_theme_override(button, ThemeOverride::FontSize(15.0))
            .expect("font override should apply");
        assert_eq!(
            ui.theme_overrides(button),
            [ThemeOverride::Padding(12), ThemeOverride::FontSize(15.0)]
        );
        assert_eq!(
            ui.backend().theme_overrides.get(&button).map(Vec::len),
            Some(2)
        );

        ui.clear_theme_overrides(button).expect("clear should work");
        assert!(ui.theme_overrides(button).is_empty());
        assert!(!ui.backend().theme_overrides.contains_key(&button));

        let err = ui
            .set_theme_override(WidgetId(9999), ThemeOverride::Padding(1))
            .expect_err("unknown widget rejected");
        assert_eq!(err, GuiError::WidgetNotFound(9999));
    }

    #[test]
    fn stock_icon_resolution_follows_theme_mode_and_dpi_scale() {
        use crate::artprov::IconSource;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let light_small = ui.stock_icon(IconRole::Warning, IconSize::Small);
        assert_eq!(light_small.mode, ThemeMode::Light);
        assert_eq!(light_small.size, IconSize::Small);
        assert_eq!((light_small.width, light_small.height), (16, 16));
        assert_eq!(light_small.source, IconSource::Portable);
        assert!(light_small.has_visible_pixels());

        let light_large_2x = ui.stock_icon_at_scale(IconRole::Warning, IconSize::Large, 2);
        assert_eq!((light_large_2x.width, light_large_2x.height), (64, 64));
        assert_eq!(light_large_2x.scale, 2);

        ui.set_theme_mode(ThemeMode::Dark)
            .expect("theme mode should apply");
        let dark_small = ui.stock_icon(IconRole::Warning, IconSize::Small);
        assert_eq!(dark_small.mode, ThemeMode::Dark);
        assert_ne!(
            dark_small.pixels, light_small.pixels,
            "theme mode must change the resolved pixels"
        );
    }

    #[test]
    fn native_stock_icon_is_a_typed_capability_error_on_mock() {
        let backend = MockBackend::default();
        let ui = Ui::new(backend);

        assert_eq!(ui.art_capabilities(), ArtCapabilities::none());
        let err = ui
            .native_stock_icon(IconRole::Information, IconSize::Large)
            .expect_err("mock has no native stock art");
        match err {
            GuiError::UnsupportedCapability(message) => {
                assert!(message.contains("information"), "message: {message}");
                assert!(message.contains("large"), "message: {message}");
            }
            other => panic!("expected UnsupportedCapability, got {other:?}"),
        }
    }

    #[test]
    fn attach_context_menu_binds_menu_to_widget_and_validates() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui
            .create(WidgetKind::DataList, Some("Files"))
            .expect("list should be created");
        let menu = ui.create_menu().expect("menu should be created");
        let item = ui
            .add_menu_item(menu, "Open")
            .expect("item should be created");

        ui.attach_context_menu(list, menu)
            .expect("attach should succeed");
        assert_eq!(ui.backend().context_menus.get(&list), Some(&menu));
        assert_eq!(ui.backend().menus.get(&menu), Some(&vec![item]));

        // Unknown widget and unknown menu are rejected cleanly.
        assert_eq!(
            ui.attach_context_menu(WidgetId(9999), menu).unwrap_err(),
            GuiError::WidgetNotFound(9999)
        );
        assert!(matches!(
            ui.attach_context_menu(list, MenuId(9999)),
            Err(GuiError::Backend(_))
        ));
    }

    #[test]
    fn set_row_drag_updates_spec_and_backend_and_validates() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui
            .create(WidgetKind::ListView, Some("Files"))
            .expect("list should be created");

        ui.set_row_drag(list, true, true)
            .expect("set_row_drag should succeed");

        assert!(ui.widget(list).unwrap().row_drag_source);
        assert!(ui.widget(list).unwrap().row_drop_target);
        assert!(ui.backend().created.get(&list).unwrap().row_drag_source);
        assert!(ui.backend().created.get(&list).unwrap().row_drop_target);

        ui.set_row_drag(list, false, false)
            .expect("disable should succeed");
        assert!(!ui.widget(list).unwrap().row_drag_source);
        assert!(!ui.widget(list).unwrap().row_drop_target);

        let button = ui
            .create(WidgetKind::Button, Some("nope"))
            .expect("button should be created");
        let err = ui
            .set_row_drag(button, true, false)
            .expect_err("button rejected");
        assert_eq!(err, GuiError::UnsupportedWidget("set_row_drag"));
    }

    #[test]
    fn show_confirm_dialog_returns_token_and_records_request() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let token1 = ui
            .show_confirm_dialog("Delete?", "Move to trash?")
            .expect("first dialog");
        let token2 = ui
            .show_confirm_dialog("Exit?", "Really quit?")
            .expect("second dialog");
        assert!(token2 > token1);

        assert_eq!(
            ui.backend().confirm_requests,
            vec![
                (token1, "Delete?".to_owned(), "Move to trash?".to_owned()),
                (token2, "Exit?".to_owned(), "Really quit?".to_owned()),
            ]
        );

        // The answer arrives as an event carrying the same token.
        ui.backend_mut().push_event(UiEvent::DialogResponse {
            token: token1,
            confirmed: true,
        });
        assert_eq!(
            ui.poll_event().unwrap(),
            Some(UiEvent::DialogResponse {
                token: token1,
                confirmed: true
            })
        );
    }

    #[test]
    fn close_guard_records_per_window_and_rejects_other_kinds() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Guard"))
            .expect("window should be created");
        ui.set_close_guard(window, true).expect("guard on");
        assert_eq!(ui.backend().close_guards.get(&window), Some(&true));
        ui.set_close_guard(window, false).expect("guard off");
        assert_eq!(ui.backend().close_guards.get(&window), Some(&false));

        let label = ui
            .create(WidgetKind::Label, Some("not a window"))
            .expect("label should be created");
        let err = ui
            .set_close_guard(label, true)
            .expect_err("labels cannot be guarded");
        assert_eq!(err, GuiError::UnsupportedWidget("set_close_guard"));
    }

    #[test]
    fn menu_item_enable_state_records_on_mock_and_validates_the_item() {
        let mut ui = Ui::new(MockBackend::default());

        let menu = ui.create_menu().expect("menu should be created");
        let item = ui.add_menu_item(menu, "Undo").expect("menu item");

        ui.set_menu_item_enabled(item, false).expect("disable");
        assert_eq!(ui.backend().menu_item_enabled.get(&item), Some(&false));
        ui.set_menu_item_enabled(item, true).expect("enable");
        assert_eq!(ui.backend().menu_item_enabled.get(&item), Some(&true));

        let err = ui
            .set_menu_item_enabled(MenuItemId(9_999), true)
            .expect_err("unknown items are rejected");
        assert!(
            matches!(&err, GuiError::Backend(message) if message.contains("Menu item not found")),
            "{err:?}"
        );
    }

    #[test]
    fn dynamic_menu_items_relabel_insert_remove_and_detach_submenus() {
        let mut ui = Ui::new(MockBackend::default());

        let menu = ui.create_menu().expect("menu should be created");
        let recent = ui.add_submenu(menu, "Open Recent").expect("submenu");
        let recent_slot = *ui
            .submenu_slots
            .get(&recent)
            .expect("the submenu row slot is recorded");
        assert_eq!(
            ui.backend().menus.get(&menu).cloned(),
            Some(vec![recent_slot]),
            "a submenu holds its slot in the parent's ordered list"
        );

        let first = ui
            .insert_menu_item(menu, 0, "New")
            .expect("insert at a valid position should succeed");
        assert_eq!(
            ui.backend().menus.get(&menu).cloned(),
            Some(vec![first, recent_slot])
        );

        // Relabel in place: the recorded label changes, the order does not.
        ui.set_menu_item_text(first, "New Document")
            .expect("relabel should succeed");
        assert_eq!(
            ui.backend().menu_item_text.get(&first).map(String::as_str),
            Some("New Document")
        );

        // Insert-at-index, then a clamped append past the end.
        let second = ui
            .insert_menu_item_with_shortcut(menu, 1, "Open", Some("Ctrl+O"))
            .expect("insert with shortcut");
        let tail = ui
            .insert_menu_item(menu, 99, "Quit")
            .expect("an index past the end appends");
        assert_eq!(
            ui.backend().menus.get(&menu).cloned(),
            Some(vec![first, second, recent_slot, tail]),
            "bookkeeping and the recorded lane order agree"
        );
        assert_eq!(
            ui.backend().menu_shortcuts.get(&second).map(String::as_str),
            Some("Ctrl+O")
        );

        // Removal drops the row, its label, and its callback everywhere.
        ui.on_menu_item_selected(second, || {}).expect("callback");
        assert!(ui.on_menu_item_selected.contains_key(&second));
        ui.remove_menu_item(second).expect("remove should succeed");
        assert_eq!(
            ui.backend().menus.get(&menu).cloned(),
            Some(vec![first, recent_slot, tail])
        );
        assert!(!ui.backend().menu_item_text.contains_key(&second));
        assert!(!ui.on_menu_item_selected.contains_key(&second));

        // Detaching a submenu drops its slot and orphaned rows.
        let recent_item = ui
            .add_menu_item(MenuId(recent.0), "notes.txt")
            .expect("submenu item");
        ui.remove_submenu(recent).expect("remove submenu");
        assert_eq!(
            ui.backend().menus.get(&menu).cloned(),
            Some(vec![first, tail]),
            "the parent loses the submenu slot"
        );
        assert!(!ui.backend().menus.contains_key(&MenuId(recent.0)));
        assert!(!ui.backend().menu_item_text.contains_key(&recent_item));
        assert!(!ui.menu_parents.contains_key(&recent));

        // Validation: unknown ids and root menus are typed errors.
        assert!(ui.set_menu_item_text(MenuItemId(9_999), "x").is_err());
        assert!(ui.remove_menu_item(MenuItemId(9_999)).is_err());
        assert!(ui.insert_menu_item(MenuId(9_999), 0, "x").is_err());
        let err = ui
            .remove_submenu(menu)
            .expect_err("a root menu has no parent to detach from");
        assert!(
            matches!(&err, GuiError::Backend(message) if message.contains("Submenu not found")),
            "{err:?}"
        );
    }

    #[test]
    fn wait_event_returns_pushed_events_in_order() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Main"))
            .expect("window should be created");

        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });

        assert_eq!(
            ui.wait_event().expect("wait should succeed"),
            UiEvent::Clicked { widget_id: window }
        );
        // The mock backend blocks until an event is pushed; pushing a second
        // event and waiting for it must return exactly that event.
        ui.backend_mut()
            .push_event(UiEvent::WindowClosed { widget_id: window });
        assert_eq!(
            ui.wait_event().expect("wait should succeed"),
            UiEvent::WindowClosed { widget_id: window }
        );
    }

    #[test]
    fn activated_event_dispatches_to_handler_with_index() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Main"))
            .expect("window should be created");

        let mut seen: Vec<UiEvent> = Vec::new();
        ui.backend_mut().push_event(UiEvent::Activated {
            widget_id: window,
            index: Some(2),
        });
        ui.dispatch_events(|event| seen.push(event))
            .expect("event dispatch should succeed");
        assert_eq!(
            seen,
            vec![UiEvent::Activated {
                widget_id: window,
                index: Some(2),
            }]
        );
    }

    #[test]
    #[cfg(all(feature = "async", feature = "widgets-range"))]
    fn task_proxy_applies_queued_mutations_in_fifo_order() {
        use crate::async_ui::TaskDrainReport;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("start"))
            .expect("label should be created");
        let progress = ui
            .create(WidgetKind::ProgressBar, None)
            .expect("progress bar should be created");
        let data_list = ui
            .create(WidgetKind::DataList, None)
            .expect("data list should be created");
        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .expect("data grid should be created");
        let proxy = ui.task_proxy();

        let token = proxy.start_task();
        proxy.set_text(label, "first").expect("post");
        proxy.set_value(progress, 25).expect("post");
        proxy
            .set_data_list_items(data_list, ["Alpha".to_owned(), "Beta".to_owned()])
            .expect("post");
        proxy
            .set_data_grid_rows(grid, [vec!["A1".to_owned(), "A2".to_owned()]])
            .expect("post");
        proxy.set_text(label, "second").expect("post");
        proxy.progress(&token, 25.0).expect("post");

        // Nothing is applied until the UI thread drains.
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("start")
        );
        assert_eq!(ui.widget(progress).and_then(|spec| spec.value), None);
        assert!(ui
            .widget(data_list)
            .map(|spec| spec.data_list_items.clone())
            .unwrap_or_default()
            .is_empty());
        assert!(ui
            .widget(grid)
            .map(|spec| spec.data_grid_rows.clone())
            .unwrap_or_default()
            .is_empty());

        let report = ui.drain_task_commands();
        assert_eq!(
            report,
            TaskDrainReport {
                applied: 6,
                rejected: 0,
            }
        );
        // FIFO: the later SetText wins.
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("second")
        );
        assert_eq!(ui.widget(progress).and_then(|spec| spec.value), Some(25));
        assert_eq!(
            ui.widget(data_list)
                .map(|spec| spec.data_list_items.clone())
                .unwrap_or_default(),
            vec!["Alpha".to_owned(), "Beta".to_owned()]
        );
        assert_eq!(
            ui.widget(grid)
                .map(|spec| spec.data_grid_rows.as_ref().clone())
                .unwrap_or_default(),
            vec![vec!["A1".to_owned(), "A2".to_owned()]]
        );

        let event = ui.poll_event().expect("poll").expect("task event");
        assert_eq!(
            event,
            UiEvent::Task(TaskEvent::Progress {
                task: token.id(),
                value: 25.0,
            })
        );
        assert!(ui.poll_event().expect("poll").is_none());
    }

    #[test]
    #[cfg(feature = "async")]
    fn wait_event_applies_commands_and_wakes_on_a_worker_post() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("label should be created");
        let proxy = ui.task_proxy();
        let token = proxy.start_task();

        let worker_proxy = proxy.clone();
        let worker_token = token.clone();
        let worker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            worker_proxy.set_text(label, "from worker").expect("post");
            worker_proxy.finish(&worker_token).expect("post");
        });

        // Blocks first (nothing queued yet), then wakes on the worker post
        // without leaking the internal wake marker.
        let event = ui.wait_event().expect("wait");
        assert_eq!(
            event,
            UiEvent::Task(TaskEvent::Finished { task: token.id() })
        );
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("from worker")
        );
        worker.join().expect("worker should join");
    }

    #[test]
    #[cfg(feature = "async")]
    fn wake_marker_never_reaches_dispatch_handlers() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Main"))
            .expect("window should be created");
        let proxy = ui.task_proxy();
        let token = proxy.start_task();
        proxy.finish(&token).expect("post");
        ui.backend_mut()
            .push_event(UiEvent::Clicked { widget_id: window });

        let mut seen = Vec::new();
        let count = ui
            .dispatch_events(|event| seen.push(event))
            .expect("dispatch should succeed");

        assert_eq!(count, 2);
        assert_eq!(
            seen,
            vec![
                UiEvent::Task(TaskEvent::Finished { task: token.id() }),
                UiEvent::Clicked { widget_id: window },
            ]
        );
    }

    #[test]
    #[cfg(feature = "async")]
    fn drain_rejects_commands_for_removed_widgets() {
        use crate::async_ui::{TaskAbortReason, TaskCommandKind, TaskDrainReport};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("alive"))
            .expect("label should be created");
        let doomed = ui
            .create(WidgetKind::Label, Some("doomed"))
            .expect("label should be created");
        let proxy = ui.task_proxy();

        ui.remove(doomed).expect("remove should succeed");
        proxy.set_text(doomed, "ghost").expect("post");
        proxy.set_text(label, "kept").expect("post");

        let report = ui.drain_task_commands();
        assert_eq!(
            report,
            TaskDrainReport {
                applied: 1,
                rejected: 1,
            }
        );
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("kept")
        );
        assert!(ui.widget(doomed).is_none());

        // The rejection is never silent - the aborted
        // command surfaces as a dead-letter event instead.
        let event = ui.poll_event().expect("poll").expect("abort event");
        assert_eq!(
            event,
            UiEvent::Task(TaskEvent::Aborted {
                widget_id: doomed,
                command: TaskCommandKind::SetText,
                reason: TaskAbortReason::WidgetRemoved,
            })
        );
        assert!(
            ui.poll_event().expect("poll").is_none(),
            "exactly one dead-letter event per aborted command"
        );
    }

    #[test]
    #[cfg(feature = "async")]
    fn drain_reports_live_refusals_and_keeps_aborts_in_post_order() {
        use crate::async_ui::{TaskAbortReason, TaskCommandKind, TaskDrainReport};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("plain"))
            .expect("label should be created");
        let doomed = ui
            .create(WidgetKind::Label, Some("doomed"))
            .expect("label should be created");
        let proxy = ui.task_proxy();
        let token = proxy.start_task();

        // A live target refuses `set_checked` on a Label; a tombstoned target
        // refuses the final commit; the completion token follows both.
        proxy.set_checked(label, true).expect("post");
        ui.remove(doomed).expect("remove should succeed");
        proxy.set_text(doomed, "final").expect("post");
        proxy
            .finish_lossless(&token, std::time::Duration::from_secs(1))
            .expect("post");

        let report = ui.drain_task_commands();
        assert_eq!(
            report,
            TaskDrainReport {
                applied: 1,
                rejected: 2,
            }
        );
        assert_eq!(ui.widget(label).and_then(|spec| spec.checked), None);

        // Post order: live refusal, tombstone, lifecycle token - nothing is
        // dropped or reordered.
        let events: Vec<UiEvent> = std::iter::from_fn(|| ui.poll_event().expect("poll")).collect();
        assert_eq!(
            events,
            vec![
                UiEvent::Task(TaskEvent::Aborted {
                    widget_id: label,
                    command: TaskCommandKind::SetChecked,
                    reason: TaskAbortReason::Refused(GuiError::UnsupportedWidget("set_checked")),
                }),
                UiEvent::Task(TaskEvent::Aborted {
                    widget_id: doomed,
                    command: TaskCommandKind::SetText,
                    reason: TaskAbortReason::WidgetRemoved,
                }),
                UiEvent::Task(TaskEvent::Finished { task: token.id() }),
            ]
        );
    }

    #[test]
    #[cfg(feature = "async")]
    fn overflowing_task_queue_is_reported_and_recovers() {
        use crate::async_ui::TaskSendError;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui
            .create(WidgetKind::Label, Some("x"))
            .expect("label should be created");
        let proxy = ui.task_proxy();
        assert_eq!(proxy.capacity(), DEFAULT_TASK_QUEUE_CAPACITY);

        for _ in 0..DEFAULT_TASK_QUEUE_CAPACITY {
            proxy.set_text(label, "queued").expect("post within bound");
        }
        assert_eq!(proxy.set_text(label, "overflow"), Err(TaskSendError::Full));

        let report = ui.drain_task_commands();
        assert_eq!(report.applied, DEFAULT_TASK_QUEUE_CAPACITY);
        assert_eq!(report.rejected, 0);

        proxy
            .set_text(label, "after drain")
            .expect("post after drain");
        assert_eq!(ui.drain_task_commands().applied, 1);
    }

    #[test]
    #[cfg(feature = "async")]
    fn posts_fail_closed_after_the_ui_is_dropped() {
        use crate::async_ui::TaskSendError;

        let proxy = {
            let backend = MockBackend::default();
            let mut ui = Ui::new(backend);
            ui.create(WidgetKind::Label, None).expect("label");
            ui.task_proxy()
        };

        assert_eq!(
            proxy.set_text(WidgetId(1), "late"),
            Err(TaskSendError::Closed)
        );
    }

    #[test]
    fn set_file_drop_target_updates_spec_and_backend() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("DropWindow")).unwrap();
        assert!(!ui.widget(window).unwrap().file_drop_target);
        assert!(!ui.backend().created.get(&window).unwrap().file_drop_target);

        ui.set_file_drop_target(window, true).unwrap();
        assert!(ui.widget(window).unwrap().file_drop_target);
        assert!(ui.backend().created.get(&window).unwrap().file_drop_target);

        ui.set_file_drop_target(window, false).unwrap();
        assert!(!ui.widget(window).unwrap().file_drop_target);
        assert!(!ui.backend().created.get(&window).unwrap().file_drop_target);

        let err = ui.set_file_drop_target(WidgetId(9999), true).unwrap_err();
        assert_eq!(err, GuiError::WidgetNotFound(9999));
    }

    #[test]
    fn set_file_drop_target_refusal_preserves_spec_and_backend_state() {
        let backend = CustomMeasuringBackend {
            reject_file_drop: true,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("DropWindow")).unwrap();

        assert_eq!(
            ui.set_file_drop_target(window, true),
            Err(GuiError::UnsupportedCapability("drag_file_drop".to_owned()))
        );
        assert!(!ui.widget(window).unwrap().file_drop_target);
        assert!(!ui.backend().created.get(&window).unwrap().file_drop_target);

        ui.backend_mut().reject_file_drop = false;
        ui.set_file_drop_target(window, true).unwrap();
        assert!(ui.widget(window).unwrap().file_drop_target);
        assert!(ui.backend().created.get(&window).unwrap().file_drop_target);
    }

    #[test]
    fn files_dropped_event_dispatches_paths() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Main")).unwrap();
        let mut seen = Vec::new();
        let paths = vec![
            "/home/user/doc.txt".to_string(),
            "/home/user/img.png".to_string(),
        ];

        ui.backend_mut().push_event(UiEvent::FilesDropped {
            widget_id: window,
            paths: paths.clone(),
        });

        ui.dispatch_events(|event| seen.push(event)).unwrap();
        assert_eq!(
            seen,
            vec![UiEvent::FilesDropped {
                widget_id: window,
                paths,
            }]
        );
    }

    /// helper: every parent link points at a live widget, no
    /// link is self-referential, and walking a parent chain always terminates
    /// inside the live set (strict acyclic forest, single parentage).
    fn assert_acyclic_parentage(ui: &Ui<MockBackend>) {
        for (id, spec) in &ui.widgets {
            let Some(parent) = spec.parent else {
                continue;
            };
            assert_ne!(parent, *id, "widget {id:?} is its own parent");
            assert!(
                ui.widgets.contains_key(&parent),
                "widget {id:?} points at removed parent {parent:?}"
            );
            let mut hops = 0usize;
            let mut cursor = Some(parent);
            while let Some(current) = cursor {
                hops += 1;
                assert!(
                    hops <= ui.widgets.len(),
                    "parent chain from {id:?} does not terminate (cycle)"
                );
                cursor = ui.widgets.get(&current).and_then(|spec| spec.parent);
            }
        }
    }

    /// Helper: the adjacency index is exactly the parent-link view -
    /// one entry per parented widget, no duplicates, no stale ids, no empty
    /// parent keys.
    fn assert_children_index_matches_links(ui: &Ui<MockBackend>) {
        use std::collections::BTreeMap;

        let total: usize = ui.children_index.values().map(Vec::len).sum();
        let parented = ui
            .widgets
            .values()
            .filter(|spec| spec.parent.is_some())
            .count();
        assert_eq!(
            total, parented,
            "the index must hold exactly one entry per parented widget"
        );

        let mut from_links: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (id, spec) in &ui.widgets {
            if let Some(parent) = spec.parent {
                from_links.entry(parent.0).or_default().push(id.0);
            }
        }
        for children in from_links.values_mut() {
            children.sort_unstable();
        }

        let mut from_index: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (parent, children) in &ui.children_index {
            assert!(
                !children.is_empty(),
                "parent key {parent:?} left in the index with no children"
            );
            let mut ids = Vec::with_capacity(children.len());
            for child in children {
                assert!(
                    ui.widgets.contains_key(child),
                    "stale {child:?} under {parent:?} in the index"
                );
                assert_eq!(
                    ui.widgets.get(child).and_then(|spec| spec.parent),
                    Some(*parent),
                    "index edge {parent:?} -> {child:?} contradicts the parent link"
                );
                ids.push(child.0);
            }
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(
                ids.len(),
                children.len(),
                "duplicate child entries under {parent:?}"
            );
            from_index.insert(parent.0, ids);
        }

        assert_eq!(
            from_index, from_links,
            "children_index disagrees with the parent-link view"
        );
    }

    /// helper: the shared map and the Mock's native record
    /// describe the same widget set, and every spec compares equal to its
    /// native record (the Mock lane's spec-native coherence invariant).
    fn assert_mock_mirror_is_exact(ui: &Ui<MockBackend>) {
        assert_eq!(
            ui.widgets.len(),
            ui.backend().created.len(),
            "shared and native widget sets diverged"
        );
        for (id, spec) in &ui.widgets {
            let native = ui
                .backend()
                .created
                .get(id)
                .unwrap_or_else(|| panic!("no native record for {id:?}"));
            assert_eq!(
                spec, native,
                "shared spec and native record differ for {id:?}"
            );
        }
    }

    #[test]
    fn attach_and_reparent_reject_self_and_cycles_without_mutation() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        let label = ui.create(WidgetKind::Label, Some("Leaf")).unwrap();
        ui.attach(window, container).unwrap();
        ui.attach(container, label).unwrap();
        assert_mock_mirror_is_exact(&ui);

        // Self-parentage is a one-node cycle and must be refused.
        assert!(ui.attach(window, window).is_err(), "self-attach refused");
        assert!(
            ui.reparent(window, window).is_err(),
            "self-reparent refused"
        );

        // Attaching an ancestor beneath a descendant closes a cycle.
        assert!(
            ui.attach(label, container).is_err(),
            "upward attach refused"
        );
        assert!(
            ui.attach(container, window).is_err(),
            "upward attach refused"
        );
        assert!(
            ui.reparent(window, label).is_err(),
            "cycle reparent refused"
        );

        // Refusals are transactional: the previous edges are untouched.
        assert_eq!(ui.widget(window).unwrap().parent, None);
        assert_eq!(ui.widget(container).unwrap().parent, Some(window));
        assert_eq!(ui.widget(label).unwrap().parent, Some(container));

        // Unknown ids fail before any mutation as well.
        assert_eq!(
            ui.attach(WidgetId(9001), label),
            Err(GuiError::WidgetNotFound(9001))
        );
        assert_eq!(
            ui.attach(window, WidgetId(9001)),
            Err(GuiError::WidgetNotFound(9001))
        );

        // A legal cross-branch move still works after all the refusals.
        let other = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(window, other).unwrap();
        ui.reparent(label, other).expect("legal reparent");
        assert_eq!(ui.widget(label).unwrap().parent, Some(other));

        assert_acyclic_parentage(&ui);
        assert_mock_mirror_is_exact(&ui);
    }

    #[test]
    fn remove_cascades_the_subtree_and_never_reuses_ids() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
        let left = ui.create(WidgetKind::Container, None).unwrap();
        let right = ui.create(WidgetKind::Container, None).unwrap();
        let leaf_a = ui.create(WidgetKind::Label, Some("A")).unwrap();
        let leaf_b = ui.create(WidgetKind::Label, Some("B")).unwrap();
        let leaf_c = ui.create(WidgetKind::Label, Some("C")).unwrap();
        ui.attach(window, left).unwrap();
        ui.attach(window, right).unwrap();
        ui.attach(left, leaf_a).unwrap();
        ui.attach(left, leaf_b).unwrap();
        ui.attach(right, leaf_c).unwrap();
        ui.show(left).unwrap();

        ui.remove(left).expect("cascade removal");
        for gone in [left, leaf_a, leaf_b] {
            assert!(ui.widget(gone).is_none(), "{gone:?} must be removed");
            assert!(
                !ui.backend().created.contains_key(&gone),
                "{gone:?} must leave the native record"
            );
            assert_eq!(ui.remove(gone), Err(GuiError::WidgetNotFound(gone.0)));
        }
        for survivor in [window, right, leaf_c] {
            assert!(ui.widget(survivor).is_some(), "{survivor:?} must survive");
        }
        assert_eq!(ui.widget_count(), 3);
        assert!(!ui.backend().shown.contains(&left), "show record cleaned");

        // Ids are monotonic and a removed id is never handed out again.
        let next = ui.create(WidgetKind::Label, Some("D")).unwrap();
        assert!(
            next.0 > leaf_c.0,
            "new ids must be monotonic ({next:?} after {leaf_c:?})"
        );
        for old in [left, leaf_a, leaf_b] {
            assert_ne!(next, old, "removed id {old:?} was reused");
        }

        assert_acyclic_parentage(&ui);
        assert_mock_mirror_is_exact(&ui);
        assert_children_index_matches_links(&ui);
    }

    #[test]
    fn children_index_tracks_attach_reparent_and_remove() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
        let left = ui.create(WidgetKind::Container, None).unwrap();
        let right = ui.create(WidgetKind::Container, None).unwrap();
        let branch = ui.create(WidgetKind::Container, None).unwrap();
        let leaf = ui.create(WidgetKind::Label, Some("Leaf")).unwrap();

        ui.attach(window, left).unwrap();
        ui.attach(window, right).unwrap();
        ui.attach(left, branch).unwrap();
        ui.attach(branch, leaf).unwrap();
        assert_children_index_matches_links(&ui);

        // Re-attaching the same pair is idempotent: one edge, no duplicate.
        ui.attach(left, branch).unwrap();
        assert_children_index_matches_links(&ui);
        assert_eq!(ui.children_index.get(&left), Some(&vec![branch]));

        // Reparenting moves the edge (with its subtree) off the old parent.
        ui.reparent(branch, right).unwrap();
        assert_children_index_matches_links(&ui);
        assert_eq!(
            ui.children_index.get(&left),
            None,
            "the old parent's empty key must be dropped"
        );

        // The old branch no longer cascades; the moved subtree survives it.
        ui.remove(left).expect("left has no children left");
        assert!(ui.widget(branch).is_some(), "moved branch survives");
        assert!(ui.widget(leaf).is_some(), "moved leaf survives");
        assert_children_index_matches_links(&ui);

        // The new branch cascades the whole moved subtree, root last.
        ui.remove(right).expect("cascade through the new parent");
        for gone in [branch, leaf, right] {
            assert!(ui.widget(gone).is_none(), "{gone:?} must be removed");
            assert!(
                !ui.backend().created.contains_key(&gone),
                "{gone:?} must leave the native record"
            );
        }
        assert!(ui.widget(window).is_some(), "the window survives");
        assert_children_index_matches_links(&ui);
        assert_acyclic_parentage(&ui);
        assert_mock_mirror_is_exact(&ui);
    }

    #[test]
    fn create_with_a_configured_parent_joins_the_children_index() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
        let declarative = ui
            .create_with(WidgetKind::Label, |spec| {
                spec.text = Some("configured".to_owned());
                spec.parent = Some(window);
            })
            .expect("create with a configured parent");

        assert_children_index_matches_links(&ui);
        assert_eq!(ui.children_index.get(&window), Some(&vec![declarative]));

        // The configured edge participates in cascades like an attach.
        ui.remove(window)
            .expect("cascade through the configured edge");
        assert!(ui.widget(declarative).is_none());
        assert_eq!(ui.widget_count(), 0);
        assert_children_index_matches_links(&ui);
        assert_mock_mirror_is_exact(&ui);
    }

    #[test]
    fn teardown_walks_each_node_once_even_at_scale() {
        // Regression guard for the O(N^2) whole-graph scan: a wide
        // star plus a deep chain must tear down in one indexed pass with no
        // stale edges left behind.
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let root = ui.create(WidgetKind::Window, Some("Root")).unwrap();
        let stem = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(root, stem).unwrap();
        let mut cursor = stem;
        for _ in 0..100 {
            let next = ui.create(WidgetKind::Container, None).unwrap();
            ui.attach(cursor, next).unwrap();
            cursor = next;
        }
        for _ in 0..2000 {
            let leaf = ui.create(WidgetKind::Label, Some("leaf")).unwrap();
            ui.attach(root, leaf).unwrap();
        }
        assert_children_index_matches_links(&ui);

        ui.remove(root).expect("single-pass teardown");
        assert_eq!(ui.widget_count(), 0);
        assert!(ui.backend().created.is_empty());
        assert!(ui.children_index.is_empty(), "index fully drained");
    }

    #[test]
    #[cfg(feature = "widgets-range")]
    fn refused_setters_leave_the_spec_and_the_native_record_untouched() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let label = ui.create(WidgetKind::Label, Some("text")).unwrap();
        let slider = ui.create(WidgetKind::Slider, None).unwrap();

        type Refusal = Box<dyn Fn(&mut Ui<MockBackend>) -> GuiResult<()>>;
        let cases: Vec<(&str, GuiError, Refusal)> = vec![
            (
                "set_checked on a Label",
                GuiError::UnsupportedWidget("set_checked"),
                Box::new(move |ui| ui.set_checked(label, true)),
            ),
            (
                "set_value on a Label",
                GuiError::UnsupportedWidget("set_value"),
                Box::new(move |ui| ui.set_value(label, 7)),
            ),
            (
                "set_range with inverted bounds",
                GuiError::Backend("Widget range min must be <= max".to_owned()),
                Box::new(move |ui| ui.set_range(slider, 10, 0)),
            ),
            (
                "set_step with a non-positive step",
                GuiError::Backend("Widget step must be positive".to_owned()),
                Box::new(move |ui| ui.set_step(slider, 0)),
            ),
            (
                "set_size with a zero dimension",
                GuiError::Backend("Widget size must be positive".to_owned()),
                Box::new(move |ui| ui.set_size(label, 0, 0)),
            ),
            (
                "set_text_selection with start > end",
                GuiError::Backend("Text selection start must be <= end".to_owned()),
                Box::new(move |ui| ui.set_text_selection(label, 3, 1)),
            ),
            (
                "set_text on an unknown id",
                GuiError::WidgetNotFound(4242),
                Box::new(move |ui| ui.set_text(WidgetId(4242), "nope")),
            ),
            (
                "set_checked on an unknown id",
                GuiError::WidgetNotFound(4242),
                Box::new(move |ui| ui.set_checked(WidgetId(4242), true)),
            ),
            (
                "focus on an unknown id",
                GuiError::WidgetNotFound(4242),
                Box::new(move |ui| ui.focus(WidgetId(4242))),
            ),
            (
                "remove on an unknown id",
                GuiError::WidgetNotFound(4242),
                Box::new(move |ui| ui.remove(WidgetId(4242))),
            ),
            (
                "attach with an unknown parent",
                GuiError::WidgetNotFound(4242),
                Box::new(move |ui| ui.attach(WidgetId(4242), label)),
            ),
        ];

        for (name, expected, call) in cases {
            let before_count = ui.widget_count();
            let before_label = ui.widget(label).cloned();
            let before_slider = ui.widget(slider).cloned();
            let before_native_label = ui.backend().created.get(&label).cloned();
            let before_native_slider = ui.backend().created.get(&slider).cloned();

            let error = call(&mut ui).expect_err(name);
            assert_eq!(error, expected, "{name}: typed error");

            assert_eq!(ui.widget_count(), before_count, "{name}: widget count");
            assert_eq!(
                ui.widget(label).cloned(),
                before_label,
                "{name}: label spec"
            );
            assert_eq!(
                ui.widget(slider).cloned(),
                before_slider,
                "{name}: slider spec"
            );
            assert_eq!(
                ui.backend().created.get(&label).cloned(),
                before_native_label,
                "{name}: label native record"
            );
            assert_eq!(
                ui.backend().created.get(&slider).cloned(),
                before_native_slider,
                "{name}: slider native record"
            );
        }

        assert_acyclic_parentage(&ui);
        assert_mock_mirror_is_exact(&ui);
    }

    #[test]
    #[cfg(not(feature = "widgets-range"))]
    fn range_setters_return_unsupported_when_range_is_compiled_out() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("test")).unwrap();
        assert_eq!(
            ui.set_value(label, 10).unwrap_err(),
            GuiError::UnsupportedWidget("set_value")
        );
        assert_eq!(
            ui.set_range(label, 0, 10).unwrap_err(),
            GuiError::UnsupportedWidget("set_range")
        );
        assert_eq!(
            ui.set_step(label, 1).unwrap_err(),
            GuiError::UnsupportedWidget("set_step")
        );
    }

    #[test]
    #[cfg(not(feature = "widgets-choice"))]
    fn choice_setters_return_unsupported_when_choice_is_compiled_out() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("test")).unwrap();
        assert_eq!(
            ui.set_checked(label, true).unwrap_err(),
            GuiError::UnsupportedWidget("set_checked")
        );
    }

    #[test]
    #[cfg(not(feature = "widgets-containers"))]
    fn containers_setters_return_unsupported_when_containers_is_compiled_out() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("test")).unwrap();
        assert_eq!(
            ui.set_tab_items(label, &["Tab 1".to_string()]).unwrap_err(),
            GuiError::UnsupportedWidget("set_tab_items")
        );
        assert_eq!(
            ui.set_alert_level(label, AlertLevel::Info).unwrap_err(),
            GuiError::UnsupportedWidget("set_alert_level")
        );
    }

    #[test]
    #[cfg(not(feature = "widgets-pickers"))]
    fn pickers_setters_return_unsupported_when_pickers_is_compiled_out() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("test")).unwrap();
        assert_eq!(
            ui.set_date_value(label, "2026-09-07").unwrap_err(),
            GuiError::UnsupportedWidget("set_date_value")
        );
        assert_eq!(
            ui.set_file_chooser_mode(label, FileChooserMode::PickFolder)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_file_chooser_mode")
        );
        assert_eq!(
            ui.set_color_dialog_data(label, ColorDialogData::default())
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_color_dialog_data")
        );
        assert_eq!(
            ui.set_font_dialog_data(
                label,
                FontDialogData::new(FontDescriptor::new("Inter", 12.0))
            )
            .unwrap_err(),
            GuiError::UnsupportedWidget("set_font_dialog_data")
        );
        assert_eq!(
            ui.set_calendar_selected_dates(label, &[]).unwrap_err(),
            GuiError::UnsupportedWidget("set_calendar_selected_dates")
        );
        assert_eq!(
            ui.set_calendar_bounds(label, None, None).unwrap_err(),
            GuiError::UnsupportedWidget("set_calendar_bounds")
        );
        assert_eq!(
            ui.set_calendar_first_day_of_week(label, CalendarFirstDayOfWeek::Monday)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_calendar_first_day_of_week")
        );
        assert_eq!(
            ui.set_calendar_selection_mode(label, CalendarSelectionMode::Single)
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_calendar_selection_mode")
        );
    }

    #[test]
    #[cfg(not(feature = "widgets-text"))]
    fn text_setters_return_unsupported_when_text_is_compiled_out() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("test")).unwrap();
        assert_eq!(
            ui.set_link_url(label, "https://example.com").unwrap_err(),
            GuiError::UnsupportedWidget("set_link_url")
        );
        assert_eq!(
            ui.set_placeholder_text(label, "placeholder").unwrap_err(),
            GuiError::UnsupportedWidget("set_placeholder_text")
        );
        assert_eq!(
            ui.set_text_selection(label, 0, 5).unwrap_err(),
            GuiError::UnsupportedWidget("set_text_selection")
        );
        assert_eq!(
            ui.set_text_completion_items(label, &["one".to_string()])
                .unwrap_err(),
            GuiError::UnsupportedWidget("set_text_completion_items")
        );
        assert_eq!(
            ui.set_spell_check(label, true).unwrap_err(),
            GuiError::UnsupportedWidget("set_spell_check")
        );
        assert_eq!(
            ui.set_rich_text_runs(label, &[]).unwrap_err(),
            GuiError::UnsupportedWidget("set_rich_text_runs")
        );
        assert_eq!(
            ui.set_rich_text_images(label, &[]).unwrap_err(),
            GuiError::UnsupportedWidget("set_rich_text_images")
        );
    }

    #[test]
    #[cfg(feature = "async")]
    fn concurrent_task_posts_are_applied_exactly_once_and_in_order() {
        use crate::async_ui::TaskSendError;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        use std::thread;

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let label = ui.create(WidgetKind::Label, Some("idle")).unwrap();
        let proxy = ui.task_proxy();

        const TOTAL: usize = 512;
        let posted = Arc::new(AtomicUsize::new(0));
        let worker_proxy = proxy.clone();
        let worker_posted = Arc::clone(&posted);

        let worker = thread::spawn(move || {
            for index in 0..TOTAL {
                let text = format!("tick-{index}");
                loop {
                    match worker_proxy.set_text(label, text.clone()) {
                        Ok(()) => break,
                        Err(TaskSendError::Full) => thread::yield_now(),
                        Err(TaskSendError::Closed) => panic!("channel closed early"),
                    }
                }
                worker_posted.fetch_add(1, Ordering::SeqCst);
            }
        });

        // Drain while the worker posts: the queue saturates and recovers, and
        // no command may be lost, duplicated, or applied re-entrantly
        // (commands posted while a drain is in flight are applied by the
        // next drain, never inside the current one).
        let mut applied = 0usize;
        while applied < TOTAL {
            let report = ui.drain_task_commands();
            assert_eq!(report.rejected, 0, "every command targets a live label");
            applied += report.applied;
            thread::yield_now();
        }
        worker.join().expect("worker thread");

        assert_eq!(posted.load(Ordering::SeqCst), TOTAL);
        assert_eq!(applied, TOTAL, "exactly-once delivery");
        assert_eq!(ui.drain_task_commands().total(), 0, "queue drained");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.clone()),
            Some(format!("tick-{}", TOTAL - 1)),
            "single producer is FIFO, so the last post wins"
        );

        assert_acyclic_parentage(&ui);
        assert_mock_mirror_is_exact(&ui);
    }

    /// Lifecycle completion tokens survive a saturated
    /// bounded queue, the way the lossy/lossless taxonomy promises.
    ///
    /// The worker provably saturates the 256-slot queue first (the 257th
    /// lossy telemetry post reports `Full`), then runs 500 tasks whose
    /// `Finished` tokens all travel through `send_lossless` while the UI
    /// thread drains. Every token must arrive exactly once, in task order,
    /// and telemetry may drop without ever stranding the state machine.
    #[test]
    #[cfg(feature = "async")]
    fn lifecycle_tokens_survive_a_saturated_task_queue() {
        use crate::async_ui::{TaskId, TaskSendError};
        use std::sync::mpsc::channel;
        use std::time::{Duration, Instant};

        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let proxy = ui.task_proxy();
        let capacity = proxy.capacity();

        const TASKS: usize = 500;
        const SAMPLES_PER_TASK: usize = 3;

        let (saturated_tx, saturated_rx) = channel();
        let worker_proxy = proxy.clone();
        let worker = std::thread::spawn(move || {
            // Phase 1: deterministic saturation. Filling within capacity must
            // succeed; the next lossy sample must report Full.
            let filler = worker_proxy.start_task();
            for index in 0..capacity {
                worker_proxy
                    .progress(&filler, index as f64)
                    .expect("filling within capacity");
            }
            assert_eq!(
                worker_proxy.progress(&filler, f64::MAX),
                Err(TaskSendError::Full),
                "the queue must be saturated here"
            );
            saturated_tx.send(()).expect("signal saturation");

            // The filler's own completion is sent while the queue is still
            // saturated: the lossless path waits for the UI thread to drain.
            worker_proxy
                .finish_lossless(&filler, Duration::from_secs(10))
                .expect("the filler task completes losslessly too");

            // Phase 2: 500 task lifecycles. Telemetry may be skipped under
            // pressure; every completion token is sent losslessly.
            let mut dropped_samples = 0usize;
            for _ in 0..TASKS {
                let token = worker_proxy.start_task();
                for _ in 0..SAMPLES_PER_TASK {
                    if worker_proxy.progress(&token, 1.0).is_err() {
                        dropped_samples += 1;
                    }
                }
                worker_proxy
                    .finish_lossless(&token, Duration::from_secs(10))
                    .expect("lifecycle token must survive queue saturation");
            }
            dropped_samples
        });

        saturated_rx.recv().expect("worker saturated the queue");

        // Drain everything; the deadline turns a missed token into a clear
        // failure instead of a hanging test.
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut finished = Vec::new();
        while finished.len() < TASKS + 1 {
            while let Some(event) = ui.poll_event().expect("poll") {
                if let UiEvent::Task(TaskEvent::Finished { task }) = event {
                    finished.push(task);
                }
            }
            assert!(
                Instant::now() < deadline,
                "only {} of {} completion tokens arrived before the deadline",
                finished.len(),
                TASKS + 1
            );
            std::thread::yield_now();
        }
        let _dropped_samples = worker.join().expect("worker thread");

        // Every completion token arrived exactly once, in per-producer order
        // (task ids are minted 1..=TASKS+1 by this single worker).
        let expected: Vec<TaskId> = (1..=TASKS as u64 + 1).map(TaskId).collect();
        assert_eq!(
            finished, expected,
            "completion tokens must arrive exactly once, in order"
        );
        assert_eq!(ui.drain_task_commands().total(), 0, "queue drained");
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn set_text_completion_items_records_on_text_inputs_only() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let input = ui.create(WidgetKind::TextInput, Some("alp")).unwrap();
        let area = ui.create(WidgetKind::TextArea, Some("alp")).unwrap();
        let label = ui.create(WidgetKind::Label, Some("plain")).unwrap();

        ui.set_text_completion_items(input, &["alpha".to_owned()])
            .expect("TextInput accepts completion items");
        assert_eq!(
            ui.widget(input).unwrap().completion_items,
            vec!["alpha".to_owned()]
        );
        assert_eq!(
            ui.backend().created.get(&input).unwrap().completion_items,
            vec!["alpha".to_owned()],
            "the shared spec and the Mock record agree"
        );

        // TextArea and Label stay outside the applicability row, and the
        // refusal is transactional on both sides.
        for widget in [area, label] {
            let before = ui.widget(widget).cloned();
            let error = ui
                .set_text_completion_items(widget, &["nope".to_owned()])
                .expect_err("completion is TextInput-only");
            assert_eq!(
                error,
                GuiError::UnsupportedWidget("set_text_completion_items")
            );
            assert_eq!(ui.widget(widget).cloned(), before);
            assert!(ui.widget(widget).unwrap().completion_items.is_empty());
        }
    }

    #[test]
    fn hidden_widget_in_container_does_not_take_layout_space_and_has_zero_dimension() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui
            .create(WidgetKind::Container, Some("col"))
            .expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical");

        let item1 = ui.create(WidgetKind::Label, Some("item1")).expect("item1");
        ui.set_size(item1, 200, 30).expect("item1 size");

        #[cfg(feature = "widgets-pickers")]
        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("hidden_chooser"))
            .expect("chooser");
        #[cfg(not(feature = "widgets-pickers"))]
        let chooser = ui
            .create(WidgetKind::Button, Some("hidden_chooser"))
            .expect("chooser");
        ui.set_size(chooser, 200, 40).expect("chooser size");

        let item2 = ui.create(WidgetKind::Label, Some("item2")).expect("item2");
        ui.set_size(item2, 200, 30).expect("item2 size");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, item1).expect("attach item1");
        ui.attach(column, chooser).expect("attach chooser");
        ui.attach(column, item2).expect("attach item2");

        // Hide chooser before computing layout
        ui.hide(chooser).expect("hide chooser");
        assert!(!ui.is_visible(chooser));
        assert!(ui.is_visible(item1));
        assert!(ui.is_visible(item2));

        ui.compute_layout(window, 400.0, 300.0)
            .expect("layout pass");

        // Hidden chooser must have zero dimension
        assert_eq!(
            ui.widget(chooser).and_then(|spec| spec.size),
            Some((0, 0)),
            "hidden widget must report zero dimension in computed size"
        );
        let chooser_node = *ui.layout_nodes.get(&chooser).expect("layout node");
        let chooser_layout = ui.layout_tree.layout(chooser_node).expect("layout");
        assert_eq!(chooser_layout.width, 0.0);
        assert_eq!(chooser_layout.height, 0.0);

        // item2 must not be displaced by the hidden chooser
        let item1_y = ui
            .widget(item1)
            .and_then(|spec| spec.position)
            .map(|pos| pos.1)
            .unwrap_or(0);
        let item2_y = ui
            .widget(item2)
            .and_then(|spec| spec.position)
            .map(|pos| pos.1)
            .unwrap_or(0);
        assert_eq!(item1_y, 0);
        assert_eq!(
            item2_y, 30,
            "item2 must follow immediately after item1 without space taken by hidden chooser"
        );

        // Re-showing the chooser restores its layout participation
        ui.show(chooser).expect("show chooser");
        assert!(ui.is_visible(chooser));
        ui.compute_layout(window, 400.0, 300.0)
            .expect("layout pass");

        assert_eq!(
            ui.widget(chooser).and_then(|spec| spec.size),
            Some((200, 40)),
            "visible chooser restores its size"
        );
        let item2_y_after = ui
            .widget(item2)
            .and_then(|spec| spec.position)
            .map(|pos| pos.1)
            .unwrap_or(0);
        assert_eq!(
            item2_y_after, 70,
            "item2 must now be placed after item1 (30) + chooser (40)"
        );
    }

    #[test]
    fn warm_layout_pass_restores_flow_geometry_after_set_position() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical");
        ui.attach(window, column).expect("column");
        let label = ui.create(WidgetKind::Label, Some("row")).expect("label");
        ui.attach(column, label).expect("label");

        ui.compute_layout(window, 640.0, 480.0).expect("cold pass");
        let computed = ui.widget(label).and_then(|spec| spec.position);
        ui.set_position(label, 123, 45)
            .expect("imperative position");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.position),
            Some((123, 45))
        );

        // Skipping the write-back on a warm pass must not let an
        // imperative position outlive the flow pass that owns it.
        ui.compute_layout(window, 640.0, 480.0).expect("warm pass");
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.position),
            computed,
            "a layout pass restores computed flow geometry"
        );
    }

    /// Lays out eight 24 px labels and a row of buttons in a window far too
    /// short for them, with or without a backend compression floor.
    /// Label rects and button rects as `(y, height)` / `(x, width)` pairs.
    type ColumnRects = (Vec<(i32, i32)>, Vec<(i32, i32)>);

    fn compressed_column(floor: Option<(i32, i32)>) -> ColumnRects {
        let mut ui = Ui::new(CustomMeasuringBackend {
            inner: MockBackend::with_natural_sizes(),
            compressed_floor: floor,
            ..CustomMeasuringBackend::default()
        });
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("column direction");
        ui.attach(window, column).expect("attach column");
        let mut labels = Vec::new();
        for index in 0..8 {
            let label = ui
                .create(WidgetKind::Label, Some(&format!("Row {index}")))
                .expect("label");
            ui.attach(column, label).expect("attach label");
            labels.push(label);
        }
        let row = ui.create(WidgetKind::Container, None).expect("row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        ui.attach(column, row).expect("attach row");
        let mut buttons = Vec::new();
        for text in ["New", "Save", "Undo", "Redo", "Clear"] {
            let button = ui.create(WidgetKind::Button, Some(text)).expect("button");
            ui.attach(row, button).expect("attach button");
            buttons.push(button);
        }
        ui.compute_layout(window, 120.0, 64.0).expect("layout");
        let rows = labels
            .iter()
            .map(|id| {
                let spec = ui.widget(*id).expect("label spec");
                (
                    spec.position.unwrap_or((0, 0)).1,
                    spec.size.unwrap_or((0, 0)).1,
                )
            })
            .collect();
        let cols = buttons
            .iter()
            .map(|id| {
                let spec = ui.widget(*id).expect("button spec");
                (
                    spec.position.unwrap_or((0, 0)).0,
                    spec.size.unwrap_or((0, 0)).0,
                )
            })
            .collect();
        (rows, cols)
    }

    #[test]
    fn compression_floor_keeps_quantized_leaves_from_overlapping() {
        // Without a floor the shared pass compresses leaves to fit (desktop
        // behaviour): eight labels share 64 px, so each is far below 16 px.
        let (rows, _) = compressed_column(None);
        assert!(
            rows.iter().any(|(_, h)| *h < 16),
            "default lanes still compress: {rows:?}"
        );

        // A lane that declares a 16 px floor (TUI: one cell row) never gets
        // a leaf shorter than the floor or a sibling that starts above the
        // previous one's bottom edge, and row leaves keep their floor width.
        let (rows, cols) = compressed_column(Some((40, 16)));
        let mut bottom = i32::MIN;
        for (y, h) in &rows {
            assert!(*h >= 16, "leaf compressed below the floor: {rows:?}");
            assert!(*y >= bottom, "siblings overlap: {rows:?}");
            bottom = y + h;
        }
        let mut right = i32::MIN;
        for (x, w) in &cols {
            assert!(*w >= 40, "row leaf compressed below the floor: {cols:?}");
            assert!(*x >= right, "row siblings overlap: {cols:?}");
            right = x + w;
        }
    }

    #[test]
    fn creation_time_parent_attaches_through_the_backend() {
        let mut ui = Ui::new(CustomMeasuringBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let child = ui
            .create_with(WidgetKind::Label, |spec| {
                spec.text = Some("child".to_owned());
                spec.parent = Some(window);
            })
            .expect("create with parent");

        // GTK and Cocoa build the native control unparented, so the shared
        // model may only record the edge after the lane accepted it.
        assert_eq!(ui.backend().add_child_calls, 1);
        assert_eq!(ui.widget(child).and_then(|spec| spec.parent), Some(window));
        assert_eq!(
            ui.children_index.get(&window),
            Some(&vec![child]),
            "exactly one edge is recorded"
        );
        assert_eq!(ui.layout_nodes.len(), ui.widget_count());
    }

    #[test]
    fn creation_time_parent_must_exist_before_any_widget_is_created() {
        let mut ui = Ui::new(CustomMeasuringBackend::default());
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let before = ui.widget_count();

        let error = ui
            .create_with(WidgetKind::Label, |spec| {
                spec.parent = Some(WidgetId(999));
            })
            .expect_err("a missing parent is refused like attach does");
        assert_eq!(error, GuiError::WidgetNotFound(999));
        assert_eq!(ui.widget_count(), before, "no orphan widget is created");
        assert_eq!(ui.layout_nodes.len(), before, "no orphan layout node");
        assert!(
            !ui.children_index.contains_key(&WidgetId(999)),
            "a refused creation records no edge"
        );
        assert_eq!(
            ui.backend().created.len(),
            before,
            "nothing reached the lane"
        );

        // The valid parent still works afterwards.
        let child = ui
            .create_with(WidgetKind::Label, |spec| spec.parent = Some(window))
            .expect("valid creation-time parent");
        assert_eq!(ui.widget(child).and_then(|spec| spec.parent), Some(window));
    }

    #[test]
    fn refused_creation_time_attachment_rolls_the_widget_back() {
        let backend = CustomMeasuringBackend {
            reject_add_child: true,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let before = ui.widget_count();

        let error = ui
            .create_with(WidgetKind::Label, |spec| spec.parent = Some(window))
            .expect_err("the lane refuses the attachment");
        assert!(matches!(error, GuiError::Backend(_)));
        assert_eq!(ui.widget_count(), before, "the widget is rolled back");
        assert_eq!(ui.layout_nodes.len(), before);
        assert_eq!(
            ui.backend().created.len(),
            before,
            "the refused native widget is removed"
        );
        assert!(!ui.children_index.contains_key(&window) || ui.children_index[&window].is_empty());
    }

    #[test]
    fn refused_attach_and_reparent_leave_the_previous_edge_in_place() {
        let backend = CustomMeasuringBackend {
            reject_add_child: true,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        // Attach the fixture first; the rejection is switched on only for
        // the calls under test.
        ui.backend_mut().reject_add_child = false;
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let first = ui
            .create(WidgetKind::Container, Some("first"))
            .expect("first");
        let second = ui
            .create(WidgetKind::Container, Some("second"))
            .expect("second");
        let child = ui.create(WidgetKind::Label, Some("child")).expect("child");
        ui.attach(window, first).expect("window -> first");
        ui.attach(window, second).expect("window -> second");
        ui.backend_mut().reject_add_child = true;

        let error = ui.attach(first, child).expect_err("attach is refused");
        assert!(matches!(error, GuiError::Backend(_)));
        assert_eq!(
            ui.widget(child).and_then(|spec| spec.parent),
            None,
            "a refused attach must not claim a parent"
        );
        assert!(
            !ui.children_index
                .get(&first)
                .is_some_and(|children| children.contains(&child)),
            "a refused attach must not record an index edge"
        );

        // The same rollback holds for a reparent.
        ui.backend_mut().reject_add_child = false;
        ui.attach(second, child).expect("seed the old edge");
        ui.backend_mut().reject_add_child = true;
        let error = ui.reparent(child, first).expect_err("reparent is refused");
        assert!(matches!(error, GuiError::Backend(_)));
        assert_eq!(
            ui.widget(child).and_then(|spec| spec.parent),
            Some(second),
            "the previous parent edge survives a refused reparent"
        );
        assert!(ui.children_index[&second].contains(&child));
        assert!(!ui
            .children_index
            .get(&first)
            .is_some_and(|children| children.contains(&child)));
    }

    #[test]
    fn refused_row_writes_leave_the_spec_rows_untouched() {
        let backend = CustomMeasuringBackend {
            reject_row_writes: true,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let list = ui.create(WidgetKind::DataList, Some("list")).expect("list");
        ui.set_data_list_items(list, &["seed".to_owned()])
            .expect_err("the lane refuses row writes");
        assert!(
            ui.widget(list).expect("spec").data_list_items.is_empty(),
            "a refused list write stores nothing"
        );

        let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
        let error = ui
            .set_data_grid_rows(grid, &[vec!["a".to_owned()]])
            .expect_err("the lane refuses grid rows");
        assert!(matches!(error, GuiError::Backend(_)));
        assert!(
            ui.widget(grid).expect("spec").data_grid_rows.is_empty(),
            "a refused grid write stores nothing"
        );

        // Acceptance stores the value in both places.
        ui.backend_mut().reject_row_writes = false;
        ui.set_data_list_items(list, &["seed".to_owned()])
            .expect("accepted");
        assert_eq!(
            ui.widget(list).expect("spec").data_list_items,
            vec!["seed".to_owned()]
        );
    }

    #[test]
    fn refused_keyed_row_writes_leave_spec_selection_and_baseline_untouched() {
        let backend = CustomMeasuringBackend {
            reject_row_writes: false,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let list = ui.create(WidgetKind::DataList, Some("list")).expect("list");
        let initial_rows = vec![RowSet::new(1, &["row1"]), RowSet::new(2, &["row2"])];
        ui.set_rows_keyed(list, &initial_rows).expect("initial set");
        ui.set_selected_index(list, 0).expect("select first");
        assert_eq!(ui.widget(list).expect("spec").selected_index, Some(0));
        assert_eq!(ui.selected_row_key(list), Some(RowKey(1)));

        // Refused row write: attempting to update to rows where RowKey(1) is removed.
        // Previously this cleared the selection before failing the row write.
        ui.backend_mut().reject_row_writes = true;
        let new_rows = vec![RowSet::new(2, &["row2_updated"]), RowSet::new(3, &["row3"])];
        let err = ui
            .set_rows_keyed(list, &new_rows)
            .expect_err("refused row write");
        assert!(matches!(err, GuiError::Backend(_)));

        // Selection, rows, and keyed baseline must all be untouched!
        assert_eq!(
            ui.widget(list).expect("spec").selected_index,
            Some(0),
            "selection index remains intact"
        );
        assert_eq!(
            ui.selected_row_key(list),
            Some(RowKey(1)),
            "selected row key remains intact"
        );
        assert_eq!(
            ui.widget(list).expect("spec").data_list_items,
            vec!["row1".to_string(), "row2".to_string()],
            "data_list_items remains untouched"
        );
    }

    #[test]
    fn remove_drops_window_callbacks_and_theme_overrides() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        ui.on_window_close(window, || {}).expect("close callback");
        ui.on_window_resize(window, |_, _| {})
            .expect("resize callback");
        let _ = ui.set_theme_override(window, ThemeOverride::Padding(4));

        ui.remove(window).expect("remove");
        assert!(!ui.on_window_close.contains_key(&window));
        assert!(!ui.on_window_resize.contains_key(&window));
        assert!(!ui.theme_overrides.contains_key(&window));
        assert!(ui.widgets.is_empty());
    }

    #[test]
    fn unchanged_window_layout_pass_reuses_the_cached_root() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui.create(WidgetKind::Container, None).expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical");
        ui.attach(window, column).expect("attach column");
        for _ in 0..8 {
            let label = ui.create(WidgetKind::Label, Some("row")).expect("label");
            ui.attach(column, label).expect("attach label");
        }

        ui.compute_layout(window, 640.0, 480.0)
            .expect("initial pass");
        let hits = ui.layout_tree.metrics().cache_hits;
        let misses = ui.layout_tree.metrics().cache_misses;
        let solves = ui.layout_tree.metrics().solves;
        let style_updates = ui.layout_tree.metrics().style_updates;
        let geometry: Vec<Option<(i32, i32)>> =
            ui.widgets.values().map(|spec| spec.position).collect();

        // Neither the Window normalization nor the child
        // normalization may rewrite an unchanged style, and the write-back
        // scan is skipped entirely on a root cache hit.
        ui.compute_layout(window, 640.0, 480.0)
            .expect("second pass");
        let metrics = ui.layout_tree.metrics();
        assert_eq!(metrics.cache_hits, hits + 1, "the second pass is a hit");
        assert_eq!(metrics.cache_misses, misses, "no solve on the second pass");
        assert_eq!(metrics.solves, solves + 1);
        assert_eq!(
            metrics.style_updates, style_updates,
            "an unchanged pass must not rewrite layout styles"
        );
        let geometry_after: Vec<Option<(i32, i32)>> =
            ui.widgets.values().map(|spec| spec.position).collect();
        assert_eq!(geometry_after, geometry, "cached geometry is unchanged");

        // A real resize still has to solve.
        ui.compute_layout(window, 641.0, 480.0)
            .expect("resize pass");
        assert_eq!(
            ui.layout_tree.metrics().cache_misses,
            misses + 1,
            "a size change is a cache miss"
        );
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn empty_or_childless_tabs_preserves_minimum_height_in_compute_layout() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui
            .create(WidgetKind::Container, Some("col"))
            .expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical");

        // 1. Childless Tabs widget
        let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs");
        let following = ui.create(WidgetKind::Label, Some("below")).expect("label");
        ui.set_size(following, 200, 20).expect("following size");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, tabs).expect("attach tabs");
        ui.attach(column, following).expect("attach following");

        ui.compute_layout(window, 500.0, 400.0)
            .expect("layout pass");

        let tabs_size = ui
            .widget(tabs)
            .and_then(|spec| spec.size)
            .expect("tabs size");
        assert!(
            tabs_size.1 >= MIN_TABS_HEIGHT as i32,
            "childless tabs must preserve minimum height ({}), got {}",
            MIN_TABS_HEIGHT,
            tabs_size.1
        );
        let tabs_node = *ui.layout_nodes.get(&tabs).expect("layout node");
        let tabs_layout = ui.layout_tree.layout(tabs_node).expect("layout");
        assert!(
            tabs_layout.height >= MIN_TABS_HEIGHT,
            "childless tabs layout height must be >= {}, got {}",
            MIN_TABS_HEIGHT,
            tabs_layout.height
        );
        let following_y = ui
            .widget(following)
            .and_then(|spec| spec.position)
            .map(|p| p.1)
            .unwrap_or(0);
        assert!(
            following_y >= MIN_TABS_HEIGHT as i32,
            "following widget y offset must be >= tabs minimum height, got {}",
            following_y
        );

        // 2. Tabs widget with empty container pages (WYSIWYG editor pattern)
        let page1 = ui.create(WidgetKind::Container, None).expect("page1");
        let page2 = ui.create(WidgetKind::Container, None).expect("page2");
        ui.attach(tabs, page1).expect("attach page1");
        ui.attach(tabs, page2).expect("attach page2");

        ui.compute_layout(window, 500.0, 400.0)
            .expect("layout pass with empty pages");

        let tabs_size_pages = ui
            .widget(tabs)
            .and_then(|spec| spec.size)
            .expect("tabs size with pages");
        assert!(
            tabs_size_pages.1 >= MIN_TABS_HEIGHT as i32,
            "tabs with empty container pages must preserve minimum height ({}), got {}",
            MIN_TABS_HEIGHT,
            tabs_size_pages.1
        );
        let following_y_pages = ui
            .widget(following)
            .and_then(|spec| spec.position)
            .map(|p| p.1)
            .unwrap_or(0);
        assert!(
            following_y_pages >= MIN_TABS_HEIGHT as i32,
            "following widget y offset must remain >= tabs minimum height with empty pages, got {}",
            following_y_pages
        );
    }

    /// Every `Tabs` page gets the whole `Tabs` box, so a page's
    /// vertical stack keeps each control on its own row instead of the pages
    /// splitting the width and shrinking their children to the strip height
    /// (the TUI / Win32 Preferences "Restore last session" and "Check for
    /// updates" overprint).
    #[test]
    #[cfg(all(feature = "widgets-containers", feature = "widgets-choice"))]
    fn tabs_pages_fill_the_tabs_box_and_keep_their_rows_apart() {
        for with_min in [true, false] {
            let mut ui = Ui::new(MockBackend::with_natural_sizes());
            let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
            let root = ui.create(WidgetKind::Container, None).expect("root");
            ui.set_container_direction(root, ContainerDirection::Vertical)
                .expect("vertical");
            ui.attach(window, root).expect("attach root");
            let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs");
            ui.attach(root, tabs).expect("attach tabs");
            if with_min {
                ui.set_min_size(tabs, 600, 300).expect("tabs min");
            }
            let mut pages = Vec::new();
            let mut rows = Vec::new();
            for _ in 0..3 {
                let page = ui.create(WidgetKind::Container, None).expect("page");
                ui.set_container_direction(page, ContainerDirection::Vertical)
                    .expect("page vertical");
                ui.set_container_gap(page, 10).expect("page gap");
                ui.attach(tabs, page).expect("attach page");
                for text in ["Restore last session", "Check for updates", "Theme"] {
                    let check = ui
                        .create(WidgetKind::Checkbox, Some(text))
                        .expect("checkbox");
                    ui.attach(page, check).expect("attach checkbox");
                    rows.push((page, check));
                }
                pages.push(page);
            }
            ui.compute_layout(window, 640.0, 480.0).expect("layout");
            let (tabs_w, tabs_h) = ui
                .widget(tabs)
                .and_then(|spec| spec.size)
                .expect("tabs size");
            let first = ui
                .widget(pages[0])
                .and_then(|spec| spec.size)
                .expect("page size");
            for &page in &pages {
                let (w, h) = ui
                    .widget(page)
                    .and_then(|spec| spec.size)
                    .expect("page size");
                assert_eq!(
                    (w, h),
                    first,
                    "every page gets the same box (min={with_min})"
                );
                assert_eq!(h, tabs_h, "page fills the Tabs height (min={with_min})");
                // Pages never split the Tabs width between them.
                assert!(
                    w * 2 > tabs_w && w <= tabs_w,
                    "page width {w} vs Tabs {tabs_w} (min={with_min})"
                );
            }
            for page in pages {
                let mut bottom = 0;
                for &(_, check) in rows.iter().filter(|(owner, _)| *owner == page) {
                    let spec = ui.widget(check).expect("checkbox spec");
                    let (_, y) = spec.position.expect("checkbox position");
                    let (_, h) = spec.size.expect("checkbox size");
                    assert!(h >= 24, "checkbox keeps its natural height, got {h}");
                    assert!(
                        y >= bottom,
                        "checkbox rows overlap: y={y} < previous bottom {bottom}"
                    );
                    bottom = y + h;
                }
            }
        }
    }

    #[derive(Debug, Default)]
    struct CustomMeasuringBackend {
        inner: MockBackend,
        /// Fixed per-character advance reported by `measure_text_style` when
        /// set; `None` uses the default trait fallback.
        text_style_width_scale: Option<f32>,
        tabs_natural_height: Option<i32>,
        compressed_floor: Option<(i32, i32)>,
        reject_file_drop: bool,
        reject_add_child: bool,
        reject_row_writes: bool,
        reject_theme: bool,
        reject_theme_override: bool,
        add_child_calls: usize,
        chrome_toolbar: bool,
        split_divider_thickness: Option<i32>,
        gpu_canvas_window_handle: Option<crate::window_handle::NativeWindowHandle>,
    }

    impl std::ops::Deref for CustomMeasuringBackend {
        type Target = MockBackend;
        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    impl std::ops::DerefMut for CustomMeasuringBackend {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.inner
        }
    }

    impl TextMeasure for CustomMeasuringBackend {
        fn measure_text(
            &self,
            widget_id: crate::widgets::WidgetId,
            known_dimensions: crate::layout::Size<Option<f32>>,
            available_space: crate::layout::Size<crate::layout::AvailableSpace>,
        ) -> Option<crate::layout::Size<f32>> {
            self.inner
                .measure_text(widget_id, known_dimensions, available_space)
        }

        fn measure_text_style(
            &self,
            _widget_id: crate::widgets::WidgetId,
            text: &str,
            style: TextMeasureStyle,
        ) -> Option<crate::layout::Size<f32>> {
            let scale = self.text_style_width_scale?;
            let bold = if style.bold { 1.25 } else { 1.0 };
            let italic = if style.italic { 1.1 } else { 1.0 };
            let size = style.font_size_pt.unwrap_or(13.0);
            let width = text.chars().count() as f32 * scale * bold * italic * (size / 13.0);
            Some(crate::layout::Size::new(width, size * 2.0))
        }
    }

    impl Backend for CustomMeasuringBackend {
        type NativeHandle = <MockBackend as Backend>::NativeHandle;

        fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
            #[cfg(feature = "widgets-containers")]
            if let Some(h) = self.tabs_natural_height {
                if self.inner.created.get(&widget_id).map(|s| s.kind) == Some(WidgetKind::Tabs) {
                    return Some((200, h));
                }
            }
            if self.chrome_toolbar
                && self.inner.created.get(&widget_id).map(|s| s.kind) == Some(WidgetKind::Toolbar)
            {
                return Some((0, 0));
            }
            self.inner.natural_size(widget_id)
        }

        fn min_compressed_size(&self, _widget_id: WidgetId) -> Option<(i32, i32)> {
            self.compressed_floor
        }

        fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
            self.inner.create_widget(spec)
        }
        fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
            self.inner.create_menu(menu_id)
        }
        fn add_submenu(
            &mut self,
            parent_id: MenuId,
            submenu_id: MenuId,
            slot_id: MenuItemId,
            text: &str,
        ) -> GuiResult<()> {
            self.inner.add_submenu(parent_id, submenu_id, slot_id, text)
        }
        fn create_menu_item(
            &mut self,
            menu_id: MenuId,
            item_id: MenuItemId,
            text: &str,
            shortcut: Option<&str>,
        ) -> GuiResult<()> {
            self.inner
                .create_menu_item(menu_id, item_id, text, shortcut)
        }
        fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
            self.inner.attach_menu_to_window(window_id, menu_id)
        }
        fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
            self.inner.attach_context_menu(widget_id, menu_id)
        }
        fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
            self.inner.set_text(widget_id, text)
        }
        fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
            self.inner.set_checked(widget_id, checked)
        }
        fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
            self.inner.set_value(widget_id, value)
        }
        fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
            self.inner.set_range(widget_id, min, max)
        }
        fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
            self.inner.set_step(widget_id, step)
        }
        fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
            self.inner.set_selected_index(widget_id, index)
        }
        fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
            self.inner.set_tab_items(widget_id, items)
        }
        fn set_selected_indices(
            &mut self,
            widget_id: WidgetId,
            indices: &[usize],
        ) -> GuiResult<()> {
            self.inner.set_selected_indices(widget_id, indices)
        }
        fn set_row_drag(
            &mut self,
            widget_id: WidgetId,
            source: bool,
            target: bool,
        ) -> GuiResult<()> {
            self.inner.set_row_drag(widget_id, source, target)
        }
        fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
            if self.reject_file_drop && enabled {
                return Err(GuiError::UnsupportedCapability("drag_file_drop".to_owned()));
            }
            self.inner.set_file_drop_target(widget_id, enabled)
        }
        fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
            self.inner.set_size(widget_id, width, height)
        }
        fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
            self.inner.set_min_size(widget_id, width, height)
        }
        fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
            if self.reject_row_writes {
                return Err(GuiError::Backend("row write refused".to_owned()));
            }
            self.inner.set_data_list_items(widget_id, items)
        }
        fn apply_row_delta(
            &mut self,
            widget_id: WidgetId,
            ops: &[crate::widgets::RowOp],
        ) -> GuiResult<()> {
            if self.reject_row_writes {
                return Err(GuiError::Backend("row write refused".to_owned()));
            }
            self.inner.apply_row_delta(widget_id, ops)
        }
        fn set_data_grid_rows(
            &mut self,
            widget_id: WidgetId,
            rows: Arc<Vec<Vec<String>>>,
        ) -> GuiResult<()> {
            if self.reject_row_writes {
                return Err(GuiError::Backend("row write refused".to_owned()));
            }
            self.inner.set_data_grid_rows(widget_id, rows)
        }
        fn set_data_grid_model(
            &mut self,
            widget_id: WidgetId,
            model: Box<dyn crate::widgets::DataGridModel>,
        ) -> GuiResult<()> {
            self.inner.set_data_grid_model(widget_id, model)
        }
        fn set_data_grid_row_height(
            &mut self,
            widget_id: WidgetId,
            row: usize,
            height: i32,
        ) -> GuiResult<()> {
            self.inner.set_data_grid_row_height(widget_id, row, height)
        }
        fn set_data_grid_col_width(
            &mut self,
            widget_id: WidgetId,
            col: usize,
            width: i32,
        ) -> GuiResult<()> {
            self.inner.set_data_grid_col_width(widget_id, col, width)
        }
        fn set_data_grid_frozen_panes(
            &mut self,
            widget_id: WidgetId,
            rows: usize,
            cols: usize,
        ) -> GuiResult<()> {
            self.inner.set_data_grid_frozen_panes(widget_id, rows, cols)
        }
        fn set_data_grid_selection(
            &mut self,
            widget_id: WidgetId,
            selection: &[(usize, usize)],
        ) -> GuiResult<()> {
            self.inner.set_data_grid_selection(widget_id, selection)
        }
        fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
            self.inner.set_tree_items(widget_id, items)
        }
        fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
            self.inner.set_position(widget_id, x, y)
        }
        fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
            self.inner.set_background_color(widget_id, color)
        }
        fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
            self.inner.set_alert_level(widget_id, level)
        }
        fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
            self.inner.set_image_source(widget_id, source)
        }
        fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
            self.inner.set_date_value(widget_id, iso_date)
        }
        fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
            self.inner.set_link_url(widget_id, url)
        }
        fn set_container_direction(
            &mut self,
            widget_id: WidgetId,
            direction: ContainerDirection,
        ) -> GuiResult<()> {
            self.inner.set_container_direction(widget_id, direction)
        }
        fn set_container_scroll(
            &mut self,
            widget_id: WidgetId,
            vertical: bool,
            horizontal: bool,
        ) -> GuiResult<()> {
            self.inner
                .set_container_scroll(widget_id, vertical, horizontal)
        }
        fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
            self.inner.set_container_gap(widget_id, gap)
        }
        fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
            self.inner.set_container_padding(widget_id, padding)
        }
        fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            self.inner.draw_demo_cube(widget_id)
        }
        fn create_gpu_fallback(
            &mut self,
            spec: &WidgetSpec,
            policy: GpuDegradationPolicy,
        ) -> GuiResult<()> {
            self.inner.create_gpu_fallback(spec, policy)
        }
        fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
            self.inner.gpu_surface_capabilities()
        }
        fn set_canvas_scene(
            &mut self,
            widget_id: WidgetId,
            scene: &crate::CanvasScene,
        ) -> GuiResult<()> {
            self.inner.set_canvas_scene(widget_id, scene)
        }
        fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
            self.inner.native_handle(widget_id)
        }
        fn metal_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<MetalCanvasHandle> {
            self.inner.metal_canvas_handle(widget_id)
        }
        fn native_canvas_window_handle(
            &self,
            widget_id: WidgetId,
        ) -> GuiResult<crate::window_handle::NativeWindowHandle> {
            if let Some(handle) = self.gpu_canvas_window_handle {
                return Ok(handle);
            }
            self.inner.native_canvas_window_handle(widget_id)
        }
        fn widget_client_extent(&self, widget_id: WidgetId) -> Option<(f32, f32, u32, u32)> {
            self.inner.widget_client_extent(widget_id)
        }
        fn split_pane_divider_thickness(&self, widget_id: WidgetId) -> i32 {
            self.split_divider_thickness
                .unwrap_or_else(|| self.inner.split_pane_divider_thickness(widget_id))
        }
        fn set_split_ratio(&mut self, widget_id: WidgetId, ratio: u8) -> GuiResult<()> {
            self.inner.set_split_ratio(widget_id, ratio)
        }
        fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
            self.add_child_calls += 1;
            if self.reject_add_child {
                return Err(GuiError::Backend("attach refused".to_owned()));
            }
            self.inner.add_child(parent, child)
        }
        fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            self.inner.show(widget_id)
        }
        fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            self.inner.hide(widget_id)
        }
        fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            self.inner.remove(widget_id)
        }
        fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
            self.inner.set_enabled(widget_id, enabled)
        }
        fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            self.inner.activate(widget_id)
        }
        fn data_dir(&self) -> GuiResult<PathBuf> {
            self.inner.data_dir()
        }
        fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
            self.inner.set_tooltip(widget_id, text)
        }
        fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
            self.inner.poll_event()
        }
        fn wait_event(&mut self) -> GuiResult<UiEvent> {
            self.inner.wait_event()
        }
        fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
            self.inner.show_confirm_dialog(token, title, message)
        }
        fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
            if self.reject_theme {
                return Err(GuiError::Backend("theme rejected".to_owned()));
            }
            self.inner.set_theme(theme)
        }
        fn set_theme_override(
            &mut self,
            widget_id: WidgetId,
            theme_override: ThemeOverride,
        ) -> GuiResult<()> {
            if self.reject_theme_override {
                return Err(GuiError::Backend("theme override rejected".to_owned()));
            }
            self.inner.set_theme_override(widget_id, theme_override)
        }
        fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
            if self.reject_theme_override {
                return Err(GuiError::Backend(
                    "clear theme override rejected".to_owned(),
                ));
            }
            self.inner.clear_theme_overrides(widget_id)
        }
    }

    #[test]
    fn tray_default_stubs_return_unsupported_capability() {
        let mut ui = Ui::new(CustomMeasuringBackend::default());
        assert_eq!(
            ui.create_tray_icon("Test"),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.destroy_tray_icon(TrayIconId(1)),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.set_tray_icon_tooltip(TrayIconId(1), "Tip"),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.set_tray_icon_menu(TrayIconId(1), None),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.set_tray_icon_visible(TrayIconId(1), true),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.create_tray_icon_with_icon("Test", vec![1, 2, 3, 4]),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
        assert_eq!(
            ui.set_tray_icon_icon(TrayIconId(1), Some(vec![1, 2, 3, 4])),
            Err(GuiError::UnsupportedCapability("tray_icon".to_string()))
        );
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn tabs_strip_respects_dynamic_natural_height_from_backend() {
        // 1. Natural height 44px (e.g. touch/large typography floor)
        let backend = CustomMeasuringBackend {
            inner: MockBackend::default(),
            tabs_natural_height: Some(44),
            reject_file_drop: false,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("w")).expect("window");
        let column = ui
            .create(WidgetKind::Container, Some("col"))
            .expect("column");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical");

        let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs");
        let following = ui.create(WidgetKind::Label, Some("below")).expect("label");
        ui.set_size(following, 200, 20).expect("following size");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, tabs).expect("attach tabs");
        ui.attach(column, following).expect("attach following");

        // Verify min_tabs_height and tabs_min_height return 44.0
        assert_eq!(ui.min_tabs_height(tabs), 44.0);
        assert_eq!(ui.tabs_min_height(tabs), 44.0);

        ui.compute_layout(window, 500.0, 400.0)
            .expect("layout pass");

        let tabs_size = ui
            .widget(tabs)
            .and_then(|spec| spec.size)
            .expect("tabs size");
        assert!(
            tabs_size.1 >= 44,
            "tabs with natural height 44px must preserve dynamic floor (got {})",
            tabs_size.1
        );
        let tabs_node = *ui.layout_nodes.get(&tabs).expect("layout node");
        let tabs_layout = ui.layout_tree.layout(tabs_node).expect("layout");
        assert!(
            tabs_layout.height >= 44.0,
            "layout height must respect 44.0 floor instead of clamping to 30.0 (got {})",
            tabs_layout.height
        );
        let following_y = ui
            .widget(following)
            .and_then(|spec| spec.position)
            .map(|p| p.1)
            .unwrap_or(0);
        assert!(
            following_y >= 44,
            "following widget y offset must be >= 44 (got {})",
            following_y
        );

        // 2. Tabs with empty container pages and 36px natural height
        let backend36 = CustomMeasuringBackend {
            inner: MockBackend::default(),
            tabs_natural_height: Some(36),
            reject_file_drop: false,
            ..CustomMeasuringBackend::default()
        };
        let mut ui36 = Ui::new(backend36);
        let window36 = ui36.create(WidgetKind::Window, Some("w")).expect("window");
        let column36 = ui36
            .create(WidgetKind::Container, Some("col"))
            .expect("column");
        ui36.set_container_direction(column36, ContainerDirection::Vertical)
            .expect("vertical");

        let tabs36 = ui36.create(WidgetKind::Tabs, None).expect("tabs");
        let page1 = ui36.create(WidgetKind::Container, None).expect("page1");
        let page2 = ui36.create(WidgetKind::Container, None).expect("page2");
        ui36.attach(tabs36, page1).expect("attach page1");
        ui36.attach(tabs36, page2).expect("attach page2");

        let following36 = ui36
            .create(WidgetKind::Label, Some("below"))
            .expect("label");
        ui36.set_size(following36, 200, 20).expect("following size");

        ui36.attach(window36, column36).expect("attach column");
        ui36.attach(column36, tabs36).expect("attach tabs");
        ui36.attach(column36, following36)
            .expect("attach following");

        assert_eq!(ui36.min_tabs_height(tabs36), 36.0);
        ui36.compute_layout(window36, 500.0, 400.0)
            .expect("layout pass 36");

        let tabs36_size = ui36
            .widget(tabs36)
            .and_then(|spec| spec.size)
            .expect("tabs size");
        assert!(
            tabs36_size.1 >= 36,
            "tabs with empty pages and 36px natural height must preserve 36px floor (got {})",
            tabs36_size.1
        );
        let following36_y = ui36
            .widget(following36)
            .and_then(|spec| spec.position)
            .map(|p| p.1)
            .unwrap_or(0);
        assert!(
            following36_y >= 36,
            "following widget y offset must be >= 36 (got {})",
            following36_y
        );

        // 3. Fallback when natural size is None or <= 0
        let backend_none = CustomMeasuringBackend {
            inner: MockBackend::default(),
            tabs_natural_height: None,
            reject_file_drop: false,
            ..CustomMeasuringBackend::default()
        };
        let ui_none = Ui::new(backend_none);
        let tabs_none = WidgetId(42);
        assert_eq!(ui_none.min_tabs_height(tabs_none), MIN_TABS_HEIGHT);

        let backend_zero = CustomMeasuringBackend {
            inner: MockBackend::default(),
            tabs_natural_height: Some(0),
            reject_file_drop: false,
            ..CustomMeasuringBackend::default()
        };
        let ui_zero = Ui::new(backend_zero);
        assert_eq!(ui_zero.min_tabs_height(tabs_none), MIN_TABS_HEIGHT);
    }

    #[test]
    fn perf_010_subtree_teardown_scales_linearly_below_3x_ratio() {
        let n1 = 1500;
        let n2 = 3000;

        let mut ui1 = Ui::new(MockBackend::default());
        let parent1 = ui1.create(WidgetKind::Container, None).expect("container");
        for i in 0..n1 {
            let child = ui1
                .create_with(WidgetKind::Label, |spec| {
                    spec.text = Some(format!("c{}", i));
                    spec.parent = Some(parent1);
                })
                .expect("child");
            let _ = child;
        }

        let mut ui2 = Ui::new(MockBackend::default());
        let parent2 = ui2.create(WidgetKind::Container, None).expect("container");
        for i in 0..n2 {
            let child = ui2
                .create_with(WidgetKind::Label, |spec| {
                    spec.text = Some(format!("c{}", i));
                    spec.parent = Some(parent2);
                })
                .expect("child");
            let _ = child;
        }

        let start1 = std::time::Instant::now();
        ui1.remove(parent1).expect("remove parent1");
        let dur1 = start1.elapsed().as_nanos().max(1);

        let start2 = std::time::Instant::now();
        ui2.remove(parent2).expect("remove parent2");
        let dur2 = start2.elapsed().as_nanos().max(1);

        let ratio = (dur2 as f64) / (dur1 as f64);
        let limit = crate::test_budget::teardown_ratio_limit();
        assert!(
            ratio < limit,
            "Teardown ratio for 2N vs N must scale linearly (< {limit}x vs 4x+ quadratic), got {ratio:.2}x (dur1={dur1}ns, dur2={dur2}ns)"
        );
        assert!(ui1.widgets.is_empty());
        assert!(ui2.widgets.is_empty());
    }

    #[test]
    fn perf_014_leaf_attachment_short_circuits_cycle_check_and_detects_genuine_cycle() {
        let mut ui = Ui::new(MockBackend::default());
        let root = ui.create(WidgetKind::Window, None).expect("window");
        let mut current_parent = root;

        // Build a chain of 100 containers
        for _ in 0..100 {
            let next = ui.create(WidgetKind::Container, None).expect("container");
            ui.attach(current_parent, next)
                .expect("attach next to parent");
            current_parent = next;
        }

        // Attaching a newly created leaf child to the bottom of the 100-node chain is O(1)
        let leaf = ui.create(WidgetKind::Label, None).expect("label");
        let start = std::time::Instant::now();
        ui.attach(current_parent, leaf).expect("attach leaf");
        let elapsed = start.elapsed();
        // O(1) leaf check should take well under 100 microseconds locally
        // (typically under 5 us). CI gets the shared duration multiplier.
        let limit = crate::test_budget::duration_budget(std::time::Duration::from_micros(500));
        assert!(
            elapsed < limit,
            "Leaf attach took too long: {elapsed:?} (limit {limit:?})"
        );

        // However, attempting to close a cycle (making root a child of current_parent) is rejected
        let cycle_err = ui.attach(current_parent, root);
        assert!(cycle_err.is_err(), "Cycle attachment must be rejected");
    }

    #[test]
    fn perf_015_set_text_replaces_without_cloning_and_rolls_back_on_error() {
        let mut ui = Ui::new(MockBackend::default());
        let label = ui
            .create_with(WidgetKind::Label, |spec| {
                spec.text = Some("Initial".to_string());
            })
            .expect("label");

        // Happy path: text is updated
        ui.set_text(label, "Updated").expect("set_text");
        assert_eq!(ui.widget(label).unwrap().text.as_deref(), Some("Updated"));

        // Rollback on invalid NUL character
        let err = ui.set_text(label, "Bad\0String");
        assert!(err.is_err());
        assert_eq!(ui.widget(label).unwrap().text.as_deref(), Some("Updated"));
    }

    #[test]
    fn bug_007_refusing_backend_preserves_theme_and_overrides() {
        let backend = CustomMeasuringBackend {
            reject_theme: true,
            reject_theme_override: true,
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let button = ui.create(WidgetKind::Button, Some("Test")).expect("button");

        // Initial theme is Light
        assert_eq!(ui.theme_mode(), ThemeMode::Light);

        // Attempting to change theme when backend refuses must not alter ui.theme
        let err = ui.set_theme_mode(ThemeMode::Dark);
        assert!(err.is_err(), "refusing backend must error");
        assert_eq!(
            ui.theme_mode(),
            ThemeMode::Light,
            "theme must remain Light on error"
        );

        // Attempting to set theme override when backend refuses must not alter theme_overrides
        let override_spec = ThemeOverride::Background(crate::Color::rgb(255, 0, 0));
        let err = ui.set_theme_override(button, override_spec);
        assert!(
            err.is_err(),
            "refusing backend must error on theme override"
        );
        assert!(
            ui.theme_overrides(button).is_empty(),
            "theme overrides must remain empty when backend rejects"
        );
    }

    #[test]
    fn bug_005_max_layout_depth_boundary_test() {
        let mut ui = Ui::new(MockBackend::default());
        let root = ui.create(WidgetKind::Window, None).unwrap();
        let mut current = root;

        // Chain up to depth 128 (root is level 1, child 1 is level 2, ..., child 127 is level 128)
        for _ in 1..crate::layout::box_sizing::MAX_LAYOUT_DEPTH {
            let next = ui.create(WidgetKind::Container, None).unwrap();
            ui.attach(current, next).expect("depth <= 128 accepted");
            current = next;
        }

        // Current is at depth 127 (128 total nodes in path from root).
        // Adding one more node (child 128, level 129) must be refused!
        let extra = ui.create(WidgetKind::Container, None).unwrap();
        let err = ui.attach(current, extra);
        assert!(
            err.is_err(),
            "attaching beyond MAX_LAYOUT_DEPTH (128) must be refused"
        );
        match err {
            Err(GuiError::Backend(msg)) => {
                assert!(msg.contains("maximum layout recursion depth exceeded"));
            }
            other => panic!("expected GuiError::Backend, got {:?}", other),
        }

        // Also test create_with with configured_parent at depth 127
        let extra_create = ui.create_with(WidgetKind::Container, |spec| {
            spec.parent = Some(current);
        });
        assert!(
            extra_create.is_err(),
            "create_with beyond MAX_LAYOUT_DEPTH must be refused"
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn test_b1453_poll_and_wait_event_mirror_user_text_into_spec() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let input = ui
            .create(WidgetKind::TextInput, Some("initial"))
            .expect("create input");
        assert_eq!(ui.text(input).unwrap(), "initial");

        // Test poll_event bookkeeping
        ui.backend_mut().push_event(UiEvent::TextChanged {
            widget_id: input,
            text: "edited_via_poll".to_string(),
        });

        let event = ui.poll_event().expect("poll event").expect("event exists");
        assert!(matches!(event, UiEvent::TextChanged { .. }));
        assert_eq!(
            ui.text(input).unwrap(),
            "edited_via_poll",
            "poll_event must run pre_dispatch to mirror text"
        );
        assert_eq!(
            ui.widget(input).unwrap().text.as_deref(),
            Some("edited_via_poll")
        );

        // Test wait_event bookkeeping
        ui.backend_mut().push_event(UiEvent::TextChanged {
            widget_id: input,
            text: "edited_via_wait".to_string(),
        });

        let event = ui.wait_event().expect("wait event");
        assert!(matches!(event, UiEvent::TextChanged { .. }));
        assert_eq!(
            ui.text(input).unwrap(),
            "edited_via_wait",
            "wait_event must run pre_dispatch to mirror text"
        );
    }

    #[test]
    fn test_b1453_poll_event_recomputes_layout_on_window_resized() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Root"))
            .expect("create window");
        let btn = ui
            .create(WidgetKind::Button, Some("Action"))
            .expect("create btn");
        ui.attach(window, btn).expect("attach");

        if let Some(&node) = ui.layout_nodes.get(&btn) {
            let style = crate::layout::Style {
                size: crate::layout::Size {
                    width: crate::layout::Dimension::length(50.0),
                    height: crate::layout::Dimension::length(25.0),
                },
                ..Default::default()
            };
            let _ = ui.layout_tree.set_style(node, style);
        }

        ui.add_layout_root(window).expect("add layout root");
        assert_eq!(ui.widget(btn).and_then(|spec| spec.size), None);

        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 1024,
            height: 768,
        });

        let event = ui.poll_event().expect("poll event").expect("event exists");
        assert!(matches!(event, UiEvent::WindowResized { .. }));
        assert_eq!(
            ui.widget(btn).and_then(|spec| spec.size),
            Some((50, 25)),
            "poll_event must run pre_dispatch to recompute layout root"
        );
    }

    #[test]
    fn test_b1460_secondary_window_show_registers_layout_root_and_preserves_primary() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window1 = ui.create(WidgetKind::Window, Some("Primary")).unwrap();
        let btn1 = ui.create(WidgetKind::Button, Some("Btn1")).unwrap();
        ui.attach(window1, btn1).unwrap();
        ui.set_size(window1, 800, 600).unwrap();
        ui.show(window1).unwrap();

        assert!(ui.is_layout_root(window1));

        let window2 = ui.create(WidgetKind::Window, Some("Secondary")).unwrap();
        let btn2 = ui.create(WidgetKind::Button, Some("Btn2")).unwrap();
        ui.attach(window2, btn2).unwrap();
        ui.set_size(window2, 400, 300).unwrap();

        ui.show(window2).unwrap();
        assert!(ui.is_layout_root(window2));
        assert!(ui.is_layout_root(window1));

        assert!(ui.layout_root_sizes.contains_key(&window1));
        assert!(ui.layout_root_sizes.contains_key(&window2));
    }

    #[test]
    fn text_changed_updates_spec_text() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let input = ui
            .create(WidgetKind::TextInput, None)
            .expect("input should be created");

        ui.backend_mut().push_event(UiEvent::TextChanged {
            widget_id: input,
            text: "new text".to_string(),
        });

        ui.poll_event().expect("poll should succeed");

        assert_eq!(
            ui.widgets.get(&input).expect("input spec exists").text,
            Some("new text".to_string())
        );
    }

    #[test]
    fn window_resized_recomputes_layout_on_poll() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, None)
            .expect("window should be created");
        ui.add_layout_root(window).expect("add layout root");

        ui.backend_mut().push_event(UiEvent::WindowResized {
            widget_id: window,
            width: 800,
            height: 600,
        });

        ui.poll_event().expect("poll should succeed");

        // Assuming recompute_layout updates something we can check.
        // Looking at pre_dispatch: it calls compute_layout which updates layout_root_sizes.
        assert!(ui.layout_root_sizes.contains_key(&window));
    }

    #[test]
    #[cfg(all(feature = "widgets-text", feature = "widgets-choice"))]
    fn issue_94_set_text_invalidates_wrapping_toolbar_and_scroll_preserves_rows() {
        let mut ui = Ui::new(MockBackend::with_natural_sizes());
        let window = ui.create(WidgetKind::Window, Some("Repro")).unwrap();
        let root = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_padding(root, 12).unwrap();
        ui.set_container_gap(root, 2).unwrap();
        ui.attach(window, root).unwrap();

        let toolbar = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Horizontal);
            })
            .unwrap();
        ui.set_container_wrap(toolbar, ContainerWrap::Wrap).unwrap();
        ui.set_min_size(toolbar, 0, 40).unwrap();
        ui.set_container_padding(toolbar, 6).unwrap();
        ui.set_container_gap(toolbar, 8).unwrap();
        ui.attach(root, toolbar).unwrap();

        let search = ui.create(WidgetKind::TextInput, None).unwrap();
        ui.set_min_size(search, 280, 32).unwrap();
        ui.set_flex_grow(search, 1.0).unwrap();
        let btn = ui.create(WidgetKind::Button, Some("Action")).unwrap();
        ui.set_min_size(btn, 0, 32).unwrap();
        let status = ui.create(WidgetKind::Label, Some("OK")).unwrap();
        for w in [search, btn, status] {
            ui.attach(toolbar, w).unwrap();
        }

        let body = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_flex_grow(body, 1.0).unwrap();
        ui.attach(root, body).unwrap();

        let scroll = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_scroll(scroll, true, false).unwrap();
        ui.set_flex_grow(scroll, 1.0).unwrap();
        ui.attach(body, scroll).unwrap();

        let form = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_gap(form, 8).unwrap();
        ui.attach(scroll, form).unwrap();

        let mut rows = Vec::new();
        let mut fields = Vec::new();
        for i in 0..8 {
            let row = ui
                .create_with(WidgetKind::Container, |s| {
                    s.container_direction = Some(ContainerDirection::Vertical);
                })
                .unwrap();
            ui.set_container_gap(row, 2).unwrap();
            let cap = ui.create(WidgetKind::Label, Some(&format!("Field {i}"))).unwrap();
            let field = if i < 2 {
                ui.create_combo_box(&["Option A", "Option B"]).unwrap()
            } else {
                ui.create(WidgetKind::TextInput, None).unwrap()
            };
            ui.set_min_size(field, 320, 0).unwrap();
            ui.attach(row, cap).unwrap();
            ui.attach(row, field).unwrap();
            ui.attach(form, row).unwrap();
            rows.push(row);
            fields.push(field);
        }

        let footer = ui
            .create(
                WidgetKind::Label,
                Some("Line one of wrapped footer\nLine two of wrapped footer"),
            )
            .unwrap();
        ui.set_label_wrap(footer, LabelWrap::Word).unwrap();
        ui.attach(root, footer).unwrap();

        let actions = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Horizontal);
            })
            .unwrap();
        let ok = ui.create(WidgetKind::Button, Some("OK")).unwrap();
        ui.attach(actions, ok).unwrap();
        ui.attach(root, actions).unwrap();

        ui.set_size(window, 600, 420).unwrap();
        ui.set_layout_root(window).unwrap();
        ui.show(window).unwrap();

        let tb_rect_before = ui.layout_rect(toolbar).unwrap();
        let body_rect_before = ui.layout_rect(body).unwrap();
        assert!(
            body_rect_before.y >= tb_rect_before.y + tb_rect_before.height - 0.5,
            "body ({body_rect_before:?}) must start below toolbar ({tb_rect_before:?})"
        );

        // Updating status text after show must invalidate layout and wrap toolbar to row 2.
        ui.set_text(
            status,
            "Updated status label after show that is much wider than remaining space",
        )
        .unwrap();
        assert!(ui.has_dirty_layout(), "set_text on Label must mark layout dirty");
        ui.compute_layout_if_dirty();

        let tb_rect_after = ui.layout_rect(toolbar).unwrap();
        let body_rect_after = ui.layout_rect(body).unwrap();
        let footer_rect = ui.layout_rect(footer).unwrap();
        let actions_rect = ui.layout_rect(actions).unwrap();
        assert!(
            tb_rect_after.height > tb_rect_before.height + 10.0,
            "wrapping toolbar must grow taller after set_text: before={tb_rect_before:?}, after={tb_rect_after:?}"
        );
        assert!(
            body_rect_after.y >= tb_rect_after.y + tb_rect_after.height - 0.5,
            "body ({body_rect_after:?}) overlaps wrapped toolbar ({tb_rect_after:?})"
        );
        assert!(
            actions_rect.y >= footer_rect.y + footer_rect.height - 0.5,
            "actions ({actions_rect:?}) overlaps footer ({footer_rect:?})"
        );
        assert!(
            actions_rect.y + actions_rect.height <= 420.0 + 0.5,
            "actions pushed outside window: {actions_rect:?}"
        );

        // Scrollable form rows and ComboBox/TextInput fields must keep full natural height
        // and stretch horizontally.
        for (&row, &field) in rows.iter().zip(fields.iter()) {
            let nat_h = ui.backend().natural_size(field).unwrap().1 as f32;
            let row_rect = ui.layout_rect(row).unwrap();
            let field_rect = ui.layout_rect(field).unwrap();
            assert!(
                field_rect.height >= nat_h - 0.5,
                "field {field:?} crushed below natural height {nat_h}: {field_rect:?}"
            );
            assert!(
                field_rect.width >= 320.0 - 0.5,
                "field {field:?} width must not be pinned narrow: {field_rect:?}"
            );
            assert!(
                row_rect.height >= field_rect.height,
                "row {row:?} ({row_rect:?}) shorter than field ({field_rect:?})"
            );
        }
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn gpu_canvas_and_canvas_window_handle_bridge_portably() {
        use crate::window_handle::NativeWindowHandle;

        let mut backend = CustomMeasuringBackend {
            chrome_toolbar: true,
            split_divider_thickness: Some(9),
            gpu_canvas_window_handle: Some(NativeWindowHandle::Wayland {
                surface: 0x1111,
                display: 0x2222,
            }),
            ..CustomMeasuringBackend::default()
        };
        backend.inner.set_gpu_surface_capabilities(GpuSurfaceCapabilities {
            vulkan_surface: true,
            metal_surface: false,
            directx_surface: false,
            raw_window_handle: true,
            diagnostic_placeholder: false,
            headless_emulation: false,
        });
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("Studio")).unwrap();
        let label = ui.create(WidgetKind::Label, Some("Status")).unwrap();
        let gpu = ui.create(WidgetKind::GpuCanvas, None).unwrap();

        assert!(matches!(
            ui.native_canvas_window_handle(label),
            Err(GuiError::UnsupportedWidget("native_canvas_window_handle"))
        ));
        assert_eq!(
            ui.native_canvas_window_handle(gpu).unwrap(),
            NativeWindowHandle::Wayland {
                surface: 0x1111,
                display: 0x2222,
            }
        );
        #[cfg(feature = "raw-window-handle")]
        {
            use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
            let rwh = ui.canvas_window_handle(gpu).unwrap();
            assert!(rwh.window_handle().is_ok());
            assert!(rwh.display_handle().is_ok());
        }

        #[cfg(feature = "widgets-containers")]
        {
            let toolbar_row = ui.create(WidgetKind::Container, None).unwrap();
            let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
            let split = ui
                .create_with(WidgetKind::SplitPane, |s| s.split_ratio = Some(70))
                .unwrap();
            let right = ui.create(WidgetKind::Container, None).unwrap();
            let root = ui.create(WidgetKind::Container, None).unwrap();
            ui.set_container_gap(root, 4).unwrap();
            ui.attach(window, root).unwrap();
            ui.attach(toolbar_row, toolbar).unwrap();
            ui.attach(root, toolbar_row).unwrap();
            ui.attach(root, split).unwrap();
            ui.set_flex_grow(split, 1.0).unwrap();
            ui.attach(split, gpu).unwrap();
            ui.attach(split, right).unwrap();
            ui.set_layout_root(window).unwrap();
            ui.compute_layout(window, 1009.0, 600.0).unwrap();

            let (lw, lh, pw, ph) = ui.widget_client_extent(gpu).unwrap();
            assert!((lw - 700.0).abs() < 1.0, "expected ~700 logical width, got {lw}");
            assert!((lh - 600.0).abs() < 1.0, "chrome toolbar host must collapse to 0; got lh={lh}");
            assert_eq!((pw, ph), (700, 600));

            assert!(!ui.sync_split_pane_moved(split, 500, 300).unwrap());
            assert!(ui.sync_split_pane_moved(split, 500, 1009).unwrap());
            ui.compute_layout(window, 1009.0, 600.0).unwrap();
            let (lw2, _, _, _) = ui.widget_client_extent(gpu).unwrap();
            assert!((lw2 - 500.0).abs() < 1.0, "expected ~500 after drag, got {lw2}");

            ui.set_split_ratio(split, 60).unwrap();
            ui.compute_layout(window, 1009.0, 600.0).unwrap();
            let (lw3, _, _, _) = ui.widget_client_extent(gpu).unwrap();
            assert!((lw3 - 600.0).abs() < 1.0, "expected ~600 after set_split_ratio(60), got {lw3}");
        }
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn issue_117_password_mode_toggles_and_rejects_wrong_kind() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Secret")).unwrap();
        let input = ui.create(WidgetKind::TextInput, None).unwrap();
        let label = ui.create(WidgetKind::Label, Some("Nope")).unwrap();
        ui.attach(window, input).unwrap();
        ui.attach(window, label).unwrap();

        assert!(!ui.is_password_mode(input));
        ui.set_password_mode(input, true).unwrap();
        assert!(ui.is_password_mode(input));
        assert!(ui.widget(input).unwrap().password_mode);
        ui.set_text(input, "super-secret-token").unwrap();
        assert_eq!(
            ui.widget(input).unwrap().text.as_deref(),
            Some("super-secret-token")
        );
        ui.set_password_mode(input, false).unwrap();
        assert!(!ui.is_password_mode(input));

        assert!(matches!(
            ui.set_password_mode(label, true),
            Err(GuiError::UnsupportedWidget("set_password_mode"))
        ));
    }

    #[test]
    fn issue_118_create_scroll_container_applies_form_defaults() {
        let mut ui = Ui::new(MockBackend::with_natural_sizes());
        let window = ui.create(WidgetKind::Window, Some("Scroll Form")).unwrap();
        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        let scroll = ui
            .create_scroll_container(ContainerDirection::Vertical, ScrollPolicy::VerticalOnly)
            .unwrap();
        ui.set_flex_grow(scroll, 1.0).unwrap();
        ui.set_container_scroll(scroll, true, false).unwrap();
        let style = ui.layout_style(scroll).unwrap();
        assert_eq!(style.flex_basis, crate::layout::Dimension::length(0.0));

        for i in 0..20 {
            let row = ui
                .create(WidgetKind::Label, Some(&format!("Row {i}")))
                .unwrap();
            ui.attach(scroll, row).unwrap();
            assert_eq!(ui.layout_style(row).unwrap().flex_shrink, 0.0);
        }
        let footer = ui.create(WidgetKind::Button, Some("Done")).unwrap();
        ui.attach(root, scroll).unwrap();
        ui.attach(root, footer).unwrap();
        ui.attach(window, root).unwrap();
        ui.set_layout_root(window).unwrap();
        ui.compute_layout(window, 300.0, 240.0).unwrap();

        let footer_rect = ui.layout_rect(footer).unwrap();
        let scroll_rect = ui.layout_rect(scroll).unwrap();
        assert!(
            footer_rect.y + footer_rect.height <= 240.5,
            "footer must remain visible inside window: {footer_rect:?}"
        );
        assert!(
            scroll_rect.height < 240.0,
            "scroll container must be bounded inside parent: {scroll_rect:?}"
        );
    }

    #[test]
    fn issue_119_dialog_helpers_configure_and_present() {
        let mut backend = MockBackend::default();
        let mut caps = WindowCapabilities::none();
        caps.transient_ownership = true;
        backend.set_window_capabilities(caps);
        let mut ui = Ui::new(backend);
        let owner = ui.create(WidgetKind::Window, Some("Main")).unwrap();
        let dialog = ui
            .create_dialog(
                owner,
                DialogOptions {
                    title: "Confirm".to_owned(),
                    size: (400, 260),
                    min_size: Some((320, 200)),
                    modal: true,
                    center_on_owner: true,
                    close_guard: true,
                    resizable: true,
                },
            )
            .unwrap();
        assert!(!ui.is_visible(dialog));
        assert_eq!(ui.widget(dialog).unwrap().size, Some((400, 260)));
        assert_eq!(ui.widget(dialog).unwrap().text.as_deref(), Some("Confirm"));
        assert!(ui.layout_roots.contains(&dialog));
        ui.present_dialog(dialog).unwrap();
        assert!(ui.is_visible(dialog));
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn issue_135_auto_size_uses_style_metrics_and_virtual_model_snapshot() {
        use crate::widgets::{DataGridModel, GridCellAttr};

        struct StyledModel;
        impl DataGridModel for StyledModel {
            fn row_count(&self) -> usize {
                4
            }
            fn col_count(&self) -> usize {
                2
            }
            fn value_at(&self, row: usize, col: usize) -> String {
                if row == 0 {
                    return ["Name", "LongHeader"][col].to_owned();
                }
                if col == 1 {
                    "WIDE_MONOSPACE_CELL".to_owned()
                } else {
                    "x".to_owned()
                }
            }
            fn get_attr(&self, row: usize, col: usize) -> Option<GridCellAttr> {
                if row == 1 && col == 1 {
                    Some(GridCellAttr {
                        font_bold: true,
                        font_italic: true,
                        font_size: Some(18),
                        ..Default::default()
                    })
                } else if row == 0 && col == 1 {
                    Some(GridCellAttr {
                        font_italic: true,
                        ..Default::default()
                    })
                } else {
                    None
                }
            }
        }

        let backend = CustomMeasuringBackend {
            text_style_width_scale: Some(10.0),
            ..CustomMeasuringBackend::default()
        };
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("Grid #135")).unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_size(grid, 900, 300).unwrap();
        ui.attach(window, grid).unwrap();
        ui.set_data_grid_columns(
            grid,
            &[ColumnSpec::new("Name"), ColumnSpec::new("Fallback")],
        )
        .unwrap();
        ui.set_theme(Theme::light()).unwrap();
        ui.set_data_grid_model(grid, Box::new(StyledModel)).unwrap();
        ui.auto_size_data_grid_columns(grid, ColumnSizingMode::HeaderAndSample { max_sample: 2 })
            .unwrap();
        let w0 = *ui.backend().data_grid_col_widths.get(&(grid, 0)).expect("col 0");
        let w1 = *ui.backend().data_grid_col_widths.get(&(grid, 1)).expect("col 1");
        assert!(
            w1 > w0 + 40,
            "bold/italic 18pt virtual cell must dominate col 1: w0={w0}, w1={w1}"
        );
        let zoom = w1;
        let huge = Theme {
            mode: ThemeMode::Light,
            typography: crate::theme::ThemeTypography {
                body_size: 24.0,
                ..Theme::light().typography
            },
            ..Theme::light()
        };
        ui.set_theme(huge).unwrap();
        ui.set_data_grid_model(grid, Box::new(StyledModel)).unwrap();
        ui.auto_size_data_grid_columns(grid, ColumnSizingMode::Header).unwrap();
        let header_large = *ui.backend().data_grid_col_widths.get(&(grid, 1)).expect("col 1");
        let small = Theme::light();
        ui.set_theme(small).unwrap();
        ui.set_data_grid_model(grid, Box::new(StyledModel)).unwrap();
        ui.auto_size_data_grid_columns(grid, ColumnSizingMode::Header).unwrap();
        let header_small = *ui.backend().data_grid_col_widths.get(&(grid, 1)).expect("col 1");
        assert!(
            header_large > header_small + 30,
            "theme typography change must scale measured headers: large={header_large}, small={header_small}"
        );
        assert!(zoom >= header_small);
        ui.set_theme_override(grid, ThemeOverride::FontSize(20.0)).unwrap();
        ui.auto_size_data_grid_columns(grid, ColumnSizingMode::Header).unwrap();
        let override_w = *ui.backend().data_grid_col_widths.get(&(grid, 1)).expect("col 1");
        assert!(override_w > header_small, "font override must scale: {override_w} vs {header_small}");

        // A lazy model must not be snapshotted or fetched during installation.
        struct LazySpy {
            reads: std::rc::Rc<std::cell::Cell<usize>>,
        }
        impl DataGridModel for LazySpy {
            fn row_count(&self) -> usize {
                100
            }
            fn col_count(&self) -> usize {
                2
            }
            fn value_at(&self, _row: usize, _col: usize) -> String {
                self.reads.set(self.reads.get() + 1);
                "placeholder".to_owned()
            }
            fn is_row_resident(&self, _row: usize) -> bool {
                false
            }
        }
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        ui.set_data_grid_model(grid, Box::new(LazySpy { reads: reads.clone() })).unwrap();
        assert_eq!(reads.get(), 0, "installing a lazy model must not trigger row fetches");
    }

    #[test]
    #[cfg(feature = "widgets-data")]
    fn issue_120_column_spec_and_auto_size_data_grid_columns() {
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Grid")).unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.set_size(grid, 700, 300).unwrap();
        ui.attach(window, grid).unwrap();
        ui.set_data_grid_columns(
            grid,
            &[
                ColumnSpec::new("Name").with_min_width(80),
                ColumnSpec::new("Users / Accounts"),
                ColumnSpec::new("Notes").with_flex_grow(1.0),
            ],
        )
        .unwrap();
        ui.set_data_grid_data_rows(
            grid,
            &[vec![
                "alpha".to_owned(),
                "ops, data-eng".to_owned(),
                "Primary".to_owned(),
            ]],
        )
        .unwrap();
        ui.auto_size_data_grid_columns(grid, ColumnSizingMode::HeaderAndSample { max_sample: 50 })
            .unwrap();
        let w0 = *ui
            .backend()
            .data_grid_col_widths
            .get(&(grid, 0))
            .expect("col 0");
        let w1 = *ui
            .backend()
            .data_grid_col_widths
            .get(&(grid, 1))
            .expect("col 1");
        let w2 = *ui
            .backend()
            .data_grid_col_widths
            .get(&(grid, 2))
            .expect("col 2");
        assert!(w0 >= 80, "min_width floor must hold: {w0}");
        let estimated_long_header =
            (16.0_f32 * 13.0 * 96.0 / 72.0 * 0.60 * 1.06 * 1.03).ceil() as i32;
        assert!(
            w1 >= estimated_long_header,
            "long header must not clip: {w1} vs {estimated_long_header}"
        );
        assert!(
            w0 + w1 + w2 >= 700,
            "flex_grow column must fill viewport: {w0}+{w1}+{w2}"
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn issue_121_validate_external_url_and_link_auto_open() {
        assert!(validate_external_url("https://example.com/guide").is_ok());
        assert!(validate_external_url("http://localhost:8080/ok").is_ok());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("-flag").is_err());
        assert!(validate_external_url("https://example.com/bad\nline").is_err());
        assert!(validate_external_url("").is_err());

        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Link")).unwrap();
        let link = ui.create(WidgetKind::LinkLabel, Some("Docs")).unwrap();
        let label = ui.create(WidgetKind::Label, Some("Plain")).unwrap();
        ui.attach(window, link).unwrap();
        ui.attach(window, label).unwrap();
        ui.set_link_url(link, "https://example.com/docs").unwrap();
        assert!(!ui.widget(link).unwrap().link_auto_open);
        ui.set_link_auto_open(link, true).unwrap();
        assert!(ui.widget(link).unwrap().link_auto_open);
        assert!(matches!(
            ui.set_link_auto_open(label, true),
            Err(GuiError::UnsupportedWidget("set_link_auto_open"))
        ));
    }
}
