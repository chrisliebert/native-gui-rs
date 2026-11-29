//! Headless cell-grid TUI backend for Native GUI.
//!
//! [`TuiBackend`] implements the shared [`Backend`] and [`TextMeasure`]
//! contracts over an in-process cell grid. It requires no TTY, emits no
//! terminal escape sequences, and keeps no third-party dependencies: every
//! frame is composed into [`grid::CellGrid`] and can be exported as RGBA
//! bytes with [`TuiBackend::snapshot_rgba`].
//!
//! The lane starts with the foundational kinds (`Window`, `Container`,
//! `Label`, `Button`); the remaining [`WidgetKind`] variants are mapped by
//! B-1184.
//!
//! # Settle and E2E (B-1202)
//!
//! A frame is only trustworthy after the harness has drained every queued
//! event and rendered the same cell grid twice. [`TuiBackend::render`]
//! advances [`TuiBackend::frame_seq`] and clears the settled marker;
//! [`TuiBackend::mark_settled`] sets it once the deterministic pass is done.
//! The shared `e2e::settle` helper implements that loop for both the
//! contract suite and the gallery runner, so neither grows a private
//! readiness loop. The `e2e` feature adds the capability/action/readback
//! hooks; the crate stays dependency-free in both modes.

mod cjk_glyphs;
#[cfg(feature = "e2e")]
pub mod e2e;
pub mod font;
pub mod grid;
pub mod png;
pub mod render;
pub mod terminal;
pub mod widgets;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::terminal::{parse_ansi_sequence, render_grid_ansi, TerminalKey};

use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::layout::{AvailableSpace, Size};
use native_gui_core::ui::TextMeasure;
use native_gui_core::widgets::DataGridModel;
use native_gui_core::{
    AlertLevel, Backend, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, Color,
    ColorDialogData, ContainerDirection, FileChooserMode, FontDialogData, GpuDegradationPolicy,
    GpuSurfaceCapabilities, IconRole, ImageFit, LabelAlignment, LabelWrap, MenuId, MenuItemId,
    RichTextImage, TextRun, Theme, ThemeOverride, ToolbarItem, ToolbarOrientation, TrayIconId,
    TrayIconSpec, TreeItem, Ui, UiEvent, WidgetId, WidgetKind, WidgetProperty, WidgetSpec,
};

/// Tallest floor, in cell rows, that [`Backend::min_compressed_size`] gives
/// a compressed leaf on this lane. Lists, text areas and grids taller than
/// this can still shrink to it, so fixed footers stay on the 80x24 grid.
pub const MAX_COMPRESSED_ROWS: usize = 3;

/// Widest floor, in cell columns, that [`Backend::min_compressed_size`]
/// gives a compressed leaf in a row. Button labels fit under it; wider text
/// fields and status labels can still shrink to it.
pub const MAX_COMPRESSED_COLS: usize = 20;

pub use grid::{Cell, CellGrid, CellStyle, CELL_HEIGHT_PX, CELL_WIDTH_PX};

/// Environment variable a headless runner sets in the spawned example process
/// to request one PNG of the settled frame (B-1188).
///
/// The value is the output path. The backend writes at most one file, only
/// after the two-render/empty-queue condition, and never when the variable is
/// absent.
pub const CAPTURE_PATH_ENV: &str = "NATIVE_GUI_TUI_CAPTURE_PATH";

/// One item recorded inside a [`TuiMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiMenuItem {
    /// Stable menu item identifier.
    pub id: MenuItemId,
    /// Display text.
    pub text: String,
    /// Optional shortcut label.
    pub shortcut: Option<String>,
}

/// One submenu slot recorded inside a [`TuiMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiSubmenu {
    /// Slot identifier in the parent's ordered row list.
    pub slot_id: MenuItemId,
    /// Menu backing the submenu.
    pub menu_id: MenuId,
    /// Display text.
    pub text: String,
}

/// Headless menu record retained by the TUI lane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TuiMenu {
    /// Items in insertion order.
    pub items: Vec<TuiMenuItem>,
    /// Submenu slots in insertion order.
    pub submenus: Vec<TuiSubmenu>,
}

/// A tray icon request retained as an honest capability placeholder.
///
/// The TUI lane has no OS notification area. Instead of pretending to create
/// one, [`TuiBackend`] records the request and renders a labeled row that
/// names the capability and the `TUI` lane. The [`Backend`] tray methods
/// return success so the shared `Ui` tray API stays deterministic; no native
/// tray is created and no tray service is faked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiTrayPlaceholder {
    /// Stable tray icon identifier assigned by `Ui`.
    pub id: TrayIconId,
    /// Tooltip text requested for the tray icon.
    pub tooltip: String,
    /// Optional context menu bound to the tray icon.
    pub menu: Option<MenuId>,
    /// Whether the placeholder is visible in the frame.
    pub visible: bool,
    /// Number of icon bytes supplied, when any.
    pub icon_bytes_len: Option<usize>,
}

impl TuiTrayPlaceholder {
    /// Returns the visible label rendered in the frame.
    ///
    /// The label starts with the capability name and the literal lane name so
    /// a captured frame can never be mistaken for native tray evidence.
    pub fn label(&self) -> String {
        String::from("Tray icon - unsupported on TUI lane [degraded capability placeholder]")
    }

    /// Returns the second footer row describing the retained request.
    ///
    /// This row never pretends to be a native tray; it only records the
    /// request details the application supplied.
    pub fn detail(&self) -> String {
        let mut detail = String::from("no OS notification area");
        if !self.tooltip.is_empty() {
            detail.push_str("; tooltip: ");
            detail.push_str(&self.tooltip);
        }
        if let Some(menu) = self.menu {
            detail.push_str(&format!("; menu: {}", menu.0));
        }
        if let Some(bytes) = self.icon_bytes_len {
            detail.push_str(&format!("; icon: {bytes} bytes"));
        }
        detail
    }
}

/// A virtual data-grid model retained for rendering.
#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
pub(crate) struct RetainedDataGridModel(Box<dyn DataGridModel>);

#[cfg_attr(not(feature = "widgets-data"), allow(dead_code))]
impl RetainedDataGridModel {
    pub(crate) fn row_count(&self) -> usize {
        self.0.row_count()
    }

    pub(crate) fn col_count(&self) -> usize {
        self.0.col_count()
    }

    pub(crate) fn value_at(&self, row: usize, col: usize) -> String {
        self.0.value_at(row, col)
    }
}

/// Headless cell-grid backend.
///
/// Frames are composed deterministically from the stored widget specs. The
/// backend never opens a window, reads a TTY, or writes terminal escapes.
pub struct TuiBackend {
    rows: usize,
    cols: usize,
    widgets: HashMap<WidgetId, WidgetSpec>,
    children: HashMap<WidgetId, Vec<WidgetId>>,
    roots: Vec<WidgetId>,
    hidden: HashSet<WidgetId>,
    min_sizes: HashMap<WidgetId, (i32, i32)>,
    menus: HashMap<MenuId, TuiMenu>,
    window_menus: HashMap<WidgetId, Vec<MenuId>>,
    context_menus: HashMap<WidgetId, MenuId>,
    data_grid_models: HashMap<WidgetId, RetainedDataGridModel>,
    data_grid_row_heights: HashMap<(WidgetId, usize), i32>,
    data_grid_col_widths: HashMap<(WidgetId, usize), i32>,
    data_grid_frozen_panes: HashMap<WidgetId, (usize, usize)>,
    data_grid_selection: HashMap<WidgetId, Vec<(usize, usize)>>,
    demo_cubes: HashSet<WidgetId>,
    gpu_fallbacks: HashSet<WidgetId>,
    tray_placeholders: HashMap<TrayIconId, TuiTrayPlaceholder>,
    /// Last theme request retained by this lane (B-1217).
    ///
    /// The cell grid keeps its fixed palette, so the request is recorded
    /// rather than visually applied.
    theme_request: Option<Theme>,
    /// Per-widget theme overrides retained in request order (B-1217).
    theme_overrides: HashMap<WidgetId, Vec<ThemeOverride>>,
    /// Widget that last received programmatic focus (B-1217).
    focused_widget: Option<WidgetId>,
    events: VecDeque<UiEvent>,
    frame: CellGrid,
    /// Monotonic count of render passes over this backend.
    frame_seq: u64,
    /// Whether the harness settled the current frame.
    settled: bool,
    /// Whether the env-triggered capture hook already wrote this process's PNG.
    capture_written: bool,
    /// Whether this backend operates in interactive terminal mode (B-1449).
    interactive: bool,
}

impl Default for TuiBackend {
    fn default() -> Self {
        Self::new(Self::DEFAULT_ROWS, Self::DEFAULT_COLS)
    }
}

impl TuiBackend {
    /// Default frame height in cell rows.
    pub const DEFAULT_ROWS: usize = 24;
    /// Default frame width in cell columns.
    pub const DEFAULT_COLS: usize = 80;

