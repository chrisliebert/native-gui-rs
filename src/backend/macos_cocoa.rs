// macos_cocoa.rs
// macOS (AppKit) backend — core milestones B-178/B-179/B-190/B-191 in `docs/backlog.md`.
//
// Implements the shared `Backend` contract with real AppKit controls for the
// core widget set (Window, Container, Button, Label, TextInput, Checkbox,
// RadioButton) and the basic-control catalog (Slider, SpinBox, Separator,
// GroupBox, ProgressBar, TextArea, ComboBox, Tabs, Image, DatePicker,
// LinkLabel), the widget lifecycle operations, native event translation
// (button clicks, window close/resize via an Objective-C target/delegate
// bridge), the application menu bar, programmatic confirm dialogs (`NSAlert`),
// the OS clipboard (`NSPasteboard`), `SplitPane` (`NSSplitView`),
// `FileChooserDialog` (`NSOpenPanel`), `AlertDialog` (`NSAlert` by level), and
// `Canvas` (an `NGRSCanvasView` subclass that replays `CanvasScene`
// primitives in `drawRect:`). `VulkanCanvas` returns a structured
// `UnsupportedWidget` because macOS has no portable Vulkan equivalent.
//
// The shared accessibility metadata (CAP-001) is applied through the
// `NSAccessibility` selectors: `setAccessibilityLabel:` for the name,
// `setAccessibilityHelp:` for the description, and `setAccessibilityRole:`
// for the kinds where AppKit derives no honest role (`Container`, `Canvas`,
// `LinkLabel`); standard controls keep their class-derived role. The mapping
// is selector-sensitive, so `docs/backlog.md` B-207 tracks the live macOS
// smoke that captures the accessibility evidence in the macOS CI lane.
//
// The collection controls (ListView, TreeView, DataList, DataGrid) map to
// `NSTableView`/`NSOutlineView` inside an `NSScrollView`, driven by a
// runtime-declared `NGRSTableBridge` data source/delegate (B-200): the bridge
// answers `numberOfRowsInTableView:`/`tableView:objectValueForTableColumn:row:`
// for the flat kinds and `outlineView:numberOfChildrenOfItem:`/`child:ofItem:`
// for the tree, reports `SelectionChanged`/`MultiSelectionChanged` from
// `tableViewSelectionDidChange:` and `Activated` from the table's
// `doubleAction`, and implements the row drag/drop data-source methods over a
// custom pasteboard type. The table-view bridge is selector-sensitive and
// cannot be exercised from a non-macOS host, so the live macOS smoke is
// tracked in `docs/backlog.md` B-200. Frozen panes and cell-range selection
// have no plain `NSTableView` equivalent and fail with a typed
// `GuiError::UnsupportedCapability` instead of silently doing nothing;
// `VulkanCanvas` keeps its structured `UnsupportedWidget`.
//
// Coordinates: the shared model uses top-left coordinates, AppKit views use a
// bottom-left origin. Each widget keeps its desired top-left frame
// (`x, y, width, height`, relative to its parent); the backend converts it to
// an AppKit frame whenever the frame is applied. The canvas view overrides
// `isFlipped` so its own drawing space is top-left as well.
//
// All AppKit calls must run on the main thread.

#![allow(deprecated)] // The `cocoa` crate marks its AppKit bindings deprecated in favour of `objc2-app-kit`; migrating is a separate decision.
                      // Note: `objc` 0.2's `msg_send!` expansion also triggers the `unexpected_cfgs`
                      // lint (it checks `cfg(feature = "cargo-clippy")`); the warning is attributed
                      // to the macro definition, so it cannot be allowed from this module.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle,
    NSButton, NSControl, NSEventModifierFlags, NSMenu, NSMenuItem, NSPasteboard, NSTextField,
    NSView, NSWindow, NSWindowStyleMask,
};
use cocoa::base::{id, nil, BOOL, NO, YES};
use cocoa::foundation::{NSDate, NSPoint, NSRect, NSSize, NSString};
use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl, Encode, Encoding};

use crate::access::AccessibleRole;
use crate::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::menus::{MenuId, MenuItemId};
use crate::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use crate::ui::{Backend, VulkanCanvasHandle};
use crate::widgets::{
    AlertLevel, CanvasPrimitive, CanvasRect, Color, ContainerDirection, FileChooserMode, ImageFit,
    TreeItem, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};

/// `NSButtonType` values used by checkbox/radio buttons.
const NS_BUTTON_TYPE_SWITCH: u64 = 3;
const NS_BUTTON_TYPE_RADIO: u64 = 4;
/// `NSControlStateValue` values.
const NS_CONTROL_STATE_OFF: i64 = 0;
const NS_CONTROL_STATE_ON: i64 = 1;
/// Action-target kinds shared by the `NGRSActionTarget` ObjC class.
const ACTION_KIND_CLICKED: u64 = 0;
const ACTION_KIND_MENU_ITEM: u64 = 1;
const ACTION_KIND_LINK: u64 = 2;
const ACTION_KIND_FILE_CHOOSER: u64 = 3;
const ACTION_KIND_ALERT: u64 = 4;
/// `NSAlertFirstButtonReturn`: `NSAlert::runModal` answer for the first button.
const NS_ALERT_FIRST_BUTTON_RETURN: i64 = 1000;
/// `NSModalResponseOK`: `NSSavePanel`/`NSOpenPanel` answer for OK.
const NS_MODAL_RESPONSE_OK: i64 = 1;
/// `NSAlertStyle` values (warning, informational, critical).
const NS_ALERT_STYLE_WARNING: i64 = 0;
const NS_ALERT_STYLE_INFORMATIONAL: i64 = 1;
const NS_ALERT_STYLE_CRITICAL: i64 = 2;
/// `NSCompositingOperationSourceOver`, used when drawing canvas images.
const NS_COMPOSITING_OPERATION_SOURCE_OVER: i64 = 2;
/// Pasteboard type for plain UTF-8 text (`NSPasteboardTypeString`).
const PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";
/// Custom pasteboard type carrying one dragged row index per pasteboard item.
const ROW_PASTEBOARD_TYPE: &str = "rs.native-gui-rs.table-row";
/// `NSDragOperation` values used by the row drag/drop bridge.
const NS_DRAG_OPERATION_NONE: u64 = 0;
const NS_DRAG_OPERATION_MOVE: u64 = 16;
/// `NSTableViewGridStyleMask` solid horizontal + vertical grid lines.
const NS_TABLE_GRID_LINES: u64 = 3;
/// Default row height for the collection tables (AppKit's default is 17 pt).
const TABLE_ROW_HEIGHT: f64 = 22.0;

/// Desired frame in the library's top-left coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Frame {
    fn for_spec(spec: &WidgetSpec) -> Self {
        let (width, height) = spec.size.unwrap_or_else(|| default_size(spec.kind));
        let (x, y) = spec.position.unwrap_or_else(|| default_position(spec.kind));
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

fn default_size(kind: WidgetKind) -> (i32, i32) {
    match kind {
        WidgetKind::Window => (800, 600),
        WidgetKind::Container => (400, 300),
        WidgetKind::Button => (100, 32),
        WidgetKind::Label => (200, 20),
        WidgetKind::TextInput => (240, 24),
        WidgetKind::Checkbox | WidgetKind::RadioButton => (140, 24),
        WidgetKind::Slider => (240, 24),
        WidgetKind::SpinBox => (100, 24),
        WidgetKind::Separator => (200, 1),
        WidgetKind::GroupBox => (320, 200),
        WidgetKind::ProgressBar => (240, 20),
        WidgetKind::TextArea => (320, 160),
        WidgetKind::ComboBox => (240, 24),
        WidgetKind::Tabs => (400, 240),
        WidgetKind::Image => (200, 200),
        WidgetKind::DatePicker => (160, 24),
        WidgetKind::LinkLabel => (200, 20),
        WidgetKind::SplitPane => (400, 300),
        WidgetKind::ListView | WidgetKind::DataList => (240, 200),
        WidgetKind::TreeView => (240, 220),
        WidgetKind::DataGrid => (400, 200),
        WidgetKind::FileChooserDialog => (220, 36),
        WidgetKind::AlertDialog => (180, 40),
        WidgetKind::Canvas => (320, 240),
        _ => (200, 24),
    }
}

fn default_position(kind: WidgetKind) -> (i32, i32) {
    match kind {
        WidgetKind::Window => (100, 100),
        _ => (20, 20),
    }
}

/// Controls that AppKit can enable, disable, and font-style directly; a lane
/// mapping capability rather than a shared applicability row (B-387).
fn is_control(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Button
            | WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::Label
            | WidgetKind::TextInput
            | WidgetKind::Slider
            | WidgetKind::SpinBox
            | WidgetKind::ComboBox
            | WidgetKind::DatePicker
            | WidgetKind::Image
            | WidgetKind::FileChooserDialog
            | WidgetKind::AlertDialog
    )
}

/// Rejects `property` when `kind` is outside its shared applicability row
/// (B-387): the allowed-kind lists live in [`WidgetProperty`], never here.
fn ensure_property(kind: WidgetKind, property: WidgetProperty) -> GuiResult<()> {
    if property.supports(kind) {
        Ok(())
    } else {
        Err(GuiError::UnsupportedWidget(property.operation()))
    }
}

/// NSAccessibility role identifiers applied through `setAccessibilityRole:`.
///
/// The values are the strings behind AppKit's `NSAccessibilityRole`
/// constants (for example `NSAccessibilityButtonRole` == `"AXButton"`), kept
/// as literals so the mapping does not depend on the deprecated `cocoa`
/// crate exposing every constant. The live macOS smoke (`docs/backlog.md`
/// B-207) compares the role a view reports against this table.
fn ns_role_string(role: AccessibleRole) -> &'static str {
    match role {
        AccessibleRole::Window => "AXWindow",
        AccessibleRole::Container => "AXGroup",
        // AppKit dialogs/alerts are windows with dialog subroles; the shared
        // `FileChooserDialog`/`AlertDialog` widgets are trigger buttons on
        // macOS, so these entries document the window semantics only and are
        // never applied to a standard control.
        AccessibleRole::Dialog | AccessibleRole::Alert => "AXWindow",
        AccessibleRole::Label => "AXStaticText",
        AccessibleRole::Button => "AXButton",
        AccessibleRole::CheckBox => "AXCheckBox",
        AccessibleRole::RadioButton => "AXRadioButton",
        AccessibleRole::Slider => "AXSlider",
        AccessibleRole::SpinBox => "AXIncrementor",
        AccessibleRole::ProgressBar => "AXProgressIndicator",
        AccessibleRole::Separator => "AXSplitter",
        AccessibleRole::Group => "AXGroup",
        AccessibleRole::TabList => "AXTabGroup",
        AccessibleRole::Image => "AXImage",
        AccessibleRole::DatePicker => "AXDateTimeArea",
        AccessibleRole::Link => "AXLink",
        AccessibleRole::TextInput => "AXTextField",
        AccessibleRole::TextArea => "AXTextArea",
        AccessibleRole::ComboBox => "AXComboBox",
        AccessibleRole::List => "AXList",
        AccessibleRole::Tree => "AXOutline",
        AccessibleRole::Table => "AXTable",
        AccessibleRole::SplitPane => "AXSplitGroup",
        // AppKit has no toolbar accessibility element for a container view;
        // the roles below document the semantic the shared model reports.
        AccessibleRole::Toolbar => "AXToolbar",
        // Deliberately the same graphic role as `Image`, mirroring the Win32
        // MSAA mapping (`ROLE_SYSTEM_GRAPHIC` for both).
        AccessibleRole::Canvas => "AXImage",
    }
}

/// Role override applied to a view at creation, or `None` when AppKit's
/// class-derived role is the honest native mapping for that kind.
///
/// The CAP-001 design makes portably overriding derived roles a non-goal, so
/// only the kinds without an honest derived role are overridden: the plain
/// `NSView` container and the custom canvas view derive nothing, and the
/// borderless `NSButton` used for links would otherwise announce as a
/// button. `FileChooserDialog`/`AlertDialog` keep the derived button role
/// because the native object is a trigger, not the dialog.
fn role_override_for_kind(kind: WidgetKind) -> Option<&'static str> {
    match kind {
        WidgetKind::Container => Some(ns_role_string(AccessibleRole::Container)),
        WidgetKind::Canvas => Some(ns_role_string(AccessibleRole::Canvas)),
        WidgetKind::LinkLabel => Some(ns_role_string(AccessibleRole::Link)),
        _ => None,
    }
}

/// Applies the shared accessibility metadata (CAP-001) through the
/// `NSAccessibility` selectors: `setAccessibilityLabel:` for the name,
/// `setAccessibilityHelp:` for the description, and `setAccessibilityRole:`
/// where [`role_override_for_kind`] returns one.
unsafe fn apply_accessible_metadata(view: id, spec: &WidgetSpec) {
    if let Some(name) = &spec.accessibility.name {
        let value = make_nsstring(name);
        let _: () = msg_send![view, setAccessibilityLabel: value];
        release_object(value);
    }
    if let Some(description) = &spec.accessibility.description {
        let value = make_nsstring(description);
        let _: () = msg_send![view, setAccessibilityHelp: value];
        release_object(value);
    }
    if let Some(role) = role_override_for_kind(spec.kind) {
        let value = make_nsstring(role);
        let _: () = msg_send![view, setAccessibilityRole: value];
        release_object(value);
    }
    if spec.kind == WidgetKind::Canvas {
        // A leaf drawing surface: standard controls are accessibility
        // elements already, so the custom view opts in explicitly and the
        // applied label/role are actually exposed to VoiceOver.
        let _: () = msg_send![view, setAccessibilityElement: YES];
    }
}

thread_local! {
    /// Events pushed by Objective-C target/action and delegate callbacks.
    /// AppKit delivers callbacks on the main thread — the same thread that
    /// drives `poll_event`/`wait_event` — so a thread-local queue is the
    /// simplest safe bridge between Objective-C and the backend.
    static BRIDGED_EVENTS: RefCell<VecDeque<UiEvent>> = const { RefCell::new(VecDeque::new()) };
}

thread_local! {
    /// Target URLs for `LinkLabel` widgets, read by the action bridge when a
    /// link is clicked (`LinkActivated`).
    static LINK_URLS: RefCell<HashMap<u64, String>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// Latest `CanvasScene` per canvas widget id; `NGRSCanvasView` replays it
    /// in `drawRect:` and `set_canvas_scene` requests a redraw.
    static CANVAS_SCENES: RefCell<HashMap<u64, crate::CanvasScene>> =
        RefCell::new(HashMap::new());
    /// Latest raster surface per canvas widget id (PA-101a).
    static CANVAS_SURFACES: RefCell<HashMap<u64, crate::CanvasSurface>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Title (alert message) and severity per `AlertDialog` widget id; the
    /// action bridge reads it when the dialog button is activated.
    static ALERT_INFO: RefCell<HashMap<u64, (String, AlertLevel)>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Picker mode per `FileChooserDialog` widget id (PG-103); the action
    /// bridge reads it when the button is activated.
    static FILE_CHOOSER_MODES: RefCell<HashMap<u64, FileChooserMode>> =
        RefCell::new(HashMap::new());
}

fn push_bridged_event(event: UiEvent) {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().push_back(event));
}

fn drain_bridged_events() -> Vec<UiEvent> {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().drain(..).collect())
}

/// Action handler shared by button action targets and menu-item targets; the
/// target object's ivars carry `(kind, first_id, second_id)`.
extern "C" fn handle_action(this: &Object, _cmd: Sel, _sender: id) {
    unsafe {
        let kind: u64 = *this.get_ivar("ngrsKind");
        let first: u64 = *this.get_ivar("ngrsFirstId");
        let second: u64 = *this.get_ivar("ngrsSecondId");
        let event = match kind {
            ACTION_KIND_CLICKED => UiEvent::Clicked {
                widget_id: WidgetId(first),
            },
            ACTION_KIND_MENU_ITEM => UiEvent::MenuItemSelected {
                menu_id: MenuId(first),
                item_id: MenuItemId(second),
            },
            ACTION_KIND_LINK => match LINK_URLS.with(|urls| urls.borrow().get(&first).cloned()) {
                Some(url) => UiEvent::LinkActivated {
                    widget_id: WidgetId(first),
                    url,
                },
                None => return,
            },
            ACTION_KIND_FILE_CHOOSER => {
                let mode = FILE_CHOOSER_MODES
                    .with(|modes| modes.borrow().get(&first).copied())
                    .unwrap_or_default();
                UiEvent::SelectionChanged {
                    widget_id: WidgetId(first),
                    selected: run_open_panel(mode),
                    index: None,
                }
            }
            ACTION_KIND_ALERT => {
                show_alert_dialog_for(WidgetId(first));
                // Modal, matching the Win32 alert-button behaviour: the
                // activation itself produces no `UiEvent`.
                return;
            }
            _ => return,
        };
        push_bridged_event(event);
    }
}

/// Double-click handler for clickable images (PG-101): `NSClickGestureRecognizer`
/// instances wired to this selector report `Activated`, keeping the
/// click-then-activate order the GTK lane produces.
extern "C" fn handle_image_activated(this: &Object, _cmd: Sel, _sender: id) {
    let first: u64 = unsafe { *this.get_ivar("ngrsFirstId") };
    push_bridged_event(UiEvent::Activated {
        widget_id: WidgetId(first),
        index: None,
    });
}

extern "C" fn handle_window_will_close(this: &Object, _cmd: Sel, _notification: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        push_bridged_event(UiEvent::WindowClosed {
            widget_id: WidgetId(widget_id),
        });
    }
}

extern "C" fn handle_window_did_resize(this: &Object, _cmd: Sel, notification: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let window: id = msg_send![notification, object];
        if window == nil {
            return;
        }
        let content_view: id = msg_send![window, contentView];
        if content_view == nil {
            return;
        }
        let bounds: NSRect = msg_send![content_view, frame];
        push_bridged_event(UiEvent::WindowResized {
            widget_id: WidgetId(widget_id),
            width: bounds.size.width as i32,
            height: bounds.size.height as i32,
        });
    }
}

/// Returns the process-wide action target class, registering it on first use.
fn action_target_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSActionTarget") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSActionTarget", class!(NSObject))
        .expect("NGRSActionTarget class registration");
    decl.add_ivar::<u64>("ngrsKind");
    decl.add_ivar::<u64>("ngrsFirstId");
    decl.add_ivar::<u64>("ngrsSecondId");
    unsafe {
        decl.add_method(
            sel!(ngrsHandleAction:),
            handle_action as extern "C" fn(&Object, Sel, id),
        );
        decl.add_method(
            sel!(ngrsHandleImageActivated:),
            handle_image_activated as extern "C" fn(&Object, Sel, id),
        );
    }
    decl.register()
}

/// Returns the process-wide window delegate class, registering it on first use.
fn window_delegate_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSWindowDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSWindowDelegate", class!(NSObject))
        .expect("NGRSWindowDelegate class registration");
    decl.add_ivar::<u64>("ngrsWidgetId");
    unsafe {
        decl.add_method(
            sel!(windowWillClose:),
            handle_window_will_close as extern "C" fn(&Object, Sel, id),
        );
        decl.add_method(
            sel!(windowDidResize:),
            handle_window_did_resize as extern "C" fn(&Object, Sel, id),
        );
    }
    decl.register()
}

/// Returns the process-wide appearance observer class, registering it on
/// first use (CAP-004c).
fn appearance_observer_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSAppearanceObserver") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSAppearanceObserver", class!(NSObject))
        .expect("NGRSAppearanceObserver class registration");
    unsafe {
        decl.add_method(
            sel!(ngrsAppearanceChanged:),
            handle_appearance_change as extern "C" fn(&Object, Sel, id),
        );
    }
    decl.register()
}

