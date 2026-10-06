use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

#[cfg(feature = "e2e")]
pub mod e2e;

use nrg_core::widgets::{DataGridModel, RichTextImage};
use nrg_core::artprov::IconRole;
use nrg_core::error::{GuiError, GuiResult};
use nrg_core::events::AccessibleNotification;
use nrg_core::pickers::{ColorDialogData, FontDescriptor, FontDialogData, FontEffects};
use nrg_core::toolbar::{self, ToolId, ToolInteraction, ToolbarItem, ToolbarOrientation};
use nrg_core::{
    AlertLevel, Backend, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, Color,
    ColumnSpec, ContainerDirection, FileChooserMode, GpuDegradationPolicy, GpuSurfaceCapabilities,
    ImageFit, LabelAlignment, LabelWrap, LoopFlow, MenuId, MenuItemId, TextRun, TrayIconId,
    TrayIconSpec, Ui, UiEvent, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};

/// One frame of the scripted modal-loop stack (TEST-006, B-520).
///
/// A frame is the Mock analogue of a nested OS message pump (`MessageBoxW`,
/// drag-and-drop, `gtk_dialog_run`): while it is open, its script is what the
/// nested loop delivers, and the outer event queue stays parked until the
/// loop closes.
#[derive(Debug, Default, Clone)]
pub struct MockModalFrame {
    /// Events the nested pump delivers, FIFO.
    pub script: VecDeque<UiEvent>,
    /// How many scripted events the nested pump has delivered so far.
    pub delivered: usize,
}

/// A virtual data-grid model retained by the Mock backend (B-871).
///
/// `WidgetSpec` has no slot for the boxed model: `Ui::set_data_grid_model`
/// hands it straight to the lane, so the backend owns it. The shared
/// [`DataGridModel`] trait is object-safe without a `Debug` bound, so this
/// newtype supplies the `Debug` impl `MockBackend`'s derive needs while the
/// model stays reachable through [`MockBackend::data_grid_model`].
pub struct RetainedDataGridModel(Box<dyn DataGridModel>);

impl std::fmt::Debug for RetainedDataGridModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RetainedDataGridModel")
            .field("row_count", &self.0.row_count())
            .field("col_count", &self.0.col_count())
            .finish()
    }
}

/// Mock-side harness for [`nrg_core::widgets::WindowedDataGridModel`]
/// (B-891).
///
/// A windowed model never fetches synchronously: `value_at` records a
/// request and signals a repaint, and the UI thread applies results later
/// through a [`nrg_core::widgets::WindowedDataGridHandle`]. These fixtures
/// provide the producer half of that protocol in tests - no UI event loop,
/// no threads unless the test wants one:
///
/// * [`windowed_fixture::MockRowProducer`] receives the queued row requests
///   and applies scripted rows to a handle exactly when the test serves
///   them;
/// * [`windowed_fixture::RepaintCounter`] counts the model's repaint
///   signals.
///
/// The retained-model accessors on [`MockBackend`] remain the read path
/// (`data_grid_model`, `data_grid_model_is_row_resident`, ...).
#[doc(hidden)]
pub mod windowed_fixture {
    use nrg_core::widgets::{WindowedDataGridHandle, WindowedDelivery};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Receiver, TryRecvError};
    use std::sync::Arc;

    /// Counts a windowed model's repaint signals from any thread (B-891).
    ///
    /// Hand [`RepaintCounter::hook`] to `WindowedDataGridModel::new` and
    /// assert on [`RepaintCounter::count`]; every hook the instance hands
    /// out shares the counter.
    #[derive(Debug, Default, Clone)]
    pub struct RepaintCounter {
        count: Arc<AtomicUsize>,
    }

    impl RepaintCounter {
        /// Creates a zeroed counter.
        pub fn new() -> Self {
            Self::default()
        }

        /// The hook to hand to the model constructor.
        pub fn hook(&self) -> impl Fn() + 'static {
            let count = Arc::clone(&self.count);
            move || {
                count.fetch_add(1, Ordering::SeqCst);
            }
        }

        /// Repaint signals observed so far.
        pub fn count(&self) -> usize {
            self.count.load(Ordering::SeqCst)
        }
    }

    /// Test-controlled producer for the windowed model's load protocol
    /// (B-891).
    ///
    /// [`Self::new`] returns the producer plus the request hook to hand to
    /// `WindowedDataGridModel::new`; the producer owns the receiver, so
    /// dropping or replacing the model surfaces here as a closed channel
    /// (see [`Self::sender_dropped`]), mirroring the fail-closed production
    /// contract.
    ///
    /// Rows are answered only when the test asks: script them with
    /// [`Self::script_row`] or install a [`Self::set_default_cells`]
    /// generator, then call [`Self::serve_next`]/[`Self::serve_pending`].
    pub struct MockRowProducer {
        requests: Receiver<usize>,
        observed: Vec<usize>,
        scripted: HashMap<usize, Vec<String>>,
        default_cells: Option<Box<dyn Fn(usize) -> Vec<String>>>,
    }

    impl MockRowProducer {
        /// Creates the producer and the request hook for the model
        /// constructor.
        pub fn new() -> (Self, impl Fn(usize) + 'static) {
            let (sender, requests) = mpsc::channel();
            let producer = Self {
                requests,
                observed: Vec::new(),
                scripted: HashMap::new(),
                default_cells: None,
            };
            let hook = move |row: usize| {
                // A send failure means the model was dropped with the
                // producer still queued; the producer side observes the
                // close through `sender_dropped`.
                let _ = sender.send(row);
            };
            (producer, hook)
        }

        /// Scripts the cells served for `row`.
        pub fn script_row(&mut self, row: usize, cells: Vec<String>) {
            self.scripted.insert(row, cells);
        }

        /// Installs the fallback generator used for rows without a scripted
        /// answer (default: `["row {row}"]`).
        pub fn set_default_cells(&mut self, generator: impl Fn(usize) -> Vec<String> + 'static) {
            self.default_cells = Some(Box::new(generator));
        }

        /// Every request observed so far, in request order (served, next,
        /// or drained by [`Self::sender_dropped`]).
        pub fn observed_requests(&self) -> &[usize] {
            &self.observed
        }

        /// Pops the next queued request, FIFO, recording it. `None` when no
        /// request is queued (or the model is gone with the queue drained).
        pub fn next_request(&mut self) -> Option<usize> {
            match self.requests.try_recv() {
                Ok(row) => {
                    self.observed.push(row);
                    Some(row)
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => None,
            }
        }

        /// Serves one queued request to `handle`: applies the scripted row
        /// (or the default generator's cells). Returns the row and the
        /// delivery outcome, or `None` when no request is queued.
        pub fn serve_next(
            &mut self,
            handle: &WindowedDataGridHandle,
        ) -> Option<(usize, WindowedDelivery)> {
            let row = self.next_request()?;
            let cells = self.cells_for(row);
            let delivery = handle.deliver_row(row, cells);
            Some((row, delivery))
        }

        /// Serves every queued request, FIFO.
        pub fn serve_pending(
            &mut self,
            handle: &WindowedDataGridHandle,
        ) -> Vec<(usize, WindowedDelivery)> {
            let mut served = Vec::new();
            while let Some(outcome) = self.serve_next(handle) {
                served.push(outcome);
            }
            served
        }

        /// Drains and records every queued request, then reports whether the
        /// model's hook was dropped (the model was dropped or replaced). A
        /// real worker loop reacts to the same disconnect by stopping.
        pub fn sender_dropped(&mut self) -> bool {
            loop {
                match self.requests.try_recv() {
                    Ok(row) => self.observed.push(row),
                    Err(TryRecvError::Empty) => return false,
                    Err(TryRecvError::Disconnected) => return true,
                }
            }
        }

        fn cells_for(&self, row: usize) -> Vec<String> {
            if let Some(cells) = self.scripted.get(&row) {
                return cells.clone();
            }
            if let Some(generator) = &self.default_cells {
                return generator(row);
            }
            vec![format!("row {row}")]
        }
    }
}

