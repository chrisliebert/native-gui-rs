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
// The collection controls (ListView, TreeView, DataList, DataGrid) remain
// structured errors: their `NSTableView`/`NSOutlineView` data-source bridge is
// selector-sensitive and needs a live macOS smoke, so it is tracked separately
// (`docs/backlog.md` B-200). Anything unmapped keeps failing with a structured
// `GuiError` instead of silently doing nothing.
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
use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::menus::{MenuId, MenuItemId};
use crate::ui::{Backend, VulkanCanvasHandle};
use crate::widgets::{
    AlertLevel, CanvasPrimitive, CanvasRect, Color, ContainerDirection, TreeItem, WidgetId,
    WidgetKind, WidgetSpec,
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
            | WidgetKind::FileChooserDialog
            | WidgetKind::AlertDialog
    )
}

fn is_container(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
    )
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
}

thread_local! {
    /// Title (alert message) and severity per `AlertDialog` widget id; the
    /// action bridge reads it when the dialog button is activated.
    static ALERT_INFO: RefCell<HashMap<u64, (String, AlertLevel)>> =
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
            ACTION_KIND_FILE_CHOOSER => UiEvent::SelectionChanged {
                widget_id: WidgetId(first),
                selected: run_open_panel(),
                index: None,
            },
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

/// Sets the current fill or stroke color for canvas drawing.
unsafe fn apply_ns_color(color: Color, for_stroke: bool) {
    let ns_color = make_ns_color(color);
    if for_stroke {
        let _: () = msg_send![ns_color, setStroke];
    } else {
        let _: () = msg_send![ns_color, setFill];
    }
}

/// Replays a canvas scene into the current graphics context (called from the
/// flipped canvas view's `drawRect:`).
unsafe fn draw_canvas_scene(scene: &crate::CanvasScene) {
    // Explicit white background keeps the canvas visually consistent with the
    // other backends.
    let white: id = msg_send![class!(NSColor), whiteColor];
    let _: () = msg_send![white, setFill];
    let bounds = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(scene.logical_width as f64, scene.logical_height as f64),
    );
    let _: () = msg_send![class!(NSBezierPath), fillRect: bounds];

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

/// Runs an `NSOpenPanel`; returns the chosen path (`None` on cancel).
unsafe fn run_open_panel() -> Option<String> {
    let panel: id = msg_send![class!(NSOpenPanel), alloc];
    let panel: id = msg_send![panel, init];
    if panel == nil {
        return None;
    }
    let _: () = msg_send![panel, setCanChooseFiles: YES];
    let _: () = msg_send![panel, setCanChooseDirectories: NO];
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
        let scene = CANVAS_SCENES.with(|scenes| scenes.borrow().get(&widget_id).cloned());
        if let Some(scene) = scene {
            draw_canvas_scene(&scene);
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
            // The click runs an `NSOpenPanel`; the result is pushed as
            // `SelectionChanged`.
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
        WidgetKind::Window => {
            let delegate = make_window_delegate(spec.id);
            NSWindow::setDelegate_(view, delegate);
            Ok(Some(delegate))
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
    /// `NSMenu` per menu id (`create_menu`/`add_submenu` targets).
    menus: HashMap<MenuId, id>,
    /// `NSMenuItem` per `(menu, item)` pair.
    menu_items: HashMap<(MenuId, MenuItemId), id>,
    /// Retained action target per menu item.
    menu_item_targets: HashMap<(MenuId, MenuItemId), id>,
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
            Ok(Self {
                app,
                run_loop_mode,
                widgets: HashMap::new(),
                events: VecDeque::new(),
                menus: HashMap::new(),
                menu_items: HashMap::new(),
                menu_item_targets: HashMap::new(),
            })
        }
    }

    fn not_implemented(operation: &str) -> GuiError {
        GuiError::Backend(format!(
            "macOS backend: {operation} is not implemented yet (see docs/backlog.md B-200)"
        ))
    }

    fn native(&self, widget_id: WidgetId) -> GuiResult<&NativeWidget> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    fn kind_of(&self, widget_id: WidgetId) -> GuiResult<WidgetKind> {
        Ok(self.native(widget_id)?.kind)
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
    /// Translating native events into `UiEvent`s is the B-155 milestone.
    fn pump_native_events(&mut self) {
        unsafe {
            loop {
                let event = self.app.nextEventMatchingMask_untilDate_inMode_dequeue_(
                    u64::MAX, // NSEventMaskAny
                    NSDate::distantPast(nil),
                    self.run_loop_mode,
                    NO,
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
            for (_, menu) in self.menus.drain() {
                release_object(menu);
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

/// Creates the AppKit control for a widget spec. Kinds outside the core set
/// fail with a structured error until B-156 lands.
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
            let image_view: id = msg_send![class!(NSImageView), alloc];
            let image_view: id = msg_send![image_view, initWithFrame: rect];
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
        other => {
            return Err(GuiError::Backend(format!(
                "macOS backend: WidgetKind::{other:?} is not implemented yet (see docs/backlog.md B-200)"
            )));
        }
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

    fn add_submenu(&mut self, parent_id: MenuId, submenu_id: MenuId, text: &str) -> GuiResult<()> {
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
            // The parent menu retains the item; the backend retains the submenu.
            release_object(item);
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

    fn attach_context_menu(&mut self, _widget_id: WidgetId, _menu_id: MenuId) -> GuiResult<()> {
        Err(Self::not_implemented("attach_context_menu"))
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
        if !matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
            return Err(GuiError::UnsupportedWidget("set_checked"));
        }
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
        if !matches!(
            kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        ) {
            return Err(GuiError::UnsupportedWidget("set_value"));
        }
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
        if !matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_range"));
        }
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
        unsafe {
            match kind {
                WidgetKind::Slider => {
                    let _: () = msg_send![view, setAltIncrementValue: step as f64];
                }
                WidgetKind::SpinBox => {
                    let _: () = msg_send![view, setIncrement: step as f64];
                }
                _ => return Err(GuiError::UnsupportedWidget("set_step")),
            }
        }
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        unsafe {
            match kind {
                WidgetKind::ComboBox => {
                    let _: () = msg_send![view, selectItemAtIndex: index as i64];
                }
                WidgetKind::Tabs => {
                    let _: () = msg_send![view, selectTabViewItemAtIndex: index as i64];
                }
                WidgetKind::DataList => return Err(Self::not_implemented("set_selected_index")),
                _ => return Err(GuiError::UnsupportedWidget("set_selected_index")),
            }
        }
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, _indices: &[usize]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(
            kind,
            WidgetKind::ListView | WidgetKind::DataList | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_indices"));
        }
        Err(Self::not_implemented("set_selected_indices"))
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, _source: bool, _target: bool) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(
            kind,
            WidgetKind::ListView
                | WidgetKind::DataList
                | WidgetKind::DataGrid
                | WidgetKind::TreeView
        ) {
            return Err(GuiError::UnsupportedWidget("set_row_drag"));
        }
        Err(Self::not_implemented("set_row_drag"))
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

    fn set_data_list_items(&mut self, widget_id: WidgetId, _items: &[String]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataList {
            return Err(GuiError::UnsupportedWidget("set_data_list_items"));
        }
        Err(Self::not_implemented("set_data_list_items"))
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, _rows: &[Vec<String>]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_rows"));
        }
        Err(Self::not_implemented("set_data_grid_rows"))
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        _model: Box<dyn crate::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_model"));
        }
        Err(Self::not_implemented("set_data_grid_model"))
    }

    fn set_data_grid_row_height(
        &mut self,
        widget_id: WidgetId,
        _row: usize,
        _height: i32,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_row_height"));
        }
        Err(Self::not_implemented("set_data_grid_row_height"))
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        _col: usize,
        _width: i32,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_col_width"));
        }
        Err(Self::not_implemented("set_data_grid_col_width"))
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        _rows: usize,
        _cols: usize,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_frozen_panes"));
        }
        Err(Self::not_implemented("set_data_grid_frozen_panes"))
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        _selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DataGrid {
            return Err(GuiError::UnsupportedWidget("set_data_grid_selection"));
        }
        Err(Self::not_implemented("set_data_grid_selection"))
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, _items: &[TreeItem]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::TreeView {
            return Err(GuiError::UnsupportedWidget("set_tree_items"));
        }
        Err(Self::not_implemented("set_tree_items"))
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
        let view = self.native(widget_id)?.view;
        unsafe {
            // AppKit views have no background color of their own, so the
            // color is applied to a layer-backed view (mirrors the Mock/Win32
            // behaviour of painting behind the widget).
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
        }
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        if self.kind_of(widget_id)? != WidgetKind::AlertDialog {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }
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
        if kind != WidgetKind::Image {
            return Err(GuiError::UnsupportedWidget("set_image_source"));
        }
        unsafe { apply_image_source(view, source) };
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        if kind != WidgetKind::DatePicker {
            return Err(GuiError::UnsupportedWidget("set_date_value"));
        }
        unsafe { apply_date_value(view, iso_date) };
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        if kind != WidgetKind::LinkLabel {
            return Err(GuiError::UnsupportedWidget("set_link_url"));
        }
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
        if !is_container(kind) {
            return Err(GuiError::UnsupportedWidget("set_container_direction"));
        }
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
        if !is_container(kind) {
            return Err(GuiError::UnsupportedWidget("set_container_scroll"));
        }
        // Scrolling containers are tracked by B-156; accepting the flags keeps
        // the call sequence identical to the other backends.
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        }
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
        if kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
        }
        CANVAS_SCENES.with(|scenes| scenes.borrow_mut().insert(widget_id.0, scene.clone()));
        unsafe {
            // Replaying happens in the view's `drawRect:` override.
            let _: () = msg_send![view, setNeedsDisplay: YES];
        }
        Ok(())
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::VulkanCanvas {
            return Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"));
        }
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
        ALERT_INFO.with(|map| map.borrow_mut().remove(&widget_id.0));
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
        Ok(self.events.pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Ok(event);
            }
            self.pump_native_events();
            std::thread::sleep(Duration::from_millis(5));
        }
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
}
