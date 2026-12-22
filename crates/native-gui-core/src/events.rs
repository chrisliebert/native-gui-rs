use crate::drag::{DragPayload, DragPayloadKind, DragSessionId, DropCancelReason, DropEffect};
use crate::WidgetId;
use crate::{MenuId, MenuItemId};

#[cfg(feature = "async")]
use crate::async_ui::TaskEvent;
#[cfg(feature = "displays")]
use crate::displays::DisplayInfo;
use crate::motion::MotionId;
use crate::pickers::{FontDescriptor, FontEffects, Rgba};
use crate::theme::ThemeMode;
use crate::timer::TimerId;
use crate::toolbar::ToolId;
use crate::windowing::PopupDismissReason;

/// Dynamic accessibility updates requested by the shared UI layer.
///
/// These are backend notifications, not events delivered to the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessibleNotification {
    /// A widget's numeric value changed.
    ValueChanged,
    /// A widget's text changed.
    TextChanged,
    /// Keyboard focus moved to a widget.
    FocusChanged,
    /// A short message should be announced by assistive technology.
    Announcement(String),
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Clicked {
        widget_id: WidgetId,
    },
    Toggled {
        widget_id: WidgetId,
        checked: bool,
    },
    TextChanged {
        widget_id: WidgetId,
        text: String,
    },
    SelectionChanged {
        widget_id: WidgetId,
        selected: Option<String>,
        /// Position of the selection within the widget (list/combo/tab),
        /// when the backend can report it. Prefer this over matching by
        /// `selected` text, which is not unique.
        index: Option<usize>,
    },
    /// Multi-select list/tree widgets report their selection set by row index.
    MultiSelectionChanged {
        widget_id: WidgetId,
        indices: Vec<usize>,
    },
    /// A grid cell was clicked (DataGrid).
    GridCellClicked {
        widget_id: WidgetId,
        row: usize,
        col: usize,
    },
    /// A range of cells was selected (DataGrid).
    GridSelectionChanged {
        widget_id: WidgetId,
        /// List of (row, col) tuples representing selected cells
        selected_ranges: Vec<(usize, usize)>,
    },
    /// In-place editing started on a cell.
    GridCellEditingStarted {
        widget_id: WidgetId,
        row: usize,
        col: usize,
    },
    /// In-place editing finished on a cell.
    GridCellEditingFinished {
        widget_id: WidgetId,
        row: usize,
        col: usize,
        new_value: String,
    },
    /// A row (list/tree widgets) or line (DataGrid) was activated via
    /// double-click; `index` is the row/line position when the backend can
    /// report it.
    Activated {
        widget_id: WidgetId,
        index: Option<usize>,
    },
    TextSubmitted {
        widget_id: WidgetId,
        text: String,
    },
    /// The user accepted a `TextInput` completion suggestion.
    ///
    /// Emitted at most once per popup session, when the user commits a
    /// suggestion with Enter or a click. The application applies `text`
    /// through [`crate::Ui::set_text`] and moves focus as it sees fit; a
    /// popup closed without acceptance reports
    /// [`UiEvent::SuggestionDismissed`] instead.
    SuggestionSelected {
        widget_id: WidgetId,
        text: String,
    },
    /// The completion popup closed without acceptance: Escape,
    /// blur, or a click elsewhere. Never follows a `SuggestionSelected` for
    /// the same popup session.
    SuggestionDismissed {
        widget_id: WidgetId,
    },
    ValueChanged {
        widget_id: WidgetId,
        value: i32,
    },
    DateChanged {
        widget_id: WidgetId,
        iso_date: String,
    },
    LinkActivated {
        widget_id: WidgetId,
        url: String,
    },
    ProgressChanged {
        widget_id: WidgetId,
        value: f64,
    },
    MenuItemSelected {
        menu_id: MenuId,
        item_id: MenuItemId,
    },
    /// A programmatic confirm dialog (`Ui::show_confirm_dialog`) was answered;
    /// `token` matches the value returned when the dialog was shown and
    /// `confirmed` is the Yes/No outcome.
    DialogResponse {
        token: u64,
        confirmed: bool,
    },
    /// A function-style file dialog (`Ui::show_file_dialog`) was answered;
    /// `token` matches the value returned when it was shown. `paths` holds
    /// the chosen file(s) or folder, and is empty when the user cancelled.
    FileDialogResponse {
        token: u64,
        paths: Vec<std::path::PathBuf>,
    },
    /// Live colour preview from an open `ColorDialog`.
    ///
    /// Capability-gated: lanes advertise whether the native chooser emits
    /// previews, and a lane without one never sends this event. Receiving it
    /// means the user is hovering a candidate colour — the dialog is still
    /// open, so applications that render the candidate must restore their
    /// previous state when the final [`UiEvent::ColorSelected`] is a cancel.
    ColorChanged {
        widget_id: WidgetId,
        color: Rgba,
    },
    /// Final answer from a `ColorDialog`: the accepted colour, or
    /// `None` when the user cancelled.
    ///
    /// Exactly one of these is delivered per activation, and an accept also
    /// refreshes the widget's `color_dialog_data.initial` so reopening starts
    /// where the user finished.
    ColorSelected {
        widget_id: WidgetId,
        color: Option<Rgba>,
    },
    /// Live font preview from an open `FontDialog`.
    ///
    /// Capability-gated like [`UiEvent::ColorChanged`]: it arrives while the
    /// dialog is open, so applications that render the candidate must restore
    /// their previous state when the final selection is a cancel. The size is
    /// already clamped to the dialog's configured range.
    FontChanged {
        widget_id: WidgetId,
        descriptor: FontDescriptor,
    },
    /// Final answer from a `FontDialog`: the accepted descriptor and
    /// effects, or `None` when the user cancelled.
    ///
    /// Exactly one of these is delivered per activation. An accept refreshes
    /// the widget's `font_dialog_data` (initial descriptor and effects) so
    /// reopening starts where the user finished, with the shared size clamp
    /// applied to the stored value.
    FontSelected {
        widget_id: WidgetId,
        selection: Option<(FontDescriptor, FontEffects)>,
    },
    /// The user asked for help from a picker dialog whose lane offers a help
    /// affordance (capability `font_dialog_help`).
    HelpRequested {
        widget_id: WidgetId,
    },
    /// A toolbar tool was activated by the user.
    ///
    /// A checkable tool reports [`UiEvent::ToolToggled`] instead, a dropdown
    /// tool reports [`UiEvent::ToolDropdown`], and a disabled or hidden tool
    /// reports nothing — so a click produces exactly one of the three.
    ToolActivated {
        widget_id: WidgetId,
        tool_id: ToolId,
    },
    /// A user toggled a checkable toolbar tool; `checked` is the new state.
    ///
    /// One event is delivered per changed tool: checking a radio member
    /// unchecks the previous member, which arrives as its own event in
    /// toolbar order. Programmatic [`crate::Ui::set_tool_state`] never emits
    /// these — it returns the changed tools to the caller instead.
    ToolToggled {
        widget_id: WidgetId,
        tool_id: ToolId,
        checked: bool,
    },
    /// The user asked a dropdown tool to open its menu.
    ///
    /// The application composes the menu with the existing menu API after
    /// receiving this event; the shared model never builds popup content.
    ToolDropdown {
        widget_id: WidgetId,
        tool_id: ToolId,
    },
    /// The pointer entered (`Some`) or left (`None`) a toolbar tool
    /// (capability-gated: lanes that cannot report hot-item changes
    /// never send it).
    ToolHovered {
        widget_id: WidgetId,
        tool_id: Option<ToolId>,
    },
    /// A toolbar tool was right-clicked, asking for a context menu.
    ToolContext {
        widget_id: WidgetId,
        tool_id: ToolId,
    },
    /// A row drag began on a drag-enabled widget carrying the dragged row
    /// indices (usually the current selection).
    DragStarted {
        widget_id: WidgetId,
        indices: Vec<usize>,
    },
    /// Rows were dropped onto `target_index` of the receiving widget; the
    /// app performs the move through its core model and refreshes.
    Dropped {
        widget_id: WidgetId,
        target_index: usize,
        source_indices: Vec<usize>,
    },
    /// External files were dropped onto a window or widget from the OS shell (e.g. Explorer, Finder, Nautilus).
    FilesDropped {
        widget_id: WidgetId,
        paths: Vec<String>,
    },
    /// URLs dropped onto a window or widget (e.g. from an external browser or link drag).
    UrlsDropped {
        widget_id: WidgetId,
        urls: Vec<String>,
        offset: Option<usize>,
    },
    /// Plain text dropped onto a window or widget.
    TextDropped {
        widget_id: WidgetId,
        text: String,
        offset: Option<usize>,
    },
    /// A text/custom-MIME drag session began on a configured source.
    DragSessionStarted {
        widget_id: WidgetId,
        session: DragSessionId,
        kinds: Vec<DragPayloadKind>,
    },
    /// A drag session entered a configured target with compatible MIME kinds.
    DragEntered {
        target: WidgetId,
        session: DragSessionId,
        position: (i32, i32),
        offered: Vec<String>,
    },
    /// The pointer moved over the current drag target.
    DragMoved {
        target: WidgetId,
        session: DragSessionId,
        position: (i32, i32),
    },
    /// The pointer left a drag target before drop or cancellation.
    DragExited {
        target: WidgetId,
        session: DragSessionId,
    },
    /// A payload was delivered to a compatible target and the session ended.
    DragDropped {
        target: WidgetId,
        session: DragSessionId,
        position: (i32, i32),
        payload: DragPayload,
        effect: DropEffect,
    },
    /// A drag session ended without a compatible drop.
    DragCancelled {
        session: DragSessionId,
        reason: DropCancelReason,
    },
    WindowResized {
        widget_id: WidgetId,
        width: i32,
        height: i32,
    },
    /// A split-pane backend reported a changed divider position.
    /// `position` is the first pane's extent along the split axis; `extent`
    /// is the total extent along that axis.
    SplitPaneMoved {
        widget_id: WidgetId,
        position: i32,
        extent: i32,
    },
    /// An OS close request (the window's X button, Alt+F4, the system menu)
    /// for a window with close interception enabled (`Ui::set_close_guard`).
    /// The window stays open until the app approves the close —
    /// typically after asking through `Ui::show_confirm_dialog` (GH-056).
    CloseRequested {
        widget_id: WidgetId,
    },
    WindowClosed {
        widget_id: WidgetId,
    },
    /// A transient popup session ended because of a user or window-system action.
    PopupDismissed {
        widget_id: WidgetId,
        reason: PopupDismissReason,
    },
    /// A timer deadline was serviced on the UI event loop; `elapsed` is
    /// measured from the original start and `missed` counts coalesced ticks.
    TimerFired {
        timer: TimerId,
        elapsed: std::time::Duration,
        missed: u32,
    },
    /// Linear progress for a UI motion, derived from a coalesced timer deadline.
    MotionTicked {
        motion: MotionId,
        widget_id: WidgetId,
        progress: f32,
    },
    /// A motion reached its duration and will not produce further ticks.
    MotionFinished {
        motion: MotionId,
        widget_id: WidgetId,
    },
    /// Pointer input on a canvas widget.
    ///
    /// Coordinate contract: `x` and `y` are **logical**
    /// (96-DPI) coordinates matching the space the layout engine lays the widget out in.
    /// A lane that receives physical pixels from the OS (Win32 under
    /// Per-Monitor v2) reports its display scale through
    /// [`crate::Backend::widget_scale_factor`]; [`crate::Ui`] inverts that
    /// scaling before dispatch, so app code hit-tests against the same
    /// coordinate space on every backend. Lanes that already receive logical
    /// coordinates (GTK4 gestures, Cocoa points, the Mock backend unless a
    /// display fixture installs a scale) report `1.0` and pass through
    /// untouched.
    PointerDown {
        widget_id: WidgetId,
        x: f32,
        y: f32,
        button: u8,
    },
    /// Pointer motion on a canvas widget; see [`UiEvent::PointerDown`] for the
    /// coordinate contract.
    PointerMove {
        widget_id: WidgetId,
        x: f32,
        y: f32,
    },
    /// Pointer release on a canvas widget; see [`UiEvent::PointerDown`] for
    /// the coordinate contract.
    PointerUp {
        widget_id: WidgetId,
        x: f32,
        y: f32,
        button: u8,
    },
    /// Mouse-wheel or trackpad scroll input on a canvas widget.
    ///
    /// Coordinate contract: `x` and `y` are **logical** (96-DPI) coordinates
    /// matching [`UiEvent::PointerDown`]; [`crate::Ui`] divides physical
    /// pixels by [`crate::Backend::widget_scale_factor`] before dispatch.
    ///
    /// Delta contract: `delta_x` and `delta_y` are expressed in logical
    /// **line/notch** units (a single standard mouse-wheel detent is `1.0`).
    /// Positive `delta_y` scrolls **up** (wheel forward / zoom in); positive
    /// `delta_x` scrolls **right** (horizontal tilt / swipe right). Backends
    /// normalize native units (Win32 `WHEEL_DELTA = 120`, GTK4 negated `dy`,
    /// AppKit precise point deltas, DOM wheel `deltaMode`) to this convention.
    PointerScroll {
        widget_id: WidgetId,
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    /// Raw keyboard input on a focusable widget. `key` is the
    /// backend's logical key name for the pressed key and is not layout-
    /// committed text: use [`UiEvent::Char`] for text input.
    ///
    /// Ordering contract: for a stroke that produces text, `KeyDown` is
    /// reported before its [`UiEvent::Char`] and `KeyUp` after it. A stroke
    /// claimed by a menu accelerator reports [`UiEvent::MenuItemSelected`]
    /// instead and produces no `KeyDown` or `Char`; its `KeyUp` is still
    /// delivered so apps can clear pressed-key state.
    ///
    /// Text-editing strokes are the accelerator exception: while a
    /// `TextInput`/`TextArea` holds focus, clipboard and undo commands
    /// (Ctrl+C/X/V/Z/Y/A), Delete, and Backspace stay with the control and
    /// never fire a registered accelerator — otherwise a rename field could
    /// not paste text while the app's Paste command mirrors it. The
    /// exception matches GTK, where the focused widget processes those keys
    /// before application accelerators.
    KeyDown {
        widget_id: WidgetId,
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    KeyUp {
        widget_id: WidgetId,
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    /// Committed text input for a widget: direct keyboard input
    /// and IME commits both report through this event. `text` may contain
    /// more than one scalar (IME result strings, dead-key sequences).
    ///
    /// Exactly one `Char` is reported per committed text. The commit may
    /// arrive without a preceding `KeyDown` (an IME candidate picked with
    /// the pointer) and is never interleaved with an unfinished IME
    /// composition — while a composition is active, text stays in
    /// [`UiEvent::CompositionChanged`]. Standard text controls report their
    /// value changes through [`UiEvent::TextChanged`] on top of the commit
    /// `Char`; backends observe the platform IME result for those controls
    /// (Win32 `GCS_RESULTSTR`, GTK's widget input context), so apps do not
    /// need a separate text-input path per control.
    Char {
        widget_id: WidgetId,
        text: String,
    },
    /// IME composition state changed for a widget.
    ///
    /// `Some(preedit)` carries the live preedit string while a composition
    /// is active (it may be empty for a just-started composition); `None`
    /// marks the end of the composition exactly once, for both commits and
    /// cancels. Repeated preedit updates that report the same string are
    /// de-duplicated by the backend. A commit also reports
    /// [`UiEvent::Char`] with the committed text; the relative order of
    /// that `Char` and the ending `None` is platform-defined (Win32
    /// commits before the end marker, GTK clears the preedit first), so
    /// apps must treat both signals independently instead of relying on
    /// their order.
    CompositionChanged {
        widget_id: WidgetId,
        text: Option<String>,
    },
    /// Keyboard focus moved to (`focused: true`) or away from
    /// (`focused: false`) a widget. Programmatic
    /// `Ui::focus`/`Ui::focus_next`/`Ui::focus_previous` report through this
    /// event, and native focus changes produce it; `Ui` keeps its
    /// focus record in sync from it.
    FocusChanged {
        widget_id: WidgetId,
        focused: bool,
    },
    /// The OS light/dark preference changed.
    ///
    /// Reported by backends whose `Backend::theme_capabilities().change_events`
    /// is true when the system setting transitions; the backend de-duplicates
    /// so the event only arrives on an actual mode change. It is informational:
    /// the active [`crate::Theme`] is unchanged until the app decides to follow
    /// the system (for example by calling `Ui::set_theme_mode`), and the current
    /// preference can always be re-read through `Ui::system_theme_mode`.
    ThemeChanged {
        mode: ThemeMode,
        high_contrast: bool,
    },
    /// The window's display metrics changed: a DPI or monitor
    /// transition was observed.
    ///
    /// Reported by backends whose `Backend::display_capabilities()` has
    /// `dpi_change_events` true. The payload is a fresh [`DisplayInfo`] for
    /// the display the window is now on. Informational: apps decide whether
    /// to re-layout or re-query `Ui::displays()`.
    #[cfg(feature = "displays")]
    DisplayChanged {
        display: DisplayInfo,
    },
    /// Internal wake marker posted by a backend's event-loop wake hook when
    /// background commands are queued (see `Backend::wake_handle`). `Ui`
    /// consumes it while draining and never returns it to application code.
    TasksPending,
    /// Background-task lifecycle notification posted through a `UiProxy`.
    /// See `TaskEvent` for the per-task payloads.
    #[cfg(feature = "async")]
    Task(TaskEvent),
    /// A date was selected in a calendar widget.
    CalendarDateSelected {
        widget_id: WidgetId,
        date: crate::widgets::CalendarDate,
        selected_dates: Vec<crate::widgets::CalendarDate>,
    },
    /// The visible month in a calendar widget changed.
    CalendarMonthChanged {
        widget_id: WidgetId,
        year: i32,
        month: u32,
    },
    /// The user changed a property in a property grid and the value was
    /// stored. `widget_id` is the grid host.
    #[cfg(feature = "property-grid")]
    PropertyChanged {
        widget_id: WidgetId,
        property: crate::properties::PropertyId,
        previous: crate::properties::PropertyValue,
        value: crate::properties::PropertyValue,
    },
    /// With veto mode on, a user edit is waiting for
    /// [`crate::Ui::resolve_property_change`]; nothing is stored yet.
    #[cfg(feature = "property-grid")]
    PropertyChanging {
        widget_id: WidgetId,
        property: crate::properties::PropertyId,
        token: crate::properties::ChangeToken,
        proposed: crate::properties::PropertyValue,
    },
    /// A user edit did not apply: the text did not parse for the property's
    /// type, the model refused it, or the application vetoed it. The editor
    /// already shows the stored value again.
    #[cfg(feature = "property-grid")]
    PropertyEditRejected {
        widget_id: WidgetId,
        property: crate::properties::PropertyId,
        reason: String,
    },
    /// Keyboard focus moved to a property's editor, selecting it.
    #[cfg(feature = "property-grid")]
    PropertySelected {
        widget_id: WidgetId,
        property: Option<crate::properties::PropertyId>,
    },
    /// The user changed the text of a styled text widget: at `position` (in
    /// characters), `deleted` was replaced by `inserted`. The document,
    /// styling, markers and indicators are already updated.
    #[cfg(feature = "styled-text")]
    StyledTextModified {
        widget_id: WidgetId,
        position: usize,
        deleted: String,
        inserted: String,
    },
    /// A user edit moved a styled text document away from its save point
    /// (`dirty: true`) or back to it.
    #[cfg(feature = "styled-text")]
    StyledTextSavePointChanged {
        widget_id: WidgetId,
        dirty: bool,
    },
    /// A WebView started loading `url`.
    #[cfg(feature = "webview")]
    WebViewLoadStarted {
        widget_id: WidgetId,
        url: String,
    },
    /// A WebView finished loading `url`.
    #[cfg(feature = "webview")]
    WebViewLoadFinished {
        widget_id: WidgetId,
        url: String,
    },
    /// A WebView could not load `url`; `error` is the engine's description.
    #[cfg(feature = "webview")]
    WebViewLoadFailed {
        widget_id: WidgetId,
        url: String,
        error: String,
    },
    /// A navigation or new window the page asked for was refused by the
    /// WebView's navigation prefixes (new windows are always refused).
    #[cfg(feature = "webview")]
    WebViewNavigationBlocked {
        widget_id: WidgetId,
        url: String,
    },
    /// The page's title changed.
    #[cfg(feature = "webview")]
    WebViewTitleChanged {
        widget_id: WidgetId,
        title: String,
    },
    /// The page called `window.nativeGui.postMessage(body)`; `source` is the
    /// URL of the page that sent it. Treat the body as untrusted input.
    #[cfg(feature = "webview")]
    WebViewMessage {
        widget_id: WidgetId,
        source: String,
        body: String,
    },
    /// A script started by `Ui::webview_evaluate_script` finished: `Ok` holds
    /// its value as JSON text, `Err` the message of the exception it threw.
    #[cfg(feature = "webview")]
    WebViewScriptResult {
        widget_id: WidgetId,
        operation: crate::advanced::OperationId,
        result: Result<String, String>,
    },
    /// The engine failed to start or its content process ended; the WebView
    /// shows nothing until it is created again.
    #[cfg(feature = "webview")]
    WebViewEngineFailed {
        widget_id: WidgetId,
        error: String,
    },
}

impl UiEvent {
    /// Whether this event is a deliberate user *action* on its widget.
    ///
    /// Actions are the commit-style events an application normally answers
    /// with a message: a button click, a list/grid row activation, Enter in a
    /// text field, a checkbox toggle, a selection or value change, a link,
    /// toolbar tool, calendar date, or picker acceptance, and a finished
    /// inline grid edit. Incidental traffic — focus changes, raw key and
    /// pointer strokes, hover, live text edits, live picker previews,
    /// resizes, drags, and timers — is not an action.
    ///
    /// [`Routes::on`](crate::Routes::on) uses this filter so that, for
    /// example, a button that merely receives keyboard focus does not fire
    /// its message.
    pub fn is_action(&self) -> bool {
        matches!(
            self,
            UiEvent::Clicked { .. }
                | UiEvent::Activated { .. }
                | UiEvent::TextSubmitted { .. }
                | UiEvent::Toggled { .. }
                | UiEvent::SelectionChanged { .. }
                | UiEvent::MultiSelectionChanged { .. }
                | UiEvent::SuggestionSelected { .. }
                | UiEvent::ValueChanged { .. }
                | UiEvent::DateChanged { .. }
                | UiEvent::LinkActivated { .. }
                | UiEvent::ToolActivated { .. }
                | UiEvent::ToolToggled { .. }
                | UiEvent::CalendarDateSelected { .. }
                | UiEvent::ColorSelected { .. }
                | UiEvent::FontSelected { .. }
                | UiEvent::GridCellEditingFinished { .. }
                | UiEvent::MenuItemSelected { .. }
        ) || self.is_property_action()
    }

    #[cfg(feature = "property-grid")]
    fn is_property_action(&self) -> bool {
        matches!(self, UiEvent::PropertyChanged { .. })
    }

    #[cfg(not(feature = "property-grid"))]
    fn is_property_action(&self) -> bool {
        false
    }
}

/// Normalizes a [`UiEvent::KeyDown`] / [`UiEvent::KeyUp`] key string across Win32 (`"U+XXXX"`),
/// GTK4 (`"Control_L"`, `"space"`), Cocoa (`"\u{1b}"`, `"\r"`, `"\u{F700}"`), Web, and Mock
/// backends into a canonical lowercase token (`"w"`, `"escape"`, `"enter"`, `"space"`, `"left"`,
/// `"control"`, etc.).
pub fn normalize_key_name(key: &str) -> String {
    let trimmed = key.trim();
    if let Some(hex) = trimmed
        .strip_prefix("U+")
        .or_else(|| trimmed.strip_prefix("u+"))
    {
        if let Ok(vk) = u32::from_str_radix(hex, 16) {
            return match vk {
                0x08 => "backspace".to_owned(),
                0x09 => "tab".to_owned(),
                0x0D => "enter".to_owned(),
                0x10 => "shift".to_owned(),
                0x11 => "control".to_owned(),
                0x12 => "alt".to_owned(),
                0x1B => "escape".to_owned(),
                0x20 => "space".to_owned(),
                0x25 => "left".to_owned(),
                0x26 => "up".to_owned(),
                0x27 => "right".to_owned(),
                0x28 => "down".to_owned(),
                0x2E => "delete".to_owned(),
                0x30..=0x39 => char::from(vk as u8).to_string(),
                0x41..=0x5A => char::from((vk as u8).to_ascii_lowercase()).to_string(),
                0x70..=0x7B => format!("f{}", vk - 0x70 + 1),
                _ => trimmed.to_ascii_lowercase(),
            };
        }
    }

    match trimmed {
        "\u{08}" | "\u{7f}" => return "backspace".to_owned(),
        "\t" => return "tab".to_owned(),
        "\r" | "\n" => return "enter".to_owned(),
        "\u{1b}" => return "escape".to_owned(),
        " " => return "space".to_owned(),
        "\u{F700}" => return "up".to_owned(),
        "\u{F701}" => return "down".to_owned(),
        "\u{F702}" => return "left".to_owned(),
        "\u{F703}" => return "right".to_owned(),
        "\u{F728}" => return "delete".to_owned(),
        _ => {}
    }

    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "spacebar" | "space" => "space".to_owned(),
        "esc" | "escape" => "escape".to_owned(),
        "return" | "enter" | "kp_enter" => "enter".to_owned(),
        "ctrl" | "control" | "control_l" | "control_r" | "lcontrol" | "rcontrol" => {
            "control".to_owned()
        }
        "shift" | "shift_l" | "shift_r" | "lshift" | "rshift" => "shift".to_owned(),
        "alt" | "alt_l" | "alt_r" | "lalt" | "ralt" | "option" => "alt".to_owned(),
        "arrowleft" | "left" => "left".to_owned(),
        "arrowup" | "up" => "up".to_owned(),
        "arrowright" | "right" => "right".to_owned(),
        "arrowdown" | "down" => "down".to_owned(),
        "iso_left_tab" | "tab" => "tab".to_owned(),
        "backspace" => "backspace".to_owned(),
        "delete" | "del" => "delete".to_owned(),
        _ => lower,
    }
}

/// Converts a Win32 virtual-key code (`VK_*`) into a portable [`UiEvent::KeyDown`] /
/// [`UiEvent::KeyUp`] key identifier.
pub fn win32_virtual_key_name(vk: u16) -> String {
    match vk {
        0x08 => "Backspace".to_owned(),
        0x09 => "Tab".to_owned(),
        0x0D => "Return".to_owned(),
        0x10 => "Shift".to_owned(),
        0x11 => "Control".to_owned(),
        0x12 => "Alt".to_owned(),
        0x1B => "Escape".to_owned(),
        0x20 => "Space".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        0x25 => "Left".to_owned(),
        0x26 => "Up".to_owned(),
        0x27 => "Right".to_owned(),
        0x28 => "Down".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x30..=0x39 => char::from(vk as u8).to_string(),
        0x41..=0x5A => char::from((vk as u8).to_ascii_lowercase()).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        _ => format!("U+{vk:04X}"),
    }
}

/// Converts AppKit `charactersIgnoringModifiers` (and virtual `keyCode` fallback) into a
/// portable [`UiEvent::KeyDown`] / [`UiEvent::KeyUp`] key identifier.
pub fn cocoa_key_name(chars: &str, key_code: u16) -> String {
    match chars {
        "\u{1b}" => return "Escape".to_owned(),
        "\r" | "\n" | "\u{03}" => return "Return".to_owned(),
        "\t" | "\u{19}" => return "Tab".to_owned(),
        " " => return "Space".to_owned(),
        "\u{7f}" | "\u{08}" => return "Backspace".to_owned(),
        "\u{F700}" => return "Up".to_owned(),
        "\u{F701}" => return "Down".to_owned(),
        "\u{F702}" => return "Left".to_owned(),
        "\u{F703}" => return "Right".to_owned(),
        "\u{F728}" => return "Delete".to_owned(),
        "\u{F729}" => return "Home".to_owned(),
        "\u{F72B}" => return "End".to_owned(),
        "\u{F72C}" => return "PageUp".to_owned(),
        "\u{F72D}" => return "PageDown".to_owned(),
        _ => {}
    }
    if chars.len() == 1 {
        let ch = chars.chars().next().unwrap_or_default();
        if ch.is_ascii_alphabetic() {
            return ch.to_ascii_lowercase().to_string();
        }
    }
    match key_code {
        0x24 | 0x4C => "Return".to_owned(),
        0x30 => "Tab".to_owned(),
        0x31 => "Space".to_owned(),
        0x33 => "Backspace".to_owned(),
        0x35 => "Escape".to_owned(),
        0x75 => "Delete".to_owned(),
        0x7B => "Left".to_owned(),
        0x7C => "Right".to_owned(),
        0x7D => "Down".to_owned(),
        0x7E => "Up".to_owned(),
        _ => chars.to_owned(),
    }
}

/// Converts a GTK/GDK keysym name (`gtk::gdk::Key::name`) into a portable
/// [`UiEvent::KeyDown`] / [`UiEvent::KeyUp`] key identifier.
pub fn gtk_key_name(name: &str) -> String {
    match name {
        "space" => "Space".to_owned(),
        "BackSpace" => "Backspace".to_owned(),
        "ISO_Left_Tab" => "Tab".to_owned(),
        "KP_Enter" => "Return".to_owned(),
        "Control_L" | "Control_R" => "Control".to_owned(),
        "Shift_L" | "Shift_R" => "Shift".to_owned(),
        "Alt_L" | "Alt_R" => "Alt".to_owned(),
        other if other.len() == 1 && other.as_bytes()[0].is_ascii_alphabetic() => {
            other.to_ascii_lowercase()
        }
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod key_name_tests {
    use super::*;

    #[test]
    fn key_helpers_normalize_across_backends() {
        assert_eq!(win32_virtual_key_name(0x57), "w");
        assert_eq!(win32_virtual_key_name(0x1B), "Escape");
        assert_eq!(win32_virtual_key_name(0x0D), "Return");
        assert_eq!(win32_virtual_key_name(0x25), "Left");
        assert_eq!(win32_virtual_key_name(0x20), "Space");

        assert_eq!(cocoa_key_name("g", 5), "g");
        assert_eq!(cocoa_key_name("W", 13), "w");
        assert_eq!(cocoa_key_name("\u{1b}", 53), "Escape");
        assert_eq!(cocoa_key_name("\r", 36), "Return");
        assert_eq!(cocoa_key_name("\u{F700}", 126), "Up");
        assert_eq!(cocoa_key_name(" ", 49), "Space");

        assert_eq!(gtk_key_name("a"), "a");
        assert_eq!(gtk_key_name("space"), "Space");
        assert_eq!(gtk_key_name("Control_L"), "Control");
        assert_eq!(gtk_key_name("Return"), "Return");

        assert_eq!(normalize_key_name("U+0057"), "w");
        assert_eq!(normalize_key_name("U+0025"), "left");
        assert_eq!(normalize_key_name("Return"), "enter");
        assert_eq!(normalize_key_name("Escape"), "escape");
        assert_eq!(normalize_key_name("Control_L"), "control");
    }
}