/// `AppleInterfaceThemeChangedNotification` handler: the notification carries
/// no payload, so the current effective appearance is resolved and reported
/// as [`UiEvent::ThemeChanged`].
extern "C" fn handle_appearance_change(_this: &Object, _cmd: Sel, _notification: id) {
    unsafe {
        if let Some(mode) = effective_theme_mode(NSApp()) {
            push_bridged_event(UiEvent::ThemeChanged { mode });
        }
    }
}

/// Resolves the app's `effectiveAppearance` into a light/dark mode
/// (CAP-004c); `None` when AppKit reports no appearance (for example before
/// the app is fully initialized).
unsafe fn effective_theme_mode(app: id) -> Option<ThemeMode> {
    let appearance: id = msg_send![app, effectiveAppearance];
    if appearance == nil {
        return None;
    }
    let name: id = msg_send![appearance, name];
    let dark_name = make_nsstring("NSAppearanceNameDarkAqua");
    let is_dark: BOOL = msg_send![name, isEqualToString: dark_name];
    release_object(dark_name);
    Some(if is_dark == YES {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    })
}

/// Creates an action-target instance carrying `(kind, first, second)`.
unsafe fn make_action_target(kind: u64, first: u64, second: u64) -> id {
    let target: id = msg_send![action_target_class(), new];
    (*target).set_ivar("ngrsKind", kind);
    (*target).set_ivar("ngrsFirstId", first);
    (*target).set_ivar("ngrsSecondId", second);
    target
}

/// Creates a window delegate instance bound to `widget_id`.
unsafe fn make_window_delegate(widget_id: WidgetId) -> id {
    let delegate: id = msg_send![window_delegate_class(), new];
    (*delegate).set_ivar("ngrsWidgetId", widget_id.0);
    delegate
}

/// `NSRect` as seen by the canvas `drawRect:` override. The upstream geometry
/// types do not implement `objc::Encode`, so a transparent wrapper carries the
/// modern `CGRect` encoding; layout and ABI match `NSRect` exactly.
#[repr(transparent)]
#[derive(Clone, Copy)]
#[allow(dead_code)] // The dirty rect is provided by AppKit; its value is unused.
struct CanvasDirtyRect(NSRect);

unsafe impl Encode for CanvasDirtyRect {
    fn encode() -> Encoding {
        // NSRect is CGRect on 64-bit macOS: origin and size of doubles.
        unsafe { Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
    }
}

/// Converts a shared-model canvas rectangle into an `NSRect`. The canvas view
/// is flipped, so no coordinate translation is needed.
fn canvas_rect(rect: CanvasRect) -> NSRect {
    NSRect::new(
        NSPoint::new(rect.x as f64, rect.y as f64),
        NSSize::new(rect.width as f64, rect.height as f64),
    )
}

/// Creates an `NSColor` for a shared-model RGB color (autoreleased).
unsafe fn make_ns_color(color: Color) -> id {
    msg_send![
        class!(NSColor),
        colorWithCalibratedRed: f64::from(color.r) / 255.0
        green: f64::from(color.g) / 255.0
        blue: f64::from(color.b) / 255.0
        alpha: 1.0f64
    ]
}

/// Widget kinds whose AppKit view exposes `setTextColor:`/`setFont:` for the
/// theme (CAP-004b).
fn theme_text_kind(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Label | WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::ComboBox
    )
}

/// Applies a background color through the view's backing layer (AppKit views
/// have no background color of their own); shared by `set_background_color`
/// and theme overrides.
unsafe fn apply_view_background(view: id, color: Color) -> GuiResult<()> {
    let _: () = msg_send![view, setWantsLayer: YES];
    let layer: id = msg_send![view, layer];
    if layer == nil {
        return Err(GuiError::Backend(
            "macOS backend: the view has no backing layer".to_owned(),
        ));
    }
    let ns_color = make_ns_color(color);
    let cg_color: id = msg_send![ns_color, CGColor];
    let _: () = msg_send![layer, setBackgroundColor: cg_color];
    Ok(())
}

/// Restores the default transparent layer background after
/// `clear_theme_overrides`.
unsafe fn clear_view_background(view: id) {
    let layer: id = msg_send![view, layer];
    if layer != nil {
        let clear: id = msg_send![class!(NSColor), clearColor];
        let cg_color: id = msg_send![clear, CGColor];
        let _: () = msg_send![layer, setBackgroundColor: cg_color];
    }
}

/// Applies a system font size to an AppKit control/text view.
unsafe fn apply_control_font(view: id, point_size: f32) {
    let font: id = msg_send![class!(NSFont), systemFontOfSize: f64::from(point_size)];
    let _: () = msg_send![view, setFont: font];
}

/// Restores the default control font after `clear_theme_overrides`.
unsafe fn reset_control_font(view: id) {
    let size: f64 = msg_send![class!(NSFont), systemFontSize];
    let font: id = msg_send![class!(NSFont), systemFontOfSize: size];
    let _: () = msg_send![view, setFont: font];
}

/// Applies the Aqua/Dark Aqua app appearance that switches AppKit's own
/// control rendering (CAP-004b).
unsafe fn apply_app_appearance(app: id, mode: ThemeMode) {
    let name = match mode {
        ThemeMode::Dark => "NSAppearanceNameDarkAqua",
        ThemeMode::Light => "NSAppearanceNameAqua",
    };
    let ns_name = make_nsstring(name);
    let appearance: id = msg_send![class!(NSAppearance), appearanceNamed: ns_name];
    release_object(ns_name);
    if appearance != nil {
        let _: () = msg_send![app, setAppearance: appearance];
    }
}

/// Sets the current fill or stroke color for canvas drawing.
unsafe fn apply_ns_color(color: Color, for_stroke: bool) {
    let ns_color = make_ns_color(color);
    if for_stroke {
        let _: () = msg_send![ns_color, setStroke];
    } else {
        let _: () = msg_send![ns_color, setFill];
    }
}

/// Draws a `CanvasSurface` at the view origin (PA-101a). The bitmap rep is
/// filled with premultiplied RGB (AppKit requirement); alpha is preserved.
unsafe fn draw_canvas_surface(surface: &crate::CanvasSurface) {
    let width = surface.width() as isize;
    let height = surface.height() as isize;
    let bytes_per_row = width * 4;
    let space = make_nsstring("NSDeviceRGBColorSpace");
    let rep: id = msg_send![class!(NSBitmapImageRep), alloc];
    let rep: id = msg_send![
        rep,
        initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>()
        pixelsWide: width
        pixelsHigh: height
        bitsPerSample: 8isize
        samplesPerPixel: 4isize
        hasAlpha: YES
        isPlanar: NO
        colorSpaceName: space
        bytesPerRow: bytes_per_row
        bitsPerPixel: 32isize
    ];
    release_object(space);
    if rep == nil {
        return;
    }
    let data: *mut u8 = msg_send![rep, bitmapData];
    if !data.is_null() {
        // `as_chunks::<4>()` instead of `chunks_exact(4)` (clippy 1.98:
        // `chunks_exact_to_as_chunks`); the trailing remainder is unused,
        // exactly like `chunks_exact`.
        for (index, pixel) in surface.pixels().as_chunks::<4>().0.iter().enumerate() {
            let alpha = u32::from(pixel[3]);
            let blend = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
            let offset = index * 4;
            std::ptr::write(data.add(offset), blend(pixel[0]));
            std::ptr::write(data.add(offset + 1), blend(pixel[1]));
            std::ptr::write(data.add(offset + 2), blend(pixel[2]));
            std::ptr::write(data.add(offset + 3), pixel[3]);
        }
    }
    let image: id = msg_send![class!(NSImage), alloc];
    let image: id = msg_send![image, initWithSize: NSSize::new(width as f64, height as f64)];
    if image == nil {
        release_object(rep);
        return;
    }
    let _: () = msg_send![image, addRepresentation: rep];
    let destination = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width as f64, height as f64),
    );
    let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
    let _: () = msg_send![
        image,
        drawInRect: destination
        fromRect: zero
        operation: NS_COMPOSITING_OPERATION_SOURCE_OVER
        fraction: 1.0f64
    ];
    release_object(image);
    release_object(rep);
}

/// Replays a canvas scene into the current graphics context (called from the
/// flipped canvas view's `drawRect:`).
unsafe fn draw_canvas_scene(scene: &crate::CanvasScene, paint_background: bool) {
    // Explicit white background keeps the canvas visually consistent with the
    // other backends; skipped when a raster surface already painted it.
    if paint_background {
        let white: id = msg_send![class!(NSColor), whiteColor];
        let _: () = msg_send![white, setFill];
        let bounds = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(scene.logical_width as f64, scene.logical_height as f64),
        );
        let _: () = msg_send![class!(NSBezierPath), fillRect: bounds];
    }

    for primitive in &scene.primitives {
        match primitive {
            CanvasPrimitive::Rect {
                rect,
                fill,
                stroke,
                stroke_width,
            } => {
                let ns_rect = canvas_rect(*rect);
                if let Some(fill) = fill {
                    apply_ns_color(*fill, false);
                    let _: () = msg_send![class!(NSBezierPath), fillRect: ns_rect];
                }
                if let Some(stroke) = stroke {
                    apply_ns_color(*stroke, true);
                    let path: id = msg_send![class!(NSBezierPath), bezierPathWithRect: ns_rect];
                    let _: () = msg_send![path, setLineWidth: f64::from((*stroke_width).max(1))];
                    let _: () = msg_send![path, stroke];
                }
            }
            CanvasPrimitive::Line {
                from,
                to,
                color,
                width,
            } => {
                apply_ns_color(*color, true);
                let path: id = msg_send![class!(NSBezierPath), bezierPath];
                let _: () =
                    msg_send![path, moveToPoint: NSPoint::new(from.0 as f64, from.1 as f64)];
                let _: () = msg_send![path, lineToPoint: NSPoint::new(to.0 as f64, to.1 as f64)];
                let _: () = msg_send![path, setLineWidth: f64::from((*width).max(1))];
                let _: () = msg_send![path, stroke];
            }
            CanvasPrimitive::Text {
                pos,
                text,
                color,
                size,
            } => {
                let value = make_nsstring(text);
                let font: id =
                    msg_send![class!(NSFont), systemFontOfSize: f64::from((*size).max(1))];
                let attributes: id = msg_send![class!(NSMutableDictionary), dictionary];
                // The runtime values of the attribute names are stable
                // (`"NSFont"` and `"NSColor"`), avoiding extra bindings.
                let key_font = make_nsstring("NSFont");
                let key_color = make_nsstring("NSColor");
                let ns_color = make_ns_color(*color);
                let _: () = msg_send![attributes, setObject: font forKey: key_font];
                let _: () = msg_send![attributes, setObject: ns_color forKey: key_color];
                let _: () = msg_send![
                    value,
                    drawAtPoint: NSPoint::new(pos.0 as f64, pos.1 as f64)
                    withAttributes: attributes
                ];
                release_object(value);
                release_object(key_font);
                release_object(key_color);
            }
            CanvasPrimitive::Image { rect, source } => {
                let path = make_nsstring(source);
                let image: id = msg_send![class!(NSImage), alloc];
                let image: id = msg_send![image, initWithContentsOfFile: path];
                release_object(path);
                if image != nil {
                    let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
                    let _: () = msg_send![
                        image,
                        drawInRect: canvas_rect(*rect)
                        fromRect: zero
                        operation: NS_COMPOSITING_OPERATION_SOURCE_OVER
                        fraction: 1.0f64
                    ];
                    release_object(image);
                }
            }
        }
    }
}

/// Runs an `NSOpenPanel` for the widget's mode (PG-103); returns the chosen
/// path (`None` on cancel).
unsafe fn run_open_panel(mode: FileChooserMode) -> Option<String> {
    let panel: id = msg_send![class!(NSOpenPanel), alloc];
    let panel: id = msg_send![panel, init];
    if panel == nil {
        return None;
    }
    let (choose_files, choose_directories) = match mode {
        FileChooserMode::OpenFile => (YES, NO),
        FileChooserMode::PickFolder => (NO, YES),
    };
    let _: () = msg_send![panel, setCanChooseFiles: choose_files];
    let _: () = msg_send![panel, setCanChooseDirectories: choose_directories];
    let _: () = msg_send![panel, setAllowsMultipleSelection: NO];
    let response: i64 = msg_send![panel, runModal];
    let mut selected = None;
    if response == NS_MODAL_RESPONSE_OK {
        let url: id = msg_send![panel, URL];
        if url != nil {
            let path: id = msg_send![url, path];
            if path != nil {
                let utf8: *const std::os::raw::c_char = msg_send![path, UTF8String];
                if !utf8.is_null() {
                    selected = Some(
                        std::ffi::CStr::from_ptr(utf8)
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
    }
    let _: () = msg_send![panel, release];
    selected
}

/// Shows the `AlertDialog` message registered for `widget_id` as an app-modal
/// `NSAlert`, mirroring the Win32 `MessageBoxW` implementation.
unsafe fn show_alert_dialog_for(widget_id: WidgetId) {
    let info = ALERT_INFO.with(|map| map.borrow().get(&widget_id.0).cloned());
    let (message, level) = info.unwrap_or_else(|| (String::new(), AlertLevel::Info));
    let alert: id = msg_send![class!(NSAlert), alloc];
    let alert: id = msg_send![alert, init];
    if alert == nil {
        return;
    }
    let style = match level {
        AlertLevel::Info => NS_ALERT_STYLE_INFORMATIONAL,
        AlertLevel::Warning => NS_ALERT_STYLE_WARNING,
        AlertLevel::Error => NS_ALERT_STYLE_CRITICAL,
    };
    let _: () = msg_send![alert, setAlertStyle: style];
    let message_text = make_nsstring(&message);
    let ok = make_nsstring("OK");
    let _: () = msg_send![alert, setMessageText: message_text];
    let _: id = msg_send![alert, addButtonWithTitle: ok];
    let _: i64 = msg_send![alert, runModal];
    let _: () = msg_send![alert, release];
    release_object(message_text);
    release_object(ok);
}

/// Draws the owning widget's scene; registered as `drawRect:` on
/// `NGRSCanvasView`.
extern "C" fn draw_canvas_rect(this: &Object, _cmd: Sel, _dirty: CanvasDirtyRect) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let surface = CANVAS_SURFACES.with(|surfaces| surfaces.borrow().get(&widget_id).cloned());
        let scene = CANVAS_SCENES.with(|scenes| scenes.borrow().get(&widget_id).cloned());
        // White background, then the raster surface, then scene primitives.
        let white: id = msg_send![class!(NSColor), whiteColor];
        let _: () = msg_send![white, setFill];
        let bounds: NSRect = msg_send![this, bounds];
        let _: () = msg_send![class!(NSBezierPath), fillRect: bounds];
        if let Some(surface) = surface {
            draw_canvas_surface(&surface);
        }
        if let Some(scene) = scene {
            draw_canvas_scene(&scene, false);
        }
    }
}

/// Reports a top-left origin for the canvas view so scene coordinates apply
/// directly.
extern "C" fn canvas_is_flipped(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}

/// Reports that the canvas can take keyboard focus: `keyDown:`/`keyUp:`
/// (CAP-002c) need the view to be a valid first responder, and B-224's
/// `Backend::set_focus` checks `acceptsFirstResponder` before
/// `makeFirstResponder:`.
extern "C" fn canvas_accepts_first_responder(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}

/// Reads an `NSString` into a Rust string (empty when the object is nil).
unsafe fn nsstring_to_string(value: id) -> String {
    if value == nil {
        return String::new();
    }
    let utf8: *const std::os::raw::c_char = msg_send![value, UTF8String];
    if utf8.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(utf8)
        .to_string_lossy()
        .into_owned()
}

/// Reads the portable ctrl/shift/alt triple from an `NSEvent`. AppKit's
/// Command key plays the "command" role in shortcuts, so it maps to `ctrl`.
unsafe fn event_modifiers(event: id) -> (bool, bool, bool) {
    let flags: NSEventModifierFlags = msg_send![event, modifierFlags];
    (
        flags.contains(NSEventModifierFlags::NSCommandKeyMask),
        flags.contains(NSEventModifierFlags::NSShiftKeyMask),
        flags.contains(NSEventModifierFlags::NSAlternateKeyMask),
    )
}

/// Reports a canvas stroke through the shared keyboard contract (B-225):
/// `KeyDown` first, then the layout-committed text as `Char` when the stroke
/// produced any, matching the Win32 lane's ordering. Menu key equivalents are
/// claimed by AppKit before `keyDown:` runs, so accelerator strokes never
/// reach this handler; IME composition on Cocoa lands with the
/// `NSTextInputClient` bridge (B-155), so the canvas reports no
/// `CompositionChanged` yet.
extern "C" fn canvas_key_down(this: &Object, _cmd: Sel, event: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let characters: id = msg_send![event, characters];
        let text = nsstring_to_string(characters);
        let key_name: id = msg_send![event, charactersIgnoringModifiers];
        let (ctrl, shift, alt) = event_modifiers(event);
        push_bridged_event(UiEvent::KeyDown {
            widget_id: WidgetId(widget_id),
            key: nsstring_to_string(key_name),
            ctrl,
            shift,
            alt,
        });
        if !text.is_empty() && !text.chars().all(char::is_control) {
            push_bridged_event(UiEvent::Char {
                widget_id: WidgetId(widget_id),
                text,
            });
        }
    }
}

/// Reports the release of a canvas stroke as `KeyUp` (B-225).
extern "C" fn canvas_key_up(this: &Object, _cmd: Sel, event: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let key_name: id = msg_send![event, charactersIgnoringModifiers];
        let (ctrl, shift, alt) = event_modifiers(event);
        push_bridged_event(UiEvent::KeyUp {
            widget_id: WidgetId(widget_id),
            key: nsstring_to_string(key_name),
            ctrl,
            shift,
            alt,
        });
    }
}

/// `NSPoint` as seen by the drag delegate methods. The upstream geometry type
/// does not implement `objc::Encode`, so a transparent wrapper carries the
/// modern `CGPoint` encoding; layout and ABI match `NSPoint` exactly.
#[repr(transparent)]
#[derive(Clone, Copy)]
#[allow(dead_code)] // The drag point is provided by AppKit; its value is unused.
struct BridgePoint(NSPoint);

unsafe impl Encode for BridgePoint {
    fn encode() -> Encoding {
        // NSPoint is CGPoint on 64-bit macOS: two doubles.
        unsafe { Encoding::from_str("{CGPoint=dd}") }
    }
}

/// Returns the process-wide canvas view class, registering it on first use.
fn canvas_view_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSCanvasView") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSCanvasView", class!(NSView))
        .expect("NGRSCanvasView class registration");
    decl.add_ivar::<u64>("ngrsWidgetId");
    unsafe {
        decl.add_method(
            sel!(drawRect:),
            draw_canvas_rect as extern "C" fn(&Object, Sel, CanvasDirtyRect),
        );
        decl.add_method(
            sel!(isFlipped),
            canvas_is_flipped as extern "C" fn(&Object, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(acceptsFirstResponder),
            canvas_accepts_first_responder as extern "C" fn(&Object, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(keyDown:),
            canvas_key_down as extern "C" fn(&Object, Sel, id),
        );
        decl.add_method(
            sel!(keyUp:),
            canvas_key_up as extern "C" fn(&Object, Sel, id),
        );
    }
    decl.register()
}

/// Returns the process-wide clickable image view class (PG-101), registering
/// it on first use. Subclassing `NSImageView` gives the tile a first-responder
/// and `keyDown:` story so a focused tile activates with Return/Space;
/// pointer clicks arrive through `NSClickGestureRecognizer` targets wired in
/// `wire_events`.
fn image_view_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSImageView") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSImageView", class!(NSImageView))
        .expect("NGRSImageView class registration");
    decl.add_ivar::<u64>("ngrsWidgetId");
    unsafe {
        decl.add_method(
            sel!(acceptsFirstResponder),
            image_accepts_first_responder as extern "C" fn(&Object, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(keyDown:),
            image_key_down as extern "C" fn(&Object, Sel, id),
        );
    }
    decl.register()
}