/// Mock state representation of an active system tray icon (B-957).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockTrayIconState {
    pub id: TrayIconId,
    pub tooltip: String,
    pub menu: Option<MenuId>,
    pub visible: bool,
    pub icon_bytes: Option<Vec<u8>>,
}

impl From<&TrayIconSpec> for MockTrayIconState {
    fn from(spec: &TrayIconSpec) -> Self {
        Self {
            id: spec.id,
            tooltip: spec.tooltip.clone(),
            menu: spec.menu,
            visible: spec.visible,
            icon_bytes: spec.icon_bytes.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub struct MockBackend {
    pub created: HashMap<WidgetId, WidgetSpec>,
    /// Per-widget count of `set_size` geometry applications (PERF-006
    /// layout-bound assertions); the values themselves still land on
    /// `created` exactly as before.
    pub size_writes: HashMap<WidgetId, usize>,
    /// Per-widget count of `set_position` geometry applications (PERF-006).
    pub position_writes: HashMap<WidgetId, usize>,
    /// Layout size floors recorded by `set_min_size` (B-883), so a portable
    /// test can assert the shared API forwards the floor to the backend that
    /// owns its automatic layout. An absent entry means "no minimum".
    pub min_sizes: HashMap<WidgetId, (i32, i32)>,
    /// `natural_size` probe count (PERF-006). Mock never measures, so the
    /// return value stays `None` - this counter is pure instrumentation for
    /// the layout invalidation-bound tests.
    pub natural_size_probes: AtomicUsize,
    /// Fixture anchor index per keyed row widget (`visible_anchor_index`,
    /// DX-009); an absent entry means "no observable scroll position".
    pub scroll_anchors: HashMap<WidgetId, usize>,
    /// Number of rows visible from the fixture anchor, for follow-tail tests.
    pub visible_row_counts: HashMap<WidgetId, usize>,
    /// Injected failures for keyed-row scroll restoration.
    pub scroll_failures: HashMap<WidgetId, GuiError>,
    /// `scroll_to_row` calls recorded in order (DX-009).
    pub scroll_requests: Vec<(WidgetId, usize)>,
    /// Widget ids passed to `clear_selection`, in call order (DX-009).
    pub selection_clears: Vec<WidgetId>,
    /// Per-widget count of `set_data_list_items`/`set_data_grid_rows`
    /// applications (DX-009 keyed no-op assertions).
    pub row_writes: HashMap<WidgetId, usize>,
    pub shown: Vec<WidgetId>,
    /// Widget that currently holds keyboard focus (CAP-002).
    pub focused: Option<WidgetId>,
    /// Active theme recorded by `set_theme` (CAP-004).
    pub theme: Option<nrg_core::Theme>,
    /// Per-widget theme overrides recorded by `set_theme_override`.
    pub theme_overrides: HashMap<WidgetId, Vec<nrg_core::ThemeOverride>>,
    /// Colour-dialog outcomes injected by `inject_color_dialog_result`
    /// (NPC-003); an absent entry means "cancelled" so activation stays
    /// deterministic without a fixture.
    pub color_dialog_results: HashMap<WidgetId, Option<nrg_core::Rgba>>,
    /// Font-dialog outcomes injected by `inject_font_dialog_result`
    /// (NPC-005); an absent entry means "cancelled".
    pub font_dialog_results: HashMap<WidgetId, Option<(FontDescriptor, FontEffects)>>,
    /// System light/dark preference injected by `inject_system_theme_mode`
    /// (CAP-004c); `None` models "unknown / no detection".
    pub system_theme: Option<nrg_core::ThemeMode>,
    /// Detection capability flags reported by `theme_capabilities`.
    pub theme_capabilities: nrg_core::ThemeCapabilities,
    /// Display fixture reported by `displays` (CAP-005); empty until a
    /// fixture calls `set_displays`.
    pub displays: Vec<nrg_core::DisplayInfo>,
    /// Display capability flags reported by `display_capabilities`.
    pub display_capabilities: nrg_core::DisplayCapabilities,
    /// Optional GPU capability profile; the default is the fully enabled
    /// deterministic Mock profile.
    pub gpu_surface_capabilities_override: Option<GpuSurfaceCapabilities>,
    /// Degraded Vulkan canvas policies recorded by `create_gpu_fallback`.
    pub gpu_fallbacks: HashMap<WidgetId, GpuDegradationPolicy>,
    pub events: VecDeque<UiEvent>,
    /// Accessibility notification requests made by `Ui`, in call order.
    pub posted_accessible_notifications: Vec<(WidgetId, AccessibleNotification)>,
    /// Stack of open scripted modal loops (TEST-006, B-520); empty outside a
    /// modal operation, where delivery is the plain FIFO `events` queue.
    /// While a frame is open its script takes over delivery and `events`
    /// stays parked, modelling a nested OS message pump.
    pub modal_loops: Vec<MockModalFrame>,
    pub menus: HashMap<MenuId, Vec<MenuItemId>>,
    pub menu_shortcuts: HashMap<MenuItemId, String>,
    pub clipboard: Option<String>,
    pub context_menus: HashMap<WidgetId, MenuId>,
    /// Active system tray icons registered with this backend (B-957).
    pub tray_icons: HashMap<TrayIconId, MockTrayIconState>,
    /// Requests recorded by `show_confirm_dialog`: `(token, title, message)`.
    pub confirm_requests: Vec<(u64, String, String)>,
    /// Per-window close-request interception flags (PA-101f); a guarded
    /// window reports `CloseRequested` instead of `WindowClosed`.
    pub close_guards: HashMap<WidgetId, bool>,
    /// Menu-item enable state recorded by `set_menu_item_enabled` (B-306).
    pub menu_item_enabled: HashMap<MenuItemId, bool>,
    /// Live menu-item labels (MENU-002, B-395): set at creation, replaced by
    /// `set_menu_item_text`, dropped with the item.
    pub menu_item_text: HashMap<MenuItemId, String>,
    /// Row slot minted for each submenu by the shared model, so submenu rows
    /// live in the same ordered list as items without sharing their id space.
    pub menu_submenu_slots: HashMap<MenuId, MenuItemId>,
    /// Inline images recorded by .
    pub rich_text_images: HashMap<WidgetId, Vec<RichTextImage>>,
    pub last_canvas_scene: Option<nrg_core::CanvasScene>,
    /// Last surface recorded by `set_canvas_surface` (PA-101a).
    pub last_canvas_surface: Option<nrg_core::CanvasSurface>,
    /// Per-row height overrides recorded by `set_data_grid_row_height`
    /// (GALLERY-012, B-362); absent rows keep the backend default.
    pub data_grid_row_heights: HashMap<(WidgetId, usize), i32>,
    /// Per-column width overrides recorded by `set_data_grid_col_width`.
    pub data_grid_col_widths: HashMap<(WidgetId, usize), i32>,
    /// Virtual data-grid models retained per widget by `set_data_grid_model`
    /// (B-871). The Mock keeps the boxed model itself and never expands it
    /// into `WidgetSpec::data_grid_rows`, so a fixture can prove a virtual
    /// grid stayed virtual.
    pub data_grid_models: HashMap<WidgetId, RetainedDataGridModel>,
    /// Advanced family hosts recorded by `host_advanced_control` (ADV-002b).
    #[cfg(feature = "property-grid")]
    pub advanced_hosts: std::collections::HashSet<WidgetId>,
    /// Diagnostic engine record injected by tests (`None` = engine-free Mock).
    #[cfg(feature = "property-grid")]
    pub advanced_engine: Option<nrg_core::advanced::EngineInfo>,
    /// Bound PropertyGrid models per host.
    #[cfg(feature = "property-grid")]
    pub property_grid_models: HashMap<WidgetId, nrg_core::PropertyModel>,
    /// Node ids applied through `set_property_value`, in call order.
    #[cfg(feature = "property-grid")]
    pub property_grid_applied: Vec<(WidgetId, nrg_core::PropertyId)>,
    /// Coalesced refresh counts per host.
    #[cfg(feature = "property-grid")]
    pub property_grid_refreshes: HashMap<WidgetId, usize>,
    /// Set by `UiProxy` posts; `wait_event`/`poll_event` report the internal
    /// `UiEvent::TasksPending` once per set so `Ui` can drain the queue.
    wake_flag: Arc<AtomicBool>,
    /// Parking signal: `UiProxy` posts and `push_event` notify it so a
    /// blocked `wait_event` returns promptly instead of waiting for the
    /// 5 ms poll timeout.
    wake_signal: Arc<(Mutex<()>, Condvar)>,
}

impl MockBackend {
    /// Replaces the default GPU capability profile for a deterministic test.
    pub fn set_gpu_surface_capabilities(&mut self, capabilities: GpuSurfaceCapabilities) {
        self.gpu_surface_capabilities_override = Some(capabilities);
    }

    /// Queues an event for the outer (flat) pump.
    ///
    /// While a scripted modal loop is open the queue is parked: the nested
    /// pump serves only its script, and pushed events are delivered once the
    /// loop closes (TEST-006, B-520). Outside a modal loop delivery is the
    /// usual FIFO order.
    pub fn push_event(&mut self, event: UiEvent) {
        self.events.push_back(event);
        // Wake a parked `wait_event` so fake events do not wait a full poll
        // interval.
        let (_, cvar) = &*self.wake_signal;
        cvar.notify_all();
    }

    /// Opens a scripted modal loop (TEST-006, B-520): a nested pump frame
    /// whose script takes over event delivery until [`Self::end_modal_loop`].
    ///
    /// Frames nest, so a loop opened from inside another loop's handler
    /// models a dialog raised by a modal operation; the innermost frame owns
    /// delivery until it closes. Prefer driving loops through
    /// [`Ui::run_modal_loop`], which pairs the frame with re-entrant
    /// dispatch of its script.
    pub fn begin_modal_loop(&mut self) {
        self.modal_loops.push(MockModalFrame::default());
    }

    /// Scripts one event for the innermost open modal loop, in delivery
    /// order. Returns `false` when no loop is open: injection reaches only a
    /// running pump, so a fixture must call [`Self::begin_modal_loop`] first.
    pub fn script_modal_event(&mut self, event: UiEvent) -> bool {
        match self.modal_loops.last_mut() {
            Some(frame) => {
                frame.script.push_back(event);
                // Wake a parked `wait_event` so a scripted delivery does not
                // wait a full poll interval.
                let (_, cvar) = &*self.wake_signal;
                cvar.notify_all();
                true
            }
            None => false,
        }
    }

    /// Closes the innermost modal loop and returns the scripted events its
    /// pump never delivered. Closing with no loop open is a no-op that
    /// returns nothing.
    pub fn end_modal_loop(&mut self) -> Vec<UiEvent> {
        match self.modal_loops.pop() {
            Some(frame) => frame.script.into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// Depth of the open modal-loop stack (0 = no modal operation running).
    pub fn modal_loop_depth(&self) -> usize {
        self.modal_loops.len()
    }

    /// Whether a modal loop is currently running.
    pub fn modal_loop_open(&self) -> bool {
        !self.modal_loops.is_empty()
    }

    pub fn last_canvas_scene(&self) -> Option<&nrg_core::CanvasScene> {
        self.last_canvas_scene.as_ref()
    }

    /// Surface most recently recorded by `set_canvas_surface`.
    pub fn last_canvas_surface(&self) -> Option<&nrg_core::CanvasSurface> {
        self.last_canvas_surface.as_ref()
    }

    /// Virtual data-grid model retained for `widget_id` (B-871), or `None`
    /// when the widget was never given one. The Mock retains the model the
    /// manager handed to `set_data_grid_model` verbatim - it is never
    /// materialised into rows - so fixtures can read its shape back.
    pub fn data_grid_model(&self, widget_id: WidgetId) -> Option<&dyn DataGridModel> {
        self.data_grid_models
            .get(&widget_id)
            .map(|model| model.0.as_ref())
    }

    /// Row count of the retained virtual model, or `None` when the widget has
    /// no model (B-871).
    pub fn data_grid_model_row_count(&self, widget_id: WidgetId) -> Option<usize> {
        self.data_grid_model(widget_id)
            .map(DataGridModel::row_count)
    }

    /// Column count of the retained virtual model, or `None` when the widget
    /// has no model (B-871).
    pub fn data_grid_model_col_count(&self, widget_id: WidgetId) -> Option<usize> {
        self.data_grid_model(widget_id)
            .map(DataGridModel::col_count)
    }

    /// Residency of one row of the retained virtual model, or `None` when
    /// the widget has no model (B-891). Uses the defaulted
    /// [`DataGridModel::is_row_resident`] hook, so an eager model reports
    /// `true` for every row while a windowed model reports whether the
    /// row's payload has been delivered.
    pub fn data_grid_model_is_row_resident(
        &self,
        widget_id: WidgetId,
        row: usize,
    ) -> Option<bool> {
        self.data_grid_model(widget_id)
            .map(|model| model.is_row_resident(row))
    }

    /// Injects the reported OS light/dark preference (CAP-004c).
    ///
    /// The Mock never reads the operating system. Fixtures call this to model
    /// a system transition: the mode becomes readable through
    /// `system_theme_mode`, the detection capability flags switch to
    /// [`nrg_core::ThemeCapabilities::all`], and the matching
    /// [`UiEvent::ThemeChanged`] is queued for the event loop.
    pub fn inject_system_theme_mode(&mut self, mode: nrg_core::ThemeMode) {
        self.system_theme = Some(mode);
        self.theme_capabilities = nrg_core::ThemeCapabilities::all();
        self.push_event(UiEvent::ThemeChanged {
            mode,
            high_contrast: self.system_high_contrast(),
        });
    }

    /// Installs the display fixture reported by `displays` (CAP-005).
    ///
    /// The Mock never reads the operating system. Fixtures call this with a
    /// deterministic multi-display set; the enumeration capability flag
    /// switches on so `display_capabilities` stays consistent with the data.
    pub fn set_displays(&mut self, displays: Vec<nrg_core::DisplayInfo>) {
        self.displays = displays;
        self.display_capabilities.enumeration = true;
    }

    /// Sets the display capability flags directly (CAP-005).
    ///
    /// Lets fixtures model hostile lanes (data present but enumeration
    /// advertised as unsupported, or the reverse).
    pub fn set_display_capabilities(&mut self, capabilities: nrg_core::DisplayCapabilities) {
        self.display_capabilities = capabilities;
    }

    /// Injects a DPI/monitor transition (CAP-005).
    ///
    /// Models the platform event behind a display change: the event support
    /// flag switches on and the matching [`UiEvent::DisplayChanged`] is
    /// queued for the event loop with `display` as the fresh payload.
    pub fn inject_display_change(&mut self, display: nrg_core::DisplayInfo) {
        self.display_capabilities.dpi_change_events = true;
        self.push_event(UiEvent::DisplayChanged { display });
    }

    /// Injects an OS close request for a window (PA-101f).
    ///
    /// Models the platform message behind the X button/Alt+F4; guarded
    /// windows answer with `UiEvent::CloseRequested` through the event loop.
    pub fn inject_close_request(&mut self, widget_id: WidgetId) {
        self.push_event(UiEvent::CloseRequested { widget_id });
    }

    /// Injects the outcome of an activated colour dialog (NPC-003).
    ///
    /// The Mock never opens a native chooser. Fixtures call this to script
    /// exactly what the user did: `Some(color)` accepts that colour (the
    /// activation emits a `ColorChanged` preview first, then
    /// `ColorSelected { color: Some(..) }`), and `None` models cancel (one
    /// `ColorSelected { color: None }`, with the stored initial colour
    /// untouched). An activation with no injected result is a cancel.
    pub fn inject_color_dialog_result(&mut self, widget_id: WidgetId, result: Option<nrg_core::Rgba>) {
        self.color_dialog_results.insert(widget_id, result);
    }

    /// Injects the outcome of an activated font dialog (NPC-005).
    ///
    /// Same scripted contract as [`Self::inject_color_dialog_result`]: with
    /// `Some((descriptor, effects))` the activation emits a `FontChanged`
    /// preview (the descriptor's size clamped to the configured range) and
    /// then `FontSelected { selection: Some(..) }`; `None` models cancel with
    /// a single `FontSelected { selection: None }` and the stored initial
    /// descriptor untouched. An activation with no injected result cancels.
    pub fn inject_font_dialog_result(
        &mut self,
        widget_id: WidgetId,
        result: Option<(FontDescriptor, FontEffects)>,
    ) {
        self.font_dialog_results.insert(widget_id, result);
    }

    /// Injects an accepted completion suggestion for a `TextInput`
    /// (INPUT-001 fixture).
    ///
    /// Models the native popup committing `text`: the matching
    /// [`UiEvent::SuggestionSelected`] is queued, and the shared model does
    /// **not** rewrite `spec.text` — the application applies the accepted
    /// text through [`nrg_core::Ui::set_text`]. Widgets that are not
    /// `TextInput`s refuse with the shared typed error instead of producing
    /// a popup event.
    pub fn inject_suggestion_selected(
        &mut self,
        widget_id: WidgetId,
        text: impl Into<String>,
    ) -> GuiResult<()> {
        self.ensure_text_completion_target(widget_id)?;
        self.push_event(UiEvent::SuggestionSelected {
            widget_id,
            text: text.into(),
        });
        Ok(())
    }

    /// Injects a completion-popup dismissal (INPUT-001 fixture): the popup
    /// closed without acceptance (Escape, blur, or a click elsewhere).
    pub fn inject_suggestion_dismissed(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.ensure_text_completion_target(widget_id)?;
        self.push_event(UiEvent::SuggestionDismissed { widget_id });
        Ok(())
    }

    fn ensure_text_completion_target(&self, widget_id: WidgetId) -> GuiResult<()> {
        let spec = self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        spec.ensure_property(WidgetProperty::TextCompletion)
    }

    /// Simulates a user click on a toolbar tool (NPC-007).
    ///
    /// Applies the shared [`nrg_core::toolbar::click_tool`] rules to the stored
    /// rows and queues the resulting event: a plain tool reports
    /// `ToolActivated`, a dropdown tool `ToolDropdown`, a checkable tool one
    /// `ToolToggled` per changed tool (radio exclusivity can uncheck one
    /// peer), and a disabled or hidden tool consumes the click silently —
    /// exactly like the native controls.
    pub fn click_tool(&mut self, widget_id: WidgetId, tool_id: ToolId) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        let interaction = toolbar::click_tool(&mut spec.toolbar_items, tool_id)
            .map_err(|error| GuiError::Backend(error.to_string()))?;

        match interaction {
            ToolInteraction::Activated(tool_id) => {
                self.push_event(UiEvent::ToolActivated { widget_id, tool_id });
            }
            ToolInteraction::Dropdown(tool_id) => {
                self.push_event(UiEvent::ToolDropdown { widget_id, tool_id });
            }
            ToolInteraction::Toggled(changes) => {
                for (tool_id, checked) in changes {
                    self.push_event(UiEvent::ToolToggled {
                        widget_id,
                        tool_id,
                        checked,
                    });
                }
            }
            ToolInteraction::Ignored(_) => {}
        }
        Ok(())
    }

    /// Simulates the pointer entering (`Some`) or leaving (`None`) a toolbar
    /// tool (NPC-007).
    pub fn hover_tool(&mut self, widget_id: WidgetId, tool_id: Option<ToolId>) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        if let Some(tool_id) = tool_id {
            if toolbar::find_tool(&spec.toolbar_items, tool_id).is_none() {
                return Err(GuiError::Backend(
                    nrg_core::toolbar::ToolbarError::UnknownTool(tool_id).to_string(),
                ));
            }
        }
        self.push_event(UiEvent::ToolHovered { widget_id, tool_id });
        Ok(())
    }

    /// Simulates a right-click on a toolbar tool, asking for a context menu
    /// (NPC-007).
    pub fn context_tool(&mut self, widget_id: WidgetId, tool_id: ToolId) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        if toolbar::find_tool(&spec.toolbar_items, tool_id).is_none() {
            return Err(GuiError::Backend(
                nrg_core::toolbar::ToolbarError::UnknownTool(tool_id).to_string(),
            ));
        }
        self.push_event(UiEvent::ToolContext { widget_id, tool_id });
        Ok(())
    }

    /// Simulates a user click on a calendar date (CAP-024).
    pub fn click_calendar_date(
        &mut self,
        widget_id: WidgetId,
        date: CalendarDate,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarDates)?;

        if let Some(min) = spec.calendar_min_date {
            if date < min {
                return Ok(());
            }
        }
        if let Some(max) = spec.calendar_max_date {
            if date > max {
                return Ok(());
            }
        }

        match spec.calendar_selection_mode {
            CalendarSelectionMode::Single => {
                spec.calendar_selected_dates = vec![date];
            }
            CalendarSelectionMode::Multiple => {
                if let Some(pos) = spec.calendar_selected_dates.iter().position(|d| *d == date) {
                    spec.calendar_selected_dates.remove(pos);
                } else {
                    spec.calendar_selected_dates.push(date);
                    spec.calendar_selected_dates.sort();
                }
            }
            CalendarSelectionMode::Range => {
                if spec.calendar_selected_dates.len() == 1 {
                    let first = spec.calendar_selected_dates[0];
                    spec.calendar_selected_dates = vec![first.min(date), first.max(date)];
                } else {
                    spec.calendar_selected_dates = vec![date];
                }
            }
        }

        let selected_dates = spec.calendar_selected_dates.clone();
        self.push_event(UiEvent::CalendarDateSelected {
            widget_id,
            date,
            selected_dates,
        });
        Ok(())
    }

    /// Simulates navigating a calendar to a different month/year (CAP-024).
    pub fn navigate_calendar_month(
        &mut self,
        widget_id: WidgetId,
        year: i32,
        month: u32,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarBounds)?;
        self.push_event(UiEvent::CalendarMonthChanged {
            widget_id,
            year,
            month,
        });
        Ok(())
    }
}

