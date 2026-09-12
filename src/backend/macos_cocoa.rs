// macos_cocoa.rs
// macOS (AppKit) backend — core milestone (B-154 in `docs/backlog.md`).
//
// Implements the shared `Backend` contract with real AppKit controls for the
// core widget set (Window, Container, Button, Label, TextInput, Checkbox,
// RadioButton) and the widget lifecycle operations. Everything outside that
// set fails with a structured `GuiError` instead of silently doing nothing:
// menus, native dialogs, and native event translation arrive in B-155, the
// remaining widget catalog in B-156.
//
// Coordinates: the shared model uses top-left coordinates, AppKit views use a
// bottom-left origin. Each widget keeps its desired top-left frame
// (`x, y, width, height`, relative to its parent); the backend converts it to
// an AppKit frame whenever the frame is applied.
//
// All AppKit calls must run on the main thread.

#![allow(deprecated)] // The `cocoa` crate marks its AppKit bindings deprecated in favour of `objc2-app-kit`; migrating is a separate decision.
// Note: `objc` 0.2's `msg_send!` expansion also triggers the `unexpected_cfgs`
// lint (it checks `cfg(feature = "cargo-clippy")`); the warning is attributed
// to the macro definition, so it cannot be allowed from this module.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle,
    NSButton, NSControl, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use cocoa::base::{id, nil, BOOL, NO, YES};
use cocoa::foundation::{NSDate, NSPoint, NSRect, NSSize, NSString};
use objc::{msg_send, sel, sel_impl};

use crate::error::{GuiError, GuiResult};
use crate::events::UiEvent;
use crate::menus::{MenuId, MenuItemId};
use crate::ui::{Backend, VulkanCanvasHandle};
use crate::widgets::{
    AlertLevel, Color, ContainerDirection, TreeItem, WidgetId, WidgetKind, WidgetSpec,
};

/// `NSButtonType` values used by checkbox/radio buttons.
const NS_BUTTON_TYPE_SWITCH: u64 = 3;
const NS_BUTTON_TYPE_RADIO: u64 = 4;
/// `NSControlStateValue` values.
const NS_CONTROL_STATE_OFF: i64 = 0;
const NS_CONTROL_STATE_ON: i64 = 1;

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
    )
}

fn is_container(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
    )
}

struct NativeWidget {
    view: id,
    kind: WidgetKind,
    parent: Option<WidgetId>,
    frame: Frame,
}