/// Accepts keyboard focus exactly when `Backend::set_focusable` cleared
/// `NSControl.refusesFirstResponder`, so the CAP-002 opt-in stays honest.
extern "C" fn image_accepts_first_responder(this: &Object, _cmd: Sel) -> BOOL {
    unsafe {
        let refuses: BOOL = msg_send![this, refusesFirstResponder];
        if refuses == NO {
            YES
        } else {
            NO
        }
    }
}

/// Reports Return/Space on a focused image as `Activated` (PG-101); other
/// strokes are ignored, matching the Win32/GTK first cut.
extern "C" fn image_key_down(this: &Object, _cmd: Sel, event: id) {
    unsafe {
        let characters: id = msg_send![event, characters];
        let text = nsstring_to_string(characters);
        if text == "\r" || text == " " {
            let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
            push_bridged_event(UiEvent::Activated {
                widget_id: WidgetId(widget_id),
                index: None,
            });
        }
    }
}

// ---------------------------------------------------------------------------
// Collection bridge (B-200): ListView / DataList / DataGrid / TreeView
// ---------------------------------------------------------------------------

/// Row payload behind a collection widget. `List` backs `ListView`/`DataList`,
/// `Grid` backs `DataGrid` (string rows or a virtual `DataGridModel`), and
/// `Tree` is the flattened node table behind the `TreeView` outline view.
enum CollectionRows {
    List(Vec<String>),
    Grid {
        rows: Vec<Vec<String>>,
        model: Option<Box<dyn crate::widgets::DataGridModel>>,
    },
    Tree {
        /// Label per node, indexed by node (not by display row).
        labels: Vec<String>,
        /// Child node indices per node.
        children: Vec<Vec<usize>>,
        /// Root node indices, in order.
        roots: Vec<usize>,
    },
}

impl CollectionRows {
    /// Number of display rows (for a virtual grid, the model's row count).
    fn row_count(&self) -> usize {
        match self {
            Self::List(rows) => rows.len(),
            Self::Grid { rows, model } => {
                model.as_ref().map_or(rows.len(), |model| model.row_count())
            }
            Self::Tree { labels, .. } => labels.len(),
        }
    }

    /// Cell text at `(row, col)`; missing cells read as empty strings.
    fn cell(&self, row: usize, col: usize) -> String {
        match self {
            Self::List(rows) => rows.get(row).cloned().unwrap_or_default(),
            Self::Grid { rows, model } => match model {
                Some(model) => model.value_at(row, col),
                None => rows
                    .get(row)
                    .and_then(|row| row.get(col))
                    .cloned()
                    .unwrap_or_default(),
            },
            Self::Tree { labels, .. } => {
                if col == 0 {
                    labels.get(row).cloned().unwrap_or_default()
                } else {
                    String::new()
                }
            }
        }
    }

    /// Number of columns the table needs (the widest grid row, at least one).
    fn column_count(&self) -> usize {
        match self {
            Self::List(_) | Self::Tree { .. } => 1,
            Self::Grid { rows, model } => match model {
                Some(model) => model.col_count().max(1),
                None => rows.iter().map(Vec::len).max().unwrap_or(1).max(1),
            },
        }
    }
}

/// Native table state for one collection widget. The table view is owned by
/// the enclosing scroll view, so it is only tracked here while the widget
/// exists; the `NSNumber` node identities below are owned by this entry.
struct CollectionEntry {
    view: id,
    rows: CollectionRows,
    /// Retained `NSNumber` identities handed to the outline view (one per
    /// node); released when the tree model is replaced or the widget removed.
    identities: Vec<id>,
    /// Per-row height overrides (`set_data_grid_row_height`).
    row_heights: HashMap<usize, i32>,
    /// Per-column width overrides (`set_data_grid_col_width`).
    col_widths: HashMap<usize, i32>,
    /// Frozen leading rows (`set_data_grid_frozen_panes`; `NSTableView` keeps
    /// them visible by floating them as group rows).
    frozen_rows: usize,
    drag_source: bool,
    drag_target: bool,
}

impl CollectionEntry {
    fn new(view: id, rows: CollectionRows) -> Self {
        Self {
            view,
            rows,
            identities: Vec::new(),
            row_heights: HashMap::new(),
            col_widths: HashMap::new(),
            frozen_rows: 0,
            drag_source: false,
            drag_target: false,
        }
    }

    /// Replaces the tree model and rebuilds (and retains) the per-node
    /// `NSNumber` identities the outline view hands back to the data source.
    fn set_tree_model(&mut self, items: &[TreeItem]) {
        let (labels, children, roots) = flatten_tree(items);
        unsafe {
            for identity in self.identities.drain(..) {
                release_object(identity);
            }
            self.identities = (0..labels.len())
                .map(|index| {
                    let number: id =
                        msg_send![class!(NSNumber), numberWithUnsignedLongLong: index as u64];
                    let _: id = msg_send![number, retain];
                    number
                })
                .collect();
        }
        self.rows = CollectionRows::Tree {
            labels,
            children,
            roots,
        };
    }

    /// Releases the retained node identities.
    fn release_identities(&mut self) {
        unsafe {
            for identity in self.identities.drain(..) {
                release_object(identity);
            }
        }
    }
}

thread_local! {
    /// Native collection state (row model, per-row/column overrides, drag
    /// flags) per widget id (B-200).
    static COLLECTIONS: RefCell<HashMap<u64, CollectionEntry>> = RefCell::new(HashMap::new());
}

/// Runs `f` against the collection entry of `widget_id`.
fn with_collection<R>(widget_id: WidgetId, f: impl FnOnce(&mut CollectionEntry) -> R) -> Option<R> {
    COLLECTIONS.with(|collections| collections.borrow_mut().get_mut(&widget_id.0).map(f))
}

/// The `NSTableView`/`NSOutlineView` behind a collection widget.
fn collection_view(widget_id: WidgetId) -> Option<id> {
    COLLECTIONS.with(|collections| {
        collections
            .borrow()
            .get(&widget_id.0)
            .map(|entry| entry.view)
    })
}

/// Node index carried by an outline-view `NSNumber` item.
fn nsnumber_index(item: id) -> Option<usize> {
    if item == nil {
        return None;
    }
    unsafe {
        let value: u64 = msg_send![item, unsignedLongLongValue];
        Some(value as usize)
    }
}

/// Flattens a `TreeItem` forest depth-first into node labels, child links, and
/// root indices (node order, not display order).
fn flatten_tree(items: &[TreeItem]) -> (Vec<String>, Vec<Vec<usize>>, Vec<usize>) {
    fn visit(
        item: &TreeItem,
        labels: &mut Vec<String>,
        children: &mut Vec<Vec<usize>>,
        parent: Option<usize>,
    ) -> usize {
        let index = labels.len();
        labels.push(item.label.clone());
        children.push(Vec::new());
        if let Some(parent) = parent {
            children[parent].push(index);
        }
        for child in &item.children {
            visit(child, labels, children, Some(index));
        }
        index
    }

    let mut labels = Vec::new();
    let mut children = Vec::new();
    let mut roots = Vec::new();
    for item in items {
        roots.push(visit(item, &mut labels, &mut children, None));
    }
    (labels, children, roots)
}

/// Initial rows for `ListView`/`DataList`: the spec items, or the spec text
/// split into lines when no items were set (GTK parity).
fn initial_list_rows(spec: &WidgetSpec) -> Vec<String> {
    if !spec.data_list_items.is_empty() {
        return spec.data_list_items.clone();
    }
    spec.text
        .iter()
        .flat_map(|text| text.lines().map(str::trim))
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

/// `NSTableColumn` identifier for column `col` (`col0`, `col1`, ...).
fn column_identifier(col: usize) -> String {
    format!("col{col}")
}

/// Column index from an `NSTableColumn` identifier.
fn column_index(column: id) -> usize {
    if column == nil {
        return 0;
    }
    unsafe {
        let identifier: id = msg_send![column, identifier];
        nsstring_to_string(identifier)
            .strip_prefix("col")
            .and_then(|index| index.parse().ok())
            .unwrap_or(0)
    }
}

/// Creates an autoreleased `NSMutableIndexSet` from row indices.
unsafe fn make_index_set(indices: &[usize]) -> id {
    let set: id = msg_send![class!(NSMutableIndexSet), indexSet];
    for index in indices {
        let _: () = msg_send![set, addIndex: *index];
    }
    set
}

/// Reads all indices from an `NSIndexSet`.
unsafe fn index_set_values(indexes: id) -> Vec<usize> {
    let mut values = Vec::new();
    if indexes == nil {
        return values;
    }
    let count: u64 = msg_send![indexes, count];
    let mut current: u64 = msg_send![indexes, firstIndex];
    while current != u64::MAX {
        values.push(current as usize);
        if values.len() as u64 >= count {
            break;
        }
        current = msg_send![indexes, indexGreaterThanIndex: current];
    }
    values
}

/// Teaches the table to accept the row pasteboard type.
unsafe fn register_row_drag_type(table: id) {
    let type_string = make_nsstring(ROW_PASTEBOARD_TYPE);
    let types: id = msg_send![class!(NSArray), arrayWithObject: type_string];
    release_object(type_string);
    let _: () = msg_send![table, registerForDraggedTypes: types];
}

/// Row indices carried by a dragging pasteboard (one item per dragged row).
unsafe fn pasteboard_row_indices(info: id) -> Vec<usize> {
    let pasteboard: id = msg_send![info, draggingPasteboard];
    if pasteboard == nil {
        return Vec::new();
    }
    let type_string = make_nsstring(ROW_PASTEBOARD_TYPE);
    let items: id = msg_send![pasteboard, pasteboardItems];
    let mut indices = Vec::new();
    if items != nil {
        let count: u64 = msg_send![items, count];
        for position in 0..count {
            let item: id = msg_send![items, objectAtIndex: position];
            let value: id = msg_send![item, stringForType: type_string];
            if value == nil {
                continue;
            }
            if let Ok(index) = nsstring_to_string(value).trim().parse::<usize>() {
                indices.push(index);
            }
        }
    }
    release_object(type_string);
    indices
}

/// Whether the widget accepts the row drag/drop payload currently being
/// dragged onto it.
unsafe fn drag_target_accepts(widget_id: u64, info: id) -> bool {
    let enabled = COLLECTIONS.with(|collections| {
        collections
            .borrow()
            .get(&widget_id)
            .is_some_and(|entry| entry.drag_target)
    });
    if !enabled {
        return false;
    }
    let pasteboard: id = msg_send![info, draggingPasteboard];
    if pasteboard == nil {
        return false;
    }
    let type_string = make_nsstring(ROW_PASTEBOARD_TYPE);
    let value: id = msg_send![pasteboard, stringForType: type_string];
    release_object(type_string);
    value != nil
}

/// Removes and re-adds one `NSTableColumn` per grid column (the column count
/// can change with the model), applying the stored per-column widths, then
/// reloads the row data. Cell-based tables read their values through
/// `tableView:objectValueForTableColumn:row:`, so each column needs a data
/// cell to render.
unsafe fn refresh_columns(widget_id: WidgetId, table: id) {
    let (count, widths) = COLLECTIONS.with(|collections| {
        let collections = collections.borrow();
        let Some(entry) = collections.get(&widget_id.0) else {
            return (1, HashMap::new());
        };
        (entry.rows.column_count(), entry.col_widths.clone())
    });

    let existing: id = msg_send![table, tableColumns];
    let existing_count = if existing == nil {
        0
    } else {
        let count: u64 = msg_send![existing, count];
        count as usize
    };
    // Rebuild only when the column count changed, so user-resized widths and
    // the columns' data cells survive frequent row refreshes.
    if existing_count != count {
        for position in 0..existing_count {
            let column: id = msg_send![existing, objectAtIndex: position];
            let _: () = msg_send![table, removeTableColumn: column];
        }

        for col in 0..count {
            let identifier = make_nsstring(&column_identifier(col));
            let column: id = msg_send![class!(NSTableColumn), alloc];
            let column: id = msg_send![column, initWithIdentifier: identifier];
            release_object(identifier);
            let cell: id = msg_send![class!(NSTextFieldCell), new];
            let _: () = msg_send![cell, setEditable: NO];
            let _: () = msg_send![column, setDataCell: cell];
            release_object(cell);
            if let Some(width) = widths.get(&col) {
                let _: () = msg_send![column, setWidth: f64::from(*width)];
            }
            let _: () = msg_send![table, addTableColumn: column];
            release_object(column);
        }
    }
    let _: () = msg_send![table, reloadData];
}

/// Rebuilds the grid columns (the column count may have changed) and reloads.
unsafe fn reload_grid(widget_id: WidgetId, table: id) {
    refresh_columns(widget_id, table);
}

/// `NGRSTableBridge` data source: row count for the flat collection tables.
extern "C" fn table_number_of_rows(this: &Object, _cmd: Sel, _table: id) -> i64 {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    COLLECTIONS
        .with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .map(|entry| entry.rows.row_count())
        })
        .map_or(0, |count| count as i64)
}

/// `NGRSTableBridge` data source: cell value for the flat collection tables.
extern "C" fn table_object_value(this: &Object, _cmd: Sel, _table: id, column: id, row: i64) -> id {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let col = column_index(column);
        let value = COLLECTIONS.with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .map_or_else(String::new, |entry| {
                    entry.rows.cell(row.max(0) as usize, col)
                })
        });
        let string = make_nsstring(&value);
        let _: id = msg_send![string, autorelease];
        string
    }
}

/// `NGRSTableBridge` delegate: the selection changed on a table or outline.
/// Reports text + index like the GTK lane and follows with
/// `MultiSelectionChanged` while multiple selection is enabled.
extern "C" fn table_selection_did_change(this: &Object, _cmd: Sel, notification: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let table: id = msg_send![notification, object];
        if table == nil {
            return;
        }
        let selected_row: i64 = msg_send![table, selectedRow];
        let index = (selected_row >= 0).then_some(selected_row as usize);
        let selected = index.and_then(|row| {
            COLLECTIONS.with(|collections| {
                collections
                    .borrow()
                    .get(&widget_id)
                    .map(|entry| entry.rows.cell(row, 0))
            })
        });
        push_bridged_event(UiEvent::SelectionChanged {
            widget_id: WidgetId(widget_id),
            selected,
            index,
        });
        let multiple: BOOL = msg_send![table, allowsMultipleSelection];
        if multiple == YES {
            let indexes: id = msg_send![table, selectedRowIndexes];
            push_bridged_event(UiEvent::MultiSelectionChanged {
                widget_id: WidgetId(widget_id),
                indices: index_set_values(indexes),
            });
        }
    }
}

/// `NGRSTableBridge` delegate: leading grid rows float, which is how the
/// frozen rows of `set_data_grid_frozen_panes` stay visible while scrolling.
extern "C" fn table_is_group_row(this: &Object, _cmd: Sel, _table: id, row: i64) -> BOOL {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    let frozen = COLLECTIONS.with(|collections| {
        collections
            .borrow()
            .get(&widget_id)
            .map_or(0, |entry| entry.frozen_rows)
    });
    if row >= 0 && (row as usize) < frozen {
        YES
    } else {
        NO
    }
}

/// `NGRSTableBridge` delegate: per-row height override for a `DataGrid`.
extern "C" fn table_height_of_row(this: &Object, _cmd: Sel, table: id, row: i64) -> f64 {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let height = COLLECTIONS.with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .and_then(|entry| entry.row_heights.get(&(row.max(0) as usize)).copied())
        });
        match height {
            Some(height) => f64::from(height),
            None => {
                let default: f64 = msg_send![table, rowHeight];
                default
            }
        }
    }
}

/// `NGRSTableBridge` action: the table's `doubleAction` fired (row/line
/// activation). AppKit provides no index argument, so the row is read back
/// from the sender's `clickedRow`.
extern "C" fn table_handle_activation(this: &Object, _cmd: Sel, sender: id) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let row: i64 = msg_send![sender, clickedRow];
        if row >= 0 {
            push_bridged_event(UiEvent::Activated {
                widget_id: WidgetId(widget_id),
                index: Some(row as usize),
            });
        }
    }
}

/// Writes one pasteboard item carrying the dragged row index; `nil` when the
/// widget is not a drag source.
unsafe fn row_pasteboard_writer(widget_id: u64, row: i64) -> id {
    let enabled = COLLECTIONS.with(|collections| {
        collections
            .borrow()
            .get(&widget_id)
            .is_some_and(|entry| entry.drag_source)
    });
    if !enabled || row < 0 {
        return nil;
    }
    let item: id = msg_send![class!(NSPasteboardItem), new];
    let type_string = make_nsstring(ROW_PASTEBOARD_TYPE);
    let value = make_nsstring(&row.to_string());
    let _: BOOL = msg_send![item, setString: value forType: type_string];
    release_object(value);
    release_object(type_string);
    let _: id = msg_send![item, autorelease];
    item
}

/// `NGRSTableBridge` data source: drag payload for a table row.
extern "C" fn table_pasteboard_writer(this: &Object, _cmd: Sel, _table: id, row: i64) -> id {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        row_pasteboard_writer(widget_id, row)
    }
}

/// `NGRSTableBridge` data source: drag payload for an outline node (the
/// display row is what the shared event contract carries).
extern "C" fn outline_pasteboard_writer(this: &Object, _cmd: Sel, outline: id, item: id) -> id {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let row: i64 = msg_send![outline, rowForItem: item];
        row_pasteboard_writer(widget_id, row)
    }
}

/// `NGRSTableBridge` delegate: a row drag began on a table.
extern "C" fn table_drag_begin(
    this: &Object,
    _cmd: Sel,
    _table: id,
    _session: id,
    _point: BridgePoint,
    row_indexes: id,
) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let indices = index_set_values(row_indexes);
        if !indices.is_empty() {
            push_bridged_event(UiEvent::DragStarted {
                widget_id: WidgetId(widget_id),
                indices,
            });
        }
    }
}

/// `NGRSTableBridge` delegate: a row drag began on an outline view.
extern "C" fn outline_drag_begin(
    this: &Object,
    _cmd: Sel,
    outline: id,
    _session: id,
    _point: BridgePoint,
    items: id,
) {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let mut indices = Vec::new();
        if items != nil {
            let count: u64 = msg_send![items, count];
            for position in 0..count {
                let item: id = msg_send![items, objectAtIndex: position];
                let row: i64 = msg_send![outline, rowForItem: item];
                if row >= 0 {
                    indices.push(row as usize);
                }
            }
        }
        if !indices.is_empty() {
            push_bridged_event(UiEvent::DragStarted {
                widget_id: WidgetId(widget_id),
                indices,
            });
        }
    }
}

/// `NGRSTableBridge` data source: accept the row payload on drag-enabled
/// tables.
extern "C" fn table_validate_drop(
    this: &Object,
    _cmd: Sel,
    _table: id,
    info: id,
    _row: i64,
    _operation: u64,
) -> u64 {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    if unsafe { drag_target_accepts(widget_id, info) } {
        NS_DRAG_OPERATION_MOVE
    } else {
        NS_DRAG_OPERATION_NONE
    }
}