impl nrg_core::ui::TextMeasure for MockBackend {
    fn measure_text(
        &self,
        widget_id: nrg_core::widgets::WidgetId,
        known_dimensions: taffy::geometry::Size<Option<f32>>,
        available_space: taffy::geometry::Size<taffy::style::AvailableSpace>,
    ) -> Option<taffy::geometry::Size<f32>> {
        let _ = (widget_id, known_dimensions, available_space);
        None
    }
}

impl Backend for MockBackend {
    fn backend_name(&self) -> &'static str {
        "mock"
    }

    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.poll_event()
    }

    #[cfg(feature = "e2e")]
    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: crate::e2e::Operation,
    ) -> GuiResult<crate::e2e::Capability> {
        use crate::e2e::{Capability, InputMode, Operation};
        let spec = self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let supported = match operation {
            Operation::Click => matches!(spec.kind, WidgetKind::Button | WidgetKind::LinkLabel),
            Operation::TypeText => {
                matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea)
            }
            Operation::Check | Operation::Checked => spec.kind == WidgetKind::Checkbox,
            Operation::Text => true,
            _ => false,
        };
        Ok(if supported {
            Capability::Supported {
                mode: InputMode::Simulated,
            }
        } else {
            Capability::Unsupported {
                reason: format!(
                    "{} is not implemented for {:?}",
                    operation.name(),
                    spec.kind
                ),
            }
        })
    }

    #[cfg(feature = "e2e")]
    fn e2e_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        match self.e2e_capability(widget_id, crate::e2e::Operation::Click)? {
            crate::e2e::Capability::Supported { .. } => {
                if self.created[&widget_id].kind == WidgetKind::LinkLabel {
                    let url = self.created[&widget_id]
                        .link_url
                        .clone()
                        .unwrap_or_default();
                    self.push_event(UiEvent::LinkActivated { widget_id, url });
                    Ok(())
                } else {
                    self.activate(widget_id)
                }
            }
            _ => Err(GuiError::UnsupportedWidget("e2e.click")),
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.e2e_mock_type_text(widget_id, text)
    }

    #[cfg(feature = "e2e")]
    fn e2e_check(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        if self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .kind
            != WidgetKind::Checkbox
        {
            return Err(GuiError::UnsupportedWidget("e2e.check"));
        }
        self.e2e_mock_check(widget_id, checked)
    }

    #[cfg(feature = "e2e")]
    fn e2e_text(&self, widget_id: WidgetId) -> GuiResult<String> {
        Ok(self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .text
            .clone()
            .unwrap_or_default())
    }

    #[cfg(feature = "e2e")]
    fn e2e_checked(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let spec = self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Checkbox {
            return Err(GuiError::UnsupportedWidget("e2e.checked"));
        }
        Ok(spec.checked.unwrap_or(false))
    }
    type NativeHandle = usize;
    #[cfg(feature = "property-grid")]
    fn host_advanced_control(
        &mut self,
        host: WidgetId,
        family: nrg_core::advanced::AdvancedFamily,
    ) -> GuiResult<nrg_core::advanced::AdvancedHostCapabilities> {
        if !self.created.contains_key(&host) {
            return Err(GuiError::WidgetNotFound(host.0));
        }
        match family {
            nrg_core::advanced::AdvancedFamily::PropertyGrid => {
                self.advanced_hosts.insert(host);
                Ok(nrg_core::advanced::AdvancedHostCapabilities {
                    supported: true,
                    portable: true,
                    engine: self.advanced_engine.clone(),
                    decisions: nrg_core::advanced::DecisionCounters::new(),
                })
            }
            other => Err(GuiError::UnsupportedCapability(format!(
                "advanced_control_{}",
                other.as_str()
            ))),
        }
    }

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        self.created.insert(spec.id, spec.clone());
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        self.menus.entry(menu_id).or_default();
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        slot_id: MenuItemId,
        _text: &str,
    ) -> GuiResult<()> {
        self.menus.entry(submenu_id).or_default();
        if let Some(items) = self.menus.get_mut(&parent_id) {
            items.push(slot_id);
        }
        self.menu_submenu_slots.insert(submenu_id, slot_id);
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(items) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        items.push(item_id);
        self.menu_item_text.insert(item_id, text.to_owned());
        if let Some(value) = shortcut {
            self.menu_shortcuts.insert(item_id, value.to_owned());
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.created.contains_key(&window_id) {
            return Err(GuiError::WidgetNotFound(window_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        }
        self.context_menus.insert(widget_id, menu_id);
        Ok(())
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        // Headless backend: record the request; tests push the matching
        // `UiEvent::DialogResponse` to simulate the user's answer.
        self.confirm_requests
            .push((token, title.to_owned(), message.to_owned()));
        Ok(())
    }

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.close_guards.insert(widget_id, guarded);
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.menu_item_enabled.insert(item_id, enabled);
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        self.menu_item_text.insert(item_id, text.to_owned());
        Ok(())
    }

    fn insert_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        index: usize,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(items) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        let position = index.min(items.len());
        items.insert(position, item_id);
        self.menu_item_text.insert(item_id, text.to_owned());
        if let Some(value) = shortcut {
            self.menu_shortcuts.insert(item_id, value.to_owned());
        }
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let known = self.menus.values().any(|items| items.contains(&item_id));
        if !known {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        }
        for items in self.menus.values_mut() {
            items.retain(|item| *item != item_id);
        }
        self.menu_item_text.remove(&item_id);
        self.menu_item_enabled.remove(&item_id);
        self.menu_shortcuts.remove(&item_id);
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        let Some(slot) = self.menu_submenu_slots.remove(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let Some(items) = self.menus.get_mut(&submenu_id) else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let orphaned = std::mem::take(items);
        for owner in self.menus.values_mut() {
            owner.retain(|item| *item != slot);
        }
        self.menus.remove(&submenu_id);
        for item in orphaned {
            self.menu_item_text.remove(&item);
            self.menu_item_enabled.remove(&item);
            self.menu_shortcuts.remove(&item);
        }
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.text = Some(text.to_owned());
        if let Some((start, end)) = spec.text_selection {
            let len = text.chars().count();
            spec.text_selection = Some((start.min(len), end.min(len)));
        }
        Ok(())
    }

    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::LabelAlignment)?;
        spec.label_alignment = alignment;
        Ok(())
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::LabelWrap)?;
        spec.label_wrap = wrap;
        Ok(())
    }

    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TextSelection)?;
        spec.text_selection = Some((start, end));
        Ok(())
    }

    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TextCompletion)?;
        spec.completion_items = items.to_vec();
        Ok(())
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::PlaceholderText)?;
        spec.placeholder_text = if text.is_empty() {
            None
        } else {
            Some(text.to_owned())
        };
        Ok(())
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::RichTextRuns)?;
        spec.rich_text_runs = runs.to_vec();
        Ok(())
    }

    fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[RichTextImage],
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::RichTextImages)?;
        spec.rich_text_images = images.to_vec();
        self.rich_text_images.insert(widget_id, images.to_vec());
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Checked)?;
        spec.checked = Some(checked);
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Value)?;

        spec.value = Some(value);
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Range)?;

        spec.range = Some((min, max));
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::Step)?;

        spec.step = Some(step);
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::SelectedIndex)?;

        spec.selected_index = Some(index);
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::SelectedIndices)?;

        spec.selected_indices = indices.to_vec();
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::RowDrag)?;

        spec.row_drag_source = source;
        spec.row_drop_target = target;
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.file_drop_target = enabled;
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.size = Some((width, height));
        *self.size_writes.entry(widget_id).or_insert(0) += 1;
        Ok(())
    }

    /// Records the layout size floor forwarded by `Ui::set_min_size` (B-883).
    /// Mock owns no layout, so the floor is stored only for contract
    /// assertions and `(0, 0)` clears it.
    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if width == 0 && height == 0 {
            self.min_sizes.remove(&widget_id);
        } else {
            self.min_sizes.insert(widget_id, (width.max(0), height.max(0)));
        }
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataListItems)?;

        spec.data_list_items = items.to_vec();
        *self.row_writes.entry(widget_id).or_insert(0) += 1;
        Ok(())
    }

    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ListViewColumns)?;

        spec.list_columns = columns.to_vec();
        Ok(())
    }

    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ListViewRows)?;

        spec.list_rows = rows.to_vec();
        Ok(())
    }

    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ClearSelection)?;

        spec.selected_index = None;
        spec.selected_indices.clear();
        self.selection_clears.push(widget_id);
        Ok(())
    }

    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        Ok(self.scroll_anchors.get(&widget_id).copied())
    }

    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if let Some(error) = self.scroll_failures.get(&widget_id) {
            return Err(error.clone());
        }
        // Model a lane that really scrolls: the topmost visible row becomes
        // `index`, so a later `visible_anchor_index` reports the moved anchor.
        self.scroll_anchors.insert(widget_id, index);
        self.scroll_requests.push((widget_id, index));
        Ok(())
    }

    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let spec = self
            .created
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let row_count = match spec.kind {
            WidgetKind::DataList => spec.data_list_items.len(),
            WidgetKind::ListView if spec.list_columns.is_empty() => spec.data_list_items.len(),
            WidgetKind::ListView => spec.list_rows.len(),
            WidgetKind::DataGrid => spec.data_grid_rows.len(),
            _ => return Err(GuiError::UnsupportedCapability("scroll_anchor".to_owned())),
        };
        if row_count == 0 {
            return Ok(false);
        }
        let top = self
            .scroll_anchors
            .get(&widget_id)
            .copied()
            .ok_or_else(|| GuiError::UnsupportedCapability("scroll_anchor".to_owned()))?;
        let visible_rows = self
            .visible_row_counts
            .get(&widget_id)
            .copied()
            .unwrap_or(1);
        Ok(top.saturating_add(visible_rows) >= row_count)
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TabItems)?;

        spec.tab_items = items.to_vec();
        Ok(())
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridRows)?;

        // Shares the manager's allocation instead of copying it (B-870).
        spec.data_grid_rows = rows;
        *self.row_writes.entry(widget_id).or_insert(0) += 1;
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn nrg_core::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridModel)?;
        // Retain the model instead of dropping it (B-871). Row data stays
        // virtual: `WidgetSpec::data_grid_rows` is untouched and no
        // `row_writes` entry is recorded, so the two population paths remain
        // distinguishable.
        self.data_grid_models
            .insert(widget_id, RetainedDataGridModel(model));
        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridRowHeight)?;
        if height > 0 {
            self.data_grid_row_heights.insert((widget_id, row), height);
        } else {
            self.data_grid_row_heights.remove(&(widget_id, row));
        }
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridColWidth)?;
        if width > 0 {
            self.data_grid_col_widths.insert((widget_id, col), width);
        } else {
            self.data_grid_col_widths.remove(&(widget_id, col));
        }
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        _rows: usize,
        _cols: usize,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridFrozenPanes)?;
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DataGridSelection)?;
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[nrg_core::TreeItem]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::TreeItems)?;

        spec.tree_items = items.to_vec();
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.position = Some((x, y));
        *self.position_writes.entry(widget_id).or_insert(0) += 1;
        Ok(())
    }

    fn natural_size(&self, _widget_id: WidgetId) -> Option<(i32, i32)> {
        self.natural_size_probes.fetch_add(1, Ordering::Relaxed);
        None
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.background_color = Some(color);
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::AlertLevel)?;

        spec.alert_level = Some(level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ImageSource)?;

        spec.image_source = Some(source.to_owned());
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ImageFit)?;

        spec.image_fit = fit;
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::FileChooserMode)?;

        spec.file_chooser_mode = mode;
        Ok(())
    }

    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ButtonIcon)?;

        spec.icon = icon;
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DateValue)?;

        spec.date_value = Some(iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::LinkUrl)?;

        spec.link_url = Some(url.to_owned());
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ContainerDirection)?;

        spec.container_direction = Some(direction);
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ContainerScroll)?;

        spec.container_scroll_vertical = vertical;
        spec.container_scroll_horizontal = horizontal;
        Ok(())
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ContainerGap)?;

        spec.container_gap = Some(gap.max(0));
        Ok(())
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ContainerPadding)?;

        spec.container_padding = Some(padding.max(0));
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if self.gpu_fallbacks.contains_key(&widget_id) {
            return Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()));
        }
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::DrawDemoCube)?;
        Ok(())
    }

    fn create_gpu_fallback(
        &mut self,
        spec: &WidgetSpec,
        policy: GpuDegradationPolicy,
    ) -> GuiResult<()> {
        if spec.kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("vulkan_canvas"));
        }
        let capabilities = self.gpu_surface_capabilities();
        let supported = match policy {
            GpuDegradationPolicy::StrictFail => false,
            GpuDegradationPolicy::DiagnosticPlaceholder => capabilities.diagnostic_placeholder,
            GpuDegradationPolicy::Canvas2DFallback => capabilities.headless_emulation,
        };
        if !supported {
            return Err(GuiError::UnsupportedCapability(
                "gpu_degradation_fallback".to_owned(),
            ));
        }
        self.created.insert(spec.id, spec.clone());
        self.gpu_fallbacks.insert(spec.id, policy);
        Ok(())
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &nrg_core::CanvasScene,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if spec.kind != WidgetKind::VulkanCanvas
            || self.gpu_fallbacks.get(&widget_id) != Some(&GpuDegradationPolicy::Canvas2DFallback)
        {
            spec.ensure_property(WidgetProperty::CanvasScene)?;
        }
        spec.canvas_scene = Some(scene.clone());
        self.last_canvas_scene = Some(scene.clone());
        Ok(())
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &nrg_core::CanvasSurface,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CanvasSurface)?;
        spec.canvas_surface = Some(surface.clone());
        self.last_canvas_surface = Some(surface.clone());
        Ok(())
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::NativeHandle)?;
        if self.gpu_fallbacks.contains_key(&widget_id) {
            return Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()));
        }

        Ok(widget_id.0 as usize)
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&parent) {
            return Err(GuiError::WidgetNotFound(parent.0));
        }
        let Some(spec) = self.created.get_mut(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };
        spec.parent = Some(parent);
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.shown.push(widget_id);
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.shown.retain(|&id| id != widget_id);
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.created
            .remove(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        self.gpu_fallbacks.remove(&widget_id);
        self.shown.retain(|&id| id != widget_id);
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.enabled = Some(enabled);
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let kind = spec.kind;
        let dialog_data = spec.font_dialog_data.clone();
        if kind == WidgetKind::ColorDialog {
            // Scripted outcome; nothing injected means the user cancelled.
            let result = self.color_dialog_results.remove(&widget_id).unwrap_or(None);
            if let Some(color) = result {
                self.push_event(UiEvent::ColorChanged { widget_id, color });
            }
            self.push_event(UiEvent::ColorSelected {
                widget_id,
                color: result,
            });
            return Ok(());
        }
        if kind == WidgetKind::FontDialog {
            let result = self.font_dialog_results.remove(&widget_id).unwrap_or(None);
            if let Some((descriptor, effects)) = result {
                // The shared clamp runs where the answer is produced, so the
                // preview and the selection agree on the same size.
                let size = dialog_data
                    .as_ref()
                    .map(|data| data.clamp_size(descriptor.size_pt))
                    .unwrap_or(descriptor.size_pt);
                let descriptor = FontDescriptor {
                    size_pt: size,
                    ..descriptor
                };
                self.push_event(UiEvent::FontChanged {
                    widget_id,
                    descriptor: descriptor.clone(),
                });
                self.push_event(UiEvent::FontSelected {
                    widget_id,
                    selection: Some((descriptor, effects)),
                });
            } else {
                self.push_event(UiEvent::FontSelected {
                    widget_id,
                    selection: None,
                });
            }
            return Ok(());
        }
        if kind == WidgetKind::Toolbar {
            // Generic activation clicks the first enabled, visible tool; the
            // targeted injector below models a click on a specific tool.
            let first = spec.toolbar_items.iter().find_map(|item| {
                item.tool_spec()
                    .filter(|tool| tool.enabled && tool.visible)
                    .map(|tool| tool.id)
            });
            return match first {
                Some(tool_id) => self.click_tool(widget_id, tool_id),
                None => Ok(()),
            };
        }
        self.events.push_back(UiEvent::Clicked { widget_id });
        Ok(())
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::FontDialogData)?;
        spec.font_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ColorDialogData)?;
        spec.color_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarItems)?;
        spec.toolbar_items = items.to_vec();
        Ok(())
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::ToolbarOrientation)?;
        spec.toolbar_orientation = orientation;
        Ok(())
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarDates)?;
        spec.calendar_selected_dates = dates.to_vec();
        Ok(())
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarBounds)?;
        spec.calendar_min_date = min_date;
        spec.calendar_max_date = max_date;
        Ok(())
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarFirstDayOfWeek)?;
        spec.calendar_first_day_of_week = first_day;
        Ok(())
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.ensure_property(WidgetProperty::CalendarDates)?;
        spec.calendar_selection_mode = mode;
        spec.calendar_selected_dates.clear();
        Ok(())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        Ok(std::env::temp_dir())
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        self.clipboard = Some(text.to_owned());
        Ok(())
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        Ok(self.clipboard.clone())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.tooltip = Some(text.to_owned());
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.accessibility.name = Some(name.to_owned());
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.accessibility.description = Some(description.to_owned());
        Ok(())
    }

    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.posted_accessible_notifications
            .push((widget_id, notification));
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let previous = self.focused.replace(widget_id);
        if let Some(previous) = previous {
            if previous != widget_id {
                self.push_event(UiEvent::FocusChanged {
                    widget_id: previous,
                    focused: false,
                });
            }
        }
        self.push_event(UiEvent::FocusChanged {
            widget_id,
            focused: true,
        });
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let Some(spec) = self.created.get_mut(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        spec.focusable = Some(focusable);
        Ok(())
    }

    fn set_theme(&mut self, theme: &nrg_core::Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: nrg_core::ThemeOverride,
    ) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.created.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides.remove(&widget_id);
        Ok(())
    }

    fn theme_capabilities(&self) -> nrg_core::ThemeCapabilities {
        self.theme_capabilities
    }

    fn system_theme_mode(&self) -> Option<nrg_core::ThemeMode> {
        self.system_theme
    }

    fn display_capabilities(&self) -> nrg_core::DisplayCapabilities {
        self.display_capabilities
    }

    fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        self.gpu_surface_capabilities_override
            .unwrap_or_else(GpuSurfaceCapabilities::all)
    }

    fn displays(&self) -> GuiResult<Vec<nrg_core::DisplayInfo>> {
        // Honest default: with no fixture and no advertised enumeration the
        // Mock answers like a lane without display metrics; as soon as a
        // fixture installs data (or advertises the capability) the recorded
        // set is returned verbatim, even for hostile combinations.
        if self.displays.is_empty() && !self.display_capabilities.enumeration {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        Ok(self.displays.clone())
    }

    /// EVENT-009 (B-526): the Mock reports the scale of the display fixture
    /// (primary, else the first display) so `Ui::logical_pointer_projection`
    /// is deterministic under test. With no fixture it reports `1.0`, the
    /// identity — the Mock emits logical coordinates, so the projection is a
    /// no-op unless a fixture models a scaled display.
    fn widget_scale_factor(&self, _widget_id: WidgetId) -> f64 {
        self.displays
            .iter()
            .find(|display| display.primary)
            .or_else(|| self.displays.first())
            .map(|display| display.scale_factor)
            .unwrap_or(1.0)
    }

    fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        let flag = Arc::clone(&self.wake_flag);
        let signal = Arc::clone(&self.wake_signal);
        Some(Arc::new(move || {
            flag.store(true, Ordering::SeqCst);
            let (_, cvar) = &*signal;
            cvar.notify_all();
        }))
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        // A running modal loop owns delivery: its nested pump serves the
        // innermost frame's script and the outer queue stays parked until
        // the loop closes (TEST-006, B-520).
        if let Some(frame) = self.modal_loops.last_mut() {
            let event = frame.script.pop_front();
            if event.is_some() {
                frame.delivered += 1;
            }
            return Ok(event);
        }
        Ok(self.events.pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            // A running modal loop owns delivery (TEST-006, B-520): serve
            // its innermost script; an empty script parks, exactly like a
            // nested OS pump blocked on its modal operation.
            let next = match self.modal_loops.last_mut() {
                Some(frame) => {
                    let event = frame.script.pop_front();
                    if event.is_some() {
                        frame.delivered += 1;
                    }
                    event
                }
                None => self.events.pop_front(),
            };
            if let Some(event) = next {
                return Ok(event);
            }
            // Park briefly instead of busy-sleeping: `UiProxy` posts and
            // `push_event` both notify this condvar, and the timeout keeps
            // direct-backend tests prompt without a notification.
            let (lock, cvar) = &*self.wake_signal;
            let guard = lock.lock().unwrap_or_else(|poison| poison.into_inner());
            let _ = cvar.wait_timeout(guard, std::time::Duration::from_millis(5));
        }
    }

    fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if !spec.kind.is_window_like() {
            return Err(GuiError::UnsupportedWidget("capture_window_rgba"));
        }
        let (base_w, base_h) = spec
            .size
            .map(|(w, h)| (w.max(1) as u32, h.max(1) as u32))
            .unwrap_or_else(|| if spec.kind.is_dialog() { (420, 260) } else { (800, 600) });
        let (w, h) = if include_decorations {
            (base_w, base_h.saturating_add(30))
        } else {
            (base_w, base_h)
        };
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        let bg = spec.background_color.unwrap_or(Color {
            r: 240,
            g: 240,
            b: 245,
        });
        for y in 0..h {
            for x in 0..w {
                if include_decorations && y < 30 {
                    pixels.extend_from_slice(&[210, 215, 225, 255]);
                } else {
                    let check = ((x / 16) + (y / 16)) % 2 == 0;
                    if check {
                        pixels.extend_from_slice(&[bg.r, bg.g, bg.b, 255]);
                    } else {
                        pixels.extend_from_slice(&[
                            bg.r.saturating_sub(20),
                            bg.g.saturating_sub(20),
                            bg.b.saturating_sub(20),
                            255,
                        ]);
                    }
                }
            }
        }
        Ok((w, h, pixels))
    }

    fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let (w, h) = spec
            .size
            .map(|(w, h)| (w.max(1) as u32, h.max(1) as u32))
            .unwrap_or_else(|| match spec.kind {
                WidgetKind::Window => (800, 600),
                WidgetKind::Button => (100, 32),
                WidgetKind::TextInput => (160, 28),
                WidgetKind::TextArea | WidgetKind::RichText => (240, 120),
                WidgetKind::Label => (120, 24),
                WidgetKind::Slider | WidgetKind::ProgressBar => (150, 24),
                WidgetKind::Checkbox | WidgetKind::RadioButton => (120, 24),
                _ => (120, 32),
            });
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        let id_factor = (widget_id.0 as u8).wrapping_mul(41);
        let bg = spec.background_color.unwrap_or(Color {
            r: 220u8.wrapping_add(id_factor),
            g: 225u8.wrapping_add(id_factor),
            b: 235u8.wrapping_add(id_factor),
        });
        for y in 0..h {
            for x in 0..w {
                let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                if border {
                    pixels.extend_from_slice(&[100, 105, 115, 255]);
                } else {
                    let check = ((x / 8) + (y / 8)) % 2 == 0;
                    if check {
                        pixels.extend_from_slice(&[bg.r, bg.g, bg.b, 255]);
                    } else {
                        pixels.extend_from_slice(&[
                            bg.r.saturating_sub(15),
                            bg.g.saturating_sub(15),
                            bg.b.saturating_sub(15),
                            255,
                        ]);
                    }
                }
            }
        }
        Ok((w, h, pixels))
    }

    fn native_read_text(&self, widget_id: WidgetId) -> GuiResult<Option<String>> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        Ok(spec.text.clone())
    }

    fn native_read_checked(&self, widget_id: WidgetId) -> GuiResult<Option<bool>> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        Ok(spec.checked)
    }

    fn native_click(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        Ok(matches!(
            spec.kind,
            WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton
        ))
    }

    fn native_type_text(&self, widget_id: WidgetId, _text: &str) -> GuiResult<bool> {
        let Some(spec) = self.created.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        Ok(matches!(
            spec.kind,
            WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
        ))
    }

    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        self.tray_icons
            .insert(spec.id, MockTrayIconState::from(spec));
        Ok(spec.id)
    }

    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.tray_icons.remove(&id);
        Ok(())
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        if let Some(state) = self.tray_icons.get_mut(&id) {
            state.tooltip = tooltip.to_owned();
        }
        Ok(())
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        if let Some(state) = self.tray_icons.get_mut(&id) {
            state.menu = menu;
        }
        Ok(())
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        if let Some(state) = self.tray_icons.get_mut(&id) {
            state.visible = visible;
        }
        Ok(())
    }

    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        if let Some(state) = self.tray_icons.get_mut(&id) {
            state.icon_bytes = icon_bytes;
        }
        Ok(())
    }
}

