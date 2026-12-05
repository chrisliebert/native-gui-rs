#!/usr/bin/env python3
"""Screenshot Gallery & Examples Index Generator for Native GUI.

Maintains:
  - docs/screenshots/manifest.json (comprehensive cross-platform manifest)
  - docs/screenshots/widgets/manifest.json (legacy GTK widget manifest)
  - docs/screenshot-gallery.md (the single screenshot gallery: one
    5-platform visual matrix for every app, demo, and core widget)
  - docs/examples-index.md (text-only runnable-example index tables, generated
    in place between HTML comment markers; this file embeds no screenshots)

Supported platforms:
  - Windows (Win32)
  - macOS (Cocoa)
  - Linux (GTK4)
  - Web (WASM / HTML5 DOM)
  - TUI (headless cell grid)
"""

import argparse
import datetime
import json
import os
import re
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
from title_case_headings import title_case_heading

# Root workspace directory
ROOT_DIR = Path(__file__).resolve().parent.parent
DOCS_DIR = ROOT_DIR / "docs"
SCREENSHOTS_DIR = DOCS_DIR / "screenshots"
EXAMPLES_DIR = (
    (ROOT_DIR / "apps" / "native-gui-examples" / "examples")
    if (ROOT_DIR / "apps" / "native-gui-examples" / "examples").is_dir()
    else (ROOT_DIR / "examples")
)

PLATFORMS = [
    {
        "id": "windows",
        "name": "Windows",
        "backend": "Win32",
        "default_status": "pending",
        "badge": "Win32",
    },
    {
        "id": "macos",
        "name": "macOS",
        "backend": "Cocoa",
        "default_status": "pending",
        "badge": "Cocoa",
    },
    {
        "id": "linux",
        "name": "Linux",
        "backend": "GTK4",
        "default_status": "pending",
        "badge": "GTK4",
    },
    {
        "id": "web",
        "name": "Web",
        "backend": "WASM",
        "default_status": "pending",
        "badge": "Web",
    },
    {
        "id": "tui",
        "name": "TUI",
        "backend": "Cell Grid",
        "default_status": "pending",
        "badge": "TUI",
    },
]

# Fixed inline display width (px) for gallery thumbnails.
# Only width is specified without a fixed height: GitHub strips inline styles
# (such as object-fit: contain), so specifying an explicit height forces the image
# to stretch or squash whenever table column widths adjust or differ from that ratio.
# Setting width alone lets the browser scale height proportionally, preserving each
# screenshot's native aspect ratio.
GALLERY_THUMBNAIL_WIDTH = 260

# Primary native desktop platforms vs web and terminal targets
DESKTOP_PLATFORMS = [p for p in PLATFORMS if p["id"] in ("windows", "macos", "linux")]
WEB_TUI_PLATFORMS = [p for p in PLATFORMS if p["id"] in ("web", "tui")]

# Fixed inline display width (px) for Action Showcase thumbnails.
SHOWCASE_THUMBNAIL_WIDTH = 480

# Generated examples-index tables: marker name -> manifest category.
INDEX_SECTIONS = {
    "app-examples": "application",
    "demo-examples": "demo",
    "widget-examples": "widget",
}