/// `NGRSTableBridge` data source: report the dropped rows.
extern "C" fn table_accept_drop(
    this: &Object,
    _cmd: Sel,
    _table: id,
    info: id,
    row: i64,
    _operation: u64,
) -> BOOL {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let source_indices = pasteboard_row_indices(info);
        if source_indices.is_empty() {
            return NO;
        }
        let row_count = COLLECTIONS.with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .map_or(0, |entry| entry.rows.row_count())
        });
        let target_index = if row < 0 { row_count } else { row as usize };
        push_bridged_event(UiEvent::Dropped {
            widget_id: WidgetId(widget_id),
            target_index,
            source_indices,
        });
        YES
    }
}

/// `NGRSTableBridge` data source: accept the row payload on drag-enabled
/// outline views.
extern "C" fn outline_validate_drop(
    this: &Object,
    _cmd: Sel,
    _outline: id,
    info: id,
    _item: id,
    _child_index: i64,
) -> u64 {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    if unsafe { drag_target_accepts(widget_id, info) } {
        NS_DRAG_OPERATION_MOVE
    } else {
        NS_DRAG_OPERATION_NONE
    }
}

/// `NGRSTableBridge` data source: report the dropped outline rows. The
/// `(item, child_index)` target is mapped to a display-row insertion index.
extern "C" fn outline_accept_drop(
    this: &Object,
    _cmd: Sel,
    outline: id,
    info: id,
    item: id,
    child_index: i64,
) -> BOOL {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let source_indices = pasteboard_row_indices(info);
        if source_indices.is_empty() {
            return NO;
        }
        let target_index = if item == nil {
            child_index.max(0) as usize
        } else {
            let parent_row: i64 = msg_send![outline, rowForItem: item];
            if child_index < 0 {
                // `NSOutlineViewDropOnItemIndex`: dropped onto the item.
                parent_row.max(0) as usize
            } else {
                (parent_row.max(0) as usize) + child_index as usize
            }
        };
        push_bridged_event(UiEvent::Dropped {
            widget_id: WidgetId(widget_id),
            target_index,
            source_indices,
        });
        YES
    }
}

/// `NGRSTableBridge` data source: children of an outline node (the root is
/// the `nil` item).
extern "C" fn outline_number_of_children(this: &Object, _cmd: Sel, _outline: id, item: id) -> i64 {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    COLLECTIONS
        .with(|collections| {
            collections.borrow().get(&widget_id).map(|entry| {
                if let CollectionRows::Tree {
                    children, roots, ..
                } = &entry.rows
                {
                    match nsnumber_index(item) {
                        Some(node) => children.get(node).map_or(0, Vec::len),
                        None => roots.len(),
                    }
                } else {
                    0
                }
            })
        })
        .map_or(0, |count| count as i64)
}

/// `NGRSTableBridge` data source: whether an outline node can be expanded.
extern "C" fn outline_is_expandable(this: &Object, _cmd: Sel, _outline: id, item: id) -> BOOL {
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    let expandable = COLLECTIONS.with(|collections| {
        let collections = collections.borrow();
        let Some(entry) = collections.get(&widget_id) else {
            return false;
        };
        let CollectionRows::Tree { children, .. } = &entry.rows else {
            return false;
        };
        nsnumber_index(item).is_some_and(|node| {
            children
                .get(node)
                .is_some_and(|children| !children.is_empty())
        })
    });
    if expandable {
        YES
    } else {
        NO
    }
}

/// `NGRSTableBridge` data source: child node identity of an outline node.
extern "C" fn outline_child(this: &Object, _cmd: Sel, _outline: id, index: i64, item: id) -> id {
    if index < 0 {
        return nil;
    }
    let widget_id: u64 = unsafe { *this.get_ivar("ngrsWidgetId") };
    COLLECTIONS.with(|collections| {
        let collections = collections.borrow();
        let Some(entry) = collections.get(&widget_id) else {
            return nil;
        };
        let CollectionRows::Tree {
            children, roots, ..
        } = &entry.rows
        else {
            return nil;
        };
        let child = match nsnumber_index(item) {
            Some(node) => children
                .get(node)
                .and_then(|list| list.get(index as usize))
                .copied(),
            None => roots.get(index as usize).copied(),
        };
        child
            .and_then(|child| entry.identities.get(child))
            .copied()
            .unwrap_or(nil)
    })
}

/// `NGRSTableBridge` data source: outline node label.
extern "C" fn outline_object_value(
    this: &Object,
    _cmd: Sel,
    _outline: id,
    column: id,
    item: id,
) -> id {
    unsafe {
        let widget_id: u64 = *this.get_ivar("ngrsWidgetId");
        let col = column_index(column);
        let value = COLLECTIONS.with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .map_or_else(String::new, |entry| {
                    let row = nsnumber_index(item).unwrap_or(usize::MAX);
                    if row == usize::MAX {
                        String::new()
                    } else {
                        entry.rows.cell(row, col)
                    }
                })
        });
        let string = make_nsstring(&value);
        let _: id = msg_send![string, autorelease];
        string
    }
}

/// Returns the process-wide collection bridge class (the data source and
/// delegate of both the `NSTableView`s and the `NSOutlineView`), registering
/// it on first use. Every selector is declared explicitly: the data-source
/// protocol is selector-sensitive, and the live macOS smoke in
/// `docs/backlog.md` B-200 is what confirms the runtime wiring.
fn table_bridge_class() -> &'static Class {
    if let Some(class) = Class::get("NGRSTableBridge") {
        return class;
    }
    let mut decl = ClassDecl::new("NGRSTableBridge", class!(NSObject))
        .expect("NGRSTableBridge class registration");
    decl.add_ivar::<u64>("ngrsWidgetId");
    unsafe {
        decl.add_method(
            sel!(numberOfRowsInTableView:),
            table_number_of_rows as extern "C" fn(&Object, Sel, id) -> i64,
        );
        decl.add_method(
            sel!(tableView:objectValueForTableColumn:row:),
            table_object_value as extern "C" fn(&Object, Sel, id, id, i64) -> id,
        );
        decl.add_method(
            sel!(tableViewSelectionDidChange:),
            table_selection_did_change as extern "C" fn(&Object, Sel, id),
        );
        decl.add_method(
            sel!(tableView:isGroupRow:),
            table_is_group_row as extern "C" fn(&Object, Sel, id, i64) -> BOOL,
        );
        decl.add_method(
            sel!(tableView:heightOfRow:),
            table_height_of_row as extern "C" fn(&Object, Sel, id, i64) -> f64,
        );
        decl.add_method(
            sel!(ngrsHandleActivation:),
            table_handle_activation as extern "C" fn(&Object, Sel, id),
        );
        decl.add_method(
            sel!(tableView:pasteboardWriterForRow:),
            table_pasteboard_writer as extern "C" fn(&Object, Sel, id, i64) -> id,
        );
        decl.add_method(
            sel!(tableView:draggingSession:willBeginAtPoint:forRowIndexes:),
            table_drag_begin as extern "C" fn(&Object, Sel, id, id, BridgePoint, id),
        );
        decl.add_method(
            sel!(tableView:validateDrop:proposedRow:proposedDropOperation:),
            table_validate_drop as extern "C" fn(&Object, Sel, id, id, i64, u64) -> u64,
        );
        decl.add_method(
            sel!(tableView:acceptDrop:row:dropOperation:),
            table_accept_drop as extern "C" fn(&Object, Sel, id, id, i64, u64) -> BOOL,
        );
        decl.add_method(
            sel!(outlineView:numberOfChildrenOfItem:),
            outline_number_of_children as extern "C" fn(&Object, Sel, id, id) -> i64,
        );
        decl.add_method(
            sel!(outlineView:isItemExpandable:),
            outline_is_expandable as extern "C" fn(&Object, Sel, id, id) -> BOOL,
        );
        decl.add_method(
            sel!(outlineView:child:ofItem:),
            outline_child as extern "C" fn(&Object, Sel, id, i64, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:objectValueForTableColumn:byItem:),
            outline_object_value as extern "C" fn(&Object, Sel, id, id, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:pasteboardWriterForItem:),
            outline_pasteboard_writer as extern "C" fn(&Object, Sel, id, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:draggingSession:willBeginAtPoint:forItems:),
            outline_drag_begin as extern "C" fn(&Object, Sel, id, id, BridgePoint, id),
        );
        decl.add_method(
            sel!(outlineView:validateDrop:proposedItem:proposedChildIndex:),
            outline_validate_drop as extern "C" fn(&Object, Sel, id, id, id, i64) -> u64,
        );
        decl.add_method(
            sel!(outlineView:acceptDrop:item:childIndex:),
            outline_accept_drop as extern "C" fn(&Object, Sel, id, id, id, i64) -> BOOL,
        );
    }
    decl.register()
}

/// Creates a bridge instance bound to `widget_id`.
unsafe fn make_table_bridge(widget_id: WidgetId) -> id {
    let bridge: id = msg_send![table_bridge_class(), new];
    (*bridge).set_ivar("ngrsWidgetId", widget_id.0);
    bridge
}

/// Creates the `NSTableView`/`NSOutlineView` collection view inside an
/// `NSScrollView`, registers its row model, and seeds the declarative state
/// (items/rows/tree, selection, row drag flags).
unsafe fn create_collection_view(spec: &WidgetSpec, rect: NSRect) -> id {
    let scroll: id = msg_send![class!(NSScrollView), alloc];
    let scroll: id = msg_send![scroll, initWithFrame: rect];
    let table: id = if spec.kind == WidgetKind::TreeView {
        let outline: id = msg_send![class!(NSOutlineView), alloc];
        msg_send![outline, initWithFrame: rect]
    } else {
        let table: id = msg_send![class!(NSTableView), alloc];
        msg_send![table, initWithFrame: rect]
    };
    let _: () = msg_send![scroll, setHasVerticalScroller: YES];
    let _: () = msg_send![table, setHeaderView: nil];
    let _: () = msg_send![table, setRowHeight: TABLE_ROW_HEIGHT];
    let _: () = msg_send![table, setAllowsEmptySelection: YES];
    let _: () = msg_send![table, setAllowsMultipleSelection: NO];
    // The table tracks the scroll view's content size.
    let _: () = msg_send![table, setAutoresizingMask: 18u64];
    if spec.kind == WidgetKind::DataGrid {
        let _: () = msg_send![scroll, setHasHorizontalScroller: YES];
        let _: () = msg_send![table, setGridStyleMask: NS_TABLE_GRID_LINES];
    }
    let _: () = msg_send![scroll, setDocumentView: table];

    let rows = match spec.kind {
        WidgetKind::DataGrid => CollectionRows::Grid {
            rows: spec.data_grid_rows.clone(),
            model: None,
        },
        WidgetKind::TreeView => CollectionRows::Tree {
            labels: Vec::new(),
            children: Vec::new(),
            roots: Vec::new(),
        },
        _ => CollectionRows::List(initial_list_rows(spec)),
    };
    let mut entry = CollectionEntry::new(table, rows);
    entry.drag_source = spec.row_drag_source;
    entry.drag_target = spec.row_drop_target;
    if spec.kind == WidgetKind::TreeView {
        entry.set_tree_model(&spec.tree_items);
    }
    COLLECTIONS.with(|collections| {
        collections.borrow_mut().insert(spec.id.0, entry);
    });

    refresh_columns(spec.id, table);
    if spec.kind == WidgetKind::TreeView {
        // The shared tree model has no expansion state yet, so the whole
        // hierarchy shows like the GTK/Win32 indented-row lanes.
        let _: () = msg_send![table, expandItem: nil expandChildren: YES];
    }
    if matches!(spec.kind, WidgetKind::ListView | WidgetKind::DataList) {
        if let Some(index) = spec.selected_index {
            let index_set = make_index_set(&[index]);
            let _: () = msg_send![table, selectRowIndexes: index_set byExtendingSelection: NO];
        }
    }
    if !spec.selected_indices.is_empty() {
        let _: () = msg_send![table, setAllowsMultipleSelection: YES];
        let index_set = make_index_set(&spec.selected_indices);
        let _: () = msg_send![table, selectRowIndexes: index_set byExtendingSelection: NO];
    }
    if spec.row_drag_source || spec.row_drop_target {
        register_row_drag_type(table);
    }
    if spec.row_drag_source {
        let _: () =
            msg_send![table, setDraggingSourceOperationMask: NS_DRAG_OPERATION_MOVE forLocal: YES];
        let _: () =
            msg_send![table, setDraggingSourceOperationMask: NS_DRAG_OPERATION_NONE forLocal: NO];
    }
    release_object(table); // the scroll view retains its document view
    scroll
}

/// Wires the native event bridge for a freshly created widget: buttons and
/// check/radio buttons get an action target, windows get a delegate. The
/// returned object is retained by the caller (AppKit targets/delegates are not).
unsafe fn wire_events(spec: &WidgetSpec, view: id) -> GuiResult<Option<id>> {
    match spec.kind {
        WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton => {
            let target = make_action_target(ACTION_KIND_CLICKED, spec.id.0, 0);
            NSButton::setTarget_(view, target);
            NSButton::setAction_(view, sel!(ngrsHandleAction:));
            Ok(Some(target))
        }
        WidgetKind::LinkLabel => {
            // The clicked URL is resolved from the link registry at click time.
            let target = make_action_target(ACTION_KIND_LINK, spec.id.0, 0);
            NSButton::setTarget_(view, target);
            NSButton::setAction_(view, sel!(ngrsHandleAction:));
            Ok(Some(target))
        }
        WidgetKind::FileChooserDialog => {
            // The click runs an `NSOpenPanel` using the widget's current mode
            // (PG-103); the result is pushed as `SelectionChanged`.
            FILE_CHOOSER_MODES.with(|modes| {
                modes.borrow_mut().insert(spec.id.0, spec.file_chooser_mode);
            });
            let target = make_action_target(ACTION_KIND_FILE_CHOOSER, spec.id.0, 0);
            NSButton::setTarget_(view, target);
            NSButton::setAction_(view, sel!(ngrsHandleAction:));
            Ok(Some(target))
        }
        WidgetKind::AlertDialog => {
            // The click shows the registered message as an `NSAlert`.
            let target = make_action_target(ACTION_KIND_ALERT, spec.id.0, 0);
            NSButton::setTarget_(view, target);
            NSButton::setAction_(view, sel!(ngrsHandleAction:));
            Ok(Some(target))
        }
        WidgetKind::Image => {
            // Pointer: single and double clicks arrive through AppKit click
            // gesture recognizers (PG-101). Both recognizers share the
            // retained target; the double-click selector reports `Activated`.
            let target = make_action_target(ACTION_KIND_CLICKED, spec.id.0, 0);
            let single: id = msg_send![class!(NSClickGestureRecognizer), alloc];
            let click_action: Sel = sel!(ngrsHandleAction:);
            let single: id = msg_send![single, initWithTarget: target action: click_action];
            if single == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSClickGestureRecognizer could not be created".to_owned(),
                ));
            }
            let _: () = msg_send![view, addGestureRecognizer: single];
            release_object(single); // the view retains it
            let double: id = msg_send![class!(NSClickGestureRecognizer), alloc];
            let activated_action: Sel = sel!(ngrsHandleImageActivated:);
            let double: id = msg_send![double, initWithTarget: target action: activated_action];
            if double == nil {
                return Err(GuiError::Backend(
                    "macOS backend: double-click recognizer could not be created".to_owned(),
                ));
            }
            let _: () = msg_send![double, setNumberOfClicksRequired: 2i64];
            let _: () = msg_send![view, addGestureRecognizer: double];
            release_object(double); // the view retains it
            Ok(Some(target))
        }
        WidgetKind::Window => {
            let delegate = make_window_delegate(spec.id);
            NSWindow::setDelegate_(view, delegate);
            Ok(Some(delegate))
        }
        WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataList
        | WidgetKind::DataGrid => {
            // The bridge is the table's data source and delegate (both weak
            // AppKit references) and its double-click target, so it must be
            // retained by the widget entry.
            let table: id = msg_send![view, documentView];
            if table == nil {
                return Err(GuiError::Backend(
                    "macOS backend: collection view has no table view".to_owned(),
                ));
            }
            let bridge = make_table_bridge(spec.id);
            let _: () = msg_send![table, setDataSource: bridge];
            let _: () = msg_send![table, setDelegate: bridge];
            let _: () = msg_send![table, setTarget: bridge];
            let _: () = msg_send![table, setDoubleAction: sel!(ngrsHandleActivation:)];
            Ok(Some(bridge))
        }
        _ => Ok(None),
    }
}

/// Replaces the object values of an `NSComboBox`.
unsafe fn populate_combo_items(combo: id, items: &[String]) {
    let _: () = msg_send![combo, removeAllItems];
    for item in items {
        let value = make_nsstring(item);
        let _: () = msg_send![combo, addItemWithObjectValue: value];
        release_object(value);
    }
}

/// `NSImageScaling` value for a portable `ImageFit` (PG-102), or `None`
/// where AppKit cannot express the mode.
///
/// The values used here are `NSImageScaleAxesIndependently` (1),
/// `NSImageScaleNone` (2), and `NSImageScaleProportionallyUpOrDown` (3).
/// `Cover` needs the `NGRSImageView` draw path (scale to fill plus center
/// crop), so it reports a typed capability error until that lands with the
/// macOS smoke lane instead of silently letterboxing.
fn ns_image_scaling(fit: ImageFit) -> Option<u64> {
    match fit {
        ImageFit::Contain => Some(3),
        ImageFit::Fill => Some(1),
        ImageFit::None => Some(2),
        ImageFit::Cover => None,
    }
}

/// Loads `source` into an `NSImageView`; missing or undecodable files leave
/// the view empty (standard `NSImage` semantics).
unsafe fn apply_image_source(image_view: id, source: &str) {
    let path = make_nsstring(source);
    let image: id = msg_send![class!(NSImage), alloc];
    let image: id = msg_send![image, initWithContentsOfFile: path];
    release_object(path);
    if image != nil {
        let _: () = msg_send![image_view, setImage: image];
        release_object(image);
    }
}

/// Applies an ISO `YYYY-MM-DD` date to an `NSDatePicker`.
unsafe fn apply_date_value(picker: id, iso_date: &str) {
    let formatter: id = msg_send![class!(NSDateFormatter), new];
    if formatter == nil {
        return;
    }
    let format = make_nsstring("yyyy-MM-dd");
    let _: () = msg_send![formatter, setDateFormat: format];
    release_object(format);
    let source = make_nsstring(iso_date);
    let date: id = msg_send![formatter, dateFromString: source];
    release_object(source);
    release_object(formatter);
    if date != nil {
        let _: () = msg_send![picker, setDateValue: date];
    }
}

/// Splits a shared-menu shortcut (`"Ctrl+Shift+H"`) into `(key, modifiers)`.
/// The shared API spells the platform-primary modifier `Ctrl`; on macOS that
/// modifier is Command, so `Ctrl`/`Cmd`/`Meta` map to `NSCommandKeyMask`.
fn shortcut_parts(shortcut: &str) -> (String, NSEventModifierFlags) {
    let mut modifiers = NSEventModifierFlags::empty();
    let mut key = String::new();
    for token in shortcut.split('+') {
        match token.trim() {
            "" => {}
            "Ctrl" | "Cmd" | "Meta" | "Command" => {
                modifiers |= NSEventModifierFlags::NSCommandKeyMask;
            }
            "Shift" => modifiers |= NSEventModifierFlags::NSShiftKeyMask,
            "Alt" => modifiers |= NSEventModifierFlags::NSAlternateKeyMask,
            other => key = other.to_ascii_lowercase(),
        }
    }
    (key, modifiers)
}