    /// Creates a backend with a `rows` x `cols` cell grid.
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            widgets: HashMap::new(),
            children: HashMap::new(),
            roots: Vec::new(),
            hidden: HashSet::new(),
            min_sizes: HashMap::new(),
            menus: HashMap::new(),
            window_menus: HashMap::new(),
            context_menus: HashMap::new(),
            data_grid_models: HashMap::new(),
            data_grid_row_heights: HashMap::new(),
            data_grid_col_widths: HashMap::new(),
            data_grid_frozen_panes: HashMap::new(),
            data_grid_selection: HashMap::new(),
            demo_cubes: HashSet::new(),
            gpu_fallbacks: HashSet::new(),
            tray_placeholders: HashMap::new(),
            theme_request: None,
            theme_overrides: HashMap::new(),
            focused_widget: None,
            events: VecDeque::new(),
            frame: CellGrid::new(rows, cols),
            frame_seq: 0,
            settled: false,
            capture_written: false,
            interactive: false,
        }
    }

    /// Creates an interactive TUI backend with an initial `rows` x `cols` cell grid (B-1449).
    pub fn new_interactive(rows: usize, cols: usize) -> Self {
        let mut b = Self::new(rows, cols);
        b.interactive = true;
        b
    }

    /// Sets whether this backend operates in interactive terminal mode (B-1449).
    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = interactive;
    }

    /// Whether this backend operates in interactive terminal mode (B-1449).
    pub fn is_interactive(&self) -> bool {
        self.interactive
    }

    /// Dynamically resizes the cell grid to `rows` x `cols` and queues a `WindowResized` event (B-1449).
    pub fn resize(&mut self, rows: usize, cols: usize) {
        self.rows = rows;
        self.cols = cols;
        self.frame = CellGrid::new(rows, cols);
        let (w, h) = self.viewport_px();
        for &root in &self.roots {
            self.events.push_back(UiEvent::WindowResized {
                widget_id: root,
                width: w as i32,
                height: h as i32,
            });
        }
    }

    /// Renders the current cell grid to `w` using ANSI escape sequences with truecolor RGB (B-1449).
    pub fn render_ansi(&mut self, w: &mut dyn std::io::Write) -> std::io::Result<()> {
        let _ = self.render();
        render_grid_ansi(&self.frame, w)
    }

    /// Returns all interactive/focusable widget IDs in the hierarchy in deterministic order (B-1449).
    pub fn focusable_widgets(&self) -> Vec<WidgetId> {
        let mut focusable = Vec::new();
        for (&id, spec) in &self.widgets {
            if self.hidden.contains(&id) || spec.enabled == Some(false) {
                continue;
            }
            let is_focusable = spec.focusable.unwrap_or_else(|| {
                #[cfg(feature = "widgets-range")]
                if matches!(spec.kind, WidgetKind::Slider | WidgetKind::SpinBox) {
                    return true;
                }
                #[cfg(feature = "widgets-choice")]
                if matches!(
                    spec.kind,
                    WidgetKind::Checkbox | WidgetKind::RadioButton | WidgetKind::ComboBox
                ) {
                    return true;
                }
                #[cfg(feature = "widgets-text")]
                if matches!(
                    spec.kind,
                    WidgetKind::TextInput | WidgetKind::TextArea | WidgetKind::LinkLabel
                ) {
                    return true;
                }
                if matches!(spec.kind, WidgetKind::Button) {
                    return true;
                }
                #[cfg(feature = "widgets-data")]
                if matches!(
                    spec.kind,
                    WidgetKind::DataGrid
                        | WidgetKind::DataList
                        | WidgetKind::ListView
                        | WidgetKind::TreeView
                ) {
                    return true;
                }
                false
            });
            if is_focusable && spec.kind != WidgetKind::Window && spec.kind != WidgetKind::Container
            {
                focusable.push(id);
            }
        }
        focusable.sort_by_key(|w| w.0);
        focusable
    }

    /// Advances focus to the next focusable widget, emitting `UiEvent::FocusChanged` (B-1449).
    pub fn focus_next(&mut self) -> Option<WidgetId> {
        let focusable = self.focusable_widgets();
        if focusable.is_empty() {
            return None;
        }
        let old_focus = self.focused_widget;
        let next_id = match old_focus {
            Some(curr) => {
                if let Some(pos) = focusable.iter().position(|&id| id == curr) {
                    focusable[(pos + 1) % focusable.len()]
                } else {
                    focusable[0]
                }
            }
            None => focusable[0],
        };
        self.focused_widget = Some(next_id);
        if let Some(old) = old_focus {
            self.events.push_back(UiEvent::FocusChanged {
                widget_id: old,
                focused: false,
            });
        }
        self.events.push_back(UiEvent::FocusChanged {
            widget_id: next_id,
            focused: true,
        });
        Some(next_id)
    }

    /// Moves focus to the previous focusable widget, emitting `UiEvent::FocusChanged` (B-1449).
    pub fn focus_prev(&mut self) -> Option<WidgetId> {
        let focusable = self.focusable_widgets();
        if focusable.is_empty() {
            return None;
        }
        let old_focus = self.focused_widget;
        let prev_id = match old_focus {
            Some(curr) => {
                if let Some(pos) = focusable.iter().position(|&id| id == curr) {
                    if pos == 0 {
                        focusable[focusable.len() - 1]
                    } else {
                        focusable[pos - 1]
                    }
                } else {
                    focusable[focusable.len() - 1]
                }
            }
            None => focusable[focusable.len() - 1],
        };
        self.focused_widget = Some(prev_id);
        if let Some(old) = old_focus {
            self.events.push_back(UiEvent::FocusChanged {
                widget_id: old,
                focused: false,
            });
        }
        self.events.push_back(UiEvent::FocusChanged {
            widget_id: prev_id,
            focused: true,
        });
        Some(prev_id)
    }

    /// Dispatches a [`TerminalKey`] to the focused widget or event queue (B-1449).
    pub fn handle_terminal_key(&mut self, key: TerminalKey) -> GuiResult<Option<UiEvent>> {
        match key {
            TerminalKey::Tab => {
                self.focus_next();
                Ok(self.events.back().cloned())
            }
            TerminalKey::BackTab => {
                self.focus_prev();
                Ok(self.events.back().cloned())
            }
            TerminalKey::Enter => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        WidgetKind::Button => {
                            let ev = UiEvent::Clicked { widget_id: focused };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-text")]
                        WidgetKind::LinkLabel => {
                            let ev = UiEvent::LinkActivated {
                                widget_id: focused,
                                url: spec.link_url.clone().unwrap_or_default(),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::Checkbox => {
                            let next = !spec.checked.unwrap_or(false);
                            spec.checked = Some(next);
                            let ev = UiEvent::Toggled {
                                widget_id: focused,
                                checked: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-text")]
                        WidgetKind::TextInput => {
                            let ev = UiEvent::TextSubmitted {
                                widget_id: focused,
                                text: spec.text.clone().unwrap_or_default(),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Char(' ') => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::Checkbox => {
                            let next = !spec.checked.unwrap_or(false);
                            spec.checked = Some(next);
                            let ev = UiEvent::Toggled {
                                widget_id: focused,
                                checked: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        WidgetKind::Button => {
                            let ev = UiEvent::Clicked { widget_id: focused };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-text")]
                        WidgetKind::TextInput | WidgetKind::TextArea => {
                            let text = spec.text.get_or_insert_with(String::new);
                            text.push(' ');
                            let text_copy = text.clone();
                            let ev = UiEvent::TextChanged {
                                widget_id: focused,
                                text: text_copy,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Char(c) => {
                if let Some(_focused) = self.focused_widget {
                    #[cfg(feature = "widgets-text")]
                    {
                        let spec = self.spec_mut(_focused)?;
                        if matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea) {
                            let text = spec.text.get_or_insert_with(String::new);
                            text.push(c);
                            let text_copy = text.clone();
                            let ev = UiEvent::TextChanged {
                                widget_id: _focused,
                                text: text_copy,
                            };
                            self.events.push_back(ev.clone());
                            return Ok(Some(ev));
                        }
                    }
                    if (c == 'q' || c == 'Q') && !self.roots.is_empty() {
                        let root = self.roots[0];
                        let ev = UiEvent::WindowClosed { widget_id: root };
                        self.events.push_back(ev.clone());
                        Ok(Some(ev))
                    } else {
                        Ok(None)
                    }
                } else if (c == 'q' || c == 'Q') && !self.roots.is_empty() {
                    let root = self.roots[0];
                    let ev = UiEvent::WindowClosed { widget_id: root };
                    self.events.push_back(ev.clone());
                    Ok(Some(ev))
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Backspace => {
                if let Some(_focused) = self.focused_widget {
                    #[cfg(feature = "widgets-text")]
                    {
                        let spec = self.spec_mut(_focused)?;
                        if matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea) {
                            let text = spec.text.get_or_insert_with(String::new);
                            text.pop();
                            let text_copy = text.clone();
                            let ev = UiEvent::TextChanged {
                                widget_id: _focused,
                                text: text_copy,
                            };
                            self.events.push_back(ev.clone());
                            return Ok(Some(ev));
                        }
                    }
                    Ok(None)
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Ctrl('c') | TerminalKey::Ctrl('d') | TerminalKey::Ctrl('q') => {
                if let Some(&root) = self.roots.first() {
                    let ev = UiEvent::WindowClosed { widget_id: root };
                    self.events.push_back(ev.clone());
                    Ok(Some(ev))
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Escape => {
                if let Some(&root) = self.roots.first() {
                    let ev = UiEvent::WindowClosed { widget_id: root };
                    self.events.push_back(ev.clone());
                    Ok(Some(ev))
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Up | TerminalKey::Left => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let step = spec.step.unwrap_or(1).max(1);
                            let min = spec.range.map(|r| r.0).unwrap_or(0);
                            let max = spec.range.map(|r| r.1).unwrap_or(100);
                            let cur = spec.value.unwrap_or(min);
                            let next = (cur - step).clamp(min, max);
                            spec.value = Some(next);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::ComboBox => {
                            let items: Vec<String> = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.clone()
                            } else if let Some(ref text) = spec.text {
                                text.split('|').map(str::to_string).collect()
                            } else {
                                Vec::new()
                            };
                            if !items.is_empty() {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(1);
                                spec.selected_index = Some(next);
                                let selected_text = items.get(next).cloned();
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: selected_text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-containers")]
                        WidgetKind::Tabs => {
                            if !spec.tab_items.is_empty() {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(1);
                                spec.selected_index = Some(next);
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: spec.tab_items.get(next).cloned(),
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        _ => {
                            self.focus_prev();
                            Ok(self.events.back().cloned())
                        }
                    }
                } else {
                    self.focus_prev();
                    Ok(self.events.back().cloned())
                }
            }
            TerminalKey::Down | TerminalKey::Right => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let step = spec.step.unwrap_or(1).max(1);
                            let min = spec.range.map(|r| r.0).unwrap_or(0);
                            let max = spec.range.map(|r| r.1).unwrap_or(100);
                            let cur = spec.value.unwrap_or(min);
                            let next = (cur + step).clamp(min, max);
                            spec.value = Some(next);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::ComboBox => {
                            let items: Vec<String> = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.clone()
                            } else if let Some(ref text) = spec.text {
                                text.split('|').map(str::to_string).collect()
                            } else {
                                Vec::new()
                            };
                            if !items.is_empty() {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 1).min(items.len() - 1);
                                spec.selected_index = Some(next);
                                let selected_text = items.get(next).cloned();
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: selected_text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 1).min(count - 1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 1).min(count - 1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-containers")]
                        WidgetKind::Tabs => {
                            if !spec.tab_items.is_empty() {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 1).min(spec.tab_items.len() - 1);
                                spec.selected_index = Some(next);
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: spec.tab_items.get(next).cloned(),
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        _ => {
                            self.focus_next();
                            Ok(self.events.back().cloned())
                        }
                    }
                } else {
                    self.focus_next();
                    Ok(self.events.back().cloned())
                }
            }
            TerminalKey::Home => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let min = spec.range.map(|r| r.0).unwrap_or(0);
                            spec.value = Some(min);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: min,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::ComboBox => {
                            spec.selected_index = Some(0);
                            let text = spec.data_list_items.first().cloned().or_else(|| {
                                spec.text
                                    .as_ref()
                                    .and_then(|t| t.split('|').next().map(str::to_string))
                            });
                            let ev = UiEvent::SelectionChanged {
                                widget_id: focused,
                                selected: text,
                                index: Some(0),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            spec.selected_index = Some(0);
                            let text = spec.data_list_items.first().cloned().or_else(|| {
                                spec.list_rows.first().and_then(|r| r.first().cloned())
                            });
                            let ev = UiEvent::SelectionChanged {
                                widget_id: focused,
                                selected: text,
                                index: Some(0),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            spec.selected_index = Some(0);
                            let text = spec.data_list_items.first().cloned().or_else(|| {
                                spec.list_rows.first().and_then(|r| r.first().cloned())
                            });
                            let ev = UiEvent::SelectionChanged {
                                widget_id: focused,
                                selected: text,
                                index: Some(0),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-containers")]
                        WidgetKind::Tabs => {
                            spec.selected_index = Some(0);
                            let ev = UiEvent::SelectionChanged {
                                widget_id: focused,
                                selected: spec.tab_items.first().cloned(),
                                index: Some(0),
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::End => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let max = spec.range.map(|r| r.1).unwrap_or(100);
                            spec.value = Some(max);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: max,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::ComboBox => {
                            let items: Vec<String> = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.clone()
                            } else if let Some(ref text) = spec.text {
                                text.split('|').map(str::to_string).collect()
                            } else {
                                Vec::new()
                            };
                            if !items.is_empty() {
                                let last = items.len() - 1;
                                spec.selected_index = Some(last);
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: items.last().cloned(),
                                    index: Some(last),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let last = count - 1;
                                spec.selected_index = Some(last);
                                let text = spec.data_list_items.get(last).cloned().or_else(|| {
                                    spec.list_rows.get(last).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(last),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let last = count - 1;
                                spec.selected_index = Some(last);
                                let text = spec.data_list_items.get(last).cloned().or_else(|| {
                                    spec.list_rows.get(last).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(last),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-containers")]
                        WidgetKind::Tabs => {
                            if !spec.tab_items.is_empty() {
                                let last = spec.tab_items.len() - 1;
                                spec.selected_index = Some(last);
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: spec.tab_items.last().cloned(),
                                    index: Some(last),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::PageUp => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let step = spec.step.unwrap_or(1).max(1) * 5;
                            let min = spec.range.map(|r| r.0).unwrap_or(0);
                            let max = spec.range.map(|r| r.1).unwrap_or(100);
                            let cur = spec.value.unwrap_or(min);
                            let next = (cur - step).clamp(min, max);
                            spec.value = Some(next);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(5);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = cur.saturating_sub(5);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::PageDown => {
                if let Some(focused) = self.focused_widget {
                    let spec = self.spec_mut(focused)?;
                    match spec.kind {
                        #[cfg(feature = "widgets-range")]
                        WidgetKind::Slider => {
                            let step = spec.step.unwrap_or(1).max(1) * 5;
                            let min = spec.range.map(|r| r.0).unwrap_or(0);
                            let max = spec.range.map(|r| r.1).unwrap_or(100);
                            let cur = spec.value.unwrap_or(min);
                            let next = (cur + step).clamp(min, max);
                            spec.value = Some(next);
                            let ev = UiEvent::ValueChanged {
                                widget_id: focused,
                                value: next,
                            };
                            self.events.push_back(ev.clone());
                            Ok(Some(ev))
                        }
                        #[cfg(feature = "widgets-data")]
                        WidgetKind::DataList | WidgetKind::ListView => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 5).min(count - 1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        #[cfg(feature = "widgets-choice")]
                        WidgetKind::MultiSelect => {
                            let count = if !spec.data_list_items.is_empty() {
                                spec.data_list_items.len()
                            } else if !spec.list_rows.is_empty() {
                                spec.list_rows.len()
                            } else {
                                0
                            };
                            if count > 0 {
                                let cur = spec.selected_index.unwrap_or(0);
                                let next = (cur + 5).min(count - 1);
                                spec.selected_index = Some(next);
                                let text = spec.data_list_items.get(next).cloned().or_else(|| {
                                    spec.list_rows.get(next).and_then(|r| r.first().cloned())
                                });
                                let ev = UiEvent::SelectionChanged {
                                    widget_id: focused,
                                    selected: text,
                                    index: Some(next),
                                };
                                self.events.push_back(ev.clone());
                                Ok(Some(ev))
                            } else {
                                Ok(None)
                            }
                        }
                        _ => Ok(None),
                    }
                } else {
                    Ok(None)
                }
            }
            TerminalKey::Resize(rows, cols) => {
                self.resize(rows, cols);
                Ok(self.events.back().cloned())
            }
            _ => Ok(None),
        }
    }

    /// Feeds raw terminal input bytes, parsing ANSI escape sequences and queuing UI events (B-1449).
    pub fn feed_terminal_input(&mut self, bytes: &[u8]) -> GuiResult<Vec<UiEvent>> {
        let mut events = Vec::new();
        let mut offset = 0;
        while offset < bytes.len() {
            if let Some((key, consumed)) = parse_ansi_sequence(&bytes[offset..]) {
                offset += consumed;
                if let Some(ev) = self.handle_terminal_key(key)? {
                    events.push(ev);
                }
            } else {
                offset += 1;
            }
        }
        Ok(events)
    }

    /// Number of cell rows in the frame.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Number of cell columns in the frame.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Pixel dimensions of the cell grid viewport (`(cols * CELL_WIDTH_PX, rows * CELL_HEIGHT_PX)`).
    pub fn viewport_px(&self) -> (u32, u32) {
        (
            (self.cols as u32).saturating_mul(CELL_WIDTH_PX),
            (self.rows as u32).saturating_mul(CELL_HEIGHT_PX),
        )
    }

    /// Clamps requested window dimensions to the TUI viewport bounds (at most
    /// `cols * CELL_WIDTH_PX` width and `rows * CELL_HEIGHT_PX` height) (B-1408).
    pub fn clamp_window_size(&self, width: i32, height: i32) -> (i32, i32) {
        let (max_w, max_h) = self.viewport_px();
        (width.clamp(0, max_w as i32), height.clamp(0, max_h as i32))
    }

    /// Constrains the root window layout size to the TUI viewport bounds (at most
    /// `cols * CELL_WIDTH_PX` width and `rows * CELL_HEIGHT_PX` height) and recomputes
    /// layout so flex/container layouts reflow within the visible terminal grid (B-1408).
    pub fn constrain_root_layout(ui: &mut Ui<Self>, window_id: WidgetId) -> GuiResult<(i32, i32)> {
        let (max_w, max_h) = ui.backend().viewport_px();
        let (target_w, target_h) = match ui.widget(window_id).and_then(|spec| spec.size) {
            Some((w, h)) => (w.clamp(0, max_w as i32), h.clamp(0, max_h as i32)),
            None => (max_w as i32, max_h as i32),
        };
        ui.set_size(window_id, target_w, target_h)?;

        // Lay the children out in the cells the window really gives them:
        // the frame border, title row, menu bar and context-menu hint all
        // take cells out of the window rectangle before `draw_children`
        // runs. Laying out at the full window size put the last rows below
        // the bottom border, where they were clipped (r6b review).
        let (content_w, content_h) = ui.backend().content_px(window_id, target_w, target_h);
        // The first pass seeds every dirty branch, which resets each node's
        // `min_size` to the app's own minimum; caps written before it would
        // be discarded, so they are applied to the seeded styles below.
        ui.compute_layout(window_id, content_w as f32, content_h as f32)?;

        // If any descendant node has a min_size that would starve siblings in the
        // constrained TUI viewport (e.g. Tabs requesting min_size 300px in a 384px window
        // with padding and footer buttons), cap child min_size to fit the viewport bounds (B-1408).
        let max_child_min_h = (content_h as f32) * 0.6;
        let max_child_min_w = content_w as f32;
        let nodes: Vec<_> = ui.layout_nodes.iter().map(|(id, n)| (*id, *n)).collect();
        let mut capped = false;
        for (id, node) in nodes {
            if id == window_id {
                continue;
            }
            if let Ok(mut style) = ui.layout_tree.style(node).cloned() {
                let mut changed = false;
                if let native_gui_core::layout::Dimension::Length(h) = style.min_size.height {
                    if h > max_child_min_h {
                        style.min_size.height =
                            native_gui_core::layout::Dimension::length(max_child_min_h);
                        changed = true;
                    }
                }
                if let native_gui_core::layout::Dimension::Length(w) = style.min_size.width {
                    if w > max_child_min_w {
                        style.min_size.width =
                            native_gui_core::layout::Dimension::length(max_child_min_w);
                        changed = true;
                    }
                }
                if changed {
                    let _ = ui.layout_tree.set_style(node, style);
                    capped = true;
                }
            }
        }
        if capped {
            ui.compute_layout(window_id, content_w as f32, content_h as f32)?;
        }
        Ok((target_w, target_h))
    }

    /// Pixel size of the area a window of `width` x `height` px leaves for
    /// its children after the frame border this lane paints: one border cell
    /// on each side (the title sits in the top border), one row for an
    /// attached menu bar, one for a context-menu hint, and the footer rows
    /// visible tray placeholders reserve.
    pub fn content_px(&self, window_id: WidgetId, width: i32, height: i32) -> (i32, i32) {
        let tray_rows = self.visible_tray_placeholders().len().saturating_mul(2);
        let cols = render::px_to_cols(width).min(self.cols);
        let rows = render::px_to_rows(height).min(self.rows.saturating_sub(tray_rows));
        let mut border_rows = 2;
        if self
            .window_menus
            .get(&window_id)
            .is_some_and(|menus| !menus.is_empty())
        {
            border_rows += 1;
        }
        if self.subtree_has_context_menu(window_id) {
            border_rows += 1;
        }
        let content_cols = cols.saturating_sub(2);
        let content_rows = rows.saturating_sub(border_rows);
        (
            (content_cols as i32).saturating_mul(CELL_WIDTH_PX as i32),
            (content_rows as i32).saturating_mul(CELL_HEIGHT_PX as i32),
        )
    }

    fn subtree_has_context_menu(&self, root: WidgetId) -> bool {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if self.context_menus.contains_key(&id) {
                return true;
            }
            if let Some(children) = self.children.get(&id) {
                stack.extend(children.iter().copied());
            }
        }
        false
    }

    /// Constrains all registered (or discovered) root windows to the TUI viewport bounds (B-1408).
    pub fn constrain_all_root_layouts(ui: &mut Ui<Self>) -> GuiResult<()> {
        let mut roots: Vec<WidgetId> = ui.layout_roots().iter().copied().collect();
        if roots.is_empty() {
            let backend_roots = ui.backend().roots.clone();
            for root in backend_roots {
                let _ = ui.set_layout_root(root);
                roots.push(root);
            }
        }
        for root in roots {
            Self::constrain_root_layout(ui, root)?;
        }
        Ok(())
    }

    /// Returns the widget spec for `widget_id`, when it exists.
    pub fn widget(&self, widget_id: WidgetId) -> Option<&WidgetSpec> {
        self.widgets.get(&widget_id)
    }

    /// Returns the recorded menu, when it exists.
    pub fn menu(&self, menu_id: MenuId) -> Option<&TuiMenu> {
        self.menus.get(&menu_id)
    }

    /// Returns the ordered child ids of `widget_id`.
    pub fn child_ids(&self, widget_id: WidgetId) -> &[WidgetId] {
        self.children
            .get(&widget_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns the retained tray placeholder for `id`, when one exists.
    pub fn tray_placeholder(&self, id: TrayIconId) -> Option<&TuiTrayPlaceholder> {
        self.tray_placeholders.get(&id)
    }

    /// Returns all retained tray placeholders in stable id order.
    pub fn tray_placeholders(&self) -> Vec<&TuiTrayPlaceholder> {
        let mut placeholders: Vec<&TuiTrayPlaceholder> = self.tray_placeholders.values().collect();
        placeholders.sort_by_key(|placeholder| placeholder.id);
        placeholders
    }

    /// Returns the most recent theme request retained by the lane (B-1217).
    ///
    /// The TUI lane renders with its fixed cell palette, so a theme request
    /// is stored for diagnostics and readback instead of being applied as
    /// native control styling. Returning the request rather than claiming a
    /// restyle keeps the degradation honest.
    pub fn theme_request(&self) -> Option<&Theme> {
        self.theme_request.as_ref()
    }

    /// Returns the retained per-widget theme overrides in request order.
    pub fn theme_overrides(&self, widget_id: WidgetId) -> &[ThemeOverride] {
        self.theme_overrides
            .get(&widget_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Returns the widget that last received programmatic focus (B-1217).
    ///
    /// This is the lane's own focus record. It never emits a synthetic
    /// `FocusChanged` event: the headless lane has no terminal focus
    /// transitions to report, and the capture contract requires the settled
    /// event queue to be empty.
    pub fn focused_widget(&self) -> Option<WidgetId> {
        self.focused_widget
    }

    fn visible_tray_placeholders(&self) -> Vec<TuiTrayPlaceholder> {
        let mut placeholders: Vec<TuiTrayPlaceholder> = self
            .tray_placeholders
            .values()
            .filter(|placeholder| placeholder.visible)
            .cloned()
            .collect();
        placeholders.sort_by_key(|placeholder| placeholder.id);
        placeholders
    }

    /// Re-renders the stored widget tree into the owned frame buffer.
    ///
    /// Every pass advances [`Self::frame_seq`] and clears the settled marker:
    /// a caller that changes the model after a settle must run the settle
    /// loop again before capturing.
    pub fn render(&mut self) -> &CellGrid {
        self.frame = self.build_frame();
        self.frame_seq = self.frame_seq.saturating_add(1);
        self.settled = false;
        self.maybe_capture_to_env();
        &self.frame
    }

    /// Returns the last rendered frame encoded as PNG bytes.
    ///
    /// The encoder is the dependency-free stored-deflate writer in
    /// [`png`]; PNG encoding deliberately stays inside this crate's capture
    /// seam so a runner needs neither an image crate nor a second raster
    /// implementation.
    pub fn snapshot_png(&self) -> GuiResult<Vec<u8>> {
        let (width, height, rgba) = self.snapshot_rgba();
        png::encode_rgba(width, height, &rgba)
    }

    /// Writes the last rendered frame to `path` as a PNG.
    ///
    /// This is the explicit snapshot hook the headless runner (B-1188) uses
    /// inside the spawned example process, and it is also available to tests:
    /// call [`Self::render`] (or `e2e::settle`) first, then save.
    pub fn save_png(&self, path: impl AsRef<Path>) -> GuiResult<()> {
        let bytes = self.snapshot_png()?;
        std::fs::write(path.as_ref(), bytes).map_err(|error| {
            GuiError::Backend(format!(
                "tui.capture: failed to write '{}': {error}",
                path.as_ref().display()
            ))
        })
    }

    /// Exports the settled frame when a runner asked for a capture.
    ///
    /// The contract is deliberately one-shot and process-local: only a
    /// process launched with [`CAPTURE_PATH_ENV`] writes, only after the
    /// deterministic two-render/empty-queue condition the screenshot contract
    /// defines, and never more than once. Everything else renders normally
    /// with no filesystem traffic.
    fn maybe_capture_to_env(&mut self) {
        if self.capture_written || self.frame_seq < 2 || !self.events.is_empty() {
            return;
        }
        let Some(path) = std::env::var_os(CAPTURE_PATH_ENV) else {
            return;
        };
        if path.is_empty() {
            return;
        }
        match self.save_png(Path::new(&path)) {
            Ok(()) => self.capture_written = true,
            Err(error) => {
                // stderr is part of the capture contract: the runner treats
                // any stderr line as a failed capture, so surface the reason
                // instead of silently producing no PNG.
                eprintln!("[native-gui-tui] {} failed: {error}", CAPTURE_PATH_ENV);
            }
        }
    }

    /// Returns the last rendered frame as top-down RGBA bytes.
    ///
    /// Unlike the pre-B-1202 implementation this does **not** re-render: the
    /// capture always reports the frame the harness settled, so a caller
    /// cannot accidentally photograph a newer, unsettled pass. Call
    /// [`Self::render`] (or `e2e::settle`) first.
    pub fn snapshot_rgba(&self) -> (u32, u32, Vec<u8>) {
        self.frame.to_rgba()
    }

    /// Number of render passes performed by this backend.
    ///
    /// The counter is monotonic and saturating; the settle loop uses it to
    /// report how many passes were needed.
    pub fn frame_seq(&self) -> u64 {
        self.frame_seq
    }

    /// Marks the current frame as settled.
    ///
    /// The harness calls this only after the event queue is empty, layout is
    /// clean and two consecutive renders produced the same cell grid.
    pub fn mark_settled(&mut self) {
        self.settled = true;
        // A process that settled through the e2e seam can export its frame
        // under the same one-shot env contract as the example path.
        self.maybe_capture_to_env();
    }

    /// Returns whether the current frame carries a settle marker.
    pub fn is_settled(&self) -> bool {
        self.settled
    }

    /// Builds the stdout settle line the capture contract specifies.
    ///
    /// The runner (B-1188) prints this exactly once after `e2e::settle`
    /// succeeds:
    ///
    /// ```text
    /// NATIVE_GUI_CAPTURE_READY <example-id> <cols>x<rows>
    /// ```
    pub fn capture_ready_marker(&self, example_id: &str) -> String {
        format!(
            "NATIVE_GUI_CAPTURE_READY {} {}x{}",
            example_id, self.cols, self.rows
        )
    }

    /// Returns the last rendered frame buffer.
    pub fn frame(&self) -> &CellGrid {
        &self.frame
    }

    /// Composes a fresh frame and returns it without touching the stored
    /// buffer.
    pub fn rendered_frame(&self) -> CellGrid {
        self.build_frame()
    }

    /// Composes a fresh frame and returns it as trimmed text rows.
    pub fn frame_text(&self) -> String {
        self.build_frame().text()
    }

    fn build_frame(&self) -> CellGrid {
        self.build_frame_with_placements().0
    }

    /// Pairs of visible sibling widgets the current frame paints onto
    /// overlapping cells (an overprint), in paint order.
    ///
    /// A pixel layout that compresses siblings below one cell row each would
    /// floor them onto the same row; this reports every such pair so tests
    /// and capture diagnostics can refuse a frame where labels, fields or
    /// buttons are drawn over each other.
    pub fn overprinted_siblings(&self) -> Vec<(WidgetId, WidgetId)> {
        let (_, placements) = self.build_frame_with_placements();
        let mut overlaps = Vec::new();
        for (index, (parent, first, a)) in placements.iter().enumerate() {
            for (other_parent, second, b) in &placements[index + 1..] {
                if parent != other_parent {
                    continue;
                }
                let intersects = a.row < b.bottom()
                    && b.row < a.bottom()
                    && a.col < b.right()
                    && b.col < a.right();
                if intersects {
                    overlaps.push((*first, *second));
                }
            }
        }
        overlaps
    }

    fn build_frame_with_placements(&self) -> (CellGrid, Vec<(WidgetId, WidgetId, render::Rect)>) {
        let tray_placeholders = self.visible_tray_placeholders();
        let ctx = render::RenderContext {
            widgets: &self.widgets,
            children: &self.children,
            hidden: &self.hidden,
            roots: &self.roots,
            min_sizes: &self.min_sizes,
            menus: &self.menus,
            window_menus: &self.window_menus,
            context_menus: &self.context_menus,
            data_grid_models: &self.data_grid_models,
            data_grid_row_heights: &self.data_grid_row_heights,
            data_grid_col_widths: &self.data_grid_col_widths,
            data_grid_frozen_panes: &self.data_grid_frozen_panes,
            data_grid_selection: &self.data_grid_selection,
            demo_cubes: &self.demo_cubes,
            gpu_fallbacks: &self.gpu_fallbacks,
            tray_placeholders: &tray_placeholders,
        };
        render::render_with_placements(&ctx, self.rows, self.cols)
    }

    fn spec_mut(&mut self, widget_id: WidgetId) -> GuiResult<&mut WidgetSpec> {
        self.widgets
            .get_mut(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))
    }

    fn tray_placeholder_mut(&mut self, id: TrayIconId) -> GuiResult<&mut TuiTrayPlaceholder> {
        self.tray_placeholders
            .get_mut(&id)
            .ok_or_else(|| GuiError::Backend(format!("tray icon {} placeholder not found", id.0)))
    }

    fn insert_spec(&mut self, spec: &WidgetSpec) {
        let mut spec = spec.clone();
        if spec.kind == WidgetKind::Window {
            if let Some((w, h)) = spec.size {
                spec.size = Some(self.clamp_window_size(w, h));
            }
        }
        // Showcase (and some examples) create a ProgressBar with text "65" or
        // "70" and never call set_value. The renderer reads spec.value, which
        // stayed 0 and every TUI progress bar captured as 0%.
        #[cfg(feature = "widgets-range")]
        if spec.kind == WidgetKind::ProgressBar && spec.value.is_none() {
            if let Some(text) = spec.text.as_deref() {
                let trimmed = text.trim().trim_end_matches('%');
                if let Ok(value) = trimmed.parse::<i32>() {
                    spec.value = Some(value);
                }
            }
        }
        let id = spec.id;
        let existing_parent = self.widgets.get(&id).and_then(|old| old.parent);
        if let Some(parent) = existing_parent {
            if let Some(children) = self.children.get_mut(&parent) {
                children.retain(|child| *child != id);
            }
        } else {
            self.roots.retain(|root| *root != id);
        }

        self.widgets.insert(id, spec.clone());
        self.hidden.remove(&id);

        if let Some(parent) = spec.parent {
            self.children.entry(parent).or_default().push(id);
        } else if spec.kind == WidgetKind::Window {
            self.roots.push(id);
        }
    }

    /// Returns true when `ancestor` is `node` or one of its ancestors.
    fn is_ancestor(&self, ancestor: WidgetId, node: WidgetId) -> bool {
        let mut cursor = Some(node);
        while let Some(id) = cursor {
            if id == ancestor {
                return true;
            }
            cursor = self.widgets.get(&id).and_then(|spec| spec.parent);
        }
        false
    }

    fn remove_subtree(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        let mut stack = vec![widget_id];
        let mut subtree = Vec::new();
        while let Some(id) = stack.pop() {
            subtree.push(id);
            if let Some(children) = self.children.get(&id) {
                stack.extend(children.iter().copied());
            }
        }

        if let Some(parent) = self.widgets.get(&widget_id).and_then(|spec| spec.parent) {
            if let Some(children) = self.children.get_mut(&parent) {
                children.retain(|child| *child != widget_id);
            }
        }

        for id in &subtree {
            self.widgets.remove(id);
            self.children.remove(id);
            self.hidden.remove(id);
            self.min_sizes.remove(id);
            self.window_menus.remove(id);
            self.context_menus.remove(id);
            self.data_grid_models.remove(id);
            self.data_grid_row_heights
                .retain(|(owner, _), _| owner != id);
            self.data_grid_col_widths
                .retain(|(owner, _), _| owner != id);
            self.data_grid_frozen_panes.remove(id);
            self.data_grid_selection.remove(id);
            self.demo_cubes.remove(id);
            self.gpu_fallbacks.remove(id);
        }
        self.roots.retain(|root| !subtree.contains(root));
        Ok(())
    }

    fn measure_cells(&self, widget_id: WidgetId) -> Option<(usize, usize)> {
        let spec = self.widgets.get(&widget_id)?;
        let ctx = render::RenderContext {
            widgets: &self.widgets,
            children: &self.children,
            hidden: &self.hidden,
            roots: &self.roots,
            min_sizes: &self.min_sizes,
            menus: &self.menus,
            window_menus: &self.window_menus,
            context_menus: &self.context_menus,
            data_grid_models: &self.data_grid_models,
            data_grid_row_heights: &self.data_grid_row_heights,
            data_grid_col_widths: &self.data_grid_col_widths,
            data_grid_frozen_panes: &self.data_grid_frozen_panes,
            data_grid_selection: &self.data_grid_selection,
            demo_cubes: &self.demo_cubes,
            gpu_fallbacks: &self.gpu_fallbacks,
            tray_placeholders: &[],
        };
        let painter = render::Painter {
            ctx: &ctx,
            grid: CellGrid::new(self.rows, self.cols),
            placements: Vec::new(),
        };
        Some(painter.natural_size(spec))
    }
}

impl TextMeasure for TuiBackend {
    fn measure_text(
        &self,
        widget_id: WidgetId,
        known_dimensions: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
    ) -> Option<Size<f32>> {
        let (width_cells, height_cells) = self.measure_cells(widget_id)?;
        let mut width = width_cells as f32 * CELL_WIDTH_PX as f32;
        let mut height = height_cells as f32 * CELL_HEIGHT_PX as f32;

        if let Some(known) = known_dimensions.width {
            width = known;
        } else if let AvailableSpace::Definite(available) = available_space.width {
            width = width.min(available);
        }
        if let Some(known) = known_dimensions.height {
            height = known;
        } else if let AvailableSpace::Definite(available) = available_space.height {
            height = height.min(available);
        }
        Some(Size::new(width, height))
    }
}

impl Backend for TuiBackend {
    type NativeHandle = usize;

    fn backend_name(&self) -> &'static str {
        "tui"
    }

    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        // B-1184 maps the complete WidgetKind catalog. Kinds that cannot have
        // a native surface on this lane render a labeled capability
        // placeholder; every other kind renders a cell-grid representation.
        self.insert_spec(spec);
        Ok(())
    }

    fn create_gpu_fallback(
        &mut self,
        spec: &WidgetSpec,
        _policy: GpuDegradationPolicy,
    ) -> GuiResult<()> {
        self.insert_spec(spec);
        self.gpu_fallbacks.insert(spec.id);
        Ok(())
    }

    fn gpu_surface_capabilities(&self) -> GpuSurfaceCapabilities {
        GpuSurfaceCapabilities {
            vulkan_surface: false,
            metal_surface: false,
            directx_surface: false,
            raw_window_handle: false,
            diagnostic_placeholder: true,
            headless_emulation: true,
        }
    }

    fn capture_window_rgba(
        &self,
        widget_id: WidgetId,
        include_decorations: bool,
    ) -> GuiResult<(u32, u32, Vec<u8>)> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        if spec.kind != WidgetKind::Window {
            return Err(GuiError::UnsupportedWidget("capture_window_rgba"));
        }
        // A terminal cell grid has no window frame to add; claiming one
        // would fabricate pixels the lane never painted.
        if include_decorations {
            return Err(GuiError::UnsupportedWidget(
                "capture_window_rgba.include_decorations",
            ));
        }
        Ok(self.frame.to_rgba())
    }

    fn capture_widget_rgba(&self, widget_id: WidgetId) -> GuiResult<(u32, u32, Vec<u8>)> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;

        // Crop the stored pixel rect (set_position/set_size or the last layout
        // pass) with floor origin and ceil extent, clamped to the frame.
        let full_w = (self.cols as u32).saturating_mul(CELL_WIDTH_PX);
        let full_h = (self.rows as u32).saturating_mul(CELL_HEIGHT_PX);
        let (pos_x, pos_y) = spec.position.unwrap_or((0, 0));
        let (size_w, size_h) = spec.size.unwrap_or((full_w as i32, full_h as i32));
        let x0 = (pos_x.max(0) as i64).min(full_w as i64);
        let y0 = (pos_y.max(0) as i64).min(full_h as i64);
        let x1 = ((pos_x.max(0) as i64) + (size_w.max(0) as i64))
            .max(x0)
            .min(full_w as i64);
        let y1 = ((pos_y.max(0) as i64) + (size_h.max(0) as i64))
            .max(y0)
            .min(full_h as i64);
        let crop_w = (x1 - x0) as u32;
        let crop_h = (y1 - y0) as u32;
        if crop_w == 0 || crop_h == 0 {
            return Err(GuiError::UnsupportedWidget(
                "capture_widget_rgba: widget has no visible cell rect",
            ));
        }

        let (frame_w, _frame_h, full) = self.frame.to_rgba();
        let row_bytes = (crop_w as usize).saturating_mul(4);
        let mut cropped = Vec::with_capacity(row_bytes.saturating_mul(crop_h as usize));
        for row in y0 as u32..y1 as u32 {
            let start = ((row as usize * frame_w as usize) + x0 as usize) * 4;
            let end = start + row_bytes;
            cropped.extend_from_slice(&full[start..end]);
        }
        Ok((crop_w, crop_h, cropped))
    }

    fn min_compressed_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        // Every widget paints in whole cells, so a leaf the pixel layout
        // compresses below one row floors onto its sibling's row and
        // overprints it (r6b review: "PLANEGACY RENDERER"), and a button
        // squeezed below its label loses its brackets ("[Save[Undo").
        // Keep each leaf at its natural cell size, capped so long lists,
        // text areas and fields can still give cells back to the 80x24
        // viewport.
        let spec = self.widgets.get(&widget_id)?;
        if spec.kind == WidgetKind::Window {
            return None;
        }
        let (cols, mut rows) = self.measure_cells(widget_id)?;
        if spec.kind == WidgetKind::Button {
            // A button paints as a block of its laid-out height (a 28 px
            // toolbar button is two rows); squeezing its row below that
            // clipped every Text Editor toolbar button away (r7).
            if let Some((_, h)) = spec.size {
                rows = rows.max(render::px_to_rows_nearest(h));
            }
        }
        let cols = cols.clamp(1, MAX_COMPRESSED_COLS);
        let rows = rows.clamp(1, MAX_COMPRESSED_ROWS);
        Some((
            (cols as i32).saturating_mul(CELL_WIDTH_PX as i32),
            (rows as i32).saturating_mul(CELL_HEIGHT_PX as i32),
        ))
    }

    fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)> {
        let _spec = self.widgets.get(&widget_id)?;
        #[cfg(feature = "widgets-containers")]
        if _spec.kind == WidgetKind::Tabs {
            // Tab strip height in TUI is 2 cells (strip row + border) = 32px (B-657, B-1408)
            return Some((
                (self.cols as i32).saturating_mul(CELL_WIDTH_PX as i32),
                2 * CELL_HEIGHT_PX as i32,
            ));
        }
        let (width_cells, height_cells) = self.measure_cells(widget_id)?;
        Some((
            (width_cells as i32).saturating_mul(CELL_WIDTH_PX as i32),
            (height_cells as i32).saturating_mul(CELL_HEIGHT_PX as i32),
        ))
    }

    fn set_label_alignment(
        &mut self,
        widget_id: WidgetId,
        alignment: LabelAlignment,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.label_alignment = alignment;
        Ok(())
    }

    fn set_label_wrap(&mut self, widget_id: WidgetId, wrap: LabelWrap) -> GuiResult<()> {
        self.spec_mut(widget_id)?.label_wrap = wrap;
        Ok(())
    }

    fn set_text_selection(
        &mut self,
        widget_id: WidgetId,
        start: usize,
        end: usize,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.text_selection = Some((start, end));
        Ok(())
    }

    fn set_min_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if width == 0 && height == 0 {
            self.min_sizes.remove(&widget_id);
        } else {
            self.min_sizes
                .insert(widget_id, (width.max(0), height.max(0)));
        }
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
        text: &str,
    ) -> GuiResult<()> {
        let Some(parent) = self.menus.get_mut(&parent_id) else {
            return Err(GuiError::WidgetNotFound(parent_id.0));
        };
        parent.submenus.push(TuiSubmenu {
            slot_id,
            menu_id: submenu_id,
            text: text.to_owned(),
        });
        self.menus.entry(submenu_id).or_default();
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(menu) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::WidgetNotFound(menu_id.0));
        };
        menu.items.push(TuiMenuItem {
            id: item_id,
            text: text.to_owned(),
            shortcut: shortcut.map(str::to_owned),
        });
        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.widgets.contains_key(&window_id) {
            return Err(GuiError::WidgetNotFound(window_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::WidgetNotFound(menu_id.0));
        }
        let menus = self.window_menus.entry(window_id).or_default();
        if !menus.contains(&menu_id) {
            menus.push(menu_id);
        }
        Ok(())
    }

    fn attach_context_menu(&mut self, widget_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        if !self.menus.contains_key(&menu_id) {
            return Err(GuiError::WidgetNotFound(menu_id.0));
        }
        self.context_menus.insert(widget_id, menu_id);
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.text = Some(text.to_owned());
        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        self.spec_mut(widget_id)?.checked = Some(checked);
        Ok(())
    }

    fn set_value(&mut self, widget_id: WidgetId, value: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.value = Some(value);
        Ok(())
    }

    fn set_range(&mut self, widget_id: WidgetId, min: i32, max: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.range = Some((min, max));
        Ok(())
    }

    fn set_step(&mut self, widget_id: WidgetId, step: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.step = Some(step);
        Ok(())
    }

    fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
        self.spec_mut(widget_id)?.selected_index = Some(index);
        Ok(())
    }

    fn set_tab_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.tab_items = items.to_vec();
        Ok(())
    }

    fn set_selected_indices(&mut self, widget_id: WidgetId, indices: &[usize]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.selected_indices = indices.to_vec();
        Ok(())
    }

    fn set_row_drag(&mut self, widget_id: WidgetId, source: bool, target: bool) -> GuiResult<()> {
        let spec = self.spec_mut(widget_id)?;
        spec.row_drag_source = source;
        spec.row_drop_target = target;
        Ok(())
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let is_window = self
            .widgets
            .get(&widget_id)
            .is_some_and(|spec| spec.kind == WidgetKind::Window);
        let (width, height) = if is_window {
            self.clamp_window_size(width, height)
        } else {
            (width, height)
        };
        self.spec_mut(widget_id)?.size = Some((width, height));
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.data_list_items = items.to_vec();
        Ok(())
    }

    fn set_combo_box_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.data_list_items = items.to_vec();
        Ok(())
    }

    fn set_data_grid_rows(
        &mut self,
        widget_id: WidgetId,
        rows: Arc<Vec<Vec<String>>>,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.data_grid_rows = rows;
        Ok(())
    }

    fn set_data_grid_model(
        &mut self,
        widget_id: WidgetId,
        model: Box<dyn DataGridModel>,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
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
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.data_grid_row_heights
            .insert((widget_id, row), height.max(0));
        Ok(())
    }

    fn set_data_grid_col_width(
        &mut self,
        widget_id: WidgetId,
        col: usize,
        width: i32,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.data_grid_col_widths
            .insert((widget_id, col), width.max(0));
        Ok(())
    }

    fn set_data_grid_frozen_panes(
        &mut self,
        widget_id: WidgetId,
        rows: usize,
        cols: usize,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.data_grid_frozen_panes.insert(widget_id, (rows, cols));
        Ok(())
    }

    fn set_data_grid_selection(
        &mut self,
        widget_id: WidgetId,
        selection: &[(usize, usize)],
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.data_grid_selection
            .insert(widget_id, selection.to_vec());
        Ok(())
    }

    fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.tree_items = items.to_vec();
        Ok(())
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.position = Some((x, y));
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        self.spec_mut(widget_id)?.background_color = Some(color);
        Ok(())
    }

    /// Records the stock-art role for a button-capable widget (B-1217).
    ///
    /// The cell grid cannot paint native button art, so the role is stored on
    /// the shared spec and the renderer draws its stable identifier as a
    /// labeled text stand-in (`(play) Run`) instead of faking pixel art.
    /// Returning `Ok` lets shared example code run unchanged on this lane;
    /// kind applicability still comes from the shared property table.
    fn set_icon(&mut self, widget_id: WidgetId, icon: Option<IconRole>) -> GuiResult<()> {
        let spec = self.spec_mut(widget_id)?;
        spec.ensure_property(WidgetProperty::ButtonIcon)?;
        spec.icon = icon;
        Ok(())
    }

    /// Records a programmatic focus request (B-1217).
    ///
    /// A headless cell grid has no TTY focus transitions, so focus is lane
    /// state rather than an observable event: this method records the widget
    /// and returns success without synthesizing a `FocusChanged` event. That
    /// keeps `Ui::focus` non-fatal for shared examples and preserves the
    /// capture contract's empty-queue settle condition.
    fn set_focus(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.focused_widget = Some(widget_id);
        Ok(())
    }

    /// Retains a resolved theme request (B-1217).
    ///
    /// The lane renders with a fixed high-contrast cell palette and does not
    /// restyle controls from theme tokens; storing the request keeps the
    /// shared `Ui::set_theme` API non-fatal and lets tests read back exactly
    /// what was requested.
    fn set_theme(&mut self, theme: &Theme) -> GuiResult<()> {
        self.theme_request = Some(theme.clone());
        Ok(())
    }

    /// Retains a per-widget theme override request (B-1217).
    fn set_theme_override(
        &mut self,
        widget_id: WidgetId,
        theme_override: ThemeOverride,
    ) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides
            .entry(widget_id)
            .or_default()
            .push(theme_override);
        Ok(())
    }

    /// Clears the retained per-widget theme overrides (B-1217).
    fn clear_theme_overrides(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.theme_overrides.remove(&widget_id);
        Ok(())
    }

    fn set_alert_level(&mut self, widget_id: WidgetId, level: AlertLevel) -> GuiResult<()> {
        self.spec_mut(widget_id)?.alert_level = Some(level);
        Ok(())
    }

    fn set_image_source(&mut self, widget_id: WidgetId, source: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.image_source = Some(source.to_owned());
        Ok(())
    }

    fn set_image_fit(&mut self, widget_id: WidgetId, fit: ImageFit) -> GuiResult<()> {
        self.spec_mut(widget_id)?.image_fit = fit;
        Ok(())
    }

    fn set_date_value(&mut self, widget_id: WidgetId, iso_date: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.date_value = Some(iso_date.to_owned());
        Ok(())
    }

    fn set_link_url(&mut self, widget_id: WidgetId, url: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.link_url = Some(url.to_owned());
        Ok(())
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.container_direction = Some(direction);
        Ok(())
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let spec = self.spec_mut(widget_id)?;
        spec.container_scroll_vertical = vertical;
        spec.container_scroll_horizontal = horizontal;
        Ok(())
    }

    fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.container_gap = Some(gap.max(0));
        Ok(())
    }

    fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()> {
        self.spec_mut(widget_id)?.container_padding = Some(padding.max(0));
        Ok(())
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        #[cfg(not(feature = "widgets-canvas"))]
        return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        #[cfg(feature = "widgets-canvas")]
        {
            self.demo_cubes.insert(widget_id);
            Ok(())
        }
    }

    fn set_canvas_scene(
        &mut self,
        widget_id: WidgetId,
        scene: &native_gui_core::CanvasScene,
    ) -> GuiResult<()> {
        #[cfg(not(feature = "widgets-canvas"))]
        {
            let _ = scene;
            let _ = self.spec_mut(widget_id)?;
            Err(GuiError::UnsupportedWidget("set_canvas_scene"))
        }
        #[cfg(feature = "widgets-canvas")]
        {
            self.spec_mut(widget_id)?.canvas_scene = Some(scene.clone());
            Ok(())
        }
    }

    fn native_handle(&self, _widget_id: WidgetId) -> GuiResult<Self::NativeHandle> {
        Err(GuiError::UnsupportedWidget("native_handle"))
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&parent) || !self.widgets.contains_key(&child) {
            return Err(GuiError::WidgetNotFound(
                if self.widgets.contains_key(&parent) {
                    child.0
                } else {
                    parent.0
                },
            ));
        }
        if self.is_ancestor(child, parent) {
            return Err(GuiError::InvalidParentChild {
                parent: parent.0,
                child: child.0,
            });
        }
        if let Some(previous) = self.widgets.get(&child).and_then(|spec| spec.parent) {
            if let Some(children) = self.children.get_mut(&previous) {
                children.retain(|existing| *existing != child);
            }
        }
        self.roots.retain(|root| *root != child);
        self.children.entry(parent).or_default().push(child);
        self.spec_mut(child)?.parent = Some(parent);
        Ok(())
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.hidden.remove(&widget_id);
        Ok(())
    }

    fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.hidden.insert(widget_id);
        Ok(())
    }

    fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        self.remove_subtree(widget_id)
    }

    fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()> {
        self.spec_mut(widget_id)?.enabled = Some(enabled);
        Ok(())
    }

    fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        if !self.widgets.contains_key(&widget_id) {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        }
        self.events.push_back(UiEvent::Clicked { widget_id });
        Ok(())
    }

    fn data_dir(&self) -> GuiResult<PathBuf> {
        Ok(std::env::temp_dir())
    }

    fn create_tray_icon(&mut self, spec: &TrayIconSpec) -> GuiResult<TrayIconId> {
        self.tray_placeholders.insert(
            spec.id,
            TuiTrayPlaceholder {
                id: spec.id,
                tooltip: spec.tooltip.clone(),
                menu: spec.menu,
                visible: spec.visible,
                icon_bytes_len: spec.icon_bytes.as_ref().map(Vec::len),
            },
        );
        Ok(spec.id)
    }

    fn destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()> {
        self.tray_placeholders
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| GuiError::Backend(format!("tray icon {} placeholder not found", id.0)))
    }

    fn set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()> {
        self.tray_placeholder_mut(id)?.tooltip = tooltip.to_owned();
        Ok(())
    }

    fn set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()> {
        self.tray_placeholder_mut(id)?.menu = menu;
        Ok(())
    }

    fn set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()> {
        self.tray_placeholder_mut(id)?.visible = visible;
        Ok(())
    }

    fn set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()> {
        self.tray_placeholder_mut(id)?.icon_bytes_len = icon_bytes.as_ref().map(Vec::len);
        Ok(())
    }

    fn set_tooltip(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.tooltip = Some(text.to_owned());
        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        Ok(self.events.pop_front())
    }

    fn e2e_poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        self.poll_event()
    }

    /// Declares what the TUI lane can actually drive (B-1202).
    ///
    /// Capabilities never downgrade for readiness: a hidden or disabled
    /// widget is still "supported" here and the driver reports the readiness
    /// failure before any input is simulated. Operations the cell grid has no
    /// event hook for stay `Unsupported` instead of silently succeeding.
    #[cfg(feature = "e2e")]
    fn e2e_capability(
        &self,
        widget_id: WidgetId,
        operation: native_gui_core::Operation,
    ) -> GuiResult<native_gui_core::Capability> {
        use native_gui_core::{Capability, InputMode, Operation};

        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        let supported = match operation {
            #[cfg(feature = "widgets-text")]
            Operation::Click => matches!(spec.kind, WidgetKind::Button | WidgetKind::LinkLabel),
            #[cfg(not(feature = "widgets-text"))]
            Operation::Click => matches!(spec.kind, WidgetKind::Button),
            #[cfg(feature = "widgets-text")]
            Operation::TypeText => {
                matches!(spec.kind, WidgetKind::TextInput | WidgetKind::TextArea)
            }
            #[cfg(not(feature = "widgets-text"))]
            Operation::TypeText => false,
            #[cfg(feature = "widgets-choice")]
            Operation::Check | Operation::Checked => spec.kind == WidgetKind::Checkbox,
            #[cfg(not(feature = "widgets-choice"))]
            Operation::Check | Operation::Checked => false,
            Operation::Text => true,
            Operation::Screenshot => true,
            // The Backend contract exposes no select/set-value/close hook.
            // Claiming support here would pass the driver's capability gate
            // and then fail in the action with a different error.
            Operation::Press
            | Operation::Select
            | Operation::SetValue
            | Operation::Scroll
            | Operation::DragTo
            | Operation::Close => false,
        };
        Ok(if supported {
            Capability::Supported {
                mode: InputMode::Simulated,
            }
        } else {
            Capability::Unsupported {
                reason: format!(
                    "{} is not implemented for {:?} on the TUI lane",
                    operation.name(),
                    spec.kind
                ),
            }
        })
    }

    /// Queues exactly one activation event without mutating the shared spec.
    #[cfg(feature = "e2e")]
    fn e2e_click(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        use native_gui_core::{Capability, Operation};

        match self.e2e_capability(widget_id, Operation::Click)? {
            Capability::Supported { .. } => {
                #[cfg_attr(not(feature = "widgets-text"), allow(unused_variables))]
                let spec = self
                    .widgets
                    .get(&widget_id)
                    .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                #[cfg(feature = "widgets-text")]
                let event = if spec.kind == WidgetKind::LinkLabel {
                    UiEvent::LinkActivated {
                        widget_id,
                        url: spec.link_url.clone().unwrap_or_default(),
                    }
                } else {
                    UiEvent::Clicked { widget_id }
                };
                #[cfg(not(feature = "widgets-text"))]
                let event = UiEvent::Clicked { widget_id };
                self.events.push_back(event);
                Ok(())
            }
            Capability::Unsupported { .. } => Err(GuiError::UnsupportedWidget("e2e.click")),
        }
    }

    /// Inserts committed text at the widget's selection and queues one change.
    #[cfg(feature = "e2e")]
    fn e2e_type_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        use native_gui_core::{Capability, Operation};

        match self.e2e_capability(widget_id, Operation::TypeText)? {
            Capability::Supported { .. } => {
                let spec = self
                    .widgets
                    .get_mut(&widget_id)
                    .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                let current = spec.text.as_deref().unwrap_or_default();
                let chars: Vec<char> = current.chars().collect();
                let (start, end) = spec.text_selection.unwrap_or((chars.len(), chars.len()));
                let (start, end) = (start.min(chars.len()), end.min(chars.len()));
                if start > end {
                    return Err(GuiError::Backend(
                        "E2E text selection is outside the current text".to_owned(),
                    ));
                }
                let inserted: Vec<char> = text.chars().collect();
                let mut updated = Vec::with_capacity(chars.len() - (end - start) + inserted.len());
                updated.extend_from_slice(&chars[..start]);
                updated.extend(inserted.iter().copied());
                updated.extend_from_slice(&chars[end..]);
                let caret = start + inserted.len();
                let new_text: String = updated.into_iter().collect();
                spec.text = Some(new_text.clone());
                spec.text_selection = Some((caret, caret));
                self.events.push_back(UiEvent::TextChanged {
                    widget_id,
                    text: new_text,
                });
                Ok(())
            }
            Capability::Unsupported { .. } => Err(GuiError::UnsupportedWidget("e2e.type_text")),
        }
    }

    /// Sets the checkbox state and queues `Toggled` only on a real change.
    #[cfg(feature = "e2e")]
    fn e2e_check(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        use native_gui_core::{Capability, Operation};

        match self.e2e_capability(widget_id, Operation::Check)? {
            Capability::Supported { .. } => {
                let spec = self
                    .widgets
                    .get_mut(&widget_id)
                    .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
                let current = spec.checked.unwrap_or(false);
                spec.checked = Some(checked);
                if current != checked {
                    self.events
                        .push_back(UiEvent::Toggled { widget_id, checked });
                }
                Ok(())
            }
            Capability::Unsupported { .. } => Err(GuiError::UnsupportedWidget("e2e.check")),
        }
    }

    /// Reads the backend's authoritative text value.
    #[cfg(feature = "e2e")]
    fn e2e_text(&self, widget_id: WidgetId) -> GuiResult<String> {
        Ok(self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?
            .text
            .clone()
            .unwrap_or_default())
    }

    /// Reads the backend's authoritative checked state.
    #[cfg(feature = "e2e")]
    fn e2e_checked(&self, widget_id: WidgetId) -> GuiResult<bool> {
        let spec = self
            .widgets
            .get(&widget_id)
            .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
        #[cfg(feature = "widgets-choice")]
        {
            if spec.kind != WidgetKind::Checkbox {
                return Err(GuiError::UnsupportedWidget("e2e.checked"));
            }
            Ok(spec.checked.unwrap_or(false))
        }
        #[cfg(not(feature = "widgets-choice"))]
        {
            let _ = spec;
            Err(GuiError::UnsupportedWidget("e2e.checked"))
        }
    }

    fn wait_event(&mut self) -> GuiResult<UiEvent> {
        if !self.interactive {
            return Err(GuiError::UnsupportedCapability("wait_event".to_owned()));
        }
        if let Some(event) = self.events.pop_front() {
            return Ok(event);
        }
        if let Some(&root) = self.roots.first() {
            Ok(UiEvent::WindowClosed { widget_id: root })
        } else {
            Err(GuiError::Backend("interactive terminal closed".to_owned()))
        }
    }

    fn show_confirm_dialog(&mut self, _token: u64, _title: &str, _message: &str) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("confirm_dialog".to_owned()))
    }

    fn set_placeholder_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.placeholder_text = Some(text.to_owned());
        Ok(())
    }

    fn set_rich_text_runs(&mut self, widget_id: WidgetId, runs: &[TextRun]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.rich_text_runs = runs.to_vec();
        Ok(())
    }

    fn set_rich_text_images(
        &mut self,
        widget_id: WidgetId,
        images: &[RichTextImage],
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.rich_text_images = images.to_vec();
        Ok(())
    }

    fn set_monospace(&mut self, widget_id: WidgetId, monospace: bool) -> GuiResult<()> {
        self.spec_mut(widget_id)?.monospace = monospace;
        Ok(())
    }

    fn set_font(
        &mut self,
        widget_id: WidgetId,
        font: Option<&native_gui_core::FontDescriptor>,
    ) -> GuiResult<()> {
        if let Some(descriptor) = font {
            descriptor
                .validate()
                .map_err(|error| GuiError::Backend(error.to_string()))?;
        }
        let spec = self.spec_mut(widget_id)?;
        spec.ensure_property(WidgetProperty::Font)?;
        spec.font = font.cloned();
        Ok(())
    }

    fn set_row_icons(&mut self, widget_id: WidgetId, icons: &[Option<IconRole>]) -> GuiResult<()> {
        let spec = self.spec_mut(widget_id)?;
        spec.ensure_property(WidgetProperty::RowIcons)?;
        spec.row_icons = icons.to_vec();
        Ok(())
    }

    fn set_file_chooser_mode(
        &mut self,
        widget_id: WidgetId,
        mode: FileChooserMode,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.file_chooser_mode = mode;
        Ok(())
    }

    fn set_color_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &ColorDialogData,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.color_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_font_dialog_data(
        &mut self,
        widget_id: WidgetId,
        data: &FontDialogData,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.font_dialog_data = Some(data.clone());
        Ok(())
    }

    fn set_toolbar_items(&mut self, widget_id: WidgetId, items: &[ToolbarItem]) -> GuiResult<()> {
        self.spec_mut(widget_id)?.toolbar_items = items.to_vec();
        Ok(())
    }

    fn set_toolbar_orientation(
        &mut self,
        widget_id: WidgetId,
        orientation: ToolbarOrientation,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.toolbar_orientation = orientation;
        Ok(())
    }

    fn set_calendar_selected_dates(
        &mut self,
        widget_id: WidgetId,
        dates: &[CalendarDate],
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.calendar_selected_dates = dates.to_vec();
        Ok(())
    }

    fn set_calendar_bounds(
        &mut self,
        widget_id: WidgetId,
        min_date: Option<CalendarDate>,
        max_date: Option<CalendarDate>,
    ) -> GuiResult<()> {
        let spec = self.spec_mut(widget_id)?;
        spec.calendar_min_date = min_date;
        spec.calendar_max_date = max_date;
        Ok(())
    }

    fn set_calendar_first_day_of_week(
        &mut self,
        widget_id: WidgetId,
        first_day: CalendarFirstDayOfWeek,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.calendar_first_day_of_week = first_day;
        Ok(())
    }

    fn set_calendar_selection_mode(
        &mut self,
        widget_id: WidgetId,
        mode: CalendarSelectionMode,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.calendar_selection_mode = mode;
        Ok(())
    }

    fn set_accessible_name(&mut self, widget_id: WidgetId, name: &str) -> GuiResult<()> {
        self.spec_mut(widget_id)?.accessibility.name = Some(name.to_owned());
        Ok(())
    }

    fn set_accessible_description(
        &mut self,
        widget_id: WidgetId,
        description: &str,
    ) -> GuiResult<()> {
        self.spec_mut(widget_id)?.accessibility.description = Some(description.to_owned());
        Ok(())
    }

    fn set_focusable(&mut self, widget_id: WidgetId, focusable: bool) -> GuiResult<()> {
        self.spec_mut(widget_id)?.focusable = Some(focusable);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_core::widgets::ALL_KINDS;
    #[cfg(feature = "widgets-data")]
    use native_gui_core::ColumnSpec;
    #[cfg(feature = "widgets-text")]
    use native_gui_core::TextStyle;
    use native_gui_core::Ui;
    #[cfg(feature = "widgets-canvas")]
    use native_gui_core::{CanvasPrimitive, CanvasScene};
    #[cfg(feature = "widgets-pickers")]
    use native_gui_core::{FontDescriptor, Rgba};
    use native_gui_core::{MenuId, MenuItemId, ThemeMode, ToolId};
    #[cfg(feature = "widgets-data")]
    use std::sync::Arc;

    const WINDOW: WidgetId = WidgetId(1);
    const SUBJECT: WidgetId = WidgetId(2);

    #[test]
    fn snapshot_rgba_is_non_empty_and_label_text_lands_in_grid() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("TUI Smoke"))
            .expect("window");
        let label = ui
            .create(WidgetKind::Label, Some("Hello TUI"))
            .expect("label");
        ui.attach(window, label).expect("attach label");
        ui.show(window).expect("show window");

        let backend = ui.backend_mut();
        backend.render();
        let (width, height, rgba) = backend.snapshot_rgba();
        assert!(width > 0, "snapshot width must be non-zero");
        assert!(height > 0, "snapshot height must be non-zero");
        assert_eq!(
            rgba.len(),
            width as usize * height as usize * 4,
            "RGBA buffer must be width * height * 4 bytes"
        );
        assert!(
            rgba.iter().any(|byte| *byte != 0),
            "rendered frame must contain pixels"
        );

        let text = backend.frame().text();
        assert!(
            text.contains("Hello TUI"),
            "label text must land in the cell grid, frame was:\n{text}"
        );
    }

    #[test]
    fn snapshot_png_encodes_the_settled_frame() {
        let mut backend = TuiBackend::default();
        let mut window = WidgetSpec::new(WINDOW, WidgetKind::Window);
        window.text = Some("PNG frame".to_owned());
        backend.create_widget(&window).expect("window");
        backend.render();
        backend.render();

        let png = backend.snapshot_png().expect("PNG bytes");
        assert_eq!(&png[..8], &png::PNG_SIGNATURE);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(
            u32::from_be_bytes(png[16..20].try_into().unwrap()),
            (TuiBackend::DEFAULT_COLS as u32) * CELL_WIDTH_PX
        );
        assert_eq!(
            u32::from_be_bytes(png[20..24].try_into().unwrap()),
            (TuiBackend::DEFAULT_ROWS as u32) * CELL_HEIGHT_PX
        );
        assert_eq!(png[24], 8, "bit depth");
        assert_eq!(png[25], 6, "RGBA color type");
    }

    #[test]
    fn button_and_container_render_in_the_smoke_frame() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("TUI Smoke"))
            .expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
        ui.attach(window, container).expect("attach container");
        ui.attach(container, button).expect("attach button");
        ui.show(window).expect("show");

        let backend = ui.backend_mut();
        backend.render();
        let text = backend.frame().text();
        assert!(text.contains("[ Run ]"), "button frame was:\n{text}");
    }

    #[test]
    fn every_widget_kind_is_accepted_by_the_catalog() {
        let mut backend = TuiBackend::default();
        for (index, &kind) in ALL_KINDS.iter().enumerate() {
            let spec = WidgetSpec::new(WidgetId(100 + index as u64), kind);
            backend
                .create_widget(&spec)
                .unwrap_or_else(|error| panic!("{kind:?} must be accepted: {error}"));
        }
    }

    #[test]
    fn every_widget_kind_renders_a_cell_representation() {
        for &kind in ALL_KINDS {
            if kind == WidgetKind::Window {
                continue;
            }
            let backend = catalog_backend(kind);
            let text = backend.frame_text();
            let marker = expected_marker(kind);
            assert!(
                text.contains(marker),
                "{kind:?} must render {marker:?}, frame was:\n{text}"
            );
        }
    }

    #[test]
    fn capability_placeholders_name_the_capability_and_tui_lane() {
        let capabilities = [
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog,
        ];
        for kind in capabilities {
            let backend = catalog_backend(kind);
            let text = backend.frame_text();
            let name = crate::widgets::kind_label(kind);
            assert!(
                text.contains(name),
                "{kind:?} placeholder must name {name:?}:\n{text}"
            );
            assert!(
                text.contains("TUI"),
                "{kind:?} placeholder must name the TUI lane:\n{text}"
            );
            assert!(
                text.contains("unsupported on TUI lane"),
                "{kind:?} placeholder must be a typed refusal:\n{text}"
            );
            assert!(
                text.contains("[degraded capability placeholder]"),
                "{kind:?} placeholder must carry the degraded label:\n{text}"
            );
        }
    }

    #[test]
    // Under `--no-default-features --features widgets-pickers`, only `FileChooserDialog` remains.
    #[allow(clippy::single_element_loop)]
    fn narrow_capability_placeholders_still_name_capability_and_lane() {
        for kind in [
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas,
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog,
        ] {
            let mut backend = TuiBackend::new(24, 80);
            backend
                .create_widget(&WidgetSpec::new(WINDOW, WidgetKind::Window).with_text("Narrow"))
                .expect("window");
            let mut spec = WidgetSpec::new(SUBJECT, kind);
            spec.size = Some((24 * 8, 10 * 16));
            backend.create_widget(&spec).expect("placeholder");
            backend
                .add_child(WINDOW, SUBJECT)
                .expect("attach placeholder");

            let text = backend.frame_text();
            let capability = crate::widgets::kind_label(kind);
            assert!(
                text.contains(capability),
                "{kind:?} must keep the capability visible:\n{text}"
            );
            assert!(
                text.contains("unsupported on TUI"),
                "{kind:?} must keep the lane refusal visible:\n{text}"
            );
            assert!(
                text.contains("TUI"),
                "{kind:?} must name the TUI lane:\n{text}"
            );
        }
    }

    #[test]
    fn tray_placeholder_names_capability_and_tui_lane() {
        let mut backend = TuiBackend::default();
        let id = backend
            .create_tray_icon(&TrayIconSpec::new(TrayIconId(1), "Native GUI"))
            .expect("tray request must yield a placeholder");
        assert_eq!(id, TrayIconId(1));

        let text = backend.frame_text();
        assert!(text.contains("Tray icon"), "tray label missing:\n{text}");
        assert!(
            text.contains("unsupported on TUI lane"),
            "tray label must name the TUI lane:\n{text}"
        );
        assert!(
            text.contains("[degraded capability placeholder]"),
            "tray label must be visibly degraded:\n{text}"
        );
        assert!(
            text.contains("tooltip: Native GUI"),
            "tray label must carry the requested tooltip:\n{text}"
        );
    }

    #[test]
    fn tray_placeholder_updates_are_reflected_and_visibility_is_honest() {
        let mut backend = TuiBackend::default();
        let id = backend
            .create_tray_icon(&TrayIconSpec::new(TrayIconId(7), "Before"))
            .expect("tray placeholder");

        backend
            .set_tray_icon_tooltip(id, "After")
            .expect("update tooltip");
        backend
            .set_tray_icon_menu(id, Some(MenuId(9)))
            .expect("update menu");
        backend
            .set_tray_icon_icon(id, Some(vec![0u8; 64]))
            .expect("record icon bytes");
        let text = backend.frame_text();
        assert!(text.contains("tooltip: After"), "frame was:\n{text}");
        assert!(text.contains("menu: 9"), "frame was:\n{text}");
        assert!(text.contains("icon: 64 bytes"), "frame was:\n{text}");

        backend
            .set_tray_icon_visible(id, false)
            .expect("hide placeholder");
        assert!(
            !backend.frame_text().contains("Tray icon - unsupported"),
            "hidden tray placeholder must not render"
        );

        backend
            .set_tray_icon_visible(id, true)
            .expect("show placeholder");
        assert!(
            backend
                .frame_text()
                .contains("Tray icon - unsupported on TUI lane"),
            "visible tray placeholder must render again"
        );

        backend.destroy_tray_icon(id).expect("destroy placeholder");
        assert!(backend.tray_placeholder(id).is_none());
        assert!(!backend.frame_text().contains("Tray icon - unsupported"));
    }

    #[cfg(feature = "widgets-canvas")]
    #[test]
    fn gpu_placeholders_report_no_gpu_surface() {
        let mut backend = TuiBackend::default();
        backend
            .create_widget(&WidgetSpec::new(WidgetId(1), WidgetKind::Window).with_text("GPU"))
            .expect("window");
        let mut vulkan = WidgetSpec::new(WidgetId(3), WidgetKind::VulkanCanvas);
        vulkan.size = Some((60 * 8, 12 * 16));
        backend.create_widget(&vulkan).expect("vulkan placeholder");
        let mut metal = WidgetSpec::new(WidgetId(4), WidgetKind::MetalCanvas);
        metal.size = Some((60 * 8, 12 * 16));
        backend.create_widget(&metal).expect("metal placeholder");
        backend
            .add_child(WidgetId(1), WidgetId(3))
            .expect("attach vulkan");
        backend
            .add_child(WidgetId(1), WidgetId(4))
            .expect("attach metal");

        let capabilities = backend.gpu_surface_capabilities();
        assert!(!capabilities.vulkan_surface);
        assert!(!capabilities.metal_surface);
        assert!(!capabilities.directx_surface);
        assert!(!capabilities.raw_window_handle);
        assert!(capabilities.diagnostic_placeholder);
        assert!(capabilities.headless_emulation);

        let text = backend.frame_text();
        assert!(
            text.contains("VulkanCanvas - unsupported on TUI lane"),
            "frame was:\n{text}"
        );
        assert!(
            text.contains("MetalCanvas - unsupported on TUI lane"),
            "frame was:\n{text}"
        );
        assert!(
            !text.contains("Vulkan surface created") && !text.contains("Metal surface created"),
            "GPU placeholders must not claim a native surface:\n{text}"
        );
    }

    #[cfg(feature = "widgets-canvas")]
    #[test]
    fn diagnostic_gpu_policy_mounts_a_labeled_placeholder_on_tui() {
        let mut ui = Ui::new(TuiBackend::default());
        ui.set_gpu_degradation_policy(GpuDegradationPolicy::DiagnosticPlaceholder);
        let window = ui
            .create(WidgetKind::Window, Some("GPU Diagnostic"))
            .expect("window");
        let canvas = ui
            .create(WidgetKind::VulkanCanvas, None)
            .expect("diagnostic placeholder");
        ui.attach(window, canvas).expect("attach placeholder");
        ui.show(window).expect("show window");

        let text = ui.backend_mut().frame_text();
        assert!(
            text.contains("VulkanCanvas - unsupported on TUI lane"),
            "frame was:\n{text}"
        );
    }

    #[test]
    fn tray_placeholder_is_reachable_through_the_shared_ui_api() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Tray Capture"))
            .expect("window");
        ui.show(window).expect("show window");
        let id = ui
            .create_tray_icon("Native GUI")
            .expect("tray request must yield a placeholder");
        ui.set_tray_icon_tooltip(id, "Updated")
            .expect("update placeholder tooltip");

        let text = ui.backend_mut().frame_text();
        assert!(
            text.contains("Tray icon - unsupported on TUI lane"),
            "frame was:\n{text}"
        );
        assert!(text.contains("tooltip: Updated"), "frame was:\n{text}");
    }

    #[test]
    // Under `--no-default-features`, only `WidgetKind::Toolbar` remains in the list.
    #[allow(clippy::single_element_loop)]
    fn real_mappings_are_not_labelled_placeholders() {
        for kind in [
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog,
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView,
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid,
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar,
            WidgetKind::Toolbar,
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText,
        ] {
            let text = catalog_backend(kind).frame_text();
            assert!(
                !text.contains("unsupported on TUI lane"),
                "{kind:?} is a real mapping and must not render a placeholder:\n{text}"
            );
        }
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn tui_color_dialog_renders_ansi_palette_grid() {
        let backend = catalog_backend(WidgetKind::ColorDialog);
        let text = backend.frame_text();
        assert!(
            text.contains("ColorDialog"),
            "must have ColorDialog title:\n{text}"
        );
        assert!(
            text.contains("0:Blk"),
            "must render 0:Blk color cell:\n{text}"
        );
        assert!(
            text.contains("4:Blu"),
            "must render 4:Blu color cell:\n{text}"
        );
        assert!(
            !text.contains("unsupported on TUI lane"),
            "must not be placeholder:\n{text}"
        );
        assert!(
            !text.contains("[degraded capability placeholder]"),
            "must not have degraded banner:\n{text}"
        );
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn tui_font_dialog_renders_terminal_attributes() {
        let backend = catalog_backend(WidgetKind::FontDialog);
        let text = backend.frame_text();
        assert!(
            text.contains("FontDialog"),
            "must have FontDialog title:\n{text}"
        );
        assert!(
            text.contains("Bold / Bright"),
            "must render Bold toggle:\n{text}"
        );
        assert!(
            text.contains("Underline"),
            "must render Underline toggle:\n{text}"
        );
        assert!(
            !text.contains("unsupported on TUI lane"),
            "must not be placeholder:\n{text}"
        );
        assert!(
            !text.contains("[degraded capability placeholder]"),
            "must not have degraded banner:\n{text}"
        );
    }

    #[cfg(feature = "widgets-data")]
    #[test]
    fn data_grid_virtual_model_rows_render() {
        let mut backend = catalog_backend(WidgetKind::DataGrid);
        backend
            .set_data_grid_model(SUBJECT, Box::new(TestGridModel))
            .expect("retain model");
        let text = backend.frame_text();
        assert!(
            text.contains("model-0-0"),
            "virtual DataGrid model must render, frame was:\n{text}"
        );
        assert!(text.contains("model-1-1"), "frame was:\n{text}");
    }

    #[test]
    fn menus_render_items_and_context_hints() {
        let mut backend = TuiBackend::new(24, 80);
        backend
            .create_widget(&WidgetSpec::new(WINDOW, WidgetKind::Window).with_text("Menus"))
            .expect("window");
        backend.create_menu(MenuId(1)).expect("menu");
        backend
            .create_menu_item(MenuId(1), MenuItemId(11), "File", Some("Ctrl+F"))
            .expect("file");
        backend
            .create_menu_item(MenuId(1), MenuItemId(12), "Edit", None)
            .expect("edit");
        backend
            .attach_menu_to_window(WINDOW, MenuId(1))
            .expect("attach menu");
        backend.create_menu(MenuId(2)).expect("context menu");
        backend
            .create_menu_item(MenuId(2), MenuItemId(21), "Copy", None)
            .expect("copy");
        backend
            .attach_context_menu(WINDOW, MenuId(2))
            .expect("attach context menu");

        let text = backend.frame_text();
        assert!(text.contains("File"), "menu bar frame was:\n{text}");
        assert!(text.contains("Ctrl+F"), "menu shortcut frame was:\n{text}");
        assert!(
            text.contains("context menu: Copy"),
            "context hint was:\n{text}"
        );
    }

    #[test]
    fn non_window_capture_is_refused() {
        let mut backend = TuiBackend::default();
        let spec = WidgetSpec::new(WidgetId(3), WidgetKind::Label);
        backend.create_widget(&spec).expect("label");
        assert!(matches!(
            backend.capture_window_rgba(WidgetId(3), false),
            Err(GuiError::UnsupportedWidget("capture_window_rgba"))
        ));
        assert!(backend.capture_widget_rgba(WidgetId(3)).is_ok());
    }

    #[cfg(feature = "widgets-data")]
    struct TestGridModel;

    #[cfg(feature = "widgets-data")]
    impl DataGridModel for TestGridModel {
        fn row_count(&self) -> usize {
            2
        }

        fn col_count(&self) -> usize {
            2
        }

        fn value_at(&self, row: usize, col: usize) -> String {
            format!("model-{row}-{col}")
        }
    }

    fn catalog_backend(kind: WidgetKind) -> TuiBackend {
        let mut backend = TuiBackend::new(24, 80);
        backend
            .create_widget(&WidgetSpec::new(WINDOW, WidgetKind::Window).with_text("TUI Catalog"))
            .expect("window");
        let spec = sample_spec(kind);
        backend.create_widget(&spec).expect("catalog widget");
        backend
            .add_child(WINDOW, SUBJECT)
            .expect("attach catalog widget");
        attach_composite_children(&mut backend, kind);
        backend
    }

    fn sample_spec(kind: WidgetKind) -> WidgetSpec {
        let mut spec = WidgetSpec::new(SUBJECT, kind);
        spec.size = Some((70 * 8, 15 * 16));
        match kind {
            WidgetKind::Window => {}
            WidgetKind::Container => {}
            WidgetKind::Label => spec.text = Some("Sample label".to_owned()),
            WidgetKind::Button => spec.text = Some("Run".to_owned()),
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton => {
                spec.text = Some("Choice".to_owned());
                spec.checked = Some(true);
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider => {
                spec.text = Some("Volume".to_owned());
                spec.value = Some(50);
                spec.range = Some((0, 100));
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => {
                spec.text = Some("Count".to_owned());
                spec.value = Some(42);
                spec.range = Some((0, 100));
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => {}
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => spec.text = Some("Group".to_owned()),
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => spec.tab_items = vec!["One".to_owned(), "Two".to_owned()],
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => spec.image_source = Some("icon.png".to_owned()),
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => spec.date_value = Some("2026-10-18".to_owned()),
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => {
                spec.text = Some("Docs".to_owned());
                spec.link_url = Some("https://example.com".to_owned());
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView => {
                spec.list_columns = vec![ColumnSpec::new("Name"), ColumnSpec::new("Age")];
                spec.list_rows = vec![vec!["Alice".to_owned(), "42".to_owned()]];
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => {
                spec.tree_items = vec![native_gui_core::TreeItem::new("Root")
                    .with_child(native_gui_core::TreeItem::new("Child"))];
            }
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => {}
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => {}
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => spec.text = Some("Something happened".to_owned()),
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => {
                spec.text = Some("input text".to_owned());
                spec.placeholder_text = Some("type here".to_owned());
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => spec.text = Some("area text".to_owned()),
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas => {}
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas => {}
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox => {
                spec.text = Some("Enabled".to_owned());
                spec.checked = Some(true);
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => {
                spec.data_list_items = vec!["Choice".to_owned(), "Other".to_owned()];
                spec.selected_index = Some(0);
            }
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => {
                spec.value = Some(50);
                spec.range = Some((0, 100));
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList => {
                spec.data_list_items = vec!["Alpha".to_owned(), "Beta".to_owned()];
            }
            #[cfg(feature = "widgets-choice")]
            WidgetKind::MultiSelect => {
                spec.data_list_items = vec!["Alpha".to_owned(), "Beta".to_owned()];
            }
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => {
                spec.data_grid_rows = Arc::new(vec![
                    vec!["Alice".to_owned(), "42".to_owned()],
                    vec!["Bob".to_owned(), "7".to_owned()],
                ]);
            }
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => {
                let mut scene = CanvasScene::new(100.0, 60.0);
                scene.primitives.push(CanvasPrimitive::Text {
                    pos: (10, 10),
                    text: "canvas text".to_owned(),
                    color: Color::rgb(0xd8, 0xd8, 0xd8),
                    size: 12,
                });
                spec.canvas_scene = Some(scene);
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog => {
                spec.color_dialog_data = Some(ColorDialogData::new(Rgba::new(10, 20, 30, 255)));
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog => {
                spec.font_dialog_data =
                    Some(FontDialogData::new(FontDescriptor::new("Inter", 12.0)));
            }
            WidgetKind::Toolbar => {
                spec.toolbar_items = vec![
                    native_gui_core::ToolbarItem::tool(ToolId(1), "Run"),
                    native_gui_core::ToolbarItem::separator(),
                    native_gui_core::ToolbarItem::tool(ToolId(2), "Stop"),
                ];
            }
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => {
                spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 18)];
            }
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => {
                spec.text = Some("Rich text".to_owned());
                spec.rich_text_runs = vec![TextRun::new(
                    0..4,
                    TextStyle {
                        bold: true,
                        ..TextStyle::default()
                    },
                )];
            }
            _ => {}
        }
        spec
    }

    fn attach_composite_children(backend: &mut TuiBackend, kind: WidgetKind) {
        #[cfg(feature = "widgets-containers")]
        let is_group = kind == WidgetKind::GroupBox;
        #[cfg(not(feature = "widgets-containers"))]
        let is_group = false;

        if kind == WidgetKind::Container || is_group {
            let child = WidgetId(20);
            backend
                .create_widget(
                    &WidgetSpec::new(child, WidgetKind::Label).with_text("container child"),
                )
                .expect("container child");
            backend.add_child(SUBJECT, child).expect("attach child");
        }
        #[cfg(feature = "widgets-containers")]
        if kind == WidgetKind::SplitPane {
            for (index, text) in [(20u64, "left pane"), (21, "right pane")] {
                let child = WidgetId(index);
                backend
                    .create_widget(&WidgetSpec::new(child, WidgetKind::Label).with_text(text))
                    .expect("pane child");
                backend.add_child(SUBJECT, child).expect("attach pane");
            }
        }
    }

    fn expected_marker(kind: WidgetKind) -> &'static str {
        match kind {
            WidgetKind::Window => "TUI Catalog",
            WidgetKind::Container => "container child",
            WidgetKind::Label => "Sample label",
            WidgetKind::Button => "Run",
            #[cfg(feature = "widgets-choice")]
            WidgetKind::RadioButton => "Choice",
            #[cfg(feature = "widgets-range")]
            WidgetKind::Slider => "Volume",
            #[cfg(feature = "widgets-range")]
            WidgetKind::SpinBox => "42",
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Separator => "---",
            #[cfg(feature = "widgets-containers")]
            WidgetKind::GroupBox => "container child",
            #[cfg(feature = "widgets-containers")]
            WidgetKind::Tabs => "One",
            #[cfg(feature = "widgets-media")]
            WidgetKind::Image => "icon.png",
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::DatePicker => "2026-10-18",
            #[cfg(feature = "widgets-text")]
            WidgetKind::LinkLabel => "https://example.com",
            #[cfg(feature = "widgets-data")]
            WidgetKind::ListView => "Alice",
            #[cfg(feature = "widgets-data")]
            WidgetKind::TreeView => "Root",
            #[cfg(feature = "widgets-containers")]
            WidgetKind::SplitPane => "left pane",
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FileChooserDialog => "FileChooserDialog",
            #[cfg(feature = "widgets-containers")]
            WidgetKind::AlertDialog => "Something happened",
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextInput => "input text",
            #[cfg(feature = "widgets-text")]
            WidgetKind::TextArea => "area text",
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::VulkanCanvas => "VulkanCanvas",
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::MetalCanvas => "MetalCanvas",
            #[cfg(feature = "widgets-choice")]
            WidgetKind::Checkbox => "[x]",
            #[cfg(feature = "widgets-choice")]
            WidgetKind::ComboBox => "Choice",
            #[cfg(feature = "widgets-range")]
            WidgetKind::ProgressBar => "50%",
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataList => "Alpha",
            #[cfg(feature = "widgets-data")]
            WidgetKind::DataGrid => "Alice",
            #[cfg(feature = "widgets-canvas")]
            WidgetKind::Canvas => "canvas text",
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::ColorDialog => "ColorDialog",
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::FontDialog => "FontDialog",
            WidgetKind::Toolbar => "Run",
            #[cfg(feature = "widgets-pickers")]
            WidgetKind::Calendar => "October",
            #[cfg(feature = "widgets-text")]
            WidgetKind::RichText => "Rich text",
            _ => "TUI Catalog",
        }
    }

    #[test]
    fn icon_request_is_stored_and_rendered_as_a_labeled_text_stand_in() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Icons"))
            .expect("window");
        let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        ui.set_icon(button, Some(IconRole::Play))
            .expect("TUI must accept icon requests");
        assert_eq!(
            ui.backend().widget(button).and_then(|spec| spec.icon),
            Some(IconRole::Play),
            "the requested role must land on the TUI spec"
        );
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("(play) Run"),
            "icon must render as a labeled role stand-in, frame was:\n{text}"
        );

        ui.set_icon(button, None).expect("clear icon");
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("[ Run ]"),
            "cleared icon must restore the plain label, frame was:\n{text}"
        );
        assert!(
            !text.contains("(play)"),
            "cleared icon must not leave a marker, frame was:\n{text}"
        );
    }

    #[test]
    fn icon_request_still_rejects_kinds_outside_the_shared_property_row() {
        let mut backend = TuiBackend::default();
        backend
            .create_widget(&WidgetSpec::new(SUBJECT, WidgetKind::Label))
            .expect("label");
        assert_eq!(
            backend.set_icon(SUBJECT, Some(IconRole::Save)),
            Err(GuiError::UnsupportedWidget("set_icon")),
            "kind applicability stays owned by the shared property table"
        );
    }

    #[test]
    fn theme_requests_are_retained_without_backend_errors() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Theme"))
            .expect("window");
        let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
        ui.attach(window, button).expect("attach button");
        ui.show(window).expect("show window");

        ui.set_theme_mode(ThemeMode::Dark)
            .expect("TUI must accept a theme request");
        ui.set_theme_override(button, ThemeOverride::FontSize(18.0))
            .expect("TUI must accept theme overrides");
        assert_eq!(
            ui.backend().theme_request().map(|theme| theme.mode),
            Some(ThemeMode::Dark)
        );
        assert_eq!(
            ui.backend().theme_overrides(button),
            &[ThemeOverride::FontSize(18.0)],
            "overrides must be retained in request order"
        );

        ui.clear_theme_overrides(button)
            .expect("clear theme overrides");
        assert!(ui.backend().theme_overrides(button).is_empty());
        assert!(
            ui.backend().theme_request().is_some(),
            "clearing widget overrides must keep the resolved theme request"
        );
    }

    #[test]
    #[cfg(feature = "widgets-text")]
    fn focus_and_focusable_requests_succeed_without_queueing_events() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Focus"))
            .expect("window");
        let input = ui
            .create(WidgetKind::TextInput, Some("input"))
            .expect("text input");
        ui.attach(window, input).expect("attach input");
        ui.show(window).expect("show window");

        ui.focus(input)
            .expect("programmatic focus must be non-fatal on the TUI lane");
        assert_eq!(ui.focused(), Some(input));
        assert_eq!(ui.backend().focused_widget(), Some(input));

        ui.set_focusable(input, false)
            .expect("focusable flag must be stored");
        assert_eq!(
            ui.backend().widget(input).and_then(|spec| spec.focusable),
            Some(false)
        );
        assert!(
            ui.backend_mut()
                .poll_event()
                .expect("poll events")
                .is_none(),
            "focus must not synthesize events that would block the empty-queue capture settle"
        );
    }

    #[test]
    fn shared_capability_setters_reject_unknown_widgets() {
        let mut backend = TuiBackend::default();
        let unknown = WidgetId(99);
        assert_eq!(
            backend.set_focus(unknown),
            Err(GuiError::WidgetNotFound(99))
        );
        assert_eq!(
            backend.set_focusable(unknown, true),
            Err(GuiError::WidgetNotFound(99))
        );
        assert_eq!(
            backend.set_icon(unknown, Some(IconRole::Save)),
            Err(GuiError::WidgetNotFound(99))
        );
        assert_eq!(
            backend.set_theme_override(unknown, ThemeOverride::Padding(4)),
            Err(GuiError::WidgetNotFound(99))
        );
        assert_eq!(
            backend.clear_theme_overrides(unknown),
            Err(GuiError::WidgetNotFound(99))
        );
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn gallery_058_tui_shared_model_content_rendered() {
        // 1. ComboBox displays selected option name
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        let combo = ui
            .create(WidgetKind::ComboBox, Some("Option A|Option B|Option C"))
            .unwrap();
        ui.attach(window, container).unwrap();
        ui.attach(container, combo).unwrap();
        ui.set_selected_index(combo, 0).unwrap();
        ui.set_layout_root(window).unwrap();
        ui.show(window).unwrap();
        ui.compute_layout_if_dirty();
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("[ Option A v ] (3 items)"),
            "ComboBox text must show Option A: {text}"
        );

        #[cfg(feature = "widgets-data")]
        {
            // 2. TreeView displays text fallback hierarchy
            let mut ui = Ui::new(TuiBackend::default());
            let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
            let container = ui.create(WidgetKind::Container, None).unwrap();
            let tree = ui
                .create(WidgetKind::TreeView, Some("Root\n  Child A\n  Child B"))
                .unwrap();
            ui.attach(window, container).unwrap();
            ui.attach(container, tree).unwrap();
            ui.set_layout_root(window).unwrap();
            ui.show(window).unwrap();
            ui.compute_layout_if_dirty();
            let text = ui.backend_mut().render().text();
            assert!(text.contains("Root"), "TreeView must contain Root: {text}");
            assert!(
                text.contains("Child A"),
                "TreeView must contain Child A: {text}"
            );
            assert!(
                text.contains("Child B"),
                "TreeView must contain Child B: {text}"
            );
        }

        // 3. Tabs displays active page content
        #[cfg(feature = "widgets-containers")]
        {
            let mut ui = Ui::new(TuiBackend::default());
            let window = ui.create(WidgetKind::Window, Some("Tabs Window")).unwrap();
            let container = ui.create(WidgetKind::Container, None).unwrap();
            let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
            let tab_one = ui
                .create(WidgetKind::Label, Some("Tab one content"))
                .unwrap();
            let tab_two = ui
                .create(WidgetKind::Label, Some("Tab two content"))
                .unwrap();
            ui.attach(window, container).unwrap();
            ui.attach(container, tabs).unwrap();
            ui.attach(tabs, tab_one).unwrap();
            ui.attach(tabs, tab_two).unwrap();
            ui.set_tab_items(tabs, &["One".to_owned(), "Two".to_owned()])
                .unwrap();
            ui.set_selected_index(tabs, 0).unwrap();
            ui.set_min_size(tabs, 480, 240).unwrap();
            ui.set_flex_grow(tabs, 1.0).unwrap();
            ui.set_layout_root(window).unwrap();
            ui.set_size(window, 520, 300).unwrap();
            ui.show(window).unwrap();
            ui.compute_layout_if_dirty();
            let text = ui.backend_mut().render().text();
            assert!(
                text.contains("Tab one content"),
                "Tabs must contain active tab one content: {text}"
            );
            assert!(
                !text.contains("Tab two content"),
                "Tabs must NOT contain inactive tab two content: {text}"
            );
        }

        // 4. GroupBox displays child checkbox with label
        #[cfg(all(feature = "widgets-containers", feature = "widgets-choice"))]
        {
            let mut ui = Ui::new(TuiBackend::default());
            let window = ui.create(WidgetKind::Window, Some("Window")).unwrap();
            let container = ui.create(WidgetKind::Container, None).unwrap();
            let group_box = ui.create(WidgetKind::GroupBox, Some("Settings")).unwrap();
            let checkbox = ui
                .create(WidgetKind::Checkbox, Some("Enable feature"))
                .unwrap();
            ui.attach(window, container).unwrap();
            ui.attach(container, group_box).unwrap();
            ui.attach(group_box, checkbox).unwrap();
            ui.set_layout_root(window).unwrap();
            ui.show(window).unwrap();
            ui.compute_layout_if_dirty();
            let text = ui.backend_mut().render().text();
            assert!(
                text.contains("Settings"),
                "GroupBox must contain Settings: {text}"
            );
            assert!(
                text.contains("[ ] Enable feature"),
                "GroupBox must contain checkbox label: {text}"
            );
        }

        // 5. MultiSelect displays options with [*] and [ ] selection markers (B-1371)
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("MultiSelect Window"))
            .unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        let multi = ui
            .create(
                WidgetKind::MultiSelect,
                Some("Option A|Option B|Option C|Option D"),
            )
            .unwrap();
        ui.attach(window, container).unwrap();
        ui.attach(container, multi).unwrap();
        ui.set_selected_indices(multi, &[0, 2]).unwrap();
        ui.set_layout_root(window).unwrap();
        ui.show(window).unwrap();
        ui.compute_layout_if_dirty();
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("[*] Option A"),
            "MultiSelect must have [*] Option A: {text}"
        );
        assert!(
            text.contains("[ ] Option B"),
            "MultiSelect must have [ ] Option B: {text}"
        );
        assert!(
            text.contains("[*] Option C"),
            "MultiSelect must have [*] Option C: {text}"
        );
        assert!(
            text.contains("[ ] Option D"),
            "MultiSelect must have [ ] Option D: {text}"
        );
        assert!(
            !text.contains("(empty list)"),
            "MultiSelect must not display (empty list): {text}"
        );
    }

    #[test]
    fn oversized_window_is_constrained_to_viewport_during_layout_and_rendering() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Oversized Window"))
            .unwrap();
        let container = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(container, ContainerDirection::Vertical)
            .unwrap();
        let top = ui
            .create(WidgetKind::Label, Some("Header Content"))
            .unwrap();
        ui.set_size(top, 600, 300).unwrap();
        let footer_btn = ui.create(WidgetKind::Button, Some("Save Changes")).unwrap();
        ui.set_size(footer_btn, 120, 32).unwrap();

        ui.attach(window, container).unwrap();
        ui.attach(container, top).unwrap();
        ui.attach(container, footer_btn).unwrap();

        ui.set_layout_root(window).unwrap();
        ui.set_size(window, 640, 540).unwrap();
        ui.show(window).unwrap();

        // Constrain root layout to TUI viewport bounds (640x384 px) (B-1408)
        let (clamped_w, clamped_h) = TuiBackend::constrain_root_layout(&mut ui, window).unwrap();
        assert_eq!(clamped_w, 640);
        assert_eq!(clamped_h, 384);

        ui.compute_layout_if_dirty();
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("Header Content"),
            "grid must contain Header: {text}"
        );
        assert!(
            text.contains("Save Changes"),
            "grid must contain footer button: {text}"
        );
    }

    #[test]
    fn showcase_preferences_oversized_window_constrained_to_viewport() {
        let mut ui = Ui::new(TuiBackend::default());
        let scene = native_gui_showcase::build_scene(&mut ui, "gui_preferences").unwrap();
        ui.show(scene.window).unwrap();

        // Preferences requests 640x540; constrain it to 640x384 (B-1408)
        let (target_w, target_h) =
            TuiBackend::constrain_root_layout(&mut ui, scene.window).unwrap();
        assert_eq!(target_w, 640);
        assert_eq!(target_h, 384);

        ui.compute_layout_if_dirty();
        let text = ui.backend_mut().render().text();
        assert!(
            text.contains("General preferences"),
            "must contain General tab content: {text}"
        );
        assert!(
            text.contains("Save"),
            "must contain Save footer button: {text}"
        );
        assert!(
            text.contains("Reset defaults"),
            "must contain Reset defaults button: {text}"
        );
        assert!(
            text.contains("Revert"),
            "must contain Revert button: {text}"
        );
        assert!(
            text.contains("Defaults loaded"),
            "must contain Defaults loaded: {text}"
        );
    }

    /// Builds a shared showcase scene the way `tui_capture` does and returns
    /// the backend after the two settled render passes.
    fn captured_scene(example: &str) -> Ui<TuiBackend> {
        let mut ui = Ui::new(TuiBackend::default());
        ui.set_gpu_degradation_policy(native_gui_core::GpuDegradationPolicy::DiagnosticPlaceholder);
        let scene = native_gui_showcase::build_scene(&mut ui, example).unwrap();
        ui.show(scene.window).unwrap();
        TuiBackend::constrain_root_layout(&mut ui, scene.window).unwrap();
        ui.compute_layout_if_dirty();
        ui.backend_mut().render();
        ui.backend_mut().render();
        ui
    }

    #[test]
    #[cfg(feature = "full")]
    fn no_shared_scene_overprints_siblings_in_the_80x24_capture() {
        // r6b review: after the B-1408 viewport clamp the shared layout
        // compressed siblings below one cell, and the painter floored them
        // onto the same cells ("PLANEGACY RENDERER", "[NEW][SAVE[UNDO").
        let mut failures = Vec::new();
        for example in native_gui_showcase::SUPPORTED_EXAMPLES {
            let ui = captured_scene(example);
            let overlaps = ui.backend().overprinted_siblings();
            if !overlaps.is_empty() {
                failures.push(format!("{example}: {overlaps:?}"));
            }
        }
        assert!(
            failures.is_empty(),
            "overprinted siblings:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    #[cfg(feature = "widgets-choice")]
    fn multi_select_dropdown_layout_fits_within_24_rows() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
            .expect("window");
        let container = ui.create(WidgetKind::Container, None).expect("container");
        ui.set_container_direction(container, ContainerDirection::Vertical)
            .expect("vertical direction");
        ui.set_container_padding(container, 0).expect("padding");
        ui.set_container_gap(container, 0).expect("gap");
        ui.attach(window, container).expect("attach container");

        let header = ui
            .create(WidgetKind::Label, Some("Select Technologies:"))
            .expect("header");
        ui.attach(container, header).expect("attach header");

        let items = ["Rust", "TypeScript", "Python", "Go", "C++", "Kotlin"];
        for item in &items {
            let cb = ui
                .create(WidgetKind::Checkbox, Some(item))
                .expect("checkbox");
            ui.attach(container, cb).expect("attach checkbox");
        }

        let actions = ui.create(WidgetKind::Container, None).expect("actions");
        ui.set_container_direction(actions, ContainerDirection::Horizontal)
            .expect("horizontal");
        ui.set_container_padding(actions, 0)
            .expect("actions padding");
        ui.set_container_gap(actions, 0).expect("actions gap");
        ui.attach(container, actions).expect("attach actions");

        let btn_all = ui
            .create(WidgetKind::Button, Some("Select All"))
            .expect("btn_all");
        let btn_clear = ui
            .create(WidgetKind::Button, Some("Clear"))
            .expect("btn_clear");
        ui.attach(actions, btn_all).expect("attach btn_all");
        ui.attach(actions, btn_clear).expect("attach btn_clear");

        let status = ui
            .create(WidgetKind::Label, Some("Current selection: Rust, Python"))
            .expect("status");
        ui.attach(container, status).expect("attach status");

        ui.show(window).expect("show");
        ui.compute_layout_if_dirty();

        let backend = ui.backend_mut();
        backend.render();
        backend.render();
        let text = backend.frame().text();

        assert!(
            text.contains("Select Technologies:"),
            "header missing: {text}"
        );
        for item in &items {
            assert!(text.contains(item), "item {item} missing: {text}");
        }
        assert!(text.contains("Select All"), "Select All missing: {text}");
        assert!(text.contains("Clear"), "Clear missing: {text}");
        assert!(
            text.contains("Current selection: Rust, Python"),
            "status missing: {text}"
        );
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 24, "TUI grid height must equal 24 rows");
    }

    #[test]
    #[cfg(feature = "full")]
    fn shared_app_scenes_show_the_desktop_menu_bar() {
        // r6b review: every TUI capture of an app with a desktop menu bar
        // lost it, because the shared scenes attached no menu.
        for (example, bar) in [
            ("gui_calculator", "View | Edit | Help"),
            ("gui_csv_editor", "File | Edit | View"),
            ("gui_drawing_board", "File | Edit | Tools | Image | Help"),
            ("gui_job_runner", "File | Run | Help"),
            (
                "gui_markdown_editor",
                "File | Edit | Format | Insert | View | Help",
            ),
            ("gui_photo_gallery", "File | View | Go | Help"),
            (
                "gui_sqlite_explorer",
                "File | View | Query | Navigate | Help",
            ),
            ("gui_text_editor", "File | Edit"),
            ("gui_todo_board", "File"),
            ("gui_calendar_planner", "File | Edit | Help"),
            ("gui_spreadsheet", "File | Edit | Help"),
            ("gui_menu_example", "Help | File"),
        ] {
            let ui = captured_scene(example);
            let text = ui.backend().frame().text();
            let menu_row = text.lines().nth(1).unwrap_or_default();
            assert!(
                menu_row
                    .trim_matches(|c| c == '|' || c == ' ')
                    .starts_with(bar),
                "{example}: row 1 must be the menu bar `{bar}`, got `{menu_row}`"
            );
            assert!(
                !menu_row.contains('&'),
                "{example}: mnemonic markers leaked: {menu_row}"
            );
        }
    }

    #[test]
    fn tab_order_capture_keeps_every_row_readable() {
        let ui = captured_scene("gui_taborder");
        let text = ui.backend().frame().text();
        assert!(
            !text.contains("Planegacy"),
            "Plan label overprints Legacy: {text}"
        );
        for expected in [
            "[ ] Legacy renderer (disabled)",
            "Starter",
            "Team",
            "Enterprise",
            "Delete (non-focusable)",
            "Save",
            "Focus next (Tab)",
            "Focus previous",
        ] {
            assert!(text.contains(expected), "missing `{expected}`: {text}");
        }
    }

    #[test]
    fn sqlite_explorer_header_and_sql_chrome_read_in_full() {
        // B-1558: the clipped title used to run into the next label ("DATADB:").
        // The TUI scene now uses a compact header and short query buttons so
        // nothing is cut mid-word on the 80x24 grid.
        let ui = captured_scene("gui_sqlite_explorer");
        let text = ui.backend().frame().text();
        let header = text
            .lines()
            .find(|line| line.to_ascii_lowercase().contains("northwind"))
            .unwrap_or_else(|| panic!("header missing: {text}"));
        assert!(
            header
                .to_ascii_lowercase()
                .contains("northwind outfitters (sample)"),
            "header must name the database in full: {header}"
        );
        assert!(
            !header.contains("DATADB") && !header.contains("D.."),
            "header must not collide mid-word: {header}"
        );
        for needle in [
            "[Run]",
            "[Cancel]",
            "[Clear]",
            "[Join]",
            "[IDs]",
            "[First]",
            "[Prev]",
            "[Next]",
            "[Last]",
            "SQL (read-only):",
        ] {
            assert!(
                text.contains(needle)
                    || text
                        .to_ascii_lowercase()
                        .contains(&needle.to_ascii_lowercase()),
                "missing `{needle}`: {text}"
            );
        }
        // No mid-word button leftovers like the old "CA" / "SAMPL" / "NE".
        for broken in ["[ CA ]", "[CA]", "[Fir…]", "[ SAMPL", "[ NE ]"] {
            assert!(
                !text.contains(broken),
                "truncated button `{broken}`: {text}"
            );
        }

        let er = captured_scene("gui_sqlite_explorer/er-diagram");
        let er_text = er.backend().frame().text();
        assert!(
            er_text.contains("SQL (read-only):")
                || er_text.to_ascii_lowercase().contains("sql (read-only):"),
            "ER view SQL label missing: {er_text}"
        );
        for needle in [
            "[Run]",
            "[Cancel]",
            "[Clear]",
            "[Join]",
            "[IDs]",
            "SQL (read-only):",
        ] {
            assert!(
                er_text.contains(needle)
                    || er_text
                        .to_ascii_lowercase()
                        .contains(&needle.to_ascii_lowercase()),
                "ER view missing `{needle}`: {er_text}"
            );
        }
        #[cfg(feature = "widgets-data")]
        {
            let lower = er_text.to_ascii_lowercase();
            // The narrow ER results grid ellipsizes "Alice" to "Al…".
            assert!(
                lower.contains("alice") || lower.contains("al…") || lower.contains("johnson"),
                "ER view must show at least one result row, not only the column header:\n{er_text}"
            );
        }
        // Page chrome was hidden so the rows could fit; don't regress mid-word clips.
        for broken in ["[ CA ]", "[CA]", "[Fir…]", "[ SAMPL"] {
            assert!(
                !er_text.contains(broken),
                "truncated button `{broken}`: {er_text}"
            );
        }
        assert!(
            !er_text.contains("……"),
            "a grid cell was ellipsized twice:\n{er_text}"
        );
        // A result row must not share a cell-row with the schema pane's
        // long bottom border (a card edge of 16 dashes is fine; the pane
        // rule is much longer and used to run through `3 | …`).
        for line in er_text.lines() {
            let mut run = 0usize;
            let mut max_run = 0usize;
            for ch in line.chars() {
                if ch == '-' {
                    run += 1;
                    max_run = max_run.max(run);
                } else {
                    run = 0;
                }
            }
            if max_run < 24 {
                continue;
            }
            let has_row = line.contains('|')
                && line.chars().any(|c| c.is_ascii_digit())
                && (line.to_ascii_lowercase().contains('…')
                    || line.to_ascii_lowercase().contains("al")
                    || line.to_ascii_lowercase().contains("bo")
                    || line.contains("田"));
            assert!(
                !has_row,
                "result row sits on the schema pane's bottom border:\n{line}\n{er_text}"
            );
        }
    }

    #[test]
    fn example_browser_rule_and_image_stay_quiet() {
        // B-1560: the 3 px rule filled a whole orange cell row and the logo
        // printed its percent-encoded data URI and '/' hatching.
        let ui = captured_scene("gui_example_browser");
        let text = ui.backend().frame().text();
        assert!(!text.contains("%3C"), "data URI leaked: {text}");
        assert!(!text.contains("/ /"), "hatching still drawn: {text}");
        let frame = ui.backend().frame();
        let orange = native_gui_core::Color::rgb(247, 120, 48);
        let full_orange_rows = (0..frame.rows())
            .filter(|row| {
                (0..frame.cols())
                    .filter(|col| frame.cell(*row, *col).is_some_and(|c| c.style.bg == orange))
                    .count()
                    > frame.cols() / 2
            })
            .count();
        assert_eq!(full_orange_rows, 0, "rule painted as a solid bar: {text}");
    }

    #[test]
    fn tab_order_buttons_are_one_row_and_all_visible() {
        // B-1559: 30-32 px buttons took two rows with the label on the top
        // one, so stacked buttons looked uneven and the last was clipped.
        let ui = captured_scene("gui_taborder");
        let text = ui.backend().frame().text();
        for label in [
            "Delete (non-focusable)",
            "Save",
            "Focus next (Tab)",
            "Focus previous",
        ] {
            let rows = text
                .lines()
                .filter(|line| line.contains(label) && line.contains('['))
                .count();
            assert_eq!(rows, 1, "`{label}` must be on exactly one row: {text}");
        }
        assert!(text.contains("Focused: none"), "status row clipped: {text}");
    }

    #[test]
    fn calculator_keypad_rows_use_uniform_key_spacing() {
        let ui = captured_scene("gui_calculator");
        let text = ui.backend().frame().text();
        let row = text
            .lines()
            .find(|line| line.contains("[  4  ]"))
            .unwrap_or_else(|| panic!("keypad row missing: {text}"));
        assert!(
            row.contains("[  4  ] [  5  ] [  6  ] [  ×  ] [  (  ] [  )  ]"),
            "keys must sit at one uniform pitch: {row}"
        );
        // B-1554: every key row, the wide `＝` row and the memory row end
        // on the same column, like the desktop keypad.
        let key_rows: Vec<&str> = text
            .lines()
            .filter(|line| line.trim_start_matches(['|', ' ']).starts_with('['))
            .collect();
        assert_eq!(key_rows.len(), 5, "five key rows expected: {text}");
        assert!(key_rows[4].contains("M+") && key_rows[4].contains("MC"));
        let right_edges: Vec<usize> = key_rows
            .iter()
            .map(|line| {
                line.chars()
                    .collect::<Vec<_>>()
                    .iter()
                    .rposition(|c| *c == ']')
                    .unwrap_or(0)
            })
            .collect();
        assert!(
            right_edges.windows(2).all(|pair| pair[0] == pair[1]),
            "key rows must share one right edge: {text}"
        );
    }

    #[test]
    fn compressed_toolbar_rows_keep_their_buttons() {
        // r7: the Text Editor toolbar row was compressed below its buttons'
        // height and the painter clipped every button away.
        let ui = captured_scene("gui_text_editor");
        let text = ui.backend().frame().text();
        assert!(
            text.lines()
                .any(|line| line.contains("[ New ]") && line.contains("[ Undo ]")),
            "toolbar buttons missing: {text}"
        );
    }

    #[test]
    #[cfg(all(feature = "widgets-range", feature = "widgets-choice"))]
    fn test_b1474_interactive_arrows_home_end_page_navigation() {
        let mut ui = Ui::new(TuiBackend::new_interactive(24, 80));
        let win = ui.create(WidgetKind::Window, Some("Win")).expect("win");
        let slider = ui.create(WidgetKind::Slider, None).expect("slider");
        ui.set_range(slider, 0, 100).expect("range");
        ui.set_step(slider, 5).expect("step");
        ui.set_value(slider, 50).expect("val");

        let combo = ui
            .create(WidgetKind::ComboBox, Some("Apple|Banana|Cherry"))
            .expect("combo");

        // Focus slider
        ui.backend_mut().focused_widget = Some(slider);

        // Arrow Up / Right increments slider
        let ev = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::Up)
            .expect("up");
        assert_eq!(
            ev,
            Some(UiEvent::ValueChanged {
                widget_id: slider,
                value: 45
            })
        );
        let ev2 = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::Right)
            .expect("right");
        assert_eq!(
            ev2,
            Some(UiEvent::ValueChanged {
                widget_id: slider,
                value: 50
            })
        );

        // Home / End
        let ev_home = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::Home)
            .expect("home");
        assert_eq!(
            ev_home,
            Some(UiEvent::ValueChanged {
                widget_id: slider,
                value: 0
            })
        );
        let ev_end = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::End)
            .expect("end");
        assert_eq!(
            ev_end,
            Some(UiEvent::ValueChanged {
                widget_id: slider,
                value: 100
            })
        );

        // Focus combo
        ui.backend_mut().focused_widget = Some(combo);
        let ev_down = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::Down)
            .expect("down");
        assert_eq!(
            ev_down,
            Some(UiEvent::SelectionChanged {
                widget_id: combo,
                selected: Some("Banana".to_string()),
                index: Some(1)
            })
        );
        let ev_end_combo = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::End)
            .expect("end");
        assert_eq!(
            ev_end_combo,
            Some(UiEvent::SelectionChanged {
                widget_id: combo,
                selected: Some("Cherry".to_string()),
                index: Some(2)
            })
        );

        // Escape closes window
        let ev_esc = ui
            .backend_mut()
            .handle_terminal_key(TerminalKey::Escape)
            .expect("esc");
        assert_eq!(ev_esc, Some(UiEvent::WindowClosed { widget_id: win }));
    }

    #[test]
    fn title_bar_uses_light_text_on_the_accent_blue() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Contrast Title"))
            .expect("window");
        ui.show(window).expect("show");
        let backend = ui.backend_mut();
        backend.render();
        let frame = backend.frame();
        let cell = frame.cell(0, 2).expect("title bar cell");
        assert_eq!(
            cell.style.bg,
            Color::rgb(0x2f, 0x81, 0xf7),
            "title bar background"
        );
        let lum = 0.299 * cell.style.fg.r as f32
            + 0.587 * cell.style.fg.g as f32
            + 0.114 * cell.style.fg.b as f32;
        assert!(
            lum > 200.0,
            "title text must be light for contrast, fg={:?}",
            cell.style.fg
        );
    }

    #[cfg(feature = "widgets-text")]
    #[test]
    fn light_chrome_backgrounds_do_not_leave_dark_text_area_stripes() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Editor"))
            .expect("window");
        let root = ui.create(WidgetKind::Container, None).expect("root");
        ui.set_background_color(root, Color::rgb(240, 240, 240))
            .expect("light chrome");
        ui.attach(window, root).expect("attach root");
        let area = ui
            .create(WidgetKind::TextArea, Some("line one\nline two"))
            .expect("area");
        ui.attach(root, area).expect("attach area");
        ui.show(window).expect("show");
        let backend = ui.backend_mut();
        backend.render();
        let text = backend.frame().text();
        assert!(text.contains("line one"), "frame was:\n{text}");
        // Every cell that carries a letter of the first line should share a
        // background with its neighbouring empty text-area cell on the same row
        // (no black-on-light stripes).
        let frame = backend.frame();
        let mut seen = false;
        for row in 0..frame.rows() {
            let line: String = (0..frame.cols())
                .filter_map(|col| frame.cell(row, col).map(|c| c.ch))
                .collect();
            if let Some(start) = line.find("line one") {
                seen = true;
                let letter = frame.cell(row, start).unwrap().style.bg;
                // Look for a space in the same area to the right of the text.
                if let Some(blank) = (start + 8..frame.cols())
                    .map(|col| frame.cell(row, col).unwrap())
                    .find(|c| c.ch == ' ')
                {
                    assert_eq!(
                        letter, blank.style.bg,
                        "text and empty cells on a text-area row must share a fill"
                    );
                }
                break;
            }
        }
        assert!(seen, "did not find 'line one' in the grid:\n{text}");
    }

    #[test]
    fn tray_placeholder_sits_immediately_under_the_window() {
        let mut backend = TuiBackend::default();
        let mut window = WidgetSpec::new(WINDOW, WidgetKind::Window).with_text("Tray window");
        // A short window inside the 80x24 grid; the footer must not drop to
        // the bottom of the grid leaving a gap (B-1564).
        window.size = Some((40 * 8, 8 * 16));
        backend.create_widget(&window).expect("window");
        backend
            .create_tray_icon(&TrayIconSpec::new(TrayIconId(1), "Native GUI"))
            .expect("tray");
        backend.render();
        let text = backend.frame_text();
        let lines: Vec<&str> = text.lines().collect();
        let window_bottom = lines
            .iter()
            .rposition(|line| line.contains('+') || line.contains('-'))
            .expect("window border");
        // After remapping, the last '+' / '-' of the window may be the bottom
        // border; the tray line follows. Find the tray line.
        let tray = lines
            .iter()
            .position(|line| line.contains("Tray icon"))
            .expect("tray line");
        assert!(
            tray <= window_bottom + 2,
            "tray should sit under the window, tray={tray} window_bottom={window_bottom}:\n{text}"
        );
        // And it must not be pushed to the last grid row when the window is short.
        assert!(
            tray < lines.len().saturating_sub(3),
            "tray was parked at the grid bottom:\n{text}"
        );
    }

    #[cfg(feature = "widgets-range")]
    #[test]
    fn progress_bar_created_with_percent_text_renders_that_value() {
        let mut ui = Ui::new(TuiBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Progress"))
            .expect("window");
        let bar = ui.create(WidgetKind::ProgressBar, Some("65")).expect("bar");
        ui.attach(window, bar).expect("attach");
        ui.show(window).expect("show");
        let backend = ui.backend_mut();
        backend.render();
        let text = backend.frame().text();
        assert!(
            text.contains("65%"),
            "progress text '65' must become a 65% bar, frame was:\n{text}"
        );
        assert!(
            !text.contains(" 0%"),
            "progress must not stay at 0%:\n{text}"
        );
    }

    #[cfg(feature = "widgets-canvas")]
    #[test]
    fn sqlite_er_diagram_lists_table_names_on_the_80x24_grid() {
        let ui = captured_scene("gui_sqlite_explorer/er-diagram");
        let text = ui.backend().frame().text();
        for name in [
            "users",
            "categories",
            "orders",
            "products",
            "order_items",
            "tricky",
        ] {
            assert!(
                text.to_ascii_lowercase().contains(name),
                "ER diagram missing table `{name}`:\n{text}"
            );
        }
        // The scaled sketch used to paint overlapping white blocks; a compact
        // card layout (or a contrast-adapted sketch) must stay legible.
        let lower = text.to_ascii_lowercase();
        assert!(
            lower.contains("canvas") || lower.contains("users"),
            "ER canvas was empty:\n{text}"
        );
    }

    #[cfg(feature = "full")]
    #[test]
    fn b1750_picker_slots_avoid_raw_filechooserdialog_and_keep_degraded_contract() {
        for example in ["gui_csv_editor", "gui_log_viewer", "gui_batch_renamer"] {
            let ui = captured_scene(example);
            let text = ui.backend().frame().text();
            assert!(
                !text.to_ascii_lowercase().contains("filechooserdialog -"),
                "{example} exposed truncated FILECHOOSERDIALOG prefix:\n{text}"
            );
            assert!(
                text.to_ascii_lowercase().contains("tui"),
                "{example} picker disclosure must identify the TUI lane:\n{text}"
            );
        }
        let batch = captured_scene("gui_batch_renamer").backend().frame().text();
        assert!(
            batch.contains("[degraded capability placeholder]"),
            "gui_batch_renamer must keep literal contract §8 placeholder badge:\n{batch}"
        );
        let dialog = captured_scene("gui_widget_file_chooser_dialog")
            .backend()
            .frame()
            .text();
        assert!(
            dialog.contains("FileChooserDialog")
                && dialog.contains("unsupported on TUI lane")
                && dialog.contains("[degraded capability placeholder]"),
            "catalog FileChooserDialog placeholder changed unexpectedly:\n{dialog}"
        );
    }

    #[cfg(feature = "full")]
    #[test]
    fn b1750_tray_icon_top_labels_wrap_without_right_edge_clip() {
        let ui = captured_scene("gui_tray_icon");
        let text = ui.backend().frame().text();
        assert!(
            !text.contains('…'),
            "gui_tray_icon clipped text unnecessarily:\n{text}"
        );
        // Rejoin interior frame lines to verify wrapped phrases stay intact across rows.
        let body_words: String = text
            .lines()
            .filter_map(|line| {
                line.strip_prefix('|')
                    .and_then(|rest| rest.strip_suffix('|'))
            })
            .collect::<Vec<_>>()
            .join(" ");
        let body_lower = body_words
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        assert!(
            body_lower.contains("context menu activation")
                && body_lower.contains("(no os notification area)"),
            "top lines did not wrap completely:\n{text}"
        );
        assert!(
            text.contains("Tray icon - unsupported on TUI lane")
                && text.contains("[degraded capability placeholder]"),
            "tray icon placeholder missing:\n{text}"
        );
    }

    #[cfg(feature = "full")]
    #[test]
    fn b1750_todo_board_avoids_stray_25_and_toolbars_render_without_clip() {
        let todo = captured_scene("gui_todo_board").backend().frame().text();
        assert!(
            !todo.contains("25%  25"),
            "stray duplicate '25' remained after ProgressBar in gui_todo_board:\n{todo}"
        );
        assert!(todo.contains("25%"), "ProgressBar 25% missing:\n{todo}");

        let http = captured_scene("gui_http_inspector")
            .backend()
            .frame()
            .text();
        assert!(
            http.to_ascii_lowercase().contains("clear"),
            "Clear button clipped in gui_http_inspector:\n{http}"
        );

        let text_ed = captured_scene("gui_text_editor").backend().frame().text();
        assert!(
            text_ed.contains("[ New ]")
                && text_ed.contains("[ Undo ]")
                && text_ed.contains("[ Paste ]")
                && text_ed.contains("[ Save As")
                && !text_ed.contains("[Save …]"),
            "gui_text_editor toolbar clipped Paste/Save As or lost New/Undo:\n{text_ed}"
        );

        let md = captured_scene("gui_markdown_editor")
            .backend()
            .frame()
            .text();
        assert!(
            md.to_ascii_lowercase().contains("redo") && !md.contains("[RE…"),
            "gui_markdown_editor toolbar clipped Redo:\n{md}"
        );

        let log_v = captured_scene("gui_log_viewer").backend().frame().text();
        assert!(
            log_v.to_ascii_lowercase().contains("reveal") && !log_v.contains("[RE…"),
            "gui_log_viewer toolbar clipped Reveal:\n{log_v}"
        );

        let csv = captured_scene("gui_csv_editor").backend().frame().text();
        assert!(
            csv.contains("(TUI)") && !csv.contains("FIL\n"),
            "gui_csv_editor filter bar clipped trailing picker:\n{csv}"
        );
    }

    #[cfg(feature = "full")]
    #[test]
    fn b1750_file_manager_renders_non_tofu_folder_and_file_glyphs() {
        let ui = captured_scene("gui_file_manager");
        let text = ui.backend().frame().text();
        assert!(text.contains('\u{1F4C1}') && text.contains('\u{1F4C4}'));
        assert_ne!(font::glyph('\u{1F4C1}'), font::glyph('\u{D7FF}'));
        assert_ne!(font::glyph('\u{1F4C4}'), font::glyph('\u{D7FF}'));
    }

    #[test]
    fn set_row_icons_and_font_render_in_tui() {
        let mut ui = Ui::new(TuiBackend::new(14, 60));
        let win = ui.create(WidgetKind::Window, Some("Test")).expect("window");
        let root = ui.create(WidgetKind::Container, None).expect("container");
        let label = ui
            .create(WidgetKind::Label, Some("Bold Font Preview"))
            .expect("label");
        let list = ui.create(WidgetKind::DataList, None).expect("list");
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .expect("dir");
        ui.attach(win, root).expect("attach root");
        ui.attach(root, label).expect("attach label");
        ui.attach(root, list).expect("attach list");

        let mut bold_font = FontDescriptor::new("Helvetica", 18.0);
        bold_font.weight = native_gui_core::FontWeight::Bold;
        ui.set_font(label, Some(&bold_font)).expect("set font");
        ui.set_data_list_items(
            list,
            &[
                "Home".to_owned(),
                "Documents".to_owned(),
                "notes.txt".to_owned(),
            ],
        )
        .expect("items");
        ui.set_row_icons(
            list,
            &[
                Some(IconRole::Home),
                Some(IconRole::Folder),
                Some(IconRole::File),
            ],
        )
        .expect("row icons");

        ui.set_size(win, 480, 224).expect("win size");
        ui.set_size(label, 240, 16).expect("label size");
        ui.set_size(list, 320, 96).expect("list size");
        ui.set_flex_grow(list, 1.0).expect("grow list");
        ui.set_layout_root(win).expect("root");
        ui.show(win).expect("show");
        TuiBackend::constrain_root_layout(&mut ui, win).expect("constrain");
        ui.compute_layout_if_dirty();
        let frame = ui.backend_mut().render();
        let text = frame.text();
        assert!(
            text.contains('\u{1F4C1}'),
            "expected folder glyph in TUI frame: {text}"
        );
        assert!(
            text.contains('\u{1F4C4}'),
            "expected file glyph in TUI frame: {text}"
        );

        let bold_cells = (0..frame.rows())
            .flat_map(|r| (0..frame.cols()).filter_map(move |c| frame.cell(r, c)))
            .filter(|cell| cell.ch == 'B' && cell.style.bold)
            .count();
        assert!(
            bold_cells > 0,
            "expected bold-styled glyph cell for bold label font"
        );

        ui.set_font(label, None).expect("clear font");
        ui.set_row_icons(list, &[]).expect("clear row icons");
        assert!(ui.widget(label).unwrap().font.is_none());
        assert!(ui.widget(list).unwrap().row_icons.is_empty());
    }
}
