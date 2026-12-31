// macos_cocoa.rs
#![cfg_attr(
    not(all(feature = "widgets-data", feature = "widgets-containers")),
    allow(dead_code, unused_variables)
)]
// macOS (AppKit) backend.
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
// `Canvas` (an `NativeGuiCanvasView` subclass that replays `CanvasScene`
// primitives in `drawRect:` and bridges AppKit pointer events). The GPU-surface contract
// reports that no Vulkan surface is
// available and refuses `VulkanCanvas` with
// `UnsupportedCapability("vulkan_surface")`.
//
// Display metrics enumerate the connected `NSScreen`s
// (`frame`/`visibleFrame`/`backingScaleFactor`, with `NSScreenNumber` as the
// stable display id) and a per-window observer of
// `NSApplicationDidChangeScreenParametersNotification` re-reports the
// window's display as `UiEvent::DisplayChanged`.
//
// `TextInput` completion uses AppKit's own field-editor popup:
// the control delegate answers
// `control:textView:completions:forPartialWordRange:indexOfSelectedItem:`
// from the shared item list, and a popup session reports exactly one of
// `UiEvent::SuggestionSelected` / `UiEvent::SuggestionDismissed`, with the marked-text (IME) guard
// keeping a composition in charge.
//
// `Toolbar` maps to a window-owned `NSToolbar` attached through
// the window's `toolbar`: item identifiers carry the widget and tool ids,
// dropdown tools use `NSMenuToolbarItem` where AppKit provides it, and the
// retained action target translates clicks through the shared toolbar rules
// into `ToolActivated`/`ToolToggled`/`ToolDropdown`. AppKit has no vertical
// toolbar, so a vertical request answers
// `UnsupportedCapability("toolbar_vertical")`; overflow and hover stay
// AppKit-owned (no bridge), which the lane reports as capability gaps.
//
// Context menus use AppKit's own `NSView.menu`: the right-click
// hit-test lands on the widget's view, and selecting an entry runs the same
// `MenuItemSelected` target the menu bar uses. Collection widgets carry the
// menu on their hit-testing table view as well, and row drag/drop reports
// `DragStarted`/`Dropped` from the table bridge over the shared contract.
//
// System tray / status items are application-level services
// outside the widget tree, exactly as the shared contract defines them: each
// `TrayIconSpec` becomes one `NSStatusItem` in
// `NSStatusBar.systemStatusBar`, the tooltip maps to the item button's
// tooltip, `visible` maps to `NSStatusItem.visible`, and an existing portable
// `MenuId` is attached as the item's `NSMenu` so selections dispatch the
// shared `UiEvent::MenuItemSelected` through the ordinary menu-item targets
// (menu reuse, no parallel menu tree). A click on a menu-less item dispatches
// `UiEvent::Clicked` with the tray id in the `widget_id` slot - the GTK
// StatusNotifierItem `Activate` mapping - while an item that carries a menu
// lets AppKit pop that menu, which is the platform's own click behaviour.
// Removal and backend drop call `removeStatusItem:` so no status item
// outlives its owner. The shared trait has no capability query, so the
// capability report is the typed
// `GuiError::UnsupportedCapability("tray_icon")` refusal when the shared
// status bar is unavailable (`NATIVE_GUI_DISABLE_SYSTEM_TRAY` forces it, mirroring
// the GTK probe).
//
// The shared accessibility metadata is applied through the
// `NSAccessibility` selectors: `setAccessibilityLabel:` for the name,
// `setAccessibilityHelp:` for the description, and `setAccessibilityRole:`
// for the kinds where AppKit derives no meaningful role (`Container`, `Canvas`,
// `LinkLabel`); standard controls keep their class-derived role. The mapping
// is selector-sensitive, so `docs/backlog.md` tracks the live macOS
// smoke that captures the accessibility evidence in the macOS CI lane.
//
// The collection controls (ListView, TreeView, DataList, DataGrid) map to
// `NSTableView`/`NSOutlineView` inside an `NSScrollView`, driven by a
// runtime-declared `NativeGuiTableBridge` data source/delegate: the bridge
// answers `numberOfRowsInTableView:`/`tableView:objectValueForTableColumn:row:`
// for the flat kinds and `outlineView:numberOfChildrenOfItem:`/`child:ofItem:`
// for the tree, reports `SelectionChanged`/`MultiSelectionChanged` from
// `tableViewSelectionDidChange:` and `Activated` from the table's
// `doubleAction`, and implements the row drag/drop data-source methods over a
// custom pasteboard type. The table-view bridge is selector-sensitive and
// cannot be exercised from a non-macOS host, so the live macOS smoke is
// Frozen leading rows float as group rows; frozen columns fail with a typed
// `GuiError::UnsupportedCapability` instead of silently doing nothing;
// DataGrid cell-range selection has full parity through cell/column selection
// delegates and cell highlighting;
// `VulkanCanvas` reports the missing `vulkan_surface` capability.
//
// Coordinates: the shared model uses top-left coordinates, AppKit views use a
// bottom-left origin. Each widget keeps its desired top-left frame
// (`x, y, width, height`, relative to its parent); the backend converts it to
// an AppKit frame whenever the frame is applied. The canvas view overrides
// `isFlipped` so its own drawing space is top-left as well.
//
// All AppKit calls must run on the main thread.

// Modernized to objc2, objc2-foundation, and objc2-app-kit.
#![warn(unsafe_op_in_unsafe_fn)]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use native_gui_core::backend_support::grid_selection;

#[cfg(feature = "webview")]
mod webview;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle, NSEventModifierFlags,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize};

#[allow(non_camel_case_types)]
type id = *mut AnyObject;
#[allow(non_upper_case_globals)]
const nil: id = core::ptr::null_mut();
#[allow(clippy::upper_case_acronyms)]
type BOOL = Bool;
const YES: Bool = Bool::YES;
const NO: Bool = Bool::NO;
type Class = AnyClass;

/// Thread-safe event wake constants for AppKit event loop integration.
#[allow(dead_code)]
const NS_EVENT_TYPE_APPLICATION_DEFINED: usize = 15;
#[allow(dead_code)]
const NS_EVENT_SUBTYPE_TASK_WAKE: i16 = 0x574B; // 'WK'

pub type CocoaBackend = MacosBackend;

#[allow(non_snake_case)]
unsafe fn NSApp() -> id {
    msg_send![class!(NSApplication), sharedApplication]
}

struct ClassDecl {
    builder: ClassBuilder,
}

impl ClassDecl {
    fn new(name: &str, superclass: &'static AnyClass) -> Option<Self> {
        let c_name = std::ffi::CString::new(name).ok()?;
        let builder = ClassBuilder::new(&c_name, superclass)?;
        Some(Self { builder })
    }

    fn add_ivar<T: objc2::encode::Encode>(&mut self, name: &str) {
        let c_name = std::ffi::CString::new(name).expect("valid ivar name");
        self.builder.add_ivar::<T>(&c_name);
    }

    unsafe fn add_method<T, F>(&mut self, sel: Sel, func: F)
    where
        T: objc2::Message + ?Sized,
        F: objc2::runtime::MethodImplementation<Callee = T>,
    {
        // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
        unsafe {
            self.builder.add_method(sel, func);
        }
    }

    fn register(self) -> &'static AnyClass {
        self.builder.register()
    }
}

trait IvarExt {
    unsafe fn get_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str) -> &T;
    unsafe fn set_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str, value: T);
}

impl IvarExt for AnyObject {
    unsafe fn get_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str) -> &T {
        // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
        unsafe {
            let c_name = std::ffi::CString::new(name).expect("valid ivar name");
            let cls = self.class() as *const AnyClass as *mut AnyClass;
            let ivar = class_getInstanceVariable(cls, c_name.as_ptr());
            assert!(!ivar.is_null(), "ivar {} not found", name);
            let offset = ivar_getOffset(ivar);
            let ptr = (self as *const AnyObject as *const u8).offset(offset) as *const T;
            &*ptr
        }
    }

    unsafe fn set_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str, value: T) {
        // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
        unsafe {
            let c_name = std::ffi::CString::new(name).expect("valid ivar name");
            let cls = self.class() as *const AnyClass as *mut AnyClass;
            let ivar = class_getInstanceVariable(cls, c_name.as_ptr());
            assert!(!ivar.is_null(), "ivar {} not found", name);
            let offset = ivar_getOffset(ivar);
            let ptr = (self as *const AnyObject as *mut u8).offset(offset) as *mut T;
            *ptr = value;
        }
    }
}

impl IvarExt for *mut AnyObject {
    unsafe fn get_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str) -> &T {
        // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
        unsafe {
            let obj = &**self;
            <AnyObject as IvarExt>::get_ivar(obj, name)
        }
    }

    unsafe fn set_ivar<T: Copy + objc2::encode::Encode>(&self, name: &str, value: T) {
        // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
        unsafe {
            let obj = &**self;
            <AnyObject as IvarExt>::set_ivar(obj, name, value)
        }
    }
}

extern "C" {
    fn class_getInstanceVariable(
        cls: *mut AnyClass,
        name: *const std::os::raw::c_char,
    ) -> *mut std::ffi::c_void;
    fn ivar_getOffset(ivar: *mut std::ffi::c_void) -> isize;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {
    static NSForegroundColorAttributeName: id;
    static NSBackgroundColorAttributeName: id;
    static NSUnderlineStyleAttributeName: id;
    static NSStrikethroughStyleAttributeName: id;
    static NSLinkAttributeName: id;
    static NSFontAttributeName: id;
    static NSParagraphStyleAttributeName: id;
    static NSPasteboardURLReadingFileURLsOnlyKey: id;
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C-unwind" {
    #[link_name = "NSAccessibilityPostNotification"]
    fn appkit_post_accessibility_notification(element: id, notification: id);
    #[link_name = "NSAccessibilityPostNotificationWithUserInfo"]
    fn appkit_post_accessibility_notification_with_user_info(
        element: id,
        notification: id,
        user_info: id,
    );
}

#[cfg(feature = "widgets-canvas")]
#[allow(clippy::duplicated_attributes)]
#[link(name = "Metal", kind = "framework")]
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut std::ffi::c_void;
}

fn class_get(name: &str) -> Option<&'static AnyClass> {
    let c_name = std::ffi::CString::new(name).ok()?;
    AnyClass::get(&c_name)
}

use native_gui_core::access::AccessibleRole;
use native_gui_core::artprov::{ArtCapabilities, IconRole, IconSize, IconSource, StockIcon};
use native_gui_core::drag::{
    DragCapabilities, DragPayload, DragPayloadKind, DragSessionId, DragSourceOptions,
    DragTargetOptions, DropCancelReason, DropEffect,
};
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::{AccessibleNotification, UiEvent};
use native_gui_core::menus::{MenuId, MenuItemId};
use native_gui_core::pickers::{
    ColorDialogData, FontDescriptor, FontDialogData, FontEffects, FontWeight, Rgba,
};
use native_gui_core::theme::{Theme, ThemeCapabilities, ThemeMode, ThemeOverride};
use native_gui_core::timer::{TimerCapabilities, TimerId, TimerSpec, TimerStopPolicy};
use native_gui_core::toolbar::{
    self, ToolDisplay, ToolId, ToolSpec, ToolbarItem, ToolbarOrientation,
};
use native_gui_core::tray::{TrayIconId, TrayIconSpec};
use native_gui_core::ui::{Backend, VulkanCanvasHandle};
use native_gui_core::widgets::{
    AlertLevel, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, Color, ColumnSpec,
    ContainerDirection, ContainerWrap, FileChooserMode, ImageFit, LabelAlignment, LabelWrap,
    TextRun, TreeItem, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};
#[cfg(feature = "widgets-canvas")]
use native_gui_core::widgets::{CanvasPrimitive, CanvasRect};
use native_gui_core::windowing::{Stacking, WindowCapabilities, WindowOptions};

/// `NSButtonType` values used by checkbox/radio buttons.
#[cfg(feature = "widgets-choice")]
const NS_BUTTON_TYPE_SWITCH: u64 = 3;
#[cfg(feature = "widgets-choice")]
const NS_BUTTON_TYPE_RADIO: u64 = 4;
/// `NSControlStateValue` values.
const NS_CONTROL_STATE_OFF: i64 = 0;
const NS_CONTROL_STATE_ON: i64 = 1;
/// Action-target kinds shared by the `NativeGuiActionTarget` ObjC class.
const ACTION_KIND_CLICKED: u64 = 0;
const ACTION_KIND_MENU_ITEM: u64 = 1;
const ACTION_KIND_LINK: u64 = 2;
const ACTION_KIND_FILE_CHOOSER: u64 = 3;
const ACTION_KIND_ALERT: u64 = 4;
const ACTION_KIND_CALENDAR: u64 = 8;
/// Colour and font chooser buttons open the shared `NSColorPanel` /
/// `NSFontPanel`.
const ACTION_KIND_COLOR_DIALOG: u64 = 6;
const ACTION_KIND_FONT_DIALOG: u64 = 7;
/// Toolbar tool click; the tool is resolved from the sender's item
/// identifier, not from ivars.
const ACTION_KIND_TOOLBAR_TOOL: u64 = 5;
/// Tray icon click. The tray id fills the first ivar and is
/// reported in `UiEvent::Clicked.widget_id`, the same slot mapping the GTK
/// StatusNotifierItem `Activate` handler uses, because the portable event has
/// no tray-specific variant.
const ACTION_KIND_TRAY_CLICK: u64 = 9;
/// SpinBox stepper action (companion text field pointer in `second`).
const ACTION_KIND_SPIN_BOX: u64 = 10;
/// SpinBox text field action (stepper pointer in `second`).
const ACTION_KIND_SPIN_BOX_FIELD: u64 = 11;
/// Slider value change action.
const ACTION_KIND_SLIDER: u64 = 12;
/// Checkbox and RadioButton toggle action.
const ACTION_KIND_TOGGLED: u64 = 13;
/// `NSVariableStatusItemLength`: the status item sizes itself to its content.
const NS_VARIABLE_STATUS_ITEM_LENGTH: f64 = -1.0;
/// `NSEventMaskLeftMouseUp`, i.e. `1 << NSEventTypeLeftMouseUp` (the event
/// type is 2, so the mask is 4): the click a menu-less status item reports.
/// An item that carries a menu lets AppKit pop that menu instead.
const NS_EVENT_MASK_LEFT_MOUSE_UP: u64 = 1 << 2;
#[cfg(feature = "widgets-canvas")]
const NS_TRACKING_AREA_MOUSE_MOVED: u64 = 1 << 1;
#[cfg(feature = "widgets-canvas")]
const NS_TRACKING_AREA_ACTIVE_IN_KEY_WINDOW: u64 = 1 << 4;
#[cfg(feature = "widgets-canvas")]
const NS_TRACKING_AREA_IN_VISIBLE_RECT: u64 = 1 << 7;
/// Largest accepted edge (in pixels) of a raw square icon raster, so a
/// mis-detected buffer cannot ask AppKit for an absurd bitmap.
const TRAY_ICON_MAX_SIDE: u32 = 1024;
/// `NSImagePosition`'s `NSImageLeft`: keeps a button's title beside its art.
/// AppKit `NSCellImagePosition::NSImageLeft` is 2 (`NSImageOnly` is 1).
const NS_IMAGE_LEFT: u64 = 2;
/// `NSImageOnly`: the button shows its image without the title.
const NS_IMAGE_ONLY: u64 = 1;
/// `NSWindowToolbarStyleExpanded`: title on its own row so a busy toolbar
/// does not truncate the window title (gui_markdown_editor, gui_widget_toolbar).
const NS_WINDOW_TOOLBAR_STYLE_EXPANDED: u64 = 1;

/// True when `ch` is a typographic arrow or triangle often used as a button
/// glyph. Pairing those characters with an `IconRole` stock image doubles
/// the mark (example browser "Launch example", photo gallery nav buttons).
fn is_decorative_glyph(ch: char) -> bool {
    matches!(
        ch,
        '<' | '>'
            | '«'
            | '»'
            | '‹'
            | '›'
            | '◀'
            | '▶'
            | '◁'
            | '▷'
            | '◄'
            | '►'
            | '◂'
            | '▸'
            | '▴'
            | '▾'
            | '▲'
            | '▼'
            | '△'
            | '▽'
            | '⬅'
            | '➡'
            | '➔'
            | '➜'
    ) || ('\u{2190}'..='\u{21FF}').contains(&ch)
}

/// Title with leading decorative glyphs (and the spaces after them) removed.
fn title_without_leading_glyphs(title: &str) -> &str {
    let mut rest = title.trim_start();
    while let Some(ch) = rest.chars().next() {
        if is_decorative_glyph(ch) {
            rest = rest[ch.len_utf8()..].trim_start();
        } else {
            break;
        }
    }
    rest
}

/// True when the title is only arrows/triangles (e.g. "<", play triangle).
fn title_is_only_decorative(title: &str) -> bool {
    !title.trim().is_empty() && title_without_leading_glyphs(title).is_empty()
}

/// When a button has both a stock image and a title that already starts
/// with a matching glyph, hide the glyph (or the whole title if it is only
/// a glyph) so AppKit does not draw the mark twice.
unsafe fn apply_button_image_title(view: id) {
    // SAFETY: The caller keeps AppKit work on the main thread and `view` is a live NSButton.
    unsafe {
        let image: id = msg_send![view, image];
        let title: id = msg_send![view, title];
        let title_str = if title == nil {
            String::new()
        } else {
            nsstring_to_string(title)
        };
        if image == nil {
            return;
        }
        if title_str.trim().is_empty() || title_is_only_decorative(&title_str) {
            let _: () = msg_send![view, setImagePosition: NS_IMAGE_ONLY];
            return;
        }
        let stripped = title_without_leading_glyphs(&title_str);
        if stripped != title_str.as_str() {
            let new_title = make_nsstring(stripped);
            let _: () = msg_send![view, setTitle: new_title];
            release_object(new_title);
        }
        let _: () = msg_send![view, setImagePosition: NS_IMAGE_LEFT];
    }
}
/// `NSAlertFirstButtonReturn`: `NSAlert::runModal` answer for the first button.
const NS_ALERT_FIRST_BUTTON_RETURN: i64 = 1000;
/// `NSModalResponseOK`: `NSSavePanel`/`NSOpenPanel` answer for OK.
const NS_MODAL_RESPONSE_OK: i64 = 1;
/// `NSAlertStyle` values (warning, informational, critical).
const NS_ALERT_STYLE_WARNING: i64 = 0;
const NS_ALERT_STYLE_INFORMATIONAL: i64 = 1;
const NS_ALERT_STYLE_CRITICAL: i64 = 2;
/// Narrowest natural width (points) of a text push button.
const BUTTON_MIN_WIDTH: i32 = 64;
/// `NSDatePickerStyleClockAndCalendar`.
const NS_DATE_PICKER_STYLE_CLOCK_AND_CALENDAR: u64 = 1;
/// `NSDatePickerElementFlagYearMonthDay`; excludes the time-of-day elements.
const NS_DATE_PICKER_ELEMENTS_YEAR_MONTH_DAY: u64 = 0x00e0;
#[cfg(any(feature = "widgets-canvas", feature = "widgets-media"))]
/// `NSCompositingOperationSourceOver`, used when drawing canvas and cover images.
const NS_COMPOSITING_OPERATION_SOURCE_OVER: i64 = 2;
/// Pasteboard type for plain UTF-8 text (`NSPasteboardTypeString`).
const PASTEBOARD_TYPE_STRING: &str = "public.utf8-plain-text";
/// Custom pasteboard type carrying one dragged row index per pasteboard item.
const ROW_PASTEBOARD_TYPE: &str = "rs.native-gui.table-row";
/// `NSDragOperation` values used by the row drag/drop bridge.
const NS_DRAG_OPERATION_NONE: u64 = 0;
const NS_DRAG_OPERATION_MOVE: u64 = 16;
/// `NSTableViewGridStyleMask` solid horizontal + vertical grid lines.
const NS_TABLE_GRID_LINES: u64 = 3;
/// `NSBezelBorder`: the scroll-view frame Interface Builder gives tables and
/// text views. AppKit's `NSNoBorder` default leaves an empty list or text
/// area invisible on the white window background of current macOS.
const NS_BEZEL_BORDER: u64 = 2;
/// `NSTableViewAnimationEffectNone`: keyed row splices apply
/// structurally without animating.
const NS_TABLE_ANIMATION_NONE: u64 = 0;
/// Default row height for the collection tables (AppKit's default is 17 pt).
const TABLE_ROW_HEIGHT: f64 = 22.0;
/// Header height of the `NSTableHeaderView` shown by the columned list
/// contract so the `ColumnSpec` titles render.
const TABLE_HEADER_HEIGHT: f64 = 24.0;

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

fn scroll_document_size(
    viewport: Frame,
    children: &[Frame],
    vertical: bool,
    horizontal: bool,
) -> (i32, i32) {
    let content_width = children
        .iter()
        .map(|child| child.x.saturating_add(child.width).max(0))
        .max()
        .unwrap_or(0);
    let content_height = children
        .iter()
        .map(|child| child.y.saturating_add(child.height).max(0))
        .max()
        .unwrap_or(0);
    (
        if horizontal {
            viewport.width.max(content_width)
        } else {
            viewport.width
        },
        if vertical {
            viewport.height.max(content_height)
        } else {
            viewport.height
        },
    )
}

/// Reads a progress label ("80%", "80" or "0.8") as a 0-100 value, the way
/// the GTK and Win32 backends read the label they are created with.
#[cfg(feature = "widgets-range")]
fn progress_percent_from_text(text: Option<&str>) -> Option<f64> {
    let trimmed = text?.trim();
    if let Some(percent) = trimmed.strip_suffix('%') {
        return percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value.clamp(0.0, 100.0));
    }
    let value = trimmed.parse::<f64>().ok()?;
    let percent = if value <= 1.0 { value * 100.0 } else { value };
    Some(percent.clamp(0.0, 100.0))
}

fn default_size(kind: WidgetKind) -> (i32, i32) {
    match kind {
        WidgetKind::Window => (800, 600),
        WidgetKind::Container => (400, 300),
        WidgetKind::Button => (100, 32),
        WidgetKind::Label => (200, 20),
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextInput => (240, 24),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::Checkbox | WidgetKind::RadioButton => (140, 24),
        #[cfg(feature = "widgets-range")]
        WidgetKind::Slider => (240, 24),
        #[cfg(feature = "widgets-range")]
        WidgetKind::SpinBox => (100, 24),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Separator => (200, 1),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::GroupBox => (320, 200),
        #[cfg(feature = "widgets-range")]
        WidgetKind::ProgressBar => (240, 20),
        #[cfg(feature = "widgets-text")]
        WidgetKind::TextArea | WidgetKind::RichText => (320, 160),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::ComboBox => (240, 24),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::Tabs => (400, 240),
        #[cfg(feature = "widgets-media")]
        WidgetKind::Image => (200, 200),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::DatePicker => (160, 24),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::Calendar => (280, 200),
        #[cfg(feature = "widgets-text")]
        WidgetKind::LinkLabel => (200, 20),
        #[cfg(feature = "widgets-containers")]
        WidgetKind::SplitPane => (400, 300),
        #[cfg(feature = "widgets-data")]
        WidgetKind::ListView | WidgetKind::DataList => (240, 200),
        #[cfg(feature = "widgets-choice")]
        WidgetKind::MultiSelect => (240, 200),
        #[cfg(feature = "widgets-data")]
        WidgetKind::TreeView => (240, 220),
        #[cfg(feature = "widgets-data")]
        WidgetKind::DataGrid => (400, 200),
        #[cfg(feature = "widgets-pickers")]
        WidgetKind::FileChooserDialog | WidgetKind::ColorDialog | WidgetKind::FontDialog => {
            (220, 36)
        }
        #[cfg(feature = "widgets-containers")]
        WidgetKind::AlertDialog => (180, 40),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas | WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => (320, 240),
        _ => (200, 24),
    }
}

/// Splits `extent` points into two split-view panes around a `divider`:
/// the first takes `ratio` percent of the free space,
/// the second the remainder, each at least 1 pt. Optional pane
/// minima shrink the requested share so an inspector floor is honoured (M4).
/// `SplitPane` with a 72/28 ratio still honours an inspector floor (M4).
fn plan_split_with_mins(
    extent: i32,
    divider: i32,
    ratio: u8,
    min_first: i32,
    min_second: i32,
) -> (i32, i32) {
    let free = (extent - divider.max(0)).max(2);
    let min_first = min_first.clamp(1, free - 1);
    let min_second = min_second.clamp(1, free - 1);
    if min_first + min_second > free {
        return (min_first, free - min_first);
    }
    let first = (free * i32::from(ratio.min(100)) / 100).clamp(min_first, free - min_second);
    (first, free - first)
}

fn default_position(kind: WidgetKind) -> (i32, i32) {
    match kind {
        WidgetKind::Window => (100, 100),
        _ => (20, 20),
    }
}

/// Default spacing between automatically laid-out siblings (the Win32
/// `AUTO_LAYOUT_GAP`).
const FLOW_GAP: i32 = 8;
/// Band reserved for an `NSBox` group title above its flowed children.
#[cfg(feature = "widgets-containers")]
const GROUPBOX_TITLE_INSET: i32 = 24;
/// Width of the `NSStepper` half of a composite SpinBox.
#[cfg(feature = "widgets-range")]
const SPIN_STEPPER_WIDTH: i32 = 19;

/// Parents whose children the Cocoa lane lays out automatically: AppKit has
/// no box layout, so without this every child sat at the shared default
/// origin on top of its siblings. Split panes, tab views, and
/// toolbars arrange their own children natively.
fn is_flow_parent(kind: WidgetKind) -> bool {
    #[cfg(feature = "widgets-containers")]
    if kind == WidgetKind::GroupBox {
        return true;
    }
    matches!(kind, WidgetKind::Window | WidgetKind::Container)
}

/// Children that stretch across the parent's cross axis unless sized
/// explicitly (GTK box / Win32 flow parity).
fn fills_cross_axis(kind: WidgetKind) -> bool {
    #[cfg(feature = "widgets-choice")]
    if kind == WidgetKind::MultiSelect {
        return true;
    }
    if kind == WidgetKind::Container {
        return true;
    }
    #[cfg(feature = "widgets-containers")]
    if matches!(
        kind,
        WidgetKind::GroupBox | WidgetKind::SplitPane | WidgetKind::Tabs | WidgetKind::Separator
    ) {
        return true;
    }
    #[cfg(feature = "widgets-data")]
    if matches!(
        kind,
        WidgetKind::ListView | WidgetKind::DataList | WidgetKind::DataGrid | WidgetKind::TreeView
    ) {
        return true;
    }
    false
}

/// One child as the flow planner sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FlowChild {
    id: WidgetId,
    /// Frame of a child the app positioned explicitly; such children are
    /// never moved or resized, but count toward the content size.
    anchored: Option<Frame>,
    explicit_size: bool,
    fills_cross: bool,
    /// Grows along the main axis when it is the parent's only child (a
    /// root container filling its window).
    grows: bool,
    width: i32,
    height: i32,
    /// `set_min_size` floor per axis; `0` means unconstrained.
    min_width: i32,
    min_height: i32,
}

/// Flow settings of one parent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FlowParams {
    horizontal: bool,
    gap: i32,
    padding: i32,
    /// Extra inset above the content (group-box title band).
    top_inset: i32,
    /// Whether flow children shrink to fit the main axis (false for a
    /// container that scrolls along it).
    shrink: bool,
}

/// Raises each flow child's auto size to its `set_min_size` floor per axis.
/// Called before and after the cross-axis cap, so a floor survives
/// both the natural-size fallback and a cap to a smaller parent box.
fn apply_min_floors(flow: &mut [FlowChild]) {
    for child in flow {
        child.width = child.width.max(child.min_width).max(1);
        child.height = child.height.max(child.min_height).max(1);
    }
}

/// Plans the automatic layout of a parent's children inside `available`
/// (`None` measures the natural content size). Returns the frames of the
/// flow (non-anchored) children and the content size, mirroring the Win32
/// `layout_plan` rules in a reduced form: flow children stack along
/// the direction with `gap` spacing inside `padding`, fill the cross axis
/// when they are containers/collections without an explicit size, shrink
/// proportionally when they overflow, and a lone growable child fills the
/// parent.
#[cfg(test)]
fn plan_flow(
    children: &[FlowChild],
    params: FlowParams,
    available: Option<(i32, i32)>,
) -> (Vec<(WidgetId, Frame)>, (i32, i32)) {
    plan_flow_with_wrap(children, params, ContainerWrap::NoWrap, available)
}

fn plan_flow_with_wrap(
    children: &[FlowChild],
    params: FlowParams,
    wrap: ContainerWrap,
    available: Option<(i32, i32)>,
) -> (Vec<(WidgetId, Frame)>, (i32, i32)) {
    let gap = params.gap.max(0);
    let padding = params.padding.max(0);
    let top = padding + params.top_inset.max(0);
    let inner = available.map(|(width, height)| {
        (
            (width - 2 * padding).max(1),
            (height - top - padding).max(1),
        )
    });
    let horizontal = params.horizontal;
    let main = |w: i32, h: i32| if horizontal { w } else { h };

    let mut flow: Vec<FlowChild> = children
        .iter()
        .filter(|child| child.anchored.is_none())
        .copied()
        .collect();
    apply_min_floors(&mut flow);

    if let Some((inner_width, inner_height)) = inner {
        for child in &mut flow {
            if horizontal {
                child.height = if child.fills_cross && !child.explicit_size {
                    inner_height
                } else {
                    child.height.min(inner_height)
                };
            } else {
                child.width = if child.fills_cross && !child.explicit_size {
                    inner_width
                } else {
                    child.width.min(inner_width)
                };
            }
            child.width = child.width.max(1);
            child.height = child.height.max(1);
        }
        // The cross-axis cap may have cut below a recorded floor: the floor wins.
        apply_min_floors(&mut flow);

        let main_available = main(inner_width, inner_height);
        let gaps = gap * (flow.len() as i32 - 1).max(0);
        let total: i32 = flow.iter().map(|c| main(c.width, c.height)).sum::<i32>() + gaps;
        let is_wrap = matches!(wrap, ContainerWrap::Wrap | ContainerWrap::WrapReverse);
        if !is_wrap && params.shrink && total > main_available && !flow.is_empty() {
            let mut overflow = total - main_available;
            let base: i64 = flow
                .iter()
                .map(|c| i64::from(main(c.width, c.height).max(1)))
                .sum();
            for child in &mut flow {
                let size = main(child.width, child.height).max(1);
                let share = (i64::from(overflow) * i64::from(size) / base.max(1)) as i32;
                // The shrink stage never takes a flow child below its
                // `set_min_size` floor (at least 1 px).
                let floor = main(child.min_width, child.min_height).max(1);
                let take = share.min(size - floor).max(0);
                if horizontal {
                    child.width -= take;
                } else {
                    child.height -= take;
                }
                overflow -= take;
            }
            while overflow > 0 {
                let mut reduced = false;
                for child in &mut flow {
                    if overflow <= 0 {
                        break;
                    }
                    let floor = main(child.min_width, child.min_height).max(1);
                    let over_floor = if horizontal {
                        child.width > floor
                    } else {
                        child.height > floor
                    };
                    if !over_floor {
                        continue;
                    }
                    if horizontal {
                        child.width -= 1;
                    } else {
                        child.height -= 1;
                    }
                    overflow -= 1;
                    reduced = true;
                }
                if !reduced {
                    break;
                }
            }
        } else if total < main_available
            && flow.len() == 1
            && children.len() == 1
            && flow[0].grows
            && !flow[0].explicit_size
        {
            let extra = main_available - total;
            if horizontal {
                flow[0].width += extra;
            } else {
                flow[0].height += extra;
            }
        }
    }

    let is_wrap = matches!(wrap, ContainerWrap::Wrap | ContainerWrap::WrapReverse);
    let mut content_width = 0;
    let mut content_height = 0;
    let mut placements = Vec::with_capacity(flow.len());
    if is_wrap {
        let mut cursor_x = padding;
        let mut cursor_y = top;
        let mut line_cross = 0;
        let max_main = inner
            .map(|(w, h)| if horizontal { w } else { h })
            .unwrap_or(0);
        type WrapLine = (Vec<(WidgetId, i32, i32, i32, i32)>, i32);
        let mut lines: Vec<WrapLine> = Vec::new();
        let mut cur_line: Vec<(WidgetId, i32, i32, i32, i32)> = Vec::new();
        for child in &flow {
            if max_main > 0 {
                if horizontal {
                    if cursor_x + child.width > padding + max_main && cursor_x > padding {
                        lines.push((std::mem::take(&mut cur_line), line_cross));
                        cursor_x = padding;
                        cursor_y += line_cross + gap;
                        line_cross = 0;
                    }
                } else if cursor_y + child.height > top + max_main && cursor_y > top {
                    lines.push((std::mem::take(&mut cur_line), line_cross));
                    cursor_y = top;
                    cursor_x += line_cross + gap;
                    line_cross = 0;
                }
            }
            cur_line.push((child.id, cursor_x, cursor_y, child.width, child.height));
            if horizontal {
                cursor_x += child.width + gap;
                line_cross = line_cross.max(child.height);
            } else {
                cursor_y += child.height + gap;
                line_cross = line_cross.max(child.width);
            }
        }
        if !cur_line.is_empty() {
            lines.push((cur_line, line_cross));
        }
        let total_cross: i32 =
            lines.iter().map(|(_, c)| *c).sum::<i32>() + gap * (lines.len() as i32 - 1).max(0);
        if wrap == ContainerWrap::WrapReverse {
            let mut cross_cursor = if horizontal { top } else { padding };
            let span = if horizontal {
                inner
                    .map(|(_, h)| h)
                    .unwrap_or(total_cross)
                    .max(total_cross)
            } else {
                inner
                    .map(|(w, _)| w)
                    .unwrap_or(total_cross)
                    .max(total_cross)
            };
            for (items, lc) in lines {
                let line_pos = (if horizontal { top } else { padding }) + span
                    - (cross_cursor - if horizontal { top } else { padding })
                    - lc;
                for (id, x, y, w, h) in items {
                    let (fx, fy) = if horizontal {
                        (x, line_pos)
                    } else {
                        (line_pos, y)
                    };
                    content_width = content_width.max(fx + w);
                    content_height = content_height.max(fy + h);
                    placements.push((
                        id,
                        Frame {
                            x: fx,
                            y: fy,
                            width: w,
                            height: h,
                        },
                    ));
                }
                cross_cursor += lc + gap;
            }
        } else {
            for (items, _) in lines {
                for (id, x, y, w, h) in items {
                    content_width = content_width.max(x + w);
                    content_height = content_height.max(y + h);
                    placements.push((
                        id,
                        Frame {
                            x,
                            y,
                            width: w,
                            height: h,
                        },
                    ));
                }
            }
        }
    } else {
        let mut cursor = if horizontal { padding } else { top };
        for child in &flow {
            let (x, y) = if horizontal {
                (cursor, top)
            } else {
                (padding, cursor)
            };
            cursor += main(child.width, child.height) + gap;
            content_width = content_width.max(x + child.width);
            content_height = content_height.max(y + child.height);
            placements.push((
                child.id,
                Frame {
                    x,
                    y,
                    width: child.width,
                    height: child.height,
                },
            ));
        }
    }
    for frame in children.iter().filter_map(|child| child.anchored) {
        content_width = content_width.max(frame.x + frame.width);
        content_height = content_height.max(frame.y + frame.height);
    }
    (
        placements,
        (content_width + padding, content_height + padding),
    )
}

/// Builds the indented-text fallback for a TreeView without `tree_items`:
/// each non-blank line is a node, nested under the closest preceding line
/// with less indentation (the GTK/Win32 lanes show the same text as
/// indented rows).
fn tree_items_from_text(text: &str) -> Vec<TreeItem> {
    fn attach(roots: &mut Vec<TreeItem>, path: &[usize], item: TreeItem) -> usize {
        let mut level = roots;
        for &index in path {
            level = &mut level[index].children;
        }
        level.push(item);
        level.len() - 1
    }
    let mut roots: Vec<TreeItem> = Vec::new();
    // (indent, index) chain of the currently open ancestors.
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for line in text.lines() {
        let label = line.trim();
        if label.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        while stack.last().is_some_and(|&(open, _)| open >= indent) {
            stack.pop();
        }
        let path: Vec<usize> = stack.iter().map(|&(_, index)| index).collect();
        let index = attach(&mut roots, &path, TreeItem::new(label));
        stack.push((indent, index));
    }
    roots
}

/// Controls that AppKit can enable, disable, and font-style directly; a lane
/// mapping capability rather than a shared applicability row.
fn is_control(kind: WidgetKind) -> bool {
    #[cfg(feature = "widgets-media")]
    if kind == WidgetKind::Image {
        return true;
    }
    #[cfg(feature = "widgets-range")]
    if matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
        return true;
    }
    #[cfg(feature = "widgets-choice")]
    if matches!(
        kind,
        WidgetKind::Checkbox | WidgetKind::RadioButton | WidgetKind::ComboBox
    ) {
        return true;
    }
    #[cfg(feature = "widgets-containers")]
    if kind == WidgetKind::AlertDialog {
        return true;
    }
    #[cfg(feature = "widgets-text")]
    if kind == WidgetKind::TextInput {
        return true;
    }
    if matches!(kind, WidgetKind::Button | WidgetKind::Label) {
        return true;
    }
    #[cfg(feature = "widgets-pickers")]
    if matches!(
        kind,
        WidgetKind::DatePicker
            | WidgetKind::Calendar
            | WidgetKind::FileChooserDialog
            | WidgetKind::ColorDialog
            | WidgetKind::FontDialog
    ) {
        return true;
    }
    false
}

/// Rejects `property` when `kind` is outside its shared applicability row
/// : the allowed-kind lists live in [`WidgetProperty`], never here.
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
/// crate exposing every constant. A live macOS smoke test
/// compares the role a view reports against this table.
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
/// class-derived role is the correct native mapping for that kind.
///
/// The accessibility design makes portably overriding derived roles a non-goal, so
/// only the kinds without a meaningful derived role are overridden: the plain
/// `NSView` container and the custom canvas view derive nothing, and the
/// borderless `NSButton` used for links would otherwise announce as a
/// button. `FileChooserDialog`/`AlertDialog` keep the derived button role
/// because the native object is a trigger, not the dialog.
fn role_override_for_kind(kind: WidgetKind) -> Option<&'static str> {
    match kind {
        WidgetKind::Container => Some(ns_role_string(AccessibleRole::Container)),
        #[cfg(feature = "widgets-canvas")]
        WidgetKind::Canvas => Some(ns_role_string(AccessibleRole::Canvas)),
        #[cfg(feature = "widgets-text")]
        WidgetKind::LinkLabel => Some(ns_role_string(AccessibleRole::Link)),
        _ => None,
    }
}

/// Applies the shared accessibility metadata through the
/// `NSAccessibility` selectors: `setAccessibilityLabel:` for the name,
/// `setAccessibilityHelp:` for the description, and `setAccessibilityRole:`
/// where [`role_override_for_kind`] returns one.
unsafe fn apply_accessible_metadata(view: id, spec: &WidgetSpec) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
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
        #[cfg(feature = "widgets-canvas")]
        if spec.kind == WidgetKind::Canvas {
            // A leaf drawing surface: standard controls are accessibility
            // elements already, so the custom view opts in explicitly and the
            // applied label/role are actually exposed to VoiceOver.
            let _: () = msg_send![view, setAccessibilityElement: YES];
        }
    }
}

thread_local! {
    /// Events pushed by Objective-C target/action and delegate callbacks.
    /// AppKit delivers callbacks on the main thread — the same thread that
    /// drives `poll_event`/`wait_event` — so a thread-local queue is the
    /// simplest safe bridge between Objective-C and the backend.
    static BRIDGED_EVENTS: RefCell<VecDeque<UiEvent>> = const { RefCell::new(VecDeque::new()) };
    /// Last reported content frame size per window widget id, to prevent infinite
    /// `WindowResized` notification loops when `setContentSize:` is called.
    static WINDOW_LAST_SIZES: RefCell<HashMap<u64, (i32, i32)>> = RefCell::new(HashMap::new());
    /// Last reported divider position and total extent per split pane widget id.
    static SPLIT_LAST_POSITIONS: RefCell<HashMap<u64, (i32, i32)>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// Depth of programmatic table selection changes in progress; see
    /// [`without_selection_echo`].
    static SELECTION_ECHO_SUPPRESSED: Cell<u32> = const { Cell::new(0) };
}

/// Runs `apply` with the table selection echo suppressed. A programmatic
/// `selectRowIndexes:` makes AppKit post `tableViewSelectionDidChange:`
/// synchronously, but it is not a user action: like the GTK and Win32
/// lanes, `set_selected_index` / `set_selected_indices` stay silent, so an
/// app that mirrors its state into a list never hears its own change back.
fn without_selection_echo<R>(apply: impl FnOnce() -> R) -> R {
    SELECTION_ECHO_SUPPRESSED.with(|depth| depth.set(depth.get() + 1));
    let result = apply();
    SELECTION_ECHO_SUPPRESSED.with(|depth| depth.set(depth.get().saturating_sub(1)));
    result
}

/// Whether a programmatic table selection change is in progress.
fn selection_echo_suppressed() -> bool {
    SELECTION_ECHO_SUPPRESSED.with(|depth| depth.get() > 0)
}

#[cfg(feature = "widgets-canvas")]
thread_local! {
    /// Depth of programmatic `MacosBackend::set_focus` transitions in progress;
    /// prevents `metal_canvas_{become,resign}_first_responder` from duplicating
    /// `FocusChanged` events already emitted by `set_focus`.
    static FOCUS_BRIDGE_SUPPRESSED: Cell<u32> = const { Cell::new(0) };
}

#[cfg(feature = "widgets-canvas")]
fn without_focus_bridge_echo<R>(apply: impl FnOnce() -> R) -> R {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            FOCUS_BRIDGE_SUPPRESSED.with(|depth| depth.set(depth.get().saturating_sub(1)));
        }
    }
    FOCUS_BRIDGE_SUPPRESSED.with(|depth| depth.set(depth.get() + 1));
    let _guard = Guard;
    apply()
}

#[cfg(feature = "widgets-canvas")]
fn focus_bridge_suppressed() -> bool {
    FOCUS_BRIDGE_SUPPRESSED.with(|depth| depth.get() > 0)
}

thread_local! {
    /// Target URLs for `LinkLabel` widgets, read by the action bridge when a
    /// link is clicked (`LinkActivated`).
    static LINK_URLS: RefCell<HashMap<u64, String>> = RefCell::new(HashMap::new());
}

#[cfg(feature = "widgets-canvas")]
thread_local! {
    /// Latest `CanvasScene` per canvas widget id; `NativeGuiCanvasView` replays it
    /// in `drawRect:` and `set_canvas_scene` requests a redraw.
    static CANVAS_SCENES: RefCell<HashMap<u64, native_gui_core::CanvasScene>> =
        RefCell::new(HashMap::new());
    /// Latest raster surface per canvas widget id.
    static CANVAS_SURFACES: RefCell<HashMap<u64, native_gui_core::CanvasSurface>> =
        RefCell::new(HashMap::new());
    /// Native Metal canvas handles per widget id.
    static METAL_CANVAS_HANDLES: RefCell<HashMap<u64, native_gui_core::ui::MetalCanvasHandle>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Title (alert message) and severity per `AlertDialog` widget id; the
    /// action bridge reads it when the dialog button is activated.
    static ALERT_INFO: RefCell<HashMap<u64, (String, AlertLevel)>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Latest date-value month observed for each graphical Calendar picker.
    /// NSDatePicker exposes date changes but no month-navigation-only action.
    static CALENDAR_VISIBLE_MONTHS: RefCell<HashMap<u64, (i32, u32)>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// Picker mode per `FileChooserDialog` widget id; the action
    /// bridge reads it when the button is activated.
    static FILE_CHOOSER_MODES: RefCell<HashMap<u64, FileChooserMode>> =
        RefCell::new(HashMap::new());
}

thread_local! {
    /// External file-drop targets (`set_file_drop_target`, Finder drops):
    /// the widget's native view pointers (document and outer views) mapped
    /// to its widget id. The window delegate hit-tests a drop and walks the
    /// superview chain to the innermost registered widget.
    static FILE_DROP_VIEWS: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
    /// Window widgets registered as file-drop targets themselves; they catch
    /// drops that land outside every registered child view.
    static FILE_DROP_WINDOWS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

thread_local! {
    /// Native drag drop targets (`set_drag_target_options`):
    /// the widget's native view pointers mapped to its widget id.
    static NATIVE_DRAG_TARGET_VIEWS: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
    /// Window widgets registered as native drag targets themselves.
    static NATIVE_DRAG_TARGET_WINDOWS: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    /// Registered drag target options per widget id.
    static NATIVE_DRAG_TARGET_OPTIONS: RefCell<HashMap<u64, DragTargetOptions>> = RefCell::new(HashMap::new());
    /// Registered drag source options per widget id.
    static NATIVE_DRAG_SOURCES: RefCell<HashMap<u64, DragSourceOptions>> = RefCell::new(HashMap::new());
    /// Active in-process drag session id.
    static ACTIVE_COCOA_DRAG_SESSION: RefCell<Option<DragSessionId>> = const { RefCell::new(None) };
    /// Active drag source widget id.
    static ACTIVE_COCOA_DRAG_SOURCE: RefCell<Option<WidgetId>> = const { RefCell::new(None) };
    /// Monotonic drag session id generator.
    static NEXT_COCOA_DRAG_SESSION_ID: RefCell<u64> = const { RefCell::new(0) };
    /// Last hovered drop target widget during drag, for exit routing.
    static LAST_COCOA_DRAG_TARGET: RefCell<Option<u64>> = const { RefCell::new(None) };
}

/// AppKit's `NSDragOperationCopy` (`NS_DRAG_OPERATION_NONE` is shared with
/// the row-drag bridge).
const NS_DRAG_OPERATION_COPY: u64 = 1;
/// AppKit's `NSDragOperationLink`.
const NS_DRAG_OPERATION_LINK: u64 = 2;

/// Legacy filenames pasteboard type, read when file URLs are unavailable.
const NS_FILENAMES_PBOARD_TYPE: &str = "NSFilenamesPboardType";
/// `NSPasteboardTypeFileURL` (macOS 10.13+).
const NS_PASTEBOARD_TYPE_FILE_URL: &str = "public.file-url";

/// Resolves which registered widget receives a file drop: the first view in
/// `chain` (hit view first, then its superviews) registered as a file-drop
/// target, else the window itself when it is registered.
fn resolve_file_drop_target(chain: &[usize], window_id: u64) -> Option<u64> {
    let from_views = FILE_DROP_VIEWS.with(|views| {
        let views = views.borrow();
        chain.iter().find_map(|view| views.get(view).copied())
    });
    from_views.or_else(|| {
        FILE_DROP_WINDOWS
            .with(|windows| windows.borrow().contains(&window_id))
            .then_some(window_id)
    })
}

/// Whether any widget currently accepts external file drops.
fn file_drop_targets_registered() -> bool {
    FILE_DROP_VIEWS.with(|views| !views.borrow().is_empty())
        || FILE_DROP_WINDOWS.with(|windows| !windows.borrow().is_empty())
}

/// Forgets every file-drop registration of `widget_id` (disable or remove).
fn forget_file_drop_target(widget_id: u64) {
    FILE_DROP_VIEWS.with(|views| views.borrow_mut().retain(|_, id| *id != widget_id));
    FILE_DROP_WINDOWS.with(|windows| windows.borrow_mut().remove(&widget_id));
}

/// Resolves which registered widget receives a native drag: the first view in
/// `chain` registered as a drag target, else the window itself when registered.
fn resolve_native_drop_target(chain: &[usize], window_id: u64) -> Option<u64> {
    let from_views = NATIVE_DRAG_TARGET_VIEWS.with(|views| {
        let views = views.borrow();
        chain.iter().find_map(|view| views.get(view).copied())
    });
    from_views.or_else(|| {
        NATIVE_DRAG_TARGET_WINDOWS
            .with(|windows| windows.borrow().contains(&window_id))
            .then_some(window_id)
    })
}

/// Whether any widget currently accepts native drag drops.
fn native_drag_targets_registered() -> bool {
    NATIVE_DRAG_TARGET_OPTIONS.with(|opts| !opts.borrow().is_empty())
}

/// Forgets every native drag target registration of `widget_id`.
fn forget_native_drag_target(widget_id: u64) {
    NATIVE_DRAG_TARGET_VIEWS.with(|views| views.borrow_mut().retain(|_, id| *id != widget_id));
    NATIVE_DRAG_TARGET_WINDOWS.with(|windows| windows.borrow_mut().remove(&widget_id));
    NATIVE_DRAG_TARGET_OPTIONS.with(|opts| opts.borrow_mut().remove(&widget_id));
    LAST_COCOA_DRAG_TARGET.with(|target| {
        if *target.borrow() == Some(widget_id) {
            *target.borrow_mut() = None;
        }
    });
}

fn registered_custom_mimes() -> Vec<String> {
    NATIVE_DRAG_TARGET_OPTIONS.with(|opts| {
        let mut mimes = Vec::new();
        for target_options in opts.borrow().values() {
            for kind in &target_options.kinds {
                if let DragPayloadKind::Custom { mime } = kind {
                    if !mimes.contains(mime) {
                        mimes.push(mime.clone());
                    }
                }
            }
        }
        mimes
    })
}

fn get_or_create_active_drag_session() -> DragSessionId {
    ACTIVE_COCOA_DRAG_SESSION.with(|s| match *s.borrow() {
        Some(existing) => existing,
        None => {
            let next = NEXT_COCOA_DRAG_SESSION_ID.with(|id| {
                let mut v = id.borrow_mut();
                *v = v.saturating_add(1);
                *v
            });
            let sid = DragSessionId(next);
            *s.borrow_mut() = Some(sid);
            sid
        }
    })
}

fn compatible_offered_types(
    target_kinds: &[DragPayloadKind],
    pasteboard_types: &[String],
) -> Vec<String> {
    target_kinds
        .iter()
        .map(|k| k.mime_type().to_string())
        .filter(|mime| {
            if pasteboard_types.is_empty() {
                true
            } else if mime == "text/plain" {
                pasteboard_types.iter().any(|t| {
                    t == PASTEBOARD_TYPE_STRING
                        || t == "NSStringPboardType"
                        || t == "text/plain"
                        || t == "public.utf8-plain-text"
                })
            } else {
                pasteboard_types.iter().any(|t| t == mime)
            }
        })
        .collect()
}

fn drop_effect_to_ns_drag_operation(effect: DropEffect) -> u64 {
    match effect {
        DropEffect::Copy => NS_DRAG_OPERATION_COPY,
        DropEffect::Move => NS_DRAG_OPERATION_MOVE,
        DropEffect::Link => NS_DRAG_OPERATION_LINK,
        DropEffect::None => NS_DRAG_OPERATION_NONE,
    }
}

/// The registered native drag target widget under a drag in the delegate's window, if any.
unsafe fn dragging_native_drop_target(
    this: id,
    info: id,
) -> Option<(u64, (i32, i32), DragTargetOptions)> {
    // SAFETY: AppKit invokes the window delegate on the main thread with a live NSDraggingInfo.
    unsafe {
        if info == nil {
            return None;
        }
        let window_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let window: id = msg_send![info, draggingDestinationWindow];
        if window == nil {
            return None;
        }
        let content: id = msg_send![window, contentView];
        if content == nil {
            return None;
        }
        let location: NSPoint = msg_send![info, draggingLocation];
        let superview: id = msg_send![content, superview];
        let point: NSPoint = if superview != nil {
            msg_send![superview, convertPoint: location, fromView: nil]
        } else {
            location
        };
        let mut chain = Vec::new();
        let hit_view: id = msg_send![content, hitTest: point];
        let deepest_view = hit_view;
        let mut curr_view = hit_view;
        while curr_view != nil {
            chain.push(curr_view as usize);
            curr_view = msg_send![curr_view, superview];
        }
        let target_id = resolve_native_drop_target(&chain, window_id)?;
        let options =
            NATIVE_DRAG_TARGET_OPTIONS.with(|opts| opts.borrow().get(&target_id).cloned())?;
        let pos = if target_id == window_id || deepest_view == nil {
            (location.x as i32, location.y as i32)
        } else {
            let local: NSPoint = msg_send![deepest_view, convertPoint: location, fromView: nil];
            (local.x as i32, local.y as i32)
        };
        Some((target_id, pos, options))
    }
}

/// Types present on a dragging pasteboard.
unsafe fn dragging_pasteboard_types(pasteboard: id) -> Vec<String> {
    // SAFETY: AppKit passes a live NSPasteboard on the main thread.
    unsafe {
        let mut result = Vec::new();
        if pasteboard == nil {
            return result;
        }
        let types: id = msg_send![pasteboard, types];
        if types != nil {
            let count: usize = msg_send![types, count];
            for i in 0..count {
                let item: id = msg_send![types, objectAtIndex: i];
                let s = nsstring_to_string(item);
                if !s.is_empty() {
                    result.push(s);
                }
            }
        }
        result
    }
}

/// Reads text or custom MIME bytes from the dragging pasteboard matching `kinds`.
unsafe fn extract_payload_from_pasteboard(
    pasteboard: id,
    kinds: &[DragPayloadKind],
) -> DragPayload {
    // SAFETY: AppKit passes a live NSPasteboard on the main thread; data is copied before returning.
    unsafe {
        if pasteboard != nil {
            for kind in kinds {
                match kind {
                    DragPayloadKind::Custom { mime } => {
                        let type_str = make_nsstring(mime);
                        let data: id = msg_send![pasteboard, dataForType: type_str];
                        release_object(type_str);
                        if data != nil {
                            let len: usize = msg_send![data, length];
                            let bytes_ptr: *const u8 = msg_send![data, bytes];
                            let bytes = if !bytes_ptr.is_null() && len > 0 {
                                std::slice::from_raw_parts(bytes_ptr, len).to_vec()
                            } else {
                                Vec::new()
                            };
                            return DragPayload::Custom {
                                mime: mime.clone(),
                                bytes,
                            };
                        }
                    }
                    DragPayloadKind::Text => {
                        let type_str = make_nsstring(PASTEBOARD_TYPE_STRING);
                        let ns_str: id = msg_send![pasteboard, stringForType: type_str];
                        release_object(type_str);
                        if ns_str != nil {
                            let text = nsstring_to_string(ns_str);
                            return DragPayload::Text { text };
                        }
                    }
                }
            }
        }
        DragPayload::Text {
            text: String::new(),
        }
    }
}

/// Filesystem paths on a dragging pasteboard: file URLs (decoded by
/// `-[NSURL path]`), falling back to the legacy filenames property list.
unsafe fn dragging_file_paths(info: id) -> Vec<String> {
    // SAFETY: AppKit passes a live NSDraggingInfo on the main thread; the pasteboard, arrays, and NSURL/NSString objects it returns are autoreleased and only borrowed for this synchronous read.
    unsafe {
        let mut paths = Vec::new();
        if info == nil {
            return paths;
        }
        let pasteboard: id = msg_send![info, draggingPasteboard];
        if pasteboard == nil {
            return paths;
        }
        let url_class: id = msg_send![class!(NSURL), class];
        let classes: id = msg_send![class!(NSArray), arrayWithObject: url_class];
        let yes: id = msg_send![class!(NSNumber), numberWithBool: YES];
        let options: id = msg_send![
            class!(NSDictionary),
            dictionaryWithObject: yes,
            forKey: NSPasteboardURLReadingFileURLsOnlyKey,
        ];
        let urls: id = msg_send![pasteboard, readObjectsForClasses: classes, options: options];
        if urls != nil {
            let count: usize = msg_send![urls, count];
            for index in 0..count {
                let url: id = msg_send![urls, objectAtIndex: index];
                if url == nil {
                    continue;
                }
                let is_file: BOOL = msg_send![url, isFileURL];
                if is_file != YES {
                    continue;
                }
                let path: id = msg_send![url, path];
                let path = nsstring_to_string(path);
                if !path.is_empty() {
                    paths.push(path);
                }
            }
        }
        if paths.is_empty() {
            let legacy = make_nsstring(NS_FILENAMES_PBOARD_TYPE);
            let names: id = msg_send![pasteboard, propertyListForType: legacy];
            release_object(legacy);
            if names != nil {
                let is_array: BOOL = msg_send![names, isKindOfClass: class!(NSArray)];
                if is_array == YES {
                    let count: usize = msg_send![names, count];
                    for index in 0..count {
                        let name: id = msg_send![names, objectAtIndex: index];
                        let path = nsstring_to_string(name);
                        if !path.is_empty() {
                            paths.push(path);
                        }
                    }
                }
            }
        }
        paths
    }
}

/// The registered widget under a drag in the delegate's window, if any.
unsafe fn dragging_file_drop_target(this: id, info: id) -> Option<u64> {
    // SAFETY: AppKit invokes the window delegate on the main thread with a live NSDraggingInfo; the window, its views, and their superview chain stay alive for this synchronous hit test.
    unsafe {
        let window_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let mut chain = Vec::new();
        if info != nil {
            let window: id = msg_send![info, draggingDestinationWindow];
            if window != nil {
                let content: id = msg_send![window, contentView];
                if content != nil {
                    let location: NSPoint = msg_send![info, draggingLocation];
                    let superview: id = msg_send![content, superview];
                    let point: NSPoint = if superview != nil {
                        msg_send![superview, convertPoint: location, fromView: nil]
                    } else {
                        location
                    };
                    let mut view: id = msg_send![content, hitTest: point];
                    while view != nil {
                        chain.push(view as usize);
                        view = msg_send![view, superview];
                    }
                }
            }
        }
        resolve_file_drop_target(&chain, window_id)
    }
}

/// `draggingEntered:` on the window delegate: routes file drops and native drag sessions.
unsafe extern "C-unwind" fn handle_window_dragging_entered(this: id, _cmd: Sel, info: id) -> u64 {
    // SAFETY: AppKit invokes this NSDraggingDestination method on the main thread with a live delegate and NSDraggingInfo.
    unsafe {
        if dragging_file_drop_target(this, info).is_some() && !dragging_file_paths(info).is_empty()
        {
            return NS_DRAG_OPERATION_COPY;
        }
        if let Some((target_id, pos, options)) = dragging_native_drop_target(this, info) {
            let pasteboard: id = if info != nil {
                msg_send![info, draggingPasteboard]
            } else {
                nil
            };
            let pasteboard_types = dragging_pasteboard_types(pasteboard);
            let offered = compatible_offered_types(&options.kinds, &pasteboard_types);
            if offered.is_empty() && !pasteboard_types.is_empty() {
                return NS_DRAG_OPERATION_NONE;
            }
            let session = get_or_create_active_drag_session();
            LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = Some(target_id));
            push_bridged_event(UiEvent::DragEntered {
                target: WidgetId(target_id),
                session,
                position: pos,
                offered,
            });
            return drop_effect_to_ns_drag_operation(options.effect);
        }
        NS_DRAG_OPERATION_NONE
    }
}

/// `draggingUpdated:` on the window delegate: updates file drops and native drag sessions.
unsafe extern "C-unwind" fn handle_window_dragging_updated(this: id, _cmd: Sel, info: id) -> u64 {
    // SAFETY: AppKit invokes this NSDraggingDestination method on the main thread with a live delegate and NSDraggingInfo.
    unsafe {
        if dragging_file_drop_target(this, info).is_some() && !dragging_file_paths(info).is_empty()
        {
            return NS_DRAG_OPERATION_COPY;
        }
        if let Some((target_id, pos, options)) = dragging_native_drop_target(this, info) {
            let last = LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow());
            let session = get_or_create_active_drag_session();
            if last != Some(target_id) {
                if let Some(old) = last {
                    push_bridged_event(UiEvent::DragExited {
                        target: WidgetId(old),
                        session,
                    });
                }
                LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = Some(target_id));
                let pasteboard: id = if info != nil {
                    msg_send![info, draggingPasteboard]
                } else {
                    nil
                };
                let pasteboard_types = dragging_pasteboard_types(pasteboard);
                let offered = compatible_offered_types(&options.kinds, &pasteboard_types);
                push_bridged_event(UiEvent::DragEntered {
                    target: WidgetId(target_id),
                    session,
                    position: pos,
                    offered,
                });
            } else {
                push_bridged_event(UiEvent::DragMoved {
                    target: WidgetId(target_id),
                    session,
                    position: pos,
                });
            }
            return drop_effect_to_ns_drag_operation(options.effect);
        }
        if let Some(old) = LAST_COCOA_DRAG_TARGET.with(|t| t.borrow_mut().take()) {
            let session = get_or_create_active_drag_session();
            push_bridged_event(UiEvent::DragExited {
                target: WidgetId(old),
                session,
            });
        }
        NS_DRAG_OPERATION_NONE
    }
}

/// `draggingExited:` on the window delegate.
unsafe extern "C-unwind" fn handle_window_dragging_exited(_this: id, _cmd: Sel, _info: id) {
    if let Some(old) = LAST_COCOA_DRAG_TARGET.with(|t| t.borrow_mut().take()) {
        let session = get_or_create_active_drag_session();
        push_bridged_event(UiEvent::DragExited {
            target: WidgetId(old),
            session,
        });
    }
}

/// `prepareForDragOperation:`: accept only drops that still resolve.
unsafe extern "C-unwind" fn handle_window_prepare_for_drag(this: id, _cmd: Sel, info: id) -> BOOL {
    // SAFETY: AppKit invokes this NSDraggingDestination method on the main thread with a live delegate and NSDraggingInfo.
    unsafe {
        if dragging_file_drop_target(this, info).is_some() {
            return YES;
        }
        if dragging_native_drop_target(this, info).is_some() {
            return YES;
        }
        NO
    }
}

/// `performDragOperation:`: reports `UiEvent::FilesDropped` or `UiEvent::DragDropped` for the target.
unsafe extern "C-unwind" fn handle_window_perform_drag(this: id, _cmd: Sel, info: id) -> BOOL {
    // SAFETY: AppKit invokes this NSDraggingDestination method on the main thread with a live delegate and NSDraggingInfo.
    unsafe {
        if let Some(widget_id) = dragging_file_drop_target(this, info) {
            let paths = dragging_file_paths(info);
            if !paths.is_empty() {
                push_bridged_event(UiEvent::FilesDropped {
                    widget_id: WidgetId(widget_id),
                    paths,
                });
                return YES;
            }
        }
        if let Some((target_id, pos, options)) = dragging_native_drop_target(this, info) {
            let pasteboard: id = if info != nil {
                msg_send![info, draggingPasteboard]
            } else {
                nil
            };
            let payload = extract_payload_from_pasteboard(pasteboard, &options.kinds);
            let session = ACTIVE_COCOA_DRAG_SESSION
                .with(|s| s.borrow_mut().take())
                .unwrap_or(DragSessionId(1));
            ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
            LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = None);
            push_bridged_event(UiEvent::DragDropped {
                target: WidgetId(target_id),
                session,
                position: pos,
                payload,
                effect: options.effect,
            });
            return YES;
        }
        NO
    }
}

fn push_bridged_event(event: UiEvent) {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().push_back(event));
}

fn link_action_event(widget_id: u64) -> Option<UiEvent> {
    let url = LINK_URLS.with(|urls| urls.borrow().get(&widget_id).cloned())?;
    Some(UiEvent::LinkActivated {
        widget_id: WidgetId(widget_id),
        url,
    })
}

fn drain_bridged_events() -> Vec<UiEvent> {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().drain(..).collect())
}

/// Drops any pending `WindowResized` events for `window_id` from the bridged
/// Objective-C queue so stale intermediate sizes (such as AppKit toolbar
/// chrome transitions or pre-`set_size` frames) do not overwrite the window's
/// active size when events are pumped.
fn discard_bridged_window_resizes(window_id: WidgetId) {
    BRIDGED_EVENTS.with(|queue| {
        queue.borrow_mut().retain(|event| {
            !matches!(event, UiEvent::WindowResized { widget_id, .. } if *widget_id == window_id)
        });
    });
}

/// Action handler shared by button action targets and menu-item targets; the
/// target object's ivars carry `(kind, first_id, second_id)`.
unsafe extern "C-unwind" fn handle_action(this: id, _cmd: Sel, sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let kind: u64 = *this.get_ivar("nativeGuiKind");
        let first: u64 = *this.get_ivar("nativeGuiFirstId");
        let second: u64 = *this.get_ivar("nativeGuiSecondId");
        let event = match kind {
            ACTION_KIND_CLICKED => UiEvent::Clicked {
                widget_id: WidgetId(first),
            },
            ACTION_KIND_TOGGLED => {
                let target_view = if sender != nil {
                    sender
                } else {
                    second as usize as id
                };
                let checked = if target_view != nil {
                    let state: i64 = msg_send![target_view, state];
                    state == NS_CONTROL_STATE_ON
                } else {
                    false
                };
                UiEvent::Toggled {
                    widget_id: WidgetId(first),
                    checked,
                }
            }
            ACTION_KIND_MENU_ITEM => UiEvent::MenuItemSelected {
                menu_id: MenuId(first),
                item_id: MenuItemId(second),
            },
            // A tray icon is not a widget, so it has no `WidgetId` of its own;
            // the shared event surface carries the tray id in that slot
            // (identical to the GTK backend's `UiEvent::Clicked` mapping).
            ACTION_KIND_TRAY_CLICK => UiEvent::Clicked {
                widget_id: WidgetId(first),
            },
            // Issue #121: Emit `LinkActivated` only; `Ui::dispatch_event` owns
            // opt-in `link_auto_open` and `validate_external_url`.
            ACTION_KIND_LINK => match link_action_event(first) {
                Some(event) => event,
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
            ACTION_KIND_COLOR_DIALOG => {
                open_color_panel(WidgetId(first));
                return;
            }
            ACTION_KIND_FONT_DIALOG => {
                open_font_panel(WidgetId(first));
                return;
            }
            ACTION_KIND_ALERT => {
                show_alert_dialog_for(WidgetId(first));
                // Modal, matching the Win32 alert-button behaviour: the
                // activation itself produces no `UiEvent`.
                return;
            }
            ACTION_KIND_CALENDAR => {
                handle_calendar_action(WidgetId(first), sender);
                return;
            }
            ACTION_KIND_TOOLBAR_TOOL => {
                // The tool is resolved from the sender's minted identifier,
                // so no per-item target state is needed.
                let identifier: id = msg_send![sender, itemIdentifier];
                if let Some((widget_id, tool_id)) =
                    parse_toolbar_tool_identifier(&nsstring_to_string(identifier))
                {
                    handle_toolbar_tool_click(widget_id, tool_id);
                }
                return;
            }
            ACTION_KIND_SPIN_BOX => {
                let field = second as usize as id;
                if field != nil {
                    let _: () = msg_send![field, takeIntegerValueFrom: sender];
                }
                let value: i64 = msg_send![sender, integerValue];
                UiEvent::ValueChanged {
                    widget_id: WidgetId(first),
                    value: value as i32,
                }
            }
            ACTION_KIND_SPIN_BOX_FIELD => {
                let stepper = second as usize as id;
                let Some(event) = commit_spin_box_field(first, sender, stepper) else {
                    return;
                };
                event
            }
            ACTION_KIND_SLIDER => {
                let value: i64 = msg_send![sender, integerValue];
                UiEvent::ValueChanged {
                    widget_id: WidgetId(first),
                    value: value as i32,
                }
            }
            _ => return,
        };
        push_bridged_event(event);
    }
}

/// Double-click handler for clickable images: `NSClickGestureRecognizer`
/// instances wired to this selector report `Activated`, keeping the
/// click-then-activate order the GTK lane produces.
unsafe extern "C-unwind" fn handle_image_activated(this: id, _cmd: Sel, _sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let first: u64 = unsafe { *this.get_ivar("nativeGuiFirstId") };
    push_bridged_event(UiEvent::Activated {
        widget_id: WidgetId(first),
        index: None,
    });
}

unsafe extern "C-unwind" fn handle_window_will_close(this: id, _cmd: Sel, _notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        push_bridged_event(UiEvent::WindowClosed {
            widget_id: WidgetId(widget_id),
        });
    }
}

unsafe extern "C-unwind" fn handle_window_should_close(this: id, _cmd: Sel, _window: id) -> BOOL {
    // SAFETY: AppKit invokes this delegate on the main thread; the delegate's widget and guard ivars remain live for the callback.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let guarded: u64 = *this.get_ivar("nativeGuiCloseGuard");
        if guarded != 0 {
            push_bridged_event(UiEvent::CloseRequested {
                widget_id: WidgetId(widget_id),
            });
            NO
        } else {
            YES
        }
    }
}

unsafe extern "C-unwind" fn handle_window_did_resize(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if notification == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let window: id = msg_send![notification, object];
        if window == nil {
            return;
        }
        let content_view: id = msg_send![window, contentView];
        if content_view == nil {
            return;
        }
        let bounds: NSRect = msg_send![content_view, frame];
        let w = bounds.size.width.round() as i32;
        let h = bounds.size.height.round() as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let changed = WINDOW_LAST_SIZES.with(|sizes| {
            let mut sizes = sizes.borrow_mut();
            if let Some(&(last_w, last_h)) = sizes.get(&widget_id) {
                if last_w == w && last_h == h {
                    return false;
                }
            }
            sizes.insert(widget_id, (w, h));
            true
        });
        if changed {
            push_bridged_event(UiEvent::WindowResized {
                widget_id: WidgetId(widget_id),
                width: w,
                height: h,
            });
        }
    }
}

/// `NSSplitViewDelegate` handler: reports continuous or final split pane divider movements
/// as [`UiEvent::SplitPaneMoved`].
unsafe extern "C-unwind" fn handle_split_view_did_resize_subviews(
    this: id,
    _cmd: Sel,
    notification: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if notification == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let split: id = msg_send![notification, object];
        if split == nil {
            return;
        }
        let subviews: id = msg_send![split, subviews];
        if subviews == nil {
            return;
        }
        let count: u64 = msg_send![subviews, count];
        if count == 0 {
            return;
        }
        let first: id = msg_send![subviews, objectAtIndex: 0u64];
        if first == nil {
            return;
        }
        let first_frame: NSRect = msg_send![first, frame];
        let split_frame: NSRect = msg_send![split, frame];
        let is_vertical: BOOL = msg_send![split, isVertical];
        let (pos, extent) = if is_vertical == YES {
            (first_frame.size.width as i32, split_frame.size.width as i32)
        } else {
            (
                first_frame.size.height as i32,
                split_frame.size.height as i32,
            )
        };
        if extent > 0 {
            let changed = SPLIT_LAST_POSITIONS.with(|pos_map| {
                let mut map = pos_map.borrow_mut();
                if let Some(&(last_pos, last_ext)) = map.get(&widget_id) {
                    if last_pos == pos && last_ext == extent {
                        return false;
                    }
                }
                map.insert(widget_id, (pos, extent));
                true
            });
            if changed {
                push_bridged_event(UiEvent::SplitPaneMoved {
                    widget_id: WidgetId(widget_id),
                    position: pos,
                    extent,
                });
            }
        }
    }
}

thread_local! {
    /// Colour-dialog preferences per widget; the panel opens with `initial`
    /// and the accepted colour is remembered here so reopening starts where
    /// the user finished.
    static COLOR_DIALOG_DATA: RefCell<HashMap<u64, ColorDialogData>> =
        RefCell::new(HashMap::new());
    /// Font-dialog preferences per widget.
    static FONT_DIALOG_DATA: RefCell<HashMap<u64, FontDialogData>> =
        RefCell::new(HashMap::new());
    /// The one open colour/font panel session; the shared `NSColorPanel` and
    /// `NSFontPanel` serve a single widget at a time.
    static PICKER_SESSION: RefCell<Option<PickerSession>> = const { RefCell::new(None) };
    /// Process-wide panel target/delegate (AppKit holds delegates weakly).
    static PICKER_TARGET: RefCell<Option<usize>> = const { RefCell::new(None) };
}

/// State of the open colour or font panel.
enum PickerSession {
    Color {
        widget_id: WidgetId,
        last: Option<Rgba>,
    },
    Font {
        widget_id: WidgetId,
        last: Option<(FontDescriptor, FontEffects)>,
    },
}

/// Registers the panel target class: `changeColor:` and `changeFont:` carry
/// live edits, `windowWillClose:` finalizes the session.
fn picker_target_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiPickerTarget") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiPickerTarget", class!(NSObject))
        .expect("NativeGuiPickerTarget class registration");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(changeColor:),
            handle_change_color as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(changeFont:),
            handle_change_font as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(windowWillClose:),
            handle_picker_will_close as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

unsafe fn picker_target() -> id {
    let existing = PICKER_TARGET.with(|slot| *slot.borrow());
    if let Some(address) = existing {
        return address as id;
    }
    let target: id = msg_send![picker_target_class(), new];
    PICKER_TARGET.with(|slot| *slot.borrow_mut() = Some(target as usize));
    target
}

/// Converts an `NSColor` to sRGB `Rgba`; `None` for colours without an sRGB
/// representation (for example pattern colours).
unsafe fn ns_color_to_rgba(color: id) -> Option<Rgba> {
    if color == nil {
        return None;
    }
    let space: id = msg_send![class!(NSColorSpace), sRGBColorSpace];
    let converted: id = msg_send![color, colorUsingColorSpace: space];
    if converted == nil {
        return None;
    }
    let (mut r, mut g, mut b, mut a) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let _: () = msg_send![
        converted,
        getRed: &mut r as *mut f64,
        green: &mut g as *mut f64,
        blue: &mut b as *mut f64,
        alpha: &mut a as *mut f64
    ];
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Rgba::new(channel(r), channel(g), channel(b), channel(a)))
}

unsafe fn rgba_to_ns_color(color: Rgba) -> id {
    let space: id = msg_send![class!(NSColorSpace), sRGBColorSpace];
    let components = [
        f64::from(color.r) / 255.0,
        f64::from(color.g) / 255.0,
        f64::from(color.b) / 255.0,
        f64::from(color.a) / 255.0,
    ];
    msg_send![
        class!(NSColor),
        colorWithColorSpace: space,
        components: components.as_ptr(),
        count: 4usize
    ]
}

/// `NSFontManager` weight scale (0-15) for a portable weight step.
fn ns_font_weight(weight: FontWeight) -> isize {
    match weight {
        FontWeight::Thin => 3,
        FontWeight::Light => 4,
        FontWeight::Regular => 5,
        FontWeight::Medium => 6,
        FontWeight::Semibold => 8,
        FontWeight::Bold => 9,
        FontWeight::Black => 11,
    }
}

fn font_weight_from_ns(weight: isize) -> FontWeight {
    match weight {
        i if i <= 3 => FontWeight::Thin,
        4 => FontWeight::Light,
        5 => FontWeight::Regular,
        6 => FontWeight::Medium,
        7 | 8 => FontWeight::Semibold,
        9 | 10 => FontWeight::Bold,
        _ => FontWeight::Black,
    }
}

const NS_ITALIC_FONT_MASK: usize = 1;
const NS_BOLD_FONT_MASK: usize = 2;

/// Builds the `NSFont` a panel opens with from a portable descriptor.
unsafe fn descriptor_to_ns_font(descriptor: &FontDescriptor) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let manager: id = msg_send![class!(NSFontManager), sharedFontManager];
        let family = make_nsstring(&descriptor.family);
        let traits: usize = if descriptor.italic {
            NS_ITALIC_FONT_MASK
        } else {
            0
        };
        let font: id = msg_send![
            manager,
            fontWithFamily: family,
            traits: traits,
            weight: ns_font_weight(descriptor.weight),
            size: f64::from(descriptor.size_pt)
        ];
        release_object(family);
        if font != nil {
            return font;
        }
        msg_send![class!(NSFont), systemFontOfSize: f64::from(descriptor.size_pt)]
    }
}

/// Reads family, size, weight, and slant back from an `NSFont`.
unsafe fn ns_font_to_descriptor(font: id) -> Option<FontDescriptor> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        if font == nil {
            return None;
        }
        let manager: id = msg_send![class!(NSFontManager), sharedFontManager];
        let family: id = msg_send![font, familyName];
        let family = nsstring_to_string(family);
        if family.is_empty() {
            return None;
        }
        let size: f64 = msg_send![font, pointSize];
        let weight: isize = msg_send![manager, weightOfFont: font];
        let traits: usize = msg_send![manager, traitsOfFont: font];
        Some(FontDescriptor {
            family,
            size_pt: size as f32,
            weight: font_weight_from_ns(weight),
            italic: traits & NS_ITALIC_FONT_MASK != 0,
        })
    }
}

/// Delivers a live colour edit for the active colour session.
fn picker_color_changed(color: Rgba) {
    let widget_id = PICKER_SESSION.with(|slot| match slot.borrow_mut().as_mut() {
        Some(PickerSession::Color { widget_id, last }) => {
            *last = Some(color);
            Some(*widget_id)
        }
        _ => None,
    });
    if let Some(widget_id) = widget_id {
        push_bridged_event(UiEvent::ColorChanged { widget_id, color });
    }
}

/// Delivers a live font edit, clamped to the dialog's configured size range.
fn picker_font_changed(descriptor: FontDescriptor) {
    let widget_id = PICKER_SESSION.with(|slot| match slot.borrow().as_ref() {
        Some(PickerSession::Font { widget_id, .. }) => Some(*widget_id),
        _ => None,
    });
    let Some(widget_id) = widget_id else {
        return;
    };
    let data = FONT_DIALOG_DATA.with(|map| map.borrow().get(&widget_id.0).cloned());
    let descriptor = match &data {
        Some(data) => FontDescriptor {
            size_pt: data.clamp_size(descriptor.size_pt),
            ..descriptor
        },
        None => descriptor,
    };
    let effects = data.map(|data| data.effects).unwrap_or_default();
    PICKER_SESSION.with(|slot| {
        if let Some(PickerSession::Font { last, .. }) = slot.borrow_mut().as_mut() {
            *last = Some((descriptor.clone(), effects));
        }
    });
    push_bridged_event(UiEvent::FontChanged {
        widget_id,
        descriptor,
    });
}

/// Ends the open session with exactly one final event: the last edited value
/// when the user changed anything (accept), otherwise a cancel. AppKit's
/// shared panels have no OK/Cancel buttons, so closing the panel is the commit.
fn picker_finish() {
    let Some(session) = PICKER_SESSION.with(|slot| slot.borrow_mut().take()) else {
        return;
    };
    match session {
        PickerSession::Color { widget_id, last } => {
            if let Some(color) = last {
                COLOR_DIALOG_DATA.with(|map| {
                    if let Some(data) = map.borrow_mut().get_mut(&widget_id.0) {
                        data.remember_accepted(color);
                    }
                });
            }
            push_bridged_event(UiEvent::ColorSelected {
                widget_id,
                color: last,
            });
        }
        PickerSession::Font { widget_id, last } => {
            if let Some((descriptor, effects)) = &last {
                FONT_DIALOG_DATA.with(|map| {
                    if let Some(data) = map.borrow_mut().get_mut(&widget_id.0) {
                        data.initial = descriptor.clone();
                        data.effects = *effects;
                    }
                });
            }
            push_bridged_event(UiEvent::FontSelected {
                widget_id,
                selection: last,
            });
        }
    }
}

/// Cancels a session whose widget was destroyed without pushing events for a
/// widget that no longer exists.
fn picker_widget_removed(widget_id: WidgetId) {
    PICKER_SESSION.with(|slot| {
        let mut slot = slot.borrow_mut();
        let matches = match slot.as_ref() {
            Some(PickerSession::Color { widget_id: id, .. })
            | Some(PickerSession::Font { widget_id: id, .. }) => *id == widget_id,
            None => false,
        };
        if matches {
            *slot = None;
        }
    });
}

unsafe extern "C-unwind" fn handle_change_color(_this: id, _cmd: Sel, sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let color: id = msg_send![sender, color];
        if let Some(rgba) = ns_color_to_rgba(color) {
            picker_color_changed(rgba);
        }
    }
}

unsafe extern "C-unwind" fn handle_change_font(_this: id, _cmd: Sel, sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let selected: id = msg_send![sender, selectedFont];
        let converted: id = msg_send![sender, convertFont: selected];
        if let Some(descriptor) = ns_font_to_descriptor(converted) {
            picker_font_changed(descriptor);
        }
    }
}

unsafe extern "C-unwind" fn handle_picker_will_close(_this: id, _cmd: Sel, _notification: id) {
    picker_finish();
}

/// Opens the shared `NSColorPanel` for `widget_id`.
fn open_color_panel(widget_id: WidgetId) {
    picker_finish();
    let data = COLOR_DIALOG_DATA.with(|map| map.borrow().get(&widget_id.0).cloned());
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let panel: id = msg_send![class!(NSColorPanel), sharedColorPanel];
        if panel == nil {
            return;
        }
        let target = picker_target();
        PICKER_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(PickerSession::Color {
                widget_id,
                last: None,
            });
        });
        let show_alpha = data.as_ref().is_some_and(|data| data.show_alpha);
        let _: () = msg_send![panel, setShowsAlpha: if show_alpha { YES } else { NO }];
        let _: () = msg_send![panel, setContinuous: YES];
        if let Some(data) = &data {
            let _: () = msg_send![panel, setColor: rgba_to_ns_color(data.initial)];
        }
        let _: () = msg_send![panel, setTarget: target];
        let _: () = msg_send![panel, setAction: sel!(changeColor:)];
        let _: () = msg_send![panel, setDelegate: target];
        let _: () = msg_send![panel, makeKeyAndOrderFront: nil];
    }
}

/// Opens the shared `NSFontPanel` for `widget_id`.
fn open_font_panel(widget_id: WidgetId) {
    picker_finish();
    let data = FONT_DIALOG_DATA.with(|map| map.borrow().get(&widget_id.0).cloned());
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let manager: id = msg_send![class!(NSFontManager), sharedFontManager];
        let panel: id = msg_send![manager, fontPanel: YES];
        if panel == nil {
            return;
        }
        let target = picker_target();
        PICKER_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(PickerSession::Font {
                widget_id,
                last: None,
            });
        });
        if let Some(data) = &data {
            let font = descriptor_to_ns_font(&data.initial);
            let _: () = msg_send![manager, setSelectedFont: font, isMultiple: NO];
        }
        let _: () = msg_send![manager, setTarget: target];
        let _: () = msg_send![manager, setAction: sel!(changeFont:)];
        let _: () = msg_send![panel, setDelegate: target];
        let _: () = msg_send![panel, makeKeyAndOrderFront: nil];
    }
}

/// Returns the process-wide action target class, registering it on first use.
fn action_target_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiActionTarget") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiActionTarget", class!(NSObject))
        .expect("NativeGuiActionTarget class registration");
    decl.add_ivar::<u64>("nativeGuiKind");
    decl.add_ivar::<u64>("nativeGuiFirstId");
    decl.add_ivar::<u64>("nativeGuiSecondId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(nativeGuiHandleAction:),
            handle_action as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(nativeGuiHandleImageActivated:),
            handle_image_activated as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(validateToolbarItem:),
            validate_toolbar_item as unsafe extern "C-unwind" fn(id, Sel, id) -> BOOL,
        );
    }
    decl.register()
}

/// Returns the process-wide window delegate class, registering it on first use.
fn window_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiWindowDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiWindowDelegate", class!(NSObject))
        .expect("NativeGuiWindowDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    decl.add_ivar::<u64>("nativeGuiCloseGuard");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(windowWillClose:),
            handle_window_will_close as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(windowShouldClose:),
            handle_window_should_close as unsafe extern "C-unwind" fn(id, Sel, id) -> BOOL,
        );
        decl.add_method(
            sel!(windowDidResize:),
            handle_window_did_resize as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        // NSWindow forwards NSDraggingDestination messages to its delegate
        // once the window is registered for dragged types (file drops and native drag).
        decl.add_method(
            sel!(draggingEntered:),
            handle_window_dragging_entered as unsafe extern "C-unwind" fn(id, Sel, id) -> u64,
        );
        decl.add_method(
            sel!(draggingUpdated:),
            handle_window_dragging_updated as unsafe extern "C-unwind" fn(id, Sel, id) -> u64,
        );
        decl.add_method(
            sel!(draggingExited:),
            handle_window_dragging_exited as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(prepareForDragOperation:),
            handle_window_prepare_for_drag as unsafe extern "C-unwind" fn(id, Sel, id) -> BOOL,
        );
        decl.add_method(
            sel!(performDragOperation:),
            handle_window_perform_drag as unsafe extern "C-unwind" fn(id, Sel, id) -> BOOL,
        );
    }
    decl.register()
}

/// Returns the process-wide split view delegate class, registering it on first use.
fn split_view_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiSplitViewDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiSplitViewDelegate", class!(NSObject))
        .expect("NativeGuiSplitViewDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(splitViewDidResizeSubviews:),
            handle_split_view_did_resize_subviews as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// Returns the process-wide appearance observer class, registering it on
/// first use.
fn appearance_observer_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiAppearanceObserver") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiAppearanceObserver", class!(NSObject))
        .expect("NativeGuiAppearanceObserver class registration");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(nativeGuiAppearanceChanged:),
            handle_appearance_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// `AppleInterfaceThemeChangedNotification` handler: the notification carries
/// no payload, so the current effective appearance is resolved and reported
/// as [`UiEvent::ThemeChanged`].
unsafe extern "C-unwind" fn handle_appearance_change(_this: id, _cmd: Sel, _notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if let Some(mode) = effective_theme_mode(NSApp()) {
            push_bridged_event(UiEvent::ThemeChanged {
                mode,
                high_contrast: false,
            });
        }
    }
}

/// Resolves the app's `effectiveAppearance` into a light/dark mode;
/// `None` when AppKit reports no appearance (for example before
/// the app is fully initialized).
unsafe fn effective_theme_mode(app: id) -> Option<ThemeMode> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
}

/// Creates an action-target instance carrying `(kind, first, second)`.
unsafe fn make_action_target(kind: u64, first: u64, second: u64) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let target: id = msg_send![action_target_class(), new];
        (*target).set_ivar("nativeGuiKind", kind);
        (*target).set_ivar("nativeGuiFirstId", first);
        (*target).set_ivar("nativeGuiSecondId", second);
        target
    }
}

/// Creates a retained menu item and its retained action target.
unsafe fn new_native_menu_item(
    menu_id: MenuId,
    item_id: MenuItemId,
    text: &str,
    shortcut: Option<&str>,
) -> GuiResult<(id, id)> {
    // SAFETY: Callers keep AppKit on the main thread; NSStrings, the allocated menu item, and its target are live for their synchronous setup.
    unsafe {
        let (key, modifiers) = match shortcut {
            Some(shortcut) => shortcut_parts(shortcut),
            None => (String::new(), NSEventModifierFlags::empty()),
        };
        let plain = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Plain,
        );
        let title = make_nsstring(&plain);
        let key_string = make_nsstring(&key);
        let uninit: id = msg_send![class!(NSMenuItem), alloc];
        let item: id = msg_send![
            uninit,
            initWithTitle: title,
            action: sel!(nativeGuiHandleAction:),
            keyEquivalent: key_string,
        ];
        release_object(title);
        release_object(key_string);
        if item == nil {
            return Err(GuiError::Backend(
                "macOS backend: NSMenuItem could not be created".to_owned(),
            ));
        }
        let target = make_action_target(ACTION_KIND_MENU_ITEM, menu_id.0, item_id.0);
        let _: () = msg_send![item, setTarget: target];
        let _: () = msg_send![item, setKeyEquivalentModifierMask: modifiers];
        Ok((item, target))
    }
}

/// Collects every `(key, modifiers)` key equivalent in `menu` and its
/// submenus.
unsafe fn collect_key_equivalents(menu: id, used: &mut HashSet<(String, u64)>) {
    // SAFETY: Callers keep AppKit on the main thread; `menu` and its items are live.
    unsafe {
        let count: i64 = msg_send![menu, numberOfItems];
        for index in 0..count {
            let item: id = msg_send![menu, itemAtIndex: index];
            if item == nil {
                continue;
            }
            let key: id = msg_send![item, keyEquivalent];
            let key = nsstring_to_string(key).to_lowercase();
            if !key.is_empty() {
                let mask: NSEventModifierFlags = msg_send![item, keyEquivalentModifierMask];
                used.insert((key, mask.bits() as u64));
            }
            let submenu: id = msg_send![item, submenu];
            if submenu != nil {
                collect_key_equivalents(submenu, used);
            }
        }
    }
}

/// Builds the standard macOS application menu (About, Hide, Hide Others,
/// Show All, Quit) as a menu-bar item. A shortcut the app's own menus already
/// use (for example Ctrl+H for Replace or Ctrl+Q for its Exit item) is left
/// to the app. Quit sends `performClose:` down the responder chain, so the
/// front window closes through the app's own close path (close guards and
/// unsaved-changes prompts still apply) instead of terminating the process.
/// Returns a +1 retained item.
unsafe fn application_menu_item(menu_bar: id) -> id {
    // SAFETY: Callers keep AppKit on the main thread; every object created here is either released below or handed to the caller with a +1 retain.
    unsafe {
        let mut used = HashSet::new();
        collect_key_equivalents(menu_bar, &mut used);
        let process: id = msg_send![class!(NSProcessInfo), processInfo];
        let name: id = msg_send![process, processName];
        let app_name = nsstring_to_string(name);

        let bar_item: id = msg_send![class!(NSMenuItem), new];
        let app_title = make_nsstring(&app_name);
        let app_menu: id = msg_send![class!(NSMenu), alloc];
        let app_menu: id = msg_send![app_menu, initWithTitle: app_title];
        release_object(app_title);

        let command = NSEventModifierFlags::Command;
        let command_option = NSEventModifierFlags::Command | NSEventModifierFlags::Option;
        let entries: [(String, Sel, &str, NSEventModifierFlags); 5] = [
            (
                format!("About {app_name}"),
                sel!(orderFrontStandardAboutPanel:),
                "",
                NSEventModifierFlags::empty(),
            ),
            (format!("Hide {app_name}"), sel!(hide:), "h", command),
            (
                "Hide Others".to_owned(),
                sel!(hideOtherApplications:),
                "h",
                command_option,
            ),
            (
                "Show All".to_owned(),
                sel!(unhideAllApplications:),
                "",
                NSEventModifierFlags::empty(),
            ),
            (
                format!("Quit {app_name}"),
                sel!(performClose:),
                "q",
                command,
            ),
        ];
        for (index, (title, action, key, modifiers)) in entries.into_iter().enumerate() {
            if index == 1 || index == 4 {
                let separator: id = msg_send![class!(NSMenuItem), separatorItem];
                let _: () = msg_send![app_menu, addItem: separator];
            }
            let taken =
                !key.is_empty() && used.contains(&(key.to_owned(), modifiers.bits() as u64));
            let title = make_nsstring(&title);
            let key = make_nsstring(if taken { "" } else { key });
            let item: id = msg_send![class!(NSMenuItem), alloc];
            let item: id =
                msg_send![item, initWithTitle: title, action: action, keyEquivalent: key];
            release_object(title);
            release_object(key);
            let _: () = msg_send![item, setKeyEquivalentModifierMask: modifiers];
            let _: () = msg_send![app_menu, addItem: item];
            release_object(item);
        }
        let _: () = msg_send![bar_item, setSubmenu: app_menu];
        release_object(app_menu);
        bar_item
    }
}

/// Returns whether `menu_bar` already contains a top-level submenu matching
/// `target_title` (ASCII case-insensitive), ignoring access-key markers.
unsafe fn has_submenu_titled(menu_bar: id, target_title: &str) -> bool {
    // SAFETY: Caller keeps AppKit on the main thread and `menu_bar` is a live `NSMenu`.
    unsafe {
        let count: i64 = msg_send![menu_bar, numberOfItems];
        for index in 0..count {
            let item: id = msg_send![menu_bar, itemAtIndex: index];
            if item == nil {
                continue;
            }
            let submenu: id = msg_send![item, submenu];
            if submenu == nil {
                continue;
            }
            let title_ns: id = msg_send![item, title];
            let title = nsstring_to_string(title_ns);
            let plain = native_gui_core::menus::translate_access_keys(
                &title,
                native_gui_core::menus::AccessKeyStyle::Plain,
            );
            if plain.eq_ignore_ascii_case(target_title) {
                return true;
            }
        }
        false
    }
}

/// Builds the standard macOS `Edit` menu (Undo, Redo, Cut, Copy, Paste, Select
/// All) wired to the responder chain so `Cmd+Z` / `Cmd+Shift+Z` / `Cmd+X` /
/// `Cmd+C` / `Cmd+V` / `Cmd+A` work inside `NSTextField` and `NSTextView`
/// even when the application does not define its own `Edit` menu. Shortcuts
/// already claimed by the app's own menus are left alone.
/// Returns a +1 retained item.
unsafe fn default_edit_menu_item(menu_bar: id) -> id {
    // SAFETY: Callers keep AppKit on the main thread; every object created here is either released below or handed to the caller with a +1 retain.
    unsafe {
        let mut used = HashSet::new();
        collect_key_equivalents(menu_bar, &mut used);

        let bar_item: id = msg_send![class!(NSMenuItem), new];
        let edit_title = make_nsstring("Edit");
        let _: () = msg_send![bar_item, setTitle: edit_title];
        let edit_menu: id = msg_send![class!(NSMenu), alloc];
        let edit_menu: id = msg_send![edit_menu, initWithTitle: edit_title];
        release_object(edit_title);

        let command = NSEventModifierFlags::Command;
        let command_shift = NSEventModifierFlags::Command | NSEventModifierFlags::Shift;
        let entries: [(&str, Sel, &str, NSEventModifierFlags); 6] = [
            ("Undo", sel!(undo:), "z", command),
            ("Redo", sel!(redo:), "z", command_shift),
            ("Cut", sel!(cut:), "x", command),
            ("Copy", sel!(copy:), "c", command),
            ("Paste", sel!(paste:), "v", command),
            ("Select All", sel!(selectAll:), "a", command),
        ];
        for (index, (title, action, key, modifiers)) in entries.into_iter().enumerate() {
            if index == 2 || index == 5 {
                let separator: id = msg_send![class!(NSMenuItem), separatorItem];
                let _: () = msg_send![edit_menu, addItem: separator];
            }
            let taken =
                !key.is_empty() && used.contains(&(key.to_owned(), modifiers.bits() as u64));
            let title = make_nsstring(title);
            let key = make_nsstring(if taken { "" } else { key });
            let item: id = msg_send![class!(NSMenuItem), alloc];
            let item: id =
                msg_send![item, initWithTitle: title, action: action, keyEquivalent: key];
            release_object(title);
            release_object(key);
            let _: () = msg_send![item, setKeyEquivalentModifierMask: modifiers];
            let _: () = msg_send![edit_menu, addItem: item];
            release_object(item);
        }
        let _: () = msg_send![bar_item, setSubmenu: edit_menu];
        release_object(edit_menu);
        bar_item
    }
}

fn remove_submenu_tree(backend: &mut MacosBackend, menu_id: MenuId) {
    let children: Vec<(MenuId, id)> = backend
        .submenu_parents
        .iter()
        .filter(|(_, (parent, _, _))| *parent == menu_id)
        .map(|(child, (_, _, slot))| (*child, *slot))
        .collect();
    let Some(menu) = backend.menus.get(&menu_id).copied() else {
        return;
    };
    // SAFETY: AppKit stays on the main thread; each submenu slot remains owned by its live parent menu.
    unsafe {
        for (child, slot) in children {
            let _: () = msg_send![menu, removeItem: slot];
            remove_submenu_tree(backend, child);
        }
        let item_keys: Vec<(MenuId, MenuItemId)> = backend
            .menu_items
            .keys()
            .filter(|(owner, _)| *owner == menu_id)
            .copied()
            .collect();
        for key in item_keys {
            if let Some(item) = backend.menu_items.remove(&key) {
                let _: () = msg_send![menu, removeItem: item];
                release_object(item);
            }
            if let Some(target) = backend.menu_item_targets.remove(&key) {
                release_object(target);
            }
        }
        backend.submenu_parents.remove(&menu_id);
        if let Some(menu) = backend.menus.remove(&menu_id) {
            release_object(menu);
        }
    }
}

/// Creates a window delegate instance bound to `widget_id`.
unsafe fn make_window_delegate(widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let delegate: id = msg_send![window_delegate_class(), new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        (*delegate).set_ivar("nativeGuiCloseGuard", 0u64);
        delegate
    }
}

/// Creates a split view delegate instance bound to `widget_id`.
unsafe fn make_split_view_delegate(widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let delegate: id = msg_send![split_view_delegate_class(), new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        delegate
    }
}

/// `NSRect` as seen by the canvas `drawRect:` override. The upstream geometry
/// types do not implement `objc::Encode`, so a transparent wrapper carries the
/// modern `CGRect` encoding; layout and ABI match `NSRect` exactly.
#[cfg(feature = "widgets-canvas")]
#[repr(transparent)]
#[derive(Clone, Copy)]
#[allow(dead_code)] // The dirty rect is provided by AppKit; its value is unused.
struct CanvasDirtyRect(NSRect);

#[cfg(feature = "widgets-canvas")]
// SAFETY: repr(transparent) preserves NSRect's layout, and its encoding is used unchanged.
unsafe impl objc2::encode::Encode for CanvasDirtyRect {
    const ENCODING: objc2::encode::Encoding = NSRect::ENCODING;
}

/// `NSRect` passed to the `NativeGuiImageView` `drawRect:` override.
#[cfg(feature = "widgets-media")]
#[repr(transparent)]
#[derive(Clone, Copy)]
struct ImageDirtyRect(NSRect);

#[cfg(feature = "widgets-media")]
// SAFETY: repr(transparent) preserves NSRect's layout, and its encoding is used unchanged.
unsafe impl objc2::encode::Encode for ImageDirtyRect {
    const ENCODING: objc2::encode::Encoding = NSRect::ENCODING;
}

#[cfg(feature = "widgets-canvas")]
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
        colorWithCalibratedRed: f64::from(color.r) / 255.0,
        green: f64::from(color.g) / 255.0,
        blue: f64::from(color.b) / 255.0,
        alpha: 1.0f64
    ]
}

/// Widget kinds whose AppKit view exposes `setTextColor:`/`setFont:` for the
/// theme.
fn theme_text_kind(kind: WidgetKind) -> bool {
    #[cfg(feature = "widgets-choice")]
    if kind == WidgetKind::ComboBox {
        return true;
    }
    #[cfg(feature = "widgets-text")]
    if matches!(
        kind,
        WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
    ) {
        return true;
    }
    matches!(kind, WidgetKind::Label)
}

#[repr(C)]
struct CGColor {
    _private: [u8; 0],
}
// SAFETY: CGColor is an opaque C struct; Objective-C encodes references as pointers.
unsafe impl objc2::encode::RefEncode for CGColor {
    const ENCODING_REF: objc2::encode::Encoding =
        objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGColor", &[]));
}

/// Applies a background color through the view's backing layer (AppKit views
/// have no background color of their own); shared by `set_background_color`
/// and theme overrides.
unsafe fn apply_view_background(view: id, color: Color) -> GuiResult<()> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let _: () = msg_send![view, setWantsLayer: YES];
        let layer: id = msg_send![view, layer];
        if layer == nil {
            return Err(GuiError::Backend(
                "macOS backend: the view has no backing layer".to_owned(),
            ));
        }
        let ns_color = make_ns_color(color);
        let cg_color: *mut CGColor = msg_send![ns_color, CGColor];
        let _: () = msg_send![layer, setBackgroundColor: cg_color];
        Ok(())
    }
}

/// Restores the default transparent layer background after
/// `clear_theme_overrides`.
unsafe fn clear_view_background(view: id) {
    let layer: id = msg_send![view, layer];
    if layer != nil {
        let clear: id = msg_send![class!(NSColor), clearColor];
        let cg_color: *mut CGColor = msg_send![clear, CGColor];
        let _: () = msg_send![layer, setBackgroundColor: cg_color];
    }
}

unsafe fn resolve_text_target(view: id) -> id {
    let sel = sel!(documentView);
    let has_doc: bool = msg_send![view, respondsToSelector: sel];
    if has_doc {
        let doc: id = msg_send![view, documentView];
        if !doc.is_null() {
            return doc;
        }
    }
    view
}

/// Applies a system font size to an AppKit control/text view.
unsafe fn apply_control_font(view: id, point_size: f32) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let target = resolve_text_target(view);
        let sel = sel!(setFont:);
        let responds: bool = msg_send![target, respondsToSelector: sel];
        if responds {
            let font: id = msg_send![class!(NSFont), systemFontOfSize: f64::from(point_size)];
            let _: () = msg_send![target, setFont: font];
        }
    }
}

/// Applies monospace or proportional font to an AppKit control/text view.
unsafe fn apply_monospace_font(view: id, monospace: bool) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let target = resolve_text_target(view);
        let sel = sel!(setFont:);
        let responds: bool = msg_send![target, respondsToSelector: sel];
        if responds {
            let font: id = if monospace {
                msg_send![class!(NSFont), userFixedPitchFontOfSize: 12.0f64]
            } else {
                msg_send![class!(NSFont), systemFontOfSize: 12.0f64]
            };
            let _: () = msg_send![target, setFont: font];
        }
    }
}

/// Restores the default control font after `clear_theme_overrides`.
unsafe fn reset_control_font(view: id) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let target = resolve_text_target(view);
        let sel = sel!(setFont:);
        let responds: bool = msg_send![target, respondsToSelector: sel];
        if responds {
            let size: f64 = msg_send![class!(NSFont), systemFontSize];
            let font: id = msg_send![class!(NSFont), systemFontOfSize: size];
            let _: () = msg_send![target, setFont: font];
        }
    }
}

/// Black or white, whichever reads better on `surface` (relative luminance,
/// sRGB weights; the same split as the Win32 backend).
fn contrasting_text_is_white(surface: Color) -> bool {
    let luminance = 0.2126 * f32::from(surface.r)
        + 0.7152 * f32::from(surface.g)
        + 0.0722 * f32::from(surface.b);
    luminance < 140.0
}

/// True when `color` is still AppKit's default label, control, or body text
/// (including `NSTextView`'s default `textColor` / black), so a filled
/// surface may replace it with a contrasting color.
unsafe fn is_default_appkit_text_color(color: id) -> bool {
    if color == nil {
        return true;
    }
    // SAFETY: `color` is a live NSColor; named system colors are compared only on the main thread.
    unsafe {
        let candidates: [id; 4] = [
            msg_send![class!(NSColor), labelColor],
            msg_send![class!(NSColor), controlTextColor],
            msg_send![class!(NSColor), textColor],
            msg_send![class!(NSColor), blackColor],
        ];
        for candidate in candidates {
            if candidate != nil {
                let equal: BOOL = msg_send![color, isEqual: candidate];
                if equal == YES {
                    return true;
                }
            }
        }
    }
    false
}

/// Gives a label or text area with a background fill a readable text color,
/// unless its text color was already changed from AppKit's default.
unsafe fn apply_contrasting_label_text(view: id, surface: Color) {
    // SAFETY: The caller keeps AppKit work on the main thread and `view` is a live NSTextField.
    unsafe {
        let target = resolve_text_target(view);
        let responds: bool = msg_send![target, respondsToSelector: sel!(textColor)];
        if !responds {
            return;
        }
        let current: id = msg_send![target, textColor];
        if current != nil && !is_default_appkit_text_color(current) {
            return;
        }
        let text: id = if contrasting_text_is_white(surface) {
            msg_send![class!(NSColor), whiteColor]
        } else {
            msg_send![class!(NSColor), blackColor]
        };
        apply_control_text_color(view, text);
    }
}

unsafe fn apply_control_text_color(view: id, color: id) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let target = resolve_text_target(view);
        let sel = sel!(setTextColor:);
        let responds: bool = msg_send![target, respondsToSelector: sel];
        if responds {
            let _: () = msg_send![target, setTextColor: color];
        }
    }
}

/// Applies the Aqua/Dark Aqua app appearance that switches AppKit's own
/// control rendering.
unsafe fn apply_app_appearance(app: id, mode: ThemeMode) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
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
}

#[cfg(feature = "widgets-canvas")]
/// Sets the current fill or stroke color for canvas drawing.
unsafe fn apply_ns_color(color: Color, for_stroke: bool) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let ns_color = make_ns_color(color);
        if for_stroke {
            let _: () = msg_send![ns_color, setStroke];
        } else {
            let _: () = msg_send![ns_color, setFill];
        }
    }
}

#[cfg(any(feature = "widgets-canvas", feature = "widgets-media"))]
/// Whether `NSImage` draws into a flipped Cocoa view must pass
/// `respectFlipped: YES`. Factored for unit tests that cannot
/// host AppKit: top-left RGBA/PNG rows stay at the visual top-left only when
/// this flag is YES inside an `isFlipped` view.
fn nsimage_draw_should_respect_flipped() -> BOOL {
    YES
}

#[cfg(feature = "widgets-canvas")]
/// Draws a `CanvasSurface` at the view origin. The bitmap rep is
/// filled with premultiplied RGB (AppKit requirement); alpha is preserved.
unsafe fn draw_canvas_surface(surface: &native_gui_core::CanvasSurface) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let width = surface.width() as isize;
        let height = surface.height() as isize;
        let bytes_per_row = width * 4;
        let space = make_nsstring("NSDeviceRGBColorSpace");
        let rep: id = msg_send![class!(NSBitmapImageRep), alloc];
        let rep: id = msg_send![
            rep,
            initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(),
            pixelsWide: width,
            pixelsHigh: height,
            bitsPerSample: 8isize,
            samplesPerPixel: 4isize,
            hasAlpha: YES,
            isPlanar: NO,
            colorSpaceName: space,
            bytesPerRow: bytes_per_row,
            bitsPerPixel: 32isize
        ];
        release_object(space);
        if rep == nil {
            return;
        }
        let data: *mut u8 = msg_send![rep, bitmapData];
        if !data.is_null() {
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
        // NativeGuiCanvasView is flipped; without respectFlipped the
        // surface bitmap appears upside-down while NSBezierPath scenes stay upright.
        let _: () = msg_send![
            image,
            drawInRect: destination,
            fromRect: zero,
            operation: NS_COMPOSITING_OPERATION_SOURCE_OVER,
            fraction: 1.0f64,
            respectFlipped: nsimage_draw_should_respect_flipped(),
            hints: nil
        ];
        release_object(image);
        release_object(rep);
    }
}

#[cfg(feature = "widgets-canvas")]
/// Replays a canvas scene into the current graphics context (called from the
/// flipped canvas view's `drawRect:`).
unsafe fn draw_canvas_scene(scene: &native_gui_core::CanvasScene, paint_background: bool) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
                        let _: () =
                            msg_send![path, setLineWidth: f64::from((*stroke_width).max(1))];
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
                    let _: () =
                        msg_send![path, lineToPoint: NSPoint::new(to.0 as f64, to.1 as f64)];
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
                    let _: () = msg_send![attributes, setObject: font, forKey: key_font];
                    let _: () = msg_send![attributes, setObject: ns_color, forKey: key_color];
                    let _: () = msg_send![
                        value,
                        drawAtPoint: NSPoint::new(pos.0 as f64, pos.1 as f64),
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
                        // Same flipped-view contract as CanvasSurface.
                        let _: () = msg_send![
                            image,
                            drawInRect: canvas_rect(*rect),
                            fromRect: zero,
                            operation: NS_COMPOSITING_OPERATION_SOURCE_OVER,
                            fraction: 1.0f64,
                            respectFlipped: nsimage_draw_should_respect_flipped(),
                            hints: nil
                        ];
                        release_object(image);
                    }
                }
            }
        }
    }
}

/// Runs an `NSSavePanel`; returns the chosen path (`None` on cancel).
unsafe fn run_save_panel() -> Option<String> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let panel: id = msg_send![class!(NSSavePanel), alloc];
        let panel: id = msg_send![panel, init];
        if panel == nil {
            return None;
        }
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
}

/// Extracts lowercase file extensions from `FileDialog` filter glob patterns.
/// Returns `None` when no filters are supplied or when any filter requests an
/// unrestricted wildcard (`*` or `*.*`), matching desktop file-picker UX (#128).
fn file_dialog_extensions(
    filters: &[native_gui_core::file_dialog::FileFilter],
) -> Option<Vec<String>> {
    if filters.is_empty() {
        return None;
    }
    let mut extensions = Vec::new();
    for filter in filters {
        for pattern in &filter.patterns {
            let trimmed = pattern.trim();
            if trimmed == "*" || trimmed == "*.*" {
                return None;
            }
            let ext = trimmed
                .strip_prefix("*.")
                .or_else(|| trimmed.strip_prefix('.'))
                .unwrap_or(trimmed);
            if !ext.is_empty() && !ext.contains('*') && !ext.contains('?') {
                let lower = ext.to_ascii_lowercase();
                if !extensions.contains(&lower) {
                    extensions.push(lower);
                }
            }
        }
    }
    (!extensions.is_empty()).then_some(extensions)
}

/// Applies `FileDialog` metadata (title, suggested name, starting folder,
/// extension filters, and open-panel mode/multi-select) to an `NSSavePanel`
/// or `NSOpenPanel` (#128).
unsafe fn configure_file_dialog_panel(
    panel: id,
    request: &native_gui_core::file_dialog::FileDialog,
) {
    // SAFETY: Caller keeps AppKit work on the main thread with a live NSSavePanel/NSOpenPanel.
    unsafe {
        if let Some(title) = &request.title {
            let ns_title = make_nsstring(title);
            let _: () = msg_send![panel, setTitle: ns_title];
            release_object(ns_title);
        }
        if request.mode == FileChooserMode::SaveFile {
            if let Some(suggested) = &request.suggested_name {
                let ns_name = make_nsstring(suggested);
                let _: () = msg_send![panel, setNameFieldStringValue: ns_name];
                release_object(ns_name);
            }
        }
        if let Some(folder) = &request.folder {
            let folder_str = folder.to_string_lossy();
            let ns_folder = make_nsstring(&folder_str);
            let dir_url: id = msg_send![
                class!(NSURL),
                fileURLWithPath: ns_folder,
                isDirectory: YES
            ];
            release_object(ns_folder);
            if dir_url != nil {
                let _: () = msg_send![panel, setDirectoryURL: dir_url];
            }
        }
        if request.mode != FileChooserMode::SaveFile {
            let (choose_files, choose_directories) = match request.mode {
                FileChooserMode::OpenFile => (YES, NO),
                FileChooserMode::PickFolder | FileChooserMode::SaveFile => (NO, YES),
            };
            let _: () = msg_send![panel, setCanChooseFiles: choose_files];
            let _: () = msg_send![panel, setCanChooseDirectories: choose_directories];
            let _: () = msg_send![
                panel,
                setAllowsMultipleSelection: if request.multiple { YES } else { NO }
            ];
        }
        if request.mode != FileChooserMode::PickFolder {
            if let Some(exts) = file_dialog_extensions(&request.filters) {
                let array: id = msg_send![class!(NSMutableArray), array];
                if array != nil {
                    for ext in exts {
                        let ns_ext = make_nsstring(&ext);
                        let _: () = msg_send![array, addObject: ns_ext];
                        release_object(ns_ext);
                    }
                    let _: () = msg_send![panel, setAllowedFileTypes: array];
                }
            }
        }
    }
}

/// Collects selected filesystem paths from a completed `NSSavePanel`/`NSOpenPanel`.
unsafe fn collect_panel_paths(panel: id, multiple: bool, is_open_panel: bool) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    // SAFETY: Caller keeps AppKit work on the main thread with a live panel after runModal returned OK.
    unsafe {
        if multiple && is_open_panel {
            let urls: id = msg_send![panel, URLs];
            if urls != nil {
                let count: u64 = msg_send![urls, count];
                for index in 0..count {
                    let url: id = msg_send![urls, objectAtIndex: index];
                    if url != nil {
                        let path: id = msg_send![url, path];
                        if path != nil {
                            paths.push(PathBuf::from(nsstring_to_string(path)));
                        }
                    }
                }
            }
        } else {
            let url: id = msg_send![panel, URL];
            if url != nil {
                let path: id = msg_send![url, path];
                if path != nil {
                    paths.push(PathBuf::from(nsstring_to_string(path)));
                }
            }
        }
    }
    paths
}

/// Runs an `NSOpenPanel` for the widget's mode; returns the chosen
/// path (`None` on cancel).
unsafe fn run_open_panel(mode: FileChooserMode) -> Option<String> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        if mode == FileChooserMode::SaveFile {
            return run_save_panel();
        }
        let panel: id = msg_send![class!(NSOpenPanel), alloc];
        let panel: id = msg_send![panel, init];
        if panel == nil {
            return None;
        }
        let (choose_files, choose_directories) = match mode {
            FileChooserMode::OpenFile => (YES, NO),
            FileChooserMode::PickFolder | FileChooserMode::SaveFile => (NO, YES),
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
}

/// Shows the `AlertDialog` message registered for `widget_id` as an app-modal
/// `NSAlert`, mirroring the Win32 `MessageBoxW` implementation.
unsafe fn show_alert_dialog_for(widget_id: WidgetId) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
}

#[cfg(feature = "widgets-canvas")]
/// Gives a canvas a soft page shadow (Preview's document idiom) so its
/// bounds stay visible on the white window background of current macOS
/// without painting over any of its pixels.
unsafe fn apply_canvas_page_shadow(view: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let shadow: id = msg_send![class!(NSShadow), alloc];
        let shadow: id = msg_send![shadow, init];
        let color: id = msg_send![class!(NSColor), colorWithWhite: 0.0f64, alpha: 0.35f64];
        let _: () = msg_send![shadow, setShadowColor: color];
        let _: () = msg_send![shadow, setShadowBlurRadius: 3.0f64];
        let _: () = msg_send![shadow, setShadowOffset: NSSize::new(0.0, -1.0)];
        let _: () = msg_send![view, setWantsLayer: YES];
        let _: () = msg_send![view, setShadow: shadow];
        release_object(shadow);
    }
}

#[cfg(feature = "widgets-canvas")]
/// Draws the owning widget's scene; registered as `drawRect:` on
/// `NativeGuiCanvasView`.
unsafe extern "C-unwind" fn draw_canvas_rect(this: id, _cmd: Sel, _dirty: CanvasDirtyRect) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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

#[cfg(feature = "widgets-canvas")]
#[derive(Clone, Copy)]
enum CanvasPointerPhase {
    Down(u8),
    Move,
    Up(u8),
}

#[cfg(feature = "widgets-canvas")]
fn native_canvas_button(button_number: i64) -> u8 {
    button_number.saturating_add(1).clamp(1, i64::from(u8::MAX)) as u8
}

#[cfg(feature = "widgets-canvas")]
fn queue_canvas_pointer_event(widget_id: WidgetId, x: f32, y: f32, phase: CanvasPointerPhase) {
    let event = match phase {
        CanvasPointerPhase::Down(button) => UiEvent::PointerDown {
            widget_id,
            x,
            y,
            button,
        },
        CanvasPointerPhase::Move => UiEvent::PointerMove { widget_id, x, y },
        CanvasPointerPhase::Up(button) => UiEvent::PointerUp {
            widget_id,
            x,
            y,
            button,
        },
    };
    push_bridged_event(event);
}

#[cfg(feature = "widgets-canvas")]
unsafe fn bridge_canvas_pointer_event(this: id, event: id, phase: CanvasPointerPhase) {
    // SAFETY: AppKit invokes these callbacks on the main thread with live view/event objects; both selectors return NSPoint-compatible values.
    unsafe {
        let widget_id = WidgetId(*this.get_ivar("nativeGuiWidgetId"));
        let window_point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![this, convertPoint: window_point, fromView: nil];
        queue_canvas_pointer_event(widget_id, point.x as f32, point.y as f32, phase);
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn canvas_pointer_input(this: id, command: Sel, event: id) {
    // SAFETY: AppKit invokes these selectors on the main thread with live canvas/event objects; the selector-specific ABI matches each registration.
    unsafe {
        let phase = if command == sel!(mouseDown:) {
            let window: id = msg_send![this, window];
            if window != nil {
                let _: BOOL = msg_send![window, makeFirstResponder: this];
            }
            CanvasPointerPhase::Down(1)
        } else if command == sel!(mouseUp:) {
            CanvasPointerPhase::Up(1)
        } else if command == sel!(rightMouseDown:) {
            CanvasPointerPhase::Down(2)
        } else if command == sel!(rightMouseUp:) {
            CanvasPointerPhase::Up(2)
        } else if command == sel!(otherMouseDown:) {
            CanvasPointerPhase::Down(native_canvas_button(msg_send![event, buttonNumber]))
        } else if command == sel!(otherMouseUp:) {
            CanvasPointerPhase::Up(native_canvas_button(msg_send![event, buttonNumber]))
        } else {
            CanvasPointerPhase::Move
        };
        bridge_canvas_pointer_event(this, event, phase);
        if command == sel!(rightMouseDown:) {
            let _: () = msg_send![super(this, class!(NSView)), rightMouseDown: event];
        }
    }
}

/// Normalizes AppKit `NSEvent` scrolling deltas to logical line/notch units.
/// Precise (trackpad/pixel) deltas are scaled by 10 points per line; discrete
/// wheel deltas are already in line units.
///
/// AppKit's `scrollingDeltaX` is negative for rightwards scrolling and positive
/// for leftwards scrolling, whereas `UiEvent::PointerScroll` defines positive
/// `delta_x` as scrolling right (matching Win32, GTK4, and Web), so `dx` is
/// negated. AppKit already applies the user's macOS Natural Scrolling setting to
/// `scrollingDeltaX`/`scrollingDeltaY`, so `dy` keeps AppKit's sign (+ = up).
#[cfg(feature = "widgets-canvas")]
fn cocoa_scroll_deltas(dx: f64, dy: f64, precise: bool) -> (f32, f32) {
    let scale = if precise { 10.0 } else { 1.0 };
    let delta_x = if dx == 0.0 { 0.0 } else { (-dx / scale) as f32 };
    let delta_y = if dy == 0.0 { 0.0 } else { (dy / scale) as f32 };
    (delta_x, delta_y)
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn canvas_scroll_wheel(this: id, _cmd: Sel, event: id) {
    // SAFETY: AppKit invokes `scrollWheel:` on the main thread with live view and event objects.
    unsafe {
        let dx: f64 = msg_send![event, scrollingDeltaX];
        let dy: f64 = msg_send![event, scrollingDeltaY];
        let precise: BOOL = msg_send![event, hasPreciseScrollingDeltas];
        let (delta_x, delta_y) = cocoa_scroll_deltas(dx, dy, precise == YES);
        // AppKit sends zero-delta `scrollWheel:` events on phase end/cancel; skip them.
        if delta_x == 0.0 && delta_y == 0.0 {
            return;
        }
        let widget_id = WidgetId(*this.get_ivar("nativeGuiWidgetId"));
        let window_point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![this, convertPoint: window_point, fromView: nil];
        let (ctrl, shift, alt) = event_modifiers(event);
        push_bridged_event(UiEvent::PointerScroll {
            widget_id,
            x: point.x as f32,
            y: point.y as f32,
            delta_x,
            delta_y,
            ctrl,
            shift,
            alt,
        });
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn metal_canvas_accepts_first_responder(this: id, _cmd: Sel) -> BOOL {
    // SAFETY: Registered exclusively on `NativeGuiMetalCanvasView`, which owns the `nativeGuiFocusable` ivar.
    unsafe {
        if *this.get_ivar::<u8>("nativeGuiFocusable") != 0 {
            YES
        } else {
            NO
        }
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn metal_canvas_become_first_responder(this: id, _cmd: Sel) -> BOOL {
    // SAFETY: AppKit invokes responder transitions on the main thread with the view alive.
    unsafe {
        let ok: BOOL = msg_send![super(this, class!(NSView)), becomeFirstResponder];
        if ok == YES && !focus_bridge_suppressed() {
            let widget_id = WidgetId(*this.get_ivar("nativeGuiWidgetId"));
            push_bridged_event(UiEvent::FocusChanged {
                widget_id,
                focused: true,
            });
        }
        ok
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn metal_canvas_resign_first_responder(this: id, _cmd: Sel) -> BOOL {
    // SAFETY: AppKit invokes responder transitions on the main thread with the view alive.
    unsafe {
        let ok: BOOL = msg_send![super(this, class!(NSView)), resignFirstResponder];
        if ok == YES && !focus_bridge_suppressed() {
            let widget_id = WidgetId(*this.get_ivar("nativeGuiWidgetId"));
            push_bridged_event(UiEvent::FocusChanged {
                widget_id,
                focused: false,
            });
        }
        ok
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn metal_canvas_accepts_first_mouse(
    _this: id,
    _cmd: Sel,
    _event: id,
) -> BOOL {
    YES
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn metal_canvas_pointer_input(this: id, cmd: Sel, event: id) {
    // SAFETY: Registered on `NativeGuiMetalCanvasView`; AppKit calls pointer handlers on the main thread.
    unsafe {
        let is_down =
            cmd == sel!(mouseDown:) || cmd == sel!(rightMouseDown:) || cmd == sel!(otherMouseDown:);
        if is_down {
            if *this.get_ivar::<u8>("nativeGuiFocusable") != 0 {
                let window: id = msg_send![this, window];
                if window != nil {
                    let current: id = msg_send![window, firstResponder];
                    if current != this {
                        let _: BOOL = msg_send![window, makeFirstResponder: this];
                    }
                }
            } else if cmd == sel!(rightMouseDown:) {
                let _: () = msg_send![super(this, class!(NSView)), rightMouseDown: event];
            } else if cmd == sel!(otherMouseDown:) {
                let _: () = msg_send![super(this, class!(NSView)), otherMouseDown: event];
            } else {
                let _: () = msg_send![super(this, class!(NSView)), mouseDown: event];
            }
        }

        if event == nil {
            return;
        }

        let phase = if cmd == sel!(mouseDown:) {
            Some(CanvasPointerPhase::Down(1))
        } else if cmd == sel!(mouseUp:) {
            Some(CanvasPointerPhase::Up(1))
        } else if cmd == sel!(rightMouseDown:) {
            Some(CanvasPointerPhase::Down(2))
        } else if cmd == sel!(rightMouseUp:) {
            Some(CanvasPointerPhase::Up(2))
        } else if cmd == sel!(otherMouseDown:) {
            Some(CanvasPointerPhase::Down(native_canvas_button(msg_send![
                event,
                buttonNumber
            ])))
        } else if cmd == sel!(otherMouseUp:) {
            Some(CanvasPointerPhase::Up(native_canvas_button(msg_send![
                event,
                buttonNumber
            ])))
        } else if cmd == sel!(mouseMoved:) {
            let window_point: NSPoint = msg_send![event, locationInWindow];
            let point: NSPoint = msg_send![this, convertPoint: window_point, fromView: nil];
            let bounds: NSRect = msg_send![this, bounds];
            if point.x >= 0.0
                && point.y >= 0.0
                && point.x <= bounds.size.width
                && point.y <= bounds.size.height
            {
                Some(CanvasPointerPhase::Move)
            } else {
                None
            }
        } else {
            Some(CanvasPointerPhase::Move)
        };

        if let Some(phase) = phase {
            bridge_canvas_pointer_event(this, event, phase);
        }
    }
}

#[cfg(feature = "widgets-canvas")]
fn metal_canvas_view_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiMetalCanvasView") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiMetalCanvasView", class!(NSView))
        .expect("NativeGuiMetalCanvasView class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    decl.add_ivar::<u8>("nativeGuiFocusable");
    // SAFETY: AppKit stays on the main thread; selector ABIs match each registered callback.
    unsafe {
        decl.add_method(
            sel!(isFlipped),
            canvas_is_flipped as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(acceptsFirstMouse:),
            metal_canvas_accepts_first_mouse as unsafe extern "C-unwind" fn(id, Sel, id) -> BOOL,
        );
        decl.add_method(
            sel!(acceptsFirstResponder),
            metal_canvas_accepts_first_responder as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(becomeFirstResponder),
            metal_canvas_become_first_responder as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(resignFirstResponder),
            metal_canvas_resign_first_responder as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(mouseDown:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseDragged:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseUp:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseDown:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseDragged:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseUp:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseDown:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseDragged:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseUp:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseMoved:),
            metal_canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(keyDown:),
            canvas_key_down as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(keyUp:),
            canvas_key_up as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(scrollWheel:),
            canvas_scroll_wheel as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(viewDidMoveToWindow),
            canvas_view_did_move_to_window as unsafe extern "C-unwind" fn(id, Sel),
        );
    }
    decl.register()
}

#[cfg(feature = "widgets-canvas")]
unsafe extern "C-unwind" fn canvas_view_did_move_to_window(this: id, _cmd: Sel) {
    // SAFETY: AppKit invokes this callback on the main thread with the canvas alive.
    unsafe {
        let _: () = msg_send![super(this, class!(NSView)), viewDidMoveToWindow];
        let window: id = msg_send![this, window];
        if window != nil {
            let _: () = msg_send![window, setAcceptsMouseMovedEvents: YES];
        }
    }
}

#[cfg(feature = "widgets-canvas")]
unsafe fn install_canvas_tracking_area(view: id) {
    // SAFETY: AppKit is on the main thread and retains the tracking area added to this live view.
    unsafe {
        let bounds = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        let options = NS_TRACKING_AREA_MOUSE_MOVED
            | NS_TRACKING_AREA_ACTIVE_IN_KEY_WINDOW
            | NS_TRACKING_AREA_IN_VISIBLE_RECT;
        let area: id = msg_send![class!(NSTrackingArea), alloc];
        let area: id = msg_send![
            area,
            initWithRect: bounds,
            options: options,
            owner: view,
            userInfo: nil
        ];
        let _: () = msg_send![view, addTrackingArea: area];
        release_object(area);
    }
}

#[cfg(feature = "widgets-canvas")]
/// Reports a top-left origin for the canvas view so scene coordinates apply
/// directly.
unsafe extern "C-unwind" fn canvas_is_flipped(_this: id, _cmd: Sel) -> BOOL {
    YES
}

#[cfg(feature = "widgets-canvas")]
/// Reports that the canvas can take keyboard focus: `keyDown:`/`keyUp:`
/// need the view to be a valid first responder, and the `Backend::set_focus` checks
/// `acceptsFirstResponder` before
/// `makeFirstResponder:`.
unsafe extern "C-unwind" fn canvas_accepts_first_responder(_this: id, _cmd: Sel) -> BOOL {
    YES
}

/// Reads an `NSString` into a Rust string (empty when the object is nil).
unsafe fn nsstring_to_string(value: id) -> String {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
}

/// UTF-16 code-unit offset of a character offset.
///
/// AppKit text containers position selections in UTF-16 units while the shared
/// `set_text_selection` contract counts characters, so non-BMP text needs
/// this conversion before applying a range (the same conversion the Win32
/// `EM_SETSEL` path performs).
fn utf16_units_for_chars(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char::len_utf16).sum()
}

/// Clamps a shared character range onto `text` and returns it as an AppKit
/// `NSRange` in UTF-16 units. AppKit raises a range exception for
/// out-of-bounds selections, so a stale or oversized request clamps to the
/// text's end instead of trapping (GTK and Win32 both clamp silently too).
fn text_selection_range(text: &str, start: usize, end: usize) -> NSRange {
    let units = text.encode_utf16().count();
    let location = utf16_units_for_chars(text, start).min(units);
    let end_units = utf16_units_for_chars(text, end).min(units);
    NSRange::new(location, end_units.saturating_sub(location))
}

/// Reads the portable ctrl/shift/alt triple from an `NSEvent`. AppKit's
/// Command key plays the "command" role in shortcuts, so it maps to `ctrl`.
unsafe fn event_modifiers(event: id) -> (bool, bool, bool) {
    let flags: NSEventModifierFlags = msg_send![event, modifierFlags];
    (
        flags.contains(NSEventModifierFlags::Command),
        flags.contains(NSEventModifierFlags::Shift),
        flags.contains(NSEventModifierFlags::Option),
    )
}

#[cfg(feature = "widgets-canvas")]
/// Reports a canvas stroke through the shared keyboard contract:
/// `KeyDown` first, then the layout-committed text as `Char` when the stroke
/// produced any, matching the Win32 lane's ordering. Menu key equivalents are
/// claimed by AppKit before `keyDown:` runs, so accelerator strokes never
/// reach this handler; IME composition on Cocoa lands with the
/// `NSTextInputClient` bridge, so the canvas reports no
/// `CompositionChanged` yet.
unsafe extern "C-unwind" fn canvas_key_down(this: id, _cmd: Sel, event: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let characters: id = msg_send![event, characters];
        let text = nsstring_to_string(characters);
        let key_name: id = msg_send![event, charactersIgnoringModifiers];
        let raw_key = nsstring_to_string(key_name);
        let key_code: u16 = msg_send![event, keyCode];
        let (ctrl, shift, alt) = event_modifiers(event);
        push_bridged_event(UiEvent::KeyDown {
            widget_id: WidgetId(widget_id),
            key: native_gui_core::cocoa_key_name(&raw_key, key_code),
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

#[cfg(feature = "widgets-canvas")]
/// Reports the release of a canvas stroke as `KeyUp`.
unsafe extern "C-unwind" fn canvas_key_up(this: id, _cmd: Sel, event: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let key_name: id = msg_send![event, charactersIgnoringModifiers];
        let raw_key = nsstring_to_string(key_name);
        let key_code: u16 = msg_send![event, keyCode];
        let (ctrl, shift, alt) = event_modifiers(event);
        push_bridged_event(UiEvent::KeyUp {
            widget_id: WidgetId(widget_id),
            key: native_gui_core::cocoa_key_name(&raw_key, key_code),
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

// SAFETY: repr(transparent) preserves NSPoint's layout, and its encoding is used unchanged.
unsafe impl objc2::encode::Encode for BridgePoint {
    const ENCODING: objc2::encode::Encoding = NSPoint::ENCODING;
}

#[cfg(feature = "widgets-canvas")]
/// Returns the process-wide canvas view class, registering it on first use.
fn canvas_view_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiCanvasView") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiCanvasView", class!(NSView))
        .expect("NativeGuiCanvasView class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(drawRect:),
            draw_canvas_rect as unsafe extern "C-unwind" fn(id, Sel, CanvasDirtyRect),
        );
        decl.add_method(
            sel!(isFlipped),
            canvas_is_flipped as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(acceptsFirstResponder),
            canvas_accepts_first_responder as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(keyDown:),
            canvas_key_down as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(keyUp:),
            canvas_key_up as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseDown:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseDragged:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseUp:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseDown:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseDragged:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(rightMouseUp:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseDown:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseDragged:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(otherMouseUp:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(mouseMoved:),
            canvas_pointer_input as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(scrollWheel:),
            canvas_scroll_wheel as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(viewDidMoveToWindow),
            canvas_view_did_move_to_window as unsafe extern "C-unwind" fn(id, Sel),
        );
    }
    decl.register()
}

/// Returns the process-wide clickable image view class, registering
/// it on first use. Subclassing `NSImageView` gives the tile a first-responder
/// and `keyDown:` story so a focused tile activates with Return/Space;
/// pointer clicks arrive through `NSClickGestureRecognizer` targets wired in
/// `wire_events`.
#[cfg(feature = "widgets-media")]
fn image_view_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiImageView") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiImageView", class!(NSImageView))
        .expect("NativeGuiImageView class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    decl.add_ivar::<u8>("nativeGuiImageCover");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        // Match NativeGuiCanvasView — top-left image rows stay upright
        // under Cover/`drawRect:` and under the NSImageView superclass path.
        decl.add_method(
            sel!(isFlipped),
            image_is_flipped as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(acceptsFirstResponder),
            image_accepts_first_responder as unsafe extern "C-unwind" fn(id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(drawRect:),
            image_draw_rect as unsafe extern "C-unwind" fn(id, Sel, ImageDirtyRect),
        );
        decl.add_method(
            sel!(keyDown:),
            image_key_down as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

#[cfg(feature = "widgets-media")]
unsafe extern "C-unwind" fn image_is_flipped(_this: id, _cmd: Sel) -> BOOL {
    YES
}

/// Accepts keyboard focus exactly when `Backend::set_focusable` cleared
/// `NSControl.refusesFirstResponder`, so the keyboard opt-in stays accurate.
#[cfg(feature = "widgets-media")]
unsafe extern "C-unwind" fn image_accepts_first_responder(this: id, _cmd: Sel) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let refuses: BOOL = msg_send![this, refusesFirstResponder];
        if refuses == NO {
            YES
        } else {
            NO
        }
    }
}

/// Reports Return/Space on a focused image as `Activated`; other
/// strokes are ignored, matching the Win32/GTK first cut.
#[cfg(feature = "widgets-media")]
unsafe extern "C-unwind" fn image_key_down(this: id, _cmd: Sel, event: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let characters: id = msg_send![event, characters];
        let text = nsstring_to_string(characters);
        if text == "\r" || text == " " {
            let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
            push_bridged_event(UiEvent::Activated {
                widget_id: WidgetId(widget_id),
                index: None,
            });
        }
    }
}

/// Draws `ImageFit::Cover` by cropping the centered source rect before AppKit
/// scales it to the image view's bounds.
#[cfg(feature = "widgets-media")]
unsafe extern "C-unwind" fn image_draw_rect(this: id, _cmd: Sel, dirty: ImageDirtyRect) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if *this.get_ivar::<u8>("nativeGuiImageCover") == 0 {
            let _: () = msg_send![super(this, class!(NSImageView)), drawRect: dirty];
            return;
        }
        let image: id = msg_send![this, image];
        let bounds: NSRect = msg_send![this, bounds];
        if image == nil {
            return;
        }
        let image_size: NSSize = msg_send![image, size];
        let Some(source) = image_cover_source_rect(image_size, bounds.size) else {
            let _: () = msg_send![super(this, class!(NSImageView)), drawRect: dirty];
            return;
        };
        let _: () = msg_send![
            image,
            drawInRect: bounds,
            fromRect: source,
            operation: NS_COMPOSITING_OPERATION_SOURCE_OVER,
            fraction: 1.0f64,
            respectFlipped: nsimage_draw_should_respect_flipped(),
            hints: nil
        ];
    }
}

#[cfg(feature = "widgets-media")]
fn image_cover_source_rect(image_size: NSSize, bounds_size: NSSize) -> Option<NSRect> {
    if image_size.width <= 0.0
        || image_size.height <= 0.0
        || bounds_size.width <= 0.0
        || bounds_size.height <= 0.0
    {
        return None;
    }
    let image_aspect = image_size.width / image_size.height;
    let bounds_aspect = bounds_size.width / bounds_size.height;
    let (x, y, width, height) = if image_aspect > bounds_aspect {
        let width = image_size.height * bounds_aspect;
        (
            (image_size.width - width) / 2.0,
            0.0,
            width,
            image_size.height,
        )
    } else {
        let height = image_size.width / bounds_aspect;
        (
            0.0,
            (image_size.height - height) / 2.0,
            image_size.width,
            height,
        )
    };
    Some(NSRect::new(NSPoint::new(x, y), NSSize::new(width, height)))
}

// ---------------------------------------------------------------------------
// Display metrics: NSScreen enumeration + screen-parameter bridge
// ---------------------------------------------------------------------------

/// `NSApplicationDidChangeScreenParametersNotification`: AppKit posts it on
/// the default notification center when display parameters change (a
/// resolution switch, a display attach/detach, a monitor rearrangement).
const SCREEN_PARAMETERS_NOTIFICATION: &str = "NSApplicationDidChangeScreenParametersNotification";

/// Guards a raw `NSScreen.backingScaleFactor` read: AppKit reports `>= 1.0`,
/// so a non-finite or non-positive value degrades to 1.0 instead of
/// collapsing every converted rectangle to zero.
fn display_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Converts an AppKit screen rectangle into the shared display vocabulary.
///
/// AppKit reports `frame`/`visibleFrame` in points inside one global space
/// whose origin is the zero screen's top-left corner — the shared model's
/// top-left orientation, so no axis flip is needed. The shared `DisplayRect`
/// contract is physical pixels, so the size uses the screen's own
/// `backingScaleFactor` while the origin uses the *anchor* screen's factor:
/// the global space is anchored at that screen, so positions are exact for
/// single-screen and same-factor arrangements and stay an anchor-relative
/// approximation across a chain of differently-scaled screens (AppKit's
/// unified point space cannot express an exact global pixel tiling there).
fn display_rect_from_appkit(
    rect: NSRect,
    scale: f64,
    anchor_scale: f64,
) -> native_gui_core::DisplayRect {
    let scale = display_scale(scale);
    let anchor_scale = display_scale(anchor_scale);
    native_gui_core::DisplayRect::new(
        (rect.origin.x * anchor_scale).round() as i32,
        (rect.origin.y * anchor_scale).round() as i32,
        (rect.size.width * scale).round() as i32,
        (rect.size.height * scale).round() as i32,
    )
}

/// The anchor point-to-pixel ratio: the zero screen's `backingScaleFactor`
/// (`NSScreen.screens[0]`, the AppKit primary screen whose top-left corner is
/// the global-space origin).
unsafe fn anchor_scale(screens: id) -> f64 {
    let count: usize = msg_send![screens, count];
    if count == 0 {
        return 1.0;
    }
    let first: id = msg_send![screens, objectAtIndex: 0usize];
    if first == nil {
        return 1.0;
    }
    let scale: f64 = msg_send![first, backingScaleFactor];
    display_scale(scale)
}

/// Converts one live `NSScreen` into the shared display metrics:
/// `frame` as the bounds, `visibleFrame` as the work area (menu bar and Dock
/// excluded), `backingScaleFactor` as the scale factor, the `NSScreenNumber`
/// device id (the `CGDirectDisplayID`, stable while the display stays
/// attached, mirroring the Win32 device-name-derived ids), and
/// `localizedName` where AppKit provides one (macOS 10.15+; older systems
/// report the ordinal fallback).
unsafe fn display_info_for_screen(
    screen: id,
    index: usize,
    main: id,
    anchor: f64,
) -> native_gui_core::DisplayInfo {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let frame: NSRect = msg_send![screen, frame];
        let visible: NSRect = msg_send![screen, visibleFrame];
        let scale: f64 = msg_send![screen, backingScaleFactor];
        let scale = display_scale(scale);

        let description: id = msg_send![screen, deviceDescription];
        let number_key = make_nsstring("NSScreenNumber");
        let number: id = if description == nil {
            nil
        } else {
            msg_send![description, objectForKey: number_key]
        };
        release_object(number_key);
        let id_value: u32 = if number == nil {
            (index + 1) as u32
        } else {
            msg_send![number, unsignedIntValue]
        };

        let responds: BOOL = msg_send![screen, respondsToSelector: sel!(localizedName)];
        let name = if responds == YES {
            let localized: id = msg_send![screen, localizedName];
            let text = nsstring_to_string(localized);
            if text.is_empty() {
                format!("Display {}", index + 1)
            } else {
                text
            }
        } else {
            format!("Display {}", index + 1)
        };

        native_gui_core::DisplayInfo::new(
            id_value,
            &name,
            display_rect_from_appkit(frame, scale, anchor),
            display_rect_from_appkit(visible, scale, anchor),
            scale,
            // `NSScreen.mainScreen` is AppKit's designation for the primary
            // display (the key-window screen, falling back to the menu-bar
            // screen); pointer equality is how AppKit exposes screen identity.
            screen == main,
        )
    }
}

/// Enumerates the connected displays through `NSScreen.screens`.
///
/// A lane with no screens (no window server) answers the typed
/// [`GuiError::UnsupportedCapability`] instead of fabricating geometry, and
/// exactly one primary is always reported: `NSScreen.mainScreen` when AppKit
/// lists it, otherwise the anchor screen. Order mirrors Win32/GTK — primary
/// first, then left-to-right, top-to-bottom.
unsafe fn enumerate_displays() -> GuiResult<Vec<native_gui_core::DisplayInfo>> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let screens: id = msg_send![class!(NSScreen), screens];
        if screens == nil {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        let count: usize = msg_send![screens, count];
        if count == 0 {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        let main: id = msg_send![class!(NSScreen), mainScreen];
        let anchor = anchor_scale(screens);
        let mut displays: Vec<native_gui_core::DisplayInfo> = Vec::with_capacity(count);
        for index in 0..count {
            let screen: id = msg_send![screens, objectAtIndex: index];
            if screen == nil {
                continue;
            }
            displays.push(display_info_for_screen(screen, index, main, anchor));
        }
        if displays.is_empty() {
            return Err(GuiError::UnsupportedCapability(
                "display_metrics".to_owned(),
            ));
        }
        // When AppKit reports no main screen (or none inside the list), the
        // anchor screen takes the primary role so a primary is always reported
        // (GTK parity).
        if !displays.iter().any(|display| display.primary) {
            displays[0].primary = true;
        }
        displays.sort_by_key(|display| {
            (
                !display.primary,
                display.bounds.x,
                display.bounds.y,
                display.id,
            )
        });
        Ok(displays)
    }
}

/// Metrics for the display a window currently sits on, used by
/// the screen-parameter bridge to re-report the window's display. `None`
/// while the window has no screen and when that screen is no longer in the
/// enumerated list (the detection is stale by definition then).
unsafe fn display_info_for_window(window: id) -> Option<native_gui_core::DisplayInfo> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let screens: id = msg_send![class!(NSScreen), screens];
        if screens == nil {
            return None;
        }
        let count: usize = msg_send![screens, count];
        if count == 0 {
            return None;
        }
        let main: id = msg_send![class!(NSScreen), mainScreen];
        let mut screen: id = msg_send![window, screen];
        if screen == nil {
            screen = main;
        }
        if screen == nil {
            return None;
        }
        let anchor = anchor_scale(screens);
        for index in 0..count {
            let candidate: id = msg_send![screens, objectAtIndex: index];
            if candidate == screen {
                return Some(display_info_for_screen(screen, index, main, anchor));
            }
        }
        None
    }
}

/// Returns the process-wide screen-parameter observer class,
/// registering it on first use. One observer instance watches
/// `NSApplicationDidChangeScreenParametersNotification` per window; the ivar
/// carries that window so the callback can re-report its display.
fn display_observer_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiDisplayObserver") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiDisplayObserver", class!(NSObject))
        .expect("NativeGuiDisplayObserver class registration");
    decl.add_ivar::<u64>("nativeGuiWindowId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(nativeGuiScreenParametersChanged:),
            handle_screen_parameters_changed as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// `NSApplicationDidChangeScreenParametersNotification` handler: re-reports
/// the observed window's current display as [`UiEvent::DisplayChanged`], the
/// AppKit analogue of the Win32 `WM_DPICHANGED` and the GTK
/// `notify::scale-factor` bridges. Silent while the window has no screen.
unsafe extern "C-unwind" fn handle_screen_parameters_changed(
    this: id,
    _cmd: Sel,
    _notification: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let window_bits: u64 = *this.get_ivar("nativeGuiWindowId");
        let window = window_bits as usize as id;
        if window == nil {
            return;
        }
        if let Some(display) = display_info_for_window(window) {
            push_bridged_event(UiEvent::DisplayChanged { display });
        }
    }
}

/// Registers one screen-parameter observer for a window; the
/// default notification center does not retain its observers, so the caller
/// keeps the returned instance until [`uninstall_display_observer`].
unsafe fn install_display_observer(window: id) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let observer: id = msg_send![display_observer_class(), new];
        (*observer).set_ivar("nativeGuiWindowId", window as usize as u64);
        let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name = make_nsstring(SCREEN_PARAMETERS_NOTIFICATION);
        let _: () = msg_send![
            center,
            addObserver: observer,
            selector: sel!(nativeGuiScreenParametersChanged:),
            name: name,
            object: nil
        ];
        release_object(name);
        observer
    }
}

/// Unregisters and releases a screen-parameter observer.
unsafe fn uninstall_display_observer(observer: id) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
        let _: () = msg_send![center, removeObserver: observer];
        release_object(observer);
    }
}

// ---------------------------------------------------------------------------
// TextInput completion: field-editor popup + session bridge
// ---------------------------------------------------------------------------

thread_local! {
    /// Completion items and popup-session state per `TextInput` widget id;
    /// the AppKit completion delegate callbacks read and update
    /// it. Cleared by `remove()` and by an empty item list.
    static COMPLETIONS: RefCell<HashMap<u64, text_completion::CompletionWiring>> =
        RefCell::new(HashMap::new());
}

/// The Cocoa `TextInput` completion mapping.
///
/// AppKit's completion surface is the field-editor popup: the user invokes
/// `complete:` (F5 or Option-Escape) and AppKit asks the control's delegate
/// (`control:textView:completions:forPartialWordRange:indexOfSelectedItem:`)
/// for candidates, then inserts a single candidate or shows the popup list
/// (Up/Down/Enter/click belong to AppKit; the shared contract is only about
/// the two events). The lane filters the shared list with the same predicate
/// as GTK, tracks the popup session so exactly one of
/// `UiEvent::SuggestionSelected` / `UiEvent::SuggestionDismissed` fires per
/// session, and keeps the IME guard: while the field editor holds
/// marked (preedit) text no candidates are offered, and an open session is
/// dismissed when the composition takes over.
mod text_completion {
    /// Lane-owned filter (GTK parity): case-insensitive `starts_with` on the
    /// trimmed query; an empty query matches nothing.
    pub(super) fn completion_item_matches(item: &str, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        !query.is_empty() && item.to_lowercase().starts_with(&query)
    }

    /// Splits the field text around the partial-word range AppKit reports:
    /// `(prefix, query, suffix)`. Ranges are UTF-16 code-unit offsets (the
    /// field editor's convention); an out-of-range range degrades to the
    /// whole text as the query with empty context.
    pub(super) fn split_partial_word(
        text: &str,
        location: usize,
        length: usize,
    ) -> (String, String, String) {
        let mut utf16_offset = 0usize;
        let mut start: Option<usize> = None;
        let mut end: Option<usize> = None;
        for (byte_index, ch) in text.char_indices() {
            if start.is_none() && utf16_offset >= location {
                start = Some(byte_index);
            }
            if end.is_none() && utf16_offset >= location.saturating_add(length) {
                end = Some(byte_index);
            }
            utf16_offset += ch.len_utf16();
        }
        let start = start.unwrap_or(text.len());
        let end = end.unwrap_or(text.len());
        if start > end {
            return (String::new(), text.to_owned(), String::new());
        }
        (
            text[..start].to_owned(),
            text[start..end].to_owned(),
            text[end..].to_owned(),
        )
    }

    /// One resolution of an open popup session.
    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum SessionOutcome {
        /// The field text became an offered candidate: the user accepted it.
        Selected(String),
        /// The popup closed without acceptance (Escape, blur, no matches).
        Dismissed,
    }

    /// The stored list plus its popup-session tracker for one `TextInput`.
    #[derive(Default)]
    pub(super) struct CompletionWiring {
        /// The full shared suggestion list (filtered per request).
        pub(super) items: Vec<String>,
        /// The popup-session tracker.
        pub(super) session: CompletionSession,
    }

    /// Popup-session tracker carrying the shared contract: at most one
    /// outcome per session, and never a dismissal after a selection.
    ///
    /// An offer records the field context around the partial word so the
    /// inserted candidate is recognizable: AppKit replaces the partial word,
    /// so the committed text is `prefix + candidate + suffix`.
    #[derive(Default)]
    pub(super) struct CompletionSession {
        candidates: Vec<String>,
        prefix: String,
        suffix: String,
        open: bool,
    }

    impl CompletionSession {
        /// Test oracle for the session lifecycle; production callbacks act on
        /// the returned outcomes instead.
        #[cfg(test)]
        pub(super) fn is_open(&self) -> bool {
            self.open
        }

        /// Records a completion offer with its field context. An offer
        /// without candidates closes an open session (the popup has nothing
        /// left to show).
        pub(super) fn offered(
            &mut self,
            candidates: Vec<String>,
            prefix: String,
            suffix: String,
        ) -> Option<SessionOutcome> {
            if candidates.is_empty() {
                return self.dismissed();
            }
            self.candidates = candidates;
            self.prefix = prefix;
            self.suffix = suffix;
            self.open = true;
            None
        }

        /// Resolves a text change against the open session: an inserted
        /// candidate reports acceptance, and a text whose partial word no
        /// longer matches any stored item reports dismissal (GTK parity) -
        /// otherwise the session stays open (the popup still has rows).
        pub(super) fn text_changed(
            &mut self,
            text: &str,
            items: &[String],
        ) -> Option<SessionOutcome> {
            if !self.open {
                return None;
            }
            let committed = self
                .candidates
                .iter()
                .find(|candidate| text == format!("{}{}{}", self.prefix, candidate, self.suffix))
                .cloned();
            if let Some(candidate) = committed {
                self.close();
                return Some(SessionOutcome::Selected(candidate));
            }
            let query = text
                .strip_prefix(self.prefix.as_str())
                .and_then(|rest| rest.strip_suffix(self.suffix.as_str()))
                .unwrap_or(text);
            if !items
                .iter()
                .any(|item| completion_item_matches(item, query))
            {
                self.close();
                return Some(SessionOutcome::Dismissed);
            }
            None
        }

        /// Closes an open session (Escape, blur, composition start).
        pub(super) fn dismissed(&mut self) -> Option<SessionOutcome> {
            if !self.open {
                return None;
            }
            self.close();
            Some(SessionOutcome::Dismissed)
        }

        fn close(&mut self) {
            self.open = false;
            self.candidates.clear();
            self.prefix.clear();
            self.suffix.clear();
        }
    }
}

/// `NSRange` as seen by the completion delegate method. The upstream type
/// does not implement `objc::Encode`, so a transparent wrapper carries the
/// encoding; layout and ABI match `NSRange` exactly.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct CompletionRange(NSRange);

// SAFETY: repr(transparent) preserves NSRange's layout, and its encoding is used unchanged.
unsafe impl objc2::encode::Encode for CompletionRange {
    const ENCODING: objc2::encode::Encoding = NSRange::ENCODING;
}

/// `NSInteger *` as seen by the completion delegate method (the out-pointer
/// carrying the popup's default selection). Pointer types carry no `Encode`
/// impl, so a transparent wrapper provides one.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct SelectedItemOut(*mut i64);

// SAFETY: repr(transparent) preserves the NSInteger pointer ABI used by this out-parameter.
unsafe impl objc2::encode::Encode for SelectedItemOut {
    const ENCODING: objc2::encode::Encoding = <*mut i64>::ENCODING;
}

/// Returns the process-wide completion delegate class,
/// registering it on first use. One delegate instance per completion-enabled
/// `TextInput`; the ivar carries its widget id.
fn completion_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiCompletionDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiCompletionDelegate", class!(NSObject))
        .expect("NativeGuiCompletionDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(control:textView:completions:forPartialWordRange:indexOfSelectedItem:),
            handle_completions
                as unsafe extern "C-unwind" fn(
                    id,
                    Sel,
                    id,
                    id,
                    id,
                    CompletionRange,
                    SelectedItemOut,
                ) -> id,
        );
        decl.add_method(
            sel!(controlTextDidChange:),
            handle_completion_text_changed as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(controlTextDidEndEditing:),
            handle_completion_editing_ended as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(control:textView:doCommandBySelector:),
            handle_completion_command as unsafe extern "C-unwind" fn(id, Sel, id, id, Sel) -> BOOL,
        );
    }
    decl.register()
}

/// Creates a completion delegate instance bound to `widget_id`.
unsafe fn make_completion_delegate(widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let delegate: id = msg_send![completion_delegate_class(), new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        delegate
    }
}

/// Pushes a resolved session outcome as the shared suggestion event.
fn push_completion_outcome(widget_id: u64, outcome: text_completion::SessionOutcome) {
    push_bridged_event(match outcome {
        text_completion::SessionOutcome::Selected(text) => UiEvent::SuggestionSelected {
            widget_id: WidgetId(widget_id),
            text,
        },
        text_completion::SessionOutcome::Dismissed => UiEvent::SuggestionDismissed {
            widget_id: WidgetId(widget_id),
        },
    });
}

/// `control:textView:completions:forPartialWordRange:indexOfSelectedItem:`:
/// answers AppKit's completion request with the filtered shared
/// list.
///
/// A pending session is resolved first (the popup's insertion is visible in
/// the text by the time AppKit asks again), then this request's offer is
/// recorded. The top candidate is pre-selected so Return commits the first
/// row, matching the shared Up/Down/Enter contract. An empty array is
/// returned when nothing can be offered - including while the IME
/// guard is active (marked text means the composition owns the field).
unsafe extern "C-unwind" fn handle_completions(
    this: id,
    _cmd: Sel,
    _control: id,
    text_view: id,
    _words: id,
    range: CompletionRange,
    selected: SelectedItemOut,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let array: id = msg_send![class!(NSMutableArray), array];
        if text_view == nil {
            return array;
        }
        let marked: BOOL = msg_send![text_view, hasMarkedText];
        if marked == YES {
            return array;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let value: id = msg_send![text_view, string];
        let text = nsstring_to_string(value);
        let (prefix, query, suffix) =
            text_completion::split_partial_word(&text, range.0.location, range.0.length);

        // Resolve a pending session against the current text: a candidate
        // the popup inserted is visible here.
        let resolved = COMPLETIONS.with(|map| {
            map.borrow_mut()
                .get_mut(&widget_id)
                .and_then(|wiring| wiring.session.text_changed(&text, &wiring.items))
        });
        if let Some(outcome) = resolved {
            let accepted = matches!(outcome, text_completion::SessionOutcome::Selected(_));
            push_completion_outcome(widget_id, outcome);
            if accepted {
                // The session ended with the acceptance; do not reopen it on
                // this follow-up request.
                return array;
            }
        }

        let (candidates, offered) = COMPLETIONS.with(|map| {
            let mut map = map.borrow_mut();
            let Some(wiring) = map.get_mut(&widget_id) else {
                return (Vec::new(), None);
            };
            let candidates: Vec<String> = wiring
                .items
                .iter()
                .filter(|item| text_completion::completion_item_matches(item, &query))
                .cloned()
                .collect();
            let outcome =
                wiring
                    .session
                    .offered(candidates.clone(), prefix.clone(), suffix.clone());
            (candidates, outcome)
        });
        if let Some(outcome) = offered {
            push_completion_outcome(widget_id, outcome);
        }
        if candidates.is_empty() || selected.0.is_null() {
            return array;
        }
        // Pre-select the top match: Return commits the first row.
        *selected.0 = 0;
        for candidate in &candidates {
            let item = make_nsstring(candidate);
            let _: () = msg_send![array, addObject: item];
            release_object(item);
        }
        array
    }
}

/// `controlTextDidChange:`: resolves an open session against the
/// new text; while marked text is present the composition owns the field and
/// a popup that was open is dismissed.
unsafe extern "C-unwind" fn handle_completion_text_changed(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let control: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if control == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let value: id = msg_send![control, stringValue];
        let text = nsstring_to_string(value);
        push_bridged_event(UiEvent::TextChanged {
            widget_id: WidgetId(widget_id),
            text: text.clone(),
        });

        let editor: id = msg_send![control, currentEditor];
        let marked: BOOL = if editor == nil {
            NO
        } else {
            msg_send![editor, hasMarkedText]
        };
        if marked == YES {
            let outcome = COMPLETIONS.with(|map| {
                map.borrow_mut()
                    .get_mut(&widget_id)
                    .and_then(|wiring| wiring.session.dismissed())
            });
            if let Some(outcome) = outcome {
                push_completion_outcome(widget_id, outcome);
            }
            return;
        }
        let outcome = COMPLETIONS.with(|map| {
            let mut map = map.borrow_mut();
            let wiring = map.get_mut(&widget_id)?;
            wiring.session.text_changed(&text, &wiring.items)
        });
        if let Some(outcome) = outcome {
            push_completion_outcome(widget_id, outcome);
        }
    }
}

/// `controlTextDidEndEditing:`: a focus move ends the completion
/// session without acceptance.
unsafe extern "C-unwind" fn handle_completion_editing_ended(
    this: id,
    _cmd: Sel,
    _notification: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
    let outcome = COMPLETIONS.with(|map| {
        map.borrow_mut()
            .get_mut(&widget_id)
            .and_then(|wiring| wiring.session.dismissed())
    });
    if let Some(outcome) = outcome {
        push_completion_outcome(widget_id, outcome);
    }
}

/// `control:textView:doCommandBySelector:`: Escape cancels the
/// completion session (`cancelOperation:`), and the stroke stays unhandled
/// (`NO`) so AppKit's own cancel behaviour is intact - the GTK lane's
/// `Proceed` parity.
unsafe extern "C-unwind" fn handle_completion_command(
    this: id,
    _cmd: Sel,
    _control: id,
    _text_view: id,
    command: Sel,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if command == sel!(cancelOperation:) {
            let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
            let outcome = COMPLETIONS.with(|map| {
                map.borrow_mut()
                    .get_mut(&widget_id)
                    .and_then(|wiring| wiring.session.dismissed())
            });
            if let Some(outcome) = outcome {
                push_completion_outcome(widget_id, outcome);
            }
        }
        NO
    }
}

/// Strictly parses a `SpinBox` text entry without accepting trailing garbage.
fn parse_spin_box_text(text: &str) -> Option<i64> {
    text.trim().parse::<i64>().ok()
}

/// Clamps a `SpinBox` integer value to `[min, max]` within `i32` bounds.
fn clamp_spin_box_value(value: i64, min: f64, max: f64) -> i32 {
    let min_i = min.round();
    let max_i = max.round().max(min_i);
    let lo = min_i.clamp(i32::MIN as f64, i32::MAX as f64) as i64;
    let hi = max_i.clamp(i32::MIN as f64, i32::MAX as f64) as i64;
    value.clamp(lo, hi) as i32
}

/// Advances a `SpinBox` value by `delta_steps * step`, clamped to `[min, max]`.
#[cfg(feature = "widgets-range")]
fn step_spin_box_value(current: i64, step: f64, delta_steps: i64, min: f64, max: f64) -> i32 {
    let inc = step.round().max(1.0).clamp(1.0, i32::MAX as f64) as i64;
    let next = current.saturating_add(inc.saturating_mul(delta_steps));
    clamp_spin_box_value(next, min, max)
}

/// Commits the editable `NSTextField` of a `SpinBox` on Return or focus loss,
/// clamping numeric entries to `[minValue, maxValue]`, reverting non-numeric
/// text back to the stepper's value, and emitting `UiEvent::ValueChanged` only
/// when the effective integer value actually changed.
///
/// # Safety
///
/// Caller must run on AppKit's main thread with valid `field`/`stepper` pointers.
unsafe fn commit_spin_box_field(widget_id: u64, field: id, stepper: id) -> Option<UiEvent> {
    if stepper == nil {
        return None;
    }
    // SAFETY: AppKit stays on the main thread; stepper and field are live controls for this SpinBox.
    unsafe {
        let min: f64 = msg_send![stepper, minValue];
        let max: f64 = msg_send![stepper, maxValue];
        let prev = clamp_spin_box_value(msg_send![stepper, integerValue], min, max);
        let committed = if field != nil {
            let text_obj: id = msg_send![field, stringValue];
            let text = nsstring_to_string(text_obj);
            let target = match parse_spin_box_text(&text) {
                Some(parsed) => clamp_spin_box_value(parsed, min, max),
                None => prev,
            };
            let _: () = msg_send![stepper, setDoubleValue: f64::from(target)];
            if text.trim() != target.to_string() {
                let _: () = msg_send![field, takeIntegerValueFrom: stepper];
            }
            target
        } else {
            prev
        };
        if committed != prev {
            Some(UiEvent::ValueChanged {
                widget_id: WidgetId(widget_id),
                value: committed,
            })
        } else {
            None
        }
    }
}

/// Returns the process-wide `SpinBox` field delegate class, registering it on
/// first use. Mirrors Win32 `EN_CHANGE` / `UDS_ARROWKEYS` and GTK `SpinButton`
/// by syncing the companion `NSStepper` while typing, committing/clamping on
/// focus loss, and stepping on Up/Down arrows.
#[cfg(feature = "widgets-range")]
fn spin_box_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiSpinBoxDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiSpinBoxDelegate", class!(NSObject))
        .expect("NativeGuiSpinBoxDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    decl.add_ivar::<u64>("nativeGuiStepper");
    // SAFETY: AppKit stays on the main thread; selectors and ABI types match NSControlTextEditingDelegate.
    unsafe {
        decl.add_method(
            sel!(controlTextDidChange:),
            handle_spin_box_text_changed as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(controlTextDidEndEditing:),
            handle_spin_box_editing_ended as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(control:textView:doCommandBySelector:),
            handle_spin_box_command as unsafe extern "C-unwind" fn(id, Sel, id, id, Sel) -> BOOL,
        );
    }
    decl.register()
}

/// Creates a retained `NativeGuiSpinBoxDelegate` bound to `widget_id` and `stepper`.
///
/// # Safety
///
/// Caller must run on AppKit's main thread and pass a live `NSStepper` (`stepper`).
#[cfg(feature = "widgets-range")]
unsafe fn make_spin_box_delegate(widget_id: WidgetId, stepper: id) -> id {
    // SAFETY: AppKit stays on the main thread; NativeGuiSpinBoxDelegate is registered and +1 retained.
    unsafe {
        let delegate: id = msg_send![spin_box_delegate_class(), new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        (*delegate).set_ivar("nativeGuiStepper", stepper as usize as u64);
        delegate
    }
}

/// Syncs `stepper` and emits `UiEvent::ValueChanged` while editing `field`
/// whenever `field` contains a valid integer whose clamped value changed.
#[cfg(feature = "widgets-range")]
unsafe fn sync_spin_box_on_text_change(widget_id: u64, field: id, stepper: id) {
    if field == nil || stepper == nil {
        return;
    }
    // SAFETY: AppKit stays on the main thread; field and stepper are live SpinBox controls.
    unsafe {
        let text_obj: id = msg_send![field, stringValue];
        let text = nsstring_to_string(text_obj);
        let Some(parsed) = parse_spin_box_text(&text) else {
            return;
        };
        let min: f64 = msg_send![stepper, minValue];
        let max: f64 = msg_send![stepper, maxValue];
        let prev: i64 = msg_send![stepper, integerValue];
        let clamped = clamp_spin_box_value(parsed, min, max);
        if i64::from(clamped) != prev {
            let _: () = msg_send![stepper, setDoubleValue: f64::from(clamped)];
            push_bridged_event(UiEvent::ValueChanged {
                widget_id: WidgetId(widget_id),
                value: clamped,
            });
        }
    }
}

/// `controlTextDidChange:` for `SpinBox` value fields: keeps `NSStepper` synced
/// and emits `ValueChanged` immediately so steppers and apps stay in sync.
#[cfg(feature = "widgets-range")]
unsafe extern "C-unwind" fn handle_spin_box_text_changed(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit invokes delegate callbacks on its main thread with valid delegate/notification objects.
    unsafe {
        let control: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if control == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let stepper_ptr: u64 = *this.get_ivar("nativeGuiStepper");
        sync_spin_box_on_text_change(widget_id, control, stepper_ptr as usize as id);
    }
}

/// `controlTextDidEndEditing:` for `SpinBox` value fields: clamps/normalizes
/// pending edits when focus leaves the field.
#[cfg(feature = "widgets-range")]
unsafe extern "C-unwind" fn handle_spin_box_editing_ended(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit invokes delegate callbacks on its main thread with valid delegate/notification objects.
    unsafe {
        let control: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if control == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let stepper_ptr: u64 = *this.get_ivar("nativeGuiStepper");
        if let Some(event) = commit_spin_box_field(widget_id, control, stepper_ptr as usize as id) {
            push_bridged_event(event);
        }
    }
}

/// `control:textView:doCommandBySelector:` for `SpinBox`: Up/Down arrow keys
/// step the value within `[minValue, maxValue]` and update both controls.
#[cfg(feature = "widgets-range")]
unsafe extern "C-unwind" fn handle_spin_box_command(
    this: id,
    _cmd: Sel,
    control: id,
    _text_view: id,
    command: Sel,
) -> BOOL {
    // SAFETY: AppKit invokes delegate callbacks on its main thread with valid delegate/control objects.
    unsafe {
        let delta_steps = if command == sel!(moveUp:) {
            1i64
        } else if command == sel!(moveDown:) {
            -1i64
        } else {
            return NO;
        };
        if control == nil {
            return NO;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let stepper_ptr: u64 = *this.get_ivar("nativeGuiStepper");
        let stepper = stepper_ptr as usize as id;
        if stepper == nil {
            return NO;
        }
        let min: f64 = msg_send![stepper, minValue];
        let max: f64 = msg_send![stepper, maxValue];
        let step: f64 = msg_send![stepper, increment];
        let prev = clamp_spin_box_value(msg_send![stepper, integerValue], min, max);
        let text_obj: id = msg_send![control, stringValue];
        let text = nsstring_to_string(text_obj);
        let base = parse_spin_box_text(&text)
            .map(|value| i64::from(clamp_spin_box_value(value, min, max)))
            .unwrap_or_else(|| i64::from(prev));
        let next = step_spin_box_value(base, step, delta_steps, min, max);
        let _: () = msg_send![stepper, setDoubleValue: f64::from(next)];
        let _: () = msg_send![control, takeIntegerValueFrom: stepper];
        let editor: id = msg_send![control, currentEditor];
        if editor != nil {
            let _: () = msg_send![editor, selectAll: nil];
        }
        if next != prev {
            push_bridged_event(UiEvent::ValueChanged {
                widget_id: WidgetId(widget_id),
                value: next,
            });
        }
        YES
    }
}

// ---------------------------------------------------------------------------
// TextArea & RichText: NSTextView delegates for text/selection changes
// ---------------------------------------------------------------------------

/// Allocates a retained delegate instance of `class` with `"nativeGuiWidgetId"` set.
unsafe fn make_widget_id_delegate(class: &'static Class, widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; `class` defines `u64` ivar `"nativeGuiWidgetId"`, and `+1` ownership transfers to the caller.
    unsafe {
        let delegate: id = msg_send![class, new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        delegate
    }
}

/// Process-wide `NSTextView` delegate class for `WidgetKind::TextArea`,
/// reporting live text edits as `UiEvent::TextChanged` without overriding
/// Backtab focus navigation or emitting cursor-selection events.
#[cfg(feature = "widgets-text")]
fn text_area_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiTextAreaDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiTextAreaDelegate", class!(NSObject))
        .expect("NativeGuiTextAreaDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(textDidChange:),
            handle_rich_text_did_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// Creates a text area delegate instance bound to `widget_id`.
#[cfg(feature = "widgets-text")]
unsafe fn make_text_area_delegate(widget_id: WidgetId) -> id {
    // SAFETY: `text_area_delegate_class()` defines `"nativeGuiWidgetId"` and stays on the AppKit main thread.
    unsafe { make_widget_id_delegate(text_area_delegate_class(), widget_id) }
}

fn rich_text_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiRichTextDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiRichTextDelegate", class!(NSObject))
        .expect("NativeGuiRichTextDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(textDidChange:),
            handle_rich_text_did_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(textView:doCommandBySelector:),
            handle_rich_text_command as unsafe extern "C-unwind" fn(id, Sel, id, Sel) -> BOOL,
        );
        decl.add_method(
            sel!(textViewDidChangeSelection:),
            handle_rich_text_selection_did_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// NSTextView normally uses Backtab for focus navigation. In an editable
/// rich text control, report it and insert a tab just like Tab, allowing the
/// Markdown app to transform that insertion into a list outdent.
unsafe extern "C-unwind" fn handle_rich_text_command(
    this: id,
    _cmd: Sel,
    view: id,
    command: Sel,
) -> BOOL {
    if command != sel!(insertBacktab:) {
        return NO;
    }
    // SAFETY: AppKit invokes this delegate on UI thread with live NSTextView; insertText:replacementRange: has NSTextInputClient ABI.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        push_bridged_event(UiEvent::KeyDown {
            widget_id: WidgetId(widget_id),
            key: "Tab".to_owned(),
            ctrl: false,
            shift: true,
            alt: false,
        });
        let tab = make_nsstring("\t");
        let range: NSRange = msg_send![view, selectedRange];
        let _: () = msg_send![view, insertText: tab, replacementRange: range];
        release_object(tab);
    }
    YES
}

/// Creates a rich text delegate instance bound to `widget_id`.
unsafe fn make_rich_text_delegate(widget_id: WidgetId) -> id {
    // SAFETY: `rich_text_delegate_class()` defines `"nativeGuiWidgetId"` and stays on the AppKit main thread.
    unsafe { make_widget_id_delegate(rich_text_delegate_class(), widget_id) }
}

/// `textDidChange:`: reports live text edits from `NSTextView`.
unsafe extern "C-unwind" fn handle_rich_text_did_change(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let text_view: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if text_view == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let str_obj: id = msg_send![text_view, string];
        let text = nsstring_to_string(str_obj);
        push_bridged_event(UiEvent::TextChanged {
            widget_id: WidgetId(widget_id),
            text,
        });
    }
}

/// `textViewDidChangeSelection:`: reports selection changes from `NSTextView`.
unsafe extern "C-unwind" fn handle_rich_text_selection_did_change(
    this: id,
    _cmd: Sel,
    notification: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let text_view: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if text_view == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let range: NSRange = msg_send![text_view, selectedRange];
        let str_obj: id = msg_send![text_view, string];
        let length: usize = msg_send![str_obj, length];
        let (selected, index) =
            if range.length > 0 && range.location.saturating_add(range.length) <= length {
                let sub: id = msg_send![str_obj, substringWithRange: range];
                (Some(nsstring_to_string(sub)), Some(range.location as usize))
            } else {
                (None, Some(range.location as usize))
            };
        push_bridged_event(UiEvent::SelectionChanged {
            widget_id: WidgetId(widget_id),
            selected,
            index,
        });
    }
}

// ---------------------------------------------------------------------------
// ComboBox: NSComboBoxDelegate for selection changes
// ---------------------------------------------------------------------------

/// Process-wide `NSComboBoxDelegate` class reporting user item selections as
/// `UiEvent::SelectionChanged` while respecting [`selection_echo_suppressed`].
#[cfg(feature = "widgets-choice")]
fn combo_box_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiComboBoxDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiComboBoxDelegate", class!(NSObject))
        .expect("NativeGuiComboBoxDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(comboBoxSelectionDidChange:),
            handle_combo_box_selection_did_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
    }
    decl.register()
}

/// Creates a combo box delegate instance bound to `widget_id`.
#[cfg(feature = "widgets-choice")]
unsafe fn make_combo_box_delegate(widget_id: WidgetId) -> id {
    // SAFETY: `combo_box_delegate_class()` defines `"nativeGuiWidgetId"` and stays on the AppKit main thread.
    unsafe { make_widget_id_delegate(combo_box_delegate_class(), widget_id) }
}

/// `comboBoxSelectionDidChange:`: reports user selection changes from `NSComboBox`.
#[cfg(feature = "widgets-choice")]
unsafe extern "C-unwind" fn handle_combo_box_selection_did_change(
    this: id,
    _cmd: Sel,
    notification: id,
) {
    if selection_echo_suppressed() {
        return;
    }
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let combo: id = if notification == nil {
            nil
        } else {
            msg_send![notification, object]
        };
        if combo == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let raw_index: i64 = msg_send![combo, indexOfSelectedItem];
        let count: i64 = msg_send![combo, numberOfItems];
        let index = (raw_index >= 0 && raw_index < count).then_some(raw_index as usize);
        let selected = if let Some(idx) = index {
            let item_obj: id = msg_send![combo, itemObjectValueAtIndex: idx as i64];
            if item_obj != nil {
                Some(nsstring_to_string(item_obj))
            } else {
                let str_obj: id = msg_send![combo, stringValue];
                (str_obj != nil).then(|| nsstring_to_string(str_obj))
            }
        } else {
            None
        };
        push_bridged_event(UiEvent::SelectionChanged {
            widget_id: WidgetId(widget_id),
            selected,
            index,
        });
    }
}

/// Maps a UTF-8 byte range onto AppKit `NSRange` (UTF-16 code units) on `text`.
fn utf8_range_to_utf16_nsrange(text: &str, byte_range: &std::ops::Range<usize>) -> NSRange {
    let text_len = text.len();
    let mut start = byte_range.start.min(text_len);
    let mut end = byte_range.end.min(text_len);
    if end < start {
        end = start;
    }
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let loc = text[..start].encode_utf16().count();
    let len = text[start..end].encode_utf16().count();
    NSRange::new(loc, len)
}

/// The given font (or the system UI font) with bold/italic traits applied
/// and `size` forced in points. Uses the descriptor path, not
/// `NSFontManager convertFont:toHaveTrait:`, which can swap in a heading
/// face at a different size.
// SAFETY: The caller keeps AppKit work on the main thread; fonts and descriptors are live, and `fontWithDescriptor:size:` matches its ABI.
unsafe fn font_with_traits(base_font: id, size: f64, bold: bool, italic: bool) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; fonts and descriptors are live, and `fontWithDescriptor:size:` matches its ABI.
    unsafe {
        let fallback: id = msg_send![class!(NSFont), systemFontOfSize: size];
        let source = if base_font != nil {
            base_font
        } else {
            fallback
        };
        if source == nil {
            return fallback;
        }
        let descriptor: id = msg_send![source, fontDescriptor];
        if descriptor == nil {
            return fallback;
        }
        let mut traits: u32 = msg_send![descriptor, symbolicTraits];
        if italic {
            traits |= NS_ITALIC_FONT_MASK as u32;
        }
        if bold {
            traits |= NS_BOLD_FONT_MASK as u32;
        }
        let styled: id = msg_send![descriptor, fontDescriptorWithSymbolicTraits: traits];
        let desc = if styled != nil { styled } else { descriptor };
        let font: id = msg_send![class!(NSFont), fontWithDescriptor: desc, size: size];
        if font == nil {
            return fallback;
        }
        font
    }
}

/// Unscaled base font remembered for each `RichText` widget so
/// `apply_rich_text_runs` never samples a scaled run at index 0 via
/// `-[NSTextView font]`.
#[cfg_attr(not(feature = "widgets-text"), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq)]
enum RichTextBaseFont {
    System(f64),
    Monospace(f64),
}

#[cfg(feature = "widgets-text")]
unsafe fn resolve_rich_text_base_font(spec: Option<RichTextBaseFont>) -> id {
    // SAFETY: AppKit stays on the main thread; NSFont class selectors return autoreleased NSFont objects.
    unsafe {
        let font: id = match spec {
            None => msg_send![class!(NSFont), userFontOfSize: 0.0f64],
            Some(RichTextBaseFont::System(size)) => {
                msg_send![class!(NSFont), systemFontOfSize: size]
            }
            Some(RichTextBaseFont::Monospace(size)) => {
                msg_send![class!(NSFont), userFixedPitchFontOfSize: size]
            }
        };
        if font != nil {
            font
        } else {
            msg_send![class!(NSFont), systemFontOfSize: 12.0f64]
        }
    }
}

/// Applies styled `TextRun`s to an AppKit `NSTextView`'s `NSTextStorage`.
unsafe fn apply_rich_text_runs(text_view: id, base_font: id, runs: &[TextRun]) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let text_storage: id = msg_send![text_view, textStorage];
        if text_storage == nil {
            return;
        }
        let total_utf16_len: usize = msg_send![text_storage, length];
        if total_utf16_len == 0 {
            return;
        }
        let full_range = NSRange::new(0, total_utf16_len);
        // Resolve the unscaled base font ONCE before editing textStorage
        // attributes, never inside the run loop: in AppKit (`isRichText == YES`),
        // `-[NSTextView font]` returns character 0's attribute font, so styling
        // a heading (`1.75x`) or `#` marker (`0.85x`) at index 0 otherwise
        // skewed every subsequent run (including Markdown tables) and compounded
        // across edits.
        let default_font: id = if base_font != nil {
            base_font
        } else {
            let current: id = msg_send![text_view, font];
            if current != nil {
                current
            } else {
                msg_send![class!(NSFont), userFontOfSize: 0.0f64]
            }
        };
        let base_size: f64 = if default_font != nil {
            msg_send![default_font, pointSize]
        } else {
            msg_send![class!(NSFont), systemFontSize]
        };

        let _: () = msg_send![text_storage, beginEditing];

        // Reset attributes across the entire text storage
        let default_attrs: id = msg_send![class!(NSMutableDictionary), dictionary];
        if default_font != nil {
            let _: () =
                msg_send![default_attrs, setObject: default_font, forKey: NSFontAttributeName];
        }
        // `-[NSTextView textColor]` reports character 0's color once the
        // storage holds attributes, so a colored first run (a leading comment
        // in a code editor) would leak into every unstyled run. Use the
        // appearance-aware system text color instead.
        let default_color: id = msg_send![class!(NSColor), textColor];
        if default_color != nil {
            let _: () = msg_send![
                default_attrs,
                setObject: default_color,
                forKey: NSForegroundColorAttributeName
            ];
        }
        let _: () = msg_send![text_storage, setAttributes: default_attrs, range: full_range];

        let str_obj: id = msg_send![text_storage, string];
        let text = nsstring_to_string(str_obj);

        for run in runs {
            let ns_range = utf8_range_to_utf16_nsrange(&text, &run.range);
            if ns_range.length == 0 || ns_range.location >= total_utf16_len {
                continue;
            }
            let clamped_len = ns_range.length.min(total_utf16_len - ns_range.location);
            let valid_range = NSRange::new(ns_range.location, clamped_len);

            let attrs: id = msg_send![class!(NSMutableDictionary), dictionary];

            // 1. Font styling (traits, monospace, scale).
            // `NSFontManager convertFont:toHaveTrait:` can substitute a
            // display/heading face at a much larger size, so bold/italic
            // body text blew up to ~2.5x (gui_markdown_editor). Derive
            // traits from the font descriptor and pin the point size against
            // the invariant `default_font`/`base_size`.
            let size: f64 = if let Some(scale) = run.style.scale {
                (base_size * scale as f64).max(1.0)
            } else {
                base_size
            };
            let mut font: id = if run.style.monospace {
                msg_send![class!(NSFont), userFixedPitchFontOfSize: size]
            } else {
                font_with_traits(default_font, size, run.style.bold, run.style.italic)
            };
            if font == nil {
                font = msg_send![class!(NSFont), systemFontOfSize: size];
            }
            if font != nil && run.style.monospace && (run.style.bold || run.style.italic) {
                font = font_with_traits(font, size, run.style.bold, run.style.italic);
            }
            if font != nil {
                let _: () = msg_send![attrs, setObject: font, forKey: NSFontAttributeName];
            }

            // 2. Foreground color
            if let Some(fg) = run.style.fg_color {
                let ns_fg = make_ns_color(fg);
                let _: () =
                    msg_send![attrs, setObject: ns_fg, forKey: NSForegroundColorAttributeName];
            } else if run.style.dimmed {
                let ns_sec: id = msg_send![class!(NSColor), secondaryLabelColor];
                if ns_sec != nil {
                    let _: () = msg_send![
                        attrs,
                        setObject: ns_sec,
                        forKey: NSForegroundColorAttributeName
                    ];
                }
            } else if run.style.link.is_some() {
                let link_color: id = msg_send![class!(NSColor), linkColor];
                if link_color != nil {
                    let _: () = msg_send![
                        attrs,
                        setObject: link_color,
                        forKey: NSForegroundColorAttributeName
                    ];
                }
            }

            // 3. Background color
            if let Some(bg) = run.style.bg_color {
                let ns_bg = make_ns_color(bg);
                let _: () =
                    msg_send![attrs, setObject: ns_bg, forKey: NSBackgroundColorAttributeName];
            }

            // 4. Underline
            if run.style.underline || run.style.link.is_some() {
                let num: id = msg_send![class!(NSNumber), numberWithInteger: 1i64];
                let _: () = msg_send![attrs, setObject: num, forKey: NSUnderlineStyleAttributeName];
            }

            // 5. Strikethrough
            if run.style.strikethrough {
                let num: id = msg_send![class!(NSNumber), numberWithInteger: 1i64];
                let _: () =
                    msg_send![attrs, setObject: num, forKey: NSStrikethroughStyleAttributeName];
            }

            // 6. Link
            if let Some(ref link) = run.style.link {
                let ns_link = make_nsstring(link);
                let url: id = msg_send![class!(NSURL), URLWithString: ns_link];
                if url != nil {
                    let _: () = msg_send![attrs, setObject: url, forKey: NSLinkAttributeName];
                } else {
                    let _: () = msg_send![attrs, setObject: ns_link, forKey: NSLinkAttributeName];
                }
                release_object(ns_link);
            }

            // 7. Paragraph indent
            if run.style.paragraph_indent > 0 {
                let paragraph: id = msg_send![class!(NSMutableParagraphStyle), new];
                let indent_pts = run.style.paragraph_indent as f64 * 20.0;
                let _: () = msg_send![paragraph, setFirstLineHeadIndent: indent_pts];
                let _: () = msg_send![paragraph, setHeadIndent: indent_pts];
                let _: () = msg_send![
                    attrs,
                    setObject: paragraph,
                    forKey: NSParagraphStyleAttributeName
                ];
                release_object(paragraph);
            }

            let _: () = msg_send![text_storage, addAttributes: attrs, range: valid_range];
        }

        let _: () = msg_send![text_storage, endEditing];
        let _: () = msg_send![text_view, setNeedsDisplay: YES];
    }
}

// ---------------------------------------------------------------------------
// Toolbar: window-owned NSToolbar + shared-rule click bridge
// ---------------------------------------------------------------------------

/// `NSToolbarSeparatorItemIdentifier`'s string value. AppKit does not mint
/// the separator item when the delegate returns nil (verified 2026-10-12),
/// so the delegate creates an `NSToolbarSeparatorItem` for this identifier;
/// repeated standard identifiers are supported (the same case as space items).
const TOOLBAR_SEPARATOR_IDENTIFIER: &str = "NSToolbarSeparatorItemIdentifier";

thread_local! {
    /// Toolbar rows and the retained action target per `Toolbar` widget id;
    /// the AppKit toolbar delegate and the action target read it.
    static TOOLBARS: RefCell<HashMap<u64, ToolbarWiring>> = RefCell::new(HashMap::new());
}

/// The state behind one `Toolbar` widget.
struct ToolbarWiring {
    /// The shared rows the native items mirror (also the validation source).
    rows: Vec<ToolbarItem>,
    /// Retained action target shared by the widget's toolbar items; AppKit
    /// keeps only a weak reference to an item's target.
    target: id,
}

/// `NSToolbarItemIdentifier` for one tool: both the widget and the
/// application-owned [`ToolId`], so a click or a validation can map back to
/// the shared row without a per-item object.
fn toolbar_tool_identifier(widget_id: WidgetId, tool_id: ToolId) -> String {
    format!("native_gui.tool.{}.{}", widget_id.0, tool_id.0)
}

/// Parses [`toolbar_tool_identifier`] back into `(widget, tool)`; `None` for
/// any identifier this lane did not mint (including standard ones).
fn parse_toolbar_tool_identifier(identifier: &str) -> Option<(WidgetId, ToolId)> {
    let rest = identifier.strip_prefix("native_gui.tool.")?;
    let (widget, tool) = rest.split_once('.')?;
    Some((WidgetId(widget.parse().ok()?), ToolId(tool.parse().ok()?)))
}

/// Returns the process-wide toolbar delegate class, registering it
/// on first use. One instance per `Toolbar` widget; the ivar carries its
/// widget id.
fn toolbar_delegate_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiToolbarDelegate") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiToolbarDelegate", class!(NSObject))
        .expect("NativeGuiToolbarDelegate class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:),
            handle_toolbar_item_for_identifier
                as unsafe extern "C-unwind" fn(id, Sel, id, id, BOOL) -> id,
        );
        decl.add_method(
            sel!(toolbarAllowedItemIdentifiers:),
            handle_toolbar_allowed_identifiers as unsafe extern "C-unwind" fn(id, Sel, id) -> id,
        );
        decl.add_method(
            sel!(toolbarDefaultItemIdentifiers:),
            handle_toolbar_allowed_identifiers as unsafe extern "C-unwind" fn(id, Sel, id) -> id,
        );
    }
    decl.register()
}

/// Creates a toolbar delegate instance bound to `widget_id`.
unsafe fn make_toolbar_delegate(widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let delegate: id = msg_send![toolbar_delegate_class(), new];
        (*delegate).set_ivar("nativeGuiWidgetId", widget_id.0);
        delegate
    }
}

/// `toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:`:
/// builds the AppKit item for one shared row. The separator identifier
/// returns a native `NSToolbarSeparatorItem` (AppKit does not synthesize it
/// when the delegate answers `nil`); any other identifier this lane did not
/// mint answers `nil`.
unsafe extern "C-unwind" fn handle_toolbar_item_for_identifier(
    _this: id,
    _cmd: Sel,
    _toolbar: id,
    identifier: id,
    _will_insert: BOOL,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let identifier_str = nsstring_to_string(identifier);
        if identifier_str == TOOLBAR_SEPARATOR_IDENTIFIER {
            // AppKit does not synthesize the separator item when the delegate
            // returns nil (verified by debug logging 2026-10-12); create it
            // explicitly so the toolbar shows native separators.
            let class: &Class =
                class_get("NSToolbarSeparatorItem").unwrap_or_else(|| class!(NSToolbarItem));
            let value = make_nsstring(TOOLBAR_SEPARATOR_IDENTIFIER);
            let item: id = msg_send![class, alloc];
            let item: id = msg_send![item, initWithItemIdentifier: value];
            release_object(value);
            return item;
        }
        let Some((widget_id, tool_id)) = parse_toolbar_tool_identifier(&identifier_str) else {
            return nil;
        };
        let tool = TOOLBARS.with(|map| {
            map.borrow()
                .get(&widget_id.0)
                .and_then(|wiring| toolbar::find_tool(&wiring.rows, tool_id))
                .cloned()
        });
        match tool {
            Some(tool) => make_toolbar_item(widget_id, &tool),
            None => nil,
        }
    }
}

/// `toolbarAllowedItemIdentifiers:`: exactly the identifiers the
/// widget's current rows mint, so AppKit accepts them at insert time.
unsafe extern "C-unwind" fn handle_toolbar_allowed_identifiers(
    this: id,
    _cmd: Sel,
    _toolbar: id,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let identifiers: Vec<String> = TOOLBARS.with(|map| {
            map.borrow()
                .get(&widget_id)
                .map(|wiring| {
                    wiring
                        .rows
                        .iter()
                        .map(|row| match row {
                            ToolbarItem::Tool(tool) => {
                                toolbar_tool_identifier(WidgetId(widget_id), tool.id)
                            }
                            ToolbarItem::Separator => TOOLBAR_SEPARATOR_IDENTIFIER.to_owned(),
                        })
                        .collect()
                })
                .unwrap_or_default()
        });
        let array: id = msg_send![class!(NSMutableArray), array];
        for identifier in identifiers {
            let value = make_nsstring(&identifier);
            let _: () = msg_send![array, addObject: value];
            release_object(value);
        }
        array
    }
}

/// Builds the AppKit item for one toolbar tool. Dropdown tools map
/// to `NSMenuToolbarItem` where AppKit provides it (macOS 10.15+) and fall
/// back to a plain item otherwise; their menu stays empty because the shared
/// contract composes dropdown content in the application after
/// `UiEvent::ToolDropdown`.
unsafe fn make_toolbar_item(widget_id: WidgetId, tool: &ToolSpec) -> id {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let class: &Class = if tool.dropdown {
            class_get("NSMenuToolbarItem").unwrap_or_else(|| class!(NSToolbarItem))
        } else {
            class!(NSToolbarItem)
        };
        let identifier = make_nsstring(&toolbar_tool_identifier(widget_id, tool.id));
        let item: id = msg_send![class, alloc];
        let item: id = msg_send![item, initWithItemIdentifier: identifier];
        release_object(identifier);
        if item == nil {
            return nil;
        }
        let palette = make_nsstring(&tool.label);
        let _: () = msg_send![item, setPaletteLabel: palette];
        let mut has_image = false;
        if tool.display != ToolDisplay::TextOnly {
            if let Some(role) = tool.icon {
                if let Some(image) = cocoa_stock_image(role) {
                    let _: () = msg_send![item, setImage: image];
                    has_image = true;
                }
            }
        }
        // Text-only items, and tools that have no icon so they draw their name
        // on a bordered bezel (`setTitle:`), must not also put that string in
        // `setLabel:` — AppKit would paint a caption under the pill
        // ("Left / Left" in gui_widget_toolbar, M9). Icon items keep the
        // label as the caption under the art.
        if tool.display == ToolDisplay::TextOnly || !has_image {
            let empty = make_nsstring("");
            let _: () = msg_send![item, setLabel: empty];
            release_object(empty);
        } else {
            let _: () = msg_send![item, setLabel: palette];
        }
        release_object(palette);
        let accessible_name = make_nsstring(&tool.accessible_name());
        // NSToolbarItem gained setAccessibilityLabel: on newer AppKit; older
        // runners (and some NSMenuToolbarItem subclasses) do not implement it.
        let responds_a11y: bool = msg_send![item, respondsToSelector: sel!(setAccessibilityLabel:)];
        if responds_a11y {
            let _: () = msg_send![item, setAccessibilityLabel: accessible_name];
        }
        release_object(accessible_name);
        // An icon-only tool keeps its label as the tooltip source (the shared
        // `ToolDisplay` contract).
        let tooltip = tool
            .tooltip
            .clone()
            .or_else(|| (tool.display == ToolDisplay::IconOnly).then(|| tool.label.clone()));
        if let Some(tooltip) = tooltip {
            let tip = make_nsstring(&tooltip);
            let _: () = msg_send![item, setToolTip: tip];
            release_object(tip);
        }
        // Without an image a bordered item draws an empty bezel; give it
        // a title instead, which AppKit renders as a text push button (10.15+).
        let responds_title: bool = msg_send![item, respondsToSelector: sel!(setTitle:)];
        if !has_image && responds_title {
            let title = make_nsstring(&tool.label);
            let _: () = msg_send![item, setTitle: title];
            release_object(title);
            let _: () = msg_send![item, setBordered: YES];
        }
        if tool.dropdown {
            let menu: id = msg_send![class!(NSMenu), new];
            if menu != nil {
                let _: () = msg_send![menu, setAutoenablesItems: false];
                let _: () = msg_send![item, setMenu: menu];
                release_object(menu);
            }
            let _: () = msg_send![item, setShowsIndicator: YES];
        }
        let target =
            TOOLBARS.with(|map| map.borrow().get(&widget_id.0).map(|wiring| wiring.target));
        if let Some(target) = target {
            let _: () = msg_send![item, setTarget: target];
            let _: () = msg_send![item, setAction: sel!(nativeGuiHandleAction:)];
        }
        let enabled: BOOL = if tool.enabled { YES } else { NO };
        let _: () = msg_send![item, setEnabled: enabled];
        // The delegate returns a +0 object; the toolbar retains what it keeps.
        let _: id = msg_send![item, autorelease];
        item
    }
}

/// Rebuilds the native `NSToolbar` items from the shared rows:
/// every current item is removed, then one insertion per row - tool rows
/// through the delegate, separator rows through AppKit's standard item.
unsafe fn rebuild_toolbar_items(widget_id: WidgetId, toolbar: id, rows: &[ToolbarItem]) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        // An all-text toolbar shows its titled bezels without a duplicate caption
        // row underneath; any icon tool keeps AppKit's default mode.
        let all_text = rows.iter().filter_map(ToolbarItem::tool_spec).count() > 0
            && rows
                .iter()
                .filter_map(ToolbarItem::tool_spec)
                .all(|tool| tool.display == ToolDisplay::TextOnly);
        let mode: u64 = if all_text { 2 } else { 0 }; // IconOnly / Default
        let _: () = msg_send![toolbar, setDisplayMode: mode];
        let items: id = msg_send![toolbar, items];
        if items != nil {
            let count: usize = msg_send![items, count];
            for _ in 0..count {
                let _: () = msg_send![toolbar, removeItemAtIndex: 0i64];
            }
        }
        for row in rows {
            let identifier = match row {
                ToolbarItem::Tool(tool) => toolbar_tool_identifier(widget_id, tool.id),
                ToolbarItem::Separator => TOOLBAR_SEPARATOR_IDENTIFIER.to_owned(),
            };
            let current_items: id = msg_send![toolbar, items];
            let current_count: usize = if current_items != nil {
                msg_send![current_items, count]
            } else {
                0
            };
            let value = make_nsstring(&identifier);
            let _: () = msg_send![toolbar, insertItemWithItemIdentifier: value, atIndex: current_count as i64];
            release_object(value);
        }
    }
}

/// Applies a toolbar click through the shared rules and queues the event(s):
/// radio exclusivity and the disabled/dropdown precedence come
/// from [`toolbar::click_tool`], so Cocoa matches Mock, GTK, and Win32.
fn handle_toolbar_tool_click(widget_id: WidgetId, tool_id: ToolId) {
    let events: Vec<UiEvent> = TOOLBARS.with(|map| {
        let mut map = map.borrow_mut();
        let Some(wiring) = map.get_mut(&widget_id.0) else {
            return Vec::new();
        };
        match toolbar::click_tool(&mut wiring.rows, tool_id) {
            Ok(toolbar::ToolInteraction::Activated(id)) => vec![UiEvent::ToolActivated {
                widget_id,
                tool_id: id,
            }],
            Ok(toolbar::ToolInteraction::Dropdown(id)) => vec![UiEvent::ToolDropdown {
                widget_id,
                tool_id: id,
            }],
            Ok(toolbar::ToolInteraction::Toggled(changes)) => changes
                .into_iter()
                .map(|(id, checked)| UiEvent::ToolToggled {
                    widget_id,
                    tool_id: id,
                    checked,
                })
                .collect(),
            Ok(toolbar::ToolInteraction::Ignored(_)) | Err(_) => Vec::new(),
        }
    });
    for event in events {
        push_bridged_event(event);
    }
}

/// `validateToolbarItem:`: answers the shared row's enabled state,
/// so an explicitly disabled tool is not re-enabled by AppKit's automatic
/// validation (the shared model decides; AppKit only renders).
unsafe extern "C-unwind" fn validate_toolbar_item(_this: id, _cmd: Sel, item: id) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if item == nil {
            return NO;
        }
        let identifier: id = msg_send![item, itemIdentifier];
        let Some((widget_id, tool_id)) =
            parse_toolbar_tool_identifier(&nsstring_to_string(identifier))
        else {
            return NO;
        };
        let enabled = TOOLBARS.with(|map| {
            map.borrow()
                .get(&widget_id.0)
                .and_then(|wiring| toolbar::find_tool(&wiring.rows, tool_id))
                .is_some_and(|tool| tool.enabled && tool.visible)
        });
        if enabled {
            YES
        } else {
            NO
        }
    }
}

// ---------------------------------------------------------------------------
// Collection bridge: ListView / DataList / DataGrid / TreeView
// ---------------------------------------------------------------------------

/// Row payload behind a collection widget. `List` backs `ListView`/`DataList`,
/// `Grid` backs `DataGrid` (string rows or a virtual `DataGridModel`), and
/// `Tree` is the flattened node table behind the `TreeView` outline view.
enum CollectionRows {
    /// `ListView`/`DataList` rows. While `columns` is empty the widget keeps
    /// the shipped single-column contract, where rows come from `items`
    /// (`data_list_items`, or the spec text lines); a non-empty `columns`
    /// switches it to the columned contract, where row `r`,
    /// cell `c` renders `rows[r][c]` under column `c`.
    List {
        /// Single-column contract rows (`data_list_items`, or text lines).
        items: Vec<String>,
        /// Columned contract columns; empty keeps the single-column contract.
        columns: Vec<ColumnSpec>,
        /// Columned contract row cells aligned to `columns`; missing trailing
        /// cells render empty and extra cells are ignored by the data source.
        rows: Vec<Vec<String>>,
    },
    Grid {
        rows: Vec<Vec<String>>,
        model: Option<Box<dyn native_gui_core::widgets::DataGridModel>>,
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
            Self::List {
                items,
                columns,
                rows,
            } => {
                if columns.is_empty() {
                    items.len()
                } else {
                    rows.len()
                }
            }
            Self::Grid { rows, model } => {
                model.as_ref().map_or(rows.len(), |model| model.row_count())
            }
            Self::Tree { labels, .. } => labels.len(),
        }
    }

    /// Cell text at `(row, col)`; missing cells read as empty strings.
    fn cell(&self, row: usize, col: usize) -> String {
        match self {
            Self::List {
                items,
                columns,
                rows,
            } => {
                if columns.is_empty() {
                    if col == 0 {
                        items.get(row).cloned().unwrap_or_default()
                    } else {
                        String::new()
                    }
                } else if col < columns.len() {
                    rows.get(row)
                        .and_then(|cells| cells.get(col))
                        .cloned()
                        .unwrap_or_default()
                } else {
                    String::new()
                }
            }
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
            Self::List { columns, .. } => columns.len().max(1),
            Self::Tree { .. } => 1,
            Self::Grid { rows, model } => match model {
                Some(model) => model.col_count().max(1),
                None => rows.iter().map(Vec::len).max().unwrap_or(1).max(1),
            },
        }
    }

    /// Replaces the columned contract's columns; an empty vector returns the
    /// widget to the shipped single-column row contract.
    fn set_list_columns(&mut self, columns: Vec<ColumnSpec>) {
        if let Self::List { columns: slot, .. } = self {
            *slot = columns;
        }
    }

    /// Replaces the columned contract's row cells. Rows are stored exactly as
    /// given (ragged rows allowed; see [`Self::cell`]).
    fn set_list_rows(&mut self, rows: Vec<Vec<String>>) {
        if let Self::List { rows: slot, .. } = self {
            *slot = rows;
        }
    }

    /// The columned contract's columns, or an empty vector on the
    /// single-column path (and for the grid/tree models).
    fn list_columns(&self) -> Vec<ColumnSpec> {
        match self {
            Self::List { columns, .. } => columns.clone(),
            _ => Vec::new(),
        }
    }

    /// The virtual model's `GridCellAttr` for the cell. `None` for
    /// resident rows and the list/tree kinds, which have no attribute source:
    /// they keep the lane default, exactly like the GTK/Win32 painters.
    fn cell_attr(&self, row: usize, col: usize) -> Option<native_gui_core::widgets::GridCellAttr> {
        match self {
            Self::Grid {
                model: Some(model), ..
            } => model.get_attr(row, col),
            _ => None,
        }
    }

    /// The virtual model's editor for the cell. `None` when the grid has no
    /// model (resident rows stay read-only, like the Mock lane) or the model
    /// leaves the cell plain.
    fn cell_editor(
        &self,
        row: usize,
        col: usize,
    ) -> Option<native_gui_core::widgets::GridCellEditor> {
        match self {
            Self::Grid {
                model: Some(model), ..
            } => model.get_editor(row, col),
            _ => None,
        }
    }

    /// Whether AppKit may open its in-place editor for the cell: only a
    /// `GridCellEditor::Text` cell qualifies, the same gate GTK and Win32
    /// apply before showing their editor, where every other editor kind (or
    /// no editor at all) keeps the double-click as an `Activated` event.
    fn cell_is_text_editable(&self, row: usize, col: usize) -> bool {
        matches!(
            self.cell_editor(row, col),
            Some(native_gui_core::widgets::GridCellEditor::Text)
        )
    }

    /// Commits an AppKit in-place edit through the model, mirroring the GTK
    /// and Win32 editors (`DataGridModel::set_value_at`); returns `false`
    /// when there is no virtual model to write into.
    fn set_cell(&mut self, row: usize, col: usize, value: String) -> bool {
        match self {
            Self::Grid {
                model: Some(model), ..
            } => {
                model.set_value_at(row, col, value);
                true
            }
            _ => false,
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
    row_icons: Vec<Option<IconRole>>,
    drag_source: bool,
    drag_target: bool,
    selection: HashSet<(usize, usize)>,
    selection_gesture: grid_selection::GridSelectionGesture,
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
            row_icons: Vec::new(),
            drag_source: false,
            drag_target: false,
            selection: HashSet::new(),
            selection_gesture: Default::default(),
        }
    }

    /// Replaces the tree model and rebuilds (and retains) the per-node
    /// `NSNumber` identities the outline view hands back to the data source.
    fn set_tree_model(&mut self, items: &[TreeItem]) {
        let (labels, children, roots) = flatten_tree(items);
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            for identity in self.identities.drain(..) {
                release_object(identity);
            }
        }
    }
}

thread_local! {
    /// Native collection state (row model, per-row/column overrides, drag
    /// flags) per widget id.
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
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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

/// Initial rows for `ListView`/`DataList`/`MultiSelect`: the spec items, or the spec text
/// split into pipe-separated or line-separated rows when no items were set (GTK parity).
fn initial_list_rows(spec: &WidgetSpec) -> Vec<String> {
    if !spec.data_list_items.is_empty() {
        return spec.data_list_items.clone();
    }
    let Some(text) = &spec.text else {
        return Vec::new();
    };
    if text.contains('|') {
        return text
            .split('|')
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(ToOwned::to_owned)
            .collect();
    }
    text.lines()
        .map(str::trim)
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
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let type_string = make_nsstring(ROW_PASTEBOARD_TYPE);
        let types: id = msg_send![class!(NSArray), arrayWithObject: type_string];
        release_object(type_string);
        let _: () = msg_send![table, registerForDraggedTypes: types];
    }
}

/// Row indices carried by a dragging pasteboard (one item per dragged row).
unsafe fn pasteboard_row_indices(info: id) -> Vec<usize> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
}

/// Whether the widget accepts the row drag/drop payload currently being
/// dragged onto it.
unsafe fn drag_target_accepts(widget_id: u64, info: id) -> bool {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
}

/// Refreshes the native columns of a collection table: one `NSTableColumn`
/// per grid column (the count can change with the model) and one per
/// `ColumnSpec` for the columned list contract, with the
/// spec's title on the header cell and its preferred width applied (a `None`
/// width keeps the lane default so user resizing survives refreshes). The
/// header view shows exactly while the columned contract is active, so an
/// empty column list keeps the shipped single-column, header-less look. Row
/// data is never reloaded here (splices patch or reload rows
/// themselves). Cell-based tables read their values through
/// `tableView:objectValueForTableColumn:row:`, so each column needs a data
/// cell to render.
unsafe fn sync_columns(widget_id: WidgetId, table: id) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let (count, widths, columns, is_grid) = COLLECTIONS.with(|collections| {
            let collections = collections.borrow();
            let Some(entry) = collections.get(&widget_id.0) else {
                return (1, HashMap::new(), Vec::new(), false);
            };
            (
                entry.rows.column_count(),
                entry.col_widths.clone(),
                entry.rows.list_columns(),
                matches!(entry.rows, CollectionRows::Grid { .. }),
            )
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
            // AppKit exposes a live array; remove from the end as it shrinks.
            for position in (0..existing_count).rev() {
                let column: id = msg_send![existing, objectAtIndex: position];
                let _: () = msg_send![table, removeTableColumn: column];
            }

            for col in 0..count {
                let identifier = make_nsstring(&column_identifier(col));
                let column: id = msg_send![class!(NSTableColumn), alloc];
                let column: id = msg_send![column, initWithIdentifier: identifier];
                release_object(identifier);
                let cell: id = msg_send![class!(NSTextFieldCell), new];
                // A grid's cells expose AppKit's in-place editor; the
                // per-cell decision lives in the delegate's
                // `tableView:shouldEditTableColumn:row:`, which allows only a
                // model `GridCellEditor::Text` cell. List/tree rows stay
                // read-only, exactly as before.
                let _: () = msg_send![cell, setEditable: is_grid];
                if is_grid {
                    let _: () = msg_send![cell, setWraps: NO];
                    let _: () = msg_send![cell, setUsesSingleLineMode: YES];
                    let _: () = msg_send![
                        cell,
                        setLineBreakMode: objc2_app_kit::NSLineBreakMode::ByTruncatingTail
                    ];
                }
                let _: () = msg_send![column, setDataCell: cell];
                release_object(cell);
                let spacing: NSSize = msg_send![table, intercellSpacing];
                if let Some(width) = widths.get(&col) {
                    let target_w = (f64::from(*width) - spacing.width).max(1.0);
                    let _: () = msg_send![column, setWidth: target_w];
                } else if count == 1 {
                    let target_w = (800.0f64 - spacing.width).max(1.0);
                    let _: () = msg_send![column, setWidth: target_w];
                }
                let _: () = msg_send![table, addTableColumn: column];
                let is_outline: BOOL = msg_send![table, isKindOfClass: class!(NSOutlineView)];
                if is_outline == YES {
                    let _: () = msg_send![table, setOutlineTableColumn: column];
                }
                release_object(column);
            }
        }
        // Columned list: one native column per `ColumnSpec`, with its title on
        // the header cell and its preferred width (a `None` width keeps the
        // lane default so user resizing survives refreshes).
        for (col, column_spec) in columns.iter().enumerate() {
            let identifier = make_nsstring(&column_identifier(col));
            let column: id = msg_send![table, tableColumnWithIdentifier: identifier];
            release_object(identifier);
            if column == nil {
                continue;
            }
            let title = make_nsstring(&column_spec.title);
            let header_cell: id = msg_send![column, headerCell];
            let _: () = msg_send![header_cell, setStringValue: title];
            release_object(title);
            if let Some(width) = column_spec.width {
                let _: () = msg_send![column, setWidth: f64::from(width)];
            }
        }
        sync_header_view(table, !columns.is_empty());
    }
}

/// Refreshes the columns and reloads the row data.
unsafe fn refresh_columns(widget_id: WidgetId, table: id) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        sync_columns(widget_id, table);
        let _: () = msg_send![table, reloadData];
    }
}

/// Shows the table header while the columned list contract is active (the
/// header renders the `ColumnSpec` titles) and removes it otherwise, keeping
/// the shipped single-column and grid look header-less.
unsafe fn sync_header_view(table: id, show: bool) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let header: id = msg_send![table, headerView];
        if show {
            if header == nil {
                let frame: NSRect = msg_send![table, frame];
                let header_frame = NSRect::new(
                    frame.origin,
                    NSSize::new(frame.size.width, TABLE_HEADER_HEIGHT),
                );
                let header_view: id = msg_send![class!(NSTableHeaderView), alloc];
                let header_view: id = msg_send![header_view, initWithFrame: header_frame];
                let _: () = msg_send![table, setHeaderView: header_view];
                release_object(header_view); // the table retains it
            }
        } else if header != nil {
            let _: () = msg_send![table, setHeaderView: nil];
        }
    }
}

/// Rebuilds the grid columns (the column count may have changed) and reloads.
unsafe fn reload_grid(widget_id: WidgetId, table: id) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        refresh_columns(widget_id, table);
    }
}

/// The contiguous middle range that differs between two flat row models
/// (keyed applies arrive through the population setters): the common
/// prefix and suffix are kept. `removed == inserted` is an in-place update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RowSplice {
    /// First differing row index.
    location: usize,
    /// Rows of the previous model replaced at `location`.
    removed: usize,
    /// Rows of the new model taking their place.
    inserted: usize,
}

/// How a population setter applies a flat row model to the native table:
/// splice the changed middle range, replace wholesale, or leave
/// the table alone when nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlatRowsUpdate {
    /// The changed middle range, with the rows outside it kept.
    Splice(RowSplice),
    /// Replace the whole model (a fresh row source).
    Reload,
    /// Identical rows: nothing to redraw.
    Noop,
}

/// Computes the splice between two flat row models; `None` when the models
/// are identical (a free no-op apply).
fn row_splice(old: &[Vec<String>], new: &[Vec<String>]) -> Option<RowSplice> {
    let prefix = old
        .iter()
        .zip(new.iter())
        .take_while(|(old, new)| old == new)
        .count();
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max_suffix)
        .take_while(|(old, new)| old == new)
        .count();
    let removed = old.len() - prefix - suffix;
    let inserted = new.len() - prefix - suffix;
    if removed == 0 && inserted == 0 {
        return None;
    }
    Some(RowSplice {
        location: prefix,
        removed,
        inserted,
    })
}

/// Wraps single-column items as one-cell rows so the splice diff can compare
/// them against the columned row shape.
fn single_cell_rows(items: &[String]) -> Vec<Vec<String>> {
    items.iter().map(|item| vec![item.clone()]).collect()
}

/// Applies a flat row update to the native table. A same-size
/// middle reloads in place (`reloadDataForRowIndexes:columnIndexes:`) while a
/// size change removes then inserts the middle range inside
/// `beginUpdates`/`endUpdates`, so selection and scroll outside the changed
/// range survive a keyed apply instead of a full `reloadData` reset.
unsafe fn apply_flat_rows_update(table: id, update: FlatRowsUpdate) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let splice = match update {
            FlatRowsUpdate::Splice(splice) => splice,
            FlatRowsUpdate::Reload => {
                let _: () = msg_send![table, reloadData];
                return;
            }
            FlatRowsUpdate::Noop => return,
        };
        let range =
            |count: usize| -> Vec<usize> { (splice.location..splice.location + count).collect() };
        let _: () = msg_send![table, beginUpdates];
        if splice.removed == splice.inserted {
            // In-place update: reload the changed rows across every column.
            let rows = make_index_set(&range(splice.removed));
            let columns: id = msg_send![class!(NSMutableIndexSet), indexSet];
            let column_count: u64 = msg_send![table, numberOfColumns];
            for column in 0..column_count {
                let _: () = msg_send![columns, addIndex: column];
            }
            let _: () = msg_send![table, reloadDataForRowIndexes: rows, columnIndexes: columns];
        } else {
            if splice.removed > 0 {
                let rows = make_index_set(&range(splice.removed));
                let _: () = msg_send![table, removeRowsAtIndexes: rows, withAnimation: NS_TABLE_ANIMATION_NONE];
            }
            if splice.inserted > 0 {
                let rows = make_index_set(&range(splice.inserted));
                let _: () = msg_send![table, insertRowsAtIndexes: rows, withAnimation: NS_TABLE_ANIMATION_NONE];
            }
        }
        let _: () = msg_send![table, endUpdates];
    }
}

/// `NativeGuiTableBridge` data source: row count for the flat collection tables.
unsafe extern "C-unwind" fn table_number_of_rows(this: id, _cmd: Sel, _table: id) -> i64 {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
    COLLECTIONS
        .with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .map(|entry| entry.rows.row_count())
        })
        .map_or(0, |count| count as i64)
}

/// `NativeGuiTableBridge` data source: cell value for the flat collection tables.
unsafe extern "C-unwind" fn table_object_value(
    this: id,
    _cmd: Sel,
    _table: id,
    column: id,
    row: i64,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let col = column_index(column);
        let row_idx = row.max(0) as usize;
        let (value, row_icon) = COLLECTIONS.with(|collections| {
            collections.borrow().get(&widget_id).map_or_else(
                || (String::new(), None),
                |entry| {
                    let icon = if col == 0 {
                        entry.row_icons.get(row_idx).copied().flatten()
                    } else {
                        None
                    };
                    (entry.rows.cell(row_idx, col), icon)
                },
            )
        });
        if let Some(role) = row_icon {
            if let Some(image) = cocoa_stock_image(role) {
                let copy: id = msg_send![image, copy];
                let icon_image = if copy != nil {
                    let _: () = msg_send![copy, setSize: NSSize::new(14.0, 14.0)];
                    copy
                } else {
                    image
                };
                let attachment: id = msg_send![class!(NSTextAttachment), new];
                if attachment != nil {
                    let _: () = msg_send![attachment, setImage: icon_image];
                    let _: () = msg_send![
                        attachment,
                        setBounds: NSRect::new(NSPoint::new(0.0, -3.0), NSSize::new(14.0, 14.0))
                    ];
                    let icon_attr: id = msg_send![class!(NSAttributedString), attributedStringWithAttachment: attachment];
                    let combined: id = msg_send![class!(NSMutableAttributedString), new];
                    let _: () = msg_send![combined, appendAttributedString: icon_attr];
                    let suffix = make_nsstring(&format!(" {value}"));
                    let text_attr: id = msg_send![class!(NSAttributedString), alloc];
                    let text_attr: id = msg_send![text_attr, initWithString: suffix];
                    let _: () = msg_send![combined, appendAttributedString: text_attr];
                    release_object(text_attr);
                    release_object(suffix);
                    release_object(attachment);
                    if copy != nil {
                        release_object(copy);
                    }
                    let _: id = msg_send![combined, autorelease];
                    return combined;
                }
                if copy != nil {
                    release_object(copy);
                }
            }
        }
        let string = make_nsstring(&value);
        let _: id = msg_send![string, autorelease];
        string
    }
}

/// `NativeGuiTableBridge` delegate: the selection changed on a table or outline.
/// Reports text + index like the GTK lane and follows with
/// `MultiSelectionChanged` while multiple selection is enabled.
/// For `DataGrid`, reports cell selection via `GridCellClicked` and `GridSelectionChanged`.
unsafe extern "C-unwind" fn table_selection_did_change(this: id, _cmd: Sel, notification: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let table: id = msg_send![notification, object];
        if table == nil {
            return;
        }
        let is_grid = COLLECTIONS.with(|collections| {
            collections
                .borrow()
                .get(&widget_id)
                .is_some_and(|entry| matches!(entry.rows, CollectionRows::Grid { .. }))
        });
        if is_grid {
            let selected_row: i64 = msg_send![table, selectedRow];
            if selected_row >= 0 {
                let r = selected_row as usize;
                let clicked_col: i64 = msg_send![table, clickedColumn];
                let selected_col: i64 = msg_send![table, selectedColumn];
                let c = if clicked_col >= 0 {
                    clicked_col as usize
                } else if selected_col >= 0 {
                    selected_col as usize
                } else {
                    0
                };
                let (text, ordered, changed) = COLLECTIONS.with(|collections| {
                    let mut collections = collections.borrow_mut();
                    let Some(entry) = collections.get_mut(&widget_id) else {
                        return (None, Vec::new(), false);
                    };
                    let text = entry.rows.cell(r, 0);
                    if entry.selection.len() == 1 && entry.selection.contains(&(r, c)) {
                        return (
                            Some(text),
                            grid_selection::ordered_cells(&entry.selection),
                            false,
                        );
                    }
                    entry.selection.clear();
                    entry.selection.insert((r, c));
                    entry.selection_gesture.reset(&entry.selection);
                    let ordered = grid_selection::ordered_cells(&entry.selection);
                    (Some(text), ordered, true)
                });
                if changed && !selection_echo_suppressed() {
                    push_bridged_event(UiEvent::SelectionChanged {
                        widget_id: WidgetId(widget_id),
                        selected: text,
                        index: Some(r),
                    });
                    push_bridged_event(UiEvent::GridCellClicked {
                        widget_id: WidgetId(widget_id),
                        row: r,
                        col: c,
                    });
                    push_bridged_event(UiEvent::GridSelectionChanged {
                        widget_id: WidgetId(widget_id),
                        selected_ranges: ordered,
                    });
                    let _: () = msg_send![table, setNeedsDisplay: YES];
                }
            }
            return;
        }

        if selection_echo_suppressed() {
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

/// `NativeGuiTableBridge` delegate: leading grid rows float, which is how the
/// frozen rows of `set_data_grid_frozen_panes` stay visible while scrolling.
unsafe extern "C-unwind" fn table_is_group_row(this: id, _cmd: Sel, _table: id, row: i64) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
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

/// `NativeGuiTableBridge` delegate: per-row height override for a `DataGrid`.
unsafe extern "C-unwind" fn table_height_of_row(this: id, _cmd: Sel, table: id, row: i64) -> f64 {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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

/// `NativeGuiTableBridge` action: the table's `doubleAction` fired (row/line
/// activation). AppKit provides no index argument, so the row is read back
/// from the sender's `clickedRow`.
///
/// A double-click on a cell whose model reports
/// `GridCellEditor::Text` opens the in-place editor instead (AppKit's own
/// rule for an editable cell), so that cell reports no `Activated` event -
/// the GTK/Win32 parity contract, where the editor replaces activation.
unsafe extern "C-unwind" fn table_handle_activation(this: id, _cmd: Sel, sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let row: i64 = msg_send![sender, clickedRow];
        if row < 0 {
            return;
        }
        let column: i64 = msg_send![sender, clickedColumn];
        let editing = if column >= 0 {
            grid_cell_is_text_editable(widget_id, row as usize, column as usize)
        } else {
            false
        };
        if !editing {
            push_bridged_event(UiEvent::Activated {
                widget_id: WidgetId(widget_id),
                index: Some(row as usize),
            });
        }
    }
}

/// Whether the live grid at `widget_id` reports a `GridCellEditor::Text`
/// cell at `(row, col)`: the shared edit gate behind both the AppKit
/// `tableView:shouldEditTableColumn:row:` delegate answer and the
/// `Activated` suppression for an editable double-click.
fn grid_cell_is_text_editable(widget_id: u64, row: usize, col: usize) -> bool {
    COLLECTIONS.with(|collections| {
        collections
            .borrow()
            .get(&widget_id)
            .is_some_and(|entry| entry.rows.cell_is_text_editable(row, col))
    })
}

/// The font a grid cell's attribute formatting derives from: the table's own
/// font, or AppKit's default system font when the table carries none.
unsafe fn grid_cell_base_font(table: id) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let font: id = msg_send![table, font];
        if font == nil {
            msg_send![class!(NSFont), systemFontOfSize: 0.0f64]
        } else {
            font
        }
    }
}

/// `NSTextAlignment` for the portable alignment (left is the lane default,
/// matching the GTK/Win32 painters).
fn ns_text_alignment(alignment: native_gui_core::widgets::TextAlignment) -> i64 {
    // NSTextAlignmentLeft / Right / Center.
    match alignment {
        native_gui_core::widgets::TextAlignment::Left => 0,
        native_gui_core::widgets::TextAlignment::Right => 1,
        native_gui_core::widgets::TextAlignment::Center => 2,
    }
}

/// The attribute's font: the cell's base font with the portable bold/italic
/// traits added and `font_size` (points) applied, exactly the derivation the
/// Win32 lane performs from the font already selected into the grid DC.
/// The base font's own symbolic traits are preserved, so a system
/// font keeps its UI variants.
unsafe fn grid_cell_attribute_font(
    base_font: id,
    attr: &native_gui_core::widgets::GridCellAttr,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let descriptor: id = msg_send![base_font, fontDescriptor];
        if descriptor == nil {
            return base_font;
        }
        // NSFontDescriptorTraitItalic (1 << 0) / NSFontDescriptorTraitBold
        // (1 << 1); `symbolicTraits` is a 32-bit option set.
        let mut traits: u32 = msg_send![descriptor, symbolicTraits];
        if attr.font_italic {
            traits |= 1;
        }
        if attr.font_bold {
            traits |= 2;
        }
        let styled: id = msg_send![descriptor, fontDescriptorWithSymbolicTraits: traits];
        if styled == nil {
            return base_font;
        }
        let size: f64 = attr
            .font_size
            .map_or_else(|| msg_send![base_font, pointSize], f64::from);
        let font: id = msg_send![class!(NSFont), fontWithDescriptor: styled, size: size];
        if font == nil {
            base_font
        } else {
            font
        }
    }
}

/// `NativeGuiTableBridge` delegate: configure cell highlight and formatting before
/// drawing. Provides native cell/range selection highlighting for `DataGrid`
/// and applies the model's `GridCellAttr` when unselected. When selected,
/// AppKit's `selectedControlColor` background and `selectedControlTextColor`
/// foreground are both applied so dark custom `text_color` values never lose
/// contrast against the selection highlight. Every branch rewrites the whole
/// set, so a reused `NSTableColumn` data cell never inherits the previous
/// row's formatting.
unsafe extern "C-unwind" fn table_will_display_cell(
    this: id,
    _cmd: Sel,
    table: id,
    cell: id,
    column: id,
    row: i64,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if cell == nil || row < 0 {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let col = column_index(column);
        let r = row as usize;
        let is_grid_and_selected = COLLECTIONS.with(|collections| {
            collections.borrow().get(&widget_id).map(|entry| {
                (
                    matches!(entry.rows, CollectionRows::Grid { .. }),
                    entry.selection.contains(&(r, col)),
                    entry.rows.cell_attr(r, col),
                )
            })
        });
        let Some((is_grid, is_selected, attr)) = is_grid_and_selected else {
            return;
        };
        if !is_grid {
            return;
        }
        if is_selected {
            let _: () = msg_send![cell, setHighlighted: YES];
            let highlight_bg: id = msg_send![class!(NSColor), selectedControlColor];
            let _: () = msg_send![cell, setDrawsBackground: YES];
            let _: () = msg_send![cell, setBackgroundColor: highlight_bg];
        } else {
            let _: () = msg_send![cell, setHighlighted: NO];
            match attr.as_ref().and_then(|attr| attr.bg_color) {
                Some(color) => {
                    let background = rgba_to_ns_color(Rgba::new(color.r, color.g, color.b, 255));
                    let _: () = msg_send![cell, setDrawsBackground: YES];
                    let _: () = msg_send![cell, setBackgroundColor: background];
                }
                None => {
                    let _: () = msg_send![cell, setDrawsBackground: NO];
                }
            }
        }
        // When selected, selection background overrides `attr.bg_color`, so
        // pair it with `selectedControlTextColor` to keep contrast readable.
        // For unselected cells, the portable `Color` channels are sRGB bytes
        // matching the GTK/Win32 painters.
        let text_color: id = if is_selected {
            msg_send![class!(NSColor), selectedControlTextColor]
        } else {
            match attr.as_ref().and_then(|attr| attr.text_color) {
                Some(color) => rgba_to_ns_color(Rgba::new(color.r, color.g, color.b, 255)),
                None => msg_send![class!(NSColor), controlTextColor],
            }
        };
        let _: () = msg_send![cell, setTextColor: text_color];
        let alignment = attr
            .as_ref()
            .and_then(|attr| attr.alignment)
            .unwrap_or(native_gui_core::widgets::TextAlignment::Left);
        let _: () = msg_send![cell, setAlignment: ns_text_alignment(alignment)];
        let base_font = grid_cell_base_font(table);
        let font = attr
            .as_ref()
            .map_or(base_font, |attr| grid_cell_attribute_font(base_font, attr));
        let _: () = msg_send![cell, setFont: font];
    }
}

/// `NativeGuiTableBridge` delegate: the per-cell edit gate. AppKit asks this before
/// it opens the in-place editor (double-click or `editColumn:row:...`), so it
/// is where the portable editor contract lives: only a model-backed
/// `DataGrid` cell whose `DataGridModel` reports `GridCellEditor::Text` is
/// editable, exactly the gate GTK and Win32 apply. Every other cell keeps the
/// `Activated` double-click path.
unsafe extern "C-unwind" fn table_should_edit_cell(
    this: id,
    _cmd: Sel,
    _table: id,
    column: id,
    row: i64,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if row < 0 || column == nil {
            return NO;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let col = column_index(column);
        if grid_cell_is_text_editable(widget_id, row as usize, col) {
            YES
        } else {
            NO
        }
    }
}

/// `NativeGuiTableBridge` data source: AppKit's in-place edit commit. A cell-based
/// `NSTableView` sends this when editing ends with a value (Return or a focus
/// change); Escape tears the field editor down without this call, so a
/// cancelled edit stays a genuine no-op - the contract the book's data-grid
/// chapter states for every backend.
///
/// The commit writes through `DataGridModel::set_value_at` and then reports
/// `UiEvent::GridCellEditingFinished`, the same pair the GTK and Win32
/// editors perform, and repaints the grid from the model.
unsafe extern "C-unwind" fn table_set_object_value(
    this: id,
    _cmd: Sel,
    table: id,
    value: id,
    column: id,
    row: i64,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if value == nil || row < 0 || column == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let col = column_index(column);
        let r = row as usize;
        let new_value = nsstring_to_string(value);
        let applied = COLLECTIONS.with(|collections| {
            collections
                .borrow_mut()
                .get_mut(&widget_id)
                .is_some_and(|entry| entry.rows.set_cell(r, col, new_value.clone()))
        });
        if applied {
            push_bridged_event(UiEvent::GridCellEditingFinished {
                widget_id: WidgetId(widget_id),
                row: r,
                col,
                new_value,
            });
            let _: () = msg_send![table, setNeedsDisplay: YES];
        }
    }
}

/// `NativeGuiTableBridge` delegate: whether a table column can be selected.
/// For `DataGrid`, selecting a column selects all cells in that column.
unsafe extern "C-unwind" fn table_should_select_column(
    this: id,
    _cmd: Sel,
    table: id,
    column: id,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let col = column_index(column);
        let (is_grid, ordered) = COLLECTIONS.with(|collections| {
            let mut collections = collections.borrow_mut();
            let Some(entry) = collections.get_mut(&widget_id) else {
                return (false, Vec::new());
            };
            if !matches!(entry.rows, CollectionRows::Grid { .. }) {
                return (false, Vec::new());
            }
            let row_count = entry.rows.row_count();
            entry.selection.clear();
            for r in 0..row_count {
                entry.selection.insert((r, col));
            }
            entry.selection_gesture.reset(&entry.selection);
            (true, grid_selection::ordered_cells(&entry.selection))
        });
        if is_grid {
            push_bridged_event(UiEvent::GridSelectionChanged {
                widget_id: WidgetId(widget_id),
                selected_ranges: ordered,
            });
            if table != nil {
                let _: () = msg_send![table, setNeedsDisplay: YES];
            }
        }
        YES
    }
}

/// `NativeGuiTableBridge` delegate: whether a table row can be selected.
unsafe extern "C-unwind" fn table_should_select_row(
    _this: id,
    _cmd: Sel,
    _table: id,
    _row: i64,
) -> BOOL {
    YES
}

/// `NativeGuiTableBridge` action: click handler on the table view.
/// Emits `GridCellClicked` and `GridSelectionChanged` for `DataGrid` cells.
unsafe extern "C-unwind" fn table_handle_click(this: id, _cmd: Sel, sender: id) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        if sender == nil {
            return;
        }
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let row: i64 = msg_send![sender, clickedRow];
        let col: i64 = msg_send![sender, clickedColumn];
        if row < 0 || col < 0 {
            return;
        }
        let r = row as usize;
        let c = col as usize;

        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let event: id = msg_send![app, currentEvent];
        let (ctrl, shift, _alt) = if event != nil {
            event_modifiers(event)
        } else {
            (false, false, false)
        };

        let result = COLLECTIONS.with(|collections| {
            let mut collections = collections.borrow_mut();
            let entry = collections.get_mut(&widget_id)?;
            if !matches!(entry.rows, CollectionRows::Grid { .. }) {
                return None;
            }
            let text = entry.rows.cell(r, 0);
            entry
                .selection_gesture
                .begin(&mut entry.selection, (r, c), ctrl, shift);
            entry.selection_gesture.end();
            let ordered = grid_selection::ordered_cells(&entry.selection);
            Some((text, ordered))
        });

        if let Some((text, ordered)) = result {
            push_bridged_event(UiEvent::SelectionChanged {
                widget_id: WidgetId(widget_id),
                selected: Some(text),
                index: Some(r),
            });
            push_bridged_event(UiEvent::GridCellClicked {
                widget_id: WidgetId(widget_id),
                row: r,
                col: c,
            });
            push_bridged_event(UiEvent::GridSelectionChanged {
                widget_id: WidgetId(widget_id),
                selected_ranges: ordered,
            });
            let _: () = msg_send![sender, setNeedsDisplay: YES];
        }
    }
}

/// Writes one pasteboard item carrying the dragged row index; `nil` when the
/// widget is not a drag source.
unsafe fn row_pasteboard_writer(widget_id: u64, row: i64) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
        let _: BOOL = msg_send![item, setString: value, forType: type_string];
        release_object(value);
        release_object(type_string);
        let _: id = msg_send![item, autorelease];
        item
    }
}

/// `NativeGuiTableBridge` data source: drag payload for a table row.
unsafe extern "C-unwind" fn table_pasteboard_writer(
    this: id,
    _cmd: Sel,
    _table: id,
    row: i64,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        row_pasteboard_writer(widget_id, row)
    }
}

/// `NativeGuiTableBridge` data source: drag payload for an outline node (the
/// display row is what the shared event contract carries).
unsafe extern "C-unwind" fn outline_pasteboard_writer(
    this: id,
    _cmd: Sel,
    outline: id,
    item: id,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let row: i64 = msg_send![outline, rowForItem: item];
        row_pasteboard_writer(widget_id, row)
    }
}

/// `NativeGuiTableBridge` delegate: a row drag began on a table.
unsafe extern "C-unwind" fn table_drag_begin(
    this: id,
    _cmd: Sel,
    _table: id,
    _session: id,
    _point: BridgePoint,
    row_indexes: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
        let indices = index_set_values(row_indexes);
        if !indices.is_empty() {
            push_bridged_event(UiEvent::DragStarted {
                widget_id: WidgetId(widget_id),
                indices,
            });
        }
    }
}

/// `NativeGuiTableBridge` delegate: a row drag began on an outline view.
unsafe extern "C-unwind" fn outline_drag_begin(
    this: id,
    _cmd: Sel,
    outline: id,
    _session: id,
    _point: BridgePoint,
    items: id,
) {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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

/// `NativeGuiTableBridge` data source: accept the row payload on drag-enabled
/// tables.
unsafe extern "C-unwind" fn table_validate_drop(
    this: id,
    _cmd: Sel,
    _table: id,
    info: id,
    _row: i64,
    _operation: u64,
) -> u64 {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    if unsafe { drag_target_accepts(widget_id, info) } {
        NS_DRAG_OPERATION_MOVE
    } else {
        NS_DRAG_OPERATION_NONE
    }
}

/// `NativeGuiTableBridge` data source: report the dropped rows.
unsafe extern "C-unwind" fn table_accept_drop(
    this: id,
    _cmd: Sel,
    _table: id,
    info: id,
    row: i64,
    _operation: u64,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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

/// `NativeGuiTableBridge` data source: accept the row payload on drag-enabled
/// outline views.
unsafe extern "C-unwind" fn outline_validate_drop(
    this: id,
    _cmd: Sel,
    _outline: id,
    info: id,
    _item: id,
    _child_index: i64,
) -> u64 {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    if unsafe { drag_target_accepts(widget_id, info) } {
        NS_DRAG_OPERATION_MOVE
    } else {
        NS_DRAG_OPERATION_NONE
    }
}

/// `NativeGuiTableBridge` data source: report the dropped outline rows. The
/// `(item, child_index)` target is mapped to a display-row insertion index.
unsafe extern "C-unwind" fn outline_accept_drop(
    this: id,
    _cmd: Sel,
    outline: id,
    info: id,
    item: id,
    child_index: i64,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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

/// `NativeGuiTableBridge` data source: children of an outline node (the root is
/// the `nil` item).
unsafe extern "C-unwind" fn outline_number_of_children(
    this: id,
    _cmd: Sel,
    _outline: id,
    item: id,
) -> i64 {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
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

/// `NativeGuiTableBridge` data source: whether an outline node can be expanded.
unsafe extern "C-unwind" fn outline_is_expandable(
    this: id,
    _cmd: Sel,
    _outline: id,
    item: id,
) -> BOOL {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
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

/// `NativeGuiTableBridge` data source: child node identity of an outline node.
unsafe extern "C-unwind" fn outline_child(
    this: id,
    _cmd: Sel,
    _outline: id,
    index: i64,
    item: id,
) -> id {
    if index < 0 {
        return nil;
    }
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    let widget_id: u64 = unsafe { *this.get_ivar("nativeGuiWidgetId") };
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

/// `NativeGuiTableBridge` data source: outline node label.
unsafe extern "C-unwind" fn outline_object_value(
    this: id,
    _cmd: Sel,
    _outline: id,
    column: id,
    item: id,
) -> id {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let widget_id: u64 = *this.get_ivar("nativeGuiWidgetId");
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
/// protocol is selector-sensitive, and a live macOS smoke test is what
/// confirms the runtime wiring.
fn table_bridge_class() -> &'static Class {
    if let Some(class) = class_get("NativeGuiTableBridge") {
        return class;
    }
    let mut decl = ClassDecl::new("NativeGuiTableBridge", class!(NSObject))
        .expect("NativeGuiTableBridge class registration");
    decl.add_ivar::<u64>("nativeGuiWidgetId");
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        decl.add_method(
            sel!(numberOfRowsInTableView:),
            table_number_of_rows as unsafe extern "C-unwind" fn(id, Sel, id) -> i64,
        );
        decl.add_method(
            sel!(tableView:objectValueForTableColumn:row:),
            table_object_value as unsafe extern "C-unwind" fn(id, Sel, id, id, i64) -> id,
        );
        decl.add_method(
            sel!(tableViewSelectionDidChange:),
            table_selection_did_change as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(tableView:isGroupRow:),
            table_is_group_row as unsafe extern "C-unwind" fn(id, Sel, id, i64) -> BOOL,
        );
        decl.add_method(
            sel!(tableView:heightOfRow:),
            table_height_of_row as unsafe extern "C-unwind" fn(id, Sel, id, i64) -> f64,
        );
        decl.add_method(
            sel!(nativeGuiHandleActivation:),
            table_handle_activation as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(tableView:willDisplayCell:forTableColumn:row:),
            table_will_display_cell as unsafe extern "C-unwind" fn(id, Sel, id, id, id, i64),
        );
        // The DataGrid cell editor. `shouldEditTableColumn:row:` is
        // AppKit's per-cell edit gate; `setObjectValue:forTableColumn:row:`
        // is the data source's commit hook (Return/focus change end editing,
        // Escape cancels without it).
        decl.add_method(
            sel!(tableView:shouldEditTableColumn:row:),
            table_should_edit_cell as unsafe extern "C-unwind" fn(id, Sel, id, id, i64) -> BOOL,
        );
        decl.add_method(
            sel!(tableView:setObjectValue:forTableColumn:row:),
            table_set_object_value as unsafe extern "C-unwind" fn(id, Sel, id, id, id, i64),
        );
        decl.add_method(
            sel!(tableView:shouldSelectTableColumn:),
            table_should_select_column as unsafe extern "C-unwind" fn(id, Sel, id, id) -> BOOL,
        );
        decl.add_method(
            sel!(tableView:shouldSelectRow:),
            table_should_select_row as unsafe extern "C-unwind" fn(id, Sel, id, i64) -> BOOL,
        );
        decl.add_method(
            sel!(nativeGuiHandleClick:),
            table_handle_click as unsafe extern "C-unwind" fn(id, Sel, id),
        );
        decl.add_method(
            sel!(tableView:pasteboardWriterForRow:),
            table_pasteboard_writer as unsafe extern "C-unwind" fn(id, Sel, id, i64) -> id,
        );
        decl.add_method(
            sel!(tableView:draggingSession:willBeginAtPoint:forRowIndexes:),
            table_drag_begin as unsafe extern "C-unwind" fn(id, Sel, id, id, BridgePoint, id),
        );
        decl.add_method(
            sel!(tableView:validateDrop:proposedRow:proposedDropOperation:),
            table_validate_drop as unsafe extern "C-unwind" fn(id, Sel, id, id, i64, u64) -> u64,
        );
        decl.add_method(
            sel!(tableView:acceptDrop:row:dropOperation:),
            table_accept_drop as unsafe extern "C-unwind" fn(id, Sel, id, id, i64, u64) -> BOOL,
        );
        decl.add_method(
            sel!(outlineView:numberOfChildrenOfItem:),
            outline_number_of_children as unsafe extern "C-unwind" fn(id, Sel, id, id) -> i64,
        );
        decl.add_method(
            sel!(outlineView:isItemExpandable:),
            outline_is_expandable as unsafe extern "C-unwind" fn(id, Sel, id, id) -> BOOL,
        );
        decl.add_method(
            sel!(outlineView:child:ofItem:),
            outline_child as unsafe extern "C-unwind" fn(id, Sel, id, i64, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:objectValueForTableColumn:byItem:),
            outline_object_value as unsafe extern "C-unwind" fn(id, Sel, id, id, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:pasteboardWriterForItem:),
            outline_pasteboard_writer as unsafe extern "C-unwind" fn(id, Sel, id, id) -> id,
        );
        decl.add_method(
            sel!(outlineView:draggingSession:willBeginAtPoint:forItems:),
            outline_drag_begin as unsafe extern "C-unwind" fn(id, Sel, id, id, BridgePoint, id),
        );
        decl.add_method(
            sel!(outlineView:validateDrop:proposedItem:proposedChildIndex:),
            outline_validate_drop as unsafe extern "C-unwind" fn(id, Sel, id, id, id, i64) -> u64,
        );
        decl.add_method(
            sel!(outlineView:acceptDrop:item:childIndex:),
            outline_accept_drop as unsafe extern "C-unwind" fn(id, Sel, id, id, id, i64) -> BOOL,
        );
    }
    decl.register()
}

/// Creates a bridge instance bound to `widget_id`.
unsafe fn make_table_bridge(widget_id: WidgetId) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let bridge: id = msg_send![table_bridge_class(), new];
        (*bridge).set_ivar("nativeGuiWidgetId", widget_id.0);
        bridge
    }
}

/// Wraps a SpinBox's `NSStepper` with an editable `NSTextField` showing the
/// value: AppKit's stepper is arrows only, while the GTK/Win32
/// spin buttons show the number. Both halves stay in sync through AppKit's
/// own `takeIntegerValueFrom:` actions. Returns the retained wrapper and
/// field.
#[cfg(feature = "widgets-range")]
unsafe fn compose_spin_box(stepper: id, frame: Frame) -> (id, id) {
    let width = f64::from(frame.width.max(SPIN_STEPPER_WIDTH + 1));
    let height = f64::from(frame.height.max(1));
    let stepper_width = f64::from(SPIN_STEPPER_WIDTH);
    let wrapper: id = msg_send![class!(NSView), alloc];
    let wrapper: id = msg_send![
        wrapper,
        initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height))
    ];
    let field: id = msg_send![class!(NSTextField), alloc];
    let field: id = msg_send![
        field,
        initWithFrame: NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new((width - stepper_width - 2.0).max(1.0), height)
        )
    ];
    let _: () = msg_send![field, setEditable: YES];
    let _: () = msg_send![field, setBezeled: YES];
    let _: () = msg_send![field, setAlignment: 1u64]; // NSTextAlignmentRight
    let value: i64 = msg_send![stepper, integerValue];
    let _: () = msg_send![field, setIntegerValue: value];
    // Width and height track the wrapper.
    let _: () = msg_send![field, setAutoresizingMask: 18u64];
    let _: () = msg_send![
        stepper,
        setFrame: NSRect::new(
            NSPoint::new(width - stepper_width, 0.0),
            NSSize::new(stepper_width, height)
        )
    ];
    // Pinned to the right edge (flexible left margin), full height.
    let _: () = msg_send![stepper, setAutoresizingMask: 17u64];
    let _: () = msg_send![stepper, setValueWraps: NO];
    let _: () = msg_send![stepper, setTarget: field];
    let _: () = msg_send![stepper, setAction: sel!(takeIntegerValueFrom:)];
    let _: () = msg_send![field, setTarget: stepper];
    let _: () = msg_send![field, setAction: sel!(takeIntegerValueFrom:)];
    let _: () = msg_send![wrapper, addSubview: field];
    let _: () = msg_send![wrapper, addSubview: stepper];
    (wrapper, field)
}

/// Natural size of a composite SpinBox: the value field's fitting size plus
/// the stepper, never below the shared default.
#[cfg(feature = "widgets-range")]
fn spin_box_natural_size(entry: &NativeWidget) -> (i32, i32) {
    let (default_w, default_h) = default_size(WidgetKind::SpinBox);
    let fitting: NSSize = match entry.companion {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        Some(field) => unsafe { msg_send![field, fittingSize] },
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        None => unsafe { msg_send![entry.view, fittingSize] },
    };
    (
        default_w.max(fitting.width.ceil() as i32 + SPIN_STEPPER_WIDTH + 2),
        default_h.max(fitting.height.ceil() as i32),
    )
}

/// Creates the `NSTableView`/`NSOutlineView` collection view inside an
/// `NSScrollView`, registers its row model, and seeds the declarative state
/// (items/rows/tree, selection, row drag flags).
unsafe fn create_collection_view(spec: &WidgetSpec, rect: NSRect) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let scroll: id = msg_send![class!(NSScrollView), alloc];
        let scroll: id = msg_send![scroll, initWithFrame: rect];
        #[cfg(feature = "widgets-data")]
        let is_tree = spec.kind == WidgetKind::TreeView;
        #[cfg(not(feature = "widgets-data"))]
        let is_tree = false;
        let table: id = if is_tree {
            let outline: id = msg_send![class!(NSOutlineView), alloc];
            msg_send![outline, initWithFrame: rect]
        } else {
            let table: id = msg_send![class!(NSTableView), alloc];
            msg_send![table, initWithFrame: rect]
        };
        let _: () = msg_send![scroll, setHasVerticalScroller: YES];
        let _: () = msg_send![scroll, setBorderType: NS_BEZEL_BORDER];
        let _: () = msg_send![table, setHeaderView: nil];
        let _: () = msg_send![table, setRowHeight: TABLE_ROW_HEIGHT];
        let _: () = msg_send![table, setAllowsEmptySelection: YES];
        // MultiSelect defaults to multiple selection even when initially empty.
        #[cfg(feature = "widgets-choice")]
        let allows_multiple = if spec.kind == WidgetKind::MultiSelect {
            YES
        } else {
            NO
        };
        #[cfg(not(feature = "widgets-choice"))]
        let allows_multiple = NO;
        let _: () = msg_send![table, setAllowsMultipleSelection: allows_multiple];
        // The table tracks the scroll view's content size.
        let _: () = msg_send![table, setAutoresizingMask: 18u64];
        #[cfg(feature = "widgets-data")]
        if spec.kind == WidgetKind::DataGrid {
            let _: () = msg_send![scroll, setHasHorizontalScroller: YES];
            let _: () = msg_send![table, setGridStyleMask: NS_TABLE_GRID_LINES];
            let _: () = msg_send![table, setAllowsColumnSelection: YES];
            let _: () = msg_send![table, setSelectionHighlightStyle: -1i64];
            // Set explicit Plain style (4) and intercell spacing so table column widths
            // match the user-requested visible bounds without inset padding clipping columns.
            let _: () = msg_send![table, setStyle: 4i64];
            let _: () = msg_send![table, setIntercellSpacing: NSSize::new(3.0, 2.0)];
            // Base font for the table; the active theme's typography is
            // applied below when present so the data cells and column
            // auto-sizing share one font.
            let base_font: id = msg_send![class!(NSFont), systemFontOfSize: 13.0f64];
            let _: () = msg_send![table, setFont: base_font];
            // Double-clicking a cell opens AppKit's in-place
            // editor for the cells the delegate allows (a model
            // `GridCellEditor::Text`); every other cell keeps the `Activated`
            // double-click path. Editing is enabled by the column's data cell
            // (`NSTextFieldCell.setEditable`, set for grid columns above) and
            // gated per cell by `tableView:shouldEditTableColumn:row:` -
            // `NSTableView` implements no `setEditable:` of its own, so sending
            // it aborts the process with an unrecognized-selector exception.
        }
        let _: () = msg_send![scroll, setDocumentView: table];

        let rows = match spec.kind {
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => CollectionRows::Grid {
                rows: spec.data_grid_rows.as_ref().clone(),
                model: None,
            },
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => CollectionRows::Tree {
                labels: Vec::new(),
                children: Vec::new(),
                roots: Vec::new(),
            },
            _ => CollectionRows::List {
                items: initial_list_rows(spec),
                columns: spec.list_columns.clone(),
                rows: spec.list_rows.clone(),
            },
        };
        let mut entry = CollectionEntry::new(table, rows);
        entry.row_icons = spec.row_icons.clone();
        entry.drag_source = spec.row_drag_source;
        entry.drag_target = spec.row_drop_target;
        #[cfg(feature = "widgets-data")]
        if spec.kind == WidgetKind::TreeView {
            if spec.tree_items.is_empty() {
                let fallback = spec
                    .text
                    .as_deref()
                    .map(tree_items_from_text)
                    .unwrap_or_default();
                entry.set_tree_model(&fallback);
            } else {
                entry.set_tree_model(&spec.tree_items);
            }
        }
        COLLECTIONS.with(|collections| {
            collections.borrow_mut().insert(spec.id.0, entry);
        });

        refresh_columns(spec.id, table);
        #[cfg(feature = "widgets-data")]
        if spec.kind == WidgetKind::TreeView {
            // The shared tree model has no expansion state yet, so the whole
            // hierarchy shows like the GTK/Win32 indented-row lanes.
            let _: () = msg_send![table, expandItem: nil, expandChildren: YES];
        }
        #[cfg(feature = "widgets-data")]
        if matches!(spec.kind, WidgetKind::ListView | WidgetKind::DataList) {
            if let Some(index) = spec.selected_index {
                let index_set = make_index_set(&[index]);
                without_selection_echo(|| {
                    let _: () =
                        msg_send![table, selectRowIndexes: index_set, byExtendingSelection: NO];
                });
            }
        }
        if !spec.selected_indices.is_empty() {
            let _: () = msg_send![table, setAllowsMultipleSelection: YES];
            let index_set = make_index_set(&spec.selected_indices);
            without_selection_echo(|| {
                let _: () = msg_send![table, selectRowIndexes: index_set, byExtendingSelection: NO];
            });
        }
        if spec.row_drag_source || spec.row_drop_target {
            register_row_drag_type(table);
        }
        if spec.row_drag_source {
            let _: () = msg_send![table, setDraggingSourceOperationMask: NS_DRAG_OPERATION_MOVE, forLocal: YES];
            let _: () = msg_send![table, setDraggingSourceOperationMask: NS_DRAG_OPERATION_NONE, forLocal: NO];
        }
        release_object(table); // the scroll view retains its document view
        scroll
    }
}

/// Wires the native event bridge for a freshly created widget: buttons and
/// check/radio buttons get an action target, windows get a delegate. The
/// returned object is retained by the caller (AppKit targets/delegates are not).
unsafe fn wire_events(spec: &WidgetSpec, view: id) -> GuiResult<Option<id>> {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        match spec.kind {
            WidgetKind::Button => {
                let target = make_action_target(ACTION_KIND_CLICKED, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox | WidgetKind::RadioButton => {
                let target =
                    make_action_target(ACTION_KIND_TOGGLED, spec.id.0, view as usize as u64);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                // The clicked URL is resolved from the link registry at click time.
                let target = make_action_target(ACTION_KIND_LINK, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => {
                // The click runs an `NSOpenPanel` using the widget's current mode;
                // the result is pushed as `SelectionChanged`.
                FILE_CHOOSER_MODES.with(|modes| {
                    modes.borrow_mut().insert(spec.id.0, spec.file_chooser_mode);
                });
                let target = make_action_target(ACTION_KIND_FILE_CHOOSER, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog | WidgetKind::FontDialog => {
                // The click opens the shared colour/font panel for this widget.
                let kind = if spec.kind == WidgetKind::ColorDialog {
                    ACTION_KIND_COLOR_DIALOG
                } else {
                    ACTION_KIND_FONT_DIALOG
                };
                let target = make_action_target(kind, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => {
                // The click shows the registered message as an `NSAlert`.
                let target = make_action_target(ACTION_KIND_ALERT, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-pickers")]
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => {
                if let Some(date) = calendar_date_from_picker(view) {
                    CALENDAR_VISIBLE_MONTHS.with(|months| {
                        months
                            .borrow_mut()
                            .insert(spec.id.0, (date.year, date.month))
                    });
                }
                let target = make_action_target(ACTION_KIND_CALENDAR, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => {
                // Pointer: single and double clicks arrive through AppKit click
                // gesture recognizers. Both recognizers share the
                // retained target; the double-click selector reports `Activated`.
                let target = make_action_target(ACTION_KIND_CLICKED, spec.id.0, 0);
                let single: id = msg_send![class!(NSClickGestureRecognizer), alloc];
                let click_action: Sel = sel!(nativeGuiHandleAction:);
                let single: id = msg_send![single, initWithTarget: target, action: click_action];
                if single == nil {
                    return Err(GuiError::Backend(
                        "macOS backend: NSClickGestureRecognizer could not be created".to_owned(),
                    ));
                }
                let _: () = msg_send![view, addGestureRecognizer: single];
                release_object(single); // the view retains it
                let double: id = msg_send![class!(NSClickGestureRecognizer), alloc];
                let activated_action: Sel = sel!(nativeGuiHandleImageActivated:);
                let double: id =
                    msg_send![double, initWithTarget: target, action: activated_action];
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
                let _: () = msg_send![view, setDelegate: delegate];
                Ok(Some(delegate))
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {
                let delegate = make_split_view_delegate(spec.id);
                let _: () = msg_send![view, setDelegate: delegate];
                Ok(Some(delegate))
            }
            #[cfg(feature = "widgets-data")]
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
                let _: () = msg_send![table, setAction: sel!(nativeGuiHandleClick:)];
                let _: () = msg_send![table, setDoubleAction: sel!(nativeGuiHandleActivation:)];
                let _: () = msg_send![table, reloadData];
                if spec.kind == WidgetKind::TreeView {
                    let _: () = msg_send![table, expandItem: nil, expandChildren: YES];
                }
                Ok(Some(bridge))
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => {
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
                let _: () = msg_send![table, setAction: sel!(nativeGuiHandleClick:)];
                let _: () = msg_send![table, setDoubleAction: sel!(nativeGuiHandleActivation:)];
                let _: () = msg_send![table, reloadData];
                Ok(Some(bridge))
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea | WidgetKind::RichText => {
                let doc: id = msg_send![view, documentView];
                let text_view = if doc != nil { doc } else { view };
                let delegate = if spec.kind == WidgetKind::RichText {
                    make_rich_text_delegate(spec.id)
                } else {
                    make_text_area_delegate(spec.id)
                };
                let _: () = msg_send![text_view, setDelegate: delegate];
                Ok(Some(delegate))
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => {
                let delegate = make_combo_box_delegate(spec.id);
                let _: () = msg_send![view, setDelegate: delegate];
                Ok(Some(delegate))
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider => {
                let target = make_action_target(ACTION_KIND_SLIDER, spec.id.0, 0);
                let _: () = msg_send![view, setTarget: target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                Ok(Some(target))
            }
            _ => Ok(None),
        }
    }
}

/// Replaces the object values of an `NSComboBox`.
#[cfg(feature = "widgets-choice")]
unsafe fn populate_combo_items(combo: id, items: &[String]) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let _: () = msg_send![combo, removeAllItems];
        for item in items {
            let value = make_nsstring(item);
            let _: () = msg_send![combo, addItemWithObjectValue: value];
            release_object(value);
        }
    }
}

/// `NSImageScaling` value for a portable `ImageFit`.
///
/// The values used here are `NSImageScaleAxesIndependently` (1),
/// `NSImageScaleNone` (2), and `NSImageScaleProportionallyUpOrDown` (3).
fn ns_image_scaling(fit: ImageFit) -> Option<u64> {
    match fit {
        ImageFit::Contain => Some(3),
        ImageFit::Cover => Some(3),
        ImageFit::Fill => Some(1),
        ImageFit::None => Some(2),
    }
}

unsafe fn set_native_image_fit(image_view: id, fit: ImageFit) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        if let Some(scaling) = ns_image_scaling(fit) {
            let _: () = msg_send![image_view, setImageScaling: scaling];
        }
        (*image_view).set_ivar("nativeGuiImageCover", u8::from(fit == ImageFit::Cover));
        let _: () = msg_send![image_view, setNeedsDisplay: YES];
    }
}

/// Loads `source` into an `NSImageView`; missing or undecodable files leave
/// the view empty (standard `NSImage` semantics).
unsafe fn apply_image_source(image_view: id, source: &str) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let path = make_nsstring(source);
        let image: id = msg_send![class!(NSImage), alloc];
        let image: id = msg_send![image, initWithContentsOfFile: path];
        release_object(path);
        if image != nil {
            let _: () = msg_send![image_view, setImage: image];
            release_object(image);
        }
    }
}

/// A standard push bezel stays at its intrinsic height inside a tall or
/// very wide frame, so a log-viewer row painted a grey capsule offset from
/// its text. Borderless buttons fill the slot and line up with the text.
// SAFETY: The caller keeps AppKit work on the main thread and `view` is a live NSButton.
unsafe fn apply_list_row_button_bezel(view: id, slot: NSSize) {
    // SAFETY: The caller keeps AppKit work on the main thread and `view` is a live NSButton. Width-only (no fittingSize): create_widget tests run off the main thread, and a fitting-size query trips Auto Layout there.
    unsafe {
        if slot.width >= 400.0 {
            let _: () = msg_send![view, setBordered: NO];
        } else {
            let _: () = msg_send![view, setBordered: YES];
            let _: () = msg_send![view, setBezelStyle: NSBezelStyle::Push];
        }
    }
}

fn is_fixed_height_center_kind(kind: WidgetKind) -> bool {
    let picker = {
        #[cfg(feature = "widgets-pickers")]
        {
            kind == WidgetKind::DatePicker
        }
        #[cfg(not(feature = "widgets-pickers"))]
        {
            false
        }
    };
    let text = {
        #[cfg(feature = "widgets-text")]
        {
            kind == WidgetKind::LinkLabel || kind == WidgetKind::TextInput
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            false
        }
    };
    let choice = {
        #[cfg(feature = "widgets-choice")]
        {
            kind == WidgetKind::ComboBox
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            false
        }
    };
    picker || choice || matches!(kind, WidgetKind::Label) || text
}

/// Computes the vertical-centering frame size and inset for a fixed-height
/// control given its laid-out `slot` and AppKit `fittingSize.height`.
///
/// Only centers within slots strictly taller than the control's shared default
/// height (`default_size(kind).1`). Default-height flow slots
/// (e.g. `Label` 20 pt, `TextInput` 24 pt) must retain their full slot origin
/// and extent so automatic flow spacing (`y + height + gap`) and
/// default-height label backgrounds are preserved.
fn fit_fixed_height_slot(kind: WidgetKind, slot: NSSize, fitting_height: f64) -> (NSSize, f64) {
    if !is_fixed_height_center_kind(kind) {
        return (slot, 0.0);
    }
    let default_h = f64::from(default_size(kind).1);
    let native = fitting_height.ceil();
    if native > 0.0 && slot.height > default_h && slot.height > native + 1.0 {
        let inset = ((slot.height - native) / 2.0).floor();
        return (NSSize::new(slot.width, native), inset);
    }
    (slot, 0.0)
}

/// Native frame for controls that only draw at their own fixed height.
///
/// Returns the size to give the view and the inset (in points) that centers
/// it vertically inside the laid-out `slot`. Every other kind keeps the slot.
unsafe fn fixed_height_fit(view: id, kind: WidgetKind, slot: NSSize) -> (NSSize, f64) {
    if is_fixed_height_center_kind(kind) {
        // SAFETY: `isMainThread` is process-wide and has no object ABI issues.
        let on_main: BOOL = unsafe { msg_send![class!(NSThread), isMainThread] };
        if on_main != YES {
            let _ = (view, kind);
            return (slot, 0.0);
        }
        if kind == WidgetKind::Label {
            // Multi-line wrapped labels derive their height from `slot.width`,
            // not a single-line `fittingSize`, so shrinking them clips lines.
            // SAFETY: `view` is a live `NSTextField` on the main thread; `cell` is an `NSTextFieldCell` supporting `wraps`.
            unsafe {
                let cell: id = msg_send![view, cell];
                if cell != nil {
                    let wraps: BOOL = msg_send![cell, wraps];
                    if wraps == YES {
                        if slot.width > 0.0 {
                            let _: () = msg_send![view, setPreferredMaxLayoutWidth: slot.width];
                        }
                        return (slot, 0.0);
                    }
                }
            }
        }
        // SAFETY: The caller is on the main thread and `view` is a live control with fittingSize.
        let fitting: NSSize = unsafe { msg_send![view, fittingSize] };
        return fit_fixed_height_slot(kind, slot, fitting.height);
    }
    let _ = (view, kind);
    (slot, 0.0)
}

/// Applies an ISO `YYYY-MM-DD` date to an `NSDatePicker`.
unsafe fn ns_date_from_iso(iso_date: &str) -> id {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let formatter: id = msg_send![class!(NSDateFormatter), new];
        if formatter == nil {
            return nil;
        }
        let format = make_nsstring("yyyy-MM-dd");
        let _: () = msg_send![formatter, setDateFormat: format];
        release_object(format);
        let source = make_nsstring(iso_date);
        let date: id = msg_send![formatter, dateFromString: source];
        release_object(source);
        release_object(formatter);
        date
    }
}

/// NSDatePicker's on-screen fields follow the picker locale's short date,
/// not `NSFormatter` (`setFormatter:` changes `stringValue` only). A US
/// locale space-pads single-digit fields ("3/ 6/2026"). `en_CA` uses a
/// zero-padded ISO `yyyy-MM-dd`, which matches the DatePicker contract
/// (X6).
unsafe fn apply_date_picker_display_formatter(picker: id) {
    // SAFETY: The caller keeps AppKit work on the main thread; the picker and locale string are live, and setLocale: is the NSDatePicker API.
    unsafe {
        let ident = make_nsstring("en_CA");
        let locale: id = msg_send![class!(NSLocale), localeWithLocaleIdentifier: ident];
        release_object(ident);
        if locale != nil {
            let _: () = msg_send![picker, setLocale: locale];
        }
    }
}

unsafe fn apply_date_value(picker: id, iso_date: &str) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let date = ns_date_from_iso(iso_date);
        if date != nil {
            let _: () = msg_send![picker, setDateValue: date];
        }
    }
}

fn calendar_date_to_iso(date: CalendarDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

unsafe fn calendar_date_from_picker(picker: id) -> Option<CalendarDate> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let date: id = msg_send![picker, dateValue];
        if date == nil {
            return None;
        }
        let formatter: id = msg_send![class!(NSDateFormatter), new];
        if formatter == nil {
            return None;
        }
        let format = make_nsstring("yyyy-MM-dd");
        let _: () = msg_send![formatter, setDateFormat: format];
        release_object(format);
        let value: id = msg_send![formatter, stringFromDate: date];
        let value = nsstring_to_string(value);
        release_object(formatter);

        let mut parts = value.split('-');
        let date = CalendarDate::new(
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        );
        (parts.next().is_none() && date.is_valid()).then_some(date)
    }
}

unsafe fn appkit_calendar_date(date: CalendarDate) -> GuiResult<id> {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        if !date.is_valid() {
            return Err(GuiError::Backend(format!(
                "invalid calendar date: {}-{}-{}",
                date.year, date.month, date.day
            )));
        }
        let iso_date = calendar_date_to_iso(date);
        let native = ns_date_from_iso(&iso_date);
        if native == nil {
            return Err(GuiError::Backend(format!(
                "AppKit could not parse calendar date {iso_date}"
            )));
        }
        Ok(native)
    }
}

unsafe fn apply_calendar_first_day(picker: id, first_day: CalendarFirstDayOfWeek) -> GuiResult<()> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let current: id = msg_send![class!(NSCalendar), currentCalendar];
        if current == nil {
            return Err(GuiError::Backend(
                "AppKit did not provide a current calendar".to_owned(),
            ));
        }
        let calendar = match first_day {
            CalendarFirstDayOfWeek::LocaleDefault => current,
            CalendarFirstDayOfWeek::Sunday | CalendarFirstDayOfWeek::Monday => {
                let calendar: id = msg_send![current, copy];
                if calendar == nil {
                    return Err(GuiError::Backend(
                        "AppKit could not copy the current calendar".to_owned(),
                    ));
                }
                let weekday = if first_day == CalendarFirstDayOfWeek::Sunday {
                    1u64
                } else {
                    2u64
                };
                let _: () = msg_send![calendar, setFirstWeekday: weekday];
                calendar
            }
        };
        let _: () = msg_send![picker, setCalendar: calendar];
        if first_day != CalendarFirstDayOfWeek::LocaleDefault {
            release_object(calendar);
        }
        Ok(())
    }
}

unsafe fn handle_calendar_action(widget_id: WidgetId, picker: id) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let Some(date) = calendar_date_from_picker(picker) else {
            return;
        };
        let month_changed = CALENDAR_VISIBLE_MONTHS.with(|months| {
            months
                .borrow_mut()
                .insert(widget_id.0, (date.year, date.month))
                .is_some_and(|previous| previous != (date.year, date.month))
        });
        if month_changed {
            push_bridged_event(UiEvent::CalendarMonthChanged {
                widget_id,
                year: date.year,
                month: date.month,
            });
        }
        push_bridged_event(UiEvent::CalendarDateSelected {
            widget_id,
            date,
            selected_dates: vec![date],
        });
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
                modifiers |= NSEventModifierFlags::Command;
            }
            "Shift" => modifiers |= NSEventModifierFlags::Shift,
            "Alt" => modifiers |= NSEventModifierFlags::Option,
            other => key = other.to_ascii_lowercase(),
        }
    }
    (key, modifiers)
}

struct NativeWidget {
    view: id,
    /// Optional scroll wrapper; `view` remains the document view so children
    /// and widget-specific operations target the container contents.
    scroll_view: Option<id>,
    scroll_vertical: bool,
    scroll_horizontal: bool,
    kind: WidgetKind,
    parent: Option<WidgetId>,
    frame: Frame,
    /// Retained Objective-C target (buttons) or delegate (windows) object;
    /// AppKit stores targets and delegates weakly.
    event_object: Option<id>,
    /// Plain `NSView` hosting a composite control (SpinBox: text field plus
    /// stepper); `view` stays the value-bearing control.
    wrapper: Option<id>,
    /// Companion control inside `wrapper` (the SpinBox's `NSTextField`).
    companion: Option<id>,
    /// Retained action target wired to `companion` (`SpinBox` Return commit).
    companion_target: Option<id>,
    /// Retained delegate wired to `companion` (`SpinBox` live edit/blur/arrows).
    companion_delegate: Option<id>,
}

impl NativeWidget {
    /// The view placed in the parent's view tree: the scroll wrapper, the
    /// composite wrapper, or the control itself.
    fn outer_view(&self) -> id {
        self.scroll_view.or(self.wrapper).unwrap_or(self.view)
    }

    /// Clears non-retaining AppKit target/delegate links on composite controls
    /// before tearing down superviews or releasing handlers.
    unsafe fn detach_handlers(&self) {
        // SAFETY: AppKit stays on the main thread; companion and view remain live until release.
        unsafe {
            if let Some(companion) = self.companion {
                let _: () = msg_send![companion, setDelegate: nil];
                let _: () = msg_send![companion, setTarget: nil];
            }
            if self.companion.is_some() && self.view != nil {
                let _: () = msg_send![self.view, setTarget: nil];
            }
            if self.view != nil {
                match self.kind {
                    #[cfg(feature = "widgets-text")]
                    WidgetKind::TextArea | WidgetKind::RichText => {
                        let doc: id = msg_send![self.view, documentView];
                        if doc != nil {
                            let _: () = msg_send![doc, setDelegate: nil];
                        }
                    }
                    #[cfg(feature = "widgets-choice")]
                    WidgetKind::ComboBox => {
                        let _: () = msg_send![self.view, setDelegate: nil];
                    }
                    _ => {}
                }
            }
        }
    }

    unsafe fn release_views(&self) {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            self.detach_handlers();
            if let Some(delegate) = self.companion_delegate {
                release_object(delegate);
            }
            if let Some(target) = self.companion_target {
                release_object(target);
            }
            if let Some(companion) = self.companion {
                release_object(companion);
            }
            if let Some(wrapper) = self.wrapper {
                release_object(wrapper);
            }
        }
    }
}

/// Active timer registration on the Cocoa backend.
#[derive(Debug, Clone, Copy)]
struct NativeTimer {
    spec: TimerSpec,
    started_at: Instant,
    deadline: Instant,
    widget_scope: Option<(WidgetId, TimerStopPolicy)>,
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
    /// Parent menu, slot id, and native slot item for each submenu.
    submenu_parents: HashMap<MenuId, (MenuId, MenuItemId, id)>,
    /// Menu bars that received the standard macOS application menu as their
    /// first item (see `attach_menu_to_window`); their item indices are
    /// offset by one for `insert_menu_item`.
    app_menu_bars: HashSet<MenuId>,
    /// Resolved theme applied by `set_theme`.
    theme: Option<Theme>,
    /// Per-widget overrides re-applied after theme application so switching
    /// themes never clobbers them.
    theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    /// Retained `NativeGuiAppearanceObserver` watching
    /// `AppleInterfaceThemeChangedNotification`; the distributed
    /// notification center does not retain its observers.
    appearance_observer: Option<id>,
    /// Retained `NativeGuiDisplayObserver` per shown window; the
    /// default notification center does not retain its observers either.
    screen_observers: HashMap<WidgetId, id>,
    /// Retained `NativeGuiCompletionDelegate` per `TextInput` (live edits and
    /// completion); AppKit's control delegate reference is not retaining.
    completion_delegates: HashMap<WidgetId, id>,
    /// Native `Toolbar` state per widget; the toolbar itself is
    /// window-owned, so the entry also remembers where it is attached.
    toolbars: HashMap<WidgetId, ToolbarEntry>,
    /// Menu attached as the right-click context menu per widget.
    context_menus: HashMap<WidgetId, MenuId>,
    /// Monospace font configuration per widget.
    monospace_widgets: HashMap<WidgetId, bool>,
    /// Explicit widget font descriptor overrides (`set_font`).
    widget_fonts: HashMap<WidgetId, FontDescriptor>,
    /// Unscaled base font remembered per `RichText` widget across styled runs.
    rich_text_base_fonts: HashMap<WidgetId, RichTextBaseFont>,
    /// Window options applied per top-level window.
    window_options: HashMap<WidgetId, WindowOptions>,
    /// Transient window ownership mappings: child window -> parent window.
    transient_parents: HashMap<WidgetId, WidgetId>,
    /// Active timers scheduled on the backend.
    timers: HashMap<TimerId, NativeTimer>,
    /// Attachment order of each parent's children: the automatic flow
    /// layout stacks children in this order.
    child_order: HashMap<WidgetId, Vec<WidgetId>>,
    /// Widgets with an explicit `set_position` (or creation-time position):
    /// the flow layout leaves them where the app put them.
    explicit_positions: HashSet<WidgetId>,
    /// Widgets with an explicit positive `set_size` (or creation-time size).
    explicit_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Geometry owned by a shared computed layout pass, not the native flow planner.
    layout_managed: HashSet<WidgetId>,
    /// Layout size floors recorded by `set_min_size`. The automatic
    /// flow raises an auto-sized child to this floor per axis and never
    /// shrinks a flow child below it, mirroring the Win32 plan.
    min_sizes: HashMap<WidgetId, (i32, i32)>,
    /// Hidden non-window widgets; they leave the flow (Win32/GTK parity).
    hidden_widgets: HashSet<WidgetId>,
    /// Flow direction/wrap/gap/padding of `Container`/`GroupBox` widgets.
    container_directions: HashMap<WidgetId, ContainerDirection>,
    container_wraps: HashMap<WidgetId, ContainerWrap>,
    container_gaps: HashMap<WidgetId, i32>,
    container_paddings: HashMap<WidgetId, i32>,
    /// First-pane share (0..=100) of `SplitPane` widgets.
    split_ratios: HashMap<WidgetId, u8>,
    /// Tab labels remembered per `Tabs` widget so `set_tab_items` before
    /// `attach` labels pages as they are added.
    tab_items: HashMap<WidgetId, Vec<String>>,
    /// Pending tab selection when `set_selected_index` is called before pages
    /// are attached.
    pending_tab_selections: HashMap<WidgetId, usize>,
    /// Thread-safe flag signaled by `wake_handle` when background task commands
    /// are posted.
    wake_flag: Arc<AtomicBool>,
    /// Live `NSStatusItem` per tray icon id. The mirror of
    /// the GTK backend's `tray_icons` table: the shared state the inspection
    /// hooks report and the native objects teardown must release.
    tray_icons: HashMap<TrayIconId, NativeTrayIcon>,
    /// Native drag sources per widget.
    native_drag_sources: HashMap<WidgetId, DragSourceOptions>,
    /// Native drag-and-drop drop targets per widget.
    native_drop_targets: HashMap<WidgetId, DragTargetOptions>,
    /// Active in-process native drag session id.
    active_drag_session: Option<DragSessionId>,
    /// Source widget of active in-process native drag session.
    active_drag_source: Option<WidgetId>,
    /// Monotonic drag session id generator.
    next_drag_session_id: u64,
    /// Hosts whose in-content toolbar space was already collapsed into the window.
    compacted_toolbar_hosts: HashSet<WidgetId>,
}

/// Native state of one `Toolbar` widget.
struct ToolbarEntry {
    /// The `NSToolbar` this widget composes.
    toolbar: id,
    /// Retained `NativeGuiToolbarDelegate` (AppKit stores the delegate weakly).
    delegate: id,
    /// The window the toolbar is attached to, kept so removal can detach it
    /// (`NSToolbar` is window-owned). Cleared when that window is removed
    /// first.
    attached_to: Option<id>,
}

/// Shared state of one live `NSStatusItem` tray icon.
///
/// The same shape the GTK backend mirrors for its StatusNotifierItem, so the
/// two native backends expose identical inspection hooks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeTrayState {
    pub id: TrayIconId,
    pub tooltip: String,
    pub menu: Option<MenuId>,
    pub visible: bool,
    pub icon_bytes: Option<Vec<u8>>,
}

/// Native readback of one `DataGrid` cell for the formatting/editing
/// contract test: what the registered `NativeGuiTableBridge` answers and what the
/// AppKit cell carries after the draw hook ran.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeGridCellContract {
    /// The bridge implements `tableView:willDisplayCell:forTableColumn:row:`.
    pub will_display_registered: bool,
    /// The bridge implements `tableView:shouldEditTableColumn:row:`.
    pub edit_gate_registered: bool,
    /// The delegate's answer to the edit gate for this cell.
    pub delegate_allows_edit: bool,
    /// `NSTextFieldCell.isEditable` for the column's data cell.
    pub cell_editable: bool,
    /// Whether the fixed-height grid cell suppresses multiline wrapping.
    pub single_line: bool,
    pub wraps: bool,
    /// Whether overflow uses AppKit's tail ellipsis mode.
    pub truncates_tail: bool,
    /// Whether the grid's table can edit: its column data cells are editable
    /// and the delegate registered the per-cell edit gate (`NSTableView` implements no `isEditable`
    /// of its own).
    pub table_editable: bool,
    /// `NSTextFieldCell.drawsBackground` (false = the table background shows).
    pub draws_background: bool,
    /// Cell background resolved to sRGB, when it has one.
    pub background: Option<(u8, u8, u8)>,
    /// Cell text colour resolved to sRGB.
    pub text_color: Option<(u8, u8, u8)>,
    /// Raw `NSTextAlignment` (0 left, 1 right, 2 center).
    pub alignment: i64,
    /// `NSFontDescriptorTraitBold` on the cell font.
    pub bold: bool,
    /// `NSFontDescriptorTraitItalic` on the cell font.
    pub italic: bool,
    /// Cell font point size.
    pub point_size: f64,
}

/// What a live `NSStatusItem` reports back, for the tray runtime evidence
/// lane: the native objects' own answers, not the mirrored spec.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeTrayReadback {
    /// The button's `toolTip` string, `None` when the button carries none.
    pub tooltip: Option<String>,
    /// Whether the status item has an `NSMenu` attached.
    pub has_menu: bool,
    /// `NSStatusItem.isVisible`.
    pub visible: bool,
    /// Point size of the button's current image.
    pub image_size: Option<(f64, f64)>,
    /// Pixel dimensions of the first bitmap representation, when present.
    pub bitmap_size: Option<(i64, i64)>,
    /// Straight-alpha RGBA value at the top-left pixel, when a bitmap is
    /// available. This reads the live button image, not the mirrored spec.
    pub top_left_pixel_rgba: Option<[u8; 4]>,
}

/// One `NSStatusItem` installed in the shared status bar.
struct NativeTrayIcon {
    /// The status item itself, retained by this backend (the status bar hands
    /// it back autoreleased) so teardown removes exactly this instance.
    status_item: id,
    /// Retained click action target. AppKit stores target references weakly,
    /// so the backend owns the `+1` this table holds; it is released when the
    /// item is destroyed or the backend drops.
    click_target: id,
    /// Mirrored shared state for the inspection hooks.
    state: NativeTrayState,
}

impl MacosBackend {
    /// Live AppKit client size of a window in logical pixels. Verification
    /// hook; `None` for unknown ids and non-window widgets.
    #[doc(hidden)]
    pub fn native_window_content_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let entry = self.widgets.get(&widget_id)?;
        if entry.kind != WidgetKind::Window {
            return None;
        }
        // SAFETY: Called on the AppKit main thread; the retained entry is an NSWindow with a live content NSView, and bounds returns NSRect.
        let bounds: NSRect = unsafe {
            let content: id = msg_send![entry.view, contentView];
            msg_send![content, bounds]
        };
        Some((
            bounds.size.width.round() as i32,
            bounds.size.height.round() as i32,
        ))
    }

    /// Live AppKit geometry of a widget's outer view, converted to the
    /// library's top-left coordinates inside its parent's content box:
    /// `(x, y, width, height)`. A verification hook for native contract
    /// tests; `None` for unknown widgets and windows.
    #[doc(hidden)]
    pub fn native_frame(&self, widget_id: WidgetId) -> Option<(i32, i32, i32, i32)> {
        let entry = self.widgets.get(&widget_id)?;
        if entry.kind == WidgetKind::Window {
            return None;
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let frame: NSRect = unsafe { msg_send![entry.outer_view(), frame] };
        let y = match entry
            .parent
            .and_then(|parent| self.parent_coord_space(parent))
        {
            Some((_, true)) => frame.origin.y,
            Some((parent_height, false)) => parent_height - frame.origin.y - frame.size.height,
            None => 0.0,
        };
        Some((
            frame.origin.x.round() as i32,
            y.round() as i32,
            frame.size.width.round() as i32,
            frame.size.height.round() as i32,
        ))
    }

    /// Number of native subviews in a widget's outer view (a SpinBox
    /// composes a value field with its stepper). Verification hook.
    #[doc(hidden)]
    pub fn native_subview_count(&self, widget_id: WidgetId) -> Option<usize> {
        let entry = self.widgets.get(&widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let subviews: id = msg_send![entry.outer_view(), subviews];
            if subviews == nil {
                return Some(0);
            }
            let count: u64 = msg_send![subviews, count];
            Some(count as usize)
        }
    }

    /// Main-thread readback for native dynamic-menu contract tests.
    #[doc(hidden)]
    pub fn native_menu_titles(&self, menu_id: MenuId) -> Option<Vec<String>> {
        let menu = *self.menus.get(&menu_id)?;
        // SAFETY: the backend retains the menu and reads borrowed items on the AppKit main thread.
        unsafe {
            let count: usize = msg_send![menu, numberOfItems];
            Some(
                (0..count)
                    .map(|index| {
                        let item: id = msg_send![menu, itemAtIndex: index];
                        let title: id = msg_send![item, title];
                        nsstring_to_string(title)
                    })
                    .collect(),
            )
        }
    }

    /// Visible native row count of a collection widget (expanded outline
    /// rows for a TreeView); a live-geometry verification hook.
    #[doc(hidden)]
    pub fn native_row_count(&self, widget_id: WidgetId) -> Option<usize> {
        let table = collection_view(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let rows: i64 = msg_send![table, numberOfRows];
            Some(rows.max(0) as usize)
        }
    }

    /// Readback of the application's main menu bar: per top-level item, its
    /// title and each entry's `(title, key equivalent)`.
    #[doc(hidden)]
    pub fn native_main_menu(&self) -> Vec<(String, Vec<(String, String)>)> {
        let mut bar = Vec::new();
        // SAFETY: AppKit stays on the main thread; the main menu and its items are live for the readback.
        unsafe {
            let main: id = msg_send![self.app, mainMenu];
            if main == nil {
                return bar;
            }
            let count: i64 = msg_send![main, numberOfItems];
            for index in 0..count {
                let item: id = msg_send![main, itemAtIndex: index];
                let submenu: id = msg_send![item, submenu];
                if submenu == nil {
                    continue;
                }
                // The bar item carries the menu's title; AppKit shows the
                // application menu under the app name whatever its title.
                let title: id = msg_send![item, title];
                let mut entries = Vec::new();
                let entry_count: i64 = msg_send![submenu, numberOfItems];
                for entry_index in 0..entry_count {
                    let entry: id = msg_send![submenu, itemAtIndex: entry_index];
                    let separator: BOOL = msg_send![entry, isSeparatorItem];
                    if separator == YES {
                        continue;
                    }
                    let entry_title: id = msg_send![entry, title];
                    let key: id = msg_send![entry, keyEquivalent];
                    entries.push((nsstring_to_string(entry_title), nsstring_to_string(key)));
                }
                bar.push((nsstring_to_string(title), entries));
            }
        }
        bar
    }

    /// Readback of whether a collection widget's NSTableView allows multiple selection.
    #[doc(hidden)]
    pub fn native_allows_multiple_selection(&self, widget_id: WidgetId) -> Option<bool> {
        let table = collection_view(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let allows: bool = msg_send![table, allowsMultipleSelection];
            Some(allows)
        }
    }

    /// Native readback of a `DataGrid` cell's contract (formatting plus
    /// the in-place edit gate).
    ///
    /// Drives the live table's registered `NativeGuiTableBridge` the way AppKit
    /// does - `tableView:willDisplayCell:forTableColumn:row:` for the
    /// draw-time formatting and `tableView:shouldEditTableColumn:row:` for
    /// the edit decision - and reports what the native cell and the bridge
    /// answered. `None` for widgets that are not a live collection table or
    /// for an out-of-range column.
    #[doc(hidden)]
    pub fn native_grid_cell_contract(
        &self,
        widget_id: WidgetId,
        row: usize,
        col: usize,
    ) -> Option<NativeGridCellContract> {
        let table = collection_view(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let columns: id = msg_send![table, tableColumns];
            if columns == nil {
                return None;
            }
            let count: u64 = msg_send![columns, count];
            if col as u64 >= count {
                return None;
            }
            let column: id = msg_send![columns, objectAtIndex: col];
            let cell: id = msg_send![column, dataCell];
            if cell == nil {
                return None;
            }
            let bridge: id = msg_send![table, delegate];
            let responds: BOOL = if bridge == nil {
                NO
            } else {
                msg_send![
                    bridge,
                    respondsToSelector: sel!(tableView:willDisplayCell:forTableColumn:row:)
                ]
            };
            let will_display_registered = responds == YES;
            if will_display_registered {
                let _: () = msg_send![
                    bridge,
                    tableView: table,
                    willDisplayCell: cell,
                    forTableColumn: column,
                    row: row as i64
                ];
            }
            let responds: BOOL = if bridge == nil {
                NO
            } else {
                msg_send![
                    bridge,
                    respondsToSelector: sel!(tableView:shouldEditTableColumn:row:)
                ]
            };
            let edit_gate_registered = responds == YES;
            let allows: BOOL = if edit_gate_registered {
                msg_send![
                    bridge,
                    tableView: table,
                    shouldEditTableColumn: column,
                    row: row as i64
                ]
            } else {
                NO
            };
            let delegate_allows_edit = edit_gate_registered && allows == YES;
            let cell_editable: BOOL = msg_send![cell, isEditable];
            let single_line: BOOL = msg_send![cell, usesSingleLineMode];
            let wraps: BOOL = msg_send![cell, wraps];
            let line_break: objc2_app_kit::NSLineBreakMode = msg_send![cell, lineBreakMode];
            // `NSTableView` implements no `isEditable`, so the
            // table-level answer is derived from the conditions that actually
            // enable editing - editable column data cells plus a registered
            // per-cell edit gate.
            let table_editable: BOOL = if cell_editable == YES && edit_gate_registered {
                YES
            } else {
                NO
            };
            let draws_background: BOOL = msg_send![cell, drawsBackground];
            let background = ns_color_to_rgba(msg_send![cell, backgroundColor])
                .map(|rgba| (rgba.r, rgba.g, rgba.b));
            let text_color =
                ns_color_to_rgba(msg_send![cell, textColor]).map(|rgba| (rgba.r, rgba.g, rgba.b));
            let alignment: i64 = msg_send![cell, alignment];
            let font: id = msg_send![cell, font];
            let (bold, italic, point_size) = if font == nil {
                (false, false, 0.0f64)
            } else {
                let descriptor: id = msg_send![font, fontDescriptor];
                let traits: u32 = if descriptor == nil {
                    0
                } else {
                    msg_send![descriptor, symbolicTraits]
                };
                // NSFontDescriptorTraitBold (1 << 1) / TraitItalic (1 << 0).
                let size: f64 = msg_send![font, pointSize];
                (traits & 2 != 0, traits & 1 != 0, size)
            };
            Some(NativeGridCellContract {
                will_display_registered,
                edit_gate_registered,
                delegate_allows_edit,
                cell_editable: cell_editable == YES,
                single_line: single_line == YES,
                wraps: wraps == YES,
                truncates_tail: line_break == objc2_app_kit::NSLineBreakMode::ByTruncatingTail,
                table_editable: table_editable == YES,
                draws_background: draws_background == YES,
                background,
                text_color,
                alignment,
                bold,
                italic,
                point_size,
            })
        }
    }

    /// Drives the `NativeGuiTableBridge` AppKit edit commit
    /// (`tableView:setObjectValue:forTableColumn:row:`) for a live `DataGrid`
    /// cell, exactly as AppKit does when in-place editing ends with Return or
    /// a focus change. The commit leaves its
    /// `UiEvent::GridCellEditingFinished` on the shared event queue for the
    /// caller to drain. Returns whether the bridge answered the selector;
    /// `None` for widgets that are not a live collection table or for an
    /// out-of-range column.
    #[doc(hidden)]
    pub fn native_grid_commit_cell(
        &self,
        widget_id: WidgetId,
        row: usize,
        col: usize,
        value: &str,
    ) -> Option<bool> {
        let table = collection_view(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let columns: id = msg_send![table, tableColumns];
            if columns == nil {
                return None;
            }
            let count: u64 = msg_send![columns, count];
            if col as u64 >= count {
                return None;
            }
            let column: id = msg_send![columns, objectAtIndex: col];
            let bridge: id = msg_send![table, dataSource];
            let responds: BOOL = if bridge == nil {
                NO
            } else {
                msg_send![
                    bridge,
                    respondsToSelector: sel!(tableView:setObjectValue:forTableColumn:row:)
                ]
            };
            if responds != YES {
                return Some(false);
            }
            let text = make_nsstring(value);
            let _: () = msg_send![
                bridge,
                tableView: table,
                setObjectValue: text,
                forTableColumn: column,
                row: row as i64
            ];
            release_object(text);
            Some(true)
        }
    }

    /// Readback of the native visible column bounds `rect(ofColumn:)` for DataGrid verification.
    #[doc(hidden)]
    pub fn native_grid_column_rect(
        &self,
        widget_id: WidgetId,
        col: usize,
    ) -> Option<(f64, f64, f64, f64)> {
        let table = collection_view(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let columns: id = msg_send![table, tableColumns];
            if columns == nil {
                return None;
            }
            let count: u64 = msg_send![columns, count];
            if col as u64 >= count {
                return None;
            }
            let rect: NSRect = msg_send![table, rectOfColumn: col as isize];
            Some((
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
            ))
        }
    }

    /// Reports whether the caller is running on the AppKit main thread.
    #[doc(hidden)]
    pub fn is_main_thread() -> bool {
        is_appkit_main_thread()
    }

    /// Size of the raster surface a canvas has stored for its `drawRect:`
    /// override to composite; `None` once the canvas has no surface (never
    /// set, or the widget was removed). Verification hook.
    #[doc(hidden)]
    pub fn native_canvas_surface_size(&self, widget_id: WidgetId) -> Option<(u32, u32)> {
        #[cfg(feature = "widgets-canvas")]
        {
            CANVAS_SURFACES.with(|surfaces| {
                surfaces
                    .borrow()
                    .get(&widget_id.0)
                    .map(|surface| (surface.width(), surface.height()))
            })
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            None
        }
    }

    /// Whether a list, grid, tree, text area, or canvas draws a visible
    /// native boundary: a bezel-bordered scroll view, or the canvas page
    /// shadow. A verification hook for native contract tests;
    /// `None` for other widgets.
    #[doc(hidden)]
    #[allow(unused_unsafe)]
    pub fn native_has_boundary(&self, widget_id: WidgetId) -> Option<bool> {
        let entry = self.widgets.get(&widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match entry.kind {
                #[cfg(feature = "widgets-data")]
                WidgetKind::ListView
                | WidgetKind::DataList
                | WidgetKind::DataGrid
                | WidgetKind::TreeView => {
                    let border: u64 = msg_send![entry.view, borderType];
                    Some(border == NS_BEZEL_BORDER)
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextArea | WidgetKind::RichText => {
                    let border: u64 = msg_send![entry.view, borderType];
                    Some(border == NS_BEZEL_BORDER)
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::MultiSelect => {
                    let border: u64 = msg_send![entry.view, borderType];
                    Some(border == NS_BEZEL_BORDER)
                }
                #[cfg(feature = "widgets-canvas")]
                WidgetKind::Canvas => {
                    let shadow: id = msg_send![entry.view, shadow];
                    Some(shadow != nil)
                }
                _ => None,
            }
        }
    }

    /// Whether a `TextInput` widget is currently backed by `NSSecureTextField` (#117).
    #[doc(hidden)]
    pub fn native_text_input_is_secure(&self, widget_id: WidgetId) -> Option<bool> {
        let entry = self.widgets.get(&widget_id)?;
        #[cfg(feature = "widgets-text")]
        if entry.kind == WidgetKind::TextInput && entry.view != nil {
            // SAFETY: AppKit stays on the main thread; `entry.view` is a live `NSTextField` subclass.
            let is_secure: BOOL = unsafe {
                msg_send![entry.view, isKindOfClass: class!(NSSecureTextField)]
            };
            return Some(is_secure == YES);
        }
        None
    }

    /// Reads back `(is_secure, string_value, placeholder, is_enabled, has_delegate, has_superview)`
    /// for a `TextInput` widget (#117 verification hook).
    #[doc(hidden)]
    pub fn native_text_input_snapshot(
        &self,
        widget_id: WidgetId,
    ) -> Option<(bool, String, String, bool, bool, bool)> {
        let entry = self.widgets.get(&widget_id)?;
        #[cfg(feature = "widgets-text")]
        if entry.kind == WidgetKind::TextInput && entry.view != nil {
            // SAFETY: AppKit stays on the main thread; `entry.view` is a live `NSTextField` subclass.
            return Some(unsafe {
                let is_secure: BOOL =
                    msg_send![entry.view, isKindOfClass: class!(NSSecureTextField)];
                let text_obj: id = msg_send![entry.view, stringValue];
                let ph_obj: id = msg_send![entry.view, placeholderString];
                let enabled: BOOL = msg_send![entry.view, isEnabled];
                let delegate: id = msg_send![entry.view, delegate];
                let superview: id = msg_send![entry.view, superview];
                (
                    is_secure == YES,
                    nsstring_to_string(text_obj),
                    nsstring_to_string(ph_obj),
                    enabled == YES,
                    delegate != nil,
                    superview != nil,
                )
            });
        }
        None
    }

    /// Configures an `NSOpenPanel`/`NSSavePanel` using `request` without running
    /// `runModal`, returning `(title, name_field, dir_path, can_files, can_dirs, multi, allowed_count)`
    /// for main-thread verification (#128).
    #[doc(hidden)]
    pub fn native_file_dialog_panel_config(
        &self,
        request: &native_gui_core::file_dialog::FileDialog,
    ) -> Option<(String, String, String, bool, bool, bool, u64)> {
        let is_open_panel = request.mode != FileChooserMode::SaveFile;
        // SAFETY: AppKit stays on the main thread; panel allocation, configuration, readback, and release follow Cocoa ownership and ABI rules.
        unsafe {
            let panel: id = if is_open_panel {
                let alloc: id = msg_send![class!(NSOpenPanel), alloc];
                msg_send![alloc, init]
            } else {
                let alloc: id = msg_send![class!(NSSavePanel), alloc];
                msg_send![alloc, init]
            };
            if panel == nil {
                return None;
            }
            configure_file_dialog_panel(panel, request);
            let title: id = msg_send![panel, title];
            let name_field: id = msg_send![panel, nameFieldStringValue];
            let dir_url: id = msg_send![panel, directoryURL];
            let dir_path = if dir_url != nil {
                let p: id = msg_send![dir_url, path];
                nsstring_to_string(p)
            } else {
                String::new()
            };
            let (can_files, can_dirs, multi) = if is_open_panel {
                let cf: BOOL = msg_send![panel, canChooseFiles];
                let cd: BOOL = msg_send![panel, canChooseDirectories];
                let m: BOOL = msg_send![panel, allowsMultipleSelection];
                (cf == YES, cd == YES, m == YES)
            } else {
                (false, false, false)
            };
            let allowed: id = msg_send![panel, allowedFileTypes];
            let allowed_count: u64 = if allowed != nil {
                msg_send![allowed, count]
            } else {
                0
            };
            let result = (
                nsstring_to_string(title),
                nsstring_to_string(name_field),
                dir_path,
                can_files,
                can_dirs,
                multi,
                allowed_count,
            );
            let _: () = msg_send![panel, release];
            Some(result)
        }
    }

    /// Returns a window's AppKit screen frame `(x, y, width, height)` in points (#119).
    #[doc(hidden)]
    pub fn native_window_frame(&self, widget_id: WidgetId) -> Option<(f64, f64, f64, f64)> {
        let entry = self.widgets.get(&widget_id)?;
        if entry.kind != WidgetKind::Window || entry.view == nil {
            return None;
        }
        // SAFETY: AppKit stays on the main thread; `entry.view` is a live `NSWindow`.
        let rect: NSRect = unsafe { msg_send![entry.view, frame] };
        Some((
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        ))
    }

    /// Whether a `LinkLabel`'s native title carries the link presentation
    /// (system link color + underline). A verification hook for native
    /// contract tests; `None` for other widgets.
    #[doc(hidden)]
    pub fn native_link_styled(&self, widget_id: WidgetId) -> Option<bool> {
        let entry = self.widgets.get(&widget_id)?;
        #[cfg(feature = "widgets-text")]
        {
            (entry.kind == WidgetKind::LinkLabel)
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                .then(|| unsafe { link_title_is_styled(entry.view) })
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = entry;
            None
        }
    }

    /// `(title, has_image)` for each native `NSToolbarItem` of a `Toolbar`
    /// widget; a verification hook for native contract tests.
    #[doc(hidden)]
    pub fn native_toolbar_items(&self, widget_id: WidgetId) -> Option<Vec<(String, bool)>> {
        let toolbar = self.toolbars.get(&widget_id)?.toolbar;
        if toolbar == nil {
            return None;
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let items: id = msg_send![toolbar, items];
            let count: usize = if items == nil {
                0
            } else {
                msg_send![items, count]
            };
            let mut out = Vec::with_capacity(count);
            for index in 0..count {
                let item: id = msg_send![items, objectAtIndex: index];
                let has_title: bool = msg_send![item, respondsToSelector: sel!(title)];
                let title = if has_title {
                    let title: id = msg_send![item, title];
                    if title == nil {
                        String::new()
                    } else {
                        nsstring_to_string(title)
                    }
                } else {
                    String::new()
                };
                let image: id = msg_send![item, image];
                out.push((title, image != nil));
            }
            Some(out)
        }
    }

    /// Accessibility-label readback for main-thread toolbar contract tests.
    #[doc(hidden)]
    pub fn native_toolbar_accessible_names(&self, widget_id: WidgetId) -> Option<Vec<String>> {
        let toolbar = self.toolbars.get(&widget_id)?.toolbar;
        if toolbar == nil {
            return None;
        }
        // SAFETY: the live toolbar retains its items; accessibility labels are borrowed and read on AppKit's main thread.
        unsafe {
            let items: id = msg_send![toolbar, items];
            let count: usize = msg_send![items, count];
            Some(
                (0..count)
                    .map(|index| {
                        let item: id = msg_send![items, objectAtIndex: index];
                        let label: id = msg_send![item, accessibilityLabel];
                        nsstring_to_string(label)
                    })
                    .collect(),
            )
        }
    }

    /// Returns true if a native drag source is registered for the widget.
    #[doc(hidden)]
    pub fn has_native_drag_source(&self, widget_id: WidgetId) -> bool {
        self.native_drag_sources.contains_key(&widget_id)
    }

    /// Returns the DragSourceOptions registered for the widget.
    #[doc(hidden)]
    pub fn native_drag_source_options(&self, widget_id: WidgetId) -> Option<DragSourceOptions> {
        self.native_drag_sources.get(&widget_id).cloned()
    }

    /// Returns true if a native drop target is registered for the widget.
    #[doc(hidden)]
    pub fn has_native_drop_target(&self, widget_id: WidgetId) -> bool {
        self.native_drop_targets.contains_key(&widget_id)
    }

    /// Returns the DragTargetOptions registered for the widget.
    #[doc(hidden)]
    pub fn native_drop_target_options(&self, widget_id: WidgetId) -> Option<DragTargetOptions> {
        self.native_drop_targets.get(&widget_id).cloned()
    }

    /// Programmatically triggers a Cocoa native drag session on a configured source widget.
    pub fn cocoa_start_drag_session(&mut self, widget_id: WidgetId) -> GuiResult<DragSessionId> {
        let options = self
            .native_drag_sources
            .get(&widget_id)
            .cloned()
            .ok_or(GuiError::UnsupportedWidget("set_drag_source"))?;
        let id = self.next_drag_session_id.saturating_add(1);
        self.next_drag_session_id = id;
        NEXT_COCOA_DRAG_SESSION_ID.with(|cell| *cell.borrow_mut() = id);
        let session = DragSessionId(id);
        self.active_drag_session = Some(session);
        self.active_drag_source = Some(widget_id);
        ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = Some(session));
        ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = Some(widget_id));
        self.events.push_back(UiEvent::DragSessionStarted {
            widget_id,
            session,
            kinds: options.kinds,
        });
        Ok(session)
    }

    /// Programmatically simulates drag enter onto a Cocoa native drop target.
    pub fn cocoa_drag_enter(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
    ) -> GuiResult<bool> {
        let Some(active) = self.active_drag_session else {
            return Ok(false);
        };
        if active != session {
            return Ok(false);
        }
        let Some(target_options) = self.native_drop_targets.get(&target) else {
            return Err(GuiError::UnsupportedWidget("set_drag_target_options"));
        };
        let offered: Vec<String> = target_options
            .kinds
            .iter()
            .map(|k| k.mime_type().to_string())
            .collect();
        LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = Some(target.0));
        self.events.push_back(UiEvent::DragEntered {
            target,
            session,
            position,
            offered,
        });
        Ok(true)
    }

    /// Programmatically simulates drag motion over a Cocoa native drop target.
    pub fn cocoa_drag_move(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
    ) -> bool {
        if self.active_drag_session != Some(session) {
            return false;
        }
        self.events.push_back(UiEvent::DragMoved {
            target,
            session,
            position,
        });
        true
    }

    /// Programmatically simulates drag exit from a Cocoa native drop target.
    pub fn cocoa_drag_exit(&mut self, session: DragSessionId, target: WidgetId) -> bool {
        if self.active_drag_session != Some(session) {
            return false;
        }
        LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = None);
        self.events
            .push_back(UiEvent::DragExited { target, session });
        true
    }

    /// Programmatically simulates a drop delivery onto a Cocoa native drop target.
    pub fn cocoa_drag_drop(
        &mut self,
        session: DragSessionId,
        target: WidgetId,
        position: (i32, i32),
        payload: DragPayload,
    ) -> GuiResult<bool> {
        if self.active_drag_session != Some(session) {
            return Ok(false);
        }
        let Some(target_options) = self.native_drop_targets.get(&target).cloned() else {
            return Err(GuiError::UnsupportedWidget("set_drag_target_options"));
        };
        self.active_drag_session = None;
        self.active_drag_source = None;
        ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = None);
        ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
        LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = None);
        self.events.push_back(UiEvent::DragDropped {
            target,
            session,
            position,
            payload,
            effect: target_options.effect,
        });
        Ok(true)
    }

    /// Programmatically cancels an active Cocoa drag session.
    pub fn cocoa_cancel_drag_session(
        &mut self,
        session: DragSessionId,
        reason: DropCancelReason,
    ) -> bool {
        if self.active_drag_session != Some(session) {
            return false;
        }
        self.active_drag_session = None;
        self.active_drag_source = None;
        ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = None);
        ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
        LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = None);
        self.events
            .push_back(UiEvent::DragCancelled { session, reason });
        true
    }

    /// Creates the backend and configures the shared `NSApplication`.
    ///
    /// Must be called on the main thread.
    pub fn new() -> GuiResult<Self> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let app = NSApp();
            if app == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSApplication could not be created".to_owned(),
                ));
            }
            static FINISHED_LAUNCHING: AtomicBool = AtomicBool::new(false);
            if !FINISHED_LAUNCHING.swap(true, Ordering::SeqCst) {
                let _: bool =
                    msg_send![app, setActivationPolicy: NSApplicationActivationPolicy::Regular];
                let _: () = msg_send![app, finishLaunching];
            }
            let run_loop_mode = make_nsstring("kCFRunLoopDefaultMode");
            // Observe the system appearance so `UiEvent::ThemeChanged` fires
            // when the user flips light/dark.
            let center: id = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let observer: id = msg_send![appearance_observer_class(), new];
            let notification_name = make_nsstring("AppleInterfaceThemeChangedNotification");
            let _: () = msg_send![
                center,
                addObserver: observer,
                selector: sel!(nativeGuiAppearanceChanged:),
                name: notification_name,
                object: nil
            ];
            release_object(notification_name);
            // Install a minimal default menu bar (app menu + Edit menu) if
            // none exists yet so Cmd+A/C/V/X/Z work in text inputs even for
            // apps that never call `attach_menu_to_window`.
            let existing_menu: id = msg_send![app, mainMenu];
            if existing_menu == nil {
                let default_bar: id = msg_send![class!(NSMenu), new];
                let app_item = application_menu_item(default_bar);
                let _: () = msg_send![default_bar, addItem: app_item];
                release_object(app_item);
                let edit_item = default_edit_menu_item(default_bar);
                let _: () = msg_send![default_bar, addItem: edit_item];
                release_object(edit_item);
                let _: () = msg_send![app, setMainMenu: default_bar];
                release_object(default_bar);
            }
            Ok(Self {
                app,
                run_loop_mode,
                widgets: HashMap::new(),
                events: VecDeque::new(),
                menus: HashMap::new(),
                menu_items: HashMap::new(),
                menu_item_targets: HashMap::new(),
                submenu_parents: HashMap::new(),
                app_menu_bars: HashSet::new(),
                theme: None,
                theme_overrides: HashMap::new(),
                appearance_observer: Some(observer),
                screen_observers: HashMap::new(),
                completion_delegates: HashMap::new(),
                toolbars: HashMap::new(),
                context_menus: HashMap::new(),
                monospace_widgets: HashMap::new(),
                widget_fonts: HashMap::new(),
                rich_text_base_fonts: HashMap::new(),
                window_options: HashMap::new(),
                transient_parents: HashMap::new(),
                timers: HashMap::new(),
                child_order: HashMap::new(),
                explicit_positions: HashSet::new(),
                explicit_sizes: HashMap::new(),
                layout_managed: HashSet::new(),
                min_sizes: HashMap::new(),
                hidden_widgets: HashSet::new(),
                container_directions: HashMap::new(),
                container_wraps: HashMap::new(),
                container_gaps: HashMap::new(),
                container_paddings: HashMap::new(),
                split_ratios: HashMap::new(),
                tab_items: HashMap::new(),
                pending_tab_selections: HashMap::new(),
                compacted_toolbar_hosts: HashSet::new(),
                wake_flag: Arc::new(AtomicBool::new(false)),
                tray_icons: HashMap::new(),
                native_drag_sources: HashMap::new(),
                native_drop_targets: HashMap::new(),
                active_drag_session: None,
                active_drag_source: None,
                next_drag_session_id: 0,
            })
        }
    }
}

impl Default for MacosBackend {
    fn default() -> Self {
        Self::new().expect("MacosBackend initialization failed")
    }
}

const NS_EVENT_TYPE_KEY_DOWN: usize = 10;
const NS_EVENT_TYPE_KEY_UP: usize = 11;

/// Maps a key name or single character to Cocoa virtual key code, characters string, and unmoderated characters.
fn key_name_to_cocoa_key_code(key: &str) -> (u16, String, String) {
    match key {
        "Return" | "Enter" => (36, "\r".to_string(), "\r".to_string()),
        "Tab" => (48, "\t".to_string(), "\t".to_string()),
        "Space" | " " => (49, " ".to_string(), " ".to_string()),
        "Backspace" | "Delete" => (51, "\x7f".to_string(), "\x7f".to_string()),
        "Escape" => (53, "\x1b".to_string(), "\x1b".to_string()),
        "Up" => (126, "\u{F700}".to_string(), "\u{F700}".to_string()),
        "Down" => (125, "\u{F701}".to_string(), "\u{F701}".to_string()),
        "Left" => (123, "\u{F702}".to_string(), "\u{F702}".to_string()),
        "Right" => (124, "\u{F703}".to_string(), "\u{F703}".to_string()),
        "Home" => (115, "\u{F729}".to_string(), "\u{F729}".to_string()),
        "End" => (119, "\u{F72B}".to_string(), "\u{F72B}".to_string()),
        "PageUp" => (116, "\u{F72C}".to_string(), "\u{F72C}".to_string()),
        "PageDown" => (121, "\u{F72D}".to_string(), "\u{F72D}".to_string()),
        s if s.chars().count() == 1 => {
            let ch = s.chars().next().unwrap();
            let code = match ch.to_ascii_lowercase() {
                'a' => 0,
                's' => 1,
                'd' => 2,
                'f' => 3,
                'h' => 4,
                'g' => 5,
                'z' => 6,
                'x' => 7,
                'c' => 8,
                'v' => 9,
                'b' => 11,
                'q' => 12,
                'w' => 13,
                'e' => 14,
                'r' => 15,
                'y' => 16,
                't' => 17,
                '1' => 18,
                '2' => 19,
                '3' => 20,
                '4' => 21,
                '6' => 22,
                '5' => 23,
                '=' => 24,
                '9' => 25,
                '7' => 26,
                '-' => 27,
                '8' => 28,
                '0' => 29,
                ']' => 30,
                'o' => 31,
                'u' => 32,
                '[' => 33,
                'i' => 34,
                'p' => 35,
                'l' => 37,
                'j' => 38,
                '\'' => 39,
                'k' => 40,
                ';' => 41,
                '\\' => 42,
                ',' => 43,
                '/' => 44,
                'n' => 45,
                'm' => 46,
                '.' => 47,
                _ => 0,
            };
            (code, s.to_string(), ch.to_ascii_lowercase().to_string())
        }
        other => (0, other.to_string(), other.to_string()),
    }
}

/// Synthesizes an AppKit `NSEvent` key event with characters and modifiers.
unsafe fn create_cocoa_key_event(
    event_type: usize,
    key: &str,
    modifiers: NSEventModifierFlags,
    window_num: isize,
) -> id {
    let (code, chars, unmod_chars) = key_name_to_cocoa_key_code(key);
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let ns_chars = make_nsstring(&chars);
        let ns_unmod = make_nsstring(&unmod_chars);
        let location = NSPoint::new(0.0, 0.0);
        let event: id = msg_send![
            class!(NSEvent),
            keyEventWithType: event_type,
            location: location,
            modifierFlags: modifiers,
            timestamp: 0.0f64,
            windowNumber: window_num,
            context: nil,
            characters: ns_chars,
            charactersIgnoringModifiers: ns_unmod,
            isARepeat: NO,
            keyCode: code
        ];
        release_object(ns_chars);
        release_object(ns_unmod);
        event
    }
}

/// In-process capture of any AppKit view to top-down RGBA pixels.
unsafe fn capture_view_rgba_internal(view: id) -> GuiResult<(u32, u32, Vec<u8>)> {
    if view == nil {
        return Err(GuiError::Backend("Cocoa capture: nil view".into()));
    }
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let bounds: NSRect = msg_send![view, bounds];
        let width = bounds.size.width.max(1.0).round() as u32;
        let height = bounds.size.height.max(1.0).round() as u32;

        let cached_rep: id = msg_send![view, bitmapImageRepForCachingDisplayInRect: bounds];
        let rep = if cached_rep != nil {
            cached_rep
        } else {
            let space = make_nsstring("NSDeviceRGBColorSpace");
            let uninit: id = msg_send![class!(NSBitmapImageRep), alloc];
            let custom_rep: id = msg_send![
                uninit,
                initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(),
                pixelsWide: width as isize,
                pixelsHigh: height as isize,
                bitsPerSample: 8isize,
                samplesPerPixel: 4isize,
                hasAlpha: YES,
                isPlanar: NO,
                colorSpaceName: space,
                bytesPerRow: (width * 4) as isize,
                bitsPerPixel: 32isize
            ];
            release_object(space);
            custom_rep
        };

        if rep == nil {
            return Err(GuiError::Backend(
                "Cocoa capture: failed to create NSBitmapImageRep".into(),
            ));
        }

        let _: () = msg_send![view, cacheDisplayInRect: bounds, toBitmapImageRep: rep];

        let actual_w: isize = msg_send![rep, pixelsWide];
        let actual_h: isize = msg_send![rep, pixelsHigh];
        let bytes_per_row: isize = msg_send![rep, bytesPerRow];
        let bits_per_pixel: isize = msg_send![rep, bitsPerPixel];
        let samples_per_pixel: isize = msg_send![rep, samplesPerPixel];
        let bitmap_format: usize = msg_send![rep, bitmapFormat];
        let data: *mut u8 = msg_send![rep, bitmapData];

        if data.is_null() || actual_w <= 0 || actual_h <= 0 {
            if rep != cached_rep {
                release_object(rep);
            }
            return Err(GuiError::Backend(
                "Cocoa capture: bitmapData is null or invalid dimensions".into(),
            ));
        }

        let w = actual_w as u32;
        let h = actual_h as u32;
        let mut buffer = vec![0u8; (w * h * 4) as usize];
        let alpha_first = (bitmap_format & 1) != 0;
        let bytes_per_pixel = (bits_per_pixel as usize / 8).max(3);

        for y in 0..h {
            let row_src = data.add(y as usize * bytes_per_row as usize);
            let row_dst_offset = (y * w * 4) as usize;
            for x in 0..w {
                let src_px = row_src.add(x as usize * bytes_per_pixel);
                let dst_offset = row_dst_offset + (x as usize * 4);
                if bits_per_pixel == 32 && samples_per_pixel == 4 {
                    if alpha_first {
                        let a = *src_px;
                        let r = *src_px.add(1);
                        let g = *src_px.add(2);
                        let b = *src_px.add(3);
                        buffer[dst_offset] = r;
                        buffer[dst_offset + 1] = g;
                        buffer[dst_offset + 2] = b;
                        buffer[dst_offset + 3] = a;
                    } else {
                        buffer[dst_offset] = *src_px;
                        buffer[dst_offset + 1] = *src_px.add(1);
                        buffer[dst_offset + 2] = *src_px.add(2);
                        buffer[dst_offset + 3] = *src_px.add(3);
                    }
                } else {
                    // Three samples per pixel (RGB) and every other bitmap
                    // layout this lane accepts are unpacked the same way: copy
                    // the RGB bytes and force an opaque alpha channel.
                    buffer[dst_offset] = *src_px;
                    buffer[dst_offset + 1] = *src_px.add(1);
                    buffer[dst_offset + 2] = *src_px.add(2);
                    buffer[dst_offset + 3] = 255;
                }
            }
        }

        if rep != cached_rep {
            release_object(rep);
        }

        Ok((w, h, buffer))
    }
}

/// In-process capture of an AppKit window handle (window, panel, or sheet).
unsafe fn capture_window_handle_rgba_internal(
    window: id,
    frame_inclusive: bool,
) -> GuiResult<(u32, u32, Vec<u8>)> {
    if window == nil {
        return Err(GuiError::Backend("Cocoa capture: nil window".into()));
    }
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let content_view: id = msg_send![window, contentView];
        if content_view == nil {
            return Err(GuiError::Backend(
                "Cocoa capture: window has no content view".into(),
            ));
        }
        let target_view = if frame_inclusive {
            let frame_view: id = msg_send![content_view, superview];
            if frame_view != nil {
                frame_view
            } else {
                content_view
            }
        } else {
            content_view
        };
        capture_view_rgba_internal(target_view)
    }
}

impl MacosBackend {
    fn not_implemented(operation: &str) -> GuiError {
        GuiError::Backend(format!("macOS backend: {operation} is not implemented yet"))
    }

    fn native(&self, widget_id: WidgetId) -> GuiResult<&NativeWidget> {
        self.widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    /// Registers every window for file-URL and native drag drops while any drop target
    /// exists, and unregisters them once the last target is disabled. The
    /// window delegate then routes each drop to the registered widget under
    /// the pointer (or rejects it).
    fn sync_file_drop_windows(&self) {
        let register = file_drop_targets_registered() || native_drag_targets_registered();
        for widget in self
            .widgets
            .values()
            .filter(|widget| widget.kind == WidgetKind::Window && widget.view != nil)
        {
            // SAFETY: `widget.view` is the live NSWindow retained by this entry on the main thread; the NSString/NSArray arguments are created and released around the synchronous call.
            unsafe {
                if register {
                    let mut types: id = msg_send![class!(NSArray), array];
                    if file_drop_targets_registered() {
                        let file_url = make_nsstring(NS_PASTEBOARD_TYPE_FILE_URL);
                        let filenames = make_nsstring(NS_FILENAMES_PBOARD_TYPE);
                        types = msg_send![types, arrayByAddingObject: file_url];
                        types = msg_send![types, arrayByAddingObject: filenames];
                        release_object(file_url);
                        release_object(filenames);
                    }
                    if native_drag_targets_registered() {
                        let text_type = make_nsstring(PASTEBOARD_TYPE_STRING);
                        types = msg_send![types, arrayByAddingObject: text_type];
                        release_object(text_type);
                        for mime in registered_custom_mimes() {
                            let mime_type = make_nsstring(&mime);
                            types = msg_send![types, arrayByAddingObject: mime_type];
                            release_object(mime_type);
                        }
                    }
                    let _: () = msg_send![widget.view, registerForDraggedTypes: types];
                } else {
                    let _: () = msg_send![widget.view, unregisterDraggedTypes];
                }
            }
        }
    }

    fn kind_of(&self, widget_id: WidgetId) -> GuiResult<WidgetKind> {
        Ok(self.native(widget_id)?.kind)
    }

    fn sync_rich_text_base_font_after_theme(&mut self, widget_id: WidgetId, kind: WidgetKind) {
        #[cfg(not(feature = "widgets-text"))]
        let _ = (widget_id, kind);
        #[cfg(feature = "widgets-text")]
        {
            if kind != WidgetKind::RichText {
                return;
            }
            let Some(theme) = &self.theme else {
                return;
            };
            let mut size = f64::from(theme.typography.body_size);
            if let Some(overrides) = self.theme_overrides.get(&widget_id) {
                for theme_override in overrides {
                    if let ThemeOverride::FontSize(override_size) = theme_override {
                        size = f64::from(*override_size);
                    }
                }
            }
            self.rich_text_base_fonts
                .insert(widget_id, RichTextBaseFont::System(size));
        }
    }

    /// Applies the active theme's defaults to one widget: window background,
    /// text color, and typography. Recorded overrides are
    /// re-applied on top so a theme switch never clobbers them.
    fn apply_widget_theme(&self, widget_id: WidgetId, kind: WidgetKind, view: id) {
        let Some(theme) = &self.theme else {
            return;
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                WidgetKind::Window => {
                    let background = make_ns_color(theme.colors.background);
                    let _: () = msg_send![view, setBackgroundColor: background];
                }
                _ if theme_text_kind(kind) => {
                    let text = make_ns_color(theme.colors.text);
                    apply_control_text_color(view, text);
                    apply_control_font(view, theme.typography.body_size);
                }
                _ if is_control(kind) => {
                    apply_control_font(view, theme.typography.body_size);
                }
                #[cfg(feature = "widgets-data")]
                WidgetKind::DataGrid => {
                    if let Some(table) = collection_view(widget_id) {
                        let base_font = grid_cell_base_font(table);
                        let font = font_with_traits(
                            base_font,
                            f64::from(theme.typography.body_size),
                            false,
                            false,
                        );
                        if font != nil {
                            let _: () = msg_send![table, setFont: font];
                        }
                    }
                }
                _ => {}
            }

            if let Some(font) = self.widget_fonts.get(&widget_id) {
                let target = resolve_text_target(view);
                if target != nil {
                    let ns_font = descriptor_to_ns_font(font);
                    let _: () = msg_send![target, setFont: ns_font];
                }
            }

            if let Some(overrides) = self.theme_overrides.get(&widget_id) {
                for theme_override in overrides {
                    match theme_override {
                        ThemeOverride::Background(color) => {
                            let _ = apply_view_background(view, *color);
                        }
                        ThemeOverride::Foreground(color) if theme_text_kind(kind) => {
                            let text = make_ns_color(*color);
                            apply_control_text_color(view, text);
                        }
                        ThemeOverride::FontSize(size)
                            if theme_text_kind(kind) || is_control(kind) =>
                        {
                            apply_control_font(view, *size);
                        }
                        #[cfg(feature = "widgets-data")]
                        ThemeOverride::FontSize(size) if kind == WidgetKind::DataGrid => {
                            if let Some(table) = collection_view(widget_id) {
                                let base_font = grid_cell_base_font(table);
                                let font =
                                    font_with_traits(base_font, f64::from(*size), false, false);
                                if font != nil {
                                    let _: () = msg_send![table, setFont: font];
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Height and `isFlipped` flag of the coordinate space a child is placed
    /// in: the parent's `contentView` for a `Window`, or `entry.view`
    /// otherwise.
    fn parent_coord_space(&self, parent: WidgetId) -> Option<(f64, bool)> {
        let entry = self.widgets.get(&parent)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let target = if entry.kind == WidgetKind::Window {
                msg_send![entry.view, contentView]
            } else {
                entry.view
            };
            if target == nil {
                return None;
            }
            let f: NSRect = msg_send![target, frame];
            let is_flipped: BOOL = msg_send![target, isFlipped];
            Some((f.size.height, is_flipped == YES))
        }
    }

    fn has_scrolling_ancestor(&self, widget_id: WidgetId) -> bool {
        let mut current = self.widgets.get(&widget_id).and_then(|e| e.parent);
        let mut hops = 0;
        while let Some(parent_id) = current {
            if let Some(parent_entry) = self.widgets.get(&parent_id) {
                if parent_entry.scroll_view.is_some()
                    && (parent_entry.scroll_vertical || parent_entry.scroll_horizontal)
                {
                    return true;
                }
                current = parent_entry.parent;
            } else {
                break;
            }
            hops += 1;
            if hops > 256 {
                break;
            }
        }
        false
    }

    /// Box a flow parent offers its children: a window's content view, or
    /// the parent's outer view (the viewport content size of a scrolling container).
    fn flow_available(&self, parent: WidgetId) -> Option<(i32, i32)> {
        let entry = self.widgets.get(&parent)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if entry.kind == WidgetKind::Window {
                let target: id = msg_send![entry.view, contentView];
                if target == nil {
                    return None;
                }
                let frame: NSRect = msg_send![target, frame];
                return Some((
                    (frame.size.width.round() as i32).max(1),
                    (frame.size.height.round() as i32).max(1),
                ));
            }
            if let Some(scroll_view) = entry.scroll_view {
                let content_size: NSSize = msg_send![scroll_view, contentSize];
                return Some((
                    (content_size.width.round() as i32).max(1),
                    (content_size.height.round() as i32).max(1),
                ));
            }
            let target = entry.outer_view();
            if target == nil {
                return None;
            }
            let frame: NSRect = msg_send![target, frame];
            Some((
                (frame.size.width.round() as i32).max(1),
                (frame.size.height.round() as i32).max(1),
            ))
        }
    }

    fn flow_params(&self, parent: WidgetId) -> FlowParams {
        let horizontal =
            self.container_directions.get(&parent).copied() == Some(ContainerDirection::Horizontal);
        let (scroll_vertical, scroll_horizontal) = self
            .widgets
            .get(&parent)
            .filter(|entry| entry.scroll_view.is_some())
            .map(|entry| (entry.scroll_vertical, entry.scroll_horizontal))
            .unwrap_or((false, false));
        FlowParams {
            horizontal,
            gap: self
                .container_gaps
                .get(&parent)
                .copied()
                .unwrap_or(FLOW_GAP),
            padding: self.container_paddings.get(&parent).copied().unwrap_or(0),
            top_inset: {
                #[cfg(feature = "widgets-containers")]
                {
                    if self.widgets.get(&parent).map(|entry| entry.kind)
                        == Some(WidgetKind::GroupBox)
                    {
                        GROUPBOX_TITLE_INSET
                    } else {
                        0
                    }
                }
                #[cfg(not(feature = "widgets-containers"))]
                {
                    0
                }
            },
            shrink: if horizontal {
                !scroll_horizontal
            } else {
                !scroll_vertical
            },
        }
    }

    /// A container whose only visible children are window-owned `Toolbar`
    /// widgets: the tools live in the title bar, so the host would otherwise
    /// keep an empty strip (the grey band in gui_text_editor).
    fn is_toolbar_host(&self, widget_id: WidgetId) -> bool {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return false;
        };
        if entry.kind != WidgetKind::Container {
            return false;
        }
        let mut saw_toolbar = false;
        for (id, child) in &self.widgets {
            if child.parent != Some(widget_id) {
                continue;
            }
            if self.hidden_widgets.contains(id) {
                continue;
            }
            if child.kind == WidgetKind::Toolbar {
                saw_toolbar = true;
            } else {
                return false;
            }
        }
        saw_toolbar
    }

    /// Collapses empty toolbar-host containers and shifts later siblings up,
    /// giving the stolen height to a text area or growing container.
    fn compact_toolbar_hosts(&mut self, start: WidgetId) {
        let mut root = start;
        while let Some(parent) = self.widgets.get(&root).and_then(|entry| entry.parent) {
            root = parent;
        }
        let hosts: Vec<WidgetId> = self
            .widgets
            .keys()
            .copied()
            .filter(|id| self.is_toolbar_host(*id))
            .filter(|id| *id == root || self.ancestor_chain_contains(*id, root))
            .collect();
        for host in hosts {
            if !self.compacted_toolbar_hosts.insert(host) {
                continue;
            }
            let Some(entry) = self.widgets.get(&host) else {
                continue;
            };
            let parent = entry.parent;
            let stolen = entry.frame.height;
            if stolen <= 0 {
                continue;
            }
            if let Some(entry) = self.widgets.get_mut(&host) {
                entry.frame.height = 0;
            }
            self.apply_frame_inner(host, false);
            let Some(parent) = parent else {
                continue;
            };
            let Some(order) = self.child_order.get(&parent).cloned() else {
                continue;
            };
            let Some(host_idx) = order.iter().position(|&id| id == host) else {
                continue;
            };
            #[cfg_attr(not(feature = "widgets-text"), allow(unused_mut))]
            let mut grow_text = None;
            let mut grow_container = None;
            for &sib in &order[host_idx + 1..] {
                let Some(kind) = self.widgets.get(&sib).map(|entry| entry.kind) else {
                    continue;
                };
                #[cfg(feature = "widgets-text")]
                if matches!(kind, WidgetKind::TextArea | WidgetKind::RichText) {
                    grow_text = Some(sib);
                }
                #[cfg(feature = "widgets-containers")]
                if kind == WidgetKind::SplitPane {
                    grow_container = Some(sib);
                }
                if kind == WidgetKind::Container {
                    let is_short_bar = self
                        .min_sizes
                        .get(&sib)
                        .is_some_and(|&(_, h)| h > 0 && h < 50);
                    if !is_short_bar {
                        grow_container = Some(sib);
                    }
                }
                if let Some(entry) = self.widgets.get_mut(&sib) {
                    entry.frame.y = (entry.frame.y - stolen).max(0);
                }
                self.apply_frame_inner(sib, false);
            }
            if let Some(sib) = grow_text.or(grow_container) {
                if let Some(entry) = self.widgets.get_mut(&sib) {
                    entry.frame.height += stolen;
                }
                self.apply_frame_inner(sib, false);
            }
        }
    }

    /// The flow planner's view of `parent`'s visible view-tree children.
    fn flow_children(&self, parent: WidgetId) -> Vec<FlowChild> {
        let Some(order) = self.child_order.get(&parent) else {
            return Vec::new();
        };
        let horizontal =
            self.container_directions.get(&parent).copied() == Some(ContainerDirection::Horizontal);
        order
            .iter()
            .filter(|child| !self.hidden_widgets.contains(child))
            .filter_map(|&child| {
                let entry = self.widgets.get(&child)?;
                if matches!(entry.kind, WidgetKind::Window | WidgetKind::Toolbar)
                    || entry.parent != Some(parent)
                {
                    return None;
                }
                let anchored = self
                    .explicit_positions
                    .contains(&child)
                    .then_some(entry.frame)
                    .or_else(|| self.layout_managed.contains(&child).then_some(entry.frame));
                let is_separator = {
                    #[cfg(feature = "widgets-containers")]
                    {
                        entry.kind == WidgetKind::Separator
                    }
                    #[cfg(not(feature = "widgets-containers"))]
                    {
                        false
                    }
                };
                let (width, height) = if anchored.is_some() {
                    (entry.frame.width, entry.frame.height)
                } else if is_separator && horizontal && !self.explicit_sizes.contains_key(&child) {
                    // A separator in a row is a vertical rule.
                    let (w, h) = self.preferred_size(child);
                    (h, w)
                } else if !horizontal
                    && entry.kind == WidgetKind::Label
                    && !self.explicit_sizes.contains_key(&child)
                {
                    let (pref_w, pref_h) = self.preferred_size(child);
                    let padding = self
                        .container_paddings
                        .get(&parent)
                        .copied()
                        .unwrap_or(0)
                        .max(0);
                    let inner_w = self
                        .flow_available(parent)
                        .map(|(w, _)| (w - 2 * padding).max(1));
                    // SAFETY: AppKit stays on the main thread; entry.view is a live NSTextField Label.
                    let wrapped = unsafe {
                        let cell: id = msg_send![entry.view, cell];
                        let wraps: BOOL = if cell != nil {
                            msg_send![cell, wraps]
                        } else {
                            NO
                        };
                        if wraps == YES {
                            inner_w.map(|avail_w| {
                                let bounds = NSRect::new(
                                    NSPoint::new(0.0, 0.0),
                                    NSSize::new(f64::from(avail_w), 10000.0),
                                );
                                let fitted: NSSize = msg_send![cell, cellSizeForBounds: bounds];
                                let default_h = default_size(WidgetKind::Label).1;
                                (
                                    (fitted.width.ceil() as i32).clamp(1, avail_w),
                                    default_h.max(fitted.height.ceil() as i32),
                                )
                            })
                        } else {
                            None
                        }
                    };
                    wrapped.unwrap_or((pref_w, pref_h))
                } else {
                    self.preferred_size(child)
                };
                let floor = self
                    .min_sizes
                    .get(&child)
                    .copied()
                    .map(|(width, height)| (width.max(0), height.max(0)))
                    .unwrap_or((0, 0));
                Some(FlowChild {
                    id: child,
                    anchored,
                    explicit_size: self.explicit_sizes.contains_key(&child),
                    fills_cross: fills_cross_axis(entry.kind),
                    grows: entry.kind == WidgetKind::Container || {
                        #[cfg(feature = "widgets-containers")]
                        {
                            matches!(
                                entry.kind,
                                WidgetKind::GroupBox | WidgetKind::SplitPane | WidgetKind::Tabs
                            )
                        }
                        #[cfg(not(feature = "widgets-containers"))]
                        {
                            false
                        }
                    },
                    width,
                    height: if self.is_toolbar_host(child) {
                        0
                    } else {
                        height
                    },
                    min_width: floor.0,
                    min_height: if self.is_toolbar_host(child) {
                        0
                    } else {
                        floor.1
                    },
                })
            })
            .collect()
    }

    /// Size a widget asks for in the automatic flow: an explicit size wins,
    /// flow containers size to their content, other widgets use their
    /// natural size.
    fn preferred_size(&self, widget_id: WidgetId) -> (i32, i32) {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return (1, 1);
        };
        if let Some(&(w, h)) = self.explicit_sizes.get(&widget_id) {
            return (w, h);
        }
        if self.is_toolbar_host(widget_id) {
            return (0, 0);
        }
        let is_container_or_group = entry.kind == WidgetKind::Container || {
            #[cfg(feature = "widgets-containers")]
            {
                entry.kind == WidgetKind::GroupBox
            }
            #[cfg(not(feature = "widgets-containers"))]
            {
                false
            }
        };
        if is_container_or_group {
            let children = self.flow_children(widget_id);
            if children.is_empty() {
                return (0, 0);
            }
            let wrap = self
                .container_wraps
                .get(&widget_id)
                .copied()
                .unwrap_or(ContainerWrap::NoWrap);
            let available = if matches!(wrap, ContainerWrap::Wrap | ContainerWrap::WrapReverse) {
                self.flow_available(widget_id)
                    .filter(|&(w, h)| w > 1 && h > 1)
            } else {
                None
            };
            let (_, (width, height)) =
                plan_flow_with_wrap(&children, self.flow_params(widget_id), wrap, available);
            return (width.max(1), height.max(1));
        }
        self.leaf_size(entry)
    }

    /// Natural flow size of a leaf: text-bearing controls grow to fit their
    /// content (never below the shared default), others use the default.
    fn leaf_size(&self, entry: &NativeWidget) -> (i32, i32) {
        let (default_w, default_h) = default_size(entry.kind);
        match entry.kind {
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => spin_box_natural_size(entry),
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let fitting: NSSize = unsafe { msg_send![entry.view, fittingSize] };
                (
                    default_w.max(fitting.width.ceil() as i32),
                    default_h.max(fitting.height.ceil() as i32),
                )
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let fitting: NSSize = unsafe { msg_send![entry.view, fittingSize] };
                (
                    default_w.max(fitting.width.ceil() as i32),
                    default_h.max(fitting.height.ceil() as i32),
                )
            }
            WidgetKind::Label => {
                // Fitting width only: a 200 pt floor made short labels eat
                // a form row so fields ran off the right edge (gui_taborder).
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let fitting: NSSize = unsafe { msg_send![entry.view, fittingSize] };
                (
                    (fitting.width.ceil() as i32).max(1),
                    default_h.max(fitting.height.ceil() as i32),
                )
            }
            WidgetKind::Button => {
                // A push button is as wide as its title plus the bezel, like
                // the Win32 and GTK buttons, with a small floor so one-word
                // buttons ("OK", "Exit") keep a clickable size. Icon-only and
                // empty buttons stay compact instead of inflating to the
                // labeled-button floor (#116).
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let (fitting, has_title, has_image) = unsafe {
                    let fitting: NSSize = msg_send![entry.view, fittingSize];
                    let title: id = msg_send![entry.view, title];
                    let title_len: u64 = if title != nil {
                        msg_send![title, length]
                    } else {
                        0
                    };
                    let image: id = msg_send![entry.view, image];
                    (fitting, title_len > 0, image != nil)
                };
                let min_w = if has_title {
                    BUTTON_MIN_WIDTH
                } else if has_image {
                    32
                } else {
                    24
                };
                (
                    min_w.max(fitting.width.ceil() as i32),
                    default_h.max(fitting.height.ceil() as i32),
                )
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog | WidgetKind::FontDialog | WidgetKind::FileChooserDialog => {
                // These kinds are the trigger buttons in a form or toolbar,
                // not the dialog itself. The 220x36 default made
                // "Pick background color…" taller than "Apply Text" and
                // pushed action rows past the field column.
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let fitting: NSSize = unsafe { msg_send![entry.view, fittingSize] };
                let button_h = default_size(WidgetKind::Button).1;
                (
                    BUTTON_MIN_WIDTH.max(fitting.width.ceil() as i32),
                    button_h.max(fitting.height.ceil() as i32),
                )
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox | WidgetKind::RadioButton => {
                // Fitting width only: a 140 pt floor made short checkboxes and
                // radios ("Grid", "Snap", "A", "B") eat row space (#111).
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                let fitting: NSSize = unsafe { msg_send![entry.view, fittingSize] };
                (
                    (fitting.width.ceil() as i32).max(1),
                    default_h.max(fitting.height.ceil() as i32),
                )
            }
            _ => (default_w, default_h),
        }
    }

    /// Lays out `parent`'s flow children inside its current box and
    /// re-applies every child frame (anchored children keep theirs).
    /// Returns `true` if a wrapping container's cross-axis extent changed.
    fn reflow_children(&mut self, parent: WidgetId) -> bool {
        let Some(available) = self.flow_available(parent) else {
            return false;
        };
        let children = self.flow_children(parent);
        let wrap = self
            .container_wraps
            .get(&parent)
            .copied()
            .unwrap_or(ContainerWrap::NoWrap);
        let params = self.flow_params(parent);
        let (placements, content_size) =
            plan_flow_with_wrap(&children, params, wrap, Some(available));
        for (child, frame) in placements {
            if let Some(entry) = self.widgets.get_mut(&child) {
                entry.frame = frame;
            }
        }
        // An anchored child keeps its pinned origin but still lays out
        // at least its `set_min_size` floor, like the Win32 plan. A zero floor
        // leaves the recorded frame untouched, so the previous behavior is
        // preserved bit-for-bit when no minimum is set.
        for child in children.iter().filter(|child| child.anchored.is_some()) {
            if let Some(entry) = self.widgets.get_mut(&child.id) {
                entry.frame.width = entry.frame.width.max(child.min_width).max(1);
                entry.frame.height = entry.frame.height.max(child.min_height).max(1);
            }
        }
        for child in &children {
            self.apply_frame_inner(child.id, false);
        }
        if self.update_scroll_document_size(parent) {
            if let Some(new_available) = self.flow_available(parent) {
                if new_available != available {
                    let (replacements, _) =
                        plan_flow_with_wrap(&children, params, wrap, Some(new_available));
                    for (child, frame) in replacements {
                        if let Some(entry) = self.widgets.get_mut(&child) {
                            entry.frame = frame;
                        }
                    }
                    for child in &children {
                        self.apply_frame_inner(child.id, false);
                    }
                    let _ = self.update_scroll_document_size(parent);
                }
            }
            // Unflipped `NSView` documents measure child `origin.y` from the
            // bottom edge of `documentView`, so growing or shrinking the
            // document shifts every child's flipped coordinate.
            for child in &children {
                self.apply_frame_inner(child.id, false);
            }
        }
        let mut wrapped_cross_changed = false;
        let can_resize_wrap_cross =
            matches!(wrap, ContainerWrap::Wrap | ContainerWrap::WrapReverse)
                && !self.explicit_sizes.contains_key(&parent)
                && !self.layout_managed.contains(&parent)
                && self
                    .widgets
                    .get(&parent)
                    .is_some_and(|e| e.kind != WidgetKind::Window && e.scroll_view.is_none());
        if can_resize_wrap_cross {
            let floor = self.min_sizes.get(&parent).copied().unwrap_or((0, 0));
            if let Some(entry) = self.widgets.get_mut(&parent) {
                if params.horizontal {
                    let target_h = content_size.1.max(floor.1).max(1);
                    if entry.frame.height != target_h {
                        entry.frame.height = target_h;
                        wrapped_cross_changed = true;
                    }
                } else {
                    let target_w = content_size.0.max(floor.0).max(1);
                    if entry.frame.width != target_w {
                        entry.frame.width = target_w;
                        wrapped_cross_changed = true;
                    }
                }
            }
            if wrapped_cross_changed {
                self.apply_frame_inner(parent, false);
            }
        }
        wrapped_cross_changed
    }

    /// Synchronizes an `NSSplitView` divider with its first visible pane's
    /// extent after both pane frames are applied.
    #[cfg(feature = "widgets-containers")]
    fn sync_split_divider(&self, split_id: WidgetId) {
        let Some(split_entry) = self.widgets.get(&split_id) else {
            return;
        };
        if split_entry.kind != WidgetKind::SplitPane {
            return;
        }
        let children = self.flow_children(split_id);
        if children.len() != 2 {
            return;
        }
        let Some(first_entry) = self.widgets.get(&children[0].id) else {
            return;
        };
        let split_view = split_entry.view;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let is_vertical: BOOL = msg_send![split_view, isVertical];
            let divider_pos = if is_vertical == YES {
                first_entry.frame.width as f64
            } else {
                first_entry.frame.height as f64
            };
            if divider_pos > 0.0 {
                let _: () = msg_send![
                    split_view,
                    setPosition: divider_pos,
                    ofDividerAtIndex: 0_isize
                ];
            }
        }
    }

    /// Sizes a split pane's two panes from its ratio: `NSSplitView`
    /// only moves its divider, so without this each pane kept its creation
    /// frame and a large pane spilled outside the split. Anchored panes and
    /// other child counts keep their own frames; a lone pane fills the split.
    #[cfg(feature = "widgets-containers")]
    fn reflow_split(&mut self, split_id: WidgetId) {
        let Some((width, height)) = self.flow_available(split_id) else {
            return;
        };
        let Some(entry) = self.widgets.get(&split_id) else {
            return;
        };
        let split_view = entry.view;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let (side_by_side, divider): (BOOL, f64) = unsafe {
            (
                msg_send![split_view, isVertical],
                msg_send![split_view, dividerThickness],
            )
        };
        let side_by_side = side_by_side == YES;
        // The split owns its pane frames (GTK `Paned` parity): explicit or
        // layout-root geometry on a pane never overrides the ratio.
        let children = self.flow_children(split_id);
        let frames: Vec<Frame> = match children.len() {
            1 => vec![Frame {
                x: 0,
                y: 0,
                width,
                height,
            }],
            2 => {
                let extent = if side_by_side { width } else { height };
                let ratio = self.split_ratios.get(&split_id).copied().unwrap_or(50);
                let min_first = if side_by_side {
                    children[0].min_width
                } else {
                    children[0].min_height
                };
                let min_second = if side_by_side {
                    children[1].min_width
                } else {
                    children[1].min_height
                };
                let (first, second) = plan_split_with_mins(
                    extent,
                    divider.round() as i32,
                    ratio,
                    min_first,
                    min_second,
                );
                let offset = extent - second;
                if side_by_side {
                    vec![
                        Frame {
                            x: 0,
                            y: 0,
                            width: first,
                            height,
                        },
                        Frame {
                            x: offset,
                            y: 0,
                            width: second,
                            height,
                        },
                    ]
                } else {
                    vec![
                        Frame {
                            x: 0,
                            y: 0,
                            width,
                            height: first,
                        },
                        Frame {
                            x: 0,
                            y: offset,
                            width,
                            height: second,
                        },
                    ]
                }
            }
            _ => return,
        };
        for (child, frame) in children.iter().zip(frames.iter().copied()) {
            if let Some(entry) = self.widgets.get_mut(&child.id) {
                entry.frame = frame;
            }
            self.apply_frame_with_split_sync(child.id, false, false);
        }
        // Keep NSSplitView's divider in sync with the frames we just assigned
        // after both panes are positioned in flipped split coordinates (M4).
        self.sync_split_divider(split_id);
    }

    fn is_tab_page(&self, widget_id: WidgetId) -> bool {
        #[cfg(feature = "widgets-containers")]
        {
            self.widgets
                .get(&widget_id)
                .and_then(|entry| entry.parent)
                .and_then(|parent| self.widgets.get(&parent))
                .is_some_and(|parent| parent.kind == WidgetKind::Tabs)
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = widget_id;
            false
        }
    }

    fn enclosing_tab_page(&self, widget_id: WidgetId) -> Option<WidgetId> {
        #[cfg(feature = "widgets-containers")]
        {
            let mut current = widget_id;
            while let Some(entry) = self.widgets.get(&current) {
                let parent = entry.parent?;
                if self
                    .widgets
                    .get(&parent)
                    .is_some_and(|pe| pe.kind == WidgetKind::Tabs)
                {
                    return Some(current);
                }
                current = parent;
            }
            None
        }
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = widget_id;
            None
        }
    }

    /// Fits children inside a `Tabs` page container so neither `compute_layout`
    /// (which solves against the outer `Tabs` box rather than `NSTabView`'s
    /// inset `contentRect`) nor `min_size` floors overflow the tab border.
    fn fit_tab_page_subtree(&mut self, container_id: WidgetId) {
        let Some(kind) = self.widgets.get(&container_id).map(|e| e.kind) else {
            return;
        };
        if !is_flow_parent(kind) {
            return;
        }
        let Some((avail_w, avail_h)) = self.flow_available(container_id) else {
            return;
        };
        let params = self.flow_params(container_id);
        let children = self.flow_children(container_id);
        if children.is_empty() {
            return;
        }
        let any_layout_managed = children.iter().any(|c| self.layout_managed.contains(&c.id));
        if !any_layout_managed {
            self.reflow_children(container_id);
        }

        let padding = params.padding.max(0);
        let top = padding + params.top_inset.max(0);
        let inner_w = (avail_w - 2 * padding).max(1);
        let max_right = avail_w - padding;
        let max_bottom = avail_h - padding;

        let mut frames: Vec<(WidgetId, WidgetKind, Frame, i32, i32)> = children
            .iter()
            .filter_map(|c| {
                let entry = self.widgets.get(&c.id)?;
                Some((c.id, entry.kind, entry.frame, c.min_width, c.min_height))
            })
            .collect();
        if frames.is_empty() {
            return;
        }

        let shrink_axis = |items: &mut Vec<(WidgetId, WidgetKind, Frame, i32, i32)>,
                           horizontal: bool,
                           mut overflow: i32| {
            let floor_for = |kind: WidgetKind, extent: i32, min_extent: i32, strict: bool| -> i32 {
                if !strict {
                    return 1.min(extent);
                }
                if horizontal {
                    if kind == WidgetKind::Button {
                        extent
                    } else {
                        min_extent.max(40).min(extent)
                    }
                } else if is_fixed_height_center_kind(kind) || kind == WidgetKind::Button {
                    extent
                } else {
                    min_extent.max(default_size(kind).1.min(extent)).min(extent)
                }
            };
            for strict in [true, false] {
                if overflow <= 0 {
                    break;
                }
                let total_slack: i64 = items
                    .iter()
                    .map(|(_, k, f, mw, mh)| {
                        let extent = if horizontal { f.width } else { f.height };
                        let min_ext = if horizontal { *mw } else { *mh };
                        i64::from((extent - floor_for(*k, extent, min_ext, strict)).max(0))
                    })
                    .sum();
                if total_slack <= 0 {
                    continue;
                }
                let initial_overflow = overflow;
                for (_, k, f, mw, mh) in items.iter_mut() {
                    if overflow <= 0 {
                        break;
                    }
                    let extent = if horizontal { f.width } else { f.height };
                    let min_ext = if horizontal { *mw } else { *mh };
                    let floor = floor_for(*k, extent, min_ext, strict);
                    let slack = (extent - floor).max(0);
                    if slack <= 0 {
                        continue;
                    }
                    let share =
                        ((i64::from(initial_overflow) * i64::from(slack)) / total_slack) as i32;
                    let take = share.min(slack).min(overflow).max(0);
                    if horizontal {
                        f.width -= take;
                    } else {
                        f.height -= take;
                    }
                    overflow -= take;
                }
                while overflow > 0 {
                    let mut reduced = false;
                    for (_, k, f, mw, mh) in items.iter_mut() {
                        if overflow <= 0 {
                            break;
                        }
                        let extent = if horizontal { f.width } else { f.height };
                        let min_ext = if horizontal { *mw } else { *mh };
                        let floor = floor_for(*k, extent, min_ext, strict);
                        if extent > floor {
                            if horizontal {
                                f.width -= 1;
                            } else {
                                f.height -= 1;
                            }
                            overflow -= 1;
                            reduced = true;
                        }
                    }
                    if !reduced {
                        break;
                    }
                }
            }
        };

        if params.horizontal {
            // Clamp cross-axis heights if not horizontally/vertically scrolling.
            if params.shrink {
                for (_, _, frame, _, _) in &mut frames {
                    let allowed_h = (max_bottom - frame.y).max(1);
                    if frame.height > allowed_h {
                        frame.height = allowed_h;
                    }
                }
            }
            let gap = params.gap.max(0);
            let current_right = frames
                .iter()
                .map(|(_, _, f, _, _)| f.x + f.width)
                .max()
                .unwrap_or(0);
            if current_right > max_right {
                let total_gaps = gap * (frames.len() as i32 - 1).max(0);
                let total_widths: i32 = frames.iter().map(|(_, _, f, _, _)| f.width.max(1)).sum();
                let overflow = (total_widths + total_gaps) - inner_w;
                if overflow > 0 {
                    shrink_axis(&mut frames, true, overflow);
                }
                let mut cursor = padding;
                for (id, _, f, _, _) in &mut frames {
                    if !self.explicit_positions.contains(id) {
                        f.x = cursor;
                    }
                    cursor += f.width + gap;
                }
            }
        } else {
            for (id, _, f, _, _) in &mut frames {
                if !self.explicit_positions.contains(id) {
                    f.x = padding;
                }
                let allowed_w = (max_right - f.x).max(1);
                if f.width > allowed_w {
                    f.width = allowed_w;
                }
            }
            if params.shrink {
                let gap = params.gap.max(0);
                let current_bottom = frames
                    .iter()
                    .map(|(_, _, f, _, _)| f.y + f.height)
                    .max()
                    .unwrap_or(0);
                if current_bottom > max_bottom {
                    let inner_h = (max_bottom - top).max(1);
                    let total_gaps = gap * (frames.len() as i32 - 1).max(0);
                    let total_heights: i32 =
                        frames.iter().map(|(_, _, f, _, _)| f.height.max(1)).sum();
                    let overflow = (total_heights + total_gaps) - inner_h;
                    if overflow > 0 {
                        shrink_axis(&mut frames, false, overflow);
                    }
                    let mut cursor = top;
                    for (id, _, f, _, _) in &mut frames {
                        if !self.explicit_positions.contains(id) {
                            f.y = cursor;
                        }
                        cursor += f.height + gap;
                    }
                }
            }
        }

        for (id, _, f, _, _) in &frames {
            if let Some(entry) = self.widgets.get_mut(id) {
                entry.frame = *f;
            }
            self.apply_frame_with_split_sync(*id, false, false);
        }
        for (id, kind, _, _, _) in frames {
            if is_flow_parent(kind) {
                self.fit_tab_page_subtree(id);
            }
        }
    }

    fn reflow_tree(&mut self, widget_id: WidgetId) {
        let Some(kind) = self.widgets.get(&widget_id).map(|entry| entry.kind) else {
            return;
        };
        if self.is_tab_page(widget_id) {
            self.apply_frame_with_split_sync(widget_id, false, false);
            return;
        }
        let is_scroll_container = self
            .widgets
            .get(&widget_id)
            .is_some_and(|e| e.scroll_view.is_some() && (e.scroll_vertical || e.scroll_horizontal));
        if self.layout_managed.contains(&widget_id) && !is_scroll_container {
            self.apply_frame_with_split_sync(widget_id, false, true);
        } else if is_flow_parent(kind) {
            let wrapped_cross_changed = self.reflow_children(widget_id);
            if wrapped_cross_changed {
                if let Some(parent_id) = self.widgets.get(&widget_id).and_then(|e| e.parent) {
                    if !self.layout_managed.contains(&parent_id)
                        && self
                            .widgets
                            .get(&parent_id)
                            .is_some_and(|e| is_flow_parent(e.kind))
                    {
                        let _ = self.reflow_children(parent_id);
                    }
                }
            }
        } else {
            #[cfg(feature = "widgets-containers")]
            if kind == WidgetKind::SplitPane {
                self.reflow_split(widget_id);
            }
        }
        let children = self
            .child_order
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        for child in children {
            self.reflow_tree(child);
        }
    }

    /// Re-runs the automatic flow from the top-level ancestor of `widget_id`
    /// (attach, explicit geometry, visibility, container settings, and
    /// window resizes all change sibling/ancestor geometry).
    fn reflow_from(&mut self, widget_id: WidgetId) {
        let mut root = widget_id;
        while let Some(parent) = self.widgets.get(&root).and_then(|entry| entry.parent) {
            root = parent;
        }
        self.reflow_tree(root);
    }

    /// Reflows only the immediate flow parent after a non-layout-managed
    /// `Label`/`Button` changes text, escalating to `reflow_from` only if a
    /// wrapping container's cross-axis extent changed or the parent is a
    /// split pane.
    fn reflow_leaf_text(&mut self, widget_id: WidgetId) {
        let Some(parent_id) = self.widgets.get(&widget_id).and_then(|entry| entry.parent) else {
            return;
        };
        let Some(parent_kind) = self.widgets.get(&parent_id).map(|entry| entry.kind) else {
            return;
        };
        if is_flow_parent(parent_kind) && !self.layout_managed.contains(&parent_id) {
            let wrapped_cross_changed = self.reflow_children(parent_id);
            if wrapped_cross_changed {
                self.reflow_from(parent_id);
            }
        } else {
            #[cfg(feature = "widgets-containers")]
            if parent_kind == WidgetKind::SplitPane {
                self.reflow_from(parent_id);
            }
        }
    }

    fn update_scroll_document_size(&self, widget_id: WidgetId) -> bool {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return false;
        };
        let Some(scroll_view) = entry.scroll_view else {
            return false;
        };
        let child_frames: Vec<Frame> = self
            .child_order
            .get(&widget_id)
            .map(|order| {
                order
                    .iter()
                    .filter_map(|child_id| self.widgets.get(child_id).map(|child| child.frame))
                    .collect()
            })
            .unwrap_or_default();
        let (width, height) = scroll_document_size(
            entry.frame,
            &child_frames,
            entry.scroll_vertical,
            entry.scroll_horizontal,
        );
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let current_frame: NSRect = msg_send![entry.view, frame];
            let changed = (current_frame.size.width - width as f64).abs() > 0.5
                || (current_frame.size.height - height as f64).abs() > 0.5;
            let _: () = msg_send![
                entry.view,
                setFrame: NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(width as f64, height as f64),
                )
            ];
            let _: () = msg_send![scroll_view, tile];
            let clip_view: id = msg_send![scroll_view, contentView];
            let bounds: NSRect = msg_send![clip_view, bounds];
            let max_x = (width as f64 - bounds.size.width).max(0.0);
            let max_y = (height as f64 - bounds.size.height).max(0.0);
            let is_flipped: BOOL = msg_send![entry.view, isFlipped];
            let target_y = if is_flipped == YES { 0.0 } else { max_y };
            let point = NSPoint::new(bounds.origin.x.clamp(0.0, max_x), target_y);
            let _: () = msg_send![clip_view, scrollToPoint: point];
            let _: () = msg_send![scroll_view, reflectScrolledClipView: clip_view];
            changed
        }
    }

    fn scroll_container_to_top(&self, widget_id: WidgetId) {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return;
        };
        let Some(scroll_view) = entry.scroll_view else {
            return;
        };
        if !entry.scroll_vertical {
            return;
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let clip_view: id = msg_send![scroll_view, contentView];
            let bounds: NSRect = msg_send![clip_view, bounds];
            let document_frame: NSRect = msg_send![entry.view, frame];
            let is_flipped: BOOL = msg_send![entry.view, isFlipped];
            let top = if is_flipped == YES {
                0.0
            } else {
                (document_frame.size.height - bounds.size.height).max(0.0)
            };
            let _: () = msg_send![
                clip_view,
                scrollToPoint: NSPoint::new(bounds.origin.x, top)
            ];
            let _: () = msg_send![scroll_view, reflectScrolledClipView: clip_view];
        }
    }

    /// Applies the stored top-left frame to the native view, flipping Y for
    /// unflipped AppKit superviews (`isFlipped == NO`) and keeping top-left Y
    /// directly inside flipped superviews such as `NSSplitView` (`isFlipped == YES`).
    fn apply_frame(&mut self, widget_id: WidgetId) {
        self.apply_frame_with_split_sync(widget_id, true, true);
    }

    fn apply_frame_inner(&mut self, widget_id: WidgetId, refresh_scroll_parent: bool) {
        self.apply_frame_with_split_sync(widget_id, refresh_scroll_parent, true);
    }

    fn apply_frame_with_split_sync(
        &mut self,
        widget_id: WidgetId,
        refresh_scroll_parent: bool,
        sync_split_parent: bool,
    ) {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return;
        };
        let (view, kind, frame, parent) =
            (entry.outer_view(), entry.kind, entry.frame, entry.parent);
        let size = NSSize::new(frame.width as f64, frame.height as f64);
        let is_tab_page = self.is_tab_page(widget_id);

        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if kind == WidgetKind::Window {
                WINDOW_LAST_SIZES.with(|sizes| {
                    sizes
                        .borrow_mut()
                        .insert(widget_id.0, (frame.width, frame.height));
                });
                discard_bridged_window_resizes(widget_id);
                let content_view: id = msg_send![view, contentView];
                let current_size: NSSize = if content_view != nil {
                    let bounds: NSRect = msg_send![content_view, frame];
                    bounds.size
                } else {
                    NSSize::new(0.0, 0.0)
                };
                if (current_size.width - size.width).abs() > 0.5
                    || (current_size.height - size.height).abs() > 0.5
                {
                    let _: () = msg_send![view, setContentSize: size];
                }
                let current_win_frame: NSRect = msg_send![view, frame];
                if (current_win_frame.origin.x - frame.x as f64).abs() > 0.5
                    || (current_win_frame.origin.y - frame.y as f64).abs() > 0.5
                {
                    let _: () =
                        msg_send![view, setFrameOrigin: NSPoint::new(frame.x as f64, frame.y as f64)];
                }
            } else {
                if is_tab_page {
                    let parent_view = self.widgets.get(&parent.unwrap()).unwrap().view;
                    let content_rect: NSRect = msg_send![parent_view, contentRect];
                    let _: () = msg_send![view, setFrame: content_rect];
                    if let Some(entry_mut) = self.widgets.get_mut(&widget_id) {
                        entry_mut.frame.x = content_rect.origin.x.round() as i32;
                        entry_mut.frame.y = content_rect.origin.y.round() as i32;
                        entry_mut.frame.width = (content_rect.size.width.round() as i32).max(1);
                        entry_mut.frame.height = (content_rect.size.height.round() as i32).max(1);
                    }
                } else {
                    // A text-field `NSDatePicker` draws a fixed-height bezel
                    // pinned to the bottom of whatever frame it gets, so a
                    // picker stretched by flex-grow showed an empty band above
                    // the field. Keep its native height and center it in the
                    // slot the layout gave it.
                    let (size, center_inset) = fixed_height_fit(view, kind, size);
                    let current_frame: NSRect = msg_send![view, frame];
                    let size_changed = (current_frame.size.width - size.width).abs() > 0.5
                        || (current_frame.size.height - size.height).abs() > 0.5;
                    if size_changed {
                        let _: () = msg_send![view, setFrameSize: size];
                        if kind == WidgetKind::Button {
                            apply_list_row_button_bezel(view, size);
                        }
                    }
                    let origin = match parent {
                        Some(parent_id) => {
                            let parent_kind = self.widgets.get(&parent_id).map(|e| e.kind);
                            let top_offset = {
                                #[cfg(feature = "widgets-containers")]
                                {
                                    if parent_kind == Some(WidgetKind::GroupBox)
                                        && self.layout_managed.contains(&widget_id)
                                    {
                                        GROUPBOX_TITLE_INSET
                                    } else {
                                        0
                                    }
                                }
                                #[cfg(not(feature = "widgets-containers"))]
                                {
                                    0
                                }
                            };
                            match self.parent_coord_space(parent_id) {
                                Some((_, true)) => {
                                    NSPoint::new(frame.x as f64, (frame.y + top_offset) as f64)
                                }
                                Some((parent_height, false)) => NSPoint::new(
                                    frame.x as f64,
                                    parent_height
                                        - (frame.y + top_offset) as f64
                                        - frame.height as f64,
                                ),
                                None => NSPoint::new(frame.x as f64, (frame.y + top_offset) as f64),
                            }
                        }
                        None => NSPoint::new(frame.x as f64, frame.y as f64),
                    };
                    let origin = NSPoint::new(origin.x, origin.y + center_inset);
                    if (current_frame.origin.x - origin.x).abs() > 0.5
                        || (current_frame.origin.y - origin.y).abs() > 0.5
                    {
                        let _: () = msg_send![view, setFrameOrigin: origin];
                    }
                    #[cfg(feature = "widgets-canvas")]
                    if matches!(kind, WidgetKind::MetalCanvas | WidgetKind::GpuCanvas) {
                        let layer: id = msg_send![view, layer];
                        if layer != nil {
                            let window: id = msg_send![view, window];
                            let scale: f64 = if window != nil {
                                let s: f64 = msg_send![window, backingScaleFactor];
                                if s > 0.0 {
                                    s
                                } else {
                                    1.0
                                }
                            } else {
                                1.0
                            };
                            let _: () = msg_send![layer, setContentsScale: scale];
                            let drawable_size = NSSize::new(
                                frame.width as f64 * scale,
                                frame.height as f64 * scale,
                            );
                            let _: () = msg_send![layer, setDrawableSize: drawable_size];
                        }
                    }
                }
            }
        }

        self.update_scroll_document_size(widget_id);
        let children: Vec<WidgetId> = self
            .child_order
            .get(&widget_id)
            .cloned()
            .unwrap_or_default();
        for child_id in &children {
            self.apply_frame_with_split_sync(*child_id, false, false);
        }
        if is_tab_page {
            self.fit_tab_page_subtree(widget_id);
        }
        #[cfg(feature = "widgets-containers")]
        if sync_split_parent {
            if let Some(parent_id) = parent {
                if let Some(parent_entry) = self.widgets.get(&parent_id) {
                    if parent_entry.kind == WidgetKind::SplitPane {
                        // Sync after either pane updates so a later second-pane
                        // layout write never leaves AppKit without the 9pt
                        // `NSSplitView` divider offset.
                        self.sync_split_divider(parent_id);
                    }
                }
            }
        }
        if refresh_scroll_parent {
            if let Some(parent_id) = parent {
                if self
                    .widgets
                    .get(&parent_id)
                    .is_some_and(|parent| parent.scroll_view.is_some())
                {
                    self.update_scroll_document_size(parent_id);
                    let siblings: Vec<WidgetId> = self
                        .child_order
                        .get(&parent_id)
                        .cloned()
                        .unwrap_or_default();
                    for sibling_id in siblings {
                        self.apply_frame_with_split_sync(sibling_id, false, false);
                    }
                }
            }
        }
    }

    fn attach_view(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let (parent_kind, parent_view) = {
            let entry = self.native(parent)?;
            let kind = entry.kind;
            let view = if kind == WidgetKind::Window {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                unsafe { msg_send![entry.view, contentView] }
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

        if self.kind_of(child)? == WidgetKind::Toolbar {
            // `NSToolbar` is window-owned: attach it through the host window
            // and keep the placeholder view out of the view tree.
            // A toolbar whose window does not exist yet is attached on
            // `show`. A toolbar inside a plain container relies on the
            // container already sitting in a window; otherwise `show`
            // attaches it through the ancestor chain.
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            let window: id = unsafe { msg_send![parent_view, window] };
            if window != nil {
                self.attach_toolbar_to_window(child, window);
            }
            if let Some(entry) = self.widgets.get_mut(&child) {
                entry.parent = Some(parent);
            }
            return Ok(());
        }

        let child_entry = self.native(child)?;
        let child_view = child_entry.outer_view();
        let is_tabs = {
            #[cfg(feature = "widgets-containers")]
            {
                parent_kind == WidgetKind::Tabs
            }
            #[cfg(not(feature = "widgets-containers"))]
            {
                false
            }
        };
        #[cfg(feature = "widgets-containers")]
        let pending_tab_labels = self.tab_items.get(&parent).cloned();
        #[cfg(feature = "widgets-containers")]
        let pending_tab_selection = self.pending_tab_selections.get(&parent).copied();
        #[cfg_attr(not(feature = "widgets-containers"), allow(unused_mut))]
        let mut applied_pending_selection = false;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if is_tabs {
                #[cfg(feature = "widgets-containers")]
                {
                    // Children of a tab view become pages: the tab item owns the
                    // child view, so it must not also be added as a plain subview.
                    let page_count: i64 = msg_send![parent_view, numberOfTabViewItems];
                    let page_index = page_count.max(0) as usize;
                    let fallback = format!("Tab {}", page_index + 1);
                    let label = pending_tab_labels
                        .as_ref()
                        .and_then(|labels| labels.get(page_index))
                        .map(String::as_str)
                        .unwrap_or(&fallback);
                    let title = make_nsstring(label);
                    let item: id = msg_send![class!(NSTabViewItem), alloc];
                    let item: id = msg_send![item, initWithIdentifier: nil];
                    let _: () = msg_send![item, setLabel: title];
                    let _: () = msg_send![item, setView: child_view];
                    release_object(title);
                    let _: () = msg_send![parent_view, addTabViewItem: item];
                    release_object(item);
                    if pending_tab_selection == Some(page_index) {
                        let _: () =
                            msg_send![parent_view, selectTabViewItemAtIndex: page_index as i64];
                        applied_pending_selection = true;
                    }
                }
            } else {
                let _: () = msg_send![parent_view, addSubview: child_view];
            }
        }
        if applied_pending_selection {
            self.pending_tab_selections.remove(&parent);
        }

        if let Some(entry) = self.widgets.get_mut(&child) {
            entry.parent = Some(parent);
        }
        let order = self.child_order.entry(parent).or_default();
        if !order.contains(&child) {
            order.push(child);
        }
        self.apply_frame_with_split_sync(child, true, false);
        self.reflow_from(child);
        Ok(())
    }

    /// Attaches a `Toolbar` widget's native toolbar to a window;
    /// repeated calls are no-ops.
    fn attach_toolbar_to_window(&mut self, widget_id: WidgetId, window: id) {
        let already_attached = self
            .toolbars
            .get(&widget_id)
            .is_some_and(|entry| entry.attached_to == Some(window));
        if already_attached {
            return;
        }
        let window_record = self
            .widgets
            .iter()
            .find(|(_, entry)| entry.kind == WidgetKind::Window && entry.view == window)
            .map(|(id, entry)| (*id, entry.frame));
        let Some(entry) = self.toolbars.get_mut(&widget_id) else {
            return;
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // Configure expanded toolbar style before attaching so AppKit does
            // not transition Unified -> Expanded mid-attach and mutate
            // `contentView` bounds or emit spurious `WindowResized` events.
            let style_sel = sel!(setToolbarStyle:);
            let responds_style: bool = msg_send![window, respondsToSelector: style_sel];
            if responds_style {
                let _: () = msg_send![
                    window,
                    setToolbarStyle: NS_WINDOW_TOOLBAR_STYLE_EXPANDED
                ];
            }
            let _: () = msg_send![window, setToolbar: entry.toolbar];
            if responds_style {
                let _: () = msg_send![
                    window,
                    setToolbarStyle: NS_WINDOW_TOOLBAR_STYLE_EXPANDED
                ];
            }
            let layout_sel = sel!(layoutIfNeeded);
            let responds_layout: bool = msg_send![window, respondsToSelector: layout_sel];
            if responds_layout {
                let _: () = msg_send![window, layoutIfNeeded];
            }
            if let Some((window_id, frame)) = window_record {
                let target_size = NSSize::new(frame.width as f64, frame.height as f64);
                let content_view: id = msg_send![window, contentView];
                let current_size: NSSize = if content_view != nil {
                    let bounds: NSRect = msg_send![content_view, frame];
                    bounds.size
                } else {
                    NSSize::new(0.0, 0.0)
                };
                WINDOW_LAST_SIZES.with(|sizes| {
                    sizes
                        .borrow_mut()
                        .insert(window_id.0, (frame.width, frame.height));
                });
                if (current_size.width - target_size.width).abs() > 0.5
                    || (current_size.height - target_size.height).abs() > 0.5
                {
                    let _: () = msg_send![window, setContentSize: target_size];
                    if responds_layout {
                        let _: () = msg_send![window, layoutIfNeeded];
                    }
                }
                discard_bridged_window_resizes(window_id);
            }
        }
        entry.attached_to = Some(window);
        if let Some((window_id, _)) = window_record {
            self.events.retain(|event| {
                !matches!(event, UiEvent::WindowResized { widget_id, .. } if *widget_id == window_id)
            });
        }
    }

    /// Attaches every `Toolbar` widget descending from the window;
    /// covers toolbars whose container parent only entered the window later.
    fn attach_window_toolbars(&mut self, window_id: WidgetId, window: id) {
        let pending: Vec<WidgetId> = self
            .toolbars
            .keys()
            .copied()
            .filter(|id| self.ancestor_chain_contains(*id, window_id))
            .collect();
        for id in pending {
            self.attach_toolbar_to_window(id, window);
        }
    }

    /// Whether `widget_id`'s parent chain reaches `ancestor`.
    fn ancestor_chain_contains(&self, widget_id: WidgetId, ancestor: WidgetId) -> bool {
        let mut current = self.widgets.get(&widget_id).and_then(|entry| entry.parent);
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            current = self.widgets.get(&parent).and_then(|entry| entry.parent);
        }
        false
    }

    /// Creates the `NSToolbar`, its delegate, and the retained action target
    /// for a `Toolbar` widget.
    fn create_toolbar(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let identifier = make_nsstring(&format!("native_gui.toolbar.{}", widget_id.0));
            let toolbar: id = msg_send![class!(NSToolbar), alloc];
            let toolbar: id = msg_send![toolbar, initWithIdentifier: identifier];
            release_object(identifier);
            if toolbar == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSToolbar could not be created".to_owned(),
                ));
            }
            // The shared model owns the row list, so user customization and
            // autosave stay off; overflow stays AppKit-owned (a reported
            // capability gap rather than an emulated one).
            let _: () = msg_send![toolbar, setAllowsUserCustomization: NO];
            let _: () = msg_send![toolbar, setAutosavesConfiguration: NO];
            let delegate = make_toolbar_delegate(widget_id);
            let _: () = msg_send![toolbar, setDelegate: delegate];
            let target = make_action_target(ACTION_KIND_TOOLBAR_TOOL, widget_id.0, 0);
            TOOLBARS.with(|map| {
                map.borrow_mut().insert(
                    widget_id.0,
                    ToolbarWiring {
                        rows: Vec::new(),
                        target,
                    },
                );
            });
            self.toolbars.insert(
                widget_id,
                ToolbarEntry {
                    toolbar,
                    delegate,
                    attached_to: None,
                },
            );
        }
        Ok(())
    }

    /// Shared application path for the declarative rows and
    /// `set_toolbar_items`.
    fn apply_toolbar_items(
        &mut self,
        widget_id: WidgetId,
        items: &[ToolbarItem],
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        if orientation == ToolbarOrientation::Vertical {
            // AppKit has no vertical toolbar: the shared contract asks for
            // the typed capability error instead of a fake rotation.
            return Err(GuiError::UnsupportedCapability(
                "toolbar_vertical".to_owned(),
            ));
        }
        let Some(entry) = self.toolbars.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        let toolbar = entry.toolbar;
        TOOLBARS.with(|map| {
            if let Some(wiring) = map.borrow_mut().get_mut(&widget_id.0) {
                wiring.rows = items.to_vec();
            }
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { rebuild_toolbar_items(widget_id, toolbar, items) };
        Ok(())
    }

    /// Pumps the AppKit event queue so the application stays responsive.
    /// Translating native events into `UiEvent`s is separate work.
    fn pump_native_events(&mut self) {
        if is_appkit_main_thread() {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                loop {
                    let distant_past: id = msg_send![class!(NSDate), distantPast];
                    let event: id = msg_send![
                        self.app,
                        nextEventMatchingMask: u64::MAX,
                        untilDate: distant_past,
                        inMode: self.run_loop_mode,
                        dequeue: true,
                    ];
                    if event == nil {
                        break;
                    }
                    let _: () = msg_send![self.app, sendEvent: event];
                }
            }
        }
        for event in drain_bridged_events() {
            if let UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } = event
            {
                let changed = if let Some(entry) = self.widgets.get_mut(&widget_id) {
                    if entry.frame.width == width && entry.frame.height == height {
                        false
                    } else {
                        entry.frame.width = width;
                        entry.frame.height = height;
                        true
                    }
                } else {
                    false
                };
                if changed {
                    self.reflow_from(widget_id);
                }
            }
            self.events.push_back(event);
        }
    }
}

impl Drop for MacosBackend {
    fn drop(&mut self) {
        ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = None);
        ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
        LAST_COCOA_DRAG_TARGET.with(|t| *t.borrow_mut() = None);
        // Tray icons are application-level services, not widgets, so the
        // widget teardown below does not reach them: remove every status item
        // from the shared status bar first (tray teardown invariant), then
        // release the objects this backend retained.
        let tray_ids: Vec<TrayIconId> = self.tray_icons.keys().copied().collect();
        for id in tray_ids {
            let _ = self.destroy_tray_icon_impl(id);
        }
        COLLECTIONS.with(|collections| {
            for (_, mut entry) in collections.borrow_mut().drain() {
                entry.release_identities();
            }
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // Uninstall the screen observers before releasing any widget
            // view (the same order as `remove()`): an observer points at its
            // window, so the notification center must never outlive the
            // window objects.
            for (_, observer) in self.screen_observers.drain() {
                uninstall_display_observer(observer);
            }
            for entry in self.widgets.values() {
                entry.detach_handlers();
            }
            for (_, entry) in self.widgets.drain() {
                if let Some(event_object) = entry.event_object {
                    release_object(event_object);
                }
                if let Some(scroll_view) = entry.scroll_view {
                    release_object(scroll_view);
                }
                entry.release_views();
                release_object(entry.view);
            }
            for (_, delegate) in self.completion_delegates.drain() {
                release_object(delegate);
            }
            for (_, toolbar) in self.toolbars.drain() {
                release_object(toolbar.delegate);
                release_object(toolbar.toolbar);
            }
            TOOLBARS.with(|map| {
                for (_, wiring) in map.borrow_mut().drain() {
                    release_object(wiring.target);
                }
            });
            for (_, target) in self.menu_item_targets.drain() {
                release_object(target);
            }
            for (_, item) in self.menu_items.drain() {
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
    let s = objc2_foundation::NSString::from_str(value);
    Retained::into_raw(s) as id
}

unsafe fn post_appkit_accessibility_notification(element: id, notification: &str) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let name = make_nsstring(notification);
        appkit_post_accessibility_notification(element, name);
        release_object(name);
    }
}

unsafe fn post_appkit_announcement(element: id, text: &str) {
    // SAFETY: This native operation uses a live object and obeys the surrounding Cocoa ABI and ownership contract.
    unsafe {
        let notification = make_nsstring("NSAccessibilityAnnouncementRequestedNotification");
        let key = make_nsstring("NSAccessibilityAnnouncementKey");
        let announcement = make_nsstring(text);
        let user_info: id =
            msg_send![class!(NSDictionary), dictionaryWithObject: announcement, forKey: key];
        if user_info != nil {
            appkit_post_accessibility_notification_with_user_info(element, notification, user_info);
        }
        release_object(announcement);
        release_object(key);
        release_object(notification);
    }
}

/// Releases an Objective-C object owned by the backend.
unsafe fn release_object(object: id) {
    if object != nil {
        // SAFETY: The object is non-nil and was retained by the backend; caller transfers ownership.
        unsafe {
            let _: () = msg_send![object, release];
        }
    }
}

/// Gives a `LinkLabel` button its link presentation: the system link
/// color, a single underline, the button's own font, and leading alignment,
/// so it reads as a hyperlink rather than a plain borderless button title.
unsafe fn apply_link_title(link: id, text: &str) {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let font: id = msg_send![link, font];
        let color: id = msg_send![class!(NSColor), linkColor];
        let underline: id = msg_send![class!(NSNumber), numberWithInteger: 1i64];
        let paragraph: id = msg_send![class!(NSMutableParagraphStyle), new];
        let _: () = msg_send![paragraph, setAlignment: 0i64]; // NSTextAlignmentLeft
        let attributes: id = msg_send![class!(NSMutableDictionary), dictionary];
        let _: () = msg_send![attributes, setObject: color, forKey: NSForegroundColorAttributeName];
        let _: () =
            msg_send![attributes, setObject: underline, forKey: NSUnderlineStyleAttributeName];
        let _: () =
            msg_send![attributes, setObject: paragraph, forKey: NSParagraphStyleAttributeName];
        if font != nil {
            let _: () = msg_send![attributes, setObject: font, forKey: NSFontAttributeName];
        }
        release_object(paragraph);
        let string = make_nsstring(text);
        let title: id = msg_send![class!(NSAttributedString), alloc];
        let title: id = msg_send![title, initWithString: string, attributes: attributes];
        release_object(string);
        let _: () = msg_send![link, setAlignment: 0i64];
        let _: () = msg_send![link, setAttributedTitle: title];
        release_object(title);
    }
}

/// Whether a `LinkLabel` button currently carries the link presentation
/// (underline attribute plus the system link color).
unsafe fn link_title_is_styled(link: id) -> bool {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let title: id = msg_send![link, attributedTitle];
        let length: u64 = if title == nil {
            0
        } else {
            msg_send![title, length]
        };
        if length == 0 {
            return false;
        }
        let attributes: id = msg_send![title, attributesAtIndex: 0u64, effectiveRange: std::ptr::null_mut::<NSRange>()];
        if attributes == nil {
            return false;
        }
        let underline: id = msg_send![attributes, objectForKey: NSUnderlineStyleAttributeName];
        let color: id = msg_send![attributes, objectForKey: NSForegroundColorAttributeName];
        let link_color: id = msg_send![class!(NSColor), linkColor];
        let underlined = underline != nil && {
            let style: i64 = msg_send![underline, integerValue];
            style != 0
        };
        let colored = color != nil && {
            let same: BOOL = msg_send![color, isEqual: link_color];
            same == YES
        };
        underlined && colored
    }
}

/// SF Symbols names for the role set (macOS 11+).
///
/// SF Symbols cover every portable role, so the native tier is complete on
/// current systems. `imageWithSystemSymbolName:accessibilityDescription:`
/// returns nil for a name the running system does not know, and resolution
/// then falls back to the pre-11 named assets below.
fn cocoa_symbol_name(role: IconRole) -> Option<&'static str> {
    match role {
        IconRole::New => Some("doc.badge.plus"),
        IconRole::Open => Some("folder"),
        IconRole::Save => Some("square.and.arrow.down"),
        IconRole::Close => Some("xmark"),
        IconRole::Delete => Some("trash"),
        IconRole::Copy => Some("doc.on.doc"),
        IconRole::Paste => Some("doc.on.clipboard"),
        IconRole::Undo => Some("arrow.uturn.backward"),
        IconRole::Redo => Some("arrow.uturn.forward"),
        IconRole::Refresh => Some("arrow.clockwise"),
        IconRole::Search => Some("magnifyingglass"),
        IconRole::Preferences => Some("gearshape"),
        IconRole::Home => Some("house"),
        IconRole::Folder => Some("folder"),
        IconRole::File => Some("doc"),
        IconRole::Information => Some("info.circle"),
        IconRole::Warning => Some("exclamationmark.triangle"),
        IconRole::Error => Some("xmark.octagon"),
        IconRole::Question => Some("questionmark.circle"),
        IconRole::Help => Some("questionmark.circle"),
        IconRole::Play => Some("play.fill"),
        IconRole::Stop => Some("stop.fill"),
        IconRole::NavigateBack => Some("chevron.backward"),
        IconRole::NavigateForward => Some("chevron.forward"),
        IconRole::NavigateUp => Some("arrow.up"),
        IconRole::Application => Some("app"),
        IconRole::FormatBold => Some("bold"),
        IconRole::FormatItalic => Some("italic"),
        IconRole::FormatStrikethrough => Some("strikethrough"),
        IconRole::FormatCode => Some("chevron.left.forwardslash.chevron.right"),
        IconRole::FormatHeading => Some("textformat.size"),
        IconRole::ListBulleted => Some("list.bullet"),
        IconRole::ListNumbered => Some("list.number"),
        IconRole::ListTask => Some("checklist"),
        IconRole::Quote => Some("quote.opening"),
        IconRole::InsertLink => Some("link"),
        IconRole::InsertImage => Some("photo"),
        IconRole::InsertTable => Some("tablecells"),
        IconRole::InsertRule => Some("divide"),
        IconRole::ThemeToggle => Some("circle.righthalf.filled"),
    }
}

/// Native `NSImageName*` stock assets: the subset of AppKit
/// system icons with rich full-color platform art. Checked before SF Symbols
/// so desktop-tier roles (folder, trash, app, caution, preferences) resolve
/// genuine OS stock icons rather than monochrome line-art glyphs.
fn cocoa_image_name(role: IconRole) -> Option<&'static str> {
    match role {
        IconRole::Application => Some("NSApplicationIcon"),
        IconRole::Folder | IconRole::Open => Some("NSFolder"),
        IconRole::File | IconRole::New => Some("NSMultipleDocuments"),
        IconRole::Information => Some("NSInfo"),
        IconRole::Warning => Some("NSCaution"),
        IconRole::Error => Some("NSError"),
        IconRole::Delete => Some("NSTrashEmpty"),
        IconRole::Preferences => Some("NSPreferencesGeneral"),
        IconRole::Home => Some("NSHomeTemplate"),
        IconRole::Refresh => Some("NSRefreshTemplate"),
        IconRole::NavigateBack => Some("NSGoLeftTemplate"),
        IconRole::NavigateForward => Some("NSGoRightTemplate"),
        IconRole::Stop => Some("NSStopProgressTemplate"),
        _ => None,
    }
}

/// True when the caller runs on the process main thread.
///
/// `+[NSStatusBar systemStatusBar]` answers from any thread, but
/// `statusItemWithLength:` instantiates the status item's backing window and
/// AppKit only allows that on the main thread: anywhere else it raises
/// `NSInternalInconsistencyException`, and an Objective-C exception unwinding
/// into Rust aborts the process. The tray install path therefore
/// checks this precondition and refuses with a typed error instead of letting
/// the process die.
fn is_appkit_main_thread() -> bool {
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let is_main: Bool = msg_send![class!(NSThread), isMainThread];
        is_main.as_bool()
    }
}

/// Availability probe for the shared status bar, the Cocoa
/// counterpart of the GTK backend's SNI-host probe.
///
/// `NATIVE_GUI_DISABLE_SYSTEM_TRAY` forces the unavailable answer so the typed
/// refusal path is reachable on a host that does have a menu bar.
fn is_status_bar_available() -> bool {
    if std::env::var("NATIVE_GUI_DISABLE_SYSTEM_TRAY").is_ok() {
        return false;
    }
    // `+[NSStatusBar systemStatusBar]` returns a live shared instance (not
    // owned by the caller, so nothing is released here) or nil.
    // SAFETY: the main thread owns AppKit; the receiver is a live class object and no ownership is transferred by this call.
    unsafe {
        let status_bar: id = msg_send![class!(NSStatusBar), systemStatusBar];
        status_bar != nil
    }
}

/// True when the buffer starts with a container signature `NSImage` decodes
/// directly, so encoded icon data is never mistaken for a raw raster.
fn tray_bytes_look_encoded(bytes: &[u8]) -> bool {
    const SIGNATURES: [&[u8]; 7] = [
        b"\x89PNG\r\n\x1a\n",
        b"II*\0",
        b"MM\0*",
        b"icns",
        b"\xff\xd8\xff",
        b"GIF8",
        b"BM",
    ];
    if SIGNATURES
        .iter()
        .any(|signature| bytes.starts_with(signature))
    {
        return true;
    }
    // ISO base media family (HEIC/AVIF): the `ftyp` box type at offset 4.
    bytes.len() >= 8 && &bytes[4..8] == b"ftyp"
}

/// Edge length of a raw straight-alpha RGBA raster (the shared `StockIcon`
/// memory layout, which the tray contract names for tray icons), or `None`
/// when the buffer is not exactly one square raster.
fn tray_rgba_side(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let pixels = (bytes.len() / 4) as u32;
    let side = (pixels as f64).sqrt().round() as u32;
    (side > 0 && side <= TRAY_ICON_MAX_SIDE && side * side == pixels).then_some(side)
}

/// Builds the `NSImage` for one tray icon and returns it
/// with a `+1` retain count for the caller to own.
///
/// The shared spec carries bytes without dimensions, so the two documented
/// encodings are resolved in a fixed order: a recognised container signature
/// decodes through `NSImage`, any other buffer is read as a square
/// straight-alpha RGBA raster, and a buffer that fits neither shape is
/// refused with a typed error instead of being shown as a wrong icon. A spec
/// without bytes falls back to the application icon, so the status item is
/// never invisible.
unsafe fn tray_icon_image(icon_bytes: Option<&[u8]>) -> GuiResult<id> {
    // `bytes` outlives every call; `alloc`/`init...` returns a `+1` object the
    // caller owns (the image is returned, every other `+1` object is released
    // here), and the `NSImage`/`NSBitmapImageRep` selectors keep their 64-bit
    // ABI.
    // SAFETY: main-thread AppKit only; `bytes` is borrowed for the call and each +1 object is either released here or handed to the caller.
    unsafe {
        let Some(bytes) = icon_bytes else {
            let fallback: id = msg_send![NSApp(), applicationIconImage];
            if fallback == nil {
                return Ok(nil);
            }
            let retained: id = msg_send![fallback, retain];
            return Ok(retained);
        };

        if tray_bytes_look_encoded(bytes) {
            let uninit: id = msg_send![class!(NSData), alloc];
            let data: id = msg_send![
                uninit,
                initWithBytes: bytes.as_ptr(),
                length: bytes.len()
            ];
            if data == nil {
                return Err(GuiError::Backend(
                    "macOS backend: tray icon bytes could not be wrapped in NSData".to_owned(),
                ));
            }
            let uninit: id = msg_send![class!(NSImage), alloc];
            let image: id = msg_send![uninit, initWithData: data];
            release_object(data);
            if image == nil {
                return Err(GuiError::Backend(
                    "macOS backend: tray icon image data could not be decoded".to_owned(),
                ));
            }
            return Ok(image);
        }

        let Some(side) = tray_rgba_side(bytes) else {
            return Err(GuiError::Backend(
                "macOS backend: tray icon bytes are neither a recognised encoded image nor a square RGBA raster"
                    .to_owned(),
            ));
        };

        // Canvas surfaces take the same route: AppKit bitmap reps want
        // premultiplied components, the shared contract carries straight
        // alpha (mirroring `draw_canvas_surface`).
        let extent = side as isize;
        let space = make_nsstring("NSDeviceRGBColorSpace");
        let uninit: id = msg_send![class!(NSBitmapImageRep), alloc];
        let rep: id = msg_send![
            uninit,
            initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(),
            pixelsWide: extent,
            pixelsHigh: extent,
            bitsPerSample: 8isize,
            samplesPerPixel: 4isize,
            hasAlpha: YES,
            isPlanar: NO,
            colorSpaceName: space,
            bytesPerRow: extent * 4,
            bitsPerPixel: 32isize
        ];
        release_object(space);
        if rep == nil {
            return Err(GuiError::Backend(
                "macOS backend: tray icon bitmap could not be created".to_owned(),
            ));
        }
        let data: *mut u8 = msg_send![rep, bitmapData];
        if data.is_null() {
            release_object(rep);
            return Err(GuiError::Backend(
                "macOS backend: tray icon bitmap has no pixel storage".to_owned(),
            ));
        }
        for (index, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
            let alpha = u32::from(pixel[3]);
            let blend = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
            let offset = index * 4;
            std::ptr::write(data.add(offset), blend(pixel[0]));
            std::ptr::write(data.add(offset + 1), blend(pixel[1]));
            std::ptr::write(data.add(offset + 2), blend(pixel[2]));
            std::ptr::write(data.add(offset + 3), pixel[3]);
        }
        let uninit: id = msg_send![class!(NSImage), alloc];
        let image: id =
            msg_send![uninit, initWithSize: NSSize::new(f64::from(side), f64::from(side))];
        if image == nil {
            release_object(rep);
            return Err(GuiError::Backend(
                "macOS backend: tray icon image could not be created".to_owned(),
            ));
        }
        let _: () = msg_send![image, addRepresentation: rep];
        // The image retains the representation, so the backend's `+1` goes away.
        release_object(rep);
        Ok(image)
    }
}

/// Reads bitmap geometry and the top-left straight-alpha pixel from an
/// `NSImage` representation, if it has one.
///
/// # Safety
/// `image` must be a live `NSImage` whose representations are not concurrently
/// mutated. This reads detached image data and does not create UI objects.
unsafe fn tray_image_pixel_readback(image: id) -> (Option<(i64, i64)>, Option<[u8; 4]>) {
    // SAFETY: the caller supplies a live, unmodified NSImage; representations and colors are borrowed only for synchronous reads.
    unsafe {
        let representations: id = msg_send![image, representations];
        if representations == nil {
            return (None, None);
        }
        let count: usize = msg_send![representations, count];
        for index in 0..count {
            let representation: id = msg_send![representations, objectAtIndex: index];
            let is_bitmap: BOOL =
                msg_send![representation, isKindOfClass: class!(NSBitmapImageRep)];
            if !is_bitmap.as_bool() {
                continue;
            }

            let width: i64 = msg_send![representation, pixelsWide];
            let height: i64 = msg_send![representation, pixelsHigh];
            let size = Some((width, height));
            if width <= 0 || height <= 0 {
                return (size, None);
            }

            let color: id = msg_send![representation, colorAtX: 0i64, y: 0i64];
            if color == nil {
                return (size, None);
            }
            let color_space = make_nsstring("NSDeviceRGBColorSpace");
            let rgb_color: id = msg_send![color, colorUsingColorSpaceName: color_space];
            release_object(color_space);
            if rgb_color == nil {
                return (size, None);
            }
            let components: [f64; 4] = [
                msg_send![rgb_color, redComponent],
                msg_send![rgb_color, greenComponent],
                msg_send![rgb_color, blueComponent],
                msg_send![rgb_color, alphaComponent],
            ];
            let pixel = components.map(|component| {
                (component.mul_add(255.0, 0.5).floor() as i64).clamp(0, 255) as u8
            });
            return (size, Some(pixel));
        }
        (None, None)
    }
}

/// Resolves the AppKit image for a role.
///
/// Resolves stock images for Cocoa: rich native `NSImageName*` assets are
/// preferred so system roles (folder, trash, app, caution, preferences) show
/// genuine OS stock icons; SF Symbols (macOS 11+) cover the remaining roles.
/// The returned image is autoreleased.
unsafe fn cocoa_stock_image(role: IconRole) -> Option<id> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let nsimage = class!(NSImage);
        // SF Symbols (macOS 11+) are modern vector control assets that match platform HIG.
        if let Some(symbol) = cocoa_symbol_name(role) {
            let responds: BOOL = msg_send![
                nsimage,
                respondsToSelector: sel!(imageWithSystemSymbolName:accessibilityDescription:)
            ];
            if responds == YES {
                let name = make_nsstring(symbol);
                let image: id = msg_send![
                    nsimage,
                    imageWithSystemSymbolName: name,
                    accessibilityDescription: nil
                ];
                release_object(name);
                if image != nil {
                    return Some(image);
                }
            }
        }

        // Fall back to native AppKit stock assets (NSImageName*).
        if let Some(asset) = cocoa_image_name(role) {
            let name = make_nsstring(asset);
            let image: id = msg_send![nsimage, imageNamed: name];
            release_object(name);
            if image != nil {
                return Some(image);
            }
        }

        None
    }
}

/// Materializes a named `NSImage` into the shared straight-alpha RGBA
/// contract at the requested edge size.
///
/// `TIFFRepresentation` + `NSBitmapImageRep` avoid a bitmap-context drawing
/// pass: the default TIFF decode is 8 bits per sample, non-planar, RGBA with
/// premultiplied (alpha-last) components, which this function un-premultiplies.
unsafe fn nsimage_to_rgba(image: id, requested: u32) -> GuiResult<(u32, u32, Vec<u8>)> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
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
            || width.saturating_mul(height) > 64 * 1024 * 1024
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

        if requested == 0 {
            return Ok((width as u32, height as u32, rgba));
        }
        native_gui_core::artprov::resample_rgba_centered(
            &rgba,
            width as u32,
            height as u32,
            requested,
        )
    }
}

/// Creates the AppKit control for a widget spec.
unsafe fn create_native_view(spec: &WidgetSpec, frame: Frame) -> GuiResult<id> {
    // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
    unsafe {
        let rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(frame.width as f64, frame.height as f64),
        );

        let view = match spec.kind {
            WidgetKind::Window => {
                let style = NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable;
                let uninit: id = msg_send![class!(NSWindow), alloc];
                let window: id = msg_send![
                    uninit,
                    initWithContentRect: rect,
                    styleMask: style,
                    backing: NSBackingStoreType::Buffered,
                    defer: false,
                ];
                let _: () = msg_send![window, setReleasedWhenClosed: false];
                if let Some(text) = &spec.text {
                    let title = make_nsstring(text);
                    let _: () = msg_send![window, setTitle: title];
                    release_object(title);
                }
                window
            }
            WidgetKind::Container => {
                let uninit: id = msg_send![class!(NSView), alloc];
                msg_send![uninit, initWithFrame: rect]
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton => {
                let uninit: id = msg_send![class!(NSButton), alloc];
                let button: id = msg_send![uninit, initWithFrame: rect];
                if spec.kind == WidgetKind::Button {
                    let _: () = msg_send![button, setBezelStyle: NSBezelStyle::Push];
                }
                match spec.kind {
                    WidgetKind::Checkbox => {
                        let _: () = msg_send![button, setButtonType: NS_BUTTON_TYPE_SWITCH];
                    }
                    WidgetKind::RadioButton => {
                        let _: () = msg_send![button, setButtonType: NS_BUTTON_TYPE_RADIO];
                    }
                    _ => {}
                }
                // `-[NSButton initWithFrame:]` titles a new button "Button";
                // a button created without text (an icon-only button such as
                // the todo board's move and delete buttons) must stay blank.
                let title = make_nsstring(spec.text.as_deref().unwrap_or(""));
                let _: () = msg_send![button, setTitle: title];
                release_object(title);
                if let Some(checked) = spec.checked {
                    let state = if checked {
                        NS_CONTROL_STATE_ON
                    } else {
                        NS_CONTROL_STATE_OFF
                    };
                    let _: () = msg_send![button, setState: state];
                }
                if spec.kind == WidgetKind::Button && spec.label_alignment != LabelAlignment::Center
                {
                    let alignment_val: i64 = match spec.label_alignment {
                        LabelAlignment::Left => 0,
                        LabelAlignment::Right => 1,
                        LabelAlignment::Center => 2,
                    };
                    let _: () = msg_send![button, setAlignment: alignment_val];
                }
                button
            }
            #[cfg(not(feature = "widgets-choice"))]
            WidgetKind::Button => {
                let uninit: id = msg_send![class!(NSButton), alloc];
                let button: id = msg_send![uninit, initWithFrame: rect];
                let _: () = msg_send![button, setBezelStyle: NSBezelStyle::Push];
                // `-[NSButton initWithFrame:]` titles a new button "Button";
                // a button created without text (an icon-only button such as
                // the todo board's move and delete buttons) must stay blank.
                let title = make_nsstring(spec.text.as_deref().unwrap_or(""));
                let _: () = msg_send![button, setTitle: title];
                release_object(title);
                if let Some(checked) = spec.checked {
                    let state = if checked {
                        NS_CONTROL_STATE_ON
                    } else {
                        NS_CONTROL_STATE_OFF
                    };
                    let _: () = msg_send![button, setState: state];
                }
                if spec.label_alignment != LabelAlignment::Center {
                    let alignment_val: i64 = match spec.label_alignment {
                        LabelAlignment::Left => 0,
                        LabelAlignment::Right => 1,
                        LabelAlignment::Center => 2,
                    };
                    let _: () = msg_send![button, setAlignment: alignment_val];
                }
                button
            }
            WidgetKind::Label => {
                let uninit: id = msg_send![class!(NSTextField), alloc];
                let label: id = msg_send![uninit, initWithFrame: rect];
                let _: () = msg_send![label, setEditable: false];
                let _: () = msg_send![label, setDrawsBackground: NO];
                let _: () = msg_send![label, setBezeled: NO];
                let _: () = msg_send![label, setSelectable: NO];
                if let Some(text) = &spec.text {
                    let value = make_nsstring(text);
                    let _: () = msg_send![label, setStringValue: value];
                    release_object(value);
                }
                let alignment_val: i64 = match spec.label_alignment {
                    LabelAlignment::Left => 0,
                    LabelAlignment::Right => 1,
                    LabelAlignment::Center => 2,
                };
                let _: () = msg_send![label, setAlignment: alignment_val];
                match spec.label_wrap {
                    LabelWrap::None => {
                        let cell: id = msg_send![label, cell];
                        let _: () = msg_send![cell, setWraps: false];
                        let _: () = msg_send![cell, setLineBreakMode: 2i64];
                    }
                    LabelWrap::Word | LabelWrap::WordChar => {
                        let cell: id = msg_send![label, cell];
                        let _: () = msg_send![cell, setWraps: true];
                        let _: () = msg_send![cell, setLineBreakMode: 0i64];
                    }
                    LabelWrap::Char => {
                        let cell: id = msg_send![label, cell];
                        let _: () = msg_send![cell, setWraps: true];
                        let _: () = msg_send![cell, setLineBreakMode: 1i64];
                    }
                }
                label
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => {
                let cls = if spec.password_mode {
                    class!(NSSecureTextField)
                } else {
                    class!(NSTextField)
                };
                let uninit: id = msg_send![cls, alloc];
                let input: id = msg_send![uninit, initWithFrame: rect];
                let _: () = msg_send![input, setUsesSingleLineMode: YES];
                let cell: id = msg_send![input, cell];
                if cell != nil {
                    let _: () = msg_send![cell, setWraps: NO];
                    let _: () = msg_send![cell, setScrollable: YES];
                }
                if let Some(text) = &spec.text {
                    let value = make_nsstring(text);
                    let _: () = msg_send![input, setStringValue: value];
                    release_object(value);
                }
                input
            }
            #[cfg(feature = "widgets-range")]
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
            #[cfg(feature = "widgets-range")]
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
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => {
                let separator: id = msg_send![class!(NSBox), alloc];
                let separator: id = msg_send![separator, initWithFrame: rect];
                let _: () = msg_send![separator, setBoxType: 2u64]; // NSBoxSeparator
                separator
            }
            #[cfg(feature = "widgets-containers")]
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
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => {
                let bar: id = msg_send![class!(NSProgressIndicator), alloc];
                let bar: id = msg_send![bar, initWithFrame: rect];
                let _: () = msg_send![bar, setIndeterminate: NO];
                let _: () = msg_send![bar, setMinValue: 0.0f64];
                let _: () = msg_send![bar, setMaxValue: 100.0f64];
                // Like the GTK and Win32 backends, a bar created with a
                // label such as "80%" starts at that value.
                let initial = spec
                    .value
                    .map(f64::from)
                    .or_else(|| progress_percent_from_text(spec.text.as_deref()));
                if let Some(value) = initial {
                    let _: () = msg_send![bar, setDoubleValue: value];
                }
                bar
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea | WidgetKind::RichText => {
                let scroll: id = msg_send![class!(NSScrollView), alloc];
                let scroll: id = msg_send![scroll, initWithFrame: rect];
                let _: () = msg_send![scroll, setHasVerticalScroller: YES];
                let _: () = msg_send![scroll, setBorderType: NS_BEZEL_BORDER];
                let text: id = msg_send![class!(NSTextView), alloc];
                let text: id = msg_send![text, initWithFrame: rect];
                let _: () = msg_send![text, setVerticallyResizable: YES];
                let _: () = msg_send![text, setHorizontallyResizable: NO];
                // NSViewWidthSizable: the document view tracks the scroll
                // view's width so text does not sit in a leftover creation
                // frame (flush left with a grey band beside it).
                let _: () = msg_send![text, setAutoresizingMask: 2u64];
                let container: id = msg_send![text, textContainer];
                if container != nil {
                    let _: () = msg_send![container, setWidthTracksTextView: YES];
                    let _: () = msg_send![
                        container,
                        setContainerSize: NSSize::new(rect.size.width.max(1.0), 10_000_000.0)
                    ];
                }
                // A small inset keeps body text off the bezel.
                let _: () = msg_send![text, setTextContainerInset: NSSize::new(6.0, 8.0)];
                if let Some(value) = &spec.text {
                    let string = make_nsstring(value);
                    let _: () = msg_send![text, setString: string];
                    release_object(string);
                }
                let _: () = msg_send![scroll, setDocumentView: text];
                release_object(text); // the scroll view retains its document view
                scroll
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => {
                let combo: id = msg_send![class!(NSComboBox), alloc];
                let combo: id = msg_send![combo, initWithFrame: rect];
                let _: () = msg_send![combo, setNumberOfVisibleItems: 10i64];
                let items: Vec<String> = if !spec.data_list_items.is_empty() {
                    spec.data_list_items.clone()
                } else if let Some(text) = &spec.text {
                    text.split('|').map(|s| s.to_string()).collect()
                } else {
                    Vec::new()
                };
                populate_combo_items(combo, &items);
                if let Some(index) = spec.selected_index {
                    if index < items.len() {
                        let _: () = msg_send![combo, selectItemAtIndex: index as i64];
                        let value = make_nsstring(&items[index]);
                        let _: () = msg_send![combo, setStringValue: value];
                        release_object(value);
                    }
                } else if let Some(first) = items.first() {
                    let _: () = msg_send![combo, selectItemAtIndex: 0i64];
                    let value = make_nsstring(first);
                    let _: () = msg_send![combo, setStringValue: value];
                    release_object(value);
                }
                combo
            }
            #[cfg(feature = "widgets-containers")]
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
                    // `selectTabViewItemAtIndex:` raises
                    // `NSRangeException` past the last page, and an AppKit
                    // exception cannot unwind into Rust - it aborts the whole
                    // process. GTK and Win32 ignore an out-of-range tab index,
                    // so Cocoa ignores it too.
                    let items: i64 = msg_send![tabs, numberOfTabViewItems];
                    if (index as i64) < items {
                        let _: () = msg_send![tabs, selectTabViewItemAtIndex: index as i64];
                    }
                }
                tabs
            }
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => {
                let image_view: id = msg_send![image_view_class(), alloc];
                let image_view: id = msg_send![image_view, initWithFrame: rect];
                (*image_view).set_ivar("nativeGuiWidgetId", spec.id.0);
                set_native_image_fit(image_view, spec.image_fit);
                if let Some(source) = &spec.image_source {
                    apply_image_source(image_view, source);
                }
                image_view
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => {
                let picker: id = msg_send![class!(NSDatePicker), alloc];
                let picker: id = msg_send![picker, initWithFrame: rect];
                // The DatePicker contract is a calendar date (ISO `YYYY-MM-DD`),
                // so show only the date fields, like the Win32 DTP and the GTK
                // and Web pickers, instead of AppKit's default date-and-time.
                let _: () = msg_send![picker, setDatePickerElements: NS_DATE_PICKER_ELEMENTS_YEAR_MONTH_DAY];
                apply_date_picker_display_formatter(picker);
                if let Some(iso_date) = &spec.date_value {
                    apply_date_value(picker, iso_date);
                }
                picker
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                let link: id = msg_send![class!(NSButton), alloc];
                let link: id = msg_send![link, initWithFrame: rect];
                let _: () = msg_send![link, setBordered: NO];
                apply_link_title(link, spec.text.as_deref().unwrap_or(""));
                link
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {
                let split: id = msg_send![class!(NSSplitView), alloc];
                let split: id = msg_send![split, initWithFrame: rect];
                // `NSSplitView` defaults to stacked panes; the portable default
                // is side by side (`GtkPaned` horizontal, Win32 parity).
                let side_by_side = spec.container_direction != Some(ContainerDirection::Vertical);
                let _: () = msg_send![split, setVertical: if side_by_side { YES } else { NO }];
                split
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => {
                let uninit: id = msg_send![class!(NSButton), alloc];
                let button: id = msg_send![uninit, initWithFrame: rect];
                let _: () = msg_send![button, setBezelStyle: NSBezelStyle::Push];
                if let Some(text) = &spec.text {
                    let title = make_nsstring(text);
                    let _: () = msg_send![button, setTitle: title];
                    release_object(title);
                }
                ALERT_INFO.with(|map| {
                    map.borrow_mut().insert(
                        spec.id.0,
                        (
                            spec.text.clone().unwrap_or_default(),
                            spec.alert_level.unwrap_or(AlertLevel::Info),
                        ),
                    );
                });
                button
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog | WidgetKind::ColorDialog | WidgetKind::FontDialog => {
                let uninit: id = msg_send![class!(NSButton), alloc];
                let button: id = msg_send![uninit, initWithFrame: rect];
                let _: () = msg_send![button, setBezelStyle: NSBezelStyle::Push];
                if let Some(text) = &spec.text {
                    let title = make_nsstring(text);
                    let _: () = msg_send![button, setTitle: title];
                    release_object(title);
                }
                if spec.kind == WidgetKind::ColorDialog {
                    if let Some(data) = &spec.color_dialog_data {
                        COLOR_DIALOG_DATA
                            .with(|map| map.borrow_mut().insert(spec.id.0, data.clone()));
                    }
                }
                if spec.kind == WidgetKind::FontDialog {
                    if let Some(data) = &spec.font_dialog_data {
                        FONT_DIALOG_DATA
                            .with(|map| map.borrow_mut().insert(spec.id.0, data.clone()));
                    }
                }
                button
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => {
                let view: id = msg_send![canvas_view_class(), alloc];
                let view: id = msg_send![view, initWithFrame: rect];
                (*view).set_ivar("nativeGuiWidgetId", spec.id.0);
                apply_canvas_page_shadow(view);
                install_canvas_tracking_area(view);
                if let Some(scene) = &spec.canvas_scene {
                    CANVAS_SCENES
                        .with(|scenes| scenes.borrow_mut().insert(spec.id.0, scene.clone()));
                }
                view
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas => {
                return Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned()));
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas | WidgetKind::GpuCanvas => {
                let view: id = msg_send![metal_canvas_view_class(), alloc];
                let view: id = msg_send![view, initWithFrame: rect];
                (*view).set_ivar("nativeGuiWidgetId", spec.id.0);
                (*view).set_ivar(
                    "nativeGuiFocusable",
                    u8::from(native_gui_core::focus::is_focusable(spec)),
                );
                install_canvas_tracking_area(view);
                let metal_layer: id = msg_send![class!(CAMetalLayer), layer];
                let device: *mut std::ffi::c_void = MTLCreateSystemDefaultDevice();
                if !device.is_null() {
                    let _: () = msg_send![metal_layer, setDevice: device as id];
                }
                let _: () = msg_send![metal_layer, setPixelFormat: 80u64];
                let _: () = msg_send![metal_layer, setFramebufferOnly: YES];
                let _: () = msg_send![view, setLayer: metal_layer];
                let _: () = msg_send![view, setWantsLayer: YES];

                let handle = native_gui_core::ui::MetalCanvasHandle {
                    ns_view: view as usize,
                    ca_metal_layer: metal_layer as usize,
                    mtl_device: device as usize,
                };
                METAL_CANVAS_HANDLES.with(|handles| {
                    handles.borrow_mut().insert(spec.id.0, handle);
                });
                view
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => {
                if spec.calendar_selection_mode != CalendarSelectionMode::Single {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_selection_mode".to_owned(),
                    ));
                }
                if spec.calendar_selected_dates.len() > 1 {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_multiple_selection".to_owned(),
                    ));
                }
                let Some(selected_date) = spec.calendar_selected_dates.first().copied() else {
                    return Err(GuiError::UnsupportedCapability(
                        "calendar_empty_selection".to_owned(),
                    ));
                };
                if let (Some(min), Some(max)) = (spec.calendar_min_date, spec.calendar_max_date) {
                    if min > max {
                        return Err(GuiError::Backend(
                            "Minimum calendar date must not exceed maximum date".to_owned(),
                        ));
                    }
                }
                let min_date = spec
                    .calendar_min_date
                    .map(|date| appkit_calendar_date(date))
                    .transpose()?;
                let max_date = spec
                    .calendar_max_date
                    .map(|date| appkit_calendar_date(date))
                    .transpose()?;
                let selected_date = appkit_calendar_date(selected_date)?;
                let picker: id = msg_send![class!(NSDatePicker), alloc];
                let picker: id = msg_send![picker, initWithFrame: rect];
                let _: () =
                    msg_send![picker, setDatePickerStyle: NS_DATE_PICKER_STYLE_CLOCK_AND_CALENDAR];
                let _: () = msg_send![picker, setDatePickerElements: NS_DATE_PICKER_ELEMENTS_YEAR_MONTH_DAY];
                if let Some(date) = min_date {
                    let _: () = msg_send![picker, setMinDate: date];
                }
                if let Some(date) = max_date {
                    let _: () = msg_send![picker, setMaxDate: date];
                }
                apply_calendar_first_day(picker, spec.calendar_first_day_of_week)?;
                let _: () = msg_send![picker, setDateValue: selected_date];
                picker
            }
            WidgetKind::Toolbar => {
                // `NSToolbar` is window-owned (there is no standalone toolbar
                // view), so the widget keeps a placeholder view for the shared
                // layout record while the native toolbar lives in
                // `MacosBackend::toolbars` and attaches through the window.
                {
                    let uninit: id = msg_send![class!(NSView), alloc];
                    msg_send![uninit, initWithFrame: rect]
                }
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView
            | WidgetKind::TreeView
            | WidgetKind::DataList
            | WidgetKind::DataGrid => create_collection_view(spec, rect),
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => create_collection_view(spec, rect),
            // `WidgetKind` is `#[non_exhaustive]`: a kind added by a future
            // release (or one this backend does not render) degrades to a plain
            // AppKit view rather than guessing at a control.
            _ => {
                let uninit: id = msg_send![class!(NSView), alloc];
                msg_send![uninit, initWithFrame: rect]
            }
        };

        if spec.enabled == Some(false) && is_control(spec.kind) {
            let _: () = msg_send![view, setEnabled: false];
        }
        if let Some(tooltip) = &spec.tooltip {
            let tip = make_nsstring(tooltip);
            let _: () = msg_send![view, setToolTip: tip];
            release_object(tip);
        }
        // Shared accessibility metadata: label/help for every widget,
        // role only where AppKit derives no meaningful role.
        apply_accessible_metadata(view, spec);

        Ok(view)
    }
}

impl MacosBackend {
    // --- Native input synthesis and in-process capture hooks ---

    /// Drives an AppKit control's native `performClick:` selector.
    pub fn perform_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let view = {
            let entry = self.native(widget_id)?;
            #[cfg(feature = "widgets-choice")]
            let is_choice_click =
                matches!(entry.kind, WidgetKind::Checkbox | WidgetKind::RadioButton);
            #[cfg(not(feature = "widgets-choice"))]
            let is_choice_click = false;
            let is_alert = {
                #[cfg(feature = "widgets-containers")]
                {
                    entry.kind == WidgetKind::AlertDialog
                }
                #[cfg(not(feature = "widgets-containers"))]
                {
                    false
                }
            };
            let is_picker_click = {
                #[cfg(feature = "widgets-pickers")]
                {
                    matches!(
                        entry.kind,
                        WidgetKind::FileChooserDialog
                            | WidgetKind::ColorDialog
                            | WidgetKind::FontDialog
                    )
                }
                #[cfg(not(feature = "widgets-pickers"))]
                {
                    false
                }
            };
            #[cfg(feature = "widgets-text")]
            let is_link_click = entry.kind == WidgetKind::LinkLabel;
            #[cfg(not(feature = "widgets-text"))]
            let is_link_click = false;
            if !is_choice_click
                && !is_alert
                && !is_picker_click
                && !is_link_click
                && entry.kind != WidgetKind::Button
            {
                return Err(GuiError::UnsupportedWidget("perform_click"));
            }
            entry.view
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, performClick: nil];
        }
        Ok(())
    }

    /// In-process click synthesis hook for an arbitrary AppKit control handle.
    ///
    /// # Safety
    ///
    /// `view` must be `nil` or a live AppKit control the caller owns for the
    /// duration of the call, and the call must run on the main thread: the
    /// handle is messaged (`performClick:`) without any further validation, so
    /// a dangling or mistyped pointer is undefined behaviour.
    pub unsafe fn perform_click_view(view: id) -> GuiResult<()> {
        if view == nil {
            return Err(GuiError::Backend("Cocoa performClick: nil view".into()));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, performClick: nil];
        }
        Ok(())
    }

    /// Inserts committed text through the target control's editing path (`insertText:`).
    #[allow(unused_unsafe)]
    pub fn insert_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        if text.contains('\0') {
            return Err(GuiError::Backend(
                "e2e.invalid_argument: Cocoa text cannot contain NUL".into(),
            ));
        }
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextInput => {
                    let is_editable: BOOL = msg_send![view, isEditable];
                    if is_editable == NO {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text field is not editable".into(),
                        ));
                    }
                    let window: id = msg_send![view, window];
                    if window == nil {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text field is not attached to a window".into(),
                        ));
                    }
                    let first: BOOL = msg_send![window, makeFirstResponder: view];
                    if first == NO {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text field could not acquire first responder status"
                                .into(),
                        ));
                    }
                    let editor: id = msg_send![view, currentEditor];
                    if editor == nil {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text field has no active field editor".into(),
                        ));
                    }
                    let ns_text = make_nsstring(text);
                    let _: () = msg_send![editor, insertText: ns_text];
                    release_object(ns_text);
                    Ok(())
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextArea | WidgetKind::RichText => {
                    let text_view: id = msg_send![view, documentView];
                    if text_view == nil {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text area has no document view".into(),
                        ));
                    }
                    let is_editable: BOOL = msg_send![text_view, isEditable];
                    if is_editable == NO {
                        return Err(GuiError::Backend(
                            "e2e.type_text: text view is not editable".into(),
                        ));
                    }
                    let window: id = msg_send![view, window];
                    if window != nil {
                        let _: BOOL = msg_send![window, makeFirstResponder: text_view];
                    }
                    let ns_text = make_nsstring(text);
                    let _: () = msg_send![text_view, insertText: ns_text];
                    release_object(ns_text);
                    Ok(())
                }
                _ => Err(GuiError::UnsupportedWidget("e2e.type_text")),
            }
        }
    }

    /// In-process text insertion hook for an arbitrary AppKit view handle.
    ///
    /// # Safety
    ///
    /// `view` must be `nil` or a live AppKit view the caller owns for the
    /// duration of the call, and the call must run on the main thread: the
    /// handle is messaged (`insertText:`) without any further validation, so
    /// a dangling or mistyped pointer is undefined behaviour.
    pub unsafe fn insert_text_view(view: id, text: &str) -> GuiResult<()> {
        if text.contains('\0') {
            return Err(GuiError::Backend(
                "e2e.invalid_argument: Cocoa text cannot contain NUL".into(),
            ));
        }
        if view == nil {
            return Err(GuiError::Backend("Cocoa insertText: nil view".into()));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let ns_text = make_nsstring(text);
            let _: () = msg_send![view, insertText: ns_text];
            release_object(ns_text);
        }
        Ok(())
    }

    /// Synthesizes an AppKit `keyDown:` event for a target widget.
    pub fn key_down(
        &mut self,
        widget_id: WidgetId,
        key: &str,
        modifiers: NSEventModifierFlags,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let (target_view, window) = if kind == WidgetKind::Window {
                let content: id = msg_send![view, contentView];
                (content, view)
            } else {
                let win: id = msg_send![view, window];
                (view, win)
            };
            let window_num: isize = if window != nil {
                msg_send![window, windowNumber]
            } else {
                0
            };
            if window != nil && target_view != nil {
                let _: BOOL = msg_send![window, makeFirstResponder: target_view];
            }
            let event = create_cocoa_key_event(NS_EVENT_TYPE_KEY_DOWN, key, modifiers, window_num);
            if event == nil {
                return Err(GuiError::Backend(
                    "Cocoa: failed to create key event".into(),
                ));
            }
            if target_view != nil {
                let _: () = msg_send![target_view, keyDown: event];
            } else if window != nil {
                let _: () = msg_send![window, sendEvent: event];
            }
        }
        Ok(())
    }

    /// Synthesizes an AppKit `keyUp:` event for a target widget.
    pub fn key_up(
        &mut self,
        widget_id: WidgetId,
        key: &str,
        modifiers: NSEventModifierFlags,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let (target_view, window) = if kind == WidgetKind::Window {
                let content: id = msg_send![view, contentView];
                (content, view)
            } else {
                let win: id = msg_send![view, window];
                (view, win)
            };
            let window_num: isize = if window != nil {
                msg_send![window, windowNumber]
            } else {
                0
            };
            let event = create_cocoa_key_event(NS_EVENT_TYPE_KEY_UP, key, modifiers, window_num);
            if event == nil {
                return Err(GuiError::Backend(
                    "Cocoa: failed to create key event".into(),
                ));
            }
            if target_view != nil {
                let responds: BOOL = msg_send![target_view, respondsToSelector: sel!(keyUp:)];
                if responds == YES {
                    let _: () = msg_send![target_view, keyUp: event];
                }
            } else if window != nil {
                let _: () = msg_send![window, sendEvent: event];
            }
        }
        Ok(())
    }

    /// Synthesizes a paired key-down and key-up stroke using shortcut syntax (e.g. `"Ctrl+S"` or `"Return"`).
    pub fn synthesize_key_stroke(&mut self, widget_id: WidgetId, stroke: &str) -> GuiResult<()> {
        let (key, modifiers) = shortcut_parts(stroke);
        let key_str = if key.is_empty() { stroke } else { &key };
        self.key_down(widget_id, key_str, modifiers)?;
        self.key_up(widget_id, key_str, modifiers)?;
        Ok(())
    }

    /// In-process key down synthesis hook for an arbitrary AppKit view handle.
    ///
    /// # Safety
    ///
    /// `view` must be `nil` or a live AppKit view the caller owns for the
    /// duration of the call, and the call must run on the main thread: the
    /// handle is messaged (`window`, `keyDown:`) without any further
    /// validation, so a dangling or mistyped pointer is undefined behaviour.
    pub unsafe fn key_down_view(
        view: id,
        key: &str,
        modifiers: NSEventModifierFlags,
    ) -> GuiResult<()> {
        if view == nil {
            return Err(GuiError::Backend("Cocoa keyDown: nil view".into()));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let window: id = msg_send![view, window];
            let window_num: isize = if window != nil {
                msg_send![window, windowNumber]
            } else {
                0
            };
            let event = create_cocoa_key_event(NS_EVENT_TYPE_KEY_DOWN, key, modifiers, window_num);
            if event == nil {
                return Err(GuiError::Backend(
                    "Cocoa: failed to create key event".into(),
                ));
            }
            let _: () = msg_send![view, keyDown: event];
        }
        Ok(())
    }

    /// Captures any registered widget (window, control, or container) in-process to top-down RGBA pixels.
    pub fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        let entry = self.native(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if entry.kind == WidgetKind::Window {
                capture_window_handle_rgba_internal(entry.view, false)
            } else {
                capture_view_rgba_internal(entry.outer_view())
            }
        }
    }

    /// Captures an AppKit window by widget id, optionally including window decorations/frame.
    pub fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        frame_inclusive: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let entry = self.native(widget_id)?;
        if entry.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("capture_window"));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { capture_window_handle_rgba_internal(entry.view, frame_inclusive) }
    }

    /// Captures the modal sheet attached to a window widget, if one is currently presented.
    pub fn capture_sheet_rgba(
        &self,
        window_widget_id: WidgetId,
        frame_inclusive: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let entry = self.native(window_widget_id)?;
        if entry.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("capture_sheet"));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let sheet: id = msg_send![entry.view, attachedSheet];
            if sheet == nil {
                return Err(GuiError::Backend(
                    "Cocoa capture: no sheet is attached to the specified window".into(),
                ));
            }
            capture_window_handle_rgba_internal(sheet, frame_inclusive)
        }
    }

    /// Captures an AppKit panel (e.g. shared color, font, or file panel) in-process.
    ///
    /// # Safety
    ///
    /// `panel` must be `nil` or a live AppKit panel the caller owns for the
    /// duration of the call, and the call must run on the main thread: the
    /// handle is messaged for its bounds and bitmap data without any further
    /// validation, so a dangling or mistyped pointer is undefined behaviour.
    pub unsafe fn capture_panel_rgba(
        panel: id,
        frame_inclusive: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { capture_window_handle_rgba_internal(panel, frame_inclusive) }
    }

    /// In-process capture hook for an arbitrary AppKit view handle.
    ///
    /// # Safety
    ///
    /// `view` must be `nil` or a live AppKit view the caller owns for the
    /// duration of the call, and the call must run on the main thread: the
    /// handle is messaged for its bounds and bitmap data without any further
    /// validation, so a dangling or mistyped pointer is undefined behaviour.
    pub unsafe fn capture_view_rgba(view: id) -> GuiResult<(u32, u32, Vec<u8>)> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { capture_view_rgba_internal(view) }
    }

    /// In-process capture hook for an AppKit window handle (including panels and sheets).
    ///
    /// # Safety
    ///
    /// `window` must be `nil` or a live AppKit window/panel/sheet the caller
    /// owns for the duration of the call, and the call must run on the main
    /// thread: the handle is messaged for its frame and bitmap data without any
    /// further validation, so a dangling or mistyped pointer is undefined
    /// behaviour.
    pub unsafe fn capture_window_handle_rgba(
        window: id,
        frame_inclusive: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { capture_window_handle_rgba_internal(window, frame_inclusive) }
    }

    #[cfg(feature = "e2e")]
    fn e2e_ready_widget(&self, widget_id: WidgetId) -> GuiResult<&NativeWidget> {
        let entry = self.native(widget_id)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if entry.kind == WidgetKind::Window {
                let is_visible: BOOL = msg_send![entry.view, isVisible];
                let frame: NSRect = msg_send![entry.view, frame];
                if is_visible == NO || frame.size.width <= 0.0 || frame.size.height <= 0.0 {
                    return Err(GuiError::Backend(
                        "e2e.readiness: Cocoa window is hidden or unallocated".into(),
                    ));
                }
            } else {
                let window: id = msg_send![entry.view, window];
                let hidden: BOOL = msg_send![entry.view, isHiddenOrHasHiddenAncestor];
                let frame: NSRect = msg_send![entry.view, frame];
                let enabled: BOOL = if is_control(entry.kind) {
                    msg_send![entry.view, isEnabled]
                } else {
                    YES
                };
                if window == nil
                    || hidden == YES
                    || enabled == NO
                    || frame.size.width <= 0.0
                    || frame.size.height <= 0.0
                {
                    return Err(GuiError::Backend(
                        "e2e.readiness: Cocoa target is hidden, disabled, or unallocated".into(),
                    ));
                }
            }
        }
        Ok(entry)
    }

    /// Sets the placeholder / hint text on a text input control.
    pub fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        #[cfg(feature = "widgets-text")]
        if entry.kind != WidgetKind::TextInput {
            return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = (entry, text);
            Err(GuiError::UnsupportedWidget("set_placeholder_text"))
        }
        #[cfg(feature = "widgets-text")]
        {
            let view = entry.view;
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let value = make_nsstring(text);
                let _: () = msg_send![view, setPlaceholderString: value];
                release_object(value);
            }
            Ok(())
        }
    }

    /// Sets monospace font rendering on a supported widget (`TextArea`, `TextInput`, `Label`,
    /// `RichText`).
    pub fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        let (kind, view) = {
            let entry = self.native(widget_id)?;
            (entry.kind, entry.view)
        };
        ensure_property(kind, WidgetProperty::Monospace)?;
        self.monospace_widgets.insert(widget_id, monospace);
        #[cfg(feature = "widgets-text")]
        if kind == WidgetKind::RichText {
            self.rich_text_base_fonts.insert(
                widget_id,
                if monospace {
                    RichTextBaseFont::Monospace(12.0)
                } else {
                    RichTextBaseFont::System(12.0)
                },
            );
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            apply_monospace_font(view, monospace);
        }
        Ok(())
    }

    /// Returns whether monospace font rendering is configured for the widget.
    pub fn is_monospace(&self, widget_id: WidgetId) -> bool {
        self.monospace_widgets
            .get(&widget_id)
            .copied()
            .unwrap_or(false)
    }

    /// Reports the extended window features supported by Cocoa.
    pub fn window_capabilities(&self) -> WindowCapabilities {
        WindowCapabilities {
            anchored_popups: false,
            popup_focus_dismissal: false,
            transient_ownership: true,
            undecorated: true,
            always_on_top: true,
            uniform_translucency: true,
            shape_rounded: false,
            shape_region: false,
            show_fade: false,
            show_slide: false,
        }
    }

    /// Applies extended window options to an existing window.
    pub fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        let (kind, view) = {
            let entry = self.native(widget_id)?;
            (entry.kind, entry.view)
        };
        if kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_window_options"));
        }

        // 1. Transient ownership: detach old parent if needed, attach new parent if set
        if let Some(old_parent) = self.transient_parents.remove(&widget_id) {
            if let Ok(old_entry) = self.native(old_parent) {
                if old_entry.view != nil && view != nil {
                    // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                    unsafe {
                        let _: () = msg_send![old_entry.view, removeChildWindow: view];
                    }
                }
            }
        }
        if let Some(new_parent) = options.transient_for {
            let parent_view = self.native(new_parent)?.view;
            self.transient_parents.insert(widget_id, new_parent);
            if parent_view != nil && view != nil {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                unsafe {
                    let _: () = msg_send![parent_view, addChildWindow: view, ordered: 1i64 /* NSWindowAbove */];
                }
            }
        }

        if view != nil {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                // 2. Decorations / style mask
                let mask = if options.decorations {
                    NSWindowStyleMask::Titled
                        | NSWindowStyleMask::Closable
                        | NSWindowStyleMask::Miniaturizable
                        | NSWindowStyleMask::Resizable
                } else {
                    NSWindowStyleMask::Borderless
                };
                let _: () = msg_send![view, setStyleMask: mask];

                // 3. Stacking (always-on-top)
                let level: i64 = if options.stacking == Stacking::AlwaysOnTop {
                    3 // NSFloatingWindowLevel
                } else {
                    0 // NSNormalWindowLevel
                };
                let _: () = msg_send![view, setLevel: level];

                // 4. Opacity / translucency
                let alpha = (options.opacity as f64).clamp(0.0, 1.0);
                let _: () = msg_send![view, setAlphaValue: alpha];
            }
        }

        self.window_options.insert(widget_id, *options);
        Ok(())
    }

    /// Returns the options last applied to a window, if recorded.
    pub fn window_options(&self, widget_id: WidgetId) -> Option<WindowOptions> {
        self.window_options.get(&widget_id).copied()
    }

    // --- Timers ---

    /// Returns the timer operations supported on macOS.
    pub fn timer_capabilities(&self) -> TimerCapabilities {
        TimerCapabilities {
            timers: true,
            widget_timers: true,
        }
    }

    /// Starts a one-shot or repeating timer with a `Ui`-allocated id.
    pub fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        self.start_timer_impl(timer, spec)
    }

    /// Starts a timer whose lifecycle is tied to one widget.
    pub fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        self.start_widget_timer_impl(timer, widget_id, spec, stop_policy)
    }

    /// Cancels a live timer id.
    pub fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.cancel_timer_impl(timer)
    }

    fn start_timer_impl(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            NativeTimer {
                spec,
                started_at: now,
                deadline,
                widget_scope: None,
            },
        );
        Ok(())
    }

    fn start_widget_timer_impl(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        spec.validate()?;
        if self.timers.contains_key(&timer) {
            return Err(GuiError::Backend(format!(
                "Timer already exists: {}",
                timer.0
            )));
        }
        let now = Instant::now();
        let deadline = now
            .checked_add(spec.first_delay)
            .ok_or_else(|| GuiError::Backend("Timer deadline overflow".to_owned()))?;
        self.timers.insert(
            timer,
            NativeTimer {
                spec,
                started_at: now,
                deadline,
                widget_scope: Some((widget_id, stop_policy)),
            },
        );
        Ok(())
    }

    fn cancel_timer_impl(&mut self, timer: TimerId) -> GuiResult<()> {
        if self.timers.remove(&timer).is_some() {
            Ok(())
        } else {
            Err(GuiError::Backend(format!("Timer not found: {}", timer.0)))
        }
    }

    /// Advances and services any due timers, queueing `UiEvent::TimerFired` events.
    pub fn service_due_timers(&mut self) -> GuiResult<()> {
        let now = Instant::now();
        let mut due: Vec<(TimerId, NativeTimer)> = self
            .timers
            .iter()
            .filter_map(|(&id, &timer)| (timer.deadline <= now).then_some((id, timer)))
            .collect();
        due.sort_by(|(id_a, a), (id_b, b)| {
            a.deadline.cmp(&b.deadline).then_with(|| id_a.cmp(id_b))
        });

        for (id, timer) in due {
            if !self.timers.contains_key(&id) {
                continue;
            }
            let elapsed = now.saturating_duration_since(timer.started_at);
            if let Some(interval) = timer.spec.interval {
                if interval.is_zero() {
                    self.timers.remove(&id);
                    continue;
                }
                if timer.spec.coalesce {
                    let overdue = now.saturating_duration_since(timer.deadline);
                    let missed = (overdue.as_nanos() / interval.as_nanos()) as u32;
                    let steps = (missed as u64) + 1;
                    if let Some(next_deadline) = timer
                        .deadline
                        .checked_add(interval.saturating_mul(steps as u32))
                    {
                        if let Some(stored) = self.timers.get_mut(&id) {
                            stored.deadline = next_deadline;
                        }
                    } else {
                        self.timers.remove(&id);
                    }
                    self.events.push_back(UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed,
                    });
                } else {
                    if let Some(next_deadline) = timer.deadline.checked_add(interval) {
                        if let Some(stored) = self.timers.get_mut(&id) {
                            stored.deadline = next_deadline;
                        }
                    } else {
                        self.timers.remove(&id);
                    }
                    self.events.push_back(UiEvent::TimerFired {
                        timer: id,
                        elapsed,
                        missed: 0,
                    });
                }
            } else {
                self.timers.remove(&id);
                self.events.push_back(UiEvent::TimerFired {
                    timer: id,
                    elapsed,
                    missed: 0,
                });
            }
        }
        Ok(())
    }

    // --- System tray / status items ---
    //
    // The inspection hooks below mirror the GTK backend's tray accessors
    // one-for-one, so a portable contract test reads the same facts from
    // either native backend.

    /// Returns the number of active tray icons registered with this backend.
    pub fn tray_icon_count(&self) -> usize {
        self.tray_icons.len()
    }

    /// Returns whether the given tray icon exists in this backend.
    pub fn has_tray_icon(&self, id: TrayIconId) -> bool {
        self.tray_icons.contains_key(&id)
    }

    /// Returns the tooltip text of the given tray icon, if present.
    pub fn tray_icon_tooltip(&self, id: TrayIconId) -> Option<String> {
        self.tray_icons
            .get(&id)
            .map(|icon| icon.state.tooltip.clone())
    }

    /// Returns the menu bound to the given tray icon, if present.
    pub fn tray_icon_menu(&self, id: TrayIconId) -> Option<Option<MenuId>> {
        self.tray_icons.get(&id).map(|icon| icon.state.menu)
    }

    /// Returns whether the given tray icon is visible, if present.
    pub fn tray_icon_visible(&self, id: TrayIconId) -> Option<bool> {
        self.tray_icons.get(&id).map(|icon| icon.state.visible)
    }

    /// Returns whether the given tray icon has a live `NSStatusItem` in the
    /// shared status bar.
    ///
    /// Unlike the GTK backend's D-Bus registration - which can fail while the
    /// icon object still exists - an entry only ever reaches this table once
    /// `statusItemWithLength:` succeeded, and teardown calls
    /// `removeStatusItem:` before the entry leaves the table, so presence in
    /// the table *is* installation here.
    pub fn tray_icon_is_registered(&self, id: TrayIconId) -> bool {
        self.tray_icons.contains_key(&id)
    }

    /// Reads what the live `NSStatusItem` reports (tray evidence
    /// hook), rather than the mirrored spec: the button's tooltip string,
    /// whether the item carries a menu, `NSStatusItem.isVisible`, and the point
    /// size of the image the button currently shows (a decoded raster reports
    /// its own square side, so a caller can observe that the shared bytes
    /// reached the native image). `None` when the tray icon is not
    /// registered.
    #[doc(hidden)]
    pub fn tray_icon_native_state(&self, id: TrayIconId) -> Option<NativeTrayReadback> {
        let icon = self.tray_icons.get(&id)?;
        // The receiver is the status item this backend retains (`+1`), so its
        // borrowed `button` and that button's tooltip/image are live for the
        // call.
        // SAFETY: main-thread AppKit; the status item is a live +1 reference owned by this table, the button is borrowed from it, and the tooltip string is only read during the call.
        unsafe {
            let button: id = msg_send![icon.status_item, button];
            if button == nil {
                return None;
            }
            let tooltip: id = msg_send![button, toolTip];
            let tooltip = (tooltip != nil).then(|| nsstring_to_string(tooltip));
            let menu: id = msg_send![icon.status_item, menu];
            let visible: BOOL = msg_send![icon.status_item, isVisible];
            let image: id = msg_send![button, image];
            let image_size = (image != nil).then(|| {
                let size: NSSize = msg_send![image, size];
                (size.width, size.height)
            });
            let (bitmap_size, top_left_pixel_rgba) = if image != nil {
                tray_image_pixel_readback(image)
            } else {
                (None, None)
            };
            Some(NativeTrayReadback {
                tooltip,
                has_menu: menu != nil,
                visible: visible.as_bool(),
                image_size,
                bitmap_size,
                top_left_pixel_rgba,
            })
        }
    }

    /// Fires the status item button's action the way a menu-bar click does, so
    /// the click bridge can be observed without a human at the menu bar
    /// (tray verification hook).
    ///
    /// The action runs synchronously and pushes the translated `UiEvent` into
    /// the backend's queue, where the caller drains it with
    /// `Ui::dispatch_events`.
    #[doc(hidden)]
    pub fn tray_icon_perform_click(&self, id: TrayIconId) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        if !is_appkit_main_thread() {
            return Err(GuiError::Backend(
                "macOS backend: status item clicks can only be synthesized on the main thread"
                    .to_owned(),
            ));
        }
        // The receiver is the status item this backend retains (`+1`) and the
        // button is borrowed from it, so neither can be released under the
        // call.
        // SAFETY: main-thread AppKit; the status item is a live +1 reference owned by this table and its button is borrowed for the whole call.
        unsafe {
            let button: id = msg_send![icon.status_item, button];
            if button == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSStatusItem has no button to click".to_owned(),
                ));
            }
            let _: () = msg_send![button, performClick: nil];
        }
        Ok(())
    }

    fn create_tray_icon_impl(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        if !is_status_bar_available() {
            return Err(GuiError::UnsupportedCapability("tray_icon".to_owned()));
        }
        // `statusItemWithLength:` is main-thread only (see
        // `is_appkit_main_thread`): enforce the precondition here so an
        // off-thread call is a typed refusal rather than a process abort.
        if !is_appkit_main_thread() {
            return Err(GuiError::Backend(
                "macOS backend: tray icons can only be created on the main thread".to_owned(),
            ));
        }
        if self.tray_icons.contains_key(&spec.id) {
            return Err(GuiError::Backend(format!(
                "macOS backend: tray icon {} already exists",
                spec.id.0
            )));
        }
        // Resolve the menu before touching the status bar, so a spec that
        // names an unknown `MenuId` is refused transactionally (the same
        // `GuiError::Backend("Menu not found")` contract the context-menu and
        // submenu paths use).
        let menu = match spec.menu {
            Some(menu_id) => Some(match self.menus.get(&menu_id).copied() {
                Some(menu) => menu,
                None => {
                    return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
                }
            }),
            None => None,
        };

        // Decode the payload *before* allocating anything native: a spec whose
        // bytes fit no documented shape is refused without a status item ever
        // existing, which is the transactional guarantee this path promises.
        // `tray_icon_image` is window-free, so it is not
        // restricted to the main thread.
        // SAFETY: `tray_icon_image` returns a `+1` `NSImage` (or `nil`) built from the borrowed bytes and creates no window object; the `+1` is released on every path below.
        let image = unsafe { tray_icon_image(spec.icon_bytes.as_deref())? };

        // The status item is taken with `retain` (`+1`, released in
        // `destroy_tray_icon_impl`/`Drop`), `button` is borrowed from it and
        // stays owned by it for the whole call, and the action target is
        // retained by this backend's tray table.
        // SAFETY: main-thread AppKit; `status_item` is held +1 by this backend, `button` is owned by it, and the target is released only after the item.
        unsafe {
            let status_bar: id = msg_send![class!(NSStatusBar), systemStatusBar];
            let status_item: id = msg_send![
                status_bar,
                statusItemWithLength: NS_VARIABLE_STATUS_ITEM_LENGTH
            ];
            if status_item == nil {
                release_object(image);
                return Err(GuiError::Backend(
                    "macOS backend: NSStatusItem could not be created".to_owned(),
                ));
            }
            // The shared status bar returns the item autoreleased; this
            // backend keeps its own reference so `removeStatusItem:` and the
            // release below are exact.
            let _: id = msg_send![status_item, retain];

            let button: id = msg_send![status_item, button];
            if button == nil {
                release_object(image);
                release_object(status_item);
                return Err(GuiError::Backend(
                    "macOS backend: NSStatusItem has no button to configure".to_owned(),
                ));
            }

            if image != nil {
                let _: () = msg_send![button, setImage: image];
            }
            // The button retains the image, so the backend's `+1` goes away.
            release_object(image);

            let target = make_action_target(ACTION_KIND_TRAY_CLICK, spec.id.0, 0);
            let _: () = msg_send![button, setTarget: target];
            let _: () = msg_send![button, setAction: sel!(nativeGuiHandleAction:)];
            // Report the click AppKit does not consume itself; an item that
            // carries a menu pops that menu instead (documented platform
            // behaviour for `NSStatusItem.menu`). `sendActionOn:` returns the
            // previous mask, which is intentionally dropped.
            let _: i64 = msg_send![button, sendActionOn: NS_EVENT_MASK_LEFT_MOUSE_UP];

            let tooltip = make_nsstring(&spec.tooltip);
            let _: () = msg_send![button, setToolTip: tooltip];
            release_object(tooltip);

            if let Some(menu) = menu {
                // Reuse the existing `MenuId` tree in place: its items keep
                // their ordinary `ACTION_KIND_MENU_ITEM` targets, so a
                // selection reports the shared `UiEvent::MenuItemSelected`.
                let _: () = msg_send![status_item, setMenu: menu];
            }

            // AppKit's `visible` maps the portable flag directly (10.12+).
            let visible: BOOL = if spec.visible { YES } else { NO };
            let _: () = msg_send![status_item, setVisible: visible];

            self.tray_icons.insert(
                spec.id,
                NativeTrayIcon {
                    status_item,
                    click_target: target,
                    state: NativeTrayState {
                        id: spec.id,
                        tooltip: spec.tooltip.clone(),
                        menu: spec.menu,
                        visible: spec.visible,
                        icon_bytes: spec.icon_bytes.clone(),
                    },
                },
            );
        }

        Ok(spec.id)
    }

    fn destroy_tray_icon_impl(&mut self, id: TrayIconId) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.remove(&id) else {
            // An already-absent icon is a no-op, matching Mock and GTK.
            return Ok(());
        };
        // The status item and target are the exact objects created by
        // `create_tray_icon_impl`: `removeStatusItem:` runs before the single
        // `release` of each `+1` reference this backend holds.
        // SAFETY: main-thread AppKit; both pointers are live +1 references from `create_tray_icon_impl` and each is released exactly once here.
        unsafe {
            let status_bar: id = msg_send![class!(NSStatusBar), systemStatusBar];
            if status_bar != nil {
                let _: () = msg_send![status_bar, removeStatusItem: icon.status_item];
            }
            release_object(icon.click_target);
            release_object(icon.status_item);
        }
        Ok(())
    }

    fn set_tray_icon_tooltip_impl(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        // The receiver is the status item this backend retains, so its
        // borrowed `button` is live for the call; the tooltip `NSString` is
        // `+1` from `make_nsstring` and released right after `setToolTip:`.
        // SAFETY: main-thread AppKit; the status item is a live +1 reference owned by this table, and the tooltip string is released after the call.
        unsafe {
            let button: id = msg_send![icon.status_item, button];
            if button != nil {
                let value = make_nsstring(tooltip);
                let _: () = msg_send![button, setToolTip: value];
                release_object(value);
            }
        }
        icon.state.tooltip = tooltip.to_owned();
        Ok(())
    }

    fn set_tray_icon_menu_impl(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        let resolved = match menu {
            Some(menu_id) => match self.menus.get(&menu_id).copied() {
                Some(menu) => Some(menu),
                None => {
                    return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
                }
            },
            None => None,
        };
        // The receiver is the live status item owned by this table, and the
        // menu is the backend-owned `NSMenu` for that `MenuId` (it stays in
        // `self.menus` for at least as long as the binding; `nil` only ever
        // detaches).
        // SAFETY: main-thread AppKit; the status item is a live +1 reference and the menu is owned by `self.menus` for at least as long as the item.
        unsafe {
            match resolved {
                Some(menu) => {
                    let _: () = msg_send![icon.status_item, setMenu: menu];
                }
                None => {
                    let _: () = msg_send![icon.status_item, setMenu: nil];
                }
            }
        }
        if let Some(icon) = self.tray_icons.get_mut(&id) {
            icon.state.menu = menu;
        }
        Ok(())
    }

    fn set_tray_icon_visible_impl(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            return Err(GuiError::WidgetNotFound(id.0));
        };
        // The receiver is the status item this table holds a `+1` reference
        // to, so `setVisible:` cannot outlive it.
        // SAFETY: main-thread AppKit; the status item is a live +1 reference owned by this table for the whole call.
        unsafe {
            let flag: BOOL = if visible { YES } else { NO };
            let _: () = msg_send![icon.status_item, setVisible: flag];
        }
        icon.state.visible = visible;
        Ok(())
    }

    /// Replaces the status item button's image: the shared
    /// encoding is resolved by the same `tray_icon_image` the create path
    /// uses, `None` returns the item to the platform default image, and a
    /// payload that fits no documented shape is refused with the typed decode
    /// error *before* the live image or the mirrored bytes are touched.
    fn set_tray_icon_icon_impl(
        &mut self,
        id: TrayIconId,
        icon_bytes: Option<Vec<u8>>,
    ) -> GuiResult<()> {
        if !self.tray_icons.contains_key(&id) {
            return Err(GuiError::WidgetNotFound(id.0));
        }
        if !is_appkit_main_thread() {
            return Err(GuiError::Backend(
                "macOS backend: tray icon images can only be applied on the main thread".to_owned(),
            ));
        }
        // Decode first: a refused payload leaves both the live image and the
        // mirrored `icon_bytes` exactly as they were.
        // SAFETY: `tray_icon_image` returns a `+1` `NSImage` (or `nil`) built from the borrowed bytes and creates no window object; every return below releases it exactly once.
        let image = unsafe { tray_icon_image(icon_bytes.as_deref())? };
        let Some(icon) = self.tray_icons.get_mut(&id) else {
            // SAFETY: `image` is the `+1` this call owns and no other reference to it exists yet.
            unsafe { release_object(image) };
            return Err(GuiError::WidgetNotFound(id.0));
        };
        // The receiver is the status item this table holds a `+1` reference
        // to, and the button is borrowed from it, so neither can be released
        // under the call; the button retains the new image, so the `+1` this
        // call owns is released once it has been applied.
        // SAFETY: main-thread AppKit; the status item is a live +1 reference owned by this table and the new image is released exactly once after `setImage:`.
        unsafe {
            let button: id = msg_send![icon.status_item, button];
            if button != nil {
                let _: () = msg_send![button, setImage: image];
            }
            release_object(image);
        }
        icon.state.icon_bytes = icon_bytes;
        Ok(())
    }
}

impl native_gui_core::ui::TextMeasure for MacosBackend {
    /// Measures wrapped `Label` dimensions at the assigned width so `compute_layout`
    /// sizes multi-line wrapped labels accurately instead of clipping to one line.
    fn measure_text(
        &self,
        widget_id: native_gui_core::widgets::WidgetId,
        known_dimensions: native_gui_core::layout::Size<Option<f32>>,
        available_space: native_gui_core::layout::Size<native_gui_core::layout::AvailableSpace>,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        let entry = self.widgets.get(&widget_id)?;
        if entry.kind != WidgetKind::Label {
            return None;
        }
        let width_logical = known_dimensions.width.or(match available_space.width {
            native_gui_core::layout::AvailableSpace::Definite(w) if w > 0.0 => Some(w),
            _ => None,
        })?;
        // SAFETY: AppKit stays on the main thread; entry.view is a live NSTextField and cell is its NSTextFieldCell.
        unsafe {
            let on_main: BOOL = msg_send![class!(NSThread), isMainThread];
            if on_main != YES {
                return None;
            }
            let cell: id = msg_send![entry.view, cell];
            if cell == nil {
                return None;
            }
            let wraps: BOOL = msg_send![cell, wraps];
            if wraps != YES {
                return None;
            }
            let bounds = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(f64::from(width_logical.max(1.0)), 10000.0),
            );
            let fitted: NSSize = msg_send![cell, cellSizeForBounds: bounds];
            let h = fitted
                .height
                .ceil()
                .max(f64::from(default_size(WidgetKind::Label).1)) as f32;
            let w = if known_dimensions.width.is_some() {
                width_logical
            } else {
                0.0
            };
            Some(native_gui_core::layout::Size::new(w, h))
        }
    }

    fn measure_text_style(
        &self,
        widget_id: native_gui_core::widgets::WidgetId,
        text: &str,
        style: native_gui_core::ui::TextMeasureStyle,
    ) -> Option<native_gui_core::layout::Size<f32>> {
        #[cfg(not(feature = "widgets-data"))]
        {
            let _ = (widget_id, text, style);
            None
        }
        #[cfg(feature = "widgets-data")]
        {
            let entry = self.widgets.get(&widget_id)?;
            if entry.kind != WidgetKind::DataGrid {
                return None;
            }
            let table = collection_view(widget_id)?;
            // SAFETY: AppKit stays on the main thread; the table is live and
            // the measurement uses only borrowed attributes/string storage.
            unsafe {
                if !is_appkit_main_thread() {
                    return None;
                }
                let base_font = grid_cell_base_font(table);
                let base_size: f64 = msg_send![base_font, pointSize];
                let size = style
                    .font_size_pt
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .map_or(base_size, f64::from);
                let font = font_with_traits(base_font, size, style.bold, style.italic);
                let attributes: id = msg_send![class!(NSMutableDictionary), dictionary];
                let _: () = msg_send![attributes, setObject: font, forKey: NSFontAttributeName];
                let string = make_nsstring(text);
                let measured: NSSize = msg_send![string, sizeWithAttributes: attributes];
                release_object(string);
                Some(native_gui_core::layout::Size::new(
                    measured.width.max(0.0) as f32,
                    measured.height.max(0.0) as f32,
                ))
            }
        }
    }
}

impl Backend for MacosBackend {
    fn backend_name(&self) -> &'static str {
        "cocoa"
    }

    fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        MacosBackend::capture_window_rgba(self, widget_id, include_decorations)
    }

    fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        MacosBackend::capture_widget_rgba(self, widget_id)
    }

    type NativeHandle = VulkanCanvasHandle;

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        #[cfg(not(feature = "widgets-media"))]
        if WidgetProperty::ImageSource.supports(spec.kind) {
            return Err(GuiError::UnsupportedWidget("unsupported widget kind"));
        }
        if self.widgets.contains_key(&spec.id) {
            return Err(GuiError::Backend(format!(
                "macOS backend: widget {} already exists",
                spec.id.0
            )));
        }

        let frame = Frame::for_spec(spec);
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let view = unsafe { create_native_view(spec, frame)? };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let event_object = unsafe { wire_events(spec, view)? };
        #[cfg(feature = "widgets-range")]
        let (wrapper, companion, companion_target, companion_delegate, event_object) = if spec.kind
            == WidgetKind::SpinBox
        {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            let (wrapper, field) = unsafe { compose_spin_box(view, frame) };
            // SAFETY: Wire stepper action target plus field action target and delegate so clicks, Return, live edits, focus loss, and arrow keys stay synced.
            let (stepper_target, field_target, spin_delegate) = unsafe {
                let stepper_target =
                    make_action_target(ACTION_KIND_SPIN_BOX, spec.id.0, field as usize as u64);
                let _: () = msg_send![view, setTarget: stepper_target];
                let _: () = msg_send![view, setAction: sel!(nativeGuiHandleAction:)];
                let field_target =
                    make_action_target(ACTION_KIND_SPIN_BOX_FIELD, spec.id.0, view as usize as u64);
                let _: () = msg_send![field, setTarget: field_target];
                let _: () = msg_send![field, setAction: sel!(nativeGuiHandleAction:)];
                let spin_delegate = make_spin_box_delegate(spec.id, view);
                let _: () = msg_send![field, setDelegate: spin_delegate];
                (stepper_target, field_target, spin_delegate)
            };
            (
                Some(wrapper),
                Some(field),
                Some(field_target),
                Some(spin_delegate),
                Some(stepper_target),
            )
        } else {
            (None, None, None, None, event_object)
        };
        #[cfg(not(feature = "widgets-range"))]
        let (wrapper, companion, companion_target, companion_delegate, event_object) =
            (None, None, None, None, event_object);
        self.widgets.insert(
            spec.id,
            NativeWidget {
                view,
                scroll_view: None,
                scroll_vertical: false,
                scroll_horizontal: false,
                kind: spec.kind,
                parent: None,
                frame,
                event_object,
                wrapper,
                companion,
                companion_target,
                companion_delegate,
            },
        );
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::TextInput {
            // SAFETY: AppKit is on the main thread; the control is live and retains its delegate until removal.
            unsafe {
                let delegate = make_completion_delegate(spec.id);
                let _: () = msg_send![view, setDelegate: delegate];
                self.completion_delegates.insert(spec.id, delegate);
            }
        }
        if spec.position.is_some() {
            self.explicit_positions.insert(spec.id);
        }
        if let Some((width, height)) = spec.size {
            if width > 0 && height > 0 {
                self.explicit_sizes.insert(spec.id, (width, height));
            }
        }
        let is_container_or_group = spec.kind == WidgetKind::Container || {
            #[cfg(feature = "widgets-containers")]
            {
                spec.kind == WidgetKind::GroupBox
            }
            #[cfg(not(feature = "widgets-containers"))]
            {
                false
            }
        };
        if is_container_or_group {
            if let Some(direction) = spec.container_direction {
                self.container_directions.insert(spec.id, direction);
            }
            if let Some(wrap) = spec.container_wrap {
                self.container_wraps.insert(spec.id, wrap);
            }
            if let Some(gap) = spec.container_gap {
                self.container_gaps.insert(spec.id, gap);
            }
            if let Some(padding) = spec.container_padding {
                self.container_paddings.insert(spec.id, padding);
            }
        }
        #[cfg(feature = "widgets-containers")]
        if spec.kind == WidgetKind::SplitPane {
            self.split_ratios
                .insert(spec.id, spec.split_ratio.unwrap_or(50).min(100));
        }
        #[cfg(feature = "widgets-containers")]
        if spec.kind == WidgetKind::Tabs {
            if !spec.tab_items.is_empty() {
                self.tab_items.insert(spec.id, spec.tab_items.clone());
            }
            if let Some(index) = spec.selected_index {
                if index >= spec.tab_items.len() {
                    self.pending_tab_selections.insert(spec.id, index);
                }
            }
        }
        if spec.container_scroll_vertical || spec.container_scroll_horizontal {
            self.set_container_scroll(
                spec.id,
                spec.container_scroll_vertical,
                spec.container_scroll_horizontal,
            )?;
        }
        #[cfg(feature = "widgets-data")]
        if spec.kind == WidgetKind::DataGrid {
            self.apply_widget_theme(spec.id, spec.kind, view);
            if let Some(table) = collection_view(spec.id) {
                // SAFETY: AppKit stays on the main thread; the table is live.
                unsafe {
                    let base_font = grid_cell_base_font(table);
                    let points = self
                        .theme
                        .as_ref()
                        .map(|theme| f64::from(theme.typography.body_size))
                        .unwrap_or_else(|| msg_send![base_font, pointSize]);
                    let font = font_with_traits(base_font, points, false, false);
                    if font != nil {
                        let _: () = msg_send![table, setFont: font];
                    }
                }
            }
        }
        self.apply_frame(spec.id);
        // A declarative completion list binds exactly as
        // `set_text_completion_items` would (GTK/Win32 parity).
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::TextInput && !spec.completion_items.is_empty() {
            let _ = self.set_text_completion_items(spec.id, &spec.completion_items);
        }
        // A declarative `Toolbar` composes its window-owned
        // `NSToolbar` with the shared rows; a vertical request is the typed
        // `toolbar_vertical` capability (AppKit has no vertical toolbar).
        if spec.kind == WidgetKind::Toolbar {
            if spec.toolbar_orientation == ToolbarOrientation::Vertical {
                return Err(GuiError::UnsupportedCapability(
                    "toolbar_vertical".to_owned(),
                ));
            }
            self.create_toolbar(spec.id)?;
            self.apply_toolbar_items(spec.id, &spec.toolbar_items, spec.toolbar_orientation)?;
        }
        if spec.monospace && WidgetProperty::Monospace.supports(spec.kind) {
            let _ = self.set_monospace(spec.id, true);
        }
        #[cfg(feature = "widgets-text")]
        if spec.kind == WidgetKind::RichText && !spec.rich_text_runs.is_empty() {
            let _ = self.set_rich_text_runs(spec.id, &spec.rich_text_runs);
        }
        if spec.kind == WidgetKind::Window {
            self.sync_file_drop_windows();
        }
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let menu: id = msg_send![class!(NSMenu), new];
            if menu == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenu could not be created".to_owned(),
                ));
            }
            // Items are owned by the app, so keep them enabled and let the app
            // decide their state instead of relying on menu validation.
            let _: () = msg_send![menu, setAutoenablesItems: false];
            self.menus.insert(menu_id, menu);
        }
        Ok(())
    }

    fn add_submenu(
        &mut self,
        parent_id: MenuId,
        submenu_id: MenuId,
        slot_id: MenuItemId,
        text: &str,
    ) -> GuiResult<()> {
        let Some(parent) = self.menus.get(&parent_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Menu not found: {}",
                parent_id.0
            )));
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let submenu: id = msg_send![class!(NSMenu), new];
            let item: id = msg_send![class!(NSMenuItem), new];
            if submenu == nil || item == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSMenu/NSMenuItem could not be created".to_owned(),
                ));
            }
            let _: () = msg_send![submenu, setAutoenablesItems: false];
            // macOS menus have no mnemonic underlines; strip the shared
            // `&` access-key marker so the title stays clean.
            let plain = native_gui_core::menus::translate_access_keys(
                text,
                native_gui_core::menus::AccessKeyStyle::Plain,
            );
            let title = make_nsstring(&plain);
            let _: () = msg_send![item, setTitle: title];
            release_object(title);
            let _: () = msg_send![item, setSubmenu: submenu];
            let _: () = msg_send![parent, addItem: item];
            // The parent menu retains the item; the backend retains the submenu.
            self.submenu_parents
                .insert(submenu_id, (parent_id, slot_id, item));
            self.menus.insert(submenu_id, submenu);
            release_object(item);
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
        // SAFETY: AppKit stays on the main thread; the new item's menu and action target remain owned by this backend.
        let (item, target) = unsafe { new_native_menu_item(menu_id, item_id, text, shortcut)? };
        // SAFETY: AppKit stays on the main thread; the menu, item, and target are live, and `addItem:` retains the item.
        unsafe {
            let _: () = msg_send![menu, addItem: item];
            self.menu_item_targets.insert((menu_id, item_id), target);
            self.menu_items.insert((menu_id, item_id), item);
        }
        Ok(())
    }

    fn set_menu_item_text(&mut self, item_id: MenuItemId, text: &str) -> GuiResult<()> {
        let Some((_, item)) = self
            .menu_items
            .iter()
            .find(|((_, stored), _)| *stored == item_id)
            .map(|(key, item)| (*key, *item))
        else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let plain = native_gui_core::menus::translate_access_keys(
            text,
            native_gui_core::menus::AccessKeyStyle::Plain,
        );
        // SAFETY: AppKit stays on the main thread; the temporary NSString is retained until released below.
        let title = unsafe { make_nsstring(&plain) };
        // SAFETY: AppKit stays on the main thread; the item and temporary title are live for the message.
        unsafe {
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
        // SAFETY: AppKit stays on the main thread; the new item's menu and action target remain owned by this backend.
        let (item, target) = unsafe { new_native_menu_item(menu_id, item_id, text, shortcut)? };
        // The application menu occupies slot 0 of an attached menu bar.
        let index = index + usize::from(self.app_menu_bars.contains(&menu_id));
        // SAFETY: AppKit stays on the main thread; the menu/item are live and `insertItem:atIndex:` retains the item.
        unsafe {
            let count: usize = msg_send![menu, numberOfItems];
            let index = index.min(count);
            let _: () = msg_send![menu, insertItem: item, atIndex: index];
            self.menu_item_targets.insert((menu_id, item_id), target);
            self.menu_items.insert((menu_id, item_id), item);
        }
        Ok(())
    }

    fn remove_menu_item(&mut self, item_id: MenuItemId) -> GuiResult<()> {
        let Some(key) = self
            .menu_items
            .keys()
            .find(|(_, stored)| *stored == item_id)
            .copied()
        else {
            return Err(GuiError::Backend(format!(
                "Menu item not found: {}",
                item_id.0
            )));
        };
        let menu = self
            .menus
            .get(&key.0)
            .copied()
            .ok_or_else(|| GuiError::Backend(format!("Menu not found: {}", key.0)))?;
        // SAFETY: AppKit stays on the main thread; the live menu owns the item until `removeItem:` detaches it.
        unsafe {
            let item = self.menu_items.remove(&key).expect("menu item was found");
            let _: () = msg_send![menu, removeItem: item];
            if let Some(target) = self.menu_item_targets.remove(&key) {
                release_object(target);
            }
            release_object(item);
        }
        Ok(())
    }

    fn remove_submenu(&mut self, submenu_id: MenuId) -> GuiResult<()> {
        let Some((parent_id, _, slot)) = self.submenu_parents.get(&submenu_id).copied() else {
            return Err(GuiError::Backend(format!(
                "Submenu not found: {}",
                submenu_id.0
            )));
        };
        let parent = self
            .menus
            .get(&parent_id)
            .copied()
            .ok_or_else(|| GuiError::Backend(format!("Menu not found: {}", parent_id.0)))?;
        // SAFETY: AppKit stays on the main thread; the parent menu owns this live submenu slot.
        unsafe {
            let _: () = msg_send![parent, removeItem: slot];
        }
        remove_submenu_tree(self, submenu_id);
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // `cocoa` 0.26 has no `NSMenuItem::setEnabled_` helper, so send
            // the AppKit message directly (same pattern as the other menu
            // calls in this file).
            let _: () = msg_send![item, setEnabled: enabled];
        }
        Ok(())
    }

    fn attach_menu_to_window(&mut self, _window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // macOS has a single application menu bar; the attached menu
            // becomes it (per-window menu bars do not exist). AppKit turns
            // the bar's first item into the application menu, titled with
            // the app name, so without a dedicated first item the app's own
            // first menu (usually File) lost its title and the standard
            // About / Hide / Quit commands were missing.
            if self.app_menu_bars.insert(menu_id) {
                let app_item = application_menu_item(menu);
                let _: () = msg_send![menu, insertItem: app_item, atIndex: 0_i64];
                release_object(app_item);
                if !has_submenu_titled(menu, "Edit") {
                    let edit_item = default_edit_menu_item(menu);
                    let _: () = msg_send![menu, addItem: edit_item];
                    release_object(edit_item);
                }
            }
            let _: () = msg_send![self.app, setMainMenu: menu];
        }
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        let Some(menu) = self.menus.get(&menu_id).copied() else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // AppKit hit-tests the right-click to the view under the pointer
            // and shows that view's `menu`, so the widget's native object is
            // the hop from a right-click back to its `WidgetId`.
            // Selecting an entry runs the same `ACTION_KIND_MENU_ITEM` target
            // as the menu bar and queues `MenuItemSelected`.
            let target = if kind == WidgetKind::Window {
                // `NSWindow` has no menu; the content view carries it.
                msg_send![view, contentView]
            } else {
                view
            };
            if target == nil {
                return Err(GuiError::Backend(
                    "macOS backend: widget has no view for a context menu".to_owned(),
                ));
            }
            let _: () = msg_send![target, setMenu: menu];
            // Collection widgets do their hit-testing in a table inside a
            // scroll view, so the rows take the same menu.
            if let Some(table) = collection_view(widget_id) {
                let _: () = msg_send![table, setMenu: menu];
            }
        }
        self.context_menus.insert(widget_id, menu_id);
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let (view, kind, companion) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind, entry.companion)
        };
        #[cfg(not(feature = "widgets-range"))]
        let _ = companion;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                WidgetKind::Window => {
                    let title = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: title];
                    release_object(title);
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::LinkLabel => apply_link_title(view, text),
                #[cfg(feature = "widgets-containers")]
                WidgetKind::AlertDialog => {
                    let label = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: label];
                    release_object(label);
                    // Keep the modal message in sync with the button title.
                    ALERT_INFO.with(|map| {
                        if let Some(entry) = map.borrow_mut().get_mut(&widget_id.0) {
                            entry.0 = text.to_owned();
                        }
                    });
                }
                WidgetKind::Button => {
                    let label = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: label];
                    release_object(label);
                    apply_button_image_title(view);
                }
                #[cfg(feature = "widgets-pickers")]
                WidgetKind::FileChooserDialog
                | WidgetKind::ColorDialog
                | WidgetKind::FontDialog => {
                    let label = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: label];
                    release_object(label);
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::Checkbox | WidgetKind::RadioButton => {
                    let label = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: label];
                    release_object(label);
                }
                WidgetKind::Label => {
                    let value = make_nsstring(text);
                    let _: () = msg_send![view, setStringValue: value];
                    release_object(value);
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextInput => {
                    let value = make_nsstring(text);
                    let _: () = msg_send![view, setStringValue: value];
                    release_object(value);
                }
                #[cfg(feature = "widgets-range")]
                WidgetKind::SpinBox => {
                    if let Some(field) = companion {
                        let value = make_nsstring(text);
                        let _: () = msg_send![field, setStringValue: value];
                        release_object(value);
                    }
                    if let Some(parsed) = parse_spin_box_text(text) {
                        let min: f64 = msg_send![view, minValue];
                        let max: f64 = msg_send![view, maxValue];
                        let clamped = clamp_spin_box_value(parsed, min, max);
                        let _: () = msg_send![view, setDoubleValue: f64::from(clamped)];
                    }
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::ComboBox => {
                    without_selection_echo(|| {
                        if text.contains('|') {
                            let items: Vec<String> =
                                text.split('|').map(|s| s.to_string()).collect();
                            populate_combo_items(view, &items);
                            if let Some(first) = items.first() {
                                let value = make_nsstring(first);
                                let _: () = msg_send![view, setStringValue: value];
                                release_object(value);
                            }
                        } else {
                            let value = make_nsstring(text);
                            let _: () = msg_send![view, setStringValue: value];
                            release_object(value);
                        }
                    });
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextArea | WidgetKind::RichText => {
                    let document: id = msg_send![view, documentView];
                    if document == nil {
                        return Err(GuiError::UnsupportedWidget("set_text"));
                    }
                    let value = make_nsstring(text);
                    let _: () = msg_send![document, setString: value];
                    release_object(value);
                }
                #[cfg(feature = "widgets-containers")]
                WidgetKind::GroupBox => {
                    let value = make_nsstring(text);
                    let _: () = msg_send![view, setTitle: value];
                    release_object(value);
                }
                _ => return Err(GuiError::UnsupportedWidget("set_text")),
            }
        }
        if matches!(kind, WidgetKind::Label | WidgetKind::Button)
            && !self.layout_managed.contains(&widget_id)
        {
            self.reflow_leaf_text(widget_id);
        }
        Ok(())
    }

    fn text_selection(&self, widget_id: WidgetId) -> GuiResult<(usize, usize)> {
        let entry = self.native(widget_id)?;
        #[cfg(feature = "widgets-text")]
        if !matches!(entry.kind, WidgetKind::TextArea | WidgetKind::RichText) {
            return Err(GuiError::UnsupportedWidget("text_selection"));
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = entry;
            Err(GuiError::UnsupportedWidget("text_selection"))
        }
        #[cfg(feature = "widgets-text")]
        // SAFETY: Live NSTextView and NSString are used only on AppKit thread; selectedRange and substringToIndex: use UTF-16.
        unsafe {
            let view: id = msg_send![entry.view, documentView];
            let range: NSRange = msg_send![view, selectedRange];
            let string: id = msg_send![view, string];
            let length: usize = msg_send![string, length];
            let start = range.location.min(length);
            let end = range.location.saturating_add(range.length).min(length);
            let prefix: id = msg_send![string, substringToIndex: start];
            let selected: id =
                msg_send![string, substringWithRange: NSRange::new(start, end - start)];
            let start = nsstring_to_string(prefix).chars().count();
            Ok((start, start + nsstring_to_string(selected).chars().count()))
        }
    }

    #[allow(unused_unsafe)]
    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::TextSelection)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextInput => {
                    // AppKit keeps a text field's selection in the field
                    // editor, which exists while the field is being edited.
                    let mut editor: id = msg_send![view, currentEditor];
                    if editor == nil {
                        // Not editing yet: install the field editor through
                        // the window so the selection has somewhere to live
                        // (the rename prompt preselects the basename
                        // while it takes focus).
                        let window: id = msg_send![view, window];
                        if window == nil {
                            return Err(GuiError::Backend(
                                "macOS backend: a text field outside a window has no field editor \
                                 for a selection"
                                    .to_owned(),
                            ));
                        }
                        let _: BOOL = msg_send![window, makeFirstResponder: view];
                        editor = msg_send![view, currentEditor];
                    }
                    if editor == nil {
                        return Err(GuiError::Backend(
                            "macOS backend: the text field has no field editor for a selection"
                                .to_owned(),
                        ));
                    }
                    let text = nsstring_to_string(msg_send![editor, string]);
                    let range = text_selection_range(&text, start, end);
                    let _: () = msg_send![editor, setSelectedRange: range];
                    Ok(())
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextArea | WidgetKind::RichText => {
                    let text_view: id = msg_send![view, documentView];
                    if text_view == nil {
                        return Err(GuiError::Backend(
                            "macOS backend: the text area has no text view".to_owned(),
                        ));
                    }
                    let text = nsstring_to_string(msg_send![text_view, string]);
                    let range = text_selection_range(&text, start, end);
                    let _: () = msg_send![text_view, setSelectedRange: range];
                    // A text view always carries a selection, so keep the
                    // range on screen the way a user-driven selection would.
                    let _: () = msg_send![text_view, scrollRangeToVisible: range];
                    Ok(())
                }
                _ => Err(GuiError::UnsupportedWidget("set_text_selection")),
            }
        }
    }

    fn set_text_completion_items(
        &mut self,
        widget_id: WidgetId,
        items: &[String],
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::TextCompletion)?;
        let view = self.native(widget_id)?.view;
        if items.is_empty() {
            // An empty list turns completion off, but the delegate remains
            // installed to report ordinary text edits.
            COMPLETIONS.with(|map| map.borrow_mut().remove(&widget_id.0));
            return Ok(());
        }
        COMPLETIONS.with(|map| {
            map.borrow_mut().insert(
                widget_id.0,
                text_completion::CompletionWiring {
                    items: items.to_vec(),
                    session: text_completion::CompletionSession::default(),
                },
            );
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let delegate = *self
                .completion_delegates
                .entry(widget_id)
                .or_insert_with(|| make_completion_delegate(widget_id));
            // Installing is idempotent: a re-set item list keeps the same
            // delegate, whose callbacks read the wiring map.
            let _: () = msg_send![view, setDelegate: delegate];
        }
        Ok(())
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        #[cfg(feature = "widgets-text")]
        if entry.kind != WidgetKind::TextInput {
            return Err(GuiError::UnsupportedWidget("set_placeholder_text"));
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = (entry, text);
            Err(GuiError::UnsupportedWidget("set_placeholder_text"))
        }
        #[cfg(feature = "widgets-text")]
        {
            let view = entry.view;
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let value = make_nsstring(text);
                let _: () = msg_send![view, setPlaceholderString: value];
                release_object(value);
            }
            Ok(())
        }
    }

    fn set_password_mode(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let (kind, old_view) = {
            let entry = self.native(widget_id)?;
            (entry.kind, entry.view)
        };
        ensure_property(kind, WidgetProperty::PasswordMode)?;
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = (old_view, enabled);
            return Err(GuiError::UnsupportedWidget("set_password_mode"));
        }
        #[cfg(feature = "widgets-text")]
        {
            let new_view: id = {
                // SAFETY: AppKit stays on the main thread; `old_view` is a live `NSTextField` (or `NSSecureTextField`), copied getters stay valid until release, and the new view replaces it cleanly.
                unsafe {
                let is_secure: BOOL = msg_send![old_view, isKindOfClass: class!(NSSecureTextField)];
                if (is_secure == YES) == enabled {
                    return Ok(());
                }
                let frame: NSRect = msg_send![old_view, frame];
                let target_cls = if enabled {
                    class!(NSSecureTextField)
                } else {
                    class!(NSTextField)
                };
                let uninit: id = msg_send![target_cls, alloc];
                let new_view: id = msg_send![uninit, initWithFrame: frame];
                if new_view == nil {
                    return Err(GuiError::Backend(
                        "macOS backend: failed to allocate text field for password mode".to_owned(),
                    ));
                }
                let _: () = msg_send![new_view, setUsesSingleLineMode: YES];
                let cell: id = msg_send![new_view, cell];
                if cell != nil {
                    let _: () = msg_send![cell, setWraps: NO];
                    let _: () = msg_send![cell, setScrollable: YES];
                }

                let string_value: id = msg_send![old_view, stringValue];
                if string_value != nil {
                    let _: () = msg_send![new_view, setStringValue: string_value];
                }
                let placeholder_attr: id = msg_send![old_view, placeholderAttributedString];
                if placeholder_attr != nil {
                    let _: () = msg_send![
                        new_view,
                        setPlaceholderAttributedString: placeholder_attr
                    ];
                } else {
                    let placeholder_str: id = msg_send![old_view, placeholderString];
                    if placeholder_str != nil {
                        let _: () = msg_send![new_view, setPlaceholderString: placeholder_str];
                    }
                }
                let font: id = msg_send![old_view, font];
                if font != nil {
                    let _: () = msg_send![new_view, setFont: font];
                }
                let is_enabled: BOOL = msg_send![old_view, isEnabled];
                let _: () = msg_send![new_view, setEnabled: is_enabled];
                let is_editable: BOOL = msg_send![old_view, isEditable];
                let _: () = msg_send![new_view, setEditable: is_editable];
                let is_selectable: BOOL = msg_send![old_view, isSelectable];
                let _: () = msg_send![new_view, setSelectable: is_selectable];
                let is_hidden: BOOL = msg_send![old_view, isHidden];
                let _: () = msg_send![new_view, setHidden: is_hidden];
                let tooltip: id = msg_send![old_view, toolTip];
                if tooltip != nil {
                    let _: () = msg_send![new_view, setToolTip: tooltip];
                }
                let a11y_label: id = msg_send![old_view, accessibilityLabel];
                if a11y_label != nil {
                    let _: () = msg_send![new_view, setAccessibilityLabel: a11y_label];
                }
                let a11y_help: id = msg_send![old_view, accessibilityHelp];
                if a11y_help != nil {
                    let _: () = msg_send![new_view, setAccessibilityHelp: a11y_help];
                }
                let autoresizing: u64 = msg_send![old_view, autoresizingMask];
                let _: () = msg_send![new_view, setAutoresizingMask: autoresizing];
                let draws_bg: BOOL = msg_send![old_view, drawsBackground];
                let _: () = msg_send![new_view, setDrawsBackground: draws_bg];
                let bg_color: id = msg_send![old_view, backgroundColor];
                if bg_color != nil {
                    let _: () = msg_send![new_view, setBackgroundColor: bg_color];
                }
                let text_color: id = msg_send![old_view, textColor];
                if text_color != nil {
                    let _: () = msg_send![new_view, setTextColor: text_color];
                }
                let wants_layer: BOOL = msg_send![old_view, wantsLayer];
                if wants_layer == YES {
                    let old_layer: id = msg_send![old_view, layer];
                    let _: () = msg_send![new_view, setWantsLayer: YES];
                    if old_layer != nil {
                        let new_layer: id = msg_send![new_view, layer];
                        if new_layer != nil {
                            let layer_bg: *mut std::ffi::c_void =
                                msg_send![old_layer, backgroundColor];
                            let _: () = msg_send![new_layer, setBackgroundColor: layer_bg];
                        }
                    }
                }

                let window: id = msg_send![old_view, window];
                let was_focused = if window != nil {
                    let first: id = msg_send![window, firstResponder];
                    let editor: id = msg_send![old_view, currentEditor];
                    first != nil && (first == old_view || (editor != nil && first == editor))
                } else {
                    false
                };

                let delegate: id = msg_send![old_view, delegate];
                if delegate != nil {
                    let _: () = msg_send![old_view, setDelegate: nil];
                    let _: () = msg_send![new_view, setDelegate: delegate];
                }

                let superview: id = msg_send![old_view, superview];
                if superview != nil {
                    let _: () = msg_send![
                        superview,
                        addSubview: new_view,
                        positioned: 1i64,
                        relativeTo: old_view
                    ];
                    let _: () = msg_send![old_view, removeFromSuperview];
                }

                if was_focused && window != nil {
                    without_focus_bridge_echo(|| {
                        let _: BOOL = msg_send![window, makeFirstResponder: new_view];
                    });
                }

                release_object(old_view);
                new_view
                }
            };
            FILE_DROP_VIEWS.with(|map| {
                let mut map = map.borrow_mut();
                if let Some(id) = map.remove(&(old_view as usize)) {
                    map.insert(new_view as usize, id);
                }
            });
            NATIVE_DRAG_TARGET_VIEWS.with(|map| {
                let mut map = map.borrow_mut();
                if let Some(id) = map.remove(&(old_view as usize)) {
                    map.insert(new_view as usize, id);
                }
            });
            if let Some(entry) = self.widgets.get_mut(&widget_id) {
                entry.view = new_view;
            }
            Ok(())
        }
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        #[cfg(feature = "widgets-text")]
        if entry.kind != WidgetKind::RichText {
            return Err(GuiError::UnsupportedWidget("set_rich_text_runs"));
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = (entry, runs);
            Err(GuiError::UnsupportedWidget("set_rich_text_runs"))
        }
        #[cfg(feature = "widgets-text")]
        {
            let view = entry.view;
            let base_font_spec = self.rich_text_base_fonts.get(&widget_id).copied();
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let doc_view: id = msg_send![view, documentView];
                let text_view = if doc_view != nil { doc_view } else { view };
                let base_font = resolve_rich_text_base_font(base_font_spec);
                apply_rich_text_runs(text_view, base_font, runs);
            }
            Ok(())
        }
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        self.set_monospace(widget_id, monospace)
    }

    fn set_font(&mut self, widget_id: WidgetId, font: Option<&FontDescriptor>) -> GuiResult<()> {
        if let Some(descriptor) = font {
            descriptor
                .validate()
                .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
        let (kind, view) = {
            let entry = self.native(widget_id)?;
            (entry.kind, entry.view)
        };
        ensure_property(kind, WidgetProperty::Font)?;
        match font {
            Some(descriptor) => {
                self.widget_fonts.insert(widget_id, descriptor.clone());
                // SAFETY: AppKit stays on the main thread; view is live and descriptor_to_ns_font returns an autoreleased NSFont.
                unsafe {
                    let target = resolve_text_target(view);
                    let sel = sel!(setFont:);
                    let responds: bool = msg_send![target, respondsToSelector: sel];
                    if responds {
                        let ns_font = descriptor_to_ns_font(descriptor);
                        let _: () = msg_send![target, setFont: ns_font];
                    }
                }
            }
            None => {
                self.widget_fonts.remove(&widget_id);
                // SAFETY: AppKit stays on the main thread; view is live.
                unsafe {
                    reset_control_font(view);
                }
                self.apply_widget_theme(widget_id, kind, view);
            }
        }
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_spell_check(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        #[cfg(feature = "widgets-text")]
        if !matches!(entry.kind, WidgetKind::TextArea | WidgetKind::RichText) {
            return Err(GuiError::UnsupportedWidget("set_spell_check"));
        }
        #[cfg(not(feature = "widgets-text"))]
        {
            let _ = (entry, enabled);
            Err(GuiError::UnsupportedWidget("set_spell_check"))
        }
        #[cfg(feature = "widgets-text")]
        {
            let view = entry.view;
            // SAFETY: AppKit stays on main thread; scroll view and NSTextView doc view are live, and BOOL selector ABI matches.
            unsafe {
                let doc_view: id = msg_send![view, documentView];
                let text_view = if doc_view != nil { doc_view } else { view };
                let flag = if enabled { YES } else { NO };
                let _: () = msg_send![text_view, setContinuousSpellCheckingEnabled: flag];
            }
            Ok(())
        }
    }

    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::LabelAlignment)?;
        let align_val: i64 = match alignment {
            LabelAlignment::Left => 0,
            LabelAlignment::Right => 1,
            LabelAlignment::Center => 2,
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setAlignment: align_val];
        }
        Ok(())
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::LabelWrap)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let cell: id = msg_send![view, cell];
            match wrap {
                LabelWrap::None => {
                    let _: () = msg_send![cell, setWraps: false];
                    let _: () = msg_send![cell, setLineBreakMode: 2i64];
                }
                LabelWrap::Word | LabelWrap::WordChar => {
                    let _: () = msg_send![cell, setWraps: true];
                    let _: () = msg_send![cell, setLineBreakMode: 0i64];
                }
                LabelWrap::Char => {
                    let _: () = msg_send![cell, setWraps: true];
                    let _: () = msg_send![cell, setLineBreakMode: 1i64];
                }
            }
        }
        if !self.layout_managed.contains(&widget_id) {
            self.reflow_from(widget_id);
        } else {
            self.apply_frame(widget_id);
        }
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Checked)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        let companion = self.native(widget_id)?.companion;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setDoubleValue: value as f64];
            if let Some(field) = companion {
                // Mirror the stepper's (range-clamped) value.
                let _: () = msg_send![field, takeIntegerValueFrom: view];
            }
        }
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Range)?;
        let companion = self.native(widget_id)?.companion;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setMinValue: min as f64];
            let _: () = msg_send![view, setMaxValue: max as f64];
            if let Some(field) = companion {
                let _: () = msg_send![field, takeIntegerValueFrom: view];
            }
        }
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, _step: i32) -> GuiResult<()> {
        let (_view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::Step)?;
        #[cfg(feature = "widgets-range")]
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                WidgetKind::Slider => {
                    let _: () = msg_send![_view, setAltIncrementValue: _step as f64];
                }
                WidgetKind::SpinBox => {
                    let _: () = msg_send![_view, setIncrement: _step as f64];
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
        let _ = (view, index);
        #[cfg(any(
            feature = "widgets-choice",
            feature = "widgets-containers",
            feature = "widgets-data"
        ))]
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match kind {
                #[cfg(feature = "widgets-choice")]
                WidgetKind::ComboBox => {
                    let count: i64 = msg_send![view, numberOfItems];
                    if (index as i64) < count {
                        without_selection_echo(|| {
                            let _: () = msg_send![view, selectItemAtIndex: index as i64];
                            let value: id = msg_send![view, itemObjectValueAtIndex: index as i64];
                            if value != nil {
                                let _: () = msg_send![view, setStringValue: value];
                            }
                        });
                    }
                }
                #[cfg(feature = "widgets-containers")]
                WidgetKind::Tabs => {
                    // Only a real page index is selectable; AppKit
                    // raises `NSRangeException` (uncatchable from Rust) for
                    // anything else, while GTK/Win32 ignore it.
                    let items: i64 = msg_send![view, numberOfTabViewItems];
                    if (index as i64) < items {
                        let _: () = msg_send![view, selectTabViewItemAtIndex: index as i64];
                        self.pending_tab_selections.remove(&widget_id);
                    } else {
                        self.pending_tab_selections.insert(widget_id, index);
                    }
                }
                #[cfg(feature = "widgets-data")]
                WidgetKind::DataList | WidgetKind::ListView => {
                    let table =
                        collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                    let index_set = make_index_set(&[index]);
                    without_selection_echo(|| {
                        let _: () =
                            msg_send![table, selectRowIndexes: index_set, byExtendingSelection: NO];
                    });
                    let _: () = msg_send![table, scrollRowToVisible: index as i64];
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::MultiSelect => {
                    let table =
                        collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                    let index_set = make_index_set(&[index]);
                    without_selection_echo(|| {
                        let _: () =
                            msg_send![table, selectRowIndexes: index_set, byExtendingSelection: NO];
                    });
                    let _: () = msg_send![table, scrollRowToVisible: index as i64];
                }
                // The applicability row contains only the arms above.
                _ => {}
            }
        }
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = (widget_id, items);
            Err(GuiError::UnsupportedWidget("set_tab_items"))
        }
        #[cfg(feature = "widgets-containers")]
        {
            let (view, kind) = {
                let entry = self.native(widget_id)?;
                (entry.view, entry.kind)
            };
            ensure_property(kind, WidgetProperty::TabItems)?;
            self.tab_items.insert(widget_id, items.to_vec());
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                // Existing tab-view items are relabelled in place; pages are
                // created by `attach_view` (label-only items come from the
                // creation spec), matching the Win32/GTK label contract.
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
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::SelectedIndices)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // AppKit reports `MultiSelectionChanged` only while multiple
            // selection is allowed; the GTK lane switches to
            // `SelectionMode::Multiple` for a non-empty index set too.
            if !indices.is_empty() {
                let _: () = msg_send![table, setAllowsMultipleSelection: YES];
            }
            let index_set = make_index_set(indices);
            without_selection_echo(|| {
                let _: () = msg_send![table, selectRowIndexes: index_set, byExtendingSelection: NO];
            });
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if source || target {
                register_row_drag_type(table);
            }
            if source {
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_MOVE,
                    forLocal: YES
                ];
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_NONE,
                    forLocal: NO
                ];
            }
        }
        Ok(())
    }

    fn set_file_drop_target(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        let widget = self.native(widget_id)?;
        forget_file_drop_target(widget_id.0);
        if enabled {
            if widget.kind == WidgetKind::Window {
                FILE_DROP_WINDOWS.with(|windows| windows.borrow_mut().insert(widget_id.0));
            } else {
                let views = [
                    Some(widget.view),
                    widget.scroll_view,
                    widget.wrapper,
                    Some(widget.outer_view()),
                ];
                FILE_DROP_VIEWS.with(|map| {
                    let mut map = map.borrow_mut();
                    for view in views.into_iter().flatten().filter(|view| *view != nil) {
                        map.insert(view as usize, widget_id.0);
                    }
                });
            }
        }
        self.sync_file_drop_windows();
        Ok(())
    }

    fn drag_capabilities(&self) -> DragCapabilities {
        DragCapabilities {
            text: true,
            custom_mime: true,
            drop_feedback: true,
            preview: false,
        }
    }

    fn set_drag_source_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragSourceOptions,
    ) -> GuiResult<()> {
        let _widget = self.native(widget_id)?;
        if options.kinds.is_empty() {
            self.native_drag_sources.remove(&widget_id);
            NATIVE_DRAG_SOURCES.with(|sources| sources.borrow_mut().remove(&widget_id.0));
            if self.active_drag_source == Some(widget_id) {
                self.active_drag_source = None;
                ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
                if let Some(session) = self.active_drag_session.take() {
                    ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = None);
                    self.events.push_back(UiEvent::DragCancelled {
                        session,
                        reason: DropCancelReason::SourceRemoved,
                    });
                }
            }
            return Ok(());
        }

        self.native_drag_sources.insert(widget_id, options.clone());
        NATIVE_DRAG_SOURCES.with(|sources| {
            sources.borrow_mut().insert(widget_id.0, options.clone());
        });

        if let Some(table) = collection_view(widget_id) {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_COPY | NS_DRAG_OPERATION_MOVE,
                    forLocal: YES
                ];
                let _: () = msg_send![
                    table,
                    setDraggingSourceOperationMask: NS_DRAG_OPERATION_COPY,
                    forLocal: NO
                ];
            }
        }
        Ok(())
    }

    fn set_drag_target_options(
        &mut self,
        widget_id: WidgetId,
        options: &DragTargetOptions,
    ) -> GuiResult<()> {
        let (view, kind, scroll_view, wrapper, outer) = {
            let widget = self.native(widget_id)?;
            (
                widget.view,
                widget.kind,
                widget.scroll_view,
                widget.wrapper,
                widget.outer_view(),
            )
        };
        forget_native_drag_target(widget_id.0);
        self.native_drop_targets.remove(&widget_id);

        if options.kinds.is_empty() {
            if view != nil && kind != WidgetKind::Window {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live.
                unsafe {
                    let _: () = msg_send![view, unregisterDraggedTypes];
                }
            }
            self.sync_file_drop_windows();
            return Ok(());
        }

        self.native_drop_targets.insert(widget_id, options.clone());
        NATIVE_DRAG_TARGET_OPTIONS.with(|opts| {
            opts.borrow_mut().insert(widget_id.0, options.clone());
        });

        if kind == WidgetKind::Window {
            NATIVE_DRAG_TARGET_WINDOWS.with(|windows| windows.borrow_mut().insert(widget_id.0));
        } else {
            let views = [Some(view), scroll_view, wrapper, Some(outer)];
            NATIVE_DRAG_TARGET_VIEWS.with(|map| {
                let mut map = map.borrow_mut();
                for v in views.into_iter().flatten().filter(|v| *v != nil) {
                    map.insert(v as usize, widget_id.0);
                }
            });

            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let mut types: id = msg_send![class!(NSArray), array];
                for kind in &options.kinds {
                    match kind {
                        DragPayloadKind::Text => {
                            let text_type = make_nsstring(PASTEBOARD_TYPE_STRING);
                            types = msg_send![types, arrayByAddingObject: text_type];
                            release_object(text_type);
                        }
                        DragPayloadKind::Custom { mime } => {
                            let mime_type = make_nsstring(mime);
                            types = msg_send![types, arrayByAddingObject: mime_type];
                            release_object(mime_type);
                        }
                    }
                }
                for v in views.into_iter().flatten().filter(|v| *v != nil) {
                    let _: () = msg_send![v, registerForDraggedTypes: types];
                }
            }
        }
        self.sync_file_drop_windows();
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let kind = self.native(widget_id)?.kind;
        if let Some(entry) = self.widgets.get_mut(&widget_id) {
            entry.frame.width = width;
            entry.frame.height = height;
        }
        // Non-positive sizes are "no preference" (Win32/GTK parity): the
        // automatic flow sizes the widget again.
        if width > 0 && height > 0 {
            self.explicit_sizes.insert(widget_id, (width, height));
        } else {
            self.explicit_sizes.remove(&widget_id);
        }
        self.apply_frame_with_split_sync(widget_id, true, false);
        if kind == WidgetKind::Window {
            self.events.retain(|event| {
                !matches!(event, UiEvent::WindowResized { widget_id: ev_id, .. } if *ev_id == widget_id)
            });
        }
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_layout_size(
        &mut self,
        widget_id: WidgetId,
        width: i32,
        height: i32,
        _expand_width: bool,
        _expand_height: bool,
    ) -> GuiResult<()> {
        if self.is_tab_page(widget_id) {
            return Ok(());
        }
        // App geometry from `set_size` wins over the shared layout pass, as
        // on Win32 and GTK. Without this guard `compute_layout` re-flowed
        // every explicitly placed example (gui_background_tasks, gui_access,
        // gui_calendar_planner) into one vertical stack.
        if self.explicit_sizes.contains_key(&widget_id) {
            return Ok(());
        }
        if self.has_scrolling_ancestor(widget_id) {
            return Ok(());
        }
        // Anchored widgets that were not asked to expand keep their natural
        // or minimum size. The shared layout pass otherwise stretches
        // TextInputs across the remaining row, flushing them to the window
        // edge and clipping the focus ring (gui_taborder, M6).
        if self.explicit_positions.contains(&widget_id) && !_expand_width && !_expand_height {
            let floor = self.min_sizes.get(&widget_id).copied().unwrap_or((0, 0));
            let Some(entry) = self.widgets.get(&widget_id) else {
                return Err(GuiError::WidgetNotFound(widget_id.0));
            };
            let (leaf_w, leaf_h) = self.leaf_size(entry);
            let width = entry.frame.width.max(leaf_w).max(floor.0);
            let height = entry.frame.height.max(leaf_h).max(floor.1);
            if let Some(entry) = self.widgets.get_mut(&widget_id) {
                entry.frame.width = width;
                entry.frame.height = height;
            }
            self.apply_frame(widget_id);
            return Ok(());
        }
        let height = if self.compacted_toolbar_hosts.contains(&widget_id) {
            0
        } else {
            height
        };
        let is_scroll_container = self
            .widgets
            .get(&widget_id)
            .is_some_and(|e| e.scroll_view.is_some() && (e.scroll_vertical || e.scroll_horizontal));
        let entry = self
            .widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        entry.frame.width = width;
        entry.frame.height = height;
        self.layout_managed.insert(widget_id);
        self.apply_frame(widget_id);
        if is_scroll_container {
            self.reflow_tree(widget_id);
        }
        self.compact_toolbar_hosts(widget_id);
        if let Some(page_id) = self.enclosing_tab_page(widget_id) {
            self.fit_tab_page_subtree(page_id);
        }
        Ok(())
    }

    /// Records a layout size floor for a widget.
    ///
    /// `Self::preferred_size` sizes an auto-sized flow child from its
    /// natural/extent size, so a widget the app sized *only* with a minimum
    /// fell back to that natural size on this lane. The floor stored here is
    /// applied by `plan_flow` as `max(preferred, minimum)` per axis and is
    /// never undercut by the cross-axis cap or the main-axis shrink,
    /// mirroring the Win32 plan. `(0, 0)` clears the floor.
    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        self.native(widget_id)?;
        if width == 0 && height == 0 {
            self.min_sizes.remove(&widget_id);
        } else {
            self.min_sizes
                .insert(widget_id, (width.max(0), height.max(0)));
        }
        self.reflow_from(widget_id);
        Ok(())
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let entry = self.widgets.get(&widget_id)?;
        let is_none_container = entry.kind == WidgetKind::Container || {
            #[cfg(feature = "widgets-containers")]
            {
                matches!(entry.kind, WidgetKind::GroupBox | WidgetKind::SplitPane)
            }
            #[cfg(not(feature = "widgets-containers"))]
            {
                false
            }
        };
        if is_none_container {
            return None;
        }
        if entry.kind == WidgetKind::Toolbar {
            return Some((0, 0));
        }
        #[cfg(feature = "widgets-containers")]
        if entry.kind == WidgetKind::Tabs {
            return Some((self.leaf_size(entry).0, 30));
        }
        #[cfg(feature = "widgets-text")]
        if entry.kind == WidgetKind::RichText {
            return None;
        }
        #[cfg(feature = "widgets-canvas")]
        if entry.kind == WidgetKind::Canvas {
            return None;
        }
        Some(self.leaf_size(entry))
    }

    fn set_combo_box_items(&mut self, widget_id: WidgetId, _items: &[String]) -> GuiResult<()> {
        let native = self.native(widget_id)?;
        #[cfg(feature = "widgets-choice")]
        {
            if native.kind != WidgetKind::ComboBox {
                return Err(GuiError::UnsupportedWidget("set_combo_box_items"));
            }
            let view = native.view;
            // SAFETY: The caller keeps AppKit work on the main thread; native objects and borrows stay live, selectors match their ABI, and pointer/Retained/autorelease ownership contracts are upheld.
            unsafe {
                without_selection_echo(|| {
                    let prev_index: i64 = msg_send![view, indexOfSelectedItem];
                    populate_combo_items(view, _items);
                    if !_items.is_empty() {
                        let target_index = if prev_index >= 0 && (prev_index as usize) < _items.len()
                        {
                            prev_index as usize
                        } else {
                            0
                        };
                        let _: () = msg_send![view, selectItemAtIndex: target_index as i64];
                        let value = make_nsstring(&_items[target_index]);
                        let _: () = msg_send![view, setStringValue: value];
                        release_object(value);
                    } else {
                        let empty = make_nsstring("");
                        let _: () = msg_send![view, setStringValue: empty];
                        release_object(empty);
                    }
                });
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = native;
            Err(GuiError::UnsupportedWidget("set_combo_box_items"))
        }
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataListItems)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let update = with_collection(widget_id, |entry| {
            // The columned contract owns its own rows; these
            // items stay ready for when an empty column list returns the
            // widget to the shipped single-column contract, where they are
            // the display rows a keyed apply splices.
            if let CollectionRows::List {
                items: slot,
                columns,
                ..
            } = &mut entry.rows
            {
                let update = if columns.is_empty() {
                    match row_splice(&single_cell_rows(slot), &single_cell_rows(items)) {
                        Some(splice) => FlatRowsUpdate::Splice(splice),
                        None => FlatRowsUpdate::Noop,
                    }
                } else {
                    // The columned display reads `list_rows`, not these items.
                    FlatRowsUpdate::Noop
                };
                *slot = items.to_vec();
                update
            } else {
                entry.rows = CollectionRows::List {
                    items: items.to_vec(),
                    columns: Vec::new(),
                    rows: Vec::new(),
                };
                FlatRowsUpdate::Reload
            }
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            apply_flat_rows_update(table, update);
        }
        Ok(())
    }

    fn set_list_columns(&mut self, widget_id: WidgetId, columns: &[ColumnSpec]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ListViewColumns)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.rows.set_list_columns(columns.to_vec());
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // The shared column model drives the native columns: one
            // `NSTableColumn` per `ColumnSpec` with its identifier, title and
            // width, plus the header view that renders the titles.
            refresh_columns(widget_id, table);
        }
        Ok(())
    }

    fn set_list_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ListViewRows)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.rows.set_list_rows(rows.to_vec());
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![table, reloadData];
        }
        Ok(())
    }

    fn set_row_icons(&mut self, widget_id: WidgetId, icons: &[Option<IconRole>]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::RowIcons)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.row_icons = icons.to_vec();
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; table is the live NSTableView owned by this backend.
        unsafe {
            let _: () = msg_send![table, reloadData];
        }
        Ok(())
    }

    fn clear_selection(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ClearSelection)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.selection.clear();
            entry.selection_gesture.reset(&entry.selection);
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // AppKit clears programmatically through the action shape; the
            // delegate then reports the cleared selection like a user click.
            let _: () = msg_send![table, deselectAll: nil];
            let _: () = msg_send![table, setNeedsDisplay: YES];
        }
        Ok(())
    }

    fn visible_anchor_index(&self, widget_id: WidgetId) -> GuiResult<Option<usize>> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::VisibleAnchor)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // The topmost row intersecting the visible rectangle; a table
            // showing no rows answers `None` instead of guessing an index.
            let visible: NSRect = msg_send![table, visibleRect];
            let rows: NSRange = msg_send![table, rowsInRect: visible];
            if rows.length == 0 {
                return Ok(None);
            }
            Ok(Some(rows.location as usize))
        }
    }

    fn scroll_to_row(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::VisibleAnchor)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![table, scrollRowToVisible: index as i64];
        }
        Ok(())
    }

    fn rows_end_visible(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::VisibleAnchor)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; the table is backend-owned and both selectors return scalar geometry/count values.
        unsafe {
            let count: i64 = msg_send![table, numberOfRows];
            if count <= 0 {
                return Ok(false);
            }
            let visible: NSRect = msg_send![table, visibleRect];
            let rows: NSRange = msg_send![table, rowsInRect: visible];
            Ok(rows.location.saturating_add(rows.length) >= count as usize)
        }
    }

    fn apply_row_delta(
        &mut self,
        widget_id: WidgetId,
        ops: &[native_gui_core::widgets::RowOp],
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        #[cfg(any(feature = "widgets-data", feature = "widgets-choice"))]
        {
            match kind {
                #[cfg(feature = "widgets-data")]
                WidgetKind::DataGrid => {
                    ensure_property(kind, WidgetProperty::DataGridRows)?;
                }
                #[cfg(feature = "widgets-data")]
                WidgetKind::DataList => {
                    ensure_property(kind, WidgetProperty::DataListItems)?;
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::MultiSelect => {
                    ensure_property(kind, WidgetProperty::DataListItems)?;
                }
                #[cfg(feature = "widgets-data")]
                WidgetKind::ListView => {
                    let is_columned =
                        with_collection(widget_id, |entry| !entry.rows.list_columns().is_empty())
                            .unwrap_or(false);
                    if is_columned {
                        ensure_property(kind, WidgetProperty::ListViewRows)?;
                    } else {
                        ensure_property(kind, WidgetProperty::DataListItems)?;
                    }
                }
                _ => return Err(GuiError::UnsupportedWidget("apply_row_delta")),
            }

            let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;

            with_collection(widget_id, |entry| match &mut entry.rows {
                CollectionRows::Grid { rows, model } => {
                    *model = None;
                    native_gui_core::widgets::apply_row_ops_to_cells(rows, ops);
                    let row_count = rows.len();
                    let col_count = rows.first().map_or(0, |r| r.len());
                    entry
                        .selection
                        .retain(|&(r, c)| r < row_count && c < col_count);
                    entry.selection_gesture.reset(&entry.selection);
                }
                CollectionRows::List {
                    items,
                    columns,
                    rows,
                } => {
                    if columns.is_empty() {
                        native_gui_core::widgets::apply_row_ops_to_items(items, ops);
                    } else {
                        native_gui_core::widgets::apply_row_ops_to_cells(rows, ops);
                    }
                }
                _ => {}
            })
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;

            if table == nil {
                return Ok(());
            }

            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                if ops
                    .iter()
                    .any(|op| matches!(op, native_gui_core::widgets::RowOp::Reorder { .. }))
                {
                    let _: () = msg_send![table, reloadData];
                } else {
                    let column_count: u64 = msg_send![table, numberOfColumns];
                    let all_columns: id = msg_send![class!(NSMutableIndexSet), indexSet];
                    for c in 0..column_count {
                        let _: () = msg_send![all_columns, addIndex: c];
                    }

                    let _: () = msg_send![table, beginUpdates];
                    for op in ops {
                        match op {
                            native_gui_core::widgets::RowOp::Insert { index, .. } => {
                                let idx_set = make_index_set(&[*index]);
                                let _: () = msg_send![
                                    table,
                                    insertRowsAtIndexes: idx_set,
                                    withAnimation: NS_TABLE_ANIMATION_NONE
                                ];
                            }
                            native_gui_core::widgets::RowOp::Remove { index, .. } => {
                                let idx_set = make_index_set(&[*index]);
                                let _: () = msg_send![
                                    table,
                                    removeRowsAtIndexes: idx_set,
                                    withAnimation: NS_TABLE_ANIMATION_NONE
                                ];
                            }
                            native_gui_core::widgets::RowOp::Update { index, .. } => {
                                let idx_set = make_index_set(&[*index]);
                                let _: () = msg_send![
                                    table,
                                    reloadDataForRowIndexes: idx_set,
                                    columnIndexes: all_columns
                                ];
                            }
                            native_gui_core::widgets::RowOp::Move {
                                from_index,
                                to_index,
                                ..
                            } => {
                                let _: () = msg_send![
                                    table,
                                    moveRowAtIndex: *from_index as i64,
                                    toIndex: *to_index as i64
                                ];
                            }
                            native_gui_core::widgets::RowOp::Reorder { .. } => unreachable!(),
                        }
                    }
                    let _: () = msg_send![table, endUpdates];
                }
            }

            Ok(())
        }
        #[cfg(not(any(feature = "widgets-data", feature = "widgets-choice")))]
        {
            let _ = (widget_id, ops, kind);
            Err(GuiError::UnsupportedWidget("apply_row_delta"))
        }
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridRows)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let update = with_collection(widget_id, |entry| {
            let columns_changed =
                entry.rows.column_count() != rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            if let CollectionRows::Grid { rows: slot, model } = &mut entry.rows {
                // Column rebuilds refresh AppKit's row cache; inserting a
                // splice afterward would count those rows a second time.
                let update = if model.is_some() || columns_changed {
                    *model = None;
                    FlatRowsUpdate::Reload
                } else {
                    match row_splice(slot.as_slice(), &rows) {
                        Some(splice) => FlatRowsUpdate::Splice(splice),
                        None => FlatRowsUpdate::Noop,
                    }
                };
                *slot = rows.as_ref().clone();
                let row_count = slot.len();
                let col_count = slot.first().map_or(0, |r| r.len());
                entry
                    .selection
                    .retain(|&(r, c)| r < row_count && c < col_count);
                entry.selection_gesture.reset(&entry.selection);
                update
            } else {
                let row_count = rows.len();
                let col_count = rows.first().map_or(0, |r| r.len());
                entry.rows = CollectionRows::Grid {
                    rows: rows.as_ref().clone(),
                    model: None,
                };
                entry
                    .selection
                    .retain(|&(r, c)| r < row_count && c < col_count);
                entry.selection_gesture.reset(&entry.selection);
                FlatRowsUpdate::Reload
            }
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match update {
                FlatRowsUpdate::Splice(splice) => {
                    // The column count can follow the widest row, so refresh
                    // the columns before splicing the row data.
                    sync_columns(widget_id, table);
                    apply_flat_rows_update(table, FlatRowsUpdate::Splice(splice));
                }
                FlatRowsUpdate::Reload => refresh_columns(widget_id, table),
                FlatRowsUpdate::Noop => {}
            }
        }
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn native_gui_core::widgets::DataGridModel>,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridModel)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            let row_count = model.row_count();
            let col_count = model.col_count();
            entry.rows = CollectionRows::Grid {
                rows: Vec::new(),
                model: Some(model),
            };
            entry
                .selection
                .retain(|&(r, c)| r < row_count && c < col_count);
            entry.selection_gesture.reset(&entry.selection);
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let spacing: NSSize = msg_send![table, intercellSpacing];
            let target_w = (f64::from(width) - spacing.width).max(1.0);
            let identifier = make_nsstring(&column_identifier(col));
            let column: id = msg_send![table, tableColumnWithIdentifier: identifier];
            release_object(identifier);
            if column != nil {
                let _: () = msg_send![column, setWidth: target_w];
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
            // native frozen-column support to map this to faithfully.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::DataGridSelection)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| {
            entry.selection.clear();
            for &(r, c) in selection {
                entry.selection.insert((r, c));
            }
            entry.selection_gesture.reset(&entry.selection);
        })
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![table, setNeedsDisplay: YES];
            let _: () = msg_send![table, reloadData];
        }
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::TreeItems)?;
        let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        with_collection(widget_id, |entry| entry.set_tree_model(items))
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![table, reloadData];
            let _: () = msg_send![table, expandItem: nil, expandChildren: YES];
        }
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        self.native(widget_id)?;
        if let Some(entry) = self.widgets.get_mut(&widget_id) {
            entry.frame.x = x;
            entry.frame.y = y;
        }
        // The container origin is not an absolute anchor (Win32/GTK parity):
        // `Ui::compute_layout` emits `(0, 0)` for nodes it leaves to the
        // native container, so only non-origin positions pin the widget.
        if x != 0 || y != 0 {
            self.explicit_positions.insert(widget_id);
        } else {
            self.explicit_positions.remove(&widget_id);
        }
        self.apply_frame_with_split_sync(widget_id, true, false);
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_layout_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        if self.is_tab_page(widget_id) {
            return Ok(());
        }
        // `set_position` pins a widget; the layout pass must not move it
        // (Win32 `explicit_positions` parity).
        if self.explicit_positions.contains(&widget_id) {
            return Ok(());
        }
        if self.has_scrolling_ancestor(widget_id) {
            return Ok(());
        }
        if let Some(parent_id) = self.widgets.get(&widget_id).and_then(|e| e.parent) {
            if let Some(parent_entry) = self.widgets.get(&parent_id) {
                #[cfg(feature = "widgets-containers")]
                if parent_entry.kind == WidgetKind::SplitPane
                    && self.explicit_sizes.contains_key(&widget_id)
                {
                    return Ok(());
                }
                let _ = parent_entry;
            }
        }
        let entry = self
            .widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        entry.frame.x = x;
        entry.frame.y = y;
        self.layout_managed.insert(widget_id);
        self.apply_frame(widget_id);
        if let Some(page_id) = self.enclosing_tab_page(widget_id) {
            self.fit_tab_page_subtree(page_id);
        }
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let (view, kind, outer) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind, entry.wrapper.unwrap_or(entry.view))
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
            #[cfg(feature = "widgets-text")]
            if matches!(kind, WidgetKind::TextArea | WidgetKind::RichText) {
                // `NSTextView` paints its own opaque background over any
                // layer color, so color the text view itself.
                let ns_color = make_ns_color(color);
                let text: id = msg_send![view, documentView];
                for target in [view, text] {
                    if target != nil {
                        let _: () = msg_send![target, setDrawsBackground: YES];
                        let _: () = msg_send![target, setBackgroundColor: ns_color];
                    }
                }
                // Labels already pick a readable fill contrast; text areas
                // used to keep AppKit's default black, which vanished on a
                // dark purple fill (gui_widget_background_colors).
                if text != nil {
                    apply_contrasting_label_text(text, color);
                }
                return Ok(());
            }
            // AppKit views have no background color of their own, so the color
            // is applied to a layer-backed view (mirrors the Mock/Win32
            // behaviour of painting behind the widget). Composites such as the
            // SpinBox paint their wrapper so the whole control is covered.
            apply_view_background(outer, color)?;
            // A label given a fill but no text color kept AppKit's default
            // label color, so black text vanished on a dark fill
            // (gui_tray_icon). Pick the readable text color, like Win32.
            if kind == WidgetKind::Label {
                apply_contrasting_label_text(view, color);
            }
            Ok(())
        }
    }

    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme = Some(theme.clone());
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
            self.sync_rich_text_base_font_after_theme(widget_id, kind);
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match theme_override {
                ThemeOverride::Background(color) => apply_view_background(view, color)?,
                ThemeOverride::Foreground(color) => {
                    if !theme_text_kind(kind) {
                        return Err(GuiError::UnsupportedWidget("set_theme_override"));
                    }
                    let text = make_ns_color(color);
                    apply_control_text_color(view, text);
                }
                ThemeOverride::FontSize(size) => {
                    if !theme_text_kind(kind) && !is_control(kind) {
                        #[cfg(feature = "widgets-data")]
                        let is_data_grid = kind == WidgetKind::DataGrid;
                        #[cfg(not(feature = "widgets-data"))]
                        let is_data_grid = false;
                        if !is_data_grid {
                            return Err(GuiError::UnsupportedWidget("set_theme_override"));
                        }
                    }
                    #[cfg(feature = "widgets-data")]
                    if kind == WidgetKind::DataGrid {
                        if let Some(table) = collection_view(widget_id) {
                            let base_font = grid_cell_base_font(table);
                            let font = font_with_traits(base_font, f64::from(size), false, false);
                            if font != nil {
                                let _: () = msg_send![table, setFont: font];
                            }
                        }
                    } else {
                        apply_control_font(view, size);
                    }
                    #[cfg(not(feature = "widgets-data"))]
                    apply_control_font(view, size);
                    #[cfg(feature = "widgets-text")]
                    if kind == WidgetKind::RichText {
                        self.rich_text_base_fonts
                            .insert(widget_id, RichTextBaseFont::System(f64::from(size)));
                    }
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            clear_view_background(view);
            if theme_text_kind(kind) {
                let text: id = msg_send![class!(NSColor), controlTextColor];
                apply_control_text_color(view, text);
            }
            if theme_text_kind(kind) || is_control(kind) {
                reset_control_font(view);
                #[cfg(feature = "widgets-text")]
                if kind == WidgetKind::RichText {
                    let size: f64 = msg_send![class!(NSFont), systemFontSize];
                    self.rich_text_base_fonts
                        .insert(widget_id, RichTextBaseFont::System(size));
                }
            }
            if kind == WidgetKind::Window {
                let background: id = msg_send![class!(NSColor), windowBackgroundColor];
                let _: () = msg_send![view, setBackgroundColor: background];
            }
        }
        // Fall back to the active theme so clearing an override never leaves
        // the widget unstyled.
        self.apply_widget_theme(widget_id, kind, view);
        if let Some(font) = self.widget_fonts.get(&widget_id) {
            // SAFETY: AppKit stays on the main thread; view is live and descriptor_to_ns_font returns an autoreleased NSFont.
            unsafe {
                let target = resolve_text_target(view);
                if target != nil {
                    let ns_font = descriptor_to_ns_font(font);
                    let _: () = msg_send![target, setFont: ns_font];
                }
            }
        }
        self.sync_rich_text_base_font_after_theme(widget_id, kind);
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        #[cfg(not(feature = "widgets-containers"))]
        {
            let _ = (widget_id, level);
            Err(GuiError::UnsupportedWidget("set_alert_level"))
        }
        #[cfg(feature = "widgets-containers")]
        {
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
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ImageSource)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        ensure_property(self.kind_of(widget_id)?, WidgetProperty::ColorDialogData)?;
        COLOR_DIALOG_DATA.with(|map| map.borrow_mut().insert(widget_id.0, data.clone()));
        Ok(())
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        ensure_property(self.kind_of(widget_id)?, WidgetProperty::FontDialogData)?;
        FONT_DIALOG_DATA.with(|map| map.borrow_mut().insert(widget_id.0, data.clone()));
        Ok(())
    }

    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ButtonIcon)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match icon {
                Some(role) => {
                    let Some(image) = cocoa_stock_image(role) else {
                        return Err(native_gui_core::artprov::unsupported_native_icon(
                            role,
                            IconSize::Small,
                            "no AppKit SF Symbol or NSImageName asset for this role",
                        ));
                    };
                    // Scale down if larger than button bounds (NSImageScaleProportionallyDown).
                    let _: () = msg_send![view, setImageScaling: 0usize];
                    // Constrain button icon copy to a maximum of 16x16 points so it
                    // never exceeds standard button bounds (e.g. 30px buttons in gui_folder_watcher).
                    let copy: id = msg_send![image, copy];
                    if copy != nil {
                        let cur_size: NSSize = msg_send![copy, size];
                        let max_dim = 16.0f64;
                        if cur_size.width > max_dim || cur_size.height > max_dim {
                            let scale = (max_dim / cur_size.width).min(max_dim / cur_size.height);
                            let new_size =
                                NSSize::new(cur_size.width * scale, cur_size.height * scale);
                            let _: () = msg_send![copy, setSize: new_size];
                        }
                        let _: () = msg_send![view, setImage: copy];
                        release_object(copy);
                    } else {
                        let _: () = msg_send![view, setImage: image];
                    }
                    // Keep the button title visible beside the art: the icon
                    // is additive, like the GTK/Win32 mappings. A button with
                    // no title (or a title that is only a decorative glyph)
                    // shows the art alone, centred.
                    apply_button_image_title(view);
                }
                None => {
                    let _: () = msg_send![view, setImage: nil];
                }
            }
        }
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::ImageFit)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { set_native_image_fit(view, fit) };
        Ok(())
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CalendarDates)?;
        if dates.is_empty() {
            return Err(GuiError::UnsupportedCapability(
                "calendar_empty_selection".to_owned(),
            ));
        }
        if dates.len() > 1 {
            return Err(GuiError::UnsupportedCapability(
                "calendar_multiple_selection".to_owned(),
            ));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let native_date = unsafe { appkit_calendar_date(dates[0])? };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setDateValue: native_date];
        }
        CALENDAR_VISIBLE_MONTHS.with(|months| {
            months
                .borrow_mut()
                .insert(widget_id.0, (dates[0].year, dates[0].month));
        });
        Ok(())
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CalendarBounds)?;
        if let (Some(min), Some(max)) = (min_date, max_date) {
            if min > max {
                return Err(GuiError::Backend(
                    "Minimum calendar date must not exceed maximum date".to_owned(),
                ));
            }
        }
        let min_date: id = match min_date {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            Some(date) => unsafe { appkit_calendar_date(date)? },
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            None => unsafe { msg_send![class!(NSDate), distantPast] },
        };
        let max_date: id = match max_date {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            Some(date) => unsafe { appkit_calendar_date(date)? },
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            None => unsafe { msg_send![class!(NSDate), distantFuture] },
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setMinDate: min_date];
            let _: () = msg_send![view, setMaxDate: max_date];
        }
        Ok(())
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CalendarFirstDayOfWeek)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { apply_calendar_first_day(view, first_day) }
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        let (_, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::CalendarSelectionMode)?;
        if mode != CalendarSelectionMode::Single {
            return Err(GuiError::UnsupportedCapability(
                "calendar_selection_mode".to_owned(),
            ));
        }
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        ensure_property(kind, WidgetProperty::DateValue)?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::SplitPane {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // Other containers feed the automatic flow, which an app's
        // `Ui::compute_layout` still overrides through explicit geometry.
        self.container_directions.insert(widget_id, direction);
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::SplitPane && self.layout_managed.contains(&widget_id) {
            self.reflow_split(widget_id);
        }
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_container_wrap(&mut self, widget_id: WidgetId, wrap: ContainerWrap) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        ensure_property(entry.kind, WidgetProperty::ContainerWrap)?;
        self.container_wraps.insert(widget_id, wrap);
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let (view, existing_scroll) = {
            let entry = self.native(widget_id)?;
            ensure_property(entry.kind, WidgetProperty::ContainerScroll)?;
            (entry.view, entry.scroll_view)
        };
        let enabled = vertical || horizontal;
        let scroll_vertical_was_enabled = self.native(widget_id)?.scroll_vertical;
        if enabled && existing_scroll.is_none() {
            let frame = self.native(widget_id)?.frame;
            let rect = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(frame.width as f64, frame.height as f64),
            );
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let scroll: id = msg_send![class!(NSScrollView), alloc];
                let scroll: id = msg_send![scroll, initWithFrame: rect];
                if scroll == nil {
                    return Err(GuiError::Backend(
                        "macOS backend: NSScrollView could not be created for container".to_owned(),
                    ));
                }
                let superview: id = msg_send![view, superview];
                let _: () = msg_send![scroll, setAutohidesScrollers: YES];
                let _: () = msg_send![
                    scroll,
                    setHasVerticalScroller: if vertical { YES } else { NO }
                ];
                let _: () = msg_send![
                    scroll,
                    setHasHorizontalScroller: if horizontal { YES } else { NO }
                ];
                let _: () = msg_send![scroll, setDrawsBackground: NO];
                let _: () = msg_send![view, setFrameOrigin: NSPoint::new(0.0, 0.0)];
                let _: () = msg_send![scroll, setDocumentView: view];
                if superview != nil {
                    let _: () = msg_send![superview, addSubview: scroll];
                }
                if let Some(entry) = self.widgets.get_mut(&widget_id) {
                    entry.scroll_view = Some(scroll);
                }
            }
        } else if !enabled {
            if let Some(scroll) = existing_scroll {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                unsafe {
                    let superview: id = msg_send![scroll, superview];
                    let _: () = msg_send![scroll, setDocumentView: nil];
                    let _: () = msg_send![scroll, removeFromSuperview];
                    if superview != nil {
                        let _: () = msg_send![superview, addSubview: view];
                    }
                    release_object(scroll);
                }
                if let Some(entry) = self.widgets.get_mut(&widget_id) {
                    entry.scroll_view = None;
                }
            }
        } else if let Some(scroll) = existing_scroll {
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let _: () = msg_send![
                    scroll,
                    setHasVerticalScroller: if vertical { YES } else { NO }
                ];
                let _: () = msg_send![
                    scroll,
                    setHasHorizontalScroller: if horizontal { YES } else { NO }
                ];
            }
        }
        if let Some(entry) = self.widgets.get_mut(&widget_id) {
            entry.scroll_vertical = vertical;
            entry.scroll_horizontal = horizontal;
        }
        self.apply_frame(widget_id);
        if vertical && !scroll_vertical_was_enabled {
            self.scroll_container_to_top(widget_id);
        }
        Ok(())
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ContainerGap)?;
        // The automatic flow spaces children by this gap; the shared
        // layout sync in `Ui::set_container_gap` covers computed layouts.
        self.container_gaps.insert(widget_id, gap.max(0));
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ContainerPadding)?;
        // See `set_container_gap`: the flow insets its content by this.
        self.container_paddings.insert(widget_id, padding.max(0));
        self.reflow_from(widget_id);
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ToolbarItems)?;
        self.apply_toolbar_items(widget_id, items, ToolbarOrientation::Horizontal)
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::ToolbarOrientation)?;
        if orientation == ToolbarOrientation::Vertical {
            // AppKit has no vertical toolbar; horizontal is the
            // only orientation and needs no native call.
            return Err(GuiError::UnsupportedCapability(
                "toolbar_vertical".to_owned(),
            ));
        }
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        #[cfg(feature = "widgets-canvas")]
        {
            let kind = self.kind_of(widget_id)?;
            ensure_property(kind, WidgetProperty::DrawDemoCube)?;
            if matches!(kind, WidgetKind::MetalCanvas | WidgetKind::GpuCanvas) {
                let handle = METAL_CANVAS_HANDLES.with(|handles| {
                    handles
                        .borrow()
                        .get(&widget_id.0)
                        .copied()
                        .ok_or(GuiError::WidgetNotFound(widget_id.0))
                })?;
                if handle.ca_metal_layer != 0 && handle.mtl_device != 0 {
                    // SAFETY: AppKit and Metal stay on the main thread; receivers are live and selector ABIs match.
                    unsafe {
                        let layer = handle.ca_metal_layer as id;
                        let device = handle.mtl_device as id;
                        let drawable: id = msg_send![layer, nextDrawable];
                        if drawable != nil {
                            let texture: id = msg_send![drawable, texture];
                            if texture != nil {
                                let pass_desc: id = msg_send![
                                    class!(MTLRenderPassDescriptor),
                                    renderPassDescriptor
                                ];
                                let color_attachments: id = msg_send![pass_desc, colorAttachments];
                                let attachment: id =
                                    msg_send![color_attachments, objectAtIndexedSubscript: 0usize];
                                let _: () = msg_send![attachment, setTexture: texture];
                                let _: () = msg_send![attachment, setLoadAction: 2u64];
                                let _: () = msg_send![attachment, setStoreAction: 1u64];
                                let queue: id = msg_send![device, newCommandQueue];
                                if queue != nil {
                                    let cmd_buf: id = msg_send![queue, commandBuffer];
                                    let encoder: id = msg_send![
                                        cmd_buf,
                                        renderCommandEncoderWithDescriptor: pass_desc
                                    ];
                                    let _: () = msg_send![encoder, endEncoding];
                                    let _: () = msg_send![cmd_buf, presentDrawable: drawable];
                                    let _: () = msg_send![cmd_buf, commit];
                                    release_object(queue);
                                }
                            }
                        }
                    }
                }
                Ok(())
            } else {
                Err(Self::not_implemented("draw_demo_cube"))
            }
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            Err(GuiError::UnsupportedWidget("draw_demo_cube"))
        }
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &native_gui_core::CanvasScene,
    ) -> GuiResult<()> {
        #[cfg(feature = "widgets-canvas")]
        {
            let (view, kind) = {
                let entry = self.native(widget_id)?;
                (entry.view, entry.kind)
            };
            ensure_property(kind, WidgetProperty::CanvasScene)?;
            CANVAS_SCENES.with(|scenes| scenes.borrow_mut().insert(widget_id.0, scene.clone()));
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                // Replaying happens in the view's `drawRect:` override.
                let _: () = msg_send![view, setNeedsDisplay: YES];
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            let _ = scene;
            Err(GuiError::UnsupportedWidget("set_canvas_scene"))
        }
    }

    fn set_canvas_surface(
        &mut self,
        widget_id: WidgetId,
        surface: &native_gui_core::CanvasSurface,
    ) -> GuiResult<()> {
        #[cfg(feature = "widgets-canvas")]
        {
            let (view, kind) = {
                let entry = self.native(widget_id)?;
                (entry.view, entry.kind)
            };
            ensure_property(kind, WidgetProperty::CanvasSurface)?;
            CANVAS_SURFACES
                .with(|surfaces| surfaces.borrow_mut().insert(widget_id.0, surface.clone()));
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                // Replaying happens in the view's `drawRect:` override.
                let _: () = msg_send![view, setNeedsDisplay: YES];
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            let _ = surface;
            Err(GuiError::UnsupportedWidget("set_canvas_surface"))
        }
    }

    fn native_window_handle(
        &self,
        window_id: WidgetId,
    ) -> GuiResult<native_gui_core::window_handle::NativeWindowHandle> {
        let Some(entry) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        if entry.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("native_window_handle"));
        }
        // SAFETY: Called on the AppKit main thread; the retained entry is a live NSWindow, and contentView returns its (possibly nil) content NSView, which is nil-checked below.
        let content: id = unsafe { msg_send![entry.view, contentView] };
        if content == nil {
            return Err(GuiError::Backend(
                "NSWindow has no content view yet".to_owned(),
            ));
        }
        Ok(native_gui_core::window_handle::NativeWindowHandle::AppKit {
            ns_view: content as usize,
        })
    }

    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::NativeHandle)?;
        Err(Self::not_implemented("native_handle"))
    }

    fn metal_canvas_handle(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<native_gui_core::ui::MetalCanvasHandle> {
        #[cfg(feature = "widgets-canvas")]
        {
            let kind = self.kind_of(widget_id)?;
            ensure_property(kind, WidgetProperty::MetalHandle)?;
            METAL_CANVAS_HANDLES.with(|handles| {
                handles
                    .borrow()
                    .get(&widget_id.0)
                    .copied()
                    .ok_or(GuiError::WidgetNotFound(widget_id.0))
            })
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            Err(GuiError::UnsupportedWidget("get_metal_canvas_handle"))
        }
    }

    fn native_canvas_window_handle(
        &self,
        widget_id: WidgetId,
    ) -> GuiResult<native_gui_core::window_handle::NativeWindowHandle> {
        #[cfg(feature = "widgets-canvas")]
        {
            let kind = self.kind_of(widget_id)?;
            if !matches!(kind, WidgetKind::MetalCanvas | WidgetKind::GpuCanvas) {
                return Err(GuiError::UnsupportedWidget("native_canvas_window_handle"));
            }
            let ns_view = METAL_CANVAS_HANDLES.with(|handles| {
                handles
                    .borrow()
                    .get(&widget_id.0)
                    .map(|h| h.ns_view)
                    .ok_or(GuiError::WidgetNotFound(widget_id.0))
            })?;
            if ns_view == 0 {
                return Err(GuiError::Backend(
                    "Metal canvas NSView is not available yet".to_owned(),
                ));
            }
            Ok(native_gui_core::window_handle::NativeWindowHandle::AppKit { ns_view })
        }
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = widget_id;
            Err(GuiError::UnsupportedCapability(
                "native_canvas_window_handle".to_owned(),
            ))
        }
    }

    fn widget_client_extent(&self, widget_id: WidgetId) -> Option<(f32, f32, u32, u32)> {
        let entry = self.widgets.get(&widget_id)?;
        if entry.view == nil {
            return None;
        }
        // SAFETY: AppKit calls stay on the main thread and `entry.view` is live.
        unsafe {
            let window: id = if entry.kind == WidgetKind::Window {
                entry.view
            } else {
                msg_send![entry.view, window]
            };
            if window == nil {
                return None;
            }
            let miniaturized: BOOL = msg_send![window, isMiniaturized];
            if miniaturized == YES {
                return Some((0.0, 0.0, 0, 0));
            }
            let scale: f64 = {
                let s: f64 = msg_send![window, backingScaleFactor];
                if s > 0.0 { s } else { 1.0 }
            };
            let bounds: NSRect = if entry.kind == WidgetKind::Window {
                let content: id = msg_send![window, contentView];
                if content == nil {
                    return Some((0.0, 0.0, 0, 0));
                }
                msg_send![content, bounds]
            } else {
                msg_send![entry.view, bounds]
            };
            if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
                return Some((0.0, 0.0, 0, 0));
            }
            let pw = (bounds.size.width * scale).round().max(0.0) as u32;
            let ph = (bounds.size.height * scale).round().max(0.0) as u32;
            if pw == 0 || ph == 0 {
                return Some((0.0, 0.0, 0, 0));
            }
            Some((bounds.size.width as f32, bounds.size.height as f32, pw, ph))
        }
    }

    fn split_pane_divider_thickness(&self, widget_id: WidgetId) -> i32 {
        #[cfg(feature = "widgets-containers")]
        if let Some(entry) = self.widgets.get(&widget_id) {
            if entry.kind == WidgetKind::SplitPane && entry.view != nil {
                // SAFETY: `entry.view` is a live `NSSplitView` on the main thread.
                let thick: f64 = unsafe { msg_send![entry.view, dividerThickness] };
                if thick.is_finite() && thick >= 0.0 {
                    return thick.round() as i32;
                }
            }
        }
        #[cfg(not(feature = "widgets-containers"))]
        let _ = widget_id;
        9
    }

    fn set_split_ratio(&mut self, widget_id: WidgetId, ratio: u8) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        ensure_property(kind, WidgetProperty::SplitRatio)?;
        #[cfg(feature = "widgets-containers")]
        {
            self.split_ratios.insert(widget_id, ratio.min(100));
            if self.layout_managed.contains(&widget_id) {
                self.reflow_split(widget_id);
            }
        }
        Ok(())
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        self.attach_view(parent, child)
    }

    fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()> {
        let child_entry = self.native(child)?;
        let child_view = child_entry.outer_view();
        let old_parent = child_entry.parent;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![child_view, removeFromSuperview];
        };
        if let Some(old_parent) = old_parent {
            if let Some(order) = self.child_order.get_mut(&old_parent) {
                order.retain(|id| *id != child);
            }
        }
        self.attach_view(new_parent, child)?;
        if let Some(old_parent) = old_parent {
            self.reflow_from(old_parent);
        }
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if kind == WidgetKind::Window {
                self.compact_toolbar_hosts(widget_id);
                // Attach any `Toolbar` widgets that descend from this window
                // before ordering the window on screen so chrome
                // geometry settles at the requested `contentSize` first.
                self.attach_window_toolbars(widget_id, view);
                let _: () = msg_send![view, makeKeyAndOrderFront: nil];
                let _: () = msg_send![self.app, activateIgnoringOtherApps: true];
                // Watch screen-parameter changes so a display transition
                // re-reports this window's display; one observer
                // per window, installed on first show.
                self.screen_observers
                    .entry(widget_id)
                    .or_insert_with(|| install_display_observer(view));
            } else if kind == WidgetKind::Toolbar {
                if let Some(entry) = self.toolbars.get(&widget_id) {
                    let _: () = msg_send![entry.toolbar, setVisible: YES];
                }
            } else {
                let outer = self.native(widget_id)?.outer_view();
                let _: () = msg_send![outer, setHidden: NO];
            }
        }
        if kind != WidgetKind::Window && self.hidden_widgets.remove(&widget_id) {
            self.reflow_from(widget_id);
        }
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if kind == WidgetKind::Window {
                if view != nil {
                    let _: () = msg_send![view, orderOut: nil];
                }
            } else if kind == WidgetKind::Toolbar {
                if let Some(entry) = self.toolbars.get(&widget_id) {
                    let _: () = msg_send![entry.toolbar, setVisible: NO];
                }
            } else {
                let outer = self.native(widget_id)?.outer_view();
                let _: () = msg_send![outer, setHidden: YES];
            }
        }
        if kind != WidgetKind::Window && self.hidden_widgets.insert(widget_id) {
            self.reflow_from(widget_id);
        }
        self.timers.retain(|_, timer| {
            timer.widget_scope != Some((widget_id, TimerStopPolicy::RemoveOrHide))
        });
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        #[cfg(feature = "webview")]
        self.forget_webview(widget_id);
        let Some(entry) = self.widgets.remove(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if let Some(parent) = entry.parent {
            if let Some(order) = self.child_order.get_mut(&parent) {
                order.retain(|child| *child != widget_id);
            }
        }
        self.child_order.remove(&widget_id);
        self.explicit_positions.remove(&widget_id);
        self.explicit_sizes.remove(&widget_id);
        self.min_sizes.remove(&widget_id);
        self.hidden_widgets.remove(&widget_id);
        self.container_directions.remove(&widget_id);
        self.container_wraps.remove(&widget_id);
        self.container_gaps.remove(&widget_id);
        self.container_paddings.remove(&widget_id);
        self.split_ratios.remove(&widget_id);
        self.tab_items.remove(&widget_id);
        self.pending_tab_selections.remove(&widget_id);
        self.layout_managed.remove(&widget_id);
        LINK_URLS.with(|urls| urls.borrow_mut().remove(&widget_id.0));
        if file_drop_targets_registered() {
            forget_file_drop_target(widget_id.0);
            self.sync_file_drop_windows();
        }
        self.native_drag_sources.remove(&widget_id);
        NATIVE_DRAG_SOURCES.with(|sources| sources.borrow_mut().remove(&widget_id.0));
        self.native_drop_targets.remove(&widget_id);
        forget_native_drag_target(widget_id.0);
        self.sync_file_drop_windows();
        if self.active_drag_source == Some(widget_id) {
            self.active_drag_source = None;
            ACTIVE_COCOA_DRAG_SOURCE.with(|s| *s.borrow_mut() = None);
            if let Some(session) = self.active_drag_session.take() {
                ACTIVE_COCOA_DRAG_SESSION.with(|s| *s.borrow_mut() = None);
                self.events.push_back(UiEvent::DragCancelled {
                    session,
                    reason: DropCancelReason::SourceRemoved,
                });
            }
        }
        #[cfg(feature = "widgets-canvas")]
        CANVAS_SCENES.with(|scenes| scenes.borrow_mut().remove(&widget_id.0));
        #[cfg(feature = "widgets-canvas")]
        CANVAS_SURFACES.with(|surfaces| surfaces.borrow_mut().remove(&widget_id.0));
        ALERT_INFO.with(|map| map.borrow_mut().remove(&widget_id.0));
        CALENDAR_VISIBLE_MONTHS.with(|months| months.borrow_mut().remove(&widget_id.0));
        COLOR_DIALOG_DATA.with(|map| map.borrow_mut().remove(&widget_id.0));
        FONT_DIALOG_DATA.with(|map| map.borrow_mut().remove(&widget_id.0));
        #[cfg(feature = "widgets-canvas")]
        METAL_CANVAS_HANDLES.with(|handles| handles.borrow_mut().remove(&widget_id.0));
        picker_widget_removed(widget_id);
        COMPLETIONS.with(|map| map.borrow_mut().remove(&widget_id.0));
        let toolbar_wiring = TOOLBARS.with(|map| map.borrow_mut().remove(&widget_id.0));
        self.context_menus.remove(&widget_id);
        self.monospace_widgets.remove(&widget_id);
        self.widget_fonts.remove(&widget_id);
        self.rich_text_base_fonts.remove(&widget_id);
        self.window_options.remove(&widget_id);
        self.timers
            .retain(|_, timer| timer.widget_scope.map(|(id, _)| id) != Some(widget_id));
        WINDOW_LAST_SIZES.with(|sizes| sizes.borrow_mut().remove(&widget_id.0));
        SPLIT_LAST_POSITIONS.with(|pos| pos.borrow_mut().remove(&widget_id.0));
        COLLECTIONS.with(|collections| {
            if let Some(mut entry) = collections.borrow_mut().remove(&widget_id.0) {
                entry.release_identities();
            }
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if let Some(wiring) = toolbar_wiring {
                release_object(wiring.target);
            }
            // Detach the completion delegate before releasing it (the AppKit
            // delegate reference is not zeroing).
            if let Some(delegate) = self.completion_delegates.remove(&widget_id) {
                let _: () = msg_send![entry.view, setDelegate: nil];
                release_object(delegate);
            }
            if let Some(toolbar) = self.toolbars.remove(&widget_id) {
                // Window-owned: detach before releasing.
                if let Some(window) = toolbar.attached_to {
                    let _: () = msg_send![window, setToolbar: nil];
                }
                release_object(toolbar.delegate);
                release_object(toolbar.toolbar);
            }
            if entry.kind == WidgetKind::Window {
                // Detach transient child windows and parent window ownership
                if let Some(parent) = self.transient_parents.remove(&widget_id) {
                    if let Ok(parent_entry) = self.native(parent) {
                        if parent_entry.view != nil && entry.view != nil {
                            let _: () = msg_send![parent_entry.view, removeChildWindow: entry.view];
                        }
                    }
                }
                let children: Vec<WidgetId> = self
                    .transient_parents
                    .iter()
                    .filter(|(_, &p)| p == widget_id)
                    .map(|(&c, _)| c)
                    .collect();
                for child_id in children {
                    self.transient_parents.remove(&child_id);
                    if let Ok(child_entry) = self.native(child_id) {
                        if entry.view != nil && child_entry.view != nil {
                            let _: () = msg_send![entry.view, removeChildWindow: child_entry.view];
                        }
                    }
                }
                // Stop watching screen parameters before the window goes away,
                // so the observer cannot see a released window.
                if let Some(observer) = self.screen_observers.remove(&widget_id) {
                    uninstall_display_observer(observer);
                }
                // Detach window-owned toolbars so no entry keeps a pointer to
                // the window being released.
                if entry.view != nil {
                    let _: () = msg_send![entry.view, setToolbar: nil];
                }
                for toolbar in self.toolbars.values_mut() {
                    if toolbar.attached_to == Some(entry.view) {
                        toolbar.attached_to = None;
                    }
                }
                // Detach the delegate first so closing does not deliver a
                // `WindowClosed` event for a widget the app already removed.
                if entry.view != nil {
                    let _: () = msg_send![entry.view, setDelegate: nil];
                    let _: () = msg_send![entry.view, close];
                }
            } else {
                entry.detach_handlers();
                let outer_view = entry.outer_view();
                let _: () = msg_send![outer_view, removeFromSuperview];
                entry.release_views();
                if let Some(scroll_view) = entry.scroll_view {
                    let _: () = msg_send![scroll_view, setDocumentView: nil];
                    release_object(scroll_view);
                }
            }
            if let Some(event_object) = entry.event_object {
                release_object(event_object);
            }
            release_object(entry.view);
        }
        if let Some(parent) = entry.parent {
            self.reflow_from(parent);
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
        let companion = self.native(widget_id)?.companion;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _: () = msg_send![view, setEnabled: enabled];
            if let Some(field) = companion {
                let _: () = msg_send![field, setEnabled: enabled];
            }
        }
        Ok(())
    }

    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        let view = entry.view;
        unsafe fn matches_responder(entry: &NativeWidget, responder: id) -> bool {
            if responder == nil {
                return false;
            }
            if entry.view == responder {
                return true;
            }
            #[cfg(feature = "widgets-text")]
            if entry.kind == WidgetKind::TextInput {
                let editor: id = msg_send![entry.view, currentEditor];
                if editor == responder {
                    return true;
                }
            }
            if let Some(field) = entry.companion {
                if field == responder {
                    return true;
                }
                let editor: id = msg_send![field, currentEditor];
                if editor == responder {
                    return true;
                }
            }
            #[cfg(feature = "widgets-text")]
            if matches!(entry.kind, WidgetKind::TextArea | WidgetKind::RichText) {
                let doc: id = msg_send![entry.view, documentView];
                if doc == responder {
                    return true;
                }
            }
            false
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            if entry.kind == WidgetKind::Window {
                let previous: id = msg_send![view, firstResponder];
                let previous_widget = if previous != nil && previous != view {
                    self.widgets
                        .iter()
                        .find_map(|(id, e)| matches_responder(e, previous).then_some(*id))
                } else {
                    None
                };
                #[cfg(feature = "widgets-canvas")]
                let _: BOOL =
                    without_focus_bridge_echo(|| msg_send![view, makeFirstResponder: nil]);
                #[cfg(not(feature = "widgets-canvas"))]
                let _: BOOL = msg_send![view, makeFirstResponder: nil];
                if let Some(previous_id) = previous_widget {
                    self.events.push_back(UiEvent::FocusChanged {
                        widget_id: previous_id,
                        focused: false,
                    });
                }
                return Ok(());
            }
            // AppKit routes keyboard focus through the window's first
            // responder: `acceptsFirstResponder` decides whether the view can
            // take it and `makeFirstResponder:` applies it. The
            // resulting transition is reported like Mock does.
            let window: id = msg_send![view, window];
            if window == nil {
                return Err(GuiError::Backend(
                    "macOS backend: cannot focus a widget without a window".to_owned(),
                ));
            }
            #[cfg(feature = "widgets-text")]
            let target_view: id =
                if matches!(entry.kind, WidgetKind::TextArea | WidgetKind::RichText) {
                    let doc: id = msg_send![view, documentView];
                    if doc != nil {
                        doc
                    } else {
                        view
                    }
                } else {
                    entry.companion.unwrap_or(view)
                };
            #[cfg(not(feature = "widgets-text"))]
            let target_view: id = entry.companion.unwrap_or(view);
            let accepted: BOOL = msg_send![target_view, acceptsFirstResponder];
            if accepted == NO {
                return Err(GuiError::Backend(
                    "macOS backend: widget does not accept first responder".to_owned(),
                ));
            }
            let previous: id = msg_send![window, firstResponder];
            if matches_responder(entry, previous) {
                return Ok(());
            }
            // Resolve `previous_widget` before `makeFirstResponder:` ends editing
            // and clears `NSTextField::currentEditor` (for `TextInput` / `SpinBox`).
            let previous_widget = self
                .widgets
                .iter()
                .find_map(|(id, e)| matches_responder(e, previous).then_some(*id));
            #[cfg(feature = "widgets-canvas")]
            let changed: BOOL =
                without_focus_bridge_echo(|| msg_send![window, makeFirstResponder: target_view]);
            #[cfg(not(feature = "widgets-canvas"))]
            let changed: BOOL = msg_send![window, makeFirstResponder: target_view];
            if changed == NO {
                return Err(GuiError::Backend(
                    "macOS backend: makeFirstResponder failed".to_owned(),
                ));
            }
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
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        let entry = self.native(widget_id)?;
        let view = entry.view;
        let companion = entry.companion;
        let kind = entry.kind;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            #[cfg(feature = "widgets-canvas")]
            if matches!(kind, WidgetKind::MetalCanvas | WidgetKind::GpuCanvas) {
                (*view).set_ivar("nativeGuiFocusable", u8::from(focusable));
                if !focusable {
                    let window: id = msg_send![view, window];
                    if window != nil {
                        let current: id = msg_send![window, firstResponder];
                        if current == view {
                            let _: BOOL = msg_send![window, makeFirstResponder: nil];
                        }
                    }
                }
                return Ok(());
            }
            let _ = kind;
            // `NSControl` opts out of keyboard focus through
            // `refusesFirstResponder`; `acceptsFirstResponder` derives from
            // it, which is what `set_focus` checks.
            let refuses = if focusable { NO } else { YES };
            let sel = sel!(setRefusesFirstResponder:);
            let responds: bool = msg_send![view, respondsToSelector: sel];
            if responds {
                let _: () = msg_send![view, setRefusesFirstResponder: refuses];
            }
            if let Some(field) = companion {
                let field_responds: bool = msg_send![field, respondsToSelector: sel];
                if field_responds {
                    let _: () = msg_send![field, setRefusesFirstResponder: refuses];
                }
            }
            let doc_sel = sel!(documentView);
            let has_doc: bool = msg_send![view, respondsToSelector: doc_sel];
            if has_doc {
                let doc: id = msg_send![view, documentView];
                if !doc.is_null() {
                    let doc_responds: bool = msg_send![doc, respondsToSelector: sel];
                    if doc_responds {
                        let _: () = msg_send![doc, setRefusesFirstResponder: refuses];
                    }
                }
            }
        }
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let (view, kind) = {
            let entry = self.native(widget_id)?;
            (entry.view, entry.kind)
        };
        #[cfg(feature = "widgets-media")]
        if kind == WidgetKind::Image {
            // `NativeGuiImageView` has no button-style click action; queue the
            // event a real pointer click produces.
            push_bridged_event(UiEvent::Clicked { widget_id });
            return Ok(());
        }
        #[cfg(feature = "widgets-choice")]
        let is_choice_activate = matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton);
        #[cfg(not(feature = "widgets-choice"))]
        let is_choice_activate = false;
        let is_alert = {
            #[cfg(feature = "widgets-containers")]
            {
                kind == WidgetKind::AlertDialog
            }
            #[cfg(not(feature = "widgets-containers"))]
            {
                false
            }
        };
        let is_picker_activate = {
            #[cfg(feature = "widgets-pickers")]
            {
                matches!(
                    kind,
                    WidgetKind::FileChooserDialog
                        | WidgetKind::ColorDialog
                        | WidgetKind::FontDialog
                )
            }
            #[cfg(not(feature = "widgets-pickers"))]
            {
                false
            }
        };
        if !is_choice_activate
            && !is_alert
            && !is_picker_activate
            && !matches!(kind, WidgetKind::Button)
        {
            return Err(GuiError::UnsupportedWidget("activate"));
        }
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { effective_theme_mode(self.app) }
    }

    fn art_capabilities(&self) -> ArtCapabilities {
        // SF Symbols (macOS 11+) cover the role set with pre-11 named-asset
        // fallbacks; the art does not follow the application's `ThemeMode`.
        ArtCapabilities::native(true, false)
    }

    fn display_capabilities(&self) -> native_gui_core::DisplayCapabilities {
        // `NSScreen.screens` enumerates and the screen-parameter observer
        // bridge reports transitions.
        native_gui_core::DisplayCapabilities::all()
    }

    fn gpu_surface_capabilities(&self) -> native_gui_core::GpuSurfaceCapabilities {
        native_gui_core::GpuSurfaceCapabilities {
            vulkan_surface: false,
            metal_surface: true,
            directx_surface: false,
            raw_window_handle: false,
            diagnostic_placeholder: false,
            headless_emulation: false,
        }
    }

    fn displays(&self) -> GuiResult<Vec<native_gui_core::DisplayInfo>> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe { enumerate_displays() }
    }

    fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        let image = unsafe { cocoa_stock_image(role) };
        let Some(image) = image else {
            return Err(native_gui_core::artprov::unsupported_native_icon(
                role,
                size,
                "no AppKit SF Symbol or NSImageName asset for this role",
            ));
        };

        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let pasteboard: id = msg_send![class!(NSPasteboard), generalPasteboard];
            if pasteboard == nil {
                return Err(GuiError::Backend(
                    "macOS backend: NSPasteboard is unavailable".to_owned(),
                ));
            }
            let _: isize = msg_send![pasteboard, clearContents];
            let value = make_nsstring(text);
            let type_name = make_nsstring(PASTEBOARD_TYPE_STRING);
            let _: bool = msg_send![pasteboard, setString: value, forType: type_name];
            release_object(value);
            release_object(type_name);
        }
        Ok(())
    }

    fn paste_image_from_clipboard(
        &mut self,
    ) -> GuiResult<Option<native_gui_core::widgets::ClipboardImage>> {
        // SAFETY: NSPasteboard/NSImage are used on AppKit main thread; owned image is released after pixels copied; decoder accepts TIFF and PNG.
        unsafe {
            let pasteboard: id = msg_send![class!(NSPasteboard), generalPasteboard];
            if pasteboard == nil {
                return Ok(None);
            }
            let image: id = msg_send![class!(NSImage), alloc];
            let image: id = msg_send![image, initWithPasteboard: pasteboard];
            if image == nil {
                return Ok(None);
            }
            let pixels = nsimage_to_rgba(image, 0);
            release_object(image);
            let (width, height, rgba) = pixels?;
            Ok(Some(native_gui_core::widgets::ClipboardImage::new(
                width, height, rgba,
            )))
        }
    }

    fn clipboard_text(&mut self) -> GuiResult<Option<String>> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let pasteboard: id = msg_send![class!(NSPasteboard), generalPasteboard];
            if pasteboard == nil {
                return Ok(None);
            }
            let type_name = make_nsstring(PASTEBOARD_TYPE_STRING);
            let value: id = msg_send![pasteboard, stringForType: type_name];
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let tip = make_nsstring(text);
            let _: () = msg_send![view, setToolTip: tip];
            release_object(tip);
        }
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let value = make_nsstring(description);
            let _: () = msg_send![view, setAccessibilityHelp: value];
            release_object(value);
        }
        Ok(())
    }

    fn post_accessible_notification(
        &mut self,
        widget_id: WidgetId,
        notification: AccessibleNotification,
    ) -> GuiResult<()> {
        let view = self.native(widget_id)?.view;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match notification {
                AccessibleNotification::ValueChanged | AccessibleNotification::TextChanged => {
                    post_appkit_accessibility_notification(
                        view,
                        "NSAccessibilityValueChangedNotification",
                    );
                }
                AccessibleNotification::FocusChanged => {
                    post_appkit_accessibility_notification(
                        self.app,
                        "NSAccessibilityFocusedUIElementChangedNotification",
                    );
                }
                AccessibleNotification::Announcement(text) => {
                    post_appkit_announcement(view, &text);
                }
            }
        }
        Ok(())
    }

    fn wake_handle(&self) -> Option<std::sync::Arc<dyn Fn() + Send + Sync>> {
        let wake_flag = Arc::clone(&self.wake_flag);
        Some(std::sync::Arc::new(move || {
            wake_flag.store(true, Ordering::SeqCst);
            #[link(name = "CoreFoundation", kind = "framework")]
            extern "C" {
                fn CFRunLoopGetMain() -> *mut core::ffi::c_void;
                fn CFRunLoopWakeUp(rl: *mut core::ffi::c_void);
            }
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let main_rl = CFRunLoopGetMain();
                if !main_rl.is_null() {
                    CFRunLoopWakeUp(main_rl);
                }
            }
        }))
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.service_due_timers()?;
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        self.pump_native_events();
        self.service_due_timers()?;
        if self.wake_flag.swap(false, Ordering::SeqCst) {
            return Ok(Some(UiEvent::TasksPending));
        }
        Ok(self.events.pop_front())
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        loop {
            self.service_due_timers()?;
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.pop_front() {
                return Ok(event);
            }
            self.pump_native_events();
            self.service_due_timers()?;
            if self.wake_flag.swap(false, Ordering::SeqCst) {
                return Ok(UiEvent::TasksPending);
            }
            if let Some(event) = self.events.pop_front() {
                return Ok(event);
            }

            let next_deadline = self.timers.values().map(|t| t.deadline).min();
            let now = Instant::now();
            let timeout_duration = next_deadline.map(|dl| dl.saturating_duration_since(now));

            if is_appkit_main_thread() {
                // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
                unsafe {
                    let date: id = match timeout_duration {
                        Some(d) => {
                            let secs = d.as_secs_f64();
                            msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: secs]
                        }
                        None => msg_send![class!(NSDate), distantFuture],
                    };
                    let event: id = msg_send![
                        self.app,
                        nextEventMatchingMask: u64::MAX,
                        untilDate: date,
                        inMode: self.run_loop_mode,
                        dequeue: true,
                    ];
                    if event != nil {
                        let _: () = msg_send![self.app, sendEvent: event];
                    }
                }
            } else {
                let sleep_duration = timeout_duration
                    .unwrap_or(Duration::from_millis(5))
                    .min(Duration::from_millis(5));
                std::thread::sleep(sleep_duration);
            }
            for event in drain_bridged_events() {
                if let UiEvent::WindowResized {
                    widget_id,
                    width,
                    height,
                } = event
                {
                    let changed = if let Some(entry) = self.widgets.get_mut(&widget_id) {
                        if entry.frame.width == width && entry.frame.height == height {
                            false
                        } else {
                            entry.frame.width = width;
                            entry.frame.height = height;
                            true
                        }
                    } else {
                        false
                    };
                    if changed {
                        self.reflow_from(widget_id);
                    }
                }
                self.events.push_back(event);
            }
        }
    }

    fn set_close_guard(&mut self, widget_id: WidgetId, guarded: bool) -> GuiResult<()> {
        let Some(entry) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };
        if entry.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("set_close_guard"));
        }
        let Some(delegate) = entry.event_object else {
            return Err(GuiError::Backend(
                "macOS backend: window close delegate is unavailable".to_owned(),
            ));
        };
        // SAFETY: The retained window delegate belongs to this live window and AppKit callbacks run on the main thread.
        unsafe {
            (*delegate).set_ivar("nativeGuiCloseGuard", u64::from(guarded));
        }
        Ok(())
    }

    fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()> {
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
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

    fn window_capabilities(&self) -> WindowCapabilities {
        self.window_capabilities()
    }

    fn show_file_dialog(
        &mut self,
        token: u64,
        request: &native_gui_core::file_dialog::FileDialog,
    ) -> GuiResult<()> {
        request.validate()?;
        let is_open_panel = request.mode != FileChooserMode::SaveFile;
        // SAFETY: AppKit stays on the main thread; panel allocation, configuration, runModal, path extraction, and release follow Cocoa ownership and ABI rules.
        let paths = unsafe {
            let panel: id = if is_open_panel {
                let alloc: id = msg_send![class!(NSOpenPanel), alloc];
                msg_send![alloc, init]
            } else {
                let alloc: id = msg_send![class!(NSSavePanel), alloc];
                msg_send![alloc, init]
            };
            if panel == nil {
                return Err(GuiError::Backend(
                    "macOS backend: failed to allocate file dialog panel".to_owned(),
                ));
            }
            configure_file_dialog_panel(panel, request);
            let response: i64 = msg_send![panel, runModal];
            let paths = if response == NS_MODAL_RESPONSE_OK {
                collect_panel_paths(panel, request.multiple, is_open_panel)
            } else {
                Vec::new()
            };
            let _: () = msg_send![panel, release];
            paths
        };
        push_bridged_event(UiEvent::FileDialogResponse { token, paths });
        Ok(())
    }

    fn center_window_on(&mut self, window: WidgetId, owner: WidgetId) -> GuiResult<()> {
        let (win_kind, win_view) = {
            let entry = self.native(window)?;
            (entry.kind, entry.view)
        };
        let (owner_kind, owner_view) = {
            let entry = self.native(owner)?;
            (entry.kind, entry.view)
        };
        if win_kind != WidgetKind::Window || owner_kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("center_window_on"));
        }
        // SAFETY: AppKit stays on the main thread; both views are live `NSWindow` instances and screen geometry queries return value types.
        unsafe {
            let win_frame: NSRect = msg_send![win_view, frame];
            let owner_frame: NSRect = msg_send![owner_view, frame];
            let mut x = owner_frame.origin.x + (owner_frame.size.width - win_frame.size.width) / 2.0;
            let mut y =
                owner_frame.origin.y + (owner_frame.size.height - win_frame.size.height) / 2.0;

            let mut screen: id = msg_send![owner_view, screen];
            if screen == nil {
                screen = msg_send![class!(NSScreen), mainScreen];
            }
            if screen != nil {
                let vis: NSRect = msg_send![screen, visibleFrame];
                let max_x = (vis.origin.x + vis.size.width - win_frame.size.width).max(vis.origin.x);
                let max_y =
                    (vis.origin.y + vis.size.height - win_frame.size.height).max(vis.origin.y);
                x = x.clamp(vis.origin.x, max_x);
                y = y.clamp(vis.origin.y, max_y);
            }
            let _: () = msg_send![win_view, setFrameOrigin: NSPoint::new(x, y)];
            if let Some(entry) = self.widgets.get_mut(&window) {
                entry.frame.x = x.round() as i32;
                entry.frame.y = y.round() as i32;
            }
        }
        Ok(())
    }

    fn set_window_options(
        &mut self,
        widget_id: WidgetId,
        options: &WindowOptions,
    ) -> GuiResult<()> {
        self.set_window_options(widget_id, options)
    }

    fn dismiss_popup(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.hide(widget_id)
    }

    fn timer_capabilities(&self) -> TimerCapabilities {
        self.timer_capabilities()
    }

    fn start_timer(&mut self, timer: TimerId, spec: TimerSpec) -> GuiResult<()> {
        self.start_timer(timer, spec)
    }

    fn start_widget_timer(
        &mut self,
        timer: TimerId,
        widget_id: WidgetId,
        spec: TimerSpec,
        stop_policy: TimerStopPolicy,
    ) -> GuiResult<()> {
        self.start_widget_timer(timer, widget_id, spec, stop_policy)
    }

    fn cancel_timer(&mut self, timer: TimerId) -> GuiResult<()> {
        self.cancel_timer(timer)
    }

    /// Creates one `NSStatusItem` for the spec: icon,
    /// tooltip, visibility and an optional reused `MenuId` menu.
    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        self.create_tray_icon_impl(spec)
    }

    /// Removes the status item from the shared status bar and releases the
    /// objects this backend retained for it.
    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.destroy_tray_icon_impl(id)
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        self.set_tray_icon_tooltip_impl(id, tooltip)
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        self.set_tray_icon_menu_impl(id, menu)
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        self.set_tray_icon_visible_impl(id, visible)
    }

    /// Swaps the status item image for the shared payload.
    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        self.set_tray_icon_icon_impl(id, icon_bytes)
    }

    #[cfg(feature = "e2e")]
    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: native_gui_core::Operation,
    ) -> GuiResult<native_gui_core::Capability> {
        use native_gui_core::{Capability, InputMode, Operation};
        let entry = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let supported = match operation {
            Operation::Click => {
                #[cfg(feature = "widgets-text")]
                let is_link = entry.kind == WidgetKind::LinkLabel;
                #[cfg(not(feature = "widgets-text"))]
                let is_link = false;
                entry.kind == WidgetKind::Button || is_link
            }
            #[cfg(feature = "widgets-text")]
            Operation::TypeText => {
                matches!(
                    entry.kind,
                    WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
                )
            }
            #[cfg(not(feature = "widgets-text"))]
            Operation::TypeText => false,
            #[cfg(feature = "widgets-choice")]
            Operation::Check | Operation::Checked => entry.kind == WidgetKind::Checkbox,
            #[cfg(not(feature = "widgets-choice"))]
            Operation::Check | Operation::Checked => false,
            Operation::Text => {
                #[cfg(feature = "widgets-choice")]
                let is_choice =
                    matches!(entry.kind, WidgetKind::Checkbox | WidgetKind::RadioButton);
                #[cfg(not(feature = "widgets-choice"))]
                let is_choice = false;
                #[cfg(feature = "widgets-text")]
                let is_text = matches!(
                    entry.kind,
                    WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
                );
                #[cfg(not(feature = "widgets-text"))]
                let is_text = false;
                is_choice
                    || is_text
                    || matches!(
                        entry.kind,
                        WidgetKind::Button | WidgetKind::Label | WidgetKind::Window
                    )
            }
            Operation::Press => {
                #[cfg(feature = "widgets-media")]
                let is_media = entry.kind == WidgetKind::Image;
                #[cfg(not(feature = "widgets-media"))]
                let is_media = false;
                #[cfg(feature = "widgets-canvas")]
                let is_canvas = entry.kind == WidgetKind::Canvas;
                #[cfg(not(feature = "widgets-canvas"))]
                let is_canvas = false;
                #[cfg(feature = "widgets-text")]
                let is_text = matches!(
                    entry.kind,
                    WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::RichText
                );
                #[cfg(not(feature = "widgets-text"))]
                let is_text = false;
                is_media || is_canvas || is_text
            }
            _ => false,
        };
        Ok(if supported {
            Capability::Supported {
                mode: InputMode::SemanticNative,
            }
        } else {
            Capability::Unsupported {
                reason: format!(
                    "{} has no demonstrated Cocoa mapping for {:?}",
                    operation.name(),
                    entry.kind
                ),
            }
        })
    }

    #[cfg(feature = "e2e")]
    fn e2e_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let entry = self.e2e_ready_widget(widget_id)?;
        #[cfg(feature = "widgets-text")]
        let is_link = entry.kind == WidgetKind::LinkLabel;
        #[cfg(not(feature = "widgets-text"))]
        let is_link = false;
        if entry.kind != WidgetKind::Button && !is_link {
            return Err(GuiError::UnsupportedWidget("e2e.click"));
        }
        self.perform_click(widget_id)
    }

    #[cfg(feature = "e2e")]
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let _ = self.e2e_ready_widget(widget_id)?;
        self.insert_text(widget_id, text)
    }

    #[cfg(feature = "e2e")]
    fn e2e_check(&mut self, widget_id: WidgetId, _checked: bool) -> GuiResult<()> {
        let entry = self.e2e_ready_widget(widget_id)?;
        #[cfg(feature = "widgets-choice")]
        {
            if entry.kind != WidgetKind::Checkbox {
                return Err(GuiError::UnsupportedWidget("e2e.check"));
            }
            let view = entry.view;
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let current_state: i64 = msg_send![view, state];
                let is_checked = current_state == NS_CONTROL_STATE_ON;
                if is_checked != _checked {
                    let _: () = msg_send![view, performClick: nil];
                    let state = if _checked {
                        NS_CONTROL_STATE_ON
                    } else {
                        NS_CONTROL_STATE_OFF
                    };
                    let _: () = msg_send![view, setState: state];
                }
            }
            Ok(())
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = entry;
            Err(GuiError::UnsupportedWidget("e2e.check"))
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_text(&self, widget_id: WidgetId) -> GuiResult<String> {
        let entry = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            match entry.kind {
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextInput => {
                    let str_obj: id = msg_send![entry.view, stringValue];
                    Ok(nsstring_to_string(str_obj))
                }
                WidgetKind::Label => {
                    let str_obj: id = msg_send![entry.view, stringValue];
                    Ok(nsstring_to_string(str_obj))
                }
                #[cfg(feature = "widgets-text")]
                WidgetKind::TextArea | WidgetKind::RichText => {
                    let doc: id = msg_send![entry.view, documentView];
                    if doc == nil {
                        return Err(GuiError::UnsupportedWidget("e2e.text"));
                    }
                    let str_obj: id = msg_send![doc, string];
                    Ok(nsstring_to_string(str_obj))
                }
                WidgetKind::Button | WidgetKind::Window => {
                    let str_obj: id = msg_send![entry.view, title];
                    Ok(nsstring_to_string(str_obj))
                }
                #[cfg(feature = "widgets-choice")]
                WidgetKind::Checkbox | WidgetKind::RadioButton => {
                    let str_obj: id = msg_send![entry.view, title];
                    Ok(nsstring_to_string(str_obj))
                }
                _ => Err(GuiError::UnsupportedWidget("e2e.text")),
            }
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_checked(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let entry = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(feature = "widgets-choice")]
        {
            if entry.kind != WidgetKind::Checkbox {
                return Err(GuiError::UnsupportedWidget("e2e.checked"));
            }
            // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
            unsafe {
                let state: i64 = msg_send![entry.view, state];
                Ok(state == NS_CONTROL_STATE_ON)
            }
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = entry;
            Err(GuiError::UnsupportedWidget("e2e.checked"))
        }
    }

    #[cfg(feature = "e2e")]
    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.poll_event()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard};

    use super::*;
    use native_gui_core::widgets::ALL_KINDS;

    #[cfg(feature = "widgets-range")]
    #[test]
    fn progress_label_sets_the_initial_value() {
        assert_eq!(progress_percent_from_text(Some("80%")), Some(80.0));
        assert_eq!(progress_percent_from_text(Some(" 45 % ")), Some(45.0));
        assert_eq!(progress_percent_from_text(Some("0.25")), Some(25.0));
        assert_eq!(progress_percent_from_text(Some("150")), Some(100.0));
        assert_eq!(progress_percent_from_text(Some("Loading")), None);
        assert_eq!(progress_percent_from_text(None), None);
    }

    #[test]
    fn scroll_document_extent_tracks_only_enabled_axes() {
        let viewport = Frame {
            x: 0,
            y: 0,
            width: 100,
            height: 80,
        };
        let children = [Frame {
            x: 5,
            y: 20,
            width: 140,
            height: 90,
        }];

        assert_eq!(
            scroll_document_size(viewport, &children, true, true),
            (145, 110)
        );
        assert_eq!(
            scroll_document_size(viewport, &children, true, false),
            (100, 110)
        );
        assert_eq!(
            scroll_document_size(viewport, &children, false, true),
            (145, 80)
        );
        assert_eq!(
            scroll_document_size(viewport, &children, false, false),
            (100, 80)
        );
    }

    #[test]
    #[cfg(any(feature = "widgets-canvas", feature = "widgets-media"))]
    fn nsimage_blit_respects_flipped_views() {
        // Regression lock: AppKit blits into isFlipped
        // views must pass respectFlipped:YES or top-left raster content inverts.
        assert_eq!(nsimage_draw_should_respect_flipped(), YES);
    }

    #[test]
    #[cfg(feature = "widgets-media")]
    fn cover_source_rect_crops_the_overflowing_image_axis() {
        let wide = image_cover_source_rect(NSSize::new(200.0, 100.0), NSSize::new(100.0, 100.0))
            .expect("positive image and bounds sizes");
        assert_eq!(wide.origin, NSPoint::new(50.0, 0.0));
        assert_eq!(wide.size, NSSize::new(100.0, 100.0));

        let tall = image_cover_source_rect(NSSize::new(100.0, 200.0), NSSize::new(100.0, 100.0))
            .expect("positive image and bounds sizes");
        assert_eq!(tall.origin, NSPoint::new(0.0, 50.0));
        assert_eq!(tall.size, NSSize::new(100.0, 100.0));
    }

    #[test]
    fn each_image_fit_has_an_appkit_scaling_mode() {
        for fit in [
            ImageFit::Contain,
            ImageFit::Cover,
            ImageFit::Fill,
            ImageFit::None,
        ] {
            assert!(
                ns_image_scaling(fit).is_some(),
                "{fit:?} should have an NSImageScaling mode"
            );
        }
    }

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

    /// Role overrides are scoped to the kinds where AppKit derives no meaningful
    /// role; standard controls keep their class-derived role (a
    /// non-goal: no portable role overrides where the platform derives one).
    #[test]
    fn role_overrides_are_scoped_to_underived_roles() {
        assert_eq!(
            role_override_for_kind(WidgetKind::Container),
            Some("AXGroup")
        );
        #[cfg(feature = "widgets-canvas")]
        assert_eq!(role_override_for_kind(WidgetKind::Canvas), Some("AXImage"));
        #[cfg(feature = "widgets-text")]
        assert_eq!(
            role_override_for_kind(WidgetKind::LinkLabel),
            Some("AXLink")
        );

        for kind in [
            WidgetKind::Window,
            WidgetKind::Button,
            WidgetKind::Label,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton,
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider,
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox,
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea,
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText,
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog,
        ] {
            assert_eq!(
                role_override_for_kind(kind),
                None,
                "kind {kind:?} should keep its AppKit-derived role"
            );
        }

        #[cfg(feature = "widgets-media")]
        assert_eq!(
            role_override_for_kind(WidgetKind::Image),
            None,
            "kind Image should keep its AppKit-derived role"
        );
    }

    /// The tree data source flattens the hierarchy depth-first and links each
    /// node to its children.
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
    #[cfg(feature = "widgets-data")]
    #[test]
    fn collection_rows_serve_rows_cells_and_columns() {
        let list = CollectionRows::List {
            items: vec!["one".to_owned(), "two".to_owned()],
            columns: Vec::new(),
            rows: Vec::new(),
        };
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
            model: Some(Box::new(native_gui_core::widgets::SimpleDataGridModel {
                rows: vec![vec!["m".to_owned()]],
            })),
        };
        assert_eq!(model_grid.row_count(), 1);
        assert_eq!(model_grid.column_count(), 1);
        assert_eq!(model_grid.cell(0, 0), "m");
    }

    /// The columned list contract switches the row source: a
    /// non-empty column list renders the submitted row cells (missing
    /// trailing cells empty, extra cells ignored) and an empty column list
    /// returns the widget to the shipped single-column items.
    #[test]
    fn columned_list_rows_come_from_the_column_model() {
        let mut list = CollectionRows::List {
            items: vec!["single".to_owned()],
            columns: Vec::new(),
            rows: Vec::new(),
        };
        assert_eq!(list.cell(0, 0), "single");

        list.set_list_columns(vec![
            ColumnSpec::new("Name"),
            ColumnSpec::new("Size").with_width(80),
        ]);
        list.set_list_rows(vec![
            vec!["a.txt".to_owned(), "12 KB".to_owned()],
            vec!["b.txt".to_owned()],
            vec!["c.txt".to_owned(), "3 KB".to_owned(), "ignored".to_owned()],
        ]);
        assert_eq!(list.row_count(), 3);
        assert_eq!(list.column_count(), 2);
        assert_eq!(list.cell(0, 1), "12 KB");
        assert_eq!(list.cell(1, 1), "", "ragged row renders an empty cell");
        assert_eq!(list.cell(2, 1), "3 KB");
        assert_eq!(
            list.cell(2, 2),
            "",
            "cells beyond the columns are not served"
        );
        assert_eq!(list.cell(0, 0), "a.txt", "columned rows replace the items");
        assert_eq!(list.list_columns().len(), 2);

        list.set_list_columns(Vec::new());
        assert_eq!(list.row_count(), 1, "the single-column items come back");
        assert_eq!(list.column_count(), 1);
        assert_eq!(list.cell(0, 0), "single");
        assert!(list.list_columns().is_empty());
    }

    /// Keyed applies reach the flat tables through the population setters,
    /// so the splice must find the changed middle range: identical
    /// models are a free no-op, keeps/tails stay untouched, and a size
    /// change removes then inserts (an equal-size change reloads in place).
    #[test]
    fn row_splice_finds_the_changed_middle_range() {
        let rows = |items: &[&str]| -> Vec<Vec<String>> {
            items.iter().map(|item| vec![(*item).to_owned()]).collect()
        };

        assert_eq!(row_splice(&rows(&["a", "b"]), &rows(&["a", "b"])), None);

        let append = row_splice(&rows(&["a"]), &rows(&["a", "b", "c"])).expect("append");
        assert_eq!(
            append,
            RowSplice {
                location: 1,
                removed: 0,
                inserted: 2,
            }
        );

        let prepend =
            row_splice(&rows(&["a", "b", "c"]), &rows(&["x", "a", "b", "c"])).expect("prepend");
        assert_eq!(
            prepend,
            RowSplice {
                location: 0,
                removed: 0,
                inserted: 1,
            }
        );

        let remove = row_splice(&rows(&["a", "b", "c"]), &rows(&["a", "c"])).expect("remove");
        assert_eq!(
            remove,
            RowSplice {
                location: 1,
                removed: 1,
                inserted: 0,
            }
        );

        let replace =
            row_splice(&rows(&["a", "b", "c"]), &rows(&["a", "x", "c"])).expect("replace");
        assert_eq!(
            replace,
            RowSplice {
                location: 1,
                removed: 1,
                inserted: 1,
            },
            "an equal-size middle reloads in place"
        );

        let grow = row_splice(&rows(&["a", "b", "c"]), &rows(&["a", "x", "y", "c"])).expect("grow");
        assert_eq!(
            grow,
            RowSplice {
                location: 1,
                removed: 1,
                inserted: 2,
            }
        );

        let disjoint = row_splice(&rows(&["a", "b"]), &rows(&["c", "d"])).expect("disjoint");
        assert_eq!(
            disjoint,
            RowSplice {
                location: 0,
                removed: 2,
                inserted: 2,
            }
        );

        let empty_to_rows = row_splice(&[], &rows(&["a", "b"])).expect("populate");
        assert_eq!(
            empty_to_rows,
            RowSplice {
                location: 0,
                removed: 0,
                inserted: 2,
            }
        );
    }

    fn flow_leaf(id: u64, width: i32, height: i32) -> FlowChild {
        FlowChild {
            id: WidgetId(id),
            anchored: None,
            explicit_size: false,
            fills_cross: false,
            grows: false,
            width,
            height,
            min_width: 0,
            min_height: 0,
        }
    }

    const VERTICAL: FlowParams = FlowParams {
        horizontal: false,
        gap: FLOW_GAP,
        padding: 0,
        top_inset: 0,
        shrink: true,
    };

    /// Split panes share the free extent by ratio around the divider.
    #[test]
    fn plan_split_honours_ratio_and_divider() {
        assert_eq!(plan_split_with_mins(401, 1, 50, 1, 1), (200, 200));
        assert_eq!(plan_split_with_mins(901, 1, 25, 1, 1), (225, 675));
        assert_eq!(plan_split_with_mins(100, 0, 0, 1, 1), (1, 99));
        assert_eq!(plan_split_with_mins(100, 0, 100, 1, 1), (99, 1));
        assert_eq!(plan_split_with_mins(0, 9, 50, 1, 1), (1, 1));
        assert_eq!(plan_split_with_mins(860, 1, 72, 1, 260), (599, 260));
    }

    /// Flow children stack along the direction with the gap instead
    /// of all sitting at the shared default origin.
    #[test]
    fn plan_flow_stacks_children_without_overlap() {
        let children = [flow_leaf(1, 200, 20), flow_leaf(2, 100, 32)];
        let (placements, content) = plan_flow(&children, VERTICAL, Some((400, 300)));
        assert_eq!(
            placements,
            vec![
                (
                    WidgetId(1),
                    Frame {
                        x: 0,
                        y: 0,
                        width: 200,
                        height: 20
                    }
                ),
                (
                    WidgetId(2),
                    Frame {
                        x: 0,
                        y: 28,
                        width: 100,
                        height: 32
                    }
                ),
            ]
        );
        assert_eq!(content, (200, 60));

        let horizontal = FlowParams {
            horizontal: true,
            gap: 4,
            padding: 10,
            ..VERTICAL
        };
        let (placements, content) = plan_flow(&children, horizontal, None);
        assert_eq!(
            placements[0].1,
            Frame {
                x: 10,
                y: 10,
                width: 200,
                height: 20
            }
        );
        assert_eq!(
            placements[1].1,
            Frame {
                x: 214,
                y: 10,
                width: 100,
                height: 32
            }
        );
        assert_eq!(content, (324, 52));
    }

    /// A label fill picks white text on dark fills and black on light ones
    /// (the gui_tray_icon header, description and status rows).
    #[test]
    fn contrasting_label_text_follows_fill_luminance() {
        assert!(contrasting_text_is_white(Color::rgb(30, 41, 59)));
        assert!(contrasting_text_is_white(Color::rgb(100, 116, 139)));
        assert!(!contrasting_text_is_white(Color::rgb(16, 185, 129)));
        assert!(!contrasting_text_is_white(Color::rgb(255, 255, 255)));
        assert!(contrasting_text_is_white(Color::rgb(0, 0, 0)));
    }

    /// Collections/containers fill the cross axis; a lone container grows
    /// to fill its parent; overflow shrinks children proportionally.
    #[test]
    fn plan_flow_fills_grows_and_shrinks() {
        let mut tree = flow_leaf(1, 240, 220);
        tree.fills_cross = true;
        let (placements, _) = plan_flow(&[tree], VERTICAL, Some((500, 400)));
        assert_eq!(
            placements[0].1,
            Frame {
                x: 0,
                y: 0,
                width: 500,
                height: 220
            }
        );

        let mut root = flow_leaf(2, 300, 120);
        root.fills_cross = true;
        root.grows = true;
        let (placements, _) = plan_flow(&[root], VERTICAL, Some((500, 400)));
        assert_eq!(
            placements[0].1,
            Frame {
                x: 0,
                y: 0,
                width: 500,
                height: 400
            }
        );

        let children = [flow_leaf(3, 100, 100), flow_leaf(4, 100, 100)];
        let (placements, _) = plan_flow(&children, VERTICAL, Some((100, 108)));
        let total: i32 = placements.iter().map(|(_, frame)| frame.height).sum();
        assert_eq!(total, 100);
        assert!(placements[1].1.y + placements[1].1.height <= 108);

        // A scrolling main axis keeps natural sizes.
        let scrolling = FlowParams {
            shrink: false,
            ..VERTICAL
        };
        let (placements, content) = plan_flow(&children, scrolling, Some((100, 108)));
        assert_eq!(placements[1].1.height, 100);
        assert_eq!(content.1, 208);
    }

    /// Anchored (explicitly positioned) children are never moved, and the
    /// group-box title band offsets the flow.
    #[test]
    #[cfg(feature = "widgets-containers")]
    fn plan_flow_leaves_anchored_children_and_insets_titles() {
        let mut anchored = flow_leaf(1, 50, 50);
        anchored.anchored = Some(Frame {
            x: 300,
            y: 200,
            width: 50,
            height: 50,
        });
        let children = [anchored, flow_leaf(2, 80, 20)];
        let params = FlowParams {
            top_inset: GROUPBOX_TITLE_INSET,
            ..VERTICAL
        };
        let (placements, content) = plan_flow(&children, params, Some((400, 300)));
        assert_eq!(
            placements,
            vec![(
                WidgetId(2),
                Frame {
                    x: 0,
                    y: GROUPBOX_TITLE_INSET,
                    width: 80,
                    height: 20
                }
            )]
        );
        assert_eq!(content, (350, 250));
    }

    /// `set_min_size` is a floor, not a pin - the plan raises an
    /// auto-sized child to it, the cross-axis cap cannot cut below it, and
    /// the main-axis shrink stops at it instead of collapsing the child.
    #[test]
    fn plan_flow_never_undercuts_a_min_size_floor() {
        // A min-size-only child lays out at its floor, not its natural size.
        let mut block = flow_leaf(1, 40, 40);
        block.min_width = 900;
        block.min_height = 500;
        let (placements, content) = plan_flow(&[block], VERTICAL, Some((960, 640)));
        assert_eq!(
            placements[0].1,
            Frame {
                x: 0,
                y: 0,
                width: 900,
                height: 500
            }
        );
        assert_eq!(content, (900, 500));

        // Overflow shrinks toward the floors (never below) rather than
        // collapsing both children: 508 px of content in a 300 px box.
        let mut first = flow_leaf(2, 300, 100);
        first.min_height = 250;
        let mut second = flow_leaf(3, 300, 100);
        second.min_height = 250;
        let (placements, _) = plan_flow(&[first, second], VERTICAL, Some((400, 300)));
        assert!(
            placements.iter().all(|(_, frame)| frame.height >= 250),
            "the shrink stage must stop at the floors: {placements:?}"
        );

        // A floor below the natural size stays a lower bound, not a pin.
        let mut small = flow_leaf(4, 120, 60);
        small.min_width = 16;
        small.min_height = 16;
        let (placements, _) = plan_flow(&[small], VERTICAL, Some((400, 300)));
        assert_eq!(
            placements[0].1,
            Frame {
                x: 0,
                y: 0,
                width: 120,
                height: 60
            }
        );

        // A horizontal parent applies the floor on the main axis too.
        let mut wide = flow_leaf(5, 80, 40);
        wide.min_width = 240;
        let horizontal = FlowParams {
            horizontal: true,
            ..VERTICAL
        };
        let (placements, _) = plan_flow(&[wide], horizontal, Some((600, 200)));
        assert_eq!(placements[0].1.width, 240);
    }

    /// Indented TreeView text becomes a real hierarchy.
    #[test]
    fn tree_items_from_text_nests_by_indentation() {
        let items = tree_items_from_text("Root\n  Child A\n    Leaf\n  Child B\n\nSecond");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "Root");
        assert_eq!(items[0].children.len(), 2);
        assert_eq!(items[0].children[0].label, "Child A");
        assert_eq!(items[0].children[0].children[0].label, "Leaf");
        assert_eq!(items[0].children[1].label, "Child B");
        assert_eq!(items[1].label, "Second");
        assert!(tree_items_from_text("").is_empty());
    }

    /// List rows come from the spec items, falling back to the spec text
    /// lines (GTK parity).
    #[cfg(feature = "widgets-data")]
    #[test]
    fn initial_list_rows_prefer_items_and_fall_back_to_text() {
        let mut spec = WidgetSpec::new(WidgetId(1), WidgetKind::DataList);
        assert!(initial_list_rows(&spec).is_empty());

        spec.text = Some("alpha\n  beta  \n\n".to_owned());
        assert_eq!(initial_list_rows(&spec), vec!["alpha", "beta"]);

        spec.text = Some("Option A|Option B|Option C".to_owned());
        assert_eq!(
            initial_list_rows(&spec),
            vec!["Option A", "Option B", "Option C"]
        );

        spec.data_list_items = vec!["item".to_owned()];
        assert_eq!(initial_list_rows(&spec), vec!["item"]);
    }

    /// Exactly the four collection kinds share the table bridge; the row is
    /// the shared `WidgetProperty::RowDrag` applicability row.
    #[test]
    fn collection_kinds_are_scoped_to_the_table_bridge() {
        #[cfg(feature = "widgets-data")]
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
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs,
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane,
        ] {
            assert!(
                !WidgetProperty::RowDrag.supports(kind),
                "{kind:?} is not table-backed"
            );
        }
    }

    /// Serializes tests that trigger the process-wide Objective-C class
    /// registrations (`NativeGuiActionTarget`, `NativeGuiWindowDelegate`): the lazy
    /// `ClassDecl` registration panics when two threads register at once, and
    /// libtest runs tests in parallel.
    static CLASS_REGISTRATION_GUARD: Mutex<()> = Mutex::new(());

    fn class_registration_guard() -> MutexGuard<'static, ()> {
        CLASS_REGISTRATION_GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn metal_canvas_view_registers_and_bridges_pointer_callbacks() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let class = metal_canvas_view_class();
        // SAFETY: The registered class is process-lived, and these selectors are queried without invoking them.
        unsafe {
            for selector in [
                sel!(acceptsFirstMouse:),
                sel!(mouseDown:),
                sel!(mouseDragged:),
                sel!(mouseUp:),
                sel!(rightMouseDown:),
                sel!(rightMouseDragged:),
                sel!(rightMouseUp:),
                sel!(otherMouseDown:),
                sel!(otherMouseDragged:),
                sel!(otherMouseUp:),
                sel!(mouseMoved:),
            ] {
                let responds: BOOL = msg_send![class, instancesRespondToSelector: selector];
                assert_eq!(responds, YES, "MetalCanvas should implement {selector:?}");
            }
        }

        let mut backend = MacosBackend::new().expect("backend should initialize");
        let widget_id = WidgetId(814);
        let mut spec = WidgetSpec::new(widget_id, WidgetKind::MetalCanvas);
        spec.focusable = Some(true);
        backend
            .create_widget(&spec)
            .expect("create metal canvas");
        let view = backend.widgets.get(&widget_id).expect("native metal canvas").view;

        // SAFETY: AppKit creates autoreleased NSEvents and the native MetalCanvas remains owned by the backend.
        unsafe {
            let make_event = |event_type: usize, x: f64, y: f64, btn: isize| -> id {
                if event_type == 25 || event_type == 26 || event_type == 27 {
                    msg_send![
                        class!(NSEvent),
                        otherEventWithType: event_type,
                        location: NSPoint::new(x, y),
                        modifierFlags: NSEventModifierFlags::empty(),
                        timestamp: 0.0f64,
                        windowNumber: 0isize,
                        context: nil,
                        subtype: 0i16,
                        data1: btn,
                        data2: 0isize
                    ]
                } else {
                    msg_send![
                        class!(NSEvent),
                        mouseEventWithType: event_type,
                        location: NSPoint::new(x, y),
                        modifierFlags: NSEventModifierFlags::empty(),
                        timestamp: 0.0f64,
                        windowNumber: 0isize,
                        context: nil,
                        eventNumber: 0isize,
                        clickCount: 1isize,
                        pressure: 1.0f32
                    ]
                }
            };
            metal_canvas_pointer_input(view, sel!(mouseDown:), make_event(1, 10.0, 20.0, 0));
            metal_canvas_pointer_input(view, sel!(mouseDragged:), make_event(6, 15.5, 25.0, 0));
            metal_canvas_pointer_input(view, sel!(mouseUp:), make_event(2, 15.5, 25.0, 0));
            metal_canvas_pointer_input(view, sel!(rightMouseDown:), make_event(3, 30.0, 40.0, 1));
            metal_canvas_pointer_input(view, sel!(rightMouseUp:), make_event(4, 30.0, 40.0, 1));
        }

        let events = drain_bridged_events();
        backend.remove(widget_id).expect("remove metal canvas");
        assert_eq!(events.len(), 5);
        assert!(matches!(
            events[0],
            UiEvent::PointerDown {
                widget_id: WidgetId(814),
                button: 1,
                ..
            }
        ));
        assert!(matches!(
            events[1],
            UiEvent::PointerMove {
                widget_id: WidgetId(814),
                ..
            }
        ));
        assert!(matches!(
            events[2],
            UiEvent::PointerUp {
                widget_id: WidgetId(814),
                button: 1,
                ..
            }
        ));
        assert!(matches!(
            events[3],
            UiEvent::PointerDown {
                widget_id: WidgetId(814),
                button: 2,
                ..
            }
        ));
        assert!(matches!(
            events[4],
            UiEvent::PointerUp {
                widget_id: WidgetId(814),
                button: 2,
                ..
            }
        ));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn canvas_view_registers_native_pointer_callbacks() {
        let _guard = class_registration_guard();
        let class = canvas_view_class();
        // SAFETY: The registered class is process-lived, and these selectors are queried without invoking them.
        unsafe {
            for selector in [
                sel!(mouseDown:),
                sel!(mouseDragged:),
                sel!(mouseUp:),
                sel!(rightMouseDown:),
                sel!(otherMouseDown:),
                sel!(mouseMoved:),
            ] {
                let responds: BOOL = msg_send![class, instancesRespondToSelector: selector];
                assert_eq!(responds, YES, "canvas should implement {selector:?}");
            }
        }
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn gpu_canvas_exposes_appkit_window_handle_and_normalizes_keys() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend");
        let gpu_id = WidgetId(820);
        let spec = WidgetSpec::new(gpu_id, WidgetKind::GpuCanvas);
        backend.create_widget(&spec).expect("create GpuCanvas");
        let handle = backend
            .native_canvas_window_handle(gpu_id)
            .expect("native canvas window handle");
        assert!(matches!(
            handle,
            native_gui_core::window_handle::NativeWindowHandle::AppKit { ns_view } if ns_view != 0
        ));
        backend.remove(gpu_id).expect("remove GpuCanvas");
        assert_eq!(native_gui_core::cocoa_key_name("\u{1b}", 53), "Escape");
        assert_eq!(native_gui_core::cocoa_key_name("W", 13), "w");
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn canvas_mouse_callbacks_bridge_appkit_events() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        let widget_id = WidgetId(812);
        backend
            .create_widget(&WidgetSpec::new(widget_id, WidgetKind::Canvas))
            .expect("create canvas");
        let view = backend.widgets.get(&widget_id).expect("native canvas").view;

        // SAFETY: AppKit creates autoreleased NSEvents and the native canvas remains owned by the backend throughout callback delivery.
        unsafe {
            let make_event = |event_type: usize, x: f64, y: f64| -> id {
                msg_send![
                    class!(NSEvent),
                    mouseEventWithType: event_type,
                    location: NSPoint::new(x, y),
                    modifierFlags: NSEventModifierFlags::empty(),
                    timestamp: 0.0f64,
                    windowNumber: 0isize,
                    context: nil,
                    eventNumber: 0isize,
                    clickCount: 1isize,
                    pressure: 1.0f32
                ]
            };
            canvas_pointer_input(view, sel!(mouseDown:), make_event(1, 12.5, 23.25));
            canvas_pointer_input(view, sel!(mouseDragged:), make_event(6, 18.0, 29.0));
            canvas_pointer_input(view, sel!(mouseUp:), make_event(2, 18.0, 29.0));
        }

        let events = drain_bridged_events();
        backend.remove(widget_id).expect("remove canvas");
        assert_eq!(events.len(), 3);
        assert!(matches!(
            events[0],
            UiEvent::PointerDown {
                widget_id: WidgetId(812),
                button: 1,
                ..
            }
        ));
        assert!(matches!(
            events[1],
            UiEvent::PointerMove {
                widget_id: WidgetId(812),
                ..
            }
        ));
        assert!(matches!(
            events[2],
            UiEvent::PointerUp {
                widget_id: WidgetId(812),
                button: 1,
                ..
            }
        ));
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn canvas_pointer_queue_preserves_stroke_coordinates_and_buttons() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let widget_id = WidgetId(813);
        queue_canvas_pointer_event(widget_id, 12.5, 23.25, CanvasPointerPhase::Down(1));
        queue_canvas_pointer_event(widget_id, 18.0, 29.0, CanvasPointerPhase::Move);
        queue_canvas_pointer_event(widget_id, 18.0, 29.0, CanvasPointerPhase::Up(1));

        let events = drain_bridged_events();
        assert!(matches!(
            events.as_slice(),
            [
                UiEvent::PointerDown {
                    widget_id: WidgetId(813),
                    x: 12.5,
                    y: 23.25,
                    button: 1,
                },
                UiEvent::PointerMove {
                    widget_id: WidgetId(813),
                    x: 18.0,
                    y: 29.0,
                },
                UiEvent::PointerUp {
                    widget_id: WidgetId(813),
                    x: 18.0,
                    y: 29.0,
                    button: 1,
                },
            ]
        ));
        assert_eq!(native_canvas_button(0), 1);
        assert_eq!(native_canvas_button(1), 2);
        assert_eq!(native_canvas_button(2), 3);
    }

    /// Widget-creation metadata covers every kind in `ALL_KINDS`: default
    /// frames are positive, windows open at the library origin while controls
    /// sit at (20, 20), and explicit spec geometry always wins. This is the
    /// headless half of the creation smoke (live `NSWindow` creation stays on
    /// the macOS hardware lane).
    #[test]
    fn default_frames_cover_every_kind_and_honor_explicit_geometry() {
        for &kind in ALL_KINDS {
            let (width, height) = default_size(kind);
            assert!(
                width > 0 && height > 0,
                "{kind:?} has a non-positive default size"
            );
            let (x, y) = default_position(kind);
            assert!(x >= 0 && y >= 0, "{kind:?} has a negative default position");

            let frame = Frame::for_spec(&WidgetSpec::new(WidgetId(1), kind));
            assert_eq!(
                (frame.x, frame.y, frame.width, frame.height),
                (x, y, width, height),
                "{kind:?} default frame"
            );
        }

        assert_eq!(default_position(WidgetKind::Window), (100, 100));
        assert_eq!(default_position(WidgetKind::Button), (20, 20));

        let mut spec = WidgetSpec::new(WidgetId(2), WidgetKind::Button);
        spec.size = Some((64, 18));
        spec.position = Some((5, 7));
        assert_eq!(
            Frame::for_spec(&spec),
            Frame {
                x: 5,
                y: 7,
                width: 64,
                height: 18,
            }
        );
    }

    /// Setter kind-guards answer exactly the shared `WidgetProperty`
    /// applicability matrix: supported pairs pass, every other pair is
    /// refused with the typed `UnsupportedWidget(operation)` error, and no
    /// pair panics (`docs/guides/macos-cocoa.md` "Trait Implementation" contract).
    #[test]
    fn setter_guards_match_the_shared_applicability_matrix() {
        for &property in WidgetProperty::ALL {
            for &kind in ALL_KINDS {
                let result = ensure_property(kind, property);
                if property.supports(kind) {
                    assert!(result.is_ok(), "{property:?} should accept {kind:?}");
                } else {
                    match result {
                        Err(GuiError::UnsupportedWidget(operation)) => {
                            assert_eq!(operation, property.operation(), "{property:?}/{kind:?}");
                        }
                        other => panic!(
                            "{property:?} on {kind:?} must refuse with UnsupportedWidget, got {other:?}"
                        ),
                    }
                }
            }
        }
    }

    /// A tab index past the last page is ignored, never raised.
    ///
    /// `NSTabView selectTabViewItemAtIndex:` raises `NSRangeException` for an
    /// index at or past `numberOfTabViewItems`, and an AppKit exception cannot
    /// unwind into Rust: the process aborts with `fatal runtime error: Rust
    /// cannot catch foreign exceptions` (SIGABRT) instead of failing one call.
    /// GTK and Win32 ignore an out-of-range tab index, so no lane aborts the
    /// app; both Cocoa entry points (`create_widget` from the creation spec,
    /// and `set_selected_index`) behave the same.
    ///
    /// The pages stay empty on purpose: `addTabViewItem:` makes `NSTabView`
    /// build its segmented control through `-[NSCell cellSize]`, which blocks
    /// waiting for the main thread that libtest does not run test bodies on.
    /// Selecting a real page is covered by the `gui_widget_tabs` /
    /// `gui_multi_state_tabs` lanes, where the app owns the main thread.
    #[test]
    #[cfg(feature = "widgets-containers")]
    fn out_of_range_tab_indices_are_ignored_not_raised() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        // Creation-time spec: no page at all, an impossible selection.
        let mut spec = WidgetSpec::new(WidgetId(9301), WidgetKind::Tabs);
        spec.selected_index = Some(7);
        backend
            .create_widget(&spec)
            .expect("an out-of-range creation selection must not raise");

        // Labelled but still page-less, exactly as `gui_multi_state_tabs`
        // built its tab view before the pages moved into the attach order.
        let tabs = WidgetId(9302);
        backend
            .create_widget(&WidgetSpec::new(tabs, WidgetKind::Tabs))
            .expect("empty tabs should create");
        backend
            .set_tab_items(tabs, &["General".to_owned()])
            .expect("labels on a page-less tab view");
        backend
            .set_selected_index(tabs, 2)
            .expect("an out-of-range tab index is ignored");
        backend
            .set_selected_index(tabs, 0)
            .expect("so is index 0 of a page-less tab view");

        let view = backend.native(tabs).expect("tabs entry").view;
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let pages: i64 = msg_send![view, numberOfTabViewItems];
            assert_eq!(pages, 0, "the tab view stayed page-less");
            let selected: id = msg_send![view, selectedTabViewItem];
            assert!(
                selected.is_null(),
                "a page-less tab view has no selected page"
            );
        }
    }

    /// Objective-C target/action callbacks translate into queued `UiEvent`s
    /// without a window server: clicks and menu items report in order through
    /// the registered selector, and unknown action kinds are ignored.
    #[test]
    fn action_target_callbacks_translate_to_ui_events() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let click = make_action_target(ACTION_KIND_CLICKED, 7, 0);
            let _: () = msg_send![click, nativeGuiHandleAction: nil];
            let menu = make_action_target(ACTION_KIND_MENU_ITEM, 3, 9);
            let _: () = msg_send![menu, nativeGuiHandleAction: nil];
            let btn_uninit: id = msg_send![class!(NSButton), alloc];
            let btn: id = msg_send![btn_uninit, initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 30.0))];
            let _: () = msg_send![btn, setState: NS_CONTROL_STATE_ON];
            let toggle = make_action_target(ACTION_KIND_TOGGLED, 14, btn as usize as u64);
            let _: () = msg_send![toggle, nativeGuiHandleAction: btn];
            let _: () = msg_send![btn, setState: NS_CONTROL_STATE_OFF];
            let _: () = msg_send![toggle, nativeGuiHandleAction: btn];
            let unknown = make_action_target(70, 1, 1);
            let _: () = msg_send![unknown, nativeGuiHandleAction: nil];

            assert_eq!(
                drain_bridged_events(),
                vec![
                    UiEvent::Clicked {
                        widget_id: WidgetId(7),
                    },
                    UiEvent::MenuItemSelected {
                        menu_id: MenuId(3),
                        item_id: MenuItemId(9),
                    },
                    UiEvent::Toggled {
                        widget_id: WidgetId(14),
                        checked: true,
                    },
                    UiEvent::Toggled {
                        widget_id: WidgetId(14),
                        checked: false,
                    },
                ],
            );

            release_object(click);
            release_object(menu);
            release_object(btn);
            release_object(toggle);
            release_object(unknown);
        }
    }

    /// The link bridge reports `LinkActivated` without bypassing core's opt-in
    /// `link_auto_open` / `validate_external_url` policy (#121).
    #[test]
    fn link_action_opens_and_reports_the_registered_url() {
        LINK_URLS.with(|urls| {
            urls.borrow_mut()
                .insert(11, "https://example.com/native".to_owned());
        });
        let event = link_action_event(11);
        assert_eq!(
            event,
            Some(UiEvent::LinkActivated {
                widget_id: WidgetId(11),
                url: "https://example.com/native".to_owned(),
            })
        );
        LINK_URLS.with(|urls| {
            urls.borrow_mut().remove(&11);
        });
        assert!(
            link_action_event(12).is_none(),
            "an unregistered link must not report an activation"
        );
    }

    /// The image click-gesture bridge reports `Activated` (parity).
    #[test]
    fn image_activation_bridge_reports_activated() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let target = make_action_target(ACTION_KIND_CLICKED, 21, 0);
            let _: () = msg_send![target, nativeGuiHandleImageActivated: nil];
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::Activated {
                    widget_id: WidgetId(21),
                    index: None,
                }],
            );
            release_object(target);
        }
    }

    /// Runtime evidence: the native tier resolves AppKit art
    /// for the role set — SF Symbols where the running system has the
    /// selector, the `NSImageName*` assets otherwise — and every served
    /// raster decodes to a non-empty square at the requested edge.
    #[test]
    fn native_stock_images_resolve_appkit_art() {
        let _guard = class_registration_guard();

        let has_visible = |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);

        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            // The named-asset roles exist on every supported macOS, so they
            // must resolve on any runner.
            for role in [
                IconRole::Application,
                IconRole::Folder,
                IconRole::Information,
                IconRole::Warning,
            ] {
                let image = cocoa_stock_image(role)
                    .unwrap_or_else(|| panic!("{role:?} has no AppKit image"));
                let (width, height, pixels) =
                    nsimage_to_rgba(image, IconSize::Large.pixels()).expect("raster");
                assert_eq!((width, height), (32, 32), "{role:?}");
                assert_eq!(pixels.len(), (width * height * 4) as usize, "{role:?}");
                assert!(has_visible(&pixels), "{role:?} decoded fully transparent");
            }

            // SF Symbols (macOS 11+) cover the remaining roles; a system
            // without the symbol refuses upstream, so only a resolved
            // image is asserted here.
            for role in [
                IconRole::Delete,
                IconRole::Search,
                IconRole::Preferences,
                IconRole::NavigateBack,
                IconRole::NavigateForward,
            ] {
                if let Some(image) = cocoa_stock_image(role) {
                    let (width, height, pixels) =
                        nsimage_to_rgba(image, IconSize::Small.pixels()).expect("raster");
                    assert_eq!((width, height), (16, 16), "{role:?}");
                    assert!(has_visible(&pixels), "{role:?} decoded fully transparent");
                }
            }
        }
    }

    #[test]
    fn toolbar_items_use_the_native_stock_icon_resolver() {
        let _guard = class_registration_guard();

        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            for (index, role) in [
                IconRole::NavigateBack,
                IconRole::NavigateForward,
                IconRole::NavigateUp,
                IconRole::Home,
            ]
            .into_iter()
            .enumerate()
            {
                let tool = ToolSpec::new(ToolId(index as u64 + 1), "Navigate").with_icon(role);
                let item = make_toolbar_item(WidgetId(1), &tool);
                assert!(!item.is_null(), "{role:?} toolbar item was not created");
                let image: id = msg_send![item, image];
                assert!(!image.is_null(), "{role:?} toolbar item has no image");
            }
        }
    }

    /// AppKit screen rectangles convert into the shared
    /// physical-pixel vocabulary - the size scales by the screen's own
    /// backing factor, the origin by the anchor screen's, negative
    /// (left-of-anchor) coordinates survive, and a non-finite or non-positive
    /// factor degrades to 1.0 instead of collapsing the rectangle.
    #[test]
    fn appkit_screen_rects_convert_to_physical_pixels() {
        let external = NSRect::new(NSPoint::new(1440.0, 0.0), NSSize::new(1920.0, 1080.0));
        assert_eq!(
            display_rect_from_appkit(external, 1.0, 2.0),
            native_gui_core::DisplayRect::new(2880, 0, 1920, 1080)
        );

        let retina_left = NSRect::new(NSPoint::new(-1440.0, 0.0), NSSize::new(1440.0, 900.0));
        assert_eq!(
            display_rect_from_appkit(retina_left, 2.0, 2.0),
            native_gui_core::DisplayRect::new(-2880, 0, 2880, 1800)
        );

        assert_eq!(
            display_rect_from_appkit(external, 0.0, f64::NAN),
            native_gui_core::DisplayRect::new(1440, 0, 1920, 1080)
        );
        assert_eq!(display_scale(0.0), 1.0);
        assert_eq!(display_scale(f64::NAN), 1.0);
        assert_eq!(display_scale(1.5), 1.5);
    }

    /// The screen-parameter bridge registers its callback and stays
    /// silent when its window reference is absent - the defensive path must
    /// not panic and must not fabricate a display change.
    #[test]
    fn screen_parameter_bridge_guards_missing_windows() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _ = display_observer_class();
            assert!(class_get("NativeGuiDisplayObserver").is_some());

            let observer: id = msg_send![display_observer_class(), new];
            (*observer).set_ivar("nativeGuiWindowId", 0u64);
            let _: () = msg_send![observer, nativeGuiScreenParametersChanged: nil];
            assert!(
                drain_bridged_events().is_empty(),
                "a window-less observer must not report a display change"
            );
            release_object(observer);
        }
    }

    /// The lane filter matches the GTK predicate, the
    /// partial-word split maps the field editor's UTF-16 ranges onto the text
    /// (with an out-of-range fallback), and the popup session resolves to
    /// exactly one of the two suggestion events, mirroring the shared
    /// keep-open rules and recognizing a commit inside a longer field text.
    #[test]
    fn text_completion_maps_the_shared_contract() {
        assert!(text_completion::completion_item_matches("alpha", " AL"));
        assert!(text_completion::completion_item_matches("Gamma", "gam"));
        assert!(!text_completion::completion_item_matches("beta", "al"));
        assert!(!text_completion::completion_item_matches("beta", "  "));

        assert_eq!(
            text_completion::split_partial_word("pre al post", 4, 2),
            ("pre ".to_owned(), "al".to_owned(), " post".to_owned())
        );
        // Multi-byte text: "café " is five UTF-16 units.
        assert_eq!(
            text_completion::split_partial_word("café au", 5, 2),
            ("café ".to_owned(), "au".to_owned(), String::new())
        );
        // A caret at the end and out-of-range offsets both degrade to "whole
        // text as the query, empty context".
        assert_eq!(
            text_completion::split_partial_word("caf", 3, 0),
            ("caf".to_owned(), String::new(), String::new())
        );
        assert_eq!(
            text_completion::split_partial_word("abc", 99, 3),
            ("abc".to_owned(), String::new(), String::new())
        );

        let items = vec!["alpha".to_owned(), "beta".to_owned()];
        let mut session = text_completion::CompletionSession::default();
        assert!(!session.is_open());

        // A request with candidates opens the session.
        assert_eq!(
            session.offered(vec!["alpha".to_owned()], String::new(), String::new()),
            None
        );
        assert!(session.is_open());

        // A text change that still matches keeps the popup open.
        assert_eq!(session.text_changed("al", &items), None);
        assert!(session.is_open());

        // The popup inserted the candidate: acceptance, exactly once.
        assert_eq!(
            session.text_changed("alpha", &items),
            Some(text_completion::SessionOutcome::Selected(
                "alpha".to_owned()
            ))
        );
        assert!(!session.is_open());
        assert_eq!(session.text_changed("alpha", &items), None);

        // An offer without candidates closes an open session once.
        assert_eq!(
            session.offered(vec!["beta".to_owned()], String::new(), String::new()),
            None
        );
        assert_eq!(
            session.offered(Vec::new(), String::new(), String::new()),
            Some(text_completion::SessionOutcome::Dismissed)
        );
        assert_eq!(
            session.offered(Vec::new(), String::new(), String::new()),
            None
        );

        // Escape/blur dismisses an open session once.
        assert_eq!(
            session.offered(vec!["beta".to_owned()], String::new(), String::new()),
            None
        );
        assert_eq!(
            session.dismissed(),
            Some(text_completion::SessionOutcome::Dismissed)
        );
        assert_eq!(session.dismissed(), None);

        // A text change whose partial word no longer matches closes it.
        assert_eq!(
            session.offered(vec!["alpha".to_owned()], String::new(), String::new()),
            None
        );
        assert_eq!(
            session.text_changed("zzz", &items),
            Some(text_completion::SessionOutcome::Dismissed)
        );

        // The recorded context recognizes a commit inside a longer text.
        assert_eq!(
            session.offered(
                vec!["alpha".to_owned()],
                "pre ".to_owned(),
                " post".to_owned()
            ),
            None
        );
        assert_eq!(
            session.text_changed("pre alpha post", &items),
            Some(text_completion::SessionOutcome::Selected(
                "alpha".to_owned()
            ))
        );
    }

    /// The completion delegate registers and answers requests
    /// with no candidates while it has no text view (a defensive path that
    /// must not panic and must not report a session event).
    #[test]
    fn completion_delegate_guards_missing_text_views() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let _ = completion_delegate_class();
            assert!(class_get("NativeGuiCompletionDelegate").is_some());

            let delegate = make_completion_delegate(WidgetId(77));
            let range = CompletionRange(NSRange::new(0, 0));
            let out = SelectedItemOut(std::ptr::null_mut());
            let result = handle_completions(
                delegate,
                sel!(control:textView:completions:forPartialWordRange:indexOfSelectedItem:),
                nil,
                nil,
                nil,
                range,
                out,
            );
            let count: usize = msg_send![result, count];
            assert_eq!(count, 0, "no candidates without a text view");
            assert!(drain_bridged_events().is_empty());
            release_object(delegate);
        }
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_input_delegate_reports_edits_with_completions_disabled() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let widget_id = WidgetId(77);
        let mut backend = MacosBackend::new().expect("backend should initialize");
        backend
            .create_widget(&WidgetSpec::new(widget_id, WidgetKind::TextInput))
            .expect("text input should be created");
        backend
            .set_text_completion_items(widget_id, &["Ada".to_owned()])
            .expect("completion items should be installed");
        backend
            .set_text_completion_items(widget_id, &[])
            .expect("completions should be disabled");
        let delegate = *backend
            .completion_delegates
            .get(&widget_id)
            .expect("the edit delegate remains installed");
        let control = backend.native(widget_id).expect("text input").view;

        // SAFETY: The native objects are live on AppKit's main thread and the notification uses the selector's expected ABI.
        unsafe {
            let value = make_nsstring("Ada Lovelace");
            let _: () = msg_send![control, setStringValue: value];
            release_object(value);
            let name = make_nsstring("NativeGuiTextInputChanged");
            let notification: id =
                msg_send![class!(NSNotification), notificationWithName: name, object: control];
            release_object(name);
            handle_completion_text_changed(delegate, sel!(controlTextDidChange:), notification);
        }

        assert_eq!(
            drain_bridged_events(),
            vec![UiEvent::TextChanged {
                widget_id,
                text: "Ada Lovelace".to_owned(),
            }]
        );
        backend
            .remove(widget_id)
            .expect("text input should be removed");
    }

    /// Identifiers mint per `(widget, tool)` and only lane-minted
    /// values resolve back, so a standard separator never maps to a row.
    #[test]
    fn toolbar_identifiers_round_trip_and_reject_foreign_values() {
        assert_eq!(
            toolbar_tool_identifier(WidgetId(3), ToolId(17)),
            "native_gui.tool.3.17"
        );
        assert_eq!(
            parse_toolbar_tool_identifier("native_gui.tool.3.17"),
            Some((WidgetId(3), ToolId(17)))
        );
        assert_eq!(
            parse_toolbar_tool_identifier(TOOLBAR_SEPARATOR_IDENTIFIER),
            None
        );
        assert_eq!(parse_toolbar_tool_identifier("native_gui.tool.3"), None);
        assert_eq!(parse_toolbar_tool_identifier("native_gui.tool.x.17"), None);
    }

    /// A toolbar click runs the shared `toolbar::click_tool` rules -
    /// activation, radio toggles with one event per changed tool, dropdown
    /// requests, and disabled/unknown tools consuming the click silently.
    #[test]
    fn toolbar_clicks_follow_the_shared_rules() {
        let rows = vec![
            ToolbarItem::tool(ToolId(1), "New"),
            ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Left").with_radio_group(ToolId(2))),
            ToolbarItem::Tool(ToolSpec::new(ToolId(3), "Center").with_radio_group(ToolId(2))),
            ToolbarItem::Tool(ToolSpec::new(ToolId(4), "Layout").with_dropdown()),
            ToolbarItem::Tool(ToolSpec::new(ToolId(5), "Disabled").with_enabled(false)),
        ];
        TOOLBARS.with(|map| {
            map.borrow_mut()
                .insert(9, ToolbarWiring { rows, target: nil });
        });

        handle_toolbar_tool_click(WidgetId(9), ToolId(1));
        assert_eq!(
            drain_bridged_events(),
            vec![UiEvent::ToolActivated {
                widget_id: WidgetId(9),
                tool_id: ToolId(1),
            }]
        );

        // A radio member toggles on; switching members reports the peer's
        // uncheck in the same interaction.
        handle_toolbar_tool_click(WidgetId(9), ToolId(3));
        assert_eq!(
            drain_bridged_events(),
            vec![UiEvent::ToolToggled {
                widget_id: WidgetId(9),
                tool_id: ToolId(3),
                checked: true,
            }]
        );
        handle_toolbar_tool_click(WidgetId(9), ToolId(2));
        assert_eq!(
            drain_bridged_events(),
            vec![
                UiEvent::ToolToggled {
                    widget_id: WidgetId(9),
                    tool_id: ToolId(2),
                    checked: true,
                },
                UiEvent::ToolToggled {
                    widget_id: WidgetId(9),
                    tool_id: ToolId(3),
                    checked: false,
                },
            ]
        );

        handle_toolbar_tool_click(WidgetId(9), ToolId(4));
        assert_eq!(
            drain_bridged_events(),
            vec![UiEvent::ToolDropdown {
                widget_id: WidgetId(9),
                tool_id: ToolId(4),
            }]
        );

        handle_toolbar_tool_click(WidgetId(9), ToolId(5));
        handle_toolbar_tool_click(WidgetId(9), ToolId(99));
        assert!(drain_bridged_events().is_empty());

        TOOLBARS.with(|map| map.borrow_mut().remove(&9));
    }

    /// The delegate answers exactly the current rows' minted
    /// identifiers, so separators (and other standard items) stay AppKit's.
    #[test]
    fn toolbar_delegate_lists_the_minted_identifiers() {
        let _guard = class_registration_guard();
        TOOLBARS.with(|map| {
            map.borrow_mut().insert(
                21,
                ToolbarWiring {
                    rows: vec![
                        ToolbarItem::tool(ToolId(1), "New"),
                        ToolbarItem::separator(),
                        ToolbarItem::tool(ToolId(2), "Open"),
                    ],
                    target: nil,
                },
            );
        });
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let delegate = make_toolbar_delegate(WidgetId(21));
            let identifiers = handle_toolbar_allowed_identifiers(
                delegate,
                sel!(toolbarAllowedItemIdentifiers:),
                nil,
            );
            let count: usize = msg_send![identifiers, count];
            assert_eq!(
                count, 3,
                "tool rows and standard separators mint allowed identifiers"
            );
            let first: id = msg_send![identifiers, objectAtIndex: 0usize];
            assert_eq!(nsstring_to_string(first), "native_gui.tool.21.1");
            let second: id = msg_send![identifiers, objectAtIndex: 1usize];
            assert_eq!(nsstring_to_string(second), TOOLBAR_SEPARATOR_IDENTIFIER);
            let third: id = msg_send![identifiers, objectAtIndex: 2usize];
            assert_eq!(nsstring_to_string(third), "native_gui.tool.21.2");
            release_object(delegate);
        }
        TOOLBARS.with(|map| map.borrow_mut().remove(&21));
    }

    /// The context-menu path (and the row drag/drop payloads) lean
    /// on the collection lookup for table-backed widgets; the registry answers
    /// by widget id and nothing else, with no AppKit object involved in the
    /// lookup itself.
    #[test]
    fn collection_lookup_scopes_table_backed_widgets() {
        COLLECTIONS.with(|collections| {
            collections.borrow_mut().insert(
                41,
                CollectionEntry::new(
                    nil,
                    CollectionRows::List {
                        items: vec!["row".to_owned()],
                        columns: Vec::new(),
                        rows: Vec::new(),
                    },
                ),
            );
        });
        assert!(collection_view(WidgetId(41)).is_some());
        assert!(collection_view(WidgetId(42)).is_none());
        COLLECTIONS.with(|collections| {
            if let Some(mut entry) = collections.borrow_mut().remove(&41) {
                entry.release_identities();
            }
        });
    }

    /// The shared contract counts characters while AppKit ranges are
    /// UTF-16 units, and the range is clamped so a stale or oversized request
    /// cannot trip AppKit's range exception.
    #[test]
    fn text_selection_ranges_convert_and_clamp() {
        let range = text_selection_range("alpha", 1, 3);
        assert_eq!((range.location, range.length), (1, 2));
        let caret = text_selection_range("alpha", 0, 0);
        assert_eq!((caret.location, caret.length), (0, 0));

        // Non-BMP text: the astral char is one character but two UTF-16 units.
        let text = "𐌀b";
        let astral = text_selection_range(text, 0, 1);
        assert_eq!((astral.location, astral.length), (0, 2));
        let tail = text_selection_range(text, 1, 2);
        assert_eq!((tail.location, tail.length), (2, 1));
        assert_eq!(utf16_units_for_chars(text, 1), 2);
        assert_eq!(utf16_units_for_chars(text, 2), 3);

        // Oversized requests clamp to the text end (never an AppKit trap).
        let clamped = text_selection_range("abc", 1, 99);
        assert_eq!((clamped.location, clamped.length), (1, 2));
        let past_end = text_selection_range("abc", 99, 99);
        assert_eq!((past_end.location, past_end.length), (3, 0));
        assert_eq!(utf16_units_for_chars("abc", 99), 3);
    }

    /// Finder drops resolve to the innermost registered view in the hit
    /// chain, then to a registered window, else nothing.
    #[test]
    fn file_drop_targets_resolve_innermost_registered_view() {
        FILE_DROP_VIEWS.with(|views| {
            let mut views = views.borrow_mut();
            views.insert(0x1000, 5);
            views.insert(0x2000, 6);
        });
        assert_eq!(resolve_file_drop_target(&[0x1000, 0x2000], 9), Some(5));
        assert_eq!(resolve_file_drop_target(&[0x3000, 0x2000], 9), Some(6));
        assert_eq!(resolve_file_drop_target(&[0x3000], 9), None);
        FILE_DROP_WINDOWS.with(|windows| windows.borrow_mut().insert(9));
        assert_eq!(resolve_file_drop_target(&[0x3000], 9), Some(9));
        assert_eq!(resolve_file_drop_target(&[], 8), None);
        forget_file_drop_target(5);
        forget_file_drop_target(6);
        forget_file_drop_target(9);
        assert!(!file_drop_targets_registered());
    }

    /// Guarded close requests stay open; unguarded close and resize
    /// notifications preserve their existing event translations.
    #[test]
    fn window_delegate_callbacks_translate_close_and_guard_resize() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let delegate = make_window_delegate(WidgetId(31));
            (*delegate).set_ivar("nativeGuiCloseGuard", 1u64);
            let should_close: BOOL = msg_send![delegate, windowShouldClose: nil];
            assert_eq!(should_close, NO);
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::CloseRequested {
                    widget_id: WidgetId(31),
                }],
            );

            (*delegate).set_ivar("nativeGuiCloseGuard", 0u64);
            let should_close: BOOL = msg_send![delegate, windowShouldClose: nil];
            assert_eq!(should_close, YES);
            assert!(drain_bridged_events().is_empty());

            let _: () = msg_send![delegate, windowWillClose: nil];
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::WindowClosed {
                    widget_id: WidgetId(31),
                }],
            );

            // The nil-notification guard must return without an event.
            let _: () = msg_send![delegate, windowDidResize: nil];
            assert!(drain_bridged_events().is_empty());

            // File drops (Finder): without a resolvable target or files the
            // delegate refuses the drag and reports nothing.
            let operation: u64 = msg_send![delegate, draggingEntered: nil];
            assert_eq!(operation, NS_DRAG_OPERATION_NONE);
            let performed: BOOL = msg_send![delegate, performDragOperation: nil];
            assert_eq!(performed, NO);
            assert!(drain_bridged_events().is_empty());
            release_object(delegate);
        }
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn color_and_font_dialogs_create_as_trigger_buttons() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        for (id, kind) in [
            (9101, WidgetKind::ColorDialog),
            (9102, WidgetKind::FontDialog),
        ] {
            let mut spec = WidgetSpec::new(WidgetId(id), kind);
            spec.text = Some("Pick…".to_owned());
            backend
                .create_widget(&spec)
                .unwrap_or_else(|error| panic!("{kind:?} should create: {error:?}"));
            backend
                .set_text(WidgetId(id), "Choose")
                .expect("dialog button text");
        }
        backend
            .set_color_dialog_data(WidgetId(9101), &ColorDialogData::new(Rgba::rgb(1, 2, 3)))
            .expect("color data");
        backend
            .set_font_dialog_data(
                WidgetId(9102),
                &FontDialogData::new(FontDescriptor::new("Helvetica", 12.0)),
            )
            .expect("font data");
        assert!(backend
            .set_color_dialog_data(WidgetId(9102), &ColorDialogData::default())
            .is_err());
    }

    #[test]
    fn ns_color_and_font_conversions_round_trip() {
        let _guard = class_registration_guard();
        // SAFETY: AppKit stays on the main thread; receivers and borrows are live, selector ABIs match, and pointer/ownership contracts are upheld.
        unsafe {
            let color = Rgba::new(10, 120, 250, 255);
            assert_eq!(ns_color_to_rgba(rgba_to_ns_color(color)), Some(color));
            let descriptor = FontDescriptor::new("Helvetica", 14.0)
                .with_weight(FontWeight::Bold)
                .with_italic(true);
            let font = descriptor_to_ns_font(&descriptor);
            let back = ns_font_to_descriptor(font).expect("descriptor from font");
            assert_eq!(back.family, "Helvetica");
            assert_eq!(back.size_pt, 14.0);
            assert!(back.italic);
            assert_eq!(back.weight, FontWeight::Bold);
        }
    }

    #[test]
    fn picker_sessions_emit_live_and_exactly_one_final_event() {
        let _guard = class_registration_guard();
        drain_bridged_events();
        let widget_id = WidgetId(9201);
        COLOR_DIALOG_DATA.with(|map| {
            map.borrow_mut()
                .insert(widget_id.0, ColorDialogData::new(Rgba::rgb(0, 0, 0)));
        });
        let chosen = Rgba::rgb(9, 8, 7);
        PICKER_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(PickerSession::Color {
                widget_id,
                last: None,
            });
        });
        picker_color_changed(chosen);
        picker_finish();
        picker_finish();
        assert_eq!(
            drain_bridged_events(),
            vec![
                UiEvent::ColorChanged {
                    widget_id,
                    color: chosen
                },
                UiEvent::ColorSelected {
                    widget_id,
                    color: Some(chosen)
                },
            ]
        );
        assert_eq!(
            COLOR_DIALOG_DATA.with(|map| map.borrow()[&widget_id.0].initial),
            chosen
        );

        // Closing without a change is a cancel.
        PICKER_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(PickerSession::Color {
                widget_id,
                last: None,
            });
        });
        picker_finish();
        assert_eq!(
            drain_bridged_events(),
            vec![UiEvent::ColorSelected {
                widget_id,
                color: None
            }]
        );

        let font_id = WidgetId(9202);
        let mut data = FontDialogData::new(FontDescriptor::new("Helvetica", 12.0));
        data.max_size_pt = Some(20.0);
        FONT_DIALOG_DATA.with(|map| map.borrow_mut().insert(font_id.0, data));
        PICKER_SESSION.with(|slot| {
            *slot.borrow_mut() = Some(PickerSession::Font {
                widget_id: font_id,
                last: None,
            });
        });
        picker_font_changed(FontDescriptor::new("Menlo", 40.0));
        picker_finish();
        let events = drain_bridged_events();
        let clamped = FontDescriptor::new("Menlo", 20.0);
        assert_eq!(
            events,
            vec![
                UiEvent::FontChanged {
                    widget_id: font_id,
                    descriptor: clamped.clone()
                },
                UiEvent::FontSelected {
                    widget_id: font_id,
                    selection: Some((clamped, FontEffects::default()))
                },
            ]
        );
    }

    #[test]
    fn clipboard_image_keeps_native_dimensions_and_selection_uses_characters() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend");
        let expected = native_gui_core::widgets::ClipboardImage::new(
            2,
            1,
            vec![255, 0, 0, 255, 0, 255, 0, 255],
        );
        // SAFETY: AppKit runs under test guard; NSData copies source bytes; NSPasteboard owns published data and image reader copies before returning.
        unsafe {
            let pasteboard: id = msg_send![class!(NSPasteboard), generalPasteboard];
            let _: isize = msg_send![pasteboard, clearContents];
            let kind = make_nsstring("public.png");
            let data: id = msg_send![class!(NSData), dataWithBytes: expected.png_bytes.as_ptr() as *const std::ffi::c_void, length: expected.png_bytes.len()];
            let ok: BOOL = msg_send![pasteboard, setData: data, forType: kind];
            release_object(kind);
            assert_eq!(ok, YES);
        }
        let actual = backend
            .paste_image_from_clipboard()
            .expect("read image")
            .expect("image");
        assert_eq!((actual.width, actual.height), (2, 1));
        assert_eq!(actual.rgba, expected.rgba);
        #[cfg(feature = "widgets-text")]
        if is_appkit_main_thread() {
            let mut spec = WidgetSpec::new(WidgetId(99124), WidgetKind::RichText);
            spec.text = Some("🦀 alpha".to_owned());
            backend.create_widget(&spec).expect("rich text");
            backend
                .set_text_selection(spec.id, 2, 7)
                .expect("set selection");
            assert_eq!(backend.text_selection(spec.id).unwrap(), (2, 7));
            backend
                .set_spell_check(spec.id, true)
                .expect("native spell check");
        }
    }

    #[test]
    fn clipboard_text_round_trips_through_nspasteboard() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        let text = "native-gui clipboard round trip \u{2713}";
        backend
            .set_clipboard_text(text)
            .expect("set_clipboard_text should not panic or fail");
        assert_eq!(
            backend.clipboard_text().expect("clipboard read"),
            Some(text.to_owned())
        );
    }

    #[test]
    fn wake_handle_signals_wake_flag_and_posts_event() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        let handle = backend
            .wake_handle()
            .expect("wake handle should be provided");

        // Initially no events pending
        assert!(backend.poll_event().unwrap().is_none());

        // Worker thread invokes wake handle
        let worker = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(10));
            handle();
        });
        worker.join().expect("worker should join");

        // Poll receives TasksPending
        let event = backend.poll_event().unwrap();
        assert_eq!(event, Some(UiEvent::TasksPending));
    }

    #[test]
    fn wake_handle_unblocks_wait_event() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        let handle = backend
            .wake_handle()
            .expect("wake handle should be provided");

        let worker = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            handle();
        });

        let start = std::time::Instant::now();
        let event = backend.wait_event().expect("wait_event should unblock");
        let elapsed = start.elapsed();
        assert_eq!(event, UiEvent::TasksPending);
        assert!(
            elapsed < Duration::from_secs(2),
            "wait_event unblocked in {:?}",
            elapsed
        );

        worker.join().expect("worker should join");
    }

    /// DataGrid cell selection is tracked transactionally and sorted in canonical
    /// (row, col) order for `GridSelectionChanged` parity.
    #[cfg(feature = "widgets-data")]
    #[test]
    fn data_grid_selection_tracking_and_gesture_order() {
        let mut entry = CollectionEntry::new(
            nil,
            CollectionRows::Grid {
                rows: vec![
                    vec!["A1".to_owned(), "B1".to_owned(), "C1".to_owned()],
                    vec!["A2".to_owned(), "B2".to_owned(), "C2".to_owned()],
                    vec!["A3".to_owned(), "B3".to_owned(), "C3".to_owned()],
                ],
                model: None,
            },
        );

        assert!(entry.selection.is_empty());
        entry.selection.insert((1, 2));
        entry.selection.insert((0, 1));
        entry.selection.insert((2, 0));
        assert_eq!(
            grid_selection::ordered_cells(&entry.selection),
            vec![(0, 1), (1, 2), (2, 0)]
        );

        // Gesture begins on (0, 0), extending to (1, 1) selects a 2x2 box.
        entry.selection.clear();
        entry
            .selection_gesture
            .begin(&mut entry.selection, (0, 0), false, false);
        entry.selection_gesture.extend(&mut entry.selection, (1, 1));
        assert_eq!(
            grid_selection::ordered_cells(&entry.selection),
            vec![(0, 0), (0, 1), (1, 0), (1, 1)]
        );

        // Retaining in-bounds selection when grid dimensions shrink.
        entry.selection.retain(|&(r, c)| r < 1 && c < 2);
        entry.selection_gesture.reset(&entry.selection);
        assert_eq!(
            grid_selection::ordered_cells(&entry.selection),
            vec![(0, 0), (0, 1)]
        );
    }

    #[test]
    fn cocoa_key_code_mapping_resolves_standard_keys() {
        assert_eq!(
            key_name_to_cocoa_key_code("Return"),
            (36, "\r".to_string(), "\r".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("Tab"),
            (48, "\t".to_string(), "\t".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("Space"),
            (49, " ".to_string(), " ".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("Backspace"),
            (51, "\x7f".to_string(), "\x7f".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("Escape"),
            (53, "\x1b".to_string(), "\x1b".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("a"),
            (0, "a".to_string(), "a".to_string())
        );
        assert_eq!(
            key_name_to_cocoa_key_code("A"),
            (0, "A".to_string(), "a".to_string())
        );
    }

    #[test]
    fn cocoa_capture_and_input_synthesis_reject_nil_and_invalid_inputs() {
        // SAFETY: every handle below is `nil` (the documented "no object" value these hooks answer with a typed error), so no pointer is dereferenced.
        unsafe {
            assert!(MacosBackend::capture_view_rgba(nil).is_err());
            assert!(MacosBackend::capture_window_handle_rgba(nil, false).is_err());
            assert!(MacosBackend::capture_window_handle_rgba(nil, true).is_err());
            assert!(MacosBackend::perform_click_view(nil).is_err());
            assert!(MacosBackend::key_down_view(nil, "a", NSEventModifierFlags::empty()).is_err());

            // NUL byte rejection in insert_text_view
            let err = MacosBackend::insert_text_view(nil, "hello\0world");
            assert!(err.is_err());
            assert!(MacosBackend::insert_text_view(nil, "valid").is_err());
        }
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn cocoa_contract_typed_error_stubs_b914() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        // The create path refuses an empty selection with
        // `UnsupportedCapability("calendar_empty_selection")` (win32 parity),
        // so the contract below starts from a spec with one selected date.
        let spec = WidgetSpec::new(WidgetId(1), WidgetKind::Calendar)
            .with_calendar_selected_dates(vec![CalendarDate::new(2026, 10, 7)]);
        backend.create_widget(&spec).unwrap();
        let picker = backend.widgets.get(&WidgetId(1)).unwrap().view;
        // SAFETY: the backend retains this picker on the main test thread, and both selectors return NSUInteger.
        unsafe {
            let style: u64 = msg_send![picker, datePickerStyle];
            let elements: u64 = msg_send![picker, datePickerElements];
            assert_eq!(style, NS_DATE_PICKER_STYLE_CLOCK_AND_CALENDAR);
            assert_eq!(elements, NS_DATE_PICKER_ELEMENTS_YEAR_MONTH_DAY);
        }

        // 1. Calendar single selection mode is supported natively on NSDatePicker
        assert!(backend
            .set_calendar_selection_mode(WidgetId(1), CalendarSelectionMode::Single)
            .is_ok());

        // 2. Multiple or Range mode returns typed UnsupportedCapability
        assert_eq!(
            backend.set_calendar_selection_mode(WidgetId(1), CalendarSelectionMode::Multiple),
            Err(GuiError::UnsupportedCapability(
                "calendar_selection_mode".to_owned()
            ))
        );

        // Finder file drops are supported: enabling registers the widget's
        // views for drop routing, disabling forgets them again.
        assert!(backend.set_file_drop_target(WidgetId(1), true).is_ok());
        let view = backend.widgets.get(&WidgetId(1)).unwrap().view as usize;
        assert_eq!(resolve_file_drop_target(&[0xdead, view], 77), Some(1));
        assert!(backend.set_file_drop_target(WidgetId(1), false).is_ok());
        assert_eq!(resolve_file_drop_target(&[view], 77), None);
        assert!(matches!(
            backend.set_file_drop_target(WidgetId(9_999), true),
            Err(GuiError::WidgetNotFound(_))
        ));
    }

    /// The tray byte classifier is pure, so it is exercised on every host:
    /// encoded containers are never read as raw rasters and
    /// only exact square RGBA buffers take the bitmap route.
    #[test]
    fn tray_icon_bytes_are_classified_before_decode() {
        // Encoded signatures (the leading bytes of a real PNG / TIFF / ICNS).
        assert!(tray_bytes_look_encoded(b"\x89PNG\r\n\x1a\n\x00\x00"));
        assert!(tray_bytes_look_encoded(b"II*\0\x08\x00\x00\x00"));
        assert!(tray_bytes_look_encoded(b"MM\0*\x00\x00\x00\x08"));
        assert!(tray_bytes_look_encoded(b"icns\x00\x00\x00\x08"));
        assert!(tray_bytes_look_encoded(b"\xff\xd8\xff\xe0"));
        assert!(tray_bytes_look_encoded(b"GIF89a"));
        assert!(tray_bytes_look_encoded(b"BM\x36\x00\x00\x00"));
        // ISO base media (HEIC/AVIF) carries `ftyp` at offset 4.
        assert!(tray_bytes_look_encoded(b"\x00\x00\x00\x20ftypheic"));
        assert!(!tray_bytes_look_encoded(&[0u8; 8]));
        assert!(!tray_bytes_look_encoded(b"\x00\x00\x00"));

        // Raw straight-alpha RGBA (the shared `StockIcon` layout).
        assert_eq!(tray_rgba_side(&[0u8; 16 * 16 * 4]), Some(16));
        assert_eq!(tray_rgba_side(&[0u8; 4]), Some(1));
        assert_eq!(tray_rgba_side(&[]), None);
        // Not a whole pixel, not a square, and beyond the sanity cap.
        assert_eq!(tray_rgba_side(&[0u8; 7]), None);
        assert_eq!(tray_rgba_side(&[0u8; 3 * 4 * 4]), None);
        assert_eq!(
            tray_rgba_side(&vec![
                0u8;
                (TRAY_ICON_MAX_SIDE as usize + 1)
                    * (TRAY_ICON_MAX_SIDE as usize + 1)
                    * 4
            ]),
            None
        );
    }

    /// The availability probe is the capability report the typed refusal
    /// hangs off; the env override keeps that refusal path reachable on a real
    /// menu bar. The previous value is restored so the test
    /// leaves the process as it found it.
    #[test]
    fn tray_probe_honors_the_disable_override() {
        // The override is process-global, so this test serializes with the
        // other tray tests that read the probe.
        let _guard = class_registration_guard();
        let previous = std::env::var("NATIVE_GUI_DISABLE_SYSTEM_TRAY").ok();
        std::env::set_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY", "1");
        let forced_unavailable = !is_status_bar_available();
        let restored = match previous.as_deref() {
            Some(value) => {
                std::env::set_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY", value);
                false
            }
            None => {
                std::env::remove_var("NATIVE_GUI_DISABLE_SYSTEM_TRAY");
                true
            }
        };
        assert!(
            forced_unavailable,
            "the disable override must force the refusal path"
        );
        if restored {
            // With the override cleared the probe reports the host again: on
            // this machine's menu bar that is `true`.
            assert!(
                is_status_bar_available(),
                "the probe must answer `true` again once the override is cleared"
            );
        }
    }

    /// The shared tray raster reaches the native bitmap
    /// pixels, not just the image object.
    ///
    /// The shared encoding is straight-alpha RGBA while an AppKit bitmap rep
    /// stores premultiplied components, so this reads the pixels back out of
    /// the live representation: geometry, row order, the alpha channel and the
    /// premultiply/unpremultiply round trip all have to agree with the bytes
    /// handed in. `NSImage`/`NSBitmapImageRep` are not window objects, so the
    /// assertion holds on the libtest worker thread.
    #[test]
    fn tray_icon_raster_pixels_reach_the_native_bitmap() {
        let raster: Vec<u8> = vec![
            255, 0, 0, 255, // opaque red
            0, 255, 0, 128, // half-transparent green
            0, 0, 255, 255, // opaque blue (second raster row)
            10, 20, 30, 255, // opaque grey
        ];

        // SAFETY: `tray_icon_image` returns a `+1` `NSImage` for the borrowed bytes and creates no window object, so it is not main-thread bound; every receiver below is that live image or an object borrowed from it, and the image is released exactly once.
        unsafe {
            let image = tray_icon_image(Some(&raster)).expect("raster must decode");
            let (bitmap_size, first_pixel) = tray_image_pixel_readback(image);
            assert_eq!(bitmap_size, Some((2, 2)));
            assert_eq!(first_pixel, Some([255, 0, 0, 255]));
            let representations: id = msg_send![image, representations];
            let rep: id = msg_send![representations, firstObject];
            assert_ne!(rep, nil, "the decoded image must carry a bitmap rep");
            let width: i64 = msg_send![rep, pixelsWide];
            let height: i64 = msg_send![rep, pixelsHigh];
            assert_eq!((width, height), (2, 2), "geometry comes from the raster");

            assert_eq!(
                read_bitmap_pixel(rep, 0, 0),
                (1.0, 0.0, 0.0, 1.0),
                "the first row keeps its straight-alpha channels"
            );
            let (red, green, blue, alpha) = read_bitmap_pixel(rep, 1, 0);
            assert!(alpha > 0.49 && alpha < 0.51, "alpha 128/255, got {alpha}");
            assert!(
                green > 0.99 && red < 0.01 && blue < 0.01,
                "a premultiplied half-transparent pixel must unpremultiply back to its straight channels, got ({red}, {green}, {blue})"
            );
            assert_eq!(
                read_bitmap_pixel(rep, 0, 1),
                (0.0, 0.0, 1.0, 1.0),
                "the raster's second row is the rep's second row"
            );
            assert_eq!(
                read_bitmap_pixel(rep, 1, 1),
                (10.0 / 255.0, 20.0 / 255.0, 30.0 / 255.0, 1.0)
            );

            release_object(image);
        }

        // A payload that fits no documented shape is refused rather than
        // defaulted, exactly as the install path reports it.
        // SAFETY: `tray_icon_image` only inspects the borrowed bytes and returns a typed error for a payload that fits neither documented shape (no `+1` object to release).
        let refusal = unsafe { tray_icon_image(Some(&[1, 2, 3, 4, 5, 6, 7])) };
        assert!(matches!(refusal, Err(GuiError::Backend(_))));
    }

    /// Reads one straight-alpha `(r, g, b, a)` pixel out of a live bitmap rep
    /// (`colorAtX:y:` unpremultiplies AppKit's storage).
    ///
    /// # Safety
    /// `rep` must be a live `NSBitmapImageRep` and `(x, y)` inside its bounds.
    unsafe fn read_bitmap_pixel(rep: id, x: i64, y: i64) -> (f64, f64, f64, f64) {
        // SAFETY: the caller guarantees a live rep with `(x, y)` in bounds; `colorAtX:y:` returns an autoreleased color and the component getters only read.
        unsafe {
            let color: id = msg_send![rep, colorAtX: x, y: y];
            assert_ne!(color, nil, "the rep must answer a color for ({x}, {y})");
            (
                msg_send![color, redComponent],
                msg_send![color, greenComponent],
                msg_send![color, blueComponent],
                msg_send![color, alphaComponent],
            )
        }
    }

    /// The portable tray lifecycle driven through the shared `Ui` surface:
    /// the same sequence `functional_flow` runs against the
    /// Mock backend, plus the native facts only this backend can report.
    ///
    /// Installing an `NSStatusItem` is main-thread only (`statusItemWithLength:`
    /// raises `NSInternalInconsistencyException` elsewhere) and libtest
    /// runs test bodies on worker threads. The identical sequence therefore
    /// runs on a real main thread in `crates/native-gui/tests/cocoa_contracts.rs`
    /// (`cocoa_system_tray_contract`) and in the crate's `tray_live_smoke`
    /// example; off the main thread this test asserts the typed main-thread
    /// refusal and stops, so the unit target stays runnable.
    #[test]
    fn tray_lifecycle_matches_the_portable_contract() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        if !is_appkit_main_thread() {
            let refusal = ui.create_tray_icon("Native GUI Background Service");
            assert!(
                matches!(&refusal, Err(GuiError::Backend(message)) if message.contains("main thread")),
                "off the main thread the install must refuse with a typed error, got {refusal:?}"
            );
            assert_eq!(ui.backend().tray_icon_count(), 0);
            return;
        }

        let tray = ui
            .create_tray_icon("Native GUI Background Service")
            .expect("create tray icon");
        assert_eq!(ui.backend().tray_icon_count(), 1);
        assert!(ui.backend().has_tray_icon(tray));
        assert!(
            ui.backend().tray_icon_is_registered(tray),
            "creation must install a live NSStatusItem"
        );
        assert_eq!(ui.tray_icon(tray).expect("shared spec").id, tray);
        assert_eq!(
            ui.backend().tray_icon_tooltip(tray).as_deref(),
            Some("Native GUI Background Service")
        );
        assert_eq!(ui.backend().tray_icon_visible(tray), Some(true));
        assert_eq!(ui.backend().tray_icon_menu(tray), Some(None));

        ui.set_tray_icon_tooltip(tray, "Syncing 42%")
            .expect("update tray tooltip");
        assert_eq!(
            ui.backend().tray_icon_tooltip(tray).as_deref(),
            Some("Syncing 42%")
        );

        // An existing portable menu tree is reused; an unknown menu id is
        // refused without disturbing the live binding.
        let menu = ui.create_menu().expect("create menu");
        let _ = ui.add_menu_item(menu, "Exit").expect("add menu item");
        ui.set_tray_icon_menu(tray, Some(menu))
            .expect("bind tray menu");
        assert_eq!(ui.backend().tray_icon_menu(tray), Some(Some(menu)));
        assert!(matches!(
            ui.set_tray_icon_menu(tray, Some(MenuId(9_999))),
            Err(GuiError::Backend(_))
        ));
        assert_eq!(ui.backend().tray_icon_menu(tray), Some(Some(menu)));
        ui.set_tray_icon_menu(tray, None).expect("detach tray menu");
        assert_eq!(ui.backend().tray_icon_menu(tray), Some(None));

        // Visibility toggles the native status item in both records.
        ui.set_tray_icon_visible(tray, false)
            .expect("hide tray icon");
        assert_eq!(ui.backend().tray_icon_visible(tray), Some(false));
        ui.set_tray_icon_visible(tray, true)
            .expect("show tray icon");
        assert_eq!(ui.backend().tray_icon_visible(tray), Some(true));

        // Unknown tray ids are refused, not silently accepted.
        assert!(matches!(
            ui.set_tray_icon_tooltip(TrayIconId(9_999), "Missing"),
            Err(GuiError::WidgetNotFound(_))
        ));

        ui.destroy_tray_icon(tray).expect("destroy tray icon");
        assert_eq!(ui.backend().tray_icon_count(), 0);
        assert!(!ui.backend().has_tray_icon(tray));
        assert!(!ui.backend().tray_icon_is_registered(tray));
        ui.destroy_tray_icon(tray).expect("destroy is idempotent");
    }

    /// Reads the live AppKit frame of a widget as `(x, y, width, height)`.
    #[allow(dead_code)]
    fn frame_of(ui: &native_gui_core::Ui<MacosBackend>, id: WidgetId) -> (i32, i32, i32, i32) {
        ui.backend().native_frame(id).expect("native frame")
    }

    /// The automatic flow honours a `set_min_size`
    /// floor on a widget the app never sized explicitly, the way the Win32
    /// plan does. Before the fix the floor was dropped by the trait
    /// default and the widget fell back to its natural size.
    ///
    /// A live `NSWindow` cannot be created off the main thread, which libtest
    /// threads are on, so the flow parent here is a top-level `Container`:
    /// the flow rules the defect lives in are identical.
    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn automatic_layout_honors_min_size_floor() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        let root = ui.create(WidgetKind::Container, None).expect("root");
        ui.set_size(root, 960, 640).expect("root size");
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .expect("direction");

        // Sized *only* with a minimum, larger than its 320x240 natural box.
        let block = ui.create(WidgetKind::Canvas, None).expect("block");
        ui.attach(root, block).expect("attach block");
        ui.set_min_size(block, 900, 500).expect("floor");

        assert_eq!(
            frame_of(&ui, block),
            (0, 0, 900, 500),
            "a min-size-only widget must lay out at its floor"
        );

        #[cfg(feature = "widgets-data")]
        {
            // A floor below the natural size is a lower bound, not a pin.
            let natural = ui.create(WidgetKind::DataList, None).expect("natural");
            ui.attach(root, natural).expect("attach natural");
            ui.set_min_size(natural, 16, 16).expect("small floor");
            let (_, _, natural_width, natural_height) = frame_of(&ui, natural);
            assert!(
                natural_width > 16 && natural_height > 16,
                "a floor under the natural size must not shrink the widget: \
                 got {natural_width}x{natural_height}"
            );
        }

        // `(0, 0)` clears the floor and the plan sizes the widget again.
        ui.set_min_size(block, 0, 0).expect("clear floor");
        assert_eq!(
            frame_of(&ui, block),
            (0, 0, 320, 240),
            "clearing the floor returns the widget to its natural size"
        );

        // An anchored sibling keeps its pinned origin but is still sized up
        // to its floor (Win32 applies the same at an anchor). The position
        // must be recorded before `attach`, because attaching an unanchored
        // label asks AppKit to measure it, which is main-thread-only.
        let pinned = ui
            .create(WidgetKind::Label, Some("Pinned"))
            .expect("pinned");
        ui.set_position(pinned, 24, 8).expect("pinned position");
        ui.set_min_size(pinned, 620, 48).expect("pinned floor");
        ui.attach(root, pinned).expect("attach pinned");
        assert_eq!(
            frame_of(&ui, pinned),
            (24, 8, 620, 48),
            "an anchored widget keeps its origin and honours its floor"
        );

        // Clearing the floor does not shrink an anchored widget back: the
        // frame is the anchor's own geometry, so the last applied box stands.
        ui.set_min_size(pinned, 0, 0).expect("clear pinned floor");
        assert_eq!(frame_of(&ui, pinned), (24, 8, 620, 48));
    }

    /// Anchored widgets with explicit geometry (`set_position` / `set_size`)
    /// must not be moved or resized by automatic container reflow passes.
    #[cfg(feature = "widgets-text")]
    #[test]
    fn flow_layout_does_not_override_explicit_geometry() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        let parent_id = WidgetId(4241);
        let parent_spec = WidgetSpec::new(parent_id, WidgetKind::Container);
        backend.create_widget(&parent_spec).expect("create parent");
        backend.set_size(parent_id, 800, 600).expect("parent size");

        let widget_id = WidgetId(4242);
        let mut spec = WidgetSpec::new(widget_id, WidgetKind::TextInput);
        spec.parent = Some(parent_id);
        backend.create_widget(&spec).expect("create text input");
        backend.add_child(parent_id, widget_id).expect("add child");

        backend
            .set_position(widget_id, 20, 60)
            .expect("set_position");
        backend.set_size(widget_id, 300, 28).expect("set_size");

        assert_eq!(backend.native_frame(widget_id).unwrap(), (20, 60, 300, 28));

        // Reflow pass from container must not override explicit geometry:
        backend.reflow_from(parent_id);

        assert_eq!(
            backend.native_frame(widget_id).unwrap(),
            (20, 60, 300, 28),
            "reflow must not override explicit geometry"
        );

        // Nor may the shared `compute_layout` pass (Win32 and GTK parity).
        backend
            .set_layout_position(widget_id, 500, 0)
            .expect("set_layout_position");
        backend
            .set_layout_size(widget_id, 100, 20, false, false)
            .expect("set_layout_size");
        assert_eq!(
            backend.native_frame(widget_id).unwrap(),
            (20, 60, 300, 28),
            "set_layout_position and set_layout_size must not override explicit geometry"
        );
    }

    #[cfg(feature = "widgets-text")]
    #[test]
    fn markpad_cocoa_layout_parity_test() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        let window = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_size(window, 960, 640).unwrap();

        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        ui.set_flex_grow(root, 1.0).unwrap();
        ui.attach(window, root).unwrap();

        let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
        ui.attach(root, toolbar).unwrap();

        let body = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(body, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_flex_grow(body, 1.0).unwrap();
        ui.attach(root, body).unwrap();

        let editor = ui.create(WidgetKind::RichText, None).unwrap();
        ui.set_flex_grow(editor, 1.0).unwrap();
        ui.set_min_size(editor, 200, 200).unwrap();
        ui.attach(body, editor).unwrap();

        let status_bar = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(status_bar, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_min_size(status_bar, 0, 26).unwrap();
        ui.attach(root, status_bar).unwrap();

        ui.compute_layout(window, 960.0, 640.0).unwrap();

        assert_eq!(ui.backend().native_frame(root).unwrap(), (0, 0, 960, 640));
        assert_eq!(ui.backend().native_frame(toolbar).unwrap(), (0, 0, 200, 24));
        assert_eq!(ui.backend().native_frame(body).unwrap(), (0, 0, 960, 614));
        assert_eq!(ui.backend().native_frame(editor).unwrap(), (0, 0, 960, 614));
        assert_eq!(
            ui.backend().native_frame(status_bar).unwrap(),
            (0, 614, 960, 26)
        );
    }

    /// An unknown widget id is refused, and the refusal leaves the
    /// recorded floors untouched (transactional, Mock/Win32 parity).
    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn set_min_size_refuses_unknown_widgets() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        let root = ui.create(WidgetKind::Container, None).expect("root");
        let child = ui.create(WidgetKind::Canvas, None).expect("child");
        ui.attach(root, child).expect("attach child");
        ui.set_min_size(child, 600, 400).expect("floor");

        assert!(matches!(
            ui.set_min_size(WidgetId(9_999), 10, 10),
            Err(GuiError::WidgetNotFound(_))
        ));
        assert_eq!(
            ui.backend().native_frame(child).expect("native frame"),
            (0, 0, 600, 400),
            "a refused call must not disturb the recorded layout"
        );
    }

    /// Raw icon data takes the bitmap route, and bytes that fit no documented
    /// shape are refused transactionally. The shared `Ui`
    /// surface carries only a tooltip today, so this drives the spec directly.
    ///
    /// `NSImage`/`NSBitmapImageRep` are not window objects, so the decode half
    /// runs on any thread. Installing an `NSStatusItem` is main-thread only
    /// (`statusItemWithLength:` raises an Objective-C exception anywhere else) and libtest runs
    /// test bodies on worker threads, so that half is
    /// covered by `crates/native-gui/tests/cocoa_contracts.rs` and the
    /// `tray_live_smoke` example, which own a main thread; here the live step
    /// asserts the typed main-thread refusal instead of aborting the target.
    #[test]
    fn tray_icon_bytes_decode_or_refuse_transactionally() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        // A 2x2 straight-alpha RGBA raster in the shared `StockIcon` layout.
        let raster = TrayIconSpec::new(TrayIconId(1), "Raster").with_icon_bytes(vec![
            255, 0, 0, 255, //
            0, 255, 0, 128, //
            0, 0, 255, 255, //
            255, 255, 255, 0,
        ]);
        // The same decode the install path runs: the shared bytes build a
        // native image whose geometry comes from the raster.
        // SAFETY: `tray_icon_image` builds a `+1` `NSImage` for the borrowed bytes (no window object is created), the size read targets that live image, and the image is released exactly once on every path here.
        unsafe {
            let image = tray_icon_image(raster.icon_bytes.as_deref())
                .expect("a square RGBA raster must decode");
            assert_ne!(image, nil, "the raster must produce a live NSImage");
            let size: NSSize = msg_send![image, size];
            assert_eq!((size.width, size.height), (2.0, 2.0));
            release_object(image);
        }

        // Neither an encoded image nor a square raster: refused, with no
        // half-installed status item left behind.
        let broken =
            TrayIconSpec::new(TrayIconId(2), "Broken").with_icon_bytes(vec![1, 2, 3, 4, 5, 6, 7]);
        assert!(matches!(
            backend.create_tray_icon(&broken),
            Err(GuiError::Backend(_))
        ));
        assert!(!backend.has_tray_icon(TrayIconId(2)));
        assert_eq!(
            backend.tray_icon_count(),
            0,
            "a refused payload must not install anything"
        );

        if !is_appkit_main_thread() {
            // Regression: the main-thread precondition is a typed
            // refusal, never an uncatchable AppKit exception.
            let refusal = backend.create_tray_icon(&raster);
            assert!(
                matches!(&refusal, Err(GuiError::Backend(message)) if message.contains("main thread")),
                "off the main thread the install must refuse with a typed error, got {refusal:?}"
            );
            assert_eq!(backend.tray_icon_count(), 0);
            return;
        }

        backend
            .create_tray_icon(&raster)
            .expect("a square RGBA raster must install");
        assert!(backend.tray_icon_is_registered(TrayIconId(1)));

        backend
            .destroy_tray_icon(TrayIconId(1))
            .expect("destroy tray icon");
        assert_eq!(backend.tray_icon_count(), 0);
    }

    /// Collection controls return their default frame floor in `natural_size`
    /// rather than collapsing to a 10px scroll view fittingSize strip.
    /// Setting a button icon configures `NSImageLeft` (2) so title labels remain visible.
    #[test]
    fn collection_natural_size_and_button_icon_position_b1060() {
        assert_eq!(
            NS_IMAGE_LEFT, 2,
            "NS_IMAGE_LEFT must be NSImageLeft (2), not NSImageOnly (1)"
        );
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("create backend");
        let collection_kinds: &[WidgetKind] = &[
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView,
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid,
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea,
        ];
        for &kind in collection_kinds {
            let id = WidgetId(kind as u64 + 100);
            let spec = WidgetSpec::new(id, kind);
            backend
                .create_widget(&spec)
                .expect("create collection widget");
            let natural = backend.natural_size(id);
            let expected = default_size(kind);
            assert_eq!(
                natural,
                Some(expected),
                "{kind:?} natural size must equal default size {expected:?}, got {natural:?}"
            );
        }

        let btn_id = WidgetId(999);
        let mut btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        btn_spec.text = Some("Save".to_owned());
        backend.create_widget(&btn_spec).expect("create button");
        backend
            .set_icon(btn_id, Some(IconRole::Save))
            .expect("set save icon");
        let entry = backend.widgets.get(&btn_id).expect("btn entry");
        // SAFETY: The test runs on the main thread and inspects the live button view.
        let pos: u64 = unsafe { msg_send![entry.view, imagePosition] };
        assert_eq!(pos, 2, "button imagePosition must be NSImageLeft (2)");

        #[cfg(feature = "widgets-data")]
        {
            // Test ListView population
            let list_id = WidgetId(888);
            let list_spec = WidgetSpec::new(list_id, WidgetKind::ListView);
            backend.create_widget(&list_spec).expect("create list view");
            backend
                .set_data_list_items(list_id, &["Item 1".to_owned(), "Item 2".to_owned()])
                .expect("set list items");
            let table = collection_view(list_id).expect("table view exists");
            // SAFETY: The test runs on the main thread and inspects the live table view.
            let rows_after: i64 = unsafe { msg_send![table, numberOfRows] };
            assert_eq!(rows_after, 2, "table must have 2 rows");
        }
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn test_monospace_font_support() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        let text_area_id = WidgetId(8001);
        let spec = WidgetSpec::new(text_area_id, WidgetKind::TextArea).with_monospace(true);
        backend
            .create_widget(&spec)
            .expect("create text area with monospace");
        assert!(backend.is_monospace(text_area_id));

        backend
            .set_monospace(text_area_id, false)
            .expect("turn off monospace");
        assert!(!backend.is_monospace(text_area_id));

        backend
            .set_monospace(text_area_id, true)
            .expect("turn on monospace");
        assert!(backend.is_monospace(text_area_id));

        // Unsupported widget kind returns typed error
        let button_id = WidgetId(8002);
        let btn_spec = WidgetSpec::new(button_id, WidgetKind::Button);
        backend.create_widget(&btn_spec).expect("create button");
        assert!(matches!(
            backend.set_monospace(button_id, true),
            Err(GuiError::UnsupportedWidget("set_monospace"))
        ));

        // Cleanup removes monospace entry
        backend.remove(text_area_id).expect("remove text area");
        assert!(!backend.is_monospace(text_area_id));
    }

    #[test]
    fn test_cocoa_window_options_and_capabilities() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        let caps = backend.window_capabilities();
        assert!(caps.undecorated, "Cocoa supports borderless windows");
        assert!(caps.always_on_top, "Cocoa supports floating window levels");
        assert!(
            caps.uniform_translucency,
            "Cocoa supports window alphaValue"
        );
        assert!(caps.transient_ownership, "Cocoa supports addChildWindow");

        // Rejection on unknown widget
        let unknown_id = WidgetId(9100);
        let opts = WindowOptions::default();
        assert!(matches!(
            backend.set_window_options(unknown_id, &opts),
            Err(GuiError::WidgetNotFound(9100))
        ));

        // Rejection on non-window widget
        let btn_id = WidgetId(9101);
        let btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        backend.create_widget(&btn_spec).expect("create button");
        assert!(matches!(
            backend.set_window_options(btn_id, &opts),
            Err(GuiError::UnsupportedWidget("set_window_options"))
        ));

        // Dismiss popup on non-window
        assert!(backend.dismiss_popup(btn_id).is_ok());

        // Live NSWindow creation stays on the macOS hardware/main-thread lane.
        // Headless contract testing injects window entries directly to verify state management:
        let parent_id = WidgetId(9102);
        let child_id = WidgetId(9103);
        backend.widgets.insert(
            parent_id,
            NativeWidget {
                view: nil,
                scroll_view: None,
                scroll_vertical: false,
                scroll_horizontal: false,
                kind: WidgetKind::Window,
                parent: None,
                frame: Frame {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
                event_object: None,
                wrapper: None,
                companion: None,
                companion_target: None,
                companion_delegate: None,
            },
        );
        backend.widgets.insert(
            child_id,
            NativeWidget {
                view: nil,
                scroll_view: None,
                scroll_vertical: false,
                scroll_horizontal: false,
                kind: WidgetKind::Window,
                parent: None,
                frame: Frame {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 100,
                },
                event_object: None,
                wrapper: None,
                companion: None,
                companion_target: None,
                companion_delegate: None,
            },
        );

        let child_opts = WindowOptions {
            decorations: false,
            stacking: Stacking::AlwaysOnTop,
            opacity: 0.85,
            transient_for: Some(parent_id),
            ..Default::default()
        };

        backend
            .set_window_options(child_id, &child_opts)
            .expect("apply window options");
        let recorded = backend
            .window_options(child_id)
            .expect("window options recorded");
        assert!(!recorded.decorations);
        assert_eq!(recorded.stacking, Stacking::AlwaysOnTop);
        assert_eq!(recorded.opacity, 0.85);
        assert_eq!(recorded.transient_for, Some(parent_id));

        // Dismiss popup
        backend.dismiss_popup(child_id).expect("dismiss popup");

        // Clean teardown removes options and unregisters transient relationship
        backend.remove(child_id).expect("remove child window");
        assert!(backend.window_options(child_id).is_none());
        backend.remove(parent_id).expect("remove parent window");
    }

    #[test]
    fn test_cocoa_timer_lifecycle_and_cancellation() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        // 1. Capability inspection
        let caps = backend.timer_capabilities();
        assert!(caps.timers, "Cocoa must report timers supported");
        assert!(
            caps.widget_timers,
            "Cocoa must report widget_timers supported"
        );

        // 2. Start one-shot timer and duplicate rejection
        let spec_oneshot = TimerSpec {
            first_delay: Duration::from_millis(10),
            interval: None,
            coalesce: true,
        };
        let t1 = TimerId(701);
        backend
            .start_timer(t1, spec_oneshot)
            .expect("start timer 701");
        assert!(
            backend.start_timer(t1, spec_oneshot).is_err(),
            "duplicate timer must fail"
        );

        // Cancel unknown timer
        assert!(
            backend.cancel_timer(TimerId(9999)).is_err(),
            "unknown timer cancellation must fail"
        );

        // 3. Widget-scoped timer with RemoveOrHide stop policy
        let btn_id = WidgetId(8101);
        let btn_spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        backend.create_widget(&btn_spec).expect("create button");

        let t2 = TimerId(702);
        let spec_repeating = TimerSpec {
            first_delay: Duration::from_millis(5),
            interval: Some(Duration::from_millis(10)),
            coalesce: true,
        };
        backend
            .start_widget_timer(t2, btn_id, spec_repeating, TimerStopPolicy::RemoveOrHide)
            .expect("start widget timer 702");

        // Hide cancels RemoveOrHide timer
        backend.hide(btn_id).expect("hide button");
        assert!(
            backend.cancel_timer(t2).is_err(),
            "t2 should have been auto-cancelled on hide"
        );

        // 4. Widget-scoped timer with Remove policy
        let t3 = TimerId(703);
        backend
            .start_widget_timer(t3, btn_id, spec_repeating, TimerStopPolicy::Remove)
            .expect("start widget timer 703");
        backend.hide(btn_id).expect("hide button again");
        // Remove policy is not cancelled on hide
        assert!(backend.cancel_timer(t3).is_ok(), "t3 should still be live");

        // 5. Remove cancels widget-scoped timer
        let t4 = TimerId(704);
        backend
            .start_widget_timer(t4, btn_id, spec_repeating, TimerStopPolicy::Remove)
            .expect("start widget timer 704");
        backend.remove(btn_id).expect("remove button");
        assert!(
            backend.cancel_timer(t4).is_err(),
            "t4 should have been auto-cancelled on remove"
        );

        // 6. Timer firing and servicing
        let t5 = TimerId(705);
        backend
            .start_timer(
                t5,
                TimerSpec {
                    first_delay: Duration::from_millis(1),
                    interval: None,
                    coalesce: true,
                },
            )
            .expect("start fast timer 705");

        std::thread::sleep(Duration::from_millis(10));
        backend.service_due_timers().expect("service due timers");

        // Poll events should yield TimerFired
        let mut found_timer_event = false;
        while let Ok(Some(event)) = backend.poll_event() {
            if let UiEvent::TimerFired { timer, .. } = event {
                if timer == t5 {
                    found_timer_event = true;
                }
            }
        }
        assert!(found_timer_event, "t5 TimerFired event must be delivered");

        // Cleanup
        let _ = backend.cancel_timer(t1);
    }

    #[cfg(feature = "widgets-data")]
    #[test]
    fn test_cocoa_apply_row_delta() {
        let mut backend = CocoaBackend::new().expect("backend");
        let grid_id = WidgetId(9101);
        let mut grid_spec = WidgetSpec::new(grid_id, WidgetKind::DataGrid);
        grid_spec.data_grid_rows = Arc::new(vec![
            vec!["A0".to_owned(), "B0".to_owned()],
            vec!["A1".to_owned(), "B1".to_owned()],
            vec!["A2".to_owned(), "B2".to_owned()],
        ]);
        backend.create_widget(&grid_spec).expect("create grid");

        use native_gui_core::widgets::{RowKey, RowOp, RowSet};

        // 1. Insert row at index 1
        let insert_op = RowOp::Insert {
            index: 1,
            row: RowSet {
                key: RowKey(101),
                cells: vec!["A_new".to_owned(), "B_new".to_owned()],
            },
        };
        backend
            .apply_row_delta(grid_id, &[insert_op])
            .expect("apply insert");
        with_collection(grid_id, |entry| {
            assert_eq!(entry.rows.row_count(), 4);
            assert_eq!(entry.rows.cell(1, 0), "A_new");
        });

        // 2. Update row at index 0
        let update_op = RowOp::Update {
            index: 0,
            row: RowSet {
                key: RowKey(102),
                cells: vec!["A0_updated".to_owned(), "B0_updated".to_owned()],
            },
        };
        backend
            .apply_row_delta(grid_id, &[update_op])
            .expect("apply update");
        with_collection(grid_id, |entry| {
            assert_eq!(entry.rows.cell(0, 0), "A0_updated");
        });

        // 3. Move row from index 1 to 2
        let move_op = RowOp::Move {
            from_index: 1,
            to_index: 2,
            key: RowKey(101),
        };
        backend
            .apply_row_delta(grid_id, &[move_op])
            .expect("apply move");
        with_collection(grid_id, |entry| {
            assert_eq!(entry.rows.cell(2, 0), "A_new");
        });

        // 4. Remove row at index 2
        let remove_op = RowOp::Remove {
            index: 2,
            key: RowKey(101),
        };
        backend
            .apply_row_delta(grid_id, &[remove_op])
            .expect("apply remove");
        with_collection(grid_id, |entry| {
            assert_eq!(entry.rows.row_count(), 3);
        });

        // 5. Unsupported widget check
        let btn_id = WidgetId(9102);
        backend
            .create_widget(&WidgetSpec::new(btn_id, WidgetKind::Button))
            .expect("create button");
        assert!(backend.apply_row_delta(btn_id, &[]).is_err());
    }

    #[test]
    #[cfg(feature = "widgets-containers")]
    fn test_cocoa_split_pane_moved_event() {
        let mut backend = CocoaBackend::new().expect("backend");
        let split_id = WidgetId(9201);
        let left_id = WidgetId(9202);
        let right_id = WidgetId(9203);

        let mut split_spec = WidgetSpec::new(split_id, WidgetKind::SplitPane);
        split_spec.split_ratio = Some(75);
        backend.create_widget(&split_spec).expect("create split");
        backend
            .create_widget(&WidgetSpec::new(left_id, WidgetKind::Container))
            .expect("create left");
        backend
            .create_widget(&WidgetSpec::new(right_id, WidgetKind::Container))
            .expect("create right");

        backend.add_child(split_id, left_id).expect("attach left");
        backend.add_child(split_id, right_id).expect("attach right");
        backend.set_size(split_id, 400, 300).expect("set size");

        let mut found_split_event = false;
        while let Ok(Some(event)) = backend.poll_event() {
            if let UiEvent::SplitPaneMoved {
                widget_id,
                position,
                extent,
            } = event
            {
                if widget_id == split_id {
                    assert!(extent > 0);
                    assert!(position > 0);
                    found_split_event = true;
                }
            }
        }
        assert!(
            found_split_event,
            "SplitPaneMoved must be emitted for split view"
        );
    }

    /// `NSSplitView` is `isFlipped == YES` (top-down coordinates), so
    /// vertical splits (`isVertical == NO`), direction toggles, and
    /// `layout_managed` updates must position both panes top-down and sync the
    /// divider without collapsing either pane.
    #[test]
    #[cfg(feature = "widgets-containers")]
    fn split_pane_vertical_and_flipped_coords_preserve_both_panes() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend");
        let split_id = WidgetId(9211);
        let first_id = WidgetId(9212);
        let second_id = WidgetId(9213);

        let mut split_spec = WidgetSpec::new(split_id, WidgetKind::SplitPane);
        split_spec.split_ratio = Some(72);
        backend.create_widget(&split_spec).expect("create split");
        backend
            .create_widget(&WidgetSpec::new(first_id, WidgetKind::Container))
            .expect("create first pane");
        backend
            .create_widget(&WidgetSpec::new(second_id, WidgetKind::Container))
            .expect("create second pane");

        backend.add_child(split_id, first_id).expect("attach first");
        backend
            .add_child(split_id, second_id)
            .expect("attach second");
        backend.set_size(split_id, 600, 400).expect("set size");

        // Horizontal (side-by-side) 72/28 split.
        let (lx, ly, lw, lh) = backend.native_frame(first_id).expect("first horiz");
        let (rx, ry, rw, rh) = backend.native_frame(second_id).expect("second horiz");
        assert_eq!((lx, ly, lh), (0, 0, 400));
        assert_eq!((ry, rh), (0, 400));
        assert!(lw > rw && rw > 0);
        assert!(rx > lw);
        assert_eq!(rx + rw, 600);

        // Drain initial horizontal split events before switching to Vertical.
        while let Ok(Some(_)) = backend.poll_event() {}

        // Switch to Vertical (stacked top/bottom in flipped NSSplitView).
        backend
            .set_container_direction(split_id, ContainerDirection::Vertical)
            .expect("set vertical");
        let (tx, ty, tw, th) = backend.native_frame(first_id).expect("top vert");
        let (bx, by, bw, bh) = backend.native_frame(second_id).expect("bottom vert");
        assert_eq!((tx, ty, tw), (0, 0, 600));
        assert_eq!((bx, bw), (0, 600));
        assert!(
            th > bh && bh > 0,
            "72/28 ratio gives top {th} > bottom {bh}"
        );
        assert!(by > th, "bottom pane y={by} must sit below top h={th}");
        assert_eq!(by + bh, 400, "bottom pane must reach split bottom");

        let mut saw_vertical_event = false;
        while let Ok(Some(event)) = backend.poll_event() {
            if let UiEvent::SplitPaneMoved {
                widget_id,
                position,
                extent,
            } = event
            {
                if widget_id == split_id && extent == 400 && position == th {
                    saw_vertical_event = true;
                }
            }
        }
        assert!(
            saw_vertical_event,
            "vertical split must emit SplitPaneMoved with top pane height {th}"
        );

        // Toggle back to Horizontal: side-by-side ratio holds.
        backend
            .set_container_direction(split_id, ContainerDirection::Horizontal)
            .expect("restore horizontal");
        let (lx2, ly2, lw2, lh2) = backend.native_frame(first_id).expect("first restored");
        let (rx2, ry2, rw2, rh2) = backend.native_frame(second_id).expect("second restored");
        assert_eq!((lx2, ly2, lw2, lh2), (0, 0, lw, 400));
        assert_eq!((rx2, ry2, rw2, rh2), (rx, 0, rw, 400));

        // Layout-managed path (`compute_layout`): top-down flipped `NSSplitView`
        // coordinates preserve `(0, 200)` on the second pane instead of
        // double-inverting back onto `y = 0`, and re-toggling direction via
        // `set_container_direction` reflows both panes cleanly around the divider.
        backend
            .set_container_direction(split_id, ContainerDirection::Vertical)
            .expect("vertical for layout_managed");
        backend
            .set_layout_size(split_id, 600, 400, true, true)
            .expect("layout split");
        backend
            .set_layout_position(first_id, 0, 0)
            .expect("layout first pos");
        backend
            .set_layout_size(first_id, 600, 200, true, true)
            .expect("layout first size");
        backend
            .set_layout_position(second_id, 0, 200)
            .expect("layout second pos");
        backend
            .set_layout_size(second_id, 600, 200, true, true)
            .expect("layout second size");

        assert_eq!(
            backend.native_frame(first_id).expect("layout top"),
            (0, 0, 600, 200)
        );
        let (bx, by, bw, bh) = backend.native_frame(second_id).expect("layout bottom");
        assert_eq!((bx, bw), (0, 600));
        assert!(
            by > 200 && bh > 0 && by + bh == 400,
            "layout bottom pane keeps top-down offset below the NSSplitView divider: ({bx}, {by}, {bw}, {bh})"
        );

        backend
            .set_container_direction(split_id, ContainerDirection::Horizontal)
            .expect("toggle managed split horizontal");
        backend
            .set_container_direction(split_id, ContainerDirection::Vertical)
            .expect("toggle managed split vertical");
        let (rtx, rty, rtw, rth) = backend.native_frame(first_id).expect("reflowed top");
        let (rbx, rby, rbw, rbh) = backend.native_frame(second_id).expect("reflowed bottom");
        assert_eq!((rtx, rty, rtw), (0, 0, 600));
        assert_eq!((rbx, rbw), (0, 600));
        assert!(rby > rth && rbh > 0);
        assert_eq!(rby + rbh, 400);
    }

    #[test]
    fn test_cocoa_native_drag_capabilities_and_options() {
        let mut backend = CocoaBackend::new().expect("backend");
        let caps = backend.drag_capabilities();
        assert!(caps.text, "Cocoa must report text drag capability");
        assert!(
            caps.custom_mime,
            "Cocoa must report custom MIME drag capability"
        );
        assert!(
            caps.drop_feedback,
            "Cocoa must report drop feedback capability"
        );
        assert!(
            !caps.preview,
            "Cocoa drag preview remains false until typed image resources"
        );

        let container_id = WidgetId(9301);
        let button_id = WidgetId(9302);
        backend
            .create_widget(&WidgetSpec::new(container_id, WidgetKind::Container))
            .expect("create container");
        backend
            .create_widget(&WidgetSpec::new(button_id, WidgetKind::Button))
            .expect("create button");

        assert!(!backend.has_native_drag_source(button_id));
        assert!(!backend.has_native_drop_target(button_id));

        let source_opts = DragSourceOptions {
            kinds: vec![
                DragPayloadKind::Text,
                DragPayloadKind::Custom {
                    mime: "application/x-test-cocoa".to_string(),
                },
            ],
        };
        backend
            .set_drag_source_options(button_id, &source_opts)
            .expect("set drag source options");
        assert!(backend.has_native_drag_source(button_id));
        assert_eq!(
            backend.native_drag_source_options(button_id),
            Some(source_opts.clone())
        );

        let target_opts = DragTargetOptions {
            kinds: vec![DragPayloadKind::Custom {
                mime: "application/x-test-cocoa".to_string(),
            }],
            effect: DropEffect::Move,
        };
        backend
            .set_drag_target_options(button_id, &target_opts)
            .expect("set drag target options");
        assert!(backend.has_native_drop_target(button_id));
        assert_eq!(
            backend.native_drop_target_options(button_id),
            Some(target_opts.clone())
        );

        // Clear source
        backend
            .set_drag_source_options(button_id, &DragSourceOptions { kinds: vec![] })
            .expect("clear source");
        assert!(!backend.has_native_drag_source(button_id));

        // Clear target
        backend
            .set_drag_target_options(
                button_id,
                &DragTargetOptions {
                    kinds: vec![],
                    effect: DropEffect::None,
                },
            )
            .expect("clear target");
        assert!(!backend.has_native_drop_target(button_id));
    }

    #[test]
    fn test_cocoa_native_drag_session_lifecycle_and_ordering() {
        let mut backend = CocoaBackend::new().expect("backend");
        let container_id = WidgetId(9311);
        let source_id = WidgetId(9312);
        let target_id = WidgetId(9313);

        backend
            .create_widget(&WidgetSpec::new(container_id, WidgetKind::Container))
            .expect("create container");
        backend
            .create_widget(&WidgetSpec::new(source_id, WidgetKind::Button))
            .expect("create button");
        backend
            .create_widget(&WidgetSpec::new(target_id, WidgetKind::Container))
            .expect("create target");

        let source_opts = DragSourceOptions {
            kinds: vec![
                DragPayloadKind::Text,
                DragPayloadKind::Custom {
                    mime: "application/x-test-cocoa".to_string(),
                },
            ],
        };
        let target_opts = DragTargetOptions {
            kinds: vec![DragPayloadKind::Custom {
                mime: "application/x-test-cocoa".to_string(),
            }],
            effect: DropEffect::Move,
        };

        backend
            .set_drag_source_options(source_id, &source_opts)
            .expect("set source options");
        backend
            .set_drag_target_options(target_id, &target_opts)
            .expect("set target options");

        // Drain any pending events
        while let Ok(Some(_)) = backend.poll_event() {}

        let session = backend
            .cocoa_start_drag_session(source_id)
            .expect("start session");
        assert_eq!(session, DragSessionId(1));

        let entered = backend
            .cocoa_drag_enter(session, target_id, (10, 20))
            .expect("drag enter");
        assert!(entered);

        let moved = backend.cocoa_drag_move(session, target_id, (15, 25));
        assert!(moved);

        let dropped = backend
            .cocoa_drag_drop(
                session,
                target_id,
                (20, 30),
                DragPayload::Custom {
                    mime: "application/x-test-cocoa".to_string(),
                    bytes: vec![42, 43, 44],
                },
            )
            .expect("drag drop");
        assert!(dropped);

        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragSessionStarted {
                widget_id: source_id,
                session,
                kinds: source_opts.kinds,
            })
        );
        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragEntered {
                target: target_id,
                session,
                position: (10, 20),
                offered: vec!["application/x-test-cocoa".to_string()],
            })
        );
        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragMoved {
                target: target_id,
                session,
                position: (15, 25),
            })
        );
        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragDropped {
                target: target_id,
                session,
                position: (20, 30),
                payload: DragPayload::Custom {
                    mime: "application/x-test-cocoa".to_string(),
                    bytes: vec![42, 43, 44],
                },
                effect: DropEffect::Move,
            })
        );
        assert_eq!(backend.poll_event().unwrap(), None);
    }

    #[test]
    fn test_cocoa_native_drag_session_removal_cancellation() {
        let mut backend = CocoaBackend::new().expect("backend");
        let container_id = WidgetId(9321);
        let source_id = WidgetId(9322);

        backend
            .create_widget(&WidgetSpec::new(container_id, WidgetKind::Container))
            .expect("create container");
        backend
            .create_widget(&WidgetSpec::new(source_id, WidgetKind::Button))
            .expect("create button");

        let source_opts = DragSourceOptions {
            kinds: vec![DragPayloadKind::Text],
        };
        backend
            .set_drag_source_options(source_id, &source_opts)
            .expect("set source options");

        while let Ok(Some(_)) = backend.poll_event() {}

        let session = backend
            .cocoa_start_drag_session(source_id)
            .expect("start session");

        backend.remove(source_id).expect("remove source widget");

        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragSessionStarted {
                widget_id: source_id,
                session,
                kinds: vec![DragPayloadKind::Text],
            })
        );
        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragCancelled {
                session,
                reason: DropCancelReason::SourceRemoved,
            })
        );
    }

    #[test]
    fn test_cocoa_native_drag_session_user_cancellation() {
        let mut backend = CocoaBackend::new().expect("backend");
        let container_id = WidgetId(9331);
        let source_id = WidgetId(9332);

        backend
            .create_widget(&WidgetSpec::new(container_id, WidgetKind::Container))
            .expect("create container");
        backend
            .create_widget(&WidgetSpec::new(source_id, WidgetKind::Button))
            .expect("create button");

        let source_opts = DragSourceOptions {
            kinds: vec![DragPayloadKind::Text],
        };
        backend
            .set_drag_source_options(source_id, &source_opts)
            .expect("set source options");

        while let Ok(Some(_)) = backend.poll_event() {}

        let session = backend
            .cocoa_start_drag_session(source_id)
            .expect("start session");

        let cancelled = backend.cocoa_cancel_drag_session(session, DropCancelReason::Escape);
        assert!(cancelled);

        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragSessionStarted {
                widget_id: source_id,
                session,
                kinds: vec![DragPayloadKind::Text],
            })
        );
        assert_eq!(
            backend.poll_event().unwrap(),
            Some(UiEvent::DragCancelled {
                session,
                reason: DropCancelReason::Escape,
            })
        );
    }

    #[test]
    fn decorative_button_titles_strip_leading_glyphs() {
        assert!(title_is_only_decorative("<"));
        assert!(title_is_only_decorative(" > "));
        assert!(title_is_only_decorative("<<"));
        assert_eq!(
            title_without_leading_glyphs("Launch example"),
            "Launch example"
        );
        assert_eq!(title_without_leading_glyphs("< Back"), "Back");
        let play = "\u{25B6}";
        assert_eq!(
            title_without_leading_glyphs(&format!("{play}  Launch example")),
            "Launch example"
        );
        assert!(!title_is_only_decorative(&format!(
            "{play}  Launch example"
        )));
    }

    #[test]
    fn font_with_traits_keeps_the_requested_point_size() {
        let _guard = class_registration_guard();
        // SAFETY: The test runs on the main thread and only inspects fonts created here.
        unsafe {
            let base: id = msg_send![class!(NSFont), systemFontOfSize: 13.0f64];
            assert!(!base.is_null());
            for (bold, italic) in [(true, false), (false, true), (true, true)] {
                let font = font_with_traits(base, 13.0, bold, italic);
                assert!(!font.is_null(), "bold={bold} italic={italic}");
                let size: f64 = msg_send![font, pointSize];
                assert!(
                    (size - 13.0).abs() < 0.05,
                    "bold={bold} italic={italic} produced {size} pt, want 13"
                );
            }
        }
    }

    #[test]
    fn text_only_toolbar_items_do_not_duplicate_their_label() {
        let _guard = class_registration_guard();
        if !is_appkit_main_thread() {
            // `NSToolbarItem setTitle:` uses Auto Layout; libtest worker
            // threads cannot safely construct a titled item.
            return;
        }
        // SAFETY: AppKit stays on the main thread; the item is created and released in this test.
        unsafe {
            let tool = ToolSpec::new(ToolId(11), "Left").with_display(ToolDisplay::TextOnly);
            let item = make_toolbar_item(WidgetId(1), &tool);
            assert!(!item.is_null());
            let label: id = msg_send![item, label];
            let label = if label.is_null() {
                String::new()
            } else {
                nsstring_to_string(label)
            };
            let title: id = msg_send![item, title];
            let title = if title.is_null() {
                String::new()
            } else {
                nsstring_to_string(title)
            };
            assert_eq!(
                title, "Left",
                "text-only tools draw their name on the bezel"
            );
            assert_eq!(
                label, "",
                "text-only tools must not also show a caption under the bezel"
            );
        }
    }

    #[test]
    fn tools_without_an_icon_do_not_duplicate_their_label() {
        let _guard = class_registration_guard();
        if !is_appkit_main_thread() {
            // `NSToolbarItem setTitle:` uses Auto Layout; libtest worker
            // threads cannot safely construct a titled item.
            return;
        }
        // SAFETY: AppKit stays on the main thread; the item is created and released in this test.
        unsafe {
            let tool = ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10));
            let item = make_toolbar_item(WidgetId(1), &tool);
            assert!(!item.is_null());
            let label: id = msg_send![item, label];
            let label = if label.is_null() {
                String::new()
            } else {
                nsstring_to_string(label)
            };
            let title: id = msg_send![item, title];
            let title = if title.is_null() {
                String::new()
            } else {
                nsstring_to_string(title)
            };
            assert_eq!(
                title, "Left",
                "icon-less tools draw their name on the bezel"
            );
            assert_eq!(
                label, "",
                "icon-less tools must not also show a caption under the bezel"
            );
        }
    }

    #[test]
    fn button_icon_hides_a_title_that_is_only_a_glyph() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("create backend");
        let btn_id = WidgetId(9101);
        let mut spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        spec.text = Some("<".to_owned());
        backend.create_widget(&spec).expect("create button");
        backend
            .set_icon(btn_id, Some(IconRole::NavigateBack))
            .expect("set icon");
        let entry = backend.widgets.get(&btn_id).expect("btn entry");
        // SAFETY: The test runs on the main thread and inspects the live button.
        let pos: u64 = unsafe { msg_send![entry.view, imagePosition] };
        assert_eq!(
            pos, NS_IMAGE_ONLY,
            "a title that is only a chevron should hide behind the stock image"
        );
    }

    #[test]
    fn button_icon_strips_a_leading_glyph_from_a_titled_button() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("create backend");
        let btn_id = WidgetId(9102);
        let mut spec = WidgetSpec::new(btn_id, WidgetKind::Button);
        spec.text = Some(format!("{}  Launch example", '\u{25B6}'));
        backend.create_widget(&spec).expect("create button");
        backend
            .set_icon(btn_id, Some(IconRole::Play))
            .expect("set icon");
        let entry = backend.widgets.get(&btn_id).expect("btn entry");
        // SAFETY: The test runs on the main thread and inspects the live button.
        unsafe {
            let pos: u64 = msg_send![entry.view, imagePosition];
            assert_eq!(pos, NS_IMAGE_LEFT);
            let title: id = msg_send![entry.view, title];
            assert_eq!(nsstring_to_string(title), "Launch example");
        }
    }

    #[test]
    fn toolbar_host_compaction_does_not_shift_preceding_siblings_or_drift() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        let window = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_size(window, 800, 600).unwrap();

        let column = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .unwrap();
        ui.set_flex_grow(column, 1.0).unwrap();
        ui.attach(window, column).unwrap();

        // Sibling 0: tab bar
        let tab_bar = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(tab_bar, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_min_size(tab_bar, 0, 32).unwrap();
        ui.attach(column, tab_bar).unwrap();

        // Sibling 1: toolbar row hosting a Toolbar
        let toolbar_row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(toolbar_row, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_min_size(toolbar_row, 0, 32).unwrap();
        ui.attach(column, toolbar_row).unwrap();
        let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
        ui.attach(toolbar_row, toolbar).unwrap();

        // Sibling 2: path row
        let path_row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(path_row, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_min_size(path_row, 0, 32).unwrap();
        ui.attach(column, path_row).unwrap();

        // Sibling 3: main content split
        let content = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_flex_grow(content, 1.0).unwrap();
        ui.attach(column, content).unwrap();

        ui.compute_layout(window, 800.0, 600.0).unwrap();

        let tab_bar_frame_1 = ui.backend().native_frame(tab_bar).unwrap();
        let path_row_frame_1 = ui.backend().native_frame(path_row).unwrap();

        assert_eq!(
            tab_bar_frame_1.1, 0,
            "preceding sibling (tab_bar) must never be shifted up into negative y"
        );
        assert!(
            path_row_frame_1.1 >= tab_bar_frame_1.1 + tab_bar_frame_1.3,
            "path_row (y={}) must not overlap tab_bar (y={}, h={})",
            path_row_frame_1.1,
            tab_bar_frame_1.1,
            tab_bar_frame_1.3
        );

        // Re-layout pass must be idempotent and produce identical coordinates
        ui.compute_layout(window, 800.0, 600.0).unwrap();
        let tab_bar_frame_2 = ui.backend().native_frame(tab_bar).unwrap();
        let path_row_frame_2 = ui.backend().native_frame(path_row).unwrap();

        assert_eq!(
            tab_bar_frame_1, tab_bar_frame_2,
            "tab_bar frame must not drift"
        );
        assert_eq!(
            path_row_frame_1, path_row_frame_2,
            "path_row frame must not drift"
        );
    }

    /// Default-height flow slots keep their full
    /// default height without vertical inset, while explicitly taller slots
    /// vertically center fixed-height controls.
    #[test]
    fn fixed_height_fit_keeps_default_flow_slots_and_centers_taller_slots() {
        // Default Label height (20 pt) with ~16 pt AppKit fitting height must
        // NOT shrink or add a 2 pt inset (preserves automatic flow and
        // gui_widget_background_colors 20 pt row height).
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Label, NSSize::new(38.0, 20.0), 16.0),
            (NSSize::new(38.0, 20.0), 0.0)
        );
        // Smaller explicit height also keeps its slot unchanged.
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Label, NSSize::new(260.0, 18.0), 16.0),
            (NSSize::new(260.0, 18.0), 0.0)
        );
        // Larger-font Label at its own fitting height must not shrink or shift.
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Label, NSSize::new(120.0, 28.0), 28.0),
            (NSSize::new(120.0, 28.0), 0.0)
        );
        // Taller slot (e.g. gui_drawing_board Size/Alpha `set_size(..., 30)`)
        // centers the 16 pt text cleanly inside 30 pt.
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Label, NSSize::new(56.0, 30.0), 16.0),
            (NSSize::new(56.0, 16.0), 7.0)
        );

        #[cfg(feature = "widgets-text")]
        {
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::LinkLabel, NSSize::new(200.0, 20.0), 16.0),
                (NSSize::new(200.0, 20.0), 0.0)
            );
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::LinkLabel, NSSize::new(160.0, 30.0), 16.0),
                (NSSize::new(160.0, 16.0), 7.0)
            );
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::TextInput, NSSize::new(240.0, 24.0), 21.0),
                (NSSize::new(240.0, 24.0), 0.0)
            );
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::TextInput, NSSize::new(400.0, 28.0), 21.0),
                (NSSize::new(400.0, 21.0), 3.0)
            );
        }

        #[cfg(feature = "widgets-pickers")]
        {
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::DatePicker, NSSize::new(160.0, 24.0), 22.0),
                (NSSize::new(160.0, 24.0), 0.0)
            );
            assert_eq!(
                fit_fixed_height_slot(WidgetKind::DatePicker, NSSize::new(240.0, 40.0), 22.0),
                (NSSize::new(240.0, 22.0), 9.0)
            );
        }

        // Non-fixed-height widgets always keep their full slot.
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Button, NSSize::new(100.0, 48.0), 16.0),
            (NSSize::new(100.0, 48.0), 0.0)
        );
        assert_eq!(
            fit_fixed_height_slot(WidgetKind::Container, NSSize::new(400.0, 300.0), 16.0),
            (NSSize::new(400.0, 300.0), 0.0)
        );
    }

    /// Automatic vertical flow preserves `default_size(kind).1` slot
    /// heights and `y + h + FLOW_GAP` stacking for default Labels/LinkLabels/
    /// TextInputs without shrinking or adding a vertical inset.
    #[test]
    fn default_height_flow_labels_preserve_slot_origin_and_height() {
        let _guard = class_registration_guard();
        let backend = MacosBackend::new().expect("backend should initialize");
        let mut ui = native_gui_core::Ui::new(backend);

        // Plan a default-height vertical flow (Label -> TextInput -> Button)
        // and verify `fit_fixed_height_slot` leaves the default heights intact.
        let label_h = default_size(WidgetKind::Label).1;
        #[cfg(feature = "widgets-text")]
        let input_h = default_size(WidgetKind::TextInput).1;
        let btn_h = default_size(WidgetKind::Button).1;

        let children = vec![
            FlowChild {
                id: WidgetId(1),
                anchored: None,
                explicit_size: false,
                fills_cross: false,
                grows: false,
                width: 48,
                height: label_h,
                min_width: 0,
                min_height: 0,
            },
            #[cfg(feature = "widgets-text")]
            FlowChild {
                id: WidgetId(2),
                anchored: None,
                explicit_size: false,
                fills_cross: false,
                grows: false,
                width: 240,
                height: input_h,
                min_width: 0,
                min_height: 0,
            },
            FlowChild {
                id: WidgetId(3),
                anchored: None,
                explicit_size: false,
                fills_cross: false,
                grows: false,
                width: 80,
                height: btn_h,
                min_width: 0,
                min_height: 0,
            },
        ];
        let params = FlowParams {
            horizontal: false,
            gap: FLOW_GAP,
            padding: 0,
            top_inset: 0,
            shrink: true,
        };
        let (frames, _) = plan_flow(&children, params, Some((500, 400)));
        let (lbl_size, lbl_inset) = fit_fixed_height_slot(
            WidgetKind::Label,
            NSSize::new(f64::from(frames[0].1.width), f64::from(frames[0].1.height)),
            16.0,
        );
        assert_eq!(frames[0].1.y, 0);
        assert_eq!(lbl_size.height as i32, label_h);
        assert_eq!(lbl_inset, 0.0);
        assert_eq!(
            frames[1].1.y,
            frames[0].1.y + (lbl_size.height as i32) + FLOW_GAP
        );

        // Live AppKit `attach` on a Label calls `fittingSize`, which AppKit
        // restricts to the main thread; run the live flow assertion when on main.
        if is_appkit_main_thread() {
            let flow_root = ui.create(WidgetKind::Container, None).expect("flow root");
            ui.set_size(flow_root, 400, 300).expect("flow root size");
            let flow_label = ui
                .create(WidgetKind::Label, Some("Value"))
                .expect("flow label");
            ui.attach(flow_root, flow_label).expect("attach flow label");
            let (lx, ly, _, lh) = ui.backend().native_frame(flow_label).expect("frame");
            assert_eq!((lx, ly), (0, 0));
            assert_eq!(lh, label_h);
        } else {
            // Off the main thread, anchoring with explicit non-origin geometry
            // skips `fittingSize` while preserving `set_size(..., 30)`.
            let root = ui.create(WidgetKind::Container, None).expect("root");
            ui.set_size(root, 400, 300).expect("root size");
            let label = ui.create(WidgetKind::Label, Some("Size")).expect("label");
            ui.set_position(label, 12, 8).expect("label position");
            ui.set_size(label, 56, 30).expect("label size");
            ui.attach(root, label).expect("attach label");
            assert_eq!(
                ui.backend().native_frame(label).expect("frame"),
                (12, 8, 56, 30)
            );
        }
    }

    #[test]
    fn spin_box_text_parsing_clamping_and_stepping_match_bounds() {
        assert_eq!(parse_spin_box_text("4"), Some(4));
        assert_eq!(parse_spin_box_text("  -7 "), Some(-7));
        assert_eq!(parse_spin_box_text(""), None);
        assert_eq!(parse_spin_box_text("-"), None);
        assert_eq!(parse_spin_box_text("2wor"), None);

        assert_eq!(clamp_spin_box_value(0, 1.0, 10.0), 1);
        assert_eq!(clamp_spin_box_value(50, 1.0, 10.0), 10);
        assert_eq!(clamp_spin_box_value(6, 1.0, 10.0), 6);

        #[cfg(feature = "widgets-range")]
        {
            assert_eq!(step_spin_box_value(4, 1.0, 1, 1.0, 10.0), 5);
            assert_eq!(step_spin_box_value(4, 1.0, -1, 1.0, 10.0), 3);
            assert_eq!(step_spin_box_value(1, 2.0, -1, 1.0, 10.0), 1);
            assert_eq!(step_spin_box_value(9, 5.0, 1, 1.0, 10.0), 10);
        }
    }

    #[test]
    #[cfg(feature = "widgets-range")]
    fn spin_box_delegate_syncs_typing_clamps_commits_and_steps_arrow_keys() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let widget_id = WidgetId(88);
        let mut spec = WidgetSpec::new(widget_id, WidgetKind::SpinBox);
        spec.range = Some((1, 10));
        spec.step = Some(1);
        spec.value = Some(1);

        let mut backend = MacosBackend::new().expect("backend should initialize");
        backend
            .create_widget(&spec)
            .expect("SpinBox should be created");

        let (stepper, field, field_target, delegate, stepper_target) = {
            let entry = backend.native(widget_id).expect("SpinBox entry");
            (
                entry.view,
                entry.companion.expect("SpinBox field"),
                entry.companion_target.expect("SpinBox field target"),
                entry.companion_delegate.expect("SpinBox delegate"),
                entry.event_object.expect("SpinBox stepper target"),
            )
        };

        // SAFETY: Controls and delegate are live on the backend until `remove()` below; selectors/ABIs match AppKit contracts.
        unsafe {
            let send_change = |text: &str| {
                let s = make_nsstring(text);
                let _: () = msg_send![field, setStringValue: s];
                release_object(s);
                let name = make_nsstring("NativeGuiSpinBoxTextDidChange");
                let notif: id =
                    msg_send![class!(NSNotification), notificationWithName: name, object: field];
                release_object(name);
                handle_spin_box_text_changed(delegate, sel!(controlTextDidChange:), notif);
            };
            let send_end_edit = || {
                let name = make_nsstring("NativeGuiSpinBoxTextDidEndEditing");
                let notif: id =
                    msg_send![class!(NSNotification), notificationWithName: name, object: field];
                release_object(name);
                handle_spin_box_editing_ended(delegate, sel!(controlTextDidEndEditing:), notif);
            };

            // Live edit syncs stepper and emits ValueChanged immediately.
            send_change("4");
            let stepper_val: i64 = msg_send![stepper, integerValue];
            assert_eq!(stepper_val, 4);
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 4,
                }]
            );

            // End-editing on the same value emits no duplicate event.
            send_end_edit();
            assert!(drain_bridged_events().is_empty());

            // Non-numeric input neither corrupts stepper nor emits prefix value; blur restores valid text.
            send_change("2wor");
            let stepper_val: i64 = msg_send![stepper, integerValue];
            assert_eq!(stepper_val, 4);
            assert!(drain_bridged_events().is_empty());
            send_end_edit();
            assert!(drain_bridged_events().is_empty());
            let restored = nsstring_to_string(msg_send![field, stringValue]);
            assert_eq!(restored, "4");

            // Out-of-range typing clamps stepper/event cleanly, and Return normalizes field display.
            send_change("50");
            let stepper_val: i64 = msg_send![stepper, integerValue];
            assert_eq!(stepper_val, 10);
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 10,
                }]
            );
            let _: () = msg_send![field_target, nativeGuiHandleAction: field];
            assert!(drain_bridged_events().is_empty());
            let clamped_text = nsstring_to_string(msg_send![field, stringValue]);
            assert_eq!(clamped_text, "10");

            // Programmatic field override committed directly via Return still clamps & emits once.
            let raw = make_nsstring("25");
            let _: () = msg_send![field, setStringValue: raw];
            release_object(raw);
            let _: () = msg_send![stepper, setDoubleValue: 2.0f64];
            let _: () = msg_send![field_target, nativeGuiHandleAction: field];
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 10,
                }]
            );
            assert_eq!(nsstring_to_string(msg_send![field, stringValue]), "10");

            // Stepper click action syncs field back from stepper.
            let _: () = msg_send![stepper, setDoubleValue: 9.0f64];
            let _: () = msg_send![stepper_target, nativeGuiHandleAction: stepper];
            assert_eq!(nsstring_to_string(msg_send![field, stringValue]), "9");
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 9,
                }]
            );

            // Up/Down arrow commands step cleanly within [1, 10].
            let handled_up: BOOL = handle_spin_box_command(
                delegate,
                sel!(control:textView:doCommandBySelector:),
                field,
                nil,
                sel!(moveUp:),
            );
            assert_eq!(handled_up, YES);
            assert_eq!(nsstring_to_string(msg_send![field, stringValue]), "10");
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 10,
                }]
            );

            let handled_down: BOOL = handle_spin_box_command(
                delegate,
                sel!(control:textView:doCommandBySelector:),
                field,
                nil,
                sel!(moveDown:),
            );
            assert_eq!(handled_down, YES);
            assert_eq!(nsstring_to_string(msg_send![field, stringValue]), "9");
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::ValueChanged {
                    widget_id,
                    value: 9,
                }]
            );
        }

        backend
            .remove(widget_id)
            .expect("SpinBox should be removed");
        assert!(drain_bridged_events().is_empty());
    }

    #[cfg(feature = "widgets-containers")]
    #[test]
    fn tabs_set_tab_items_persists_pre_attach_labels_and_selection_b1748() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");
        let tabs = WidgetId(9910);
        backend
            .create_widget(&WidgetSpec::new(tabs, WidgetKind::Tabs))
            .expect("create tabs");

        let labels = vec![
            "General".to_owned(),
            "Editor".to_owned(),
            "Advanced".to_owned(),
        ];
        backend
            .set_tab_items(tabs, &labels)
            .expect("pre-attach set_tab_items");
        backend
            .set_selected_index(tabs, 1)
            .expect("pre-attach set_selected_index");

        assert_eq!(backend.tab_items.get(&tabs), Some(&labels));
        assert_eq!(backend.pending_tab_selections.get(&tabs), Some(&1));

        let updated = vec!["Alpha".to_owned(), "Beta".to_owned()];
        backend
            .set_tab_items(tabs, &updated)
            .expect("overwrite pre-attach tab_items");
        assert_eq!(backend.tab_items.get(&tabs), Some(&updated));

        backend.remove(tabs).expect("remove tabs");
        assert!(!backend.tab_items.contains_key(&tabs));
        assert!(!backend.pending_tab_selections.contains_key(&tabs));
    }

    #[test]
    fn scrolling_container_and_split_pane_ignore_stale_layout_positions_b1748() {
        let _guard = class_registration_guard();
        let mut backend = MacosBackend::new().expect("backend should initialize");

        // 1. Scrolling vertical container keeps unflipped document offsets and refuses compression.
        let rows = WidgetId(9921);
        backend
            .create_widget(&WidgetSpec::new(rows, WidgetKind::Container))
            .unwrap();
        backend
            .set_container_direction(rows, ContainerDirection::Vertical)
            .unwrap();
        backend.set_container_gap(rows, 2).unwrap();
        backend.set_container_scroll(rows, true, false).unwrap();
        backend.set_size(rows, 936, 430).unwrap();

        let mut row_ids = Vec::new();
        for offset in 0..20u64 {
            let row = WidgetId(9930 + offset);
            backend
                .create_widget(&WidgetSpec::new(row, WidgetKind::Container))
                .unwrap();
            backend.set_size(row, 918, 34).unwrap();
            backend.add_child(rows, row).unwrap();
            row_ids.push(row);
        }

        assert_eq!(backend.native_frame(row_ids[0]), Some((0, 0, 918, 34)));
        assert_eq!(backend.native_frame(row_ids[1]), Some((0, 36, 918, 34)));
        assert_eq!(
            backend.native_frame(row_ids[19]),
            Some((0, 19 * 36, 918, 34))
        );

        // Simulate layout squeezing row1/row19 into 430pt; backend must preserve flow offsets.
        backend.set_layout_position(row_ids[1], 0, 16).unwrap();
        backend.set_layout_position(row_ids[19], 0, 396).unwrap();
        assert_eq!(backend.native_frame(row_ids[0]), Some((0, 0, 918, 34)));
        assert_eq!(backend.native_frame(row_ids[1]), Some((0, 36, 918, 34)));
        assert_eq!(
            backend.native_frame(row_ids[19]),
            Some((0, 19 * 36, 918, 34))
        );
        backend.remove(rows).unwrap();

        // 2. SplitPane with explicit pane sizes preserves reflow_split geometry across set_layout_position.
        #[cfg(feature = "widgets-containers")]
        {
            let split = WidgetId(9961);
            let left = WidgetId(9962);
            let right = WidgetId(9963);
            let mut split_spec = WidgetSpec::new(split, WidgetKind::SplitPane);
            split_spec.split_ratio = Some(30);
            backend.create_widget(&split_spec).unwrap();
            backend
                .create_widget(&WidgetSpec::new(left, WidgetKind::Container))
                .unwrap();
            backend
                .create_widget(&WidgetSpec::new(right, WidgetKind::Container))
                .unwrap();
            backend.add_child(split, left).unwrap();
            backend.add_child(split, right).unwrap();
            backend.set_size(split, 960, 500).unwrap();
            backend.set_size(left, 288, 500).unwrap();
            backend.set_size(right, 664, 500).unwrap();

            let before = backend.native_frame(right).expect("right pane frame");
            backend.set_layout_position(right, 296, 0).unwrap();
            assert_eq!(backend.native_frame(right), Some(before));
            assert_eq!(before.0 + before.2, 960);
            assert!(before.2 >= 664);
            backend.remove(split).unwrap();
        }
    }

    #[test]
    #[cfg(feature = "widgets-canvas")]
    fn cocoa_scroll_deltas_honor_precise_flag() {
        assert_eq!(cocoa_scroll_deltas(0.0, 1.0, false), (0.0, 1.0));
        // AppKit negative dx (scroll right) maps to positive delta_x.
        assert_eq!(cocoa_scroll_deltas(-2.0, -1.0, false), (2.0, -1.0));
        assert_eq!(cocoa_scroll_deltas(15.0, -25.0, true), (-1.5, -2.5));
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn text_area_delegate_reports_edits_and_ignores_programmatic_set_text() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let widget_id = WidgetId(9971);
        let mut backend = MacosBackend::new().expect("backend should initialize");
        backend
            .create_widget(&WidgetSpec::new(widget_id, WidgetKind::TextArea))
            .expect("text area should be created");
        let entry = backend.native(widget_id).expect("text area entry");
        let delegate = entry
            .event_object
            .expect("TextArea should retain a text delegate");
        let scroll = entry.view;

        // SAFETY: The native scroll view, documentView NSTextView, and delegate are live under this test guard.
        unsafe {
            let doc: id = msg_send![scroll, documentView];
            assert_ne!(doc, nil, "TextArea scroll view must have a documentView");
            let assigned_delegate: id = msg_send![doc, delegate];
            assert_eq!(
                assigned_delegate, delegate,
                "TextArea documentView must have the text area delegate installed"
            );
            let responds_change: BOOL =
                msg_send![delegate, respondsToSelector: sel!(textDidChange:)];
            assert_eq!(responds_change, YES);
            let responds_cmd: BOOL =
                msg_send![delegate, respondsToSelector: sel!(textView:doCommandBySelector:)];
            assert_eq!(
                responds_cmd, NO,
                "TextArea delegate must not hijack Backtab focus navigation"
            );
            let responds_sel: BOOL =
                msg_send![delegate, respondsToSelector: sel!(textViewDidChangeSelection:)];
            assert_eq!(
                responds_sel, NO,
                "TextArea delegate must not emit cursor SelectionChanged events"
            );

            // Missing/nil notifications must be ignored cleanly.
            handle_rich_text_did_change(delegate, sel!(textDidChange:), nil);
            assert_eq!(drain_bridged_events(), Vec::<UiEvent>::new());

            // Dispatching textDidChange: with a live NSTextView reports TextChanged.
            let name = make_nsstring("NSTextDidChangeNotification");
            let notification: id =
                msg_send![class!(NSNotification), notificationWithName: name, object: doc];
            release_object(name);
            handle_rich_text_did_change(delegate, sel!(textDidChange:), notification);
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::TextChanged {
                    widget_id,
                    text: String::new(),
                }]
            );

            // `[NSTextView setString:]` touches TextInputUIMacHelper/TUINSWindow, which
            // requires the AppKit main thread (also covered live by cocoa_contracts).
            if is_appkit_main_thread() {
                backend
                    .set_text(widget_id, "programmatic")
                    .expect("set_text on TextArea");
                assert_eq!(drain_bridged_events(), Vec::<UiEvent>::new());

                let updated = make_nsstring("user edit");
                let _: () = msg_send![doc, setString: updated];
                release_object(updated);
                handle_rich_text_did_change(delegate, sel!(textDidChange:), notification);
                assert_eq!(
                    drain_bridged_events(),
                    vec![UiEvent::TextChanged {
                        widget_id,
                        text: "user edit".to_owned(),
                    }]
                );
            }
        }

        backend
            .remove(widget_id)
            .expect("text area should be removed");
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn combo_box_delegate_reports_selection_and_suppresses_programmatic_echo() {
        let _guard = class_registration_guard();
        let _ = drain_bridged_events();
        let widget_id = WidgetId(9972);

        // SAFETY: Registers NativeGuiComboBoxDelegate and tests selector/nil guards on this test guard.
        unsafe {
            let delegate = make_combo_box_delegate(widget_id);
            let responds: BOOL =
                msg_send![delegate, respondsToSelector: sel!(comboBoxSelectionDidChange:)];
            assert_eq!(responds, YES);
            handle_combo_box_selection_did_change(delegate, sel!(comboBoxSelectionDidChange:), nil);
            without_selection_echo(|| {
                handle_combo_box_selection_did_change(
                    delegate,
                    sel!(comboBoxSelectionDidChange:),
                    nil,
                );
            });
            assert_eq!(drain_bridged_events(), Vec::<UiEvent>::new());
            release_object(delegate);
        }

        if !is_appkit_main_thread() {
            // `NSComboBox` item population / `setDelegate:` requires AppKit's main thread;
            // live AppKit selection coverage also runs in `cocoa_contracts`.
            return;
        }

        let mut backend = MacosBackend::new().expect("backend should initialize");
        let mut spec = WidgetSpec::new(widget_id, WidgetKind::ComboBox);
        spec.data_list_items = vec![
            "Option A".to_owned(),
            "Option B".to_owned(),
            "Option C".to_owned(),
        ];
        backend
            .create_widget(&spec)
            .expect("combo box should be created");
        let entry = backend.native(widget_id).expect("combo box entry");
        let delegate = entry
            .event_object
            .expect("ComboBox should retain a selection delegate");
        let combo = entry.view;

        // Programmatic updates must remain silent.
        backend
            .set_selected_index(widget_id, 1)
            .expect("set_selected_index on ComboBox");
        backend
            .set_combo_box_items(
                widget_id,
                &["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()],
            )
            .expect("set_combo_box_items on ComboBox");
        assert_eq!(drain_bridged_events(), Vec::<UiEvent>::new());

        // SAFETY: The native NSComboBox and delegate are live on AppKit's main thread.
        unsafe {
            let assigned_delegate: id = msg_send![combo, delegate];
            assert_eq!(
                assigned_delegate, delegate,
                "NSComboBox must have the combo box delegate installed"
            );

            // Native AppKit selection change without suppression emits SelectionChanged.
            let _: () = msg_send![combo, selectItemAtIndex: 2i64];
            assert_eq!(
                drain_bridged_events(),
                vec![UiEvent::SelectionChanged {
                    widget_id,
                    selected: Some("Gamma".to_owned()),
                    index: Some(2),
                }]
            );
        }

        backend
            .remove(widget_id)
            .expect("combo box should be removed");
    }

    /// Issue #128: Verify `FileDialog` extension parsing without touching AppKit.
    #[test]
    fn issue_128_cocoa_file_dialog_extensions_parses_globs_and_wildcards() {
        use native_gui_core::file_dialog::FileFilter;

        assert_eq!(file_dialog_extensions(&[]), None);
        assert_eq!(
            file_dialog_extensions(&[FileFilter {
                name: "Data".to_owned(),
                patterns: vec!["*.JSON".to_owned(), ".toml".to_owned(), "json".to_owned()],
            }]),
            Some(vec!["json".to_owned(), "toml".to_owned()])
        );
        assert_eq!(
            file_dialog_extensions(&[
                FileFilter {
                    name: "JSON".to_owned(),
                    patterns: vec!["*.json".to_owned()],
                },
                FileFilter {
                    name: "All".to_owned(),
                    patterns: vec!["*".to_owned()],
                },
            ]),
            None
        );
        assert_eq!(
            file_dialog_extensions(&[FileFilter {
                name: "All".to_owned(),
                patterns: vec!["*.*".to_owned()],
            }]),
            None
        );
    }

    /// Issue #121: Core URL validation rejects unsafe schemes and flags.
    #[test]
    fn issue_121_cocoa_external_url_validation() {
        assert!(native_gui_core::validate_external_url("https://example.com").is_ok());
        assert!(native_gui_core::validate_external_url("http://localhost:8080").is_ok());
        assert!(native_gui_core::validate_external_url("file:///etc/passwd").is_err());
        assert!(native_gui_core::validate_external_url("javascript:alert(1)").is_err());
        assert!(native_gui_core::validate_external_url("-flag").is_err());
    }
}