/// Clamps an insert index to `[0, item_count]` so a stale index can never
/// panic AppKit (`NSMenu insertItem:atIndex:` raises on an out-of-range
/// index). Used by `insert_menu_item` (MENU-002b, B-466).
fn clamp_menu_insert_index(item_count: isize, index: usize) -> isize {
    (index as isize).clamp(0, item_count.max(0))
}

/// Finds the `(menu, item)` key for a leaf menu item by its item id
/// (MENU-002b, B-466). Leaf items are keyed by both ids because the backend
/// must still recover the owning `NSMenu` from the item-id-only surface the
/// shared `Ui` forwards to a backend.
fn menu_item_key_for_id(
    items: &HashMap<(MenuId, MenuItemId), id>,
    item_id: MenuItemId,
) -> Option<(MenuId, MenuItemId)> {
    items.keys().find(|(_, stored)| *stored == item_id).copied()
}

struct NativeWidget {
    view: id,
    kind: WidgetKind,
    parent: Option<WidgetId>,
    frame: Frame,
    /// Retained Objective-C target (buttons) or delegate (windows) object;
    /// AppKit stores targets and delegates weakly.
    event_object: Option<id>,
}

/// Renders the shared widget model with AppKit controls.
pub struct MacosBackend {
    app: id,
    run_loop_mode: id,
    widgets: HashMap<WidgetId, NativeWidget>,
    events: VecDeque<UiEvent>,
    /// Set by the thread-safe wake handle (ASYNC-002 / B-199); `poll_event`
    /// and `wait_event` swap it and report `UiEvent::TasksPending` once, so a
    /// `UiProxy` post drains promptly instead of waiting for an organic event.
    wake_flag: Arc<AtomicBool>,
    /// `NSMenu` per menu id (`create_menu`/`add_submenu` targets).
    menus: HashMap<MenuId, id>,
    /// `NSMenuItem` per `(menu, item)` pair.
    menu_items: HashMap<(MenuId, MenuItemId), id>,
    /// Retained action target per menu item.
    menu_item_targets: HashMap<(MenuId, MenuItemId), id>,
    /// `NSMenuItem` per submenu (the row that links the submenu into its
    /// parent), retained so `remove_submenu` can detach it directly
    /// (MENU-002b, B-466).
    submenu_items: HashMap<MenuId, id>,
    /// Parent menu id per submenu, mirroring `Ui` bookkeeping so a nested
    /// submenu subtree can be released without walking the AppKit item array.
    menu_parents: HashMap<MenuId, MenuId>,
    /// Resolved theme applied by `set_theme` (CAP-004b).
    theme: Option<Theme>,
    /// Per-widget overrides re-applied after theme application so switching
    /// themes never clobbers them.
    theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    /// Retained `NGRSAppearanceObserver` watching
    /// `AppleInterfaceThemeChangedNotification` (CAP-004c); the distributed
    /// notification center does not retain its observers.
    appearance_observer: Option<id>,
}

impl MacosBackend {
    /// Creates the backend and configures the shared `NSApplication`.
    ///
    /// Must be called on the main thread.
    pub fn new() -> GuiResult<Self> {
        unsafe {
            let app = NSApp();
            if app == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSApplication could not be created".to_owned(),
                ));
            }
            let _: BOOL = app.setActivationPolicy_(
                NSApplicationActivationPolicy::NSApplicationActivationPolicyRegular,
            );
            let run_loop_mode = make_nsstring("kCFRunLoopDefaultMode");
            // Observe the system appearance so `UiEvent::ThemeChanged` fires
            // when the user flips light/dark (CAP-004c).
            let center: id = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let observer: id = msg_send![appearance_observer_class(), new];
            let notification_name = make_nsstring("AppleInterfaceThemeChangedNotification");
            let _: () = msg_send![
                center,
                addObserver: observer
                selector: sel!(ngrsAppearanceChanged:)
                name: notification_name
                object: nil
            ];
            release_object(notification_name);
            Ok(Self {
                app,
                run_loop_mode,
                widgets: HashMap::new(),
                events: VecDeque::new(),
                wake_flag: Arc::new(AtomicBool::new(false)),
                menus: HashMap::new(),
                menu_items: HashMap::new(),
                menu_item_targets: HashMap::new(),
                submenu_items: HashMap::new(),
                menu_parents: HashMap::new(),
                theme: None,
                theme_overrides: HashMap::new(),
                appearance_observer: Some(observer),
            })
        }
    }

    fn not_implemented(operation: &str) -> GuiError {
        GuiError::Backend(format!("macOS backend: {operation} is not implemented yet"))
    }

    fn native(&self, widget_id: WidgetId) -> GuiResult<&NativeWidget> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    fn kind_of(&self, widget_id: WidgetId) -> GuiResult<WidgetKind> {
        Ok(self.native(widget_id)?.kind)
    }

    /// Collects a submenu and every nested submenu beneath it by walking the
    /// backend's parent links (MENU-002b, B-466). The shared `Ui` layer does
    /// the same walk over its own bookkeeping, but the backend needs its own
    /// copy to release the AppKit objects.
    fn collect_submenu_subtree(&self, root: MenuId) -> Vec<MenuId> {
        let mut subtree = vec![root];
        let mut index = 0;
        while index < subtree.len() {
            let current = subtree[index];
            index += 1;
            for (child, parent) in &self.menu_parents {
                if *parent == current && !subtree.contains(child) {
                    subtree.push(*child);
                }
            }
        }
        subtree
    }

    /// Applies the active theme's defaults to one widget: window background,
    /// text color, and typography (CAP-004b). Recorded overrides are
    /// re-applied on top so a theme switch never clobbers them.
    fn apply_widget_theme(&self, widget_id: WidgetId, kind: WidgetKind, view: id) {
        let Some(theme) = &self.theme else {
            return;
        };
        unsafe {
            match kind {
                WidgetKind::Window => {
                    let background = make_ns_color(theme.colors.background);
                    let _: () = msg_send![view, setBackgroundColor: background];
                }
                _ if theme_text_kind(kind) => {
                    let text = make_ns_color(theme.colors.text);
                    let _: () = msg_send![view, setTextColor: text];
                    apply_control_font(view, theme.typography.body_size);
                }
                _ if is_control(kind) => {
                    apply_control_font(view, theme.typography.body_size);
                }
                _ => {}
            }

            if let Some(overrides) = self.theme_overrides.get(&widget_id) {
                for theme_override in overrides {
                    match theme_override {
                        ThemeOverride::Background(color) => {
                            let _ = apply_view_background(view, *color);
                        }
                        ThemeOverride::Foreground(color) if theme_text_kind(kind) => {
                            let text = make_ns_color(*color);
                            let _: () = msg_send![view, setTextColor: text];
                        }
                        ThemeOverride::FontSize(size)
                            if theme_text_kind(kind) || is_control(kind) =>
                        {
                            apply_control_font(view, *size);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Height of the coordinate space a child is placed in: the parent view,
    /// or a window's content view.
    fn parent_height(&self, parent: WidgetId) -> Option<f64> {
        let entry = self.widgets.get(&parent)?;
        unsafe {
            let target = if entry.kind == WidgetKind::Window {
                NSWindow::contentView(entry.view)
            } else {
                entry.view
            };
            if target == nil {
                return None;
            }
            Some(NSView::frame(target).size.height)
        }
    }

    /// Applies the stored top-left frame to the native view, flipping Y for
    /// AppKit's bottom-left origin.
    fn apply_frame(&mut self, widget_id: WidgetId) {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return;
        };
        let (view, kind, frame, parent) = (entry.view, entry.kind, entry.frame, entry.parent);
        let size = NSSize::new(frame.width as f64, frame.height as f64);

        unsafe {
            if kind == WidgetKind::Window {
                NSWindow::setContentSize_(view, size);
                NSWindow::setFrameOrigin_(view, NSPoint::new(frame.x as f64, frame.y as f64));
                return;
            }

            NSView::setFrameSize(view, size);
            let origin = match parent {
                Some(parent_id) => match self.parent_height(parent_id) {
                    Some(parent_height) => NSPoint::new(
                        frame.x as f64,
                        parent_height - frame.y as f64 - frame.height as f64,
                    ),
                    None => NSPoint::new(frame.x as f64, frame.y as f64),
                },
                None => NSPoint::new(frame.x as f64, frame.y as f64),
            };
            NSView::setFrameOrigin(view, origin);
        }
    }

    fn attach_view(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let (parent_kind, parent_view) = {
            let entry = self.native(parent)?;
            let kind = entry.kind;
            let view = if kind == WidgetKind::Window {
                unsafe { NSWindow::contentView(entry.view) }
            } else {
                entry.view
            };
            (kind, view)
        };
        if parent_view == nil {
            return Err(GuiError::Backend(
                "macOS backend: parent widget has no native view".to_owned(),
            ));
        }

        let child_view = self.native(child)?.view;
        unsafe {
            if parent_kind == WidgetKind::Tabs {
                // Children of a tab view become pages: the tab item owns the
                // child view, so it must not also be added as a plain subview.
                let page_count: i64 = msg_send![parent_view, numberOfTabViewItems];
                let title = make_nsstring(&format!("Tab {}", page_count + 1));
                let item: id = msg_send![class!(NSTabViewItem), alloc];
                let item: id = msg_send![item, initWithIdentifier: nil];
                let _: () = msg_send![item, setLabel: title];
                let _: () = msg_send![item, setView: child_view];
                release_object(title);
                let _: () = msg_send![parent_view, addTabViewItem: item];
                release_object(item);
            } else {
                NSView::addSubview_(parent_view, child_view);
            }
        }

        if let Some(entry) = self.widgets.get_mut(&child) {
            entry.parent = Some(parent);
        }
        self.apply_frame(child);
        Ok(())
    }

    /// Pumps the AppKit event queue so the application stays responsive.
    ///
    /// `dequeue:` **must** be `YES`: `sendEvent:` dispatches the event but
    /// does not remove it from the queue, so fetching with `dequeue: NO`
    /// would return the same event forever and spin the pump on the first
    /// queued event — the app freezes and its window can no longer be closed
    /// (found on 2026-09-19; see the Mac session protocol in `docs/macos.md`).
    /// With `YES` the queue drains, `nextEventMatchingMask_untilDate_` with
    /// `distantPast` returns `nil` when it is empty, and the caller's sleep
    /// loop starts again.
    fn pump_native_events(&mut self) {
        unsafe {
            loop {
                let event = self.app.nextEventMatchingMask_untilDate_inMode_dequeue_(
                    u64::MAX, // NSEventMaskAny
                    NSDate::distantPast(nil),
                    self.run_loop_mode,
                    YES,
                );
                if event == nil {
                    break;
                }
                NSApplication::sendEvent_(self.app, event);
            }
        }
        for event in drain_bridged_events() {
            self.events.push_back(event);
        }
    }
}

impl Drop for MacosBackend {
    fn drop(&mut self) {
        COLLECTIONS.with(|collections| {
            for (_, mut entry) in collections.borrow_mut().drain() {
                entry.release_identities();
            }
        });
        unsafe {
            for (_, entry) in self.widgets.drain() {
                if let Some(event_object) = entry.event_object {
                    release_object(event_object);
                }
                release_object(entry.view);
            }
            for (_, target) in self.menu_item_targets.drain() {
                release_object(target);
            }
            for (_, item) in self.menu_items.drain() {
                release_object(item);
            }
            for (_, item) in self.submenu_items.drain() {
                release_object(item);
            }
            for (_, menu) in self.menus.drain() {
                release_object(menu);
            }
            if let Some(observer) = self.appearance_observer.take() {
                let center: id = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
                let _: () = msg_send![center, removeObserver: observer];
                release_object(observer);
            }
            release_object(self.run_loop_mode);
        }
    }
}

/// Creates a `NSString` with a +1 retain count; callers release it.
unsafe fn make_nsstring(value: &str) -> id {
    NSString::alloc(nil).init_str(value)
}

/// Releases an Objective-C object owned by the backend.
unsafe fn release_object(object: id) {
    let _: () = msg_send![object, release];
}

/// AppKit `NSImageName*` assets for the roles the platform ships art for
/// (CAP-004d); everything else returns the typed capability error.
fn cocoa_image_name(role: IconRole) -> Option<&'static str> {
    match role {
        IconRole::Application => Some("NSApplicationIcon"),
        IconRole::Folder => Some("NSFolder"),
        IconRole::Information => Some("NSInfo"),
        IconRole::Warning => Some("NSCaution"),
        _ => None,
    }
}

/// Materializes a named `NSImage` into the shared straight-alpha RGBA
/// contract at the requested edge size (CAP-004d).
///
/// `TIFFRepresentation` + `NSBitmapImageRep` avoid a bitmap-context drawing
/// pass: the default TIFF decode is 8 bits per sample, non-planar, RGBA with
/// premultiplied (alpha-last) components, which this function un-premultiplies.
unsafe fn nsimage_to_rgba(image: id, requested: u32) -> GuiResult<(u32, u32, Vec<u8>)> {
    let tiff: id = msg_send![image, TIFFRepresentation];
    if tiff == nil {
        return Err(GuiError::Backend(
            "macOS backend: image has no TIFF representation".to_owned(),
        ));
    }
    let rep: id = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
    if rep == nil {
        return Err(GuiError::Backend(
            "macOS backend: image data could not be decoded".to_owned(),
        ));
    }

    let width: i64 = msg_send![rep, pixelsWide];
    let height: i64 = msg_send![rep, pixelsHigh];
    let samples: i64 = msg_send![rep, samplesPerPixel];
    let bits_per_sample: i64 = msg_send![rep, bitsPerSample];
    let bytes_per_row: i64 = msg_send![rep, bytesPerRow];
    let planar: BOOL = msg_send![rep, isPlanar];
    let has_alpha: BOOL = msg_send![rep, hasAlpha];
    let data: *const u8 = msg_send![rep, bitmapData];

    if width <= 0
        || height <= 0
        || data.is_null()
        || samples < 3
        || bits_per_sample != 8
        || planar == YES
        || bytes_per_row < width * samples
    {
        return Err(GuiError::Backend(
            "macOS backend: unsupported image format for icon conversion".to_owned(),
        ));
    }

    let (width, height, row_stride, samples) = (
        width as usize,
        height as usize,
        bytes_per_row as usize,
        samples as usize,
    );
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let offset = y * row_stride + x * samples;
            let (r, g, b) = (
                *data.add(offset),
                *data.add(offset + 1),
                *data.add(offset + 2),
            );
            let alpha = if has_alpha == YES && samples >= 4 {
                *data.add(offset + 3)
            } else {
                255
            };
            // Un-premultiply (AppKit's default bitmap format).
            let unpremultiply = |channel: u8| -> u8 {
                if alpha > 0 && alpha < 255 {
                    ((channel as u32 * 255) / alpha as u32).min(255) as u8
                } else {
                    channel
                }
            };
            let target = (y * width + x) * 4;
            rgba[target] = unpremultiply(r);
            rgba[target + 1] = unpremultiply(g);
            rgba[target + 2] = unpremultiply(b);
            rgba[target + 3] = alpha;
        }
    }

    crate::artprov::resample_rgba_centered(&rgba, width as u32, height as u32, requested)
}

/// Creates the AppKit control for a widget spec.
unsafe fn create_native_view(spec: &WidgetSpec, frame: Frame) -> GuiResult<id> {
    let rect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(frame.width as f64, frame.height as f64),
    );

    let view = match spec.kind {
        WidgetKind::Window => {
            let style = NSWindowStyleMask::NSTitledWindowMask
                | NSWindowStyleMask::NSClosableWindowMask
                | NSWindowStyleMask::NSMiniaturizableWindowMask
                | NSWindowStyleMask::NSResizableWindowMask;
            let window = NSWindow::initWithContentRect_styleMask_backing_defer_(
                NSWindow::alloc(nil),
                rect,
                style,
                NSBackingStoreType::NSBackingStoreBuffered,
                NO,
            );
            NSWindow::setReleasedWhenClosed_(window, NO);
            if let Some(text) = &spec.text {
                let title = make_nsstring(text);
                NSWindow::setTitle_(window, title);
                release_object(title);
            }
            window
        }
        WidgetKind::Container => NSView::initWithFrame_(NSView::alloc(nil), rect),
        WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton => {
            let button = NSButton::initWithFrame_(NSButton::alloc(nil), rect);
            NSButton::setBezelStyle_(button, NSBezelStyle::NSRoundedBezelStyle);
            match spec.kind {
                WidgetKind::Checkbox => {
                    let _: () = msg_send![button, setButtonType: NS_BUTTON_TYPE_SWITCH];
                }
                WidgetKind::RadioButton => {
                    let _: () = msg_send![button, setButtonType: NS_BUTTON_TYPE_RADIO];
                }
                _ => {}
            }
            if let Some(text) = &spec.text {
                let title = make_nsstring(text);
                NSButton::setTitle_(button, title);
                release_object(title);
            }
            if let Some(checked) = spec.checked {
                let state = if checked {
                    NS_CONTROL_STATE_ON
                } else {
                    NS_CONTROL_STATE_OFF
                };
                let _: () = msg_send![button, setState: state];
            }
            button
        }
        WidgetKind::Label => {
            let label = NSTextField::initWithFrame_(NSTextField::alloc(nil), rect);
            NSTextField::setEditable_(label, NO);
            let _: () = msg_send![label, setDrawsBackground: NO];
            let _: () = msg_send![label, setBezeled: NO];
            let _: () = msg_send![label, setSelectable: NO];
            if let Some(text) = &spec.text {
                let value = make_nsstring(text);
                NSTextField::setStringValue_(label, value);
                release_object(value);
            }
            label
        }
        WidgetKind::TextInput => {
            let input = NSTextField::initWithFrame_(NSTextField::alloc(nil), rect);
            if let Some(text) = &spec.text {
                let value = make_nsstring(text);
                NSTextField::setStringValue_(input, value);
                release_object(value);
            }
            input
        }
        WidgetKind::Slider => {
            let slider: id = msg_send![class!(NSSlider), alloc];
            let slider: id = msg_send![slider, initWithFrame: rect];
            let _: () = msg_send![slider, setMinValue: 0.0f64];
            let _: () = msg_send![slider, setMaxValue: 100.0f64];
            if let Some((min, max)) = spec.range {
                let _: () = msg_send![slider, setMinValue: min as f64];
                let _: () = msg_send![slider, setMaxValue: max as f64];
            }
            if let Some(step) = spec.step {
                let _: () = msg_send![slider, setAltIncrementValue: step as f64];
            }
            if let Some(value) = spec.value {
                let _: () = msg_send![slider, setDoubleValue: value as f64];
            }
            slider
        }
        WidgetKind::SpinBox => {
            let stepper: id = msg_send![class!(NSStepper), alloc];
            let stepper: id = msg_send![stepper, initWithFrame: rect];
            let _: () = msg_send![stepper, setMinValue: 0.0f64];
            let _: () = msg_send![stepper, setMaxValue: 100.0f64];
            let _: () = msg_send![stepper, setIncrement: 1.0f64];
            if let Some((min, max)) = spec.range {
                let _: () = msg_send![stepper, setMinValue: min as f64];
                let _: () = msg_send![stepper, setMaxValue: max as f64];
            }
            if let Some(step) = spec.step {
                let _: () = msg_send![stepper, setIncrement: step as f64];
            }
            if let Some(value) = spec.value {
                let _: () = msg_send![stepper, setDoubleValue: value as f64];
            }
            stepper
        }
        WidgetKind::Separator => {
            let separator: id = msg_send![class!(NSBox), alloc];
            let separator: id = msg_send![separator, initWithFrame: rect];
            let _: () = msg_send![separator, setBoxType: 2u64]; // NSBoxSeparator
            separator
        }
        WidgetKind::GroupBox => {
            let group: id = msg_send![class!(NSBox), alloc];
            let group: id = msg_send![group, initWithFrame: rect];
            if let Some(text) = &spec.text {
                let title = make_nsstring(text);
                let _: () = msg_send![group, setTitle: title];
                release_object(title);
            }
            group
        }
        WidgetKind::ProgressBar => {
            let bar: id = msg_send![class!(NSProgressIndicator), alloc];
            let bar: id = msg_send![bar, initWithFrame: rect];
            let _: () = msg_send![bar, setIndeterminate: NO];
            let _: () = msg_send![bar, setMinValue: 0.0f64];
            let _: () = msg_send![bar, setMaxValue: 100.0f64];
            if let Some(value) = spec.value {
                let _: () = msg_send![bar, setDoubleValue: value as f64];
            }
            bar
        }
        WidgetKind::TextArea => {
            let scroll: id = msg_send![class!(NSScrollView), alloc];
            let scroll: id = msg_send![scroll, initWithFrame: rect];
            let _: () = msg_send![scroll, setHasVerticalScroller: YES];
            let text: id = msg_send![class!(NSTextView), alloc];
            let text: id = msg_send![text, initWithFrame: rect];
            if let Some(value) = &spec.text {
                let string = make_nsstring(value);
                let _: () = msg_send![text, setString: string];
                release_object(string);
            }
            let _: () = msg_send![scroll, setDocumentView: text];
            release_object(text); // the scroll view retains its document view
            scroll
        }
        WidgetKind::ComboBox => {
            let combo: id = msg_send![class!(NSComboBox), alloc];
            let combo: id = msg_send![combo, initWithFrame: rect];
            let _: () = msg_send![combo, setNumberOfVisibleItems: 10i64];
            populate_combo_items(combo, &spec.data_list_items);
            if let Some(index) = spec.selected_index {
                let _: () = msg_send![combo, selectItemAtIndex: index as i64];
            }
            combo
        }
        WidgetKind::Tabs => {
            let tabs: id = msg_send![class!(NSTabView), alloc];
            let tabs: id = msg_send![tabs, initWithFrame: rect];
            // `spec.tab_items` contributes label-only pages; attached children
            // become pages with content in `attach_view`.
            for label in &spec.tab_items {
                let title = make_nsstring(label);
                let item: id = msg_send![class!(NSTabViewItem), alloc];
                let item: id = msg_send![item, initWithIdentifier: nil];
                let _: () = msg_send![item, setLabel: title];
                release_object(title);
                let _: () = msg_send![tabs, addTabViewItem: item];
                release_object(item);
            }
            if let Some(index) = spec.selected_index {
                let _: () = msg_send![tabs, selectTabViewItemAtIndex: index as i64];
            }
            tabs
        }
        WidgetKind::Image => {
            let image_view: id = msg_send![image_view_class(), alloc];
            let image_view: id = msg_send![image_view, initWithFrame: rect];
            (*image_view).set_ivar("ngrsWidgetId", spec.id.0);
            if let Some(scaling) = ns_image_scaling(spec.image_fit) {
                let _: () = msg_send![image_view, setImageScaling: scaling];
            }
            if let Some(source) = &spec.image_source {
                apply_image_source(image_view, source);
            }
            image_view
        }
        WidgetKind::DatePicker => {
            let picker: id = msg_send![class!(NSDatePicker), alloc];
            let picker: id = msg_send![picker, initWithFrame: rect];
            if let Some(iso_date) = &spec.date_value {
                apply_date_value(picker, iso_date);
            }
            picker
        }
        WidgetKind::LinkLabel => {
            let link: id = msg_send![class!(NSButton), alloc];
            let link: id = msg_send![link, initWithFrame: rect];
            let _: () = msg_send![link, setBordered: NO];
            if let Some(text) = &spec.text {
                let title = make_nsstring(text);
                let _: () = msg_send![link, setTitle: title];
                release_object(title);
            }
            link
        }
        WidgetKind::SplitPane => {
            let split: id = msg_send![class!(NSSplitView), alloc];
            let split: id = msg_send![split, initWithFrame: rect];
            split
        }
        WidgetKind::FileChooserDialog | WidgetKind::AlertDialog => {
            let button = NSButton::initWithFrame_(NSButton::alloc(nil), rect);
            NSButton::setBezelStyle_(button, NSBezelStyle::NSRoundedBezelStyle);
            if let Some(text) = &spec.text {
                let title = make_nsstring(text);
                NSButton::setTitle_(button, title);
                release_object(title);
            }
            if spec.kind == WidgetKind::AlertDialog {
                ALERT_INFO.with(|map| {
                    map.borrow_mut().insert(
                        spec.id.0,
                        (
                            spec.text.clone().unwrap_or_default(),
                            spec.alert_level.unwrap_or(AlertLevel::Info),
                        ),
                    );
                });
            }
            button
        }
        WidgetKind::Canvas => {
            let view: id = msg_send![canvas_view_class(), alloc];
            let view: id = msg_send![view, initWithFrame: rect];
            (*view).set_ivar("ngrsWidgetId", spec.id.0);
            if let Some(scene) = &spec.canvas_scene {
                CANVAS_SCENES.with(|scenes| scenes.borrow_mut().insert(spec.id.0, scene.clone()));
            }
            view
        }
        WidgetKind::VulkanCanvas => {
            // macOS has no portable Vulkan equivalent; report it honestly
            // instead of faking a rendering surface.
            return Err(GuiError::UnsupportedWidget("vulkan_canvas"));
        }
        WidgetKind::ColorDialog => {
            // NPC-004 owns the `NSColorPanel` sheet mapping; report the
            // missing chooser honestly until it lands.
            return Err(GuiError::UnsupportedWidget("color_dialog"));
        }
        WidgetKind::FontDialog => {
            // NPC-006 owns the `NSFontPanel` sheet mapping; report the
            // missing chooser honestly until it lands.
            return Err(GuiError::UnsupportedWidget("font_dialog"));
        }
        WidgetKind::Toolbar => {
            // NPC-008 (B-099) owns the `NSToolbar` composition; report the
            // missing toolbar honestly until it lands.
            return Err(GuiError::UnsupportedWidget("toolbar"));
        }
        WidgetKind::ListView
        | WidgetKind::TreeView
        | WidgetKind::DataList
        | WidgetKind::DataGrid => create_collection_view(spec, rect),
    };

    if spec.enabled == Some(false) && is_control(spec.kind) {
        let _: BOOL = NSControl::setEnabled_(view, NO);
    }
    if let Some(tooltip) = &spec.tooltip {
        let tip = make_nsstring(tooltip);
        let _: () = msg_send![view, setToolTip: tip];
        release_object(tip);
    }
    // Shared accessibility metadata (CAP-001): label/help for every widget,
    // role only where AppKit derives no honest role.
    apply_accessible_metadata(view, spec);

    Ok(view)
}