EXAMPLE_METADATA: Dict[str, Dict[str, Any]] = {
    # Application Examples
    "gui_batch_renamer": {
        "title": "Batch Renamer Preview",
        "category": "application",
        "description": "Bounded, non-mutating rename preview with conflict feedback; Apply and recovery remain gated on guarded filesystem operations.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_todo_board": {
        "title": "TODO Board",
        "category": "application",
        "description": "Multi-column Kanban board with task management, persistent state, custom menus, and dynamic layout.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_file_manager": {
        "title": "File Manager",
        "category": "application",
        "description": "Dual-pane desktop file browser with folder navigation tree, path breadcrumbs, file operations, and bookmark bar.",
        "widget_doc": "prds/prd-file-manager.md",
    },
    "gui_text_editor": {
        "title": "Text Editor",
        "category": "application",
        "description": "Native text editor with New/Open/Save flows, dirty document tracking, clipboard integration, and status indicators.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_drawing_board": {
        "title": "Drawing Board",
        "category": "application",
        "description": "Drawing Board raster editor: tool palette, brush size, color swatches, a retained drawing surface with undo/redo, Save/Save As flows, and the unsaved-changes close guard.",
        "widget_doc": "prds/prd-paint-app.md",
    },
    "gui_photo_gallery": {
        "title": "Photo Gallery",
        "category": "application",
        "description": "Keyboard-first photo lighttable: scan a folder into a paged thumbnail grid, filter/search/sort, rate and favorite photos, open a full-area viewer or slideshow, with a live inspector and a versioned local ratings store.",
        "widget_doc": "prds/prd-photo-gallery.md",
    },
    "gui_calculator": {
        "title": "Calculator",
        "category": "application",
        "description": "Arithmetic and scientific calculation engine with button grid layout, memory registers, keyboard input, and transient status display.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_wysiwyg_editor": {
        "title": "WYSIWYG Designer",
        "category": "application",
        "description": "Visual UI designer built directly on Native GUI with canvas hit-testing, drag-and-drop placement, property inspector, and JSON serialization.",
        "widget_doc": "design/wysiwyg-editor-design.md",
    },
    "gui_controls_lab": {
        "title": "Controls Lab",
        "category": "application",
        "description": "Searchable, categorized browser of the shared widget set with a live preview, inspector controls, a reset action, and an event log.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_preferences": {
        "title": "Preferences",
        "category": "application",
        "description": "Tabbed settings dialog with a collapsible advanced section, defaults/reset/revert, per-field validation, dirty tracking, and versioned persistence.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_wizard": {
        "title": "Setup Wizard",
        "category": "application",
        "description": "Composition-only multi-page setup flow with per-page validation, blocked forward navigation, conditional routing that skips billing, and a review page whose commit finishes the wizard.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_example_browser": {
        "title": "Example Browser",
        "category": "application",
        "description": "Branded launcher for every native example: browse by category or search, read each example's description and docs, preview its gallery screenshot, and launch it with one click.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_csv_editor": {
        "title": "CSV Workbench",
        "category": "application",
        "description": "Flagship tabular data workbench with formula evaluation, sort/filter, cell formatting, sliding viewport, and CSV export.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_http_inspector": {
        "title": "HTTP Inspector",
        "category": "application",
        "description": "Network request and response inspector with header viewer, JSON body formatter, and status codes.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_job_runner": {
        "title": "Job Runner",
        "category": "application",
        "description": "Asynchronous background task runner with priority queue, progress bars, cancellation, and job logs.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_log_viewer": {
        "title": "Log Viewer",
        "category": "application",
        "description": "High-throughput streaming log viewer with regex search, level filtering, autoscroll, and time deltas.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_markdown_editor": {
        "title": "Markdown Editor",
        "category": "application",
        "description": "Markdown editor with live preview, syntax formatting commands, accelerator shortcuts, and document statistics.",
        "widget_doc": "examples-index.md#app-style-applications",
    },
    "gui_sqlite_explorer": {
        "title": "SQLite Explorer",
        "category": "application",
        "description": "SQLite database explorer with table navigation, SQL query runner, schema inspector, and pagination.",
        "widget_doc": "examples-index.md#app-style-applications",
    },

    # Demonstrations & Composite Patterns
    "gui_multi_widget": {
        "title": "Multi-Widget Baseline",
        "category": "demo",
        "description": "Composite window demonstrating multiple core controls assembled in one responsive native layout.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_spin_control": {
        "title": "Spin Control Pattern",
        "category": "demo",
        "description": "Composite speed and numeric controller combining checkboxes, sliders, and spin boxes with bidirectional data flow.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_declarative_demo": {
        "title": "Declarative UI Demo",
        "category": "demo",
        "description": "Declarative macro and tree construction syntax showcasing reactive state bindings and clean UI hierarchies.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_event_dispatch": {
        "title": "Event Dispatch & Layout",
        "category": "demo",
        "description": "Demonstration of manual event loop polling, custom event emission, resize notifications, and layout recomputation.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_menu_example": {
        "title": "Native Menus & Shortcuts",
        "category": "demo",
        "description": "Top-level application menu bars, cascading submenus, checkable items, accelerators, and event callbacks.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_gpu_paint": {
        "title": "GPU Paint Surface",
        "category": "demo",
        "description": "GPU rendering canvas embedding native GPU graphics commands (Metal on macOS, Vulkan on Windows/Linux) within a standard native window frame.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_background_tasks": {
        "title": "Background Tasks",
        "category": "demo",
        "description": "Worker-thread jobs reporting typed progress through a `UiProxy`, drained by the UI thread's event loop with cooperative cancellation.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_process_monitor": {
        "title": "Process Monitor",
        "category": "demo",
        "description": "Spawn a child process and stream its stdout/stderr through `UiProxy`: a capped log tail, running/exited/cancelled status lines, and cooperative cancellation that kills and reaps the child.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_taborder": {
        "title": "Tab Order",
        "category": "demo",
        "description": "Focus traversal over a small form: creation-order tabbing that skips disabled widgets, non-focusable kinds, and `set_focusable(false)` overrides.",
        "widget_doc": "reference/widget-reference.md#focus-and-tab-order",
    },
    "gui_keyboard": {
        "title": "Keyboard & IME",
        "category": "demo",
        "description": "Live keyboard/IME event stream: `KeyDown` -> `Char` -> `KeyUp` ordering, `CompositionChanged` preedits, and commits with contract guards.",
        "widget_doc": "reference/widget-reference.md#keyboard-char-ime-and-accelerator-precedence",
    },
    "gui_access": {
        "title": "Accessibility Inspector",
        "category": "demo",
        "description": "Accessible names, portable roles, and live state on real controls, with an inspector readout of the shared model the native accessibility bridges serve.",
        "widget_doc": "reference/widget-reference.md#accessibility-metadata",
    },
    "gui_artprov": {
        "title": "Stock Art Provider",
        "category": "demo",
        "description": "Role-based stock icons resolved per DPI variant (small/large) and theme mode (light/dark), plus the lane's native system-art tier with typed `UnsupportedCapability` gaps.",
        "widget_doc": "reference/widget-reference.md#stock-art-and-icon-provider",
    },
    "gui_calendar_planner": {
        "title": "Calendar Planner",
        "category": "demo",
        "description": "Date-driven appointment planner combining DatePicker and collection controls with persistent local storage.",
        "widget_doc": "reference/widget-reference.md#datepicker",
    },
    "gui_download_manager": {
        "title": "Download Manager",
        "category": "demo",
        "description": "Worker-thread download manager streaming byte and percent progress through `UiProxy` with cancellation and retry flows.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_folder_watcher": {
        "title": "Folder Watcher",
        "category": "demo",
        "description": "Background directory monitor streaming debounced filesystem change events into a live activity log through `UiProxy`.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_socket_chat": {
        "title": "Socket Chat",
        "category": "demo",
        "description": "Event-driven TCP socket chat client streaming incoming messages and outbox queues through `UiProxy` with retained history.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_spreadsheet": {
        "title": "Spreadsheet",
        "category": "demo",
        "description": "Interactive spreadsheet table utilizing DataGrid inline cell editors and attributes with dynamic formula calculation.",
        "widget_doc": "reference/widget-reference.md#datagrid",
    },
    "gui_form_validation": {
        "title": "Form Validation Errors",
        "category": "demo",
        "description": "Active form validation error state displaying invalid field highlights, warning icons, and inline validation banners.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },
    "gui_multi_state_tabs": {
        "title": "Multi-State Tabs",
        "category": "demo",
        "description": "Secondary active tab state displaying advanced diagnostics, memory limits, and nested slider configuration.",
        "widget_doc": "examples-index.md#application-and-api-demonstrations",
    },


    # Core Widgets
    "gui_widget_window": {
        "title": "Window",
        "category": "widget",
        "description": "Top-level native desktop and dialog window frame with title bar, window controls, and lifecycle events.",
        "widget_doc": "reference/widget-reference.md#window",
    },
    "gui_widget_container": {
        "title": "Container",
        "category": "widget",
        "description": "Flexible layout container organizing child controls with automatic spacing and alignment.",
        "widget_doc": "reference/widget-reference.md#container",
    },
    "gui_widget_container_directions": {
        "title": "Container Directions",
        "category": "widget",
        "description": "Demonstration of vertical, horizontal, and nested layout directions for structured composition.",
        "widget_doc": "reference/widget-reference.md#container",
    },
    "gui_widget_container_scroll": {
        "title": "Scrollable Container",
        "category": "widget",
        "description": "Viewport container with automatic horizontal and vertical scrollbars for overflow content.",
        "widget_doc": "reference/widget-reference.md#container",
    },
    "gui_widget_label": {
        "title": "Label",
        "category": "widget",
        "description": "Static text display control supporting typography, truncation, and alignment.",
        "widget_doc": "reference/widget-reference.md#label",
    },
    "gui_widget_link_label": {
        "title": "LinkLabel",
        "category": "widget",
        "description": "Hyperlink-styled interactive label triggering URL opening or custom click events.",
        "widget_doc": "reference/widget-reference.md#linklabel",
    },
    "gui_widget_button": {
        "title": "Button",
        "category": "widget",
        "description": "Standard clickable push button control with active, hover, focused, and disabled states.",
        "widget_doc": "reference/widget-reference.md#button",
    },
    "gui_widget_checkbox": {
        "title": "Checkbox",
        "category": "widget",
        "description": "Two-state boolean toggle checkbox with customizable label and change notifications.",
        "widget_doc": "reference/widget-reference.md#checkbox",
    },
    "gui_widget_radio_button": {
        "title": "RadioButton",
        "category": "widget",
        "description": "Mutually exclusive group selection options with keyboard and focus navigation.",
        "widget_doc": "reference/widget-reference.md#radiobutton",
    },
    "gui_widget_combo_box": {
        "title": "ComboBox",
        "category": "widget",
        "description": "Dropdown selection control presenting a pop-up list of choices.",
        "widget_doc": "reference/widget-reference.md#combobox",
    },
    "gui_widget_slider": {
        "title": "Slider",
        "category": "widget",
        "description": "Continuous or stepped numeric range selector with thumb dragging and keyboard adjustments.",
        "widget_doc": "reference/widget-reference.md#slider",
    },
    "gui_widget_spin_box": {
        "title": "SpinBox",
        "category": "widget",
        "description": "Numeric input box with increment/decrement stepper buttons and range constraints.",
        "widget_doc": "reference/widget-reference.md#spinbox",
    },
    "gui_widget_separator": {
        "title": "Separator",
        "category": "widget",
        "description": "Horizontal or vertical visual dividing rule for structuring grouped UI elements.",
        "widget_doc": "reference/widget-reference.md#separator",
    },
    "gui_widget_group_box": {
        "title": "GroupBox",
        "category": "widget",
        "description": "Titled visual container border grouping logically related controls together.",
        "widget_doc": "reference/widget-reference.md#groupbox",
    },
    "gui_widget_tabs": {
        "title": "Tabs",
        "category": "widget",
        "description": "Multi-page tabbed container switching between distinct content views.",
        "widget_doc": "reference/widget-reference.md#tabs",
    },
    "gui_widget_image": {
        "title": "Image",
        "category": "widget",
        "description": "Raster image display widget supporting PNG, JPEG, and bitmap assets.",
        "widget_doc": "reference/widget-reference.md#image",
    },
    "gui_widget_date_picker": {
        "title": "DatePicker",
        "category": "widget",
        "description": "Native calendar and date selection control adhering to host OS date conventions.",
        "widget_doc": "reference/widget-reference.md#datepicker",
    },
    "gui_widget_list_view": {
        "title": "ListView",
        "category": "widget",
        "description": "Selectable single-column or multi-column item list with keyboard navigation and index selection.",
        "widget_doc": "reference/widget-reference.md#listview",
    },
    "gui_widget_tree_view": {
        "title": "TreeView",
        "category": "widget",
        "description": "Hierarchical tree structure with expandable nodes, nested levels, and selection tracking.",
        "widget_doc": "reference/widget-reference.md#treeview",
    },
    "gui_widget_split_pane": {
        "title": "SplitPane",
        "category": "widget",
        "description": "Adjustable split layout container with draggable divider bar between adjacent views.",
        "widget_doc": "reference/widget-reference.md#splitpane",
    },
    "gui_widget_multi_select": {
        "title": "Multi Select",
        "category": "widget",
        "description": "Multiple-item selection list control supporting multi-index selections and selection change events.",
        "widget_doc": "reference/widget-reference.md#multiselect",
    },
    "gui_widget_progress_bar": {
        "title": "ProgressBar",
        "category": "widget",
        "description": "Determinate or indeterminate progress indicator representing task completion.",
        "widget_doc": "reference/widget-reference.md#progressbar",
    },
    "gui_widget_rich_text": {
        "title": "RichText",
        "category": "widget",
        "description": "Editable styled document with bold, italic, underline, links and highlights, plus a format toolbar that styles the selection.",
        "widget_doc": "reference/widget-reference.md#richtext",
    },
    "gui_widget_canvas": {
        "title": "Canvas",
        "category": "widget",
        "description": "Retained drawing surface with shapes, lines and text; clicking drops a marker through pointer events.",
        "widget_doc": "reference/widget-reference.md#canvas",
    },
    "gui_widget_data_list": {
        "title": "DataList",
        "category": "widget",
        "description": "Structured item list for large item counts, with filtering.",
        "widget_doc": "reference/widget-reference.md#datalist",
    },
    "gui_widget_data_grid": {
        "title": "DataGrid",
        "category": "widget",
        "description": "Multi-column tabular grid with column sorting, cell rendering, and selection models.",
        "widget_doc": "reference/widget-reference.md#datagrid",
    },
    "gui_widget_property_grid": {
        "title": "PropertyGrid",
        "category": "widget",
        "description": "Inspector-style name/value grid with categories, typed native editors, validation, and categorized or flat views.",
        "widget_doc": "reference/widget-reference.md#propertygrid",
    },
    "gui_widget_styled_text": {
        "title": "StyledText",
        "category": "widget",
        "description": "Code editor with built-in lexers, line markers, range indicators, find, and grouped undo/redo.",
        "widget_doc": "reference/widget-reference.md#styledtext",
    },
    "gui_widget_webview": {
        "title": "WebView",
        "category": "widget",
        "description": "Embedded system browser engine with navigation policy, history, script evaluation, and a message bridge (opt-in `webview` feature).",
        "widget_doc": "reference/widget-reference.md#webview",
    },
    "gui_widget_toolbar": {
        "title": "Toolbar",
        "category": "widget",
        "description": "Portable tool strip with separators, checkable and exclusive radio tools, drop-down menus, display modes, and programmatic tool state.",
        "widget_doc": "reference/widget-reference.md#toolbar",
    },
    "gui_widget_text_input": {
        "title": "TextInput",
        "category": "widget",
        "description": "Single-line editable text field with placeholder, selection, and change hooks.",
        "widget_doc": "reference/widget-reference.md#textinput",
    },
    "gui_widget_text_area": {
        "title": "TextArea",
        "category": "widget",
        "description": "Multiline scrollable text editor supporting word wrapping and cursor navigation.",
        "widget_doc": "reference/widget-reference.md#textarea",
    },
    "gui_widget_alert_dialog": {
        "title": "AlertDialog",
        "category": "widget",
        "description": "Modal message alert dialog for Information, Warning, Error, and Confirmation prompts.",
        "widget_doc": "reference/widget-reference.md#alertdialog",
    },
    "gui_widget_file_chooser_dialog": {
        "title": "FileChooserDialog",
        "category": "widget",
        "description": "Native file open/save dialog integrating with OS file system pickers.",
        "widget_doc": "reference/widget-reference.md#filechooserdialog",
    },
    "gui_dialog_confirm": {
        "title": "ConfirmationDialog",
        "category": "widget",
        "description": "Modal confirmation prompt for unsaved changes with Save, Don't Save, and Cancel options.",
        "widget_doc": "reference/widget-reference.md#alertdialog",
    },
    "gui_widget_calendar": {
        "title": "Calendar",
        "category": "widget",
        "description": "Calendar date selection widget with month/year navigation and date range selection.",
        "widget_doc": "reference/widget-reference.md#calendar",
    },
    "gui_widget_color_dialog": {
        "title": "ColorDialog",
        "category": "widget",
        "description": "Native OS color picker dialog with custom palette, RGB channels, and live preview swatch.",
        "widget_doc": "reference/widget-reference.md#colordialog",
    },
    "gui_widget_font_dialog": {
        "title": "FontDialog",
        "category": "widget",
        "description": "Native OS font selection dialog with font family list, size slider, style effects, and sample text.",
        "widget_doc": "reference/widget-reference.md#fontdialog",
    },
    "gui_widget_background_colors": {
        "title": "Background Colors",
        "category": "widget",
        "description": "Dynamic background color customization and container color theming.",
        "widget_doc": "reference/widget-reference.md#container",
    },
    "gui_widget_theme": {
        "title": "Theme",
        "category": "widget",
        "description": "Resolved theme tokens applied to native controls: dark/light mode switching, typography, and per-widget overrides.",
        "widget_doc": "reference/widget-reference.md#theme-tokens",
    },
    "gui_widget_vulkan_canvas": {
        "title": "VulkanCanvas",
        "category": "widget",
        "description": "Embedded Vulkan rendering target inside the native widget tree.",
        "widget_doc": "reference/widget-reference.md#vulkancanvas",
    },
    "gui_widget_metal_canvas": {
        "title": "MetalCanvas",
        "category": "widget",
        "description": "Embedded Apple Metal rendering target inside the native macOS widget tree.",
        "widget_doc": "reference/widget-reference.md#metalcanvas",
    },
}

def discover_examples() -> List[str]:
    """Find all gui_*.rs files in examples/."""
    if not EXAMPLES_DIR.is_dir():
        return list(EXAMPLE_METADATA.keys())

    examples = []
    for p in EXAMPLES_DIR.glob("gui_*.rs"):
        examples.append(p.stem)
    return sorted(examples)


def find_screenshot(platform_id: str, example_id: str, category: str) -> Optional[Tuple[str, Path]]:
    """Look for an existing screenshot on disk for a given platform and example.

    Returns relative doc link path and absolute Path if found.
    """
    subfolder = "apps" if category == "application" else ("demos" if category == "demo" else "widgets")
    
    candidates = [
        SCREENSHOTS_DIR / platform_id / subfolder / f"{example_id}.png",
        SCREENSHOTS_DIR / platform_id / "widgets" / f"{example_id}.png",
        SCREENSHOTS_DIR / platform_id / "apps" / f"{example_id}.png",
        SCREENSHOTS_DIR / platform_id / f"{example_id}.png",
    ]

    for candidate in candidates:
        if candidate.is_file() and candidate.stat().st_size > 100:
            rel_to_docs = candidate.relative_to(DOCS_DIR).as_posix()
            return rel_to_docs, candidate

    return None


def build_manifest_data(examples: List[str]) -> Dict[str, Any]:
    """Construct full cross-platform screenshot manifest data structure."""
    entries = []
    platform_stats = {p["id"]: {"captured": 0, "total": len(examples)} for p in PLATFORMS}

    for ex_id in examples:
        meta = EXAMPLE_METADATA.get(ex_id, {
            "title": ex_id.replace("gui_widget_", "").replace("gui_", "").replace("_", " ").title(),
            "category": "widget" if ex_id.startswith("gui_widget_") else ("application" if "notepad" in ex_id or "textpad" in ex_id or "sketchpad" in ex_id or "calculator" in ex_id or "file_manager" in ex_id or "todo" in ex_id or "wysiwyg" in ex_id else "demo"),
            "description": "Example demonstration.",
            "widget_doc": "reference/widget-reference.md",
        })

        platform_records = {}
        for p in PLATFORMS:
            pid = p["id"]
            found = find_screenshot(pid, ex_id, meta["category"])
            if found:
                rel_path, abs_path = found
                platform_records[pid] = {
                    "status": "captured",
                    "path": rel_path,
                    "size_bytes": abs_path.stat().st_size,
                }
                platform_stats[pid]["captured"] += 1
            elif pid == "macos" and ex_id == "gui_widget_vulkan_canvas":
                platform_records[pid] = {
                    "status": "unsupported",
                    "path": None,
                    "size_bytes": 0,
                }
            elif pid in ("windows", "linux") and ex_id == "gui_widget_metal_canvas":
                platform_records[pid] = {
                    "status": "unsupported",
                    "path": None,
                    "size_bytes": 0,
                }
            elif pid in ("web", "tui") and ex_id == "gui_widget_webview":
                platform_records[pid] = {
                    "status": "unsupported",
                    "path": None,
                    "size_bytes": 0,
                }
            elif pid == "web" and ex_id in ("gui_widget_vulkan_canvas", "gui_widget_metal_canvas"):
                platform_records[pid] = {
                    "status": "unsupported",
                    "path": None,
                    "size_bytes": 0,
                }
            else:
                platform_records[pid] = {
                    "status": p["default_status"],
                    "path": None,
                    "size_bytes": 0,
                }

        entries.append({
            "id": ex_id,
            "title": meta["title"],
            "category": meta["category"],
            "description": meta["description"],
            "widget_doc": meta.get("widget_doc", "reference/widget-reference.md"),
            "platforms": platform_records,
        })

    return {
        "version": "1.0",
        "last_updated": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "platforms": PLATFORMS,
        "summary": platform_stats,
        "entries": entries,
    }


def format_matrix_cell(
    platform_rec: Dict[str, Any],
    platform_meta: Dict[str, Any],
    title: str,
    thumbnail_width: int = GALLERY_THUMBNAIL_WIDTH,
) -> str:
    """Format markdown table cell for a platform column.

    Each backend's native window autosizes differently (Cocoa Retina capture is
    roughly 2x a GTK capture; Win32 sits in between depending on host DPI), so
    plain ``![]()`` markdown renders columns at wildly different sizes side by
    side. Only a ``width`` attribute is set: GitHub strips inline ``style``, so
    a fixed ``height`` would stretch or squash each capture. With width alone the
    browser scales the height to keep each screenshot's own aspect ratio, and
    the thumbnail still links to the full-resolution capture.
    """
    status = platform_rec.get("status")
    path = platform_rec.get("path")
    if status == "captured" and path:
        alt = f"{title} {platform_meta['name']}"
        return (
            f'[<img src="{path}" alt="{alt}" width="{thumbnail_width}">]({path})'
        )
    elif status == "unsupported":
        return f"*Unsupported ({platform_meta['badge']})*"
    elif status == "in-development":
        return f"*Pending Capture ({platform_meta['badge']})*"
    elif status == "planned":
        return f"*Planned ({platform_meta['badge']})*"
    else:
        return f"*Pending Capture ({platform_meta['badge']})*"


def generate_matrix_markdown(
    manifest: Dict[str, Any],
    thumbnail_width: int = GALLERY_THUMBNAIL_WIDTH,
) -> str:
    """Generate the single Screenshot Gallery Markdown document."""
    lines = []
    lines.append("# Screenshot Gallery")
    lines.append("")
    lines.append("The single screenshot gallery for `native-gui`: one visual comparison matrix covering")
    lines.append("every application, demonstration, and core widget across the Windows, macOS, Linux, Web,")
    lines.append("and TUI lanes — captured where evidence exists across native, web, and terminal platforms.")
    lines.append("Runnable-example details live in the [Examples Index](examples-index.md); CI status and")
    lines.append("capture procedures live in the [Testing Matrix](quality/testing-matrix.md).")
    lines.append("")
    lines.append("> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`.")
    lines.append("")
    lines.append("Platform backends across native desktop, web, and terminal:")
    lines.append("- **Windows**: Native Win32 Controls (`windows-backend`)")
    lines.append("- **macOS**: Native Cocoa AppKit (`cocoa-backend`)")
    lines.append("- **Linux**: GTK4 (`gtk-backend`, reference implementation)")
    lines.append("- **Web**: WebAssembly / HTML5 DOM (`native-gui-web`)")
    lines.append("- **TUI**: Cell-grid terminal substrate (`native-gui-tui`)")
    lines.append("")
    lines.append("### How to Read This Gallery")
    lines.append("")
    lines.append("- A linked thumbnail means the capture is committed under `docs/screenshots/<platform>/`.")
    lines.append("- *Pending Capture (lane)* means the example exists but that lane has no committed image yet.")
    lines.append("- *Unsupported (lane)* means the widget is not available on that lane, so there is nothing to")
    lines.append("  capture: `MetalCanvas` is macOS-only, `VulkanCanvas` runs on Win32 and GTK4, and `WebView` has")
    lines.append("  no Web or TUI implementation.")
    lines.append("- Widget rows link to `widget-reference.md` sections; that reference reuses these captures")
    lines.append("  as cross-lane inline previews. This gallery remains the complete generated capture inventory.")
    lines.append(f"- Thumbnails share one display width ({thumbnail_width}px) and keep each screenshot's own aspect ratio, whatever")
    lines.append("  each platform's native capture resolution (Cocoa Retina captures are roughly 2x GTK's); click a thumbnail for full resolution.")
    lines.append("- Hover over an example title to view its full description, or click the title to view its documentation.")
    lines.append("- Each section separates the Primary Desktop Matrix (Win32 / Cocoa / GTK4) from Web & Terminal targets to maximize image width and readability.")
    lines.append("- Per-action screenshots (one capture per menu command or button, on rich sample data) live in")
    lines.append("  the [Action Showcase](showcase/README.md).")
    lines.append("")

    # Summary table
    lines.append("## Platform Coverage Overview")
    lines.append("")
    lines.append("| Platform | Target Backend | Status | Screenshots Captured | Completion |")
    lines.append("|---|---|---|---|---|")
    total_entries = len(manifest["entries"])
    for p in manifest["platforms"]:
        pid = p["id"]
        stats = manifest["summary"][pid]
        captured = stats["captured"]
        pct = (captured / total_entries * 100.0) if total_entries > 0 else 0.0
        if pid == "linux":
            status_label = "Live Reference"
        elif pid == "windows":
            status_label = "Live Desktop"
        elif pid == "macos":
            status_label = "Live Desktop"
        elif pid == "web":
            status_label = "Live Web"
        elif pid == "tui":
            status_label = "Live Terminal"
        else:
            status_label = "Live"
        lines.append(f"| **{p['name']}** | {p['backend']} | {status_label} | {captured} / {total_entries} | {pct:.1f}% |")
    lines.append("")

    # Helper function for rendering a subtable
    def render_subtable(
        platform_group: List[Dict[str, Any]],
        cat_entries: List[Dict[str, Any]],
    ) -> List[str]:
        t_lines = []
        col_headers = ["Example"] + [
            f"{p['name']} ({p['backend']})" for p in platform_group
        ]
        t_lines.append("| " + " | ".join(col_headers) + " |")
        t_lines.append("|---|" + ":---:|" * len(platform_group))

        for e in cat_entries:
            escaped_desc = e["description"].replace('"', '&quot;')
            doc_link = f"[{e['title']}]({e['widget_doc']} \"{escaped_desc}\")<br/>`{e['id']}`"
            row = [doc_link]
            for p in platform_group:
                pid = p["id"]
                p_cell = format_matrix_cell(
                    e["platforms"][pid], p, e["title"], thumbnail_width=thumbnail_width
                )
                row.append(p_cell)
            t_lines.append("| " + " | ".join(row) + " |")
        return t_lines

    def render_section(title: str, category_name: str, desc: str):
        lines.append(f"## {title}")
        lines.append("")
        lines.append(desc)
        lines.append("")
        cat_entries = [e for e in manifest["entries"] if e["category"] == category_name]

        lines.append("### Primary Desktop Matrix (Win32 · Cocoa · GTK4)")
        lines.append("")
        lines.extend(render_subtable(DESKTOP_PLATFORMS, cat_entries))
        lines.append("")

        lines.append("### Web & Terminal Matrix (WebAssembly · Headless Cell Grid)")
        lines.append("")
        lines.extend(render_subtable(WEB_TUI_PLATFORMS, cat_entries))
        lines.append("")

    # Applications
    render_section(
        "Application Examples Matrix",
        "application",
        "Full-fledged native desktop applications built on top of `native-gui`, exercising complex multi-widget state, menus, dialogs, and event flows."
    )

    # Demonstrations & Composite Patterns
    render_section(
        "Demonstrations & Composite Patterns Matrix",
        "demo",
        "Targeted demonstration applications showcasing architectural capabilities such as declarative trees, event dispatching, menus, and custom renderers."
    )

    # Core Widgets
    render_section(
        "Core Widget Matrix",
        "widget",
        "Isolated visual tests for each primitive `WidgetKind` control supported by the shared cross-platform API."
    )

    # Capture and maintenance guide
    lines.append("## Automated Screenshot Capture & Maintenance")
    lines.append("")
    lines.append("### Capture Commands by Platform")
    lines.append("")
    lines.append("#### Windows (Win32)")
    lines.append("To capture screenshots for Windows examples on a Windows host:")
    lines.append("```powershell")
    lines.append("# Capture all widgets and applications with auto-cropping:")
    lines.append("powershell -ExecutionPolicy Bypass -File .\\scripts\\capture_windows_screenshots.ps1")
    lines.append("")
    lines.append("# Or capture a specific category/example:")
    lines.append("powershell -ExecutionPolicy Bypass -File .\\scripts\\capture_windows_screenshots.ps1 -Category Apps")
    lines.append("powershell -ExecutionPolicy Bypass -File .\\scripts\\capture_windows_screenshots.ps1 -Example gui_todo_board")
    lines.append("```")
    lines.append("")
    lines.append("#### Linux (GTK4)")
    lines.append("To capture screenshots using headless Xvfb on Linux or in CI:")
    lines.append("```bash")
    lines.append("./scripts/capture_gui_widget_screenshots.sh")
    lines.append("# Or capture full suite:")
    lines.append("./scripts/capture_linux_screenshots.sh")
    lines.append("```")
    lines.append("")
    lines.append("#### macOS (Cocoa)")
    lines.append("When developing on macOS:")
    lines.append("```bash")
    lines.append("./scripts/capture_macos_screenshots.sh")
    lines.append("```")
    lines.append("")
    lines.append("#### Web (WASM)")
    lines.append("To capture screenshots using headless browser for Web:")
    lines.append("```bash")
    lines.append("./scripts/capture_web_screenshots.sh")
    lines.append("```")
    lines.append("")
    lines.append("#### TUI (Cell Grid)")
    lines.append("To capture headless PNGs rasterized from the cell-grid frame buffer:")
    lines.append("```bash")
    lines.append("./scripts/capture_tui_screenshots.sh")
    lines.append("```")
    lines.append("")
    lines.append("### Updating the Matrix Gallery and Manifest")
    lines.append("Whenever new screenshots are captured or new examples are added, update the manifest and gallery with:")
    lines.append("```bash")
    lines.append("python3 scripts/update_screenshot_gallery.py")
    lines.append("```")
    lines.append("")
    lines.append("To verify all references and check for broken links in CI:")
    lines.append("```bash")
    lines.append("python3 scripts/update_screenshot_gallery.py --verify")
    lines.append("```")
    lines.append("")
    lines.append("---")
    lines.append(f"*Generated automatically by `scripts/update_screenshot_gallery.py` on {manifest['last_updated']} UTC.*")

    return "\n".join(lines) + "\n"


def mock_twin_for(example_id: str) -> Optional[str]:
    """Return the headless Mock twin example for a gui_* example, if present."""
    if not example_id.startswith("gui_"):
        return None
    twin = "mock_" + example_id[len("gui_"):]
    if (EXAMPLES_DIR / f"{twin}.rs").is_file():
        return twin
    return None


def generate_gallery_section(manifest: Dict[str, Any], section: str) -> str:
    """Render one text-only examples-index table (header + rows, without markers).

    The examples index intentionally carries no screenshots or descriptions:
    the screenshot gallery owns all visuals, and these tables own the runnable
    example names, their headless twins, and links to the source files.
    """
    category = INDEX_SECTIONS[section]
    if category == "application":
        lines = ["| Application | Native example | Headless twin |", "|---|---|---|"]
    else:
        lines = ["| Example | Headless twin |", "|---|---|"]

    for entry in manifest["entries"]:
        if entry["category"] != category:
            continue
        ex_id = entry["id"]
        twin = mock_twin_for(ex_id)
        label = entry["title"] if category == "application" else f"`{ex_id}`"
        # Links are emitted into docs/examples-index.md, so the relative depth
        # is ../apps/native-gui-examples/examples/... . The root `examples/` is an
        # untracked junction, so emitting a root-relative link would break on a
        # clean clone.
        source = f"[{label}](../apps/native-gui-examples/examples/{ex_id}.rs)"
        if category == "application":
            row = [source, f"`{ex_id}`", f"`{twin}`" if twin else "—"]
        else:
            row = [source, f"`{twin}`" if twin else "—"]
        lines.append("| " + " | ".join(row) + " |")

    return "\n".join(lines)


def generate_examples_index_sections(manifest: Dict[str, Any]) -> Dict[str, str]:
    """Render every generated examples-index table keyed by marker name."""
    return {name: generate_gallery_section(manifest, name) for name in INDEX_SECTIONS}


def apply_generated_sections(text: str, sections: Dict[str, str]) -> Tuple[str, List[str]]:
    """Replace marker-delimited tables; return the updated text and missing markers."""
    missing = []
    for name, content in sections.items():
        pattern = re.compile(
            rf"<!-- BEGIN GENERATED:{re.escape(name)} -->\n.*?<!-- END GENERATED:{re.escape(name)} -->",
            re.DOTALL,
        )
        if not pattern.search(text):
            missing.append(name)
            continue
        replacement = f"<!-- BEGIN GENERATED:{name} -->\n{content}\n<!-- END GENERATED:{name} -->"
        text = pattern.sub(lambda _match: replacement, text, count=1)
    return text, missing


def generate_legacy_widget_manifest(manifest: Dict[str, Any]) -> Dict[str, Any]:
    """Generate the legacy manifest format expected by scripts/verify_screenshot_manifest.sh."""
    features = []
    for entry in manifest["entries"]:
        if entry["id"].startswith("gui_widget_"):
            linux_rec = entry["platforms"].get("linux", {})
            status = linux_rec.get("status", "pending")
            path = linux_rec.get("path")
            features.append({
                "feature": entry["id"],
                "screenshot": path if path else f"screenshots/linux/widgets/{entry['id']}.png",
                "status": "captured" if (status == "captured" and path) else "pending",
            })
    return {"features": features}


SHOWCASE_CATALOG = SCREENSHOTS_DIR / "showcase.json"
SHOWCASE_DIR = DOCS_DIR / "showcase"
GENERATED_NOTE = (
    "> **Generated file — never hand-edit.** Regenerate with "
    "`python scripts/update_screenshot_gallery.py`; the action list comes from "
    "`docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync."
)


def load_showcase_catalog() -> Optional[Dict[str, Any]]:
    """Load the action catalog, or None when no tours exist yet."""
    if not SHOWCASE_CATALOG.is_file():
        return None
    return json.loads(SHOWCASE_CATALOG.read_text(encoding="utf-8"))


def showcase_shot(platform_id: str, app: str, step: str) -> Path:
    return SCREENSHOTS_DIR / platform_id / "showcase" / app / f"{step}.png"


SHOWCASE_PLATFORMS = [p for p in PLATFORMS if p["id"] in ("windows", "macos", "linux")]


def generate_showcase_pages(catalog: Dict[str, Any]) -> Dict[Path, str]:
    """Render docs/showcase/README.md plus one page per app: every documented
    action with its per-platform screenshot (or an explicit pending marker)."""
    pages: Dict[Path, str] = {}
    index = [
        "# Action Showcase",
        "",
        "Every user-facing action of the showcased example apps, each with its own screenshot",
        "taken on rich sample data. A capture is the app's window right after that single action",
        "ran, so each image documents exactly one result.",
        "",
        GENERATED_NOTE,
        "",
        "How it works: each app declares a *tour* (`apps/native-gui-examples/examples/common/showcase_<app>.rs`),",
        "an ordered list of steps that dispatch the same `UiEvent`s a user would. The headless suite",
        "replays every step on Mock, checks its expected result, and fails when a menu item or button",
        "has no step. Native lanes replay one step per launch (`NATIVE_GUI_SHOWCASE_STEP=<id>`) and capture it:",
        "`bash scripts/capture_macos_screenshots.sh --showcase`.",
        "",
        "| App | Actions | Captured (macOS / Linux / Windows) |",
        "|---|---|---|",
    ]
    for app in catalog["apps"]:
        app_id = app["app"]
        steps = app["steps"]
        counts = []
        for pid in ("macos", "linux", "windows"):
            counts.append(str(sum(1 for st in steps if showcase_shot(pid, app_id, st["id"]).is_file())))
        index.append(f"| [{app['title']}]({app_id}.md) | {len(steps)} | {' / '.join(counts)} |")

        page = [
            f"# {title_case_heading(app['title'])} — Action Showcase",
            "",
            GENERATED_NOTE,
            "",
            f"Example: [`{app_id}`](../../apps/native-gui-examples/examples/{app_id}.rs). "
            f"Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example {app_id}`.",
            "",
            f"**Sample data.** {app['sample_data']}",
            "",
            "## Actions",
            "",
        ]
        for st in steps:
            page.append(f"- [{title_case_heading(st['title'])}](#{st['id']}) — *{st['trigger']}*")
        page.append("")
        for st in steps:
            page.append(f'<a id="{st["id"]}"></a>')
            page.append("")
            page.append(f"## {title_case_heading(st['title'])}")
            page.append("")
            page.append(f"**Trigger:** {st['trigger']} · **Step id:** `{st['id']}`")
            page.append("")
            page.append(st["description"])
            page.append("")
            cells = []
            for p in SHOWCASE_PLATFORMS:
                pid = p["id"]
                shot = showcase_shot(pid, app_id, st["id"])
                if shot.is_file():
                    rel = f"../screenshots/{pid}/showcase/{app_id}/{st['id']}.png"
                    cells.append(f'<a href="{rel}"><img src="{rel}" width="{SHOWCASE_THUMBNAIL_WIDTH}" alt="{app["title"]}: {st["title"]} ({p["name"]})"></a>')
                else:
                    cells.append(f"*Pending capture ({p['badge']})*")
            page.append("| " + " | ".join(p["name"] for p in SHOWCASE_PLATFORMS) + " |")
            page.append("|" + "---|" * len(SHOWCASE_PLATFORMS))
            page.append("| " + " | ".join(cells) + " |")
            page.append("")
        pages[SHOWCASE_DIR / f"{app_id}.md"] = "\n".join(page)
    index.append("")
    pages[SHOWCASE_DIR / "README.md"] = "\n".join(index)
    return pages


def verify_showcase(catalog: Optional[Dict[str, Any]]) -> List[str]:
    """Generated showcase pages must be current; captures must be real PNGs;
    no capture may exist for a step the catalog does not declare."""
    errors: List[str] = []
    if catalog is None:
        return errors
    for path, expected in generate_showcase_pages(catalog).items():
        if not path.is_file():
            errors.append(f"Showcase page missing: {path.relative_to(ROOT_DIR)}")
        elif path.read_text(encoding="utf-8") != expected:
            errors.append(f"Showcase page stale: {path.relative_to(ROOT_DIR)} (re-run the generator)")
    declared = {(a["app"], st["id"]) for a in catalog["apps"] for st in a["steps"]}
    for p in PLATFORMS:
        root = SCREENSHOTS_DIR / p["id"] / "showcase"
        for png in sorted(root.glob("*/*.png")) if root.is_dir() else []:
            if (png.parent.name, png.stem) not in declared:
                errors.append(f"Orphan showcase capture (no such step): {png.relative_to(ROOT_DIR)}")
            elif png.stat().st_size < 100:
                errors.append(f"Showcase capture too small / corrupted: {png.relative_to(ROOT_DIR)}")
    return errors


def verify_gallery_and_manifest(
    manifest: Dict[str, Any],
    gallery_md_path: Path,
    examples_index_md_path: Optional[Path] = None,
) -> List[str]:
    """Verify that all referenced screenshots exist on disk and meet size criteria."""
    errors = []
    for entry in manifest["entries"]:
        ex_id = entry["id"]
        for p in manifest["platforms"]:
            pid = p["id"]
            p_rec = entry["platforms"].get(pid, {})
            if p_rec.get("status") == "captured":
                rel_path = p_rec.get("path")
                if not rel_path:
                    errors.append(f"Entry {ex_id} on {pid} marked captured but has no path")
                    continue
                abs_path = DOCS_DIR / rel_path
                if not abs_path.is_file():
                    errors.append(f"Screenshot file missing on disk: {abs_path}")
                elif abs_path.stat().st_size < 100:
                    errors.append(f"Screenshot file too small / corrupted: {abs_path}")

    if not gallery_md_path.is_file():
        errors.append(f"Gallery markdown file missing: {gallery_md_path}")
    else:
        gallery_text = gallery_md_path.read_text(encoding="utf-8")
        # Invariant: GitHub's markdown renderer strips inline styles and compresses
        # table columns on narrower screens or open sidebars. An explicit 'height'
        # attribute or inline 'style' causes severe aspect ratio squishing/stretching.
        # Gallery thumbnails must specify 'width' only so the browser scales height
        # proportionally based on intrinsic image dimensions.
        bad_height_tags = re.findall(
            r"<img\s+[^>]*?\bheight\s*=[^>]*?>", gallery_text, flags=re.IGNORECASE
        )
        if bad_height_tags:
            errors.append(
                f"Gallery markdown contains {len(bad_height_tags)} <img> tag(s) with 'height' attribute "
                f"(e.g. {bad_height_tags[0]!r}); thumbnails must omit height to preserve aspect ratios on GitHub"
            )
        bad_style_tags = re.findall(
            r"<img\s+[^>]*?\bstyle\s*=[^>]*?>", gallery_text, flags=re.IGNORECASE
        )
        if bad_style_tags:
            errors.append(
                f"Gallery markdown contains {len(bad_style_tags)} <img> tag(s) with inline 'style' attribute "
                f"(e.g. {bad_style_tags[0]!r}); GitHub strips inline styles so thumbnails must not use style"
            )

    if examples_index_md_path is not None:
        if not examples_index_md_path.is_file():
            errors.append(f"Examples index markdown file missing: {examples_index_md_path}")
        else:
            text = examples_index_md_path.read_text(encoding="utf-8")
            for name in INDEX_SECTIONS:
                if (
                    f"<!-- BEGIN GENERATED:{name} -->" not in text
                    or f"<!-- END GENERATED:{name} -->" not in text
                ):
                    errors.append(f"Examples index is missing the generated '{name}' section markers")
            # The examples index is text-only: the screenshot gallery owns visuals.
            for rel_path in re.findall(r"\]\((screenshots/[^)\s]+\.(?:png|jpe?g))\)", text):
                errors.append(
                    f"Examples index must not embed screenshots (found {rel_path}); "
                    "the screenshot gallery owns all visuals"
                )
            # Screenshot-gallery rows link back to these anchor headings.
            for heading in ("## App-Style Applications", "## Application and API Demonstrations"):
                if heading not in text:
                    errors.append(f"Examples index is missing the heading '{heading}'")
            # Every generated source link must resolve, and the file must carry
            # at least one link per linkable manifest entry. Without this floor
            # a future emission regression that produced an index with zero (or
            # too few) source links would verify vacuously - the exact defect
            # class fixed.
            expected_source_links = sum(
                1
                for entry in manifest["entries"]
                if entry.get("category") in INDEX_SECTIONS.values()
            )
            resolved_source_links = 0
            for rel_path in re.findall(r"\]\((\.\./apps/(?:native-gui|native-gui)-examples/examples/[^)\s]+\.rs)\)", text):
                resolved_source_links += 1
                if not (examples_index_md_path.parent / rel_path).resolve().is_file():
                    errors.append(f"Examples index references a missing example: {rel_path}")
            if expected_source_links == 0:
                errors.append(
                    "Examples index vacuity floor: the manifest declares no linkable "
                    "entries, so the generated source-link check can never fail"
                )
            elif resolved_source_links < expected_source_links:
                errors.append(
                    f"Examples index resolved {resolved_source_links} example source "
                    f"link(s); expected at least {expected_source_links} "
                    "(one per generated example row)"
                )

    return errors


def main():
    parser = argparse.ArgumentParser(description="Generate/Update the Screenshot Gallery, Examples Index & Manifests")
    parser.add_argument("--verify", action="store_true", help="Verify existing manifest & gallery integrity")
    parser.add_argument("--stats", action="store_true", help="Print platform screenshot coverage stats")
    parser.add_argument("--gallery-out", type=Path, default=DOCS_DIR / "screenshot-gallery.md", help="Output path for gallery markdown")
    parser.add_argument("--thumbnail-width", type=int, default=GALLERY_THUMBNAIL_WIDTH, help="Fixed inline display width (px) for gallery thumbnails")
    parser.add_argument("--manifest-out", type=Path, default=SCREENSHOTS_DIR / "manifest.json", help="Output path for cross-platform manifest")
    parser.add_argument("--examples-index-out", type=Path, default=DOCS_DIR / "examples-index.md", help="Output path for the examples index markdown")
    args = parser.parse_args()

    examples = discover_examples()
    manifest_data = build_manifest_data(examples)

    if args.stats:
        print(f"Total GUI Examples: {len(examples)}")
        for p in manifest_data["platforms"]:
            pid = p["id"]
            stat = manifest_data["summary"][pid]
            pct = (stat["captured"] / len(examples) * 100.0) if len(examples) > 0 else 0
            print(f"  {p['name']:<10} ({p['backend']:<12}): {stat['captured']:>2}/{len(examples)} captured ({pct:>5.1f}%)")
        return

    if args.verify:
        # Non-mutating verification: the manifest, gallery, and index are built
        # in memory and checked against the tree as committed. Never rewrite the
        # generated files here, or a bare --verify run would bump last_updated
        # (from datetime.now()) and dirty the working tree.
        errors = verify_gallery_and_manifest(
            manifest_data, args.gallery_out, args.examples_index_out
        )
        errors += verify_showcase(load_showcase_catalog())
        if errors:
            print("Verification failed with errors:", file=sys.stderr)
            for err in errors:
                print(f"  - {err}", file=sys.stderr)
            sys.exit(1)
        print("Verification passed successfully! All captured screenshots exist and are valid.")
        return

    # Write cross-platform manifest
    SCREENSHOTS_DIR.mkdir(parents=True, exist_ok=True)
    with open(args.manifest_out, "w", encoding="utf-8") as f:
        json.dump(manifest_data, f, indent=2)
    print(f"Wrote cross-platform manifest to {args.manifest_out}")

    # Write legacy widget manifest
    legacy_manifest_path = SCREENSHOTS_DIR / "widgets" / "manifest.json"
    legacy_manifest_path.parent.mkdir(parents=True, exist_ok=True)
    legacy_data = generate_legacy_widget_manifest(manifest_data)
    with open(legacy_manifest_path, "w", encoding="utf-8") as f:
        json.dump(legacy_data, f, indent=2)
    print(f"Wrote legacy widget manifest to {legacy_manifest_path}")

    # Write Markdown gallery
    gallery_md = generate_matrix_markdown(manifest_data, thumbnail_width=args.thumbnail_width)
    with open(args.gallery_out, "w", encoding="utf-8") as f:
        f.write(gallery_md)
    print(f"Wrote matrix gallery document to {args.gallery_out}")

    catalog = load_showcase_catalog()
    if catalog is not None:
        for path, text in generate_showcase_pages(catalog).items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        print(f"Wrote action showcase pages to {SHOWCASE_DIR}")

    # Refresh the generated text-only index tables in the examples index
    if args.examples_index_out.is_file():
        original = args.examples_index_out.read_text(encoding="utf-8")
        sections = generate_examples_index_sections(manifest_data)
        updated, missing = apply_generated_sections(original, sections)
        if missing:
            print(
                f"Warning: examples index is missing generated markers: {', '.join(missing)}",
                file=sys.stderr,
            )
        if updated != original:
            args.examples_index_out.write_text(updated, encoding="utf-8")
            print(f"Updated generated examples-index tables in {args.examples_index_out}")
        else:
            print(f"Examples-index tables already up to date in {args.examples_index_out}")
    else:
        print(f"Examples index not found at {args.examples_index_out}; skipped", file=sys.stderr)


if __name__ == "__main__":
    main()