/// Renders the shared widget model with AppKit controls.
pub struct MacosBackend {
    app: id,
    run_loop_mode: id,
    widgets: HashMap<WidgetId, NativeWidget>,
    events: VecDeque<UiEvent>,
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
            })
        }
    }

    fn not_implemented(operation: &str) -> GuiError {
        GuiError::Backend(format!(
            "macOS backend: {operation} is not implemented yet (see docs/backlog.md B-155/B-156)"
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
        let parent_view = {
            let entry = self.native(parent)?;
            if entry.kind == WidgetKind::Window {
                unsafe { NSWindow::contentView(entry.view) }
            } else {
                entry.view
            }
        };
        if parent_view == nil {
            return Err(GuiError::Backend(
                "macOS backend: parent widget has no native view".to_owned(),
            ));
        }

        let child_view = self.native(child)?.view;
        unsafe { NSView::addSubview_(parent_view, child_view) };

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
    }
}

impl Drop for MacosBackend {
    fn drop(&mut self) {
        unsafe {
            for (_, entry) in self.widgets.drain() {
                release_object(entry.view);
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
        other => {
            return Err(GuiError::Backend(format!(
                "macOS backend: WidgetKind::{other:?} is not implemented yet (see docs/backlog.md B-156)"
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
        self.widgets.insert(
            spec.id,
            NativeWidget {
                view,
                kind: spec.kind,
                parent: None,
                frame,
            },
        );
        self.apply_frame(spec.id);
        Ok(())
    }

    fn create_menu(&mut self, _menu_id: MenuId) -> GuiResult<()> {
        Err(Self::not_implemented("create_menu"))
    }

    fn add_submenu(
        &mut self,
        _parent_id: MenuId,
        _submenu_id: MenuId,
        _text: &str,
    ) -> GuiResult<()> {
        Err(Self::not_implemented("add_submenu"))
    }

    fn create_menu_item(
        &mut self,
        _menu_id: MenuId,
        _item_id: MenuItemId,
        _text: &str,
        _shortcut: Option<&str>,
    ) -> GuiResult<()> {
        Err(Self::not_implemented("create_menu_item"))
    }

    fn attach_menu_to_window(&mut self, _window_id: WidgetId, _menu_id: MenuId) -> GuiResult<()> {
        Err(Self::not_implemented("attach_menu_to_window"))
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
                WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton => {
                    let label = make_nsstring(text);
                    NSButton::setTitle_(view, label);
                    release_object(label);
                }
                WidgetKind::Label | WidgetKind::TextInput => {
                    let value = make_nsstring(text);
                    NSTextField::setStringValue_(view, value);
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

    fn set_value(&mut self, widget_id: WidgetId, _value: i32) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(
            kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        ) {
            return Err(GuiError::UnsupportedWidget("set_value"));
        }
        Err(Self::not_implemented("set_value"))
    }

    fn set_range(&mut self, widget_id: WidgetId, _min: i32, _max: i32) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_range"));
        }
        Err(Self::not_implemented("set_range"))
    }

    fn set_step(&mut self, widget_id: WidgetId, _step: i32) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
            return Err(GuiError::UnsupportedWidget("set_step"));
        }
        Err(Self::not_implemented("set_step"))
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, _index: usize) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(
            kind,
            WidgetKind::Tabs | WidgetKind::ComboBox | WidgetKind::DataList
        ) {
            return Err(GuiError::UnsupportedWidget("set_selected_index"));
        }
        Err(Self::not_implemented("set_selected_index"))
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

    fn set_row_drag(
        &mut self,
        widget_id: WidgetId,
        _source: bool,
        _target: bool,
    ) -> GuiResult<()> {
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

    fn set_background_color(&mut self, widget_id: WidgetId, _color: Color) -> GuiResult<()> {
        self.native(widget_id)?;
        Err(Self::not_implemented("set_background_color"))
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, _level: AlertLevel) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::AlertDialog {
            return Err(GuiError::UnsupportedWidget("set_alert_level"));
        }
        Err(Self::not_implemented("set_alert_level"))
    }

    fn set_image_source(&mut self, widget_id: WidgetId, _source: &str) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::Image {
            return Err(GuiError::UnsupportedWidget("set_image_source"));
        }
        Err(Self::not_implemented("set_image_source"))
    }

    fn set_date_value(&mut self, widget_id: WidgetId, _iso_date: &str) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::DatePicker {
            return Err(GuiError::UnsupportedWidget("set_date_value"));
        }
        Err(Self::not_implemented("set_date_value"))
    }

    fn set_link_url(&mut self, widget_id: WidgetId, _url: &str) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::LinkLabel {
            return Err(GuiError::UnsupportedWidget("set_link_url"));
        }
        Err(Self::not_implemented("set_link_url"))
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        _direction: ContainerDirection,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !is_container(kind) {
            return Err(GuiError::UnsupportedWidget("set_container_direction"));
        }
        // Layout is computed by `Ui`/taffy and applied through `set_position`/
        // `set_size`, so the direction is metadata on this backend (matches
        // the Win32 behaviour).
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
        _scene: &crate::CanvasScene,
    ) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if kind != WidgetKind::Canvas {
            return Err(GuiError::UnsupportedWidget("set_canvas_scene"));
        }
        Err(Self::not_implemented("set_canvas_scene"))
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
        unsafe {
            if entry.kind == WidgetKind::Window {
                NSWindow::close(entry.view);
            } else {
                NSView::removeFromSuperview(entry.view);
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

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let kind = self.kind_of(widget_id)?;
        if !matches!(
            kind,
            WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::RadioButton
        ) {
            return Err(GuiError::UnsupportedWidget("activate"));
        }
        // Native target/action wiring arrives with B-155; the observable
        // contract is the same `Clicked` event the Mock backend emits.
        self.events.push_back(UiEvent::Clicked { widget_id });
        Ok(())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        let home = std::env::var_os("HOME")
            .ok_or_else(|| GuiError::Backend("macOS backend: HOME is not set".to_owned()))?;
        Ok(PathBuf::from(home)
            .join("Library")
            .join("Application Support"))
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

    fn show_confirm_dialog(&mut self, _token: u64, _title: &str, _message: &str) -> GuiResult<()> {
        Err(Self::not_implemented("show_confirm_dialog"))
    }
}