impl Backend for MacosBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        if self.widgets.contains_key(&spec.id) {
            return Err(GuiError::Backend(format!(
                "macOS backend: widget {} already exists",
                spec.id.0
            )));
        }

        let frame = Frame::for_spec(spec);
        let view = unsafe { create_native_view(spec, frame)? };
        let event_object = unsafe { wire_events(spec, view)? };
        self.widgets.insert(
            spec.id,
            NativeWidget {
                view,
                kind: spec.kind,
                parent: None,
                frame,
                event_object,
            },
        );
        self.apply_frame(spec.id);
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        unsafe {
            let menu: id = NSMenu::new(nil);
            if menu == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenu could not be created".to_owned(),
                ));
            }
            // Items are owned by the app, so keep them enabled and let the app
            // decide their state instead of relying on menu validation.
            NSMenu::setAutoenablesItems(menu, NO);
            self.menus.insert(menu_id, menu);
        }
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        _slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        let Some(parent) = self.menus.get(&parent_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu not found: {}",
                parent_id.0
            )));
        };
        unsafe {
            let submenu: id = NSMenu::new(nil);
            let item: id = NSMenuItem::new(nil);
            if submenu == nil || item == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenu/NSMenuItem could not be created".to_owned(),
                ));
            }
            NSMenu::setAutoenablesItems(submenu, NO);
            let title = make_nsstring(text);
            let _: () = msg_send![item, setTitle: title];
            release_object(title);
            NSMenuItem::setSubmenu_(item, submenu);
            NSMenu::addItem_(parent, item);
            // The parent menu retains the item, and the backend retains both
            // the submenu and the item so `remove_submenu` can detach the row
            // directly without walking the AppKit item array (MENU-002b).
            self.submenu_items.insert(submenu_id, item);
            self.menu_parents.insert(submenu_id, parent_id);
            self.menus.insert(submenu_id, submenu);
        }
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        unsafe {
            let (key, modifiers) = match shortcut {
                Some(shortcut) => shortcut_parts(shortcut),
                None => (String::new(), NSEventModifierFlags::empty()),
            };
            let title = make_nsstring(text);
            let key_string = make_nsstring(&key);
            let item: id = NSMenuItem::initWithTitle_action_keyEquivalent_(
                NSMenuItem::alloc(nil),
                title,
                sel!(ngrsHandleAction:),
                key_string,
            );
            release_object(title);
            release_object(key_string);
            if item == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenuItem could not be created".to_owned(),
                ));
            }
            let target = make_action_target(ACTION_KIND_MENU_ITEM, menu_id.0, item_id.0);
            NSMenuItem::setTarget_(item, target);
            NSMenuItem::setKeyEquivalentModifierMask_(item, modifiers);
            NSMenu::addItem_(menu, item);
            self.menu_item_targets.insert((menu_id, item_id), target);
            self.menu_items.insert((menu_id, item_id), item);
        }
        Ok(())
    }

    fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()> {
        let Some(item) = self
            .menu_items
            .iter()
            .find(|((_, stored), _)| *stored == item_id)
            .map(|(_, item)| *item)
        else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        unsafe {
            // `cocoa` 0.26 has no `NSMenuItem::setEnabled_` helper, so send
            // the AppKit message directly (same pattern as the other menu
            // calls in this file).
            let _: () = msg_send![item, setEnabled: enabled];
        }
        Ok(())
    }

    fn set_menu_item_checked(
        &mut self,
        item_id: MenuItemId,
        checked: bool,
        _radio: bool,
    ) -> GuiResult<()> {
        let Some((menu_id, _)) = menu_item_key_for_id(&self.menu_items, item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let item = self.menu_items[&(menu_id, item_id)];
        unsafe {
            // `NSControlStateValueOn` is 1 and `Off` is 0. AppKit draws a
            // check mark for both plain and radio intent — `NSMenuItem` has
            // no portable radio glyph — so `_radio` is accepted and the row
            // is check-marked (CAP-027, B-278).
            let state: isize = if checked { 1 } else { 0 };
            let _: () = msg_send![item, setState: state];
        }
        Ok(())
    }

    fn declare_menu_radio_group(&mut self, item_ids: &[MenuItemId]) -> GuiResult<()> {
        // AppKit has no radio group for `NSMenuItem`s; the shared model owns
        // exclusivity and the items render check marks (CAP-027, B-278).
        for item_id in item_ids {
            if menu_item_key_for_id(&self.menu_items, *item_id).is_none() {
                return Err(GuiError::Backend(format!(
                    "Menu item not found: {}",
                    item_id.0
                )));
            }
        }
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let Some((menu_id, _)) = menu_item_key_for_id(&self.menu_items, item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let item = self.menu_items[&(menu_id, item_id)];
        unsafe {
            let title = make_nsstring(text);
            let _: () = msg_send![item, setTitle: title];
            release_object(title);
        }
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
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        unsafe {
            let (key, modifiers) = match shortcut {
                Some(shortcut) => shortcut_parts(shortcut),
                None => (String::new(), NSEventModifierFlags::empty()),
            };
            let title = make_nsstring(text);
            let key_string = make_nsstring(&key);
            let item: id = NSMenuItem::initWithTitle_action_keyEquivalent_(
                NSMenuItem::alloc(nil),
                title,
                sel!(ngrsHandleAction:),
                key_string,
            );
            release_object(title);
            release_object(key_string);
            if item == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenuItem could not be created".to_owned(),
                ));
            }
            let target = make_action_target(ACTION_KIND_MENU_ITEM, menu_id.0, item_id.0);
            NSMenuItem::setTarget_(item, target);
            NSMenuItem::setKeyEquivalentModifierMask_(item, modifiers);
            let count: isize = msg_send![menu, numberOfItems];
            let position = clamp_menu_insert_index(count, index);
            let _: () = msg_send![menu, insertItem: item atIndex: position];
            self.menu_item_targets.insert((menu_id, item_id), target);
            self.menu_items.insert((menu_id, item_id), item);
        }
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let Some(key) = menu_item_key_for_id(&self.menu_items, item_id) else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let (menu_id, _) = key;
        let item = match self.menu_items.remove(&key) {
            Some(item) => item,
            None => {
                return Err(GuiError::Backend(format!(
                    "Menu item not found: {}",
                    item_id.0
                )))
            }
        };
        let target = self.menu_item_targets.remove(&key);
        unsafe {
            if let Some(menu) = self.menus.get(&menu_id).copied() {
                let _: () = msg_send![menu, removeItem: item];
            }
            if let Some(target) = target {
                release_object(target);
            }
            release_object(item);
        }
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        if !self.menus.contains_key(&submenu_id) {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        }
        let subtree = self.collect_submenu_subtree(submenu_id);
        unsafe {
            // Detach each submenu row from its parent menu and release the
            // backend's retain on the row (MENU-002b, B-466).
            for menu_id in &subtree {
                if let Some(parent_id) = self.menu_parents.remove(menu_id) {
                    if let Some(item) = self.submenu_items.remove(menu_id) {
                        if let Some(parent) = self.menus.get(&parent_id).copied() {
                            let _: () = msg_send![parent, removeItem: item];
                        }
                        release_object(item);
                    }
                }
            }
            // Release leaf items and their action targets that lived inside
            // the removed menus.
            let leaf_keys: Vec<(MenuId, MenuItemId)> = self.menu_items.keys().copied().collect();
            for key in leaf_keys {
                if subtree.contains(&key.0) {
                    if let Some(item) = self.menu_items.remove(&key) {
                        release_object(item);
                    }
                    if let Some(target) = self.menu_item_targets.remove(&key) {
                        release_object(target);
                    }
                }
            }
            // Release the removed NSMenu objects last, after their rows are gone.
            for menu_id in &subtree {
                if let Some(menu) = self.menus.remove(menu_id) {
                    release_object(menu);
                }
            }
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, _window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        unsafe {
            // macOS has a single application menu bar; the attached menu
            // becomes it (per-window menu bars do not exist).
            NSApplication::setMainMenu_(self.app, menu);
        }
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        unsafe {
            let target_view = if entry.kind == WidgetKind::Window {
                NSWindow::contentView(entry.view)
            } else {
                entry.view
            };
            if target_view == nil {
                return Err(GuiError::Backend(
                    "macOS backend: widget has no native view for a context menu".to_owned(),
                ));
            }
            // `NSView.menu` is popped automatically on right-click/control-click:
            // AppKit hit-tests down to the deepest view and walks up the
            // superview chain to find the first menu, so a per-widget
            // attachment also covers child rows (NSTableView) inside a wrapper.
            // Menu items already carry `ngrsHandleAction:` targets, so choosing
            // one emits the same `UiEvent::MenuItemSelected` as the menu bar.
            let _: () = msg_send![target_view, setMenu: menu];
        }
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            match kind {
                WidgetKind::Window => {
                    let title = make_nsstring(text);
                    NSWindow::setTitle_(view, title);
                    release_object(title);
                }
                WidgetKind::Button
                | WidgetKind::Checkbox
                | WidgetKind::RadioButton
                | WidgetKind::LinkLabel
                | WidgetKind::FileChooserDialog
                | WidgetKind::AlertDialog => {
                    let label = make_nsstring(text);
                    NSButton::setTitle_(view, label);
                    release_object(label);
                    if kind == WidgetKind::AlertDialog {
                        // Keep the modal message in sync with the button title.
                        ALERT_INFO.with(|map| {
                            if let Some(entry) = map.borrow_mut().get_mut(&widget_id.0) {
                                entry.0 = text.to_owned();
                            }
                        });
                    }
                }
                WidgetKind::Label | WidgetKind::TextInput | WidgetKind::ComboBox => {
                    let value = make_nsstring(text);
                    NSTextField::setStringValue_(view, value);
                    release_object(value);
                }
                WidgetKind::TextArea => {
                    let document: id = msg_send![view, documentView];
                    if document == nil {
                        return Err(GuiError::UnsupportedWidget("set_text"));
                    }
                    let value = make_nsstring(text);
                    let _: () = msg_send![document, setString: value];
                    release_object(value);
                }
                WidgetKind::GroupBox => {
                    let value = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: value];
                    release_object(value);
                }
                _ => return Err(GuiError::UnsupportedWidget("set_text")),
            }
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Checked)?;
        unsafe {
            let state = if checked {
                NS_CONTROL_STATE_ON
            } else {
                NS_CONTROL_STATE_OFF
            };
            let _: () = msg_send![view, setState: state];
        }
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Value)?;
        unsafe {
            let _: () = msg_send![view, setDoubleValue: value as f64];
        }
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Range)?;
        unsafe {
            let _: () = msg_send![view, setMinValue: min as f64];
            let _: () = msg_send![view, setMaxValue: max as f64];
        }
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Step)?;
        unsafe {
            match kind {
                WidgetKind::Slider => {
                    let _: () = msg_send![view, setAltIncrementValue: step as f64];
                }
                WidgetKind::SpinBox => {
                    let _: () = msg_send![view, setIncrement: step as f64];
                }
                // The applicability row contains only Slider and SpinBox.
                _ => {}
            }
        }
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::SelectedIndex)?;
        unsafe {
            match kind {
                WidgetKind::ComboBox => {
                    let _: () = msg_send![view, selectItemAtIndex: index as i64];
                }
                WidgetKind::Tabs => {
                    let _: () = msg_send![view, selectTabViewItemAtIndex: index as i64];
                }
                WidgetKind::DataList | WidgetKind::ListView => {
                    let table =
                        collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                    let index_set = make_index_set(&[index]);
                    let _: () =
                        msg_send![table, selectRowIndexes: index_set byExtendingSelection: NO];
                    let _: () = msg_send![table, scrollRowToVisible: index as i64];
                }
                // The applicability row contains only the arms above.
                _ => {}
            }
        }
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::TabItems)?;
        unsafe {
            // Existing tab-view items are relabelled in place; pages are
            // created by `attach_view` (label-only items come from the
            // creation spec), matching the Win32/GTK label contract (B-349).
            let count: i64 = msg_send![view, numberOfTabViewItems];
            for index in 0..count.min(items.len() as i64) {
                let item: id = msg_send![view, tabViewItemAtIndex: index];
                if item == nil {
                    continue;
                }
                let title = make_nsstring(&items[index as usize]);
                let _: () = msg_send![item, setLabel: title];
                release_object(title);
            }
        }
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::SelectedIndices)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            // AppKit reports `MultiSelectionChanged` only while multiple
            // selection is allowed; the GTK lane switches to
            // `SelectionMode::Multiple` for a non-empty index set too.
            if !indices.is_empty() {
                let _: () = msg_send![table, setAllowsMultipleSelection: YES];
            }
            let index_set = make_index_set(indices);
            let _: () = msg_send![table, selectRowIndexes: index_set byExtendingSelection: NO];
            if let Some(first) = indices.first() {
                let _: () = msg_send![table, scrollRowToVisible: *first as i64];
            }
        }
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::RowDrag)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.drag_source = source;
            entry.drag_target = target;
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            if source || target {
                register_row_drag_type(table);
            }
            if source {
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_MOVE
                    forLocal: YES
                ];
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_NONE
                    forLocal: NO
                ];
            }
        }
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, _enabled: bool) -> GuiResult<()> {
        self.native(widget_id)?;
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        self.native(widget_id)?;
        if let Some(entry) = self.widgets.get_mut(&widget_id) {
            entry.frame.width = width;
            entry.frame.height = height;
        }
        self.apply_frame(widget_id);
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataListItems)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.rows = CollectionRows::List(items.to_vec());
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            let _: () = msg_send![table, reloadData];
        }
        Ok(())
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridRows)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.rows = CollectionRows::Grid {
                rows: rows.to_vec(),
                model: None,
            };
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            reload_grid(widget_id, table);
        }
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridModel)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.rows = CollectionRows::Grid {
                rows: Vec::new(),
                model: Some(model),
            };
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            reload_grid(widget_id, table);
        }
        Ok(())
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        row: usize,
        height: i32,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridRowHeight)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.row_heights.insert(row, height);
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            let index_set = make_index_set(&[row]);
            let _: () = msg_send![table, noteHeightOfRowsWithIndexesChanged: index_set];
        }
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridColWidth)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.col_widths.insert(col, width);
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            let identifier = make_nsstring(&column_identifier(col));
            let column: id = msg_send![table, tableColumnWithIdentifier: identifier];
            release_object(identifier);
            if column != nil {
                let _: () = msg_send![column, setWidth: f64::from(width)];
            }
        }
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridFrozenPanes)?;
        if cols > 0 {
            // A plain `NSTableView` scrolls all columns together; there is no
            // native frozen-column support to map this to honestly.
            return Err(GuiError::UnsupportedCapability(
                "set_data_grid_frozen_panes with frozen columns on macOS (NSTableView cannot freeze columns)"
                    .to_owned(),
            ));
        }
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.frozen_rows = rows;
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            // Frozen leading rows stay visible by floating them as group rows
            // (the native `NSTableView` mechanism for pinned headers).
            let floats = if rows > 0 { YES } else { NO };
            let _: () = msg_send![table, setFloatsGroupRows: floats];
        }
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridSelection)?;
        // Cell-range selection has no plain `NSTableView` equivalent (the
        // table selects whole rows), so report it instead of silently
        // selecting rows the caller did not ask for.
        Err(GuiError::UnsupportedCapability(
            "set_data_grid_selection (NSTableView selects whole rows)".to_owned(),
        ))
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::TreeItems)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| entry.set_tree_model(items))
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        unsafe {
            let _: () = msg_send![table, reloadData];
            let _: () = msg_send![table, expandItem: nil expandChildren: YES];
        }
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        self.native(widget_id)?;
        if let Some(entry) = self.widgets.get_mut(&widget_id) {
            entry.frame.x = x;
            entry.frame.y = y;
        }
        self.apply_frame(widget_id);
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            if kind == WidgetKind::Window {
                // `NSWindow` colors itself through `setBackgroundColor:` with
                // an `NSColor`; it is not an `NSView`, so the layer-backed
                // path below would send `setWantsLayer:`/`layer` to an object
                // that does not respond to them and raise an ObjC exception
                // (which aborts the process across the Rust FFI boundary).
                let ns_color = make_ns_color(color);
                let _: () = msg_send![view, setBackgroundColor: ns_color];
                return Ok(());
            }
            // AppKit views have no background color of their own, so the color
            // is applied to a layer-backed view (mirrors the Mock/Win32
            // behaviour of painting behind the widget).
            apply_view_background(view, color)
        }
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());
        unsafe {
            // App-level appearance switches AppKit's own control rendering
            // (scroll bars, focus rings, menus).
            apply_app_appearance(self.app, theme.mode);
        }
        let widgets: Vec<(WidgetId, WidgetKind, id)> = self
            .widgets
            .iter()
            .map(|(widget_id, widget)| (*widget_id, widget.kind, widget.view))
            .collect();
        for (widget_id, kind, view) in widgets {
            self.apply_widget_theme(widget_id, kind, view);
        }
        Ok(())
    }

    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            match theme_override {
                ThemeOverride::Background(color) => apply_view_background(view, color)?,
                ThemeOverride::Foreground(color) => {
                    if !theme_text_kind(kind) {
                        return Err(GuiError::UnsupportedWidget("set_theme_override"));
                    }
                    let text = make_ns_color(color);
                    let _: () = msg_send![view, setTextColor: text];
                }
                ThemeOverride::FontSize(size) => {
                    if !theme_text_kind(kind) && !is_control(kind) {
                        return Err(GuiError::UnsupportedWidget("set_theme_override"));
                    }
                    apply_control_font(view, size);
                }
                // AppKit control padding is not a portable per-view knob.
                ThemeOverride::Padding(_) => {
                    return Err(GuiError::UnsupportedCapability(
                        "theme override padding".to_owned(),
                    ))
                }
            }
        }
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        self.theme_overrides.remove(&widget_id);
        unsafe {
            clear_view_background(view);
            if theme_text_kind(kind) {
                let text: id = msg_send![class!(NSColor), controlTextColor];
                let _: () = msg_send![view, setTextColor: text];
            }
            if theme_text_kind(kind) || is_control(kind) {
                reset_control_font(view);
            }
            if kind == WidgetKind::Window {
                let background: id = msg_send![class!(NSColor), windowBackgroundColor];
                let _: () = msg_send![view, setBackgroundColor: background];
            }
        }
        // Fall back to the active theme so clearing an override never leaves
        // the widget unstyled.
        self.apply_widget_theme(widget_id, kind, view);
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        ensure_property(self.kind_of(widget_id)?, WidgetProperty::AlertLevel)?;
        ALERT_INFO.with(|map| {
            let mut map = map.borrow_mut();
            let entry = map
                .entry(widget_id.0)
                .or_insert_with(|| (String::new(), AlertLevel::Info));
            entry.1 = level;
        });
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ImageSource)?;
        unsafe { apply_image_source(view, source) };
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        ensure_property(
            self.native(widget_id)?.kind,
            WidgetProperty::FileChooserMode,
        )?;
        FILE_CHOOSER_MODES.with(|modes| modes.borrow_mut().insert(widget_id.0, mode));
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ImageFit)?;
        let Some(scaling) = ns_image_scaling(fit) else {
            return Err(GuiError::UnsupportedCapability(
                "image_fit_cover".to_owned(),
            ));
        };
        unsafe {
            let _: () = msg_send![view, setImageScaling: scaling];
        }
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::DateValue)?;
        unsafe { apply_date_value(view, iso_date) };
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::LinkUrl)?;
        LINK_URLS.with(|urls| urls.borrow_mut().insert(widget_id.0, url.to_owned()));
        unsafe {
            let tip = make_nsstring(url);
            let _: () = msg_send![view, setToolTip: tip];
            release_object(tip);
        }
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ContainerDirection)?;
        if kind == WidgetKind::SplitPane {
            unsafe {
                // `NSSplitView.vertical` means "panes side by side".
                let vertical = if direction == ContainerDirection::Horizontal {
                    YES
                } else {
                    NO
                };
                let _: () = msg_send![view, setVertical: vertical];
            }
        }
        // Other containers arrange children through the `Ui`/taffy layout
        // applied via `set_position`/`set_size` (matches the Win32 behaviour).
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        _vertical: bool,
        _horizontal: bool,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ContainerScroll)?;
        // Scrolling containers are tracked by B-156; accepting the flags keeps
        // the call sequence identical to the other backends.
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DrawDemoCube)?;
        Err(Self::not_implemented("draw_demo_cube"))
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &crate::CanvasScene,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CanvasScene)?;
        CANVAS_SCENES.with(|scenes| scenes.borrow_mut().insert(widget_id.0, scene.clone()));
        unsafe {
            // Replaying happens in the view's `drawRect:` override.
            let _: () = msg_send![view, setNeedsDisplay: YES];
        }
        Ok(())
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &crate::CanvasSurface,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CanvasSurface)?;
        CANVAS_SURFACES.with(|surfaces| surfaces.borrow_mut().insert(widget_id.0, surface.clone()));
        unsafe {
            // Replaying happens in the view's `drawRect:` override.
            let _: () = msg_send![view, setNeedsDisplay: YES];
        }
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::VulkanCanvasHandle)?;
        Err(Self::not_implemented("get_vulkan_canvas_handle"))
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        self.attach_view(parent, child)
    }

    fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        let child_view = self.native(child)?.view;
        unsafe { NSView::removeFromSuperview(child_view) };
        self.attach_view(new_parent, child)
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            if kind == WidgetKind::Window {
                NSWindow::makeKeyAndOrderFront_(view, nil);
                NSApplication::activateIgnoringOtherApps_(self.app, YES);
            } else {
                let _: () = msg_send![view, setHidden: NO];
            }
        }
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            if kind == WidgetKind::Window {
                NSWindow::orderOut_(view, nil);
            } else {
                let _: () = msg_send![view, setHidden: YES];
            }
        }
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(entry) = self.widgets.remove(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        LINK_URLS.with(|urls| urls.borrow_mut().remove(&widget_id.0));
        CANVAS_SCENES.with(|scenes| scenes.borrow_mut().remove(&widget_id.0));
        CANVAS_SURFACES.with(|surfaces| surfaces.borrow_mut().remove(&widget_id.0));
        ALERT_INFO.with(|map| map.borrow_mut().remove(&widget_id.0));
        COLLECTIONS.with(|collections| {
            if let Some(mut entry) = collections.borrow_mut().remove(&widget_id.0) {
                entry.release_identities();
            }
        });
        unsafe {
            if entry.kind == WidgetKind::Window {
                // Detach the delegate first so closing does not deliver a
                // `WindowClosed` event for a widget the app already removed.
                NSWindow::setDelegate_(entry.view, nil);
                NSWindow::close(entry.view);
            } else {
                NSView::removeFromSuperview(entry.view);
            }
            if let Some(event_object) = entry.event_object {
                release_object(event_object);
            }
            release_object(entry.view);
        }
        Ok(())
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        if !is_control(kind) {
            return Err(GuiError::UnsupportedWidget("set_enabled"));
        }
        unsafe {
            let _: BOOL = NSControl::setEnabled_(view, if enabled { YES } else { NO });
        }
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        unsafe {
            // AppKit routes keyboard focus through the window's first
            // responder: `acceptsFirstResponder` decides whether the view can
            // take it and `makeFirstResponder:` applies it (B-224). The
            // resulting transition is reported like Mock does.
            let window: id = msg_send![view, window];
            if window == nil {
                return Err(GuiError::Backend(
                    "macOS backend: cannot focus a widget without a window".to_owned(),
                ));
            }
            let accepted: BOOL = msg_send![view, acceptsFirstResponder];
            if accepted == NO {
                return Err(GuiError::Backend(
                    "macOS backend: widget does not accept first responder".to_owned(),
                ));
            }
            let previous: id = msg_send![window, firstResponder];
            let changed: BOOL = msg_send![window, makeFirstResponder: view];
            if changed == NO {
                return Err(GuiError::Backend(
                    "macOS backend: makeFirstResponder failed".to_owned(),
                ));
            }
            if previous != view {
                let previous_widget = self
                    .widgets
                    .iter()
                    .find_map(|(id, entry)| (entry.view == previous).then_some(*id));
                if let Some(previous_id) = previous_widget {
                    self.events.push_back(UiEvent::FocusChanged {
                        widget_id: previous_id,
                        focused: false,
                    });
                }
                self.events.push_back(UiEvent::FocusChanged {
                    widget_id,
                    focused: true,
                });
            }
        }
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        if !is_control(kind) {
            return Err(GuiError::UnsupportedWidget("set_focusable"));
        }
        unsafe {
            // `NSControl` opts out of keyboard focus through
            // `refusesFirstResponder`; `acceptsFirstResponder` derives from
            // it, which is what `set_focus` checks.
            let refuses = if focusable { NO } else { YES };
            let _: () = msg_send![view, setRefusesFirstResponder: refuses];
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        if kind == WidgetKind::Image {
            // `NGRSImageView` has no button-style click action; queue the
            // event a real pointer click produces (PG-101).
            push_bridged_event(UiEvent::Clicked { widget_id });
            return Ok(());
        }
        if !matches!(
            kind,
            WidgetKind::Button
                | WidgetKind::Checkbox
                | WidgetKind::RadioButton
                | WidgetKind::FileChooserDialog
                | WidgetKind::AlertDialog
        ) {
            return Err(GuiError::UnsupportedWidget("activate"));
        }
        unsafe {
            // Drives the same target/action path a real click uses, which
            // pushes `Clicked` through the event bridge.
            let _: () = msg_send![view, performClick: nil];
        }
        Ok(())
    }

    fn theme_capabilities(&self) -> ThemeCapabilities {
        ThemeCapabilities::all()
    }

    fn system_theme_mode(&self) -> Option<ThemeMode> {
        unsafe { effective_theme_mode(self.app) }
    }

    fn art_capabilities(&self) -> ArtCapabilities {
        // AppKit's named assets ship at several representations and cover a
        // small role subset; they do not follow the application's `ThemeMode`.
        ArtCapabilities::native(true, false)
    }

    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        let Some(name) = cocoa_image_name(role) else {
            return Err(crate::artprov::unsupported_native_icon(
                role,
                size,
                "no AppKit NSImageName for this role",
            ));
        };

        unsafe {
            let string = make_nsstring(name);
            let image: id = msg_send![class!(NSImage), imageNamed: string];
            release_object(string);
            if image == nil {
                return Err(crate::artprov::unsupported_native_icon(
                    role,
                    size,
                    "AppKit has no image for this name",
                ));
            }

            let (width, height, pixels) = nsimage_to_rgba(image, size.pixels())?;
            Ok(StockIcon {
                role,
                size,
                mode: self
                    .theme
                    .as_ref()
                    .map(|theme| theme.mode)
                    .unwrap_or(ThemeMode::Light),
                scale: 1,
                source: IconSource::Native,
                width,
                height,
                pixels,
            })
        }
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        let home = std::env::var_os("HOME")
            .ok_or_else(|| GuiError::Backend("macOS backend: HOME is not set".to_owned()))?;
        Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support"))
    }

    fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()> {
        unsafe {
            let pasteboard: id = NSPasteboard::generalPasteboard(nil);
            if pasteboard == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSPasteboard is unavailable".to_owned(),
                ));
            }
            NSPasteboard::clearContents(pasteboard);
            let value = make_nsstring(text);
            let type_name = make_nsstring(PASTEBOARD_TYPE_STRING);
            let _: BOOL = NSPasteboard::setString_forType(pasteboard, value, type_name);
            release_object(value);
            release_object(type_name);
        }
        Ok(())
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        unsafe {
            let pasteboard: id = NSPasteboard::generalPasteboard(nil);
            if pasteboard == nil {
                return Ok(None);
            }
            let type_name = make_nsstring(PASTEBOARD_TYPE_STRING);
            let value: id = NSPasteboard::stringForType(pasteboard, type_name);
            release_object(type_name);
            if value == nil {
                return Ok(None);
            }
            let utf8: *const std::os::raw::c_char = msg_send![value, UTF8String];
            if utf8.is_null() {
                return Ok(None);
            }
            Ok(Some(
                std::ffi::CStr::from_ptr(utf8)
                    .to_string_lossy()
                    .into_owned(),
            ))
        }
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        unsafe {
            let tip = make_nsstring(text);
            let _: () = msg_send![view, setToolTip: tip];
            release_object(tip);
        }
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        unsafe {
            // AppKit merges the override onto the class-derived accessible
            // object; the shared `Ui` also records it in the widget spec.
            let value = make_nsstring(name);
            let _: () = msg_send![view, setAccessibilityLabel: value];
            release_object(value);
        }
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        unsafe {
            let value = make_nsstring(description);
            let _: () = msg_send![view, setAccessibilityHelp: value];
            release_object(value);
        }
        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.pump_native_events();
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        Ok(self.events.pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.pop_front() {
                return Ok(event);
            }
            self.pump_native_events();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        // The Cocoa loop pumps on a 5 ms cadence rather than parking in
        // `nextEventMatchingMask`, so a shared flag is enough to drain proxy
        // posts promptly (B-199). If the pump ever blocks in the run loop,
        // this must also wake it (`CFRunLoopWakeUp` on the main run loop).
        let flag = Arc::clone(&self.wake_flag);
        Some(Arc::new(move || flag.store(true, Ordering::SeqCst)))
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        unsafe {
            let alert: id = msg_send![class!(NSAlert), alloc];
            let alert: id = msg_send![alert, init];
            if alert == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSAlert could not be created".to_owned(),
                ));
            }
            let title_text = make_nsstring(title);
            let message_text = make_nsstring(message);
            let yes = make_nsstring("Yes");
            let no = make_nsstring("No");
            let _: () = msg_send![alert, setMessageText: title_text];
            let _: () = msg_send![alert, setInformativeText: message_text];
            let _: id = msg_send![alert, addButtonWithTitle: yes];
            let _: id = msg_send![alert, addButtonWithTitle: no];
            // App-modal, matching the Win32 `MessageBoxW` implementation.
            let response: i64 = msg_send![alert, runModal];
            let _: () = msg_send![alert, release];
            release_object(title_text);
            release_object(message_text);
            release_object(yes);
            release_object(no);
            self.events.push_back(UiEvent::DialogResponse {
                token,
                confirmed: response == NS_ALERT_FIRST_BUTTON_RETURN,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every portable role resolves to a concrete AppKit accessibility role
    /// identifier (the values behind the `NSAccessibilityRole` constants).
    #[test]
    fn every_portable_role_maps_to_an_appkit_role_identifier() {
        let roles = [
            AccessibleRole::Window,
            AccessibleRole::Container,
            AccessibleRole::Dialog,
            AccessibleRole::Alert,
            AccessibleRole::Label,
            AccessibleRole::Button,
            AccessibleRole::CheckBox,
            AccessibleRole::RadioButton,
            AccessibleRole::Slider,
            AccessibleRole::SpinBox,
            AccessibleRole::ProgressBar,
            AccessibleRole::Separator,
            AccessibleRole::Group,
            AccessibleRole::TabList,
            AccessibleRole::Image,
            AccessibleRole::DatePicker,
            AccessibleRole::Link,
            AccessibleRole::TextInput,
            AccessibleRole::TextArea,
            AccessibleRole::ComboBox,
            AccessibleRole::List,
            AccessibleRole::Tree,
            AccessibleRole::Table,
            AccessibleRole::SplitPane,
            AccessibleRole::Canvas,
        ];

        for role in roles {
            let identifier = ns_role_string(role);
            assert!(
                identifier.starts_with("AX"),
                "{role:?} mapped to non-AppKit role {identifier}"
            );
        }
        // `Canvas` intentionally shares the graphic role with `Image`,
        // matching the Win32 MSAA mapping (`ROLE_SYSTEM_GRAPHIC` for both).
        assert_eq!(
            ns_role_string(AccessibleRole::Canvas),
            ns_role_string(AccessibleRole::Image)
        );
    }

    /// Role overrides are scoped to the kinds where AppKit derives no honest
    /// role; standard controls keep their class-derived role (CAP-001
    /// non-goal: no portable role overrides where the platform derives one).
    #[test]
    fn role_overrides_are_scoped_to_underived_roles() {
        assert_eq!(
            role_override_for_kind(WidgetKind::Container),
            Some("AXGroup")
        );
        assert_eq!(role_override_for_kind(WidgetKind::Canvas), Some("AXImage"));
        assert_eq!(
            role_override_for_kind(WidgetKind::LinkLabel),
            Some("AXLink")
        );

        for kind in [
            WidgetKind::Window,
            WidgetKind::Button,
            WidgetKind::Label,
            WidgetKind::Checkbox,
            WidgetKind::RadioButton,
            WidgetKind::Slider,
            WidgetKind::SpinBox,
            WidgetKind::ProgressBar,
            WidgetKind::GroupBox,
            WidgetKind::Tabs,
            WidgetKind::Image,
            WidgetKind::DatePicker,
            WidgetKind::TextInput,
            WidgetKind::TextArea,
            WidgetKind::ComboBox,
            WidgetKind::SplitPane,
            WidgetKind::FileChooserDialog,
            WidgetKind::AlertDialog,
        ] {
            assert_eq!(
                role_override_for_kind(kind),
                None,
                "kind {kind:?} should keep its AppKit-derived role"
            );
        }
    }

    /// The tree data source flattens the hierarchy depth-first and links each
    /// node to its children (B-200).
    #[test]
    fn tree_model_flattens_depth_first_with_child_links() {
        let items = vec![
            TreeItem::new("src")
                .with_child(TreeItem::new("main.rs").with_child(TreeItem::new("fn main"))),
            TreeItem::new("README.md"),
        ];
        let (labels, children, roots) = flatten_tree(&items);
        assert_eq!(labels, vec!["src", "main.rs", "fn main", "README.md"]);
        assert_eq!(roots, vec![0, 3]);
        assert_eq!(children[0], vec![1]);
        assert_eq!(children[1], vec![2]);
        assert!(children[2].is_empty());
        assert!(children[3].is_empty());
    }

    /// The flat row models answer the row/cell/column questions the table
    /// data source asks.
    #[test]
    fn collection_rows_serve_rows_cells_and_columns() {
        let list = CollectionRows::List(vec!["one".to_owned(), "two".to_owned()]);
        assert_eq!(list.row_count(), 2);
        assert_eq!(list.column_count(), 1);
        assert_eq!(list.cell(1, 0), "two");
        assert_eq!(list.cell(9, 0), "");

        let grid = CollectionRows::Grid {
            rows: vec![vec!["A".to_owned(), "B".to_owned()], vec!["C".to_owned()]],
            model: None,
        };
        assert_eq!(grid.row_count(), 2);
        assert_eq!(grid.column_count(), 2);
        assert_eq!(grid.cell(0, 1), "B");
        assert_eq!(grid.cell(1, 1), "");

        let model_grid = CollectionRows::Grid {
            rows: Vec::new(),
            model: Some(Box::new(crate::widgets::SimpleDataGridModel {
                rows: vec![vec!["m".to_owned()]],
            })),
        };
        assert_eq!(model_grid.row_count(), 1);
        assert_eq!(model_grid.column_count(), 1);
        assert_eq!(model_grid.cell(0, 0), "m");
    }

    /// List rows come from the spec items, falling back to the spec text
    /// lines (GTK parity).
    #[test]
    fn initial_list_rows_prefer_items_and_fall_back_to_text() {
        let mut spec = WidgetSpec::new(WidgetId(1), WidgetKind::DataList);
        assert!(initial_list_rows(&spec).is_empty());

        spec.text = Some("alpha\n  beta  \n\n".to_owned());
        assert_eq!(initial_list_rows(&spec), vec!["alpha", "beta"]);

        spec.data_list_items = vec!["item".to_owned()];
        assert_eq!(initial_list_rows(&spec), vec!["item"]);
    }

    /// Exactly the four collection kinds share the table bridge; the row is
    /// the shared `WidgetProperty::RowDrag` applicability row (B-387).
    #[test]
    fn collection_kinds_are_scoped_to_the_table_bridge() {
        for kind in [
            WidgetKind::ListView,
            WidgetKind::TreeView,
            WidgetKind::DataList,
            WidgetKind::DataGrid,
        ] {
            assert!(
                WidgetProperty::RowDrag.supports(kind),
                "{kind:?} should be table-backed"
            );
        }
        for kind in [
            WidgetKind::Window,
            WidgetKind::Container,
            WidgetKind::Button,
            WidgetKind::ComboBox,
            WidgetKind::Tabs,
            WidgetKind::SplitPane,
        ] {
            assert!(
                !WidgetProperty::RowDrag.supports(kind),
                "{kind:?} is not table-backed"
            );
        }
    }

    /// The Cocoa control catalog defaults are pinned per kind; a stray
    /// `default_size` regression would reshape every declarative layout.
    #[test]
    fn default_sizes_cover_the_control_catalog() {
        assert_eq!(default_size(WidgetKind::Window), (800, 600));
        assert_eq!(default_size(WidgetKind::Button), (100, 32));
        assert_eq!(default_size(WidgetKind::Label), (200, 20));
        assert_eq!(default_size(WidgetKind::Separator), (200, 1));
        assert_eq!(default_size(WidgetKind::DataGrid), (400, 200));
        assert_eq!(default_size(WidgetKind::Canvas), (320, 240));
        assert_eq!(default_size(WidgetKind::Tabs), (400, 240));
        // Unmapped kinds (Toolbar, ColorDialog, ...) share the catch-all size.
        assert_eq!(default_size(WidgetKind::Toolbar), (200, 24));
        assert_eq!(default_size(WidgetKind::ColorDialog), (200, 24));
    }

    /// Frames prefer explicit spec metrics and fall back to the per-kind
    /// defaults; windows are the only kind with a non-origin default position.
    #[test]
    fn frame_for_spec_prefers_explicit_metrics_over_defaults() {
        let spec = WidgetSpec::new(WidgetId(1), WidgetKind::Button);
        assert_eq!(
            Frame::for_spec(&spec),
            Frame {
                x: 20,
                y: 20,
                width: 100,
                height: 32
            }
        );

        let window = WidgetSpec::new(WidgetId(2), WidgetKind::Window);
        assert_eq!(
            Frame::for_spec(&window),
            Frame {
                x: 100,
                y: 100,
                width: 800,
                height: 600
            }
        );

        let mut positioned = WidgetSpec::new(WidgetId(3), WidgetKind::Window);
        positioned.size = Some((1024, 768));
        positioned.position = Some((40, 50));
        assert_eq!(
            Frame::for_spec(&positioned),
            Frame {
                x: 40,
                y: 50,
                width: 1024,
                height: 768
            }
        );
    }

    /// `set_enabled`/`set_focusable` only touch the AppKit `NSControl`s the
    /// lane can enable directly; unmapped kinds must keep their typed refusal.
    #[test]
    fn is_control_scopes_enable_and_focus_to_appkit_controls() {
        for kind in [
            WidgetKind::Button,
            WidgetKind::Checkbox,
            WidgetKind::RadioButton,
            WidgetKind::Label,
            WidgetKind::TextInput,
            WidgetKind::Slider,
            WidgetKind::SpinBox,
            WidgetKind::ComboBox,
            WidgetKind::DatePicker,
            WidgetKind::Image,
            WidgetKind::FileChooserDialog,
            WidgetKind::AlertDialog,
        ] {
            assert!(is_control(kind), "{kind:?} should be an AppKit control");
        }
        for kind in [
            WidgetKind::Window,
            WidgetKind::Container,
            WidgetKind::GroupBox,
            WidgetKind::Tabs,
            WidgetKind::TextArea,
            WidgetKind::Separator,
            WidgetKind::ProgressBar,
            WidgetKind::SplitPane,
            WidgetKind::Canvas,
            WidgetKind::DataGrid,
            WidgetKind::Toolbar,
            WidgetKind::VulkanCanvas,
            WidgetKind::ColorDialog,
            WidgetKind::FontDialog,
        ] {
            assert!(!is_control(kind), "{kind:?} is not an AppKit control");
        }
    }

    /// The shared `WidgetProperty` applicability rows gate every Cocoa setter;
    /// an out-of-row kind must fail with the setter's own operation name.
    #[test]
    fn ensure_property_enforces_the_shared_applicability_rows() {
        let cases = [
            (WidgetKind::Checkbox, WidgetProperty::Checked, true),
            (WidgetKind::Button, WidgetProperty::Checked, false),
            (WidgetKind::Slider, WidgetProperty::Value, true),
            (WidgetKind::Label, WidgetProperty::Value, false),
            (
                WidgetKind::DataGrid,
                WidgetProperty::DataGridSelection,
                true,
            ),
            (WidgetKind::Button, WidgetProperty::DataGridSelection, false),
            (
                WidgetKind::DataGrid,
                WidgetProperty::DataGridFrozenPanes,
                true,
            ),
            (WidgetKind::Image, WidgetProperty::ImageFit, true),
            (WidgetKind::Button, WidgetProperty::ImageFit, false),
            (WidgetKind::VulkanCanvas, WidgetProperty::DrawDemoCube, true),
            (WidgetKind::Button, WidgetProperty::DrawDemoCube, false),
            (
                WidgetKind::VulkanCanvas,
                WidgetProperty::VulkanCanvasHandle,
                true,
            ),
            (
                WidgetKind::Button,
                WidgetProperty::VulkanCanvasHandle,
                false,
            ),
            (
                WidgetKind::ColorDialog,
                WidgetProperty::ColorDialogData,
                true,
            ),
            (WidgetKind::Button, WidgetProperty::ColorDialogData, false),
            (WidgetKind::FontDialog, WidgetProperty::FontDialogData, true),
            (WidgetKind::Button, WidgetProperty::FontDialogData, false),
            (WidgetKind::Toolbar, WidgetProperty::ToolbarItems, true),
            (WidgetKind::Button, WidgetProperty::ToolbarItems, false),
            (
                WidgetKind::Toolbar,
                WidgetProperty::ToolbarOrientation,
                true,
            ),
            (
                WidgetKind::Button,
                WidgetProperty::ToolbarOrientation,
                false,
            ),
        ];
        for (kind, property, supported) in cases {
            let result = ensure_property(kind, property);
            if supported {
                assert_eq!(result, Ok(()), "{kind:?} should support {property:?}");
            } else {
                assert_eq!(
                    result,
                    Err(GuiError::UnsupportedWidget(property.operation())),
                    "{kind:?} must reject {property:?} with the setter's operation"
                );
            }
        }
    }

    /// The create-path refusals are kind-scoped: the four unmapped widget
    /// kinds (`vulkan_canvas`, `color_dialog`, `font_dialog`, `toolbar`) are
    /// rejected at creation and are neither controls nor table-backed rows.
    #[test]
    fn create_path_refusals_keep_unmapped_kinds_out_of_appkit() {
        for kind in [
            WidgetKind::VulkanCanvas,
            WidgetKind::ColorDialog,
            WidgetKind::FontDialog,
            WidgetKind::Toolbar,
        ] {
            assert!(!is_control(kind), "{kind:?} has no AppKit control mapping");
            assert!(
                !WidgetProperty::RowDrag.supports(kind),
                "{kind:?} is not table-backed"
            );
        }
    }

    /// The `not_implemented` helper formats every deferred Cocoa operation as
    /// a structured `Backend` error (`draw_demo_cube`, `get_vulkan_canvas_handle`).
    #[test]
    fn not_implemented_returns_a_structured_backend_error() {
        for operation in ["draw_demo_cube", "get_vulkan_canvas_handle"] {
            assert_eq!(
                MacosBackend::not_implemented(operation),
                GuiError::Backend(format!("macOS backend: {operation} is not implemented yet"))
            );
        }
    }

    /// Theme foreground/font overrides only reach the text-rendering AppKit
    /// views (CAP-004b); every other kind keeps the typed refusal.
    #[test]
    fn theme_text_kind_scopes_foreground_and_font_size() {
        for kind in [
            WidgetKind::Label,
            WidgetKind::TextInput,
            WidgetKind::TextArea,
            WidgetKind::ComboBox,
        ] {
            assert!(
                theme_text_kind(kind),
                "{kind:?} should accept text-colour/font overrides"
            );
        }
        for kind in [
            WidgetKind::Button,
            WidgetKind::Checkbox,
            WidgetKind::Window,
            WidgetKind::Container,
            WidgetKind::GroupBox,
            WidgetKind::Canvas,
        ] {
            assert!(
                !theme_text_kind(kind),
                "{kind:?} must refuse foreground/font overrides"
            );
        }
    }

    /// `ImageFit` maps to the AppKit `NSImageScaling` codes, and `Cover`
    /// reports the typed capability refusal instead of silently letterboxing.
    #[test]
    fn image_fit_scaling_maps_fit_modes_and_refuses_cover() {
        // NSImageScaleProportionallyUpOrDown.
        assert_eq!(ns_image_scaling(ImageFit::Contain), Some(3));
        // NSImageScaleAxesIndependently.
        assert_eq!(ns_image_scaling(ImageFit::Fill), Some(1));
        // NSImageScaleNone.
        assert_eq!(ns_image_scaling(ImageFit::None), Some(2));
        // `None` drives `set_image_fit`'s UnsupportedCapability("image_fit_cover").
        assert_eq!(ns_image_scaling(ImageFit::Cover), None);
    }

    /// The shared shortcut vocabulary maps the platform-primary modifier to
    /// the AppKit Command mask and lowercases the key.
    #[test]
    fn shortcut_parts_maps_the_shared_modifier_vocabulary_to_appkit() {
        let (key, modifiers) = shortcut_parts("Ctrl+Shift+H");
        assert_eq!(key, "h");
        assert!(modifiers.contains(NSEventModifierFlags::NSCommandKeyMask));
        assert!(modifiers.contains(NSEventModifierFlags::NSShiftKeyMask));
        assert!(!modifiers.contains(NSEventModifierFlags::NSAlternateKeyMask));

        for command in ["Cmd+Q", "Meta+A", "Command+B"] {
            let (key, modifiers) = shortcut_parts(command);
            let expected = command.rsplit('+').next().expect("has a key part");
            assert_eq!(key, expected.to_ascii_lowercase(), "{command}");
            assert!(modifiers.contains(NSEventModifierFlags::NSCommandKeyMask));
            assert!(!modifiers.contains(NSEventModifierFlags::NSShiftKeyMask));
            assert!(!modifiers.contains(NSEventModifierFlags::NSAlternateKeyMask));
        }

        let (key, modifiers) = shortcut_parts("Alt+F4");
        assert_eq!(key, "f4");
        assert!(modifiers.contains(NSEventModifierFlags::NSAlternateKeyMask));
        assert!(!modifiers.contains(NSEventModifierFlags::NSCommandKeyMask));

        let (key, modifiers) = shortcut_parts("F5");
        assert_eq!(key, "f5");
        assert!(modifiers.is_empty());
    }

    /// Only the four roles AppKit ships `NSImageName*` art for resolve; the
    /// rest fall back to the portable renderer (CAP-004d).
    #[test]
    fn cocoa_image_name_maps_only_the_roles_appkit_ships() {
        assert_eq!(
            cocoa_image_name(IconRole::Application),
            Some("NSApplicationIcon")
        );
        assert_eq!(cocoa_image_name(IconRole::Folder), Some("NSFolder"));
        assert_eq!(cocoa_image_name(IconRole::Information), Some("NSInfo"));
        assert_eq!(cocoa_image_name(IconRole::Warning), Some("NSCaution"));
        for role in [
            IconRole::New,
            IconRole::Open,
            IconRole::Save,
            IconRole::Home,
            IconRole::Error,
            IconRole::Help,
        ] {
            assert_eq!(cocoa_image_name(role), None, "{role:?} must not resolve");
        }
    }

    /// The ObjC-to-Rust event bridge queue is FIFO and is fully drained by
    /// the pump (the source of `Clicked`/`Toggled`/... translation).
    #[test]
    fn bridged_event_queue_preserves_fifo_order() {
        push_bridged_event(UiEvent::Clicked {
            widget_id: WidgetId(1),
        });
        push_bridged_event(UiEvent::Toggled {
            widget_id: WidgetId(2),
            checked: true,
        });
        push_bridged_event(UiEvent::TextChanged {
            widget_id: WidgetId(3),
            text: "hello".to_owned(),
        });
        assert_eq!(
            drain_bridged_events(),
            vec![
                UiEvent::Clicked {
                    widget_id: WidgetId(1)
                },
                UiEvent::Toggled {
                    widget_id: WidgetId(2),
                    checked: true
                },
                UiEvent::TextChanged {
                    widget_id: WidgetId(3),
                    text: "hello".to_owned()
                },
            ]
        );
        assert!(drain_bridged_events().is_empty(), "drain empties the queue");
    }

    /// The flipped canvas view draws in top-left coordinates, so the shared
    /// rectangle maps 1:1 into AppKit geometry (no origin translation).
    #[test]
    fn canvas_rect_converts_logical_units_to_appkit_geometry() {
        let rect = canvas_rect(CanvasRect {
            x: 10,
            y: 20,
            width: 30,
            height: 40,
        });
        assert_eq!(rect.origin.x, 10.0);
        assert_eq!(rect.origin.y, 20.0);
        assert_eq!(rect.size.width, 30.0);
        assert_eq!(rect.size.height, 40.0);
    }

    /// Column identifiers round-trip through the shared `colN` scheme, and
    /// the nil table column reads as index zero.
    #[test]
    fn column_helpers_round_trip_identifiers_and_treat_nil_as_zero() {
        assert_eq!(column_identifier(0), "col0");
        assert_eq!(column_identifier(17), "col17");
        assert_eq!(column_index(nil), 0);
    }

    /// The outline data source treats a nil item as the root (no parent
    /// index), which is how `NSOutlineView` asks for top-level children.
    #[test]
    fn nsnumber_index_returns_none_for_nil() {
        assert_eq!(nsnumber_index(nil), None);
    }

    /// A stale insert index is clamped into `[0, numberOfItems]` so the AppKit
    /// `insertItem:atIndex:` call can never receive an out-of-range index.
    #[test]
    fn clamp_menu_insert_index_bounds_stale_indices() {
        assert_eq!(clamp_menu_insert_index(0, 0), 0);
        assert_eq!(clamp_menu_insert_index(0, 5), 0);
        assert_eq!(clamp_menu_insert_index(3, 0), 0);
        assert_eq!(clamp_menu_insert_index(3, 2), 2);
        assert_eq!(clamp_menu_insert_index(3, 3), 3);
        assert_eq!(clamp_menu_insert_index(3, 99), 3);
        assert_eq!(clamp_menu_insert_index(-1, 7), 0);
    }

    /// The `(menu, item)` key lookup recovers the owning menu from a bare item
    /// id and rejects unknown ids, matching the item-id-only surface the
    /// shared `Ui` forwards to a backend.
    #[test]
    fn menu_item_key_for_id_finds_matching_item_and_misses_others() {
        let mut items = HashMap::new();
        items.insert((MenuId(1), MenuItemId(10)), nil);
        items.insert((MenuId(2), MenuItemId(11)), nil);
        assert_eq!(
            menu_item_key_for_id(&items, MenuItemId(10)),
            Some((MenuId(1), MenuItemId(10)))
        );
        assert_eq!(
            menu_item_key_for_id(&items, MenuItemId(11)),
            Some((MenuId(2), MenuItemId(11)))
        );
        assert_eq!(menu_item_key_for_id(&items, MenuItemId(99)), None);
    }
}