/// Outcome of [`Ui::run_modal_loop`] (TEST-006, B-520).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalLoopOutcome {
    /// The terminator event was delivered, closing the loop the way a
    /// dismissed dialog ends its nested pump.
    Completed {
        /// Events the nested pump dispatched re-entrantly.
        dispatched: usize,
    },
    /// The script ran dry before the terminator arrived: the deterministic
    /// stand-in for the OS hang the flat-FIFO model cannot express.
    Deadlocked {
        /// Events the nested pump dispatched before stopping.
        dispatched: usize,
    },
}

pub trait MockUiExt {
    fn run_modal_loop<F, T>(
        &mut self,
        script: Vec<UiEvent>,
        terminator: T,
        handler: F,
    ) -> GuiResult<ModalLoopOutcome>
    where
        F: FnMut(&mut Ui<MockBackend>, UiEvent) -> GuiResult<LoopFlow>,
        T: Fn(&UiEvent) -> bool;
}

impl MockUiExt for Ui<MockBackend> {
    /// Runs a scripted OS-style modal loop (TEST-006, B-520) on the Mock
    /// lane, re-entrantly dispatching its script before the outer queue.
    ///
    /// The Mock's plain event delivery models a single flat FIFO pump - sound
    /// for a normal message loop, but not for the *nested* loops behind
    /// `MessageBoxW`, drag-and-drop, and `gtk_dialog_run`. This driver
    /// reproduces the nested shape deterministically:
    ///
    /// - The `script` is delivered FIFO by the nested pump through the
    ///   standard dispatch path (layout recompute, focus bookkeeping,
    ///   registered callbacks, then `handler`), so its events run
    ///   re-entrantly while the modal operation that opened the loop is
    ///   still on the stack.
    /// - Events pushed to the outer queue meanwhile - including from the
    ///   handler - stay parked; they are delivered in their original order
    ///   only after the loop closes (the post-modal drain).
    /// - `terminator` closes the loop, e.g. the `DialogResponse` for the
    ///   token the modal operation opened. A script that runs dry first, and
    ///   a handler that exits early without the terminator, report
    ///   [`ModalLoopOutcome::Deadlocked`] instead of parking.
    /// - Calling this from a handler nests another loop, the way a dialog
    ///   raised by a drag-and-drop callback nests inside its pump; the inner
    ///   loop finishes before the outer pump resumes.
    ///
    /// The modal frame is closed on every path - normal completion, a
    /// deadlock report, a handler error - so a refused modal operation
    /// cannot leak an open pump into later work.
    fn run_modal_loop<F, T>(
        &mut self,
        script: Vec<UiEvent>,
        terminator: T,
        mut handler: F,
    ) -> GuiResult<ModalLoopOutcome>
    where
        F: FnMut(&mut Ui<MockBackend>, UiEvent) -> GuiResult<LoopFlow>,
        T: Fn(&UiEvent) -> bool,
    {
        self.backend_mut().begin_modal_loop();
        for event in script {
            let scripted = self.backend_mut().script_modal_event(event);
            debug_assert!(scripted, "the modal frame was opened just above");
        }

        let mut terminated = false;
        let dispatched = self.dispatch_events_with(|ui, event| {
            let closes = terminator(&event);
            let flow = handler(ui, event)?;
            if closes {
                terminated = true;
                return Ok(LoopFlow::Exit);
            }
            Ok(flow)
        });

        // Close the frame on every path, even when the handler failed.
        let _leftover = self.backend_mut().end_modal_loop();
        let dispatched = dispatched?;

        Ok(if terminated {
            ModalLoopOutcome::Completed { dispatched }
        } else {
            ModalLoopOutcome::Deadlocked { dispatched }
        })
    }
}

#[cfg(feature = "property-grid")]
impl nrg_core::advanced::PropertyGridBackend for MockBackend {
    fn property_grid_capabilities(&self) -> nrg_core::advanced::PropertyGridCapabilities {
        nrg_core::advanced::PropertyGridCapabilities {
            supported: true,
            portable: true,
            engine: self.advanced_engine.clone(),
            native_editors: false,
            virtualization: false,
        }
    }

    fn bind_property_model(
        &mut self,
        host: WidgetId,
        model: &nrg_core::properties::PropertyModel,
    ) -> GuiResult<()> {
        self.property_grid_models.insert(host, model.clone());
        Ok(())
    }

    fn set_property_value(
        &mut self,
        host: WidgetId,
        id: nrg_core::properties::PropertyId,
        value: &nrg_core::properties::PropertyValue,
    ) -> GuiResult<()> {
        let Some(model) = self.property_grid_models.get_mut(&host) else {
            return Err(GuiError::UnsupportedCapability(
                "property_grid_unbound".to_owned(),
            ));
        };
        model
            .set_value(id, value.clone())
            .map_err(|error| GuiError::Backend(format!("property model: {error}")))?;
        self.property_grid_applied.push((host, id));
        Ok(())
    }

    fn refresh_property_grid(&mut self, host: WidgetId) -> GuiResult<()> {
        *self.property_grid_refreshes.entry(host).or_insert(0) += 1;
        Ok(())
    }
}
