#!/usr/bin/env python3
"""Cross-platform Screenshot Matrix Gallery & Manifest Generator for native-gui-rs.

Maintains:
  - docs/screenshots/manifest.json (comprehensive cross-platform manifest)
  - docs/screenshots/widgets/manifest.json (legacy GTK widget manifest)
  - docs/screenshot-matrix-gallery.md (canonical 5-platform matrix gallery)
  - docs/example-gallery.md (per-platform screenshot tables, generated in place
    between HTML comment markers)

Supported platforms:
  - Windows (Win32)
  - macOS (Cocoa)
  - Linux (GTK4)
  - Android (Android View)
  - iOS (UIKit)
"""

import argparse
import datetime
import json
import os
import re
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple, Any

# Root workspace directory
ROOT_DIR = Path(__file__).resolve().parent.parent
DOCS_DIR = ROOT_DIR / "docs"
SCREENSHOTS_DIR = DOCS_DIR / "screenshots"
EXAMPLES_DIR = ROOT_DIR / "examples"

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
        "default_status": "in-development",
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
        "id": "android",
        "name": "Android",
        "backend": "Android View",
        "default_status": "planned",
        "badge": "Android View",
    },
    {
        "id": "ios",
        "name": "iOS",
        "backend": "UIKit",
        "default_status": "planned",
        "badge": "UIKit",
    },
]

# Desktop platforms rendered as screenshot columns in the example gallery.
GALLERY_PLATFORMS = ["windows", "macos", "linux"]

# Generated example-gallery tables: marker name -> manifest category.
GALLERY_SECTIONS = {
    "app-examples": "application",
    "demo-examples": "demo",
    "widget-examples": "widget",
}

EXAMPLE_METADATA: Dict[str, Dict[str, Any]] = {
    # Application Examples
    "gui_todo_board": {
        "title": "TODO Board",
        "category": "application",
        "description": "Multi-column Kanban board with task management, persistent state, custom menus, and dynamic layout.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },
    "gui_file_manager": {
        "title": "File Manager",
        "category": "application",
        "description": "Dual-pane desktop file browser with folder navigation tree, path breadcrumbs, file operations, and bookmark bar.",
        "widget_doc": "prd-file-manager.md",
    },
    "gui_notepad": {
        "title": "Notepad",
        "category": "application",
        "description": "Native text editor with New/Open/Save flows, dirty document tracking, clipboard integration, and status indicators.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },
    "gui_paint": {
        "title": "Paint",
        "category": "application",
        "description": "MS Paint-style raster editor: tool palette, brush size, color swatches, a retained drawing surface with undo/redo, Save/Save As flows, and the unsaved-changes close guard.",
        "widget_doc": "prd-paint-app.md",
    },
    "gui_photo_gallery": {
        "title": "Photo Gallery",
        "category": "application",
        "description": "Keyboard-first photo lighttable: scan a folder into a paged thumbnail grid, filter/search/sort, rate and favorite photos, open a full-area viewer or slideshow, with a live inspector and a versioned local ratings store.",
        "widget_doc": "prd-photo-gallery.md",
    },
    "gui_calculator": {
        "title": "Calculator",
        "category": "application",
        "description": "Arithmetic and scientific calculation engine with button grid layout, memory registers, keyboard input, and transient status display.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },
    "gui_wysiwyg_editor": {
        "title": "WYSIWYG Designer",
        "category": "application",
        "description": "Visual UI designer built directly on native-gui-rs with canvas hit-testing, drag-and-drop placement, property inspector, and JSON serialization.",
        "widget_doc": "wysiwyg-editor-design.md",
    },
    "gui_controls_lab": {
        "title": "Controls Lab",
        "category": "application",
        "description": "Searchable, categorized browser of the shared widget set with a live preview, inspector controls, a reset action, and an event log.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },
    "gui_preferences": {
        "title": "Preferences",
        "category": "application",
        "description": "Tabbed settings dialog with a collapsible advanced section, defaults/reset/revert, per-field validation, dirty tracking, and versioned persistence.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },
    "gui_wizard": {
        "title": "Setup Wizard",
        "category": "application",
        "description": "Composition-only multi-page setup flow with per-page validation, blocked forward navigation, conditional routing that skips billing, and a review page whose commit finishes the wizard.",
        "widget_doc": "example-gallery.md#app-style-applications",
    },

    # Demonstrations & Composite Patterns
    "gui_multi_widget": {
        "title": "Multi-Widget Baseline",
        "category": "demo",
        "description": "Composite window demonstrating multiple core controls assembled in one responsive native layout.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_spin_control": {
        "title": "Spin Control Pattern",
        "category": "demo",
        "description": "Composite speed and numeric controller combining checkboxes, sliders, and spin boxes with bidirectional data flow.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_declarative_demo": {
        "title": "Declarative UI Demo",
        "category": "demo",
        "description": "Declarative macro and tree construction syntax showcasing reactive state bindings and clean UI hierarchies.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_event_dispatch": {
        "title": "Event Dispatch & Layout",
        "category": "demo",
        "description": "Demonstration of manual event loop polling, custom event emission, resize notifications, and layout recomputation.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_menu_example": {
        "title": "Native Menus & Shortcuts",
        "category": "demo",
        "description": "Top-level application menu bars, cascading submenus, checkable items, accelerators, and event callbacks.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_vulkan_paint": {
        "title": "Vulkan Paint Surface",
        "category": "demo",
        "description": "High-performance GPU rendering canvas embedding Vulkan graphics commands within a standard native window frame.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_background_tasks": {
        "title": "Background Tasks",
        "category": "demo",
        "description": "Worker-thread jobs reporting typed progress through a `UiProxy`, drained by the UI thread's event loop with cooperative cancellation.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_process_monitor": {
        "title": "Process Monitor",
        "category": "demo",
        "description": "Spawn a child process and stream its stdout/stderr through `UiProxy`: a capped log tail, running/exited/cancelled status lines, and cooperative cancellation that kills and reaps the child.",
        "widget_doc": "example-gallery.md#application-and-api-demonstrations",
    },
    "gui_taborder": {
        "title": "Tab Order",
        "category": "demo",
        "description": "Focus traversal over a small form: creation-order tabbing that skips disabled widgets, non-focusable kinds, and `set_focusable(false)` overrides.",
        "widget_doc": "widget-reference.md#focus-and-tab-order",
    },
    "gui_keyboard": {
        "title": "Keyboard & IME",
        "category": "demo",
        "description": "Live keyboard/IME event stream: `KeyDown` -> `Char` -> `KeyUp` ordering, `CompositionChanged` preedits, and commits with contract guards.",
        "widget_doc": "widget-reference.md#keyboard-char-ime-and-accelerator-precedence",
    },
    "gui_access": {
        "title": "Accessibility Inspector",
        "category": "demo",
        "description": "Accessible names, portable roles, and live state on real controls, with an inspector readout of the shared model the native accessibility bridges serve.",
        "widget_doc": "widget-reference.md#accessibility-metadata",
    },
    "gui_artprov": {
        "title": "Stock Art Provider",
        "category": "demo",
        "description": "Role-based stock icons resolved per DPI variant (small/large) and theme mode (light/dark), plus the lane's native system-art tier with typed `UnsupportedCapability` gaps.",
        "widget_doc": "widget-reference.md#stock-art-and-icon-provider-cap-004d",
    },

    # Core Widgets
    "gui_widget_window": {
        "title": "Window",
        "category": "widget",
        "description": "Top-level native desktop and dialog window frame with title bar, window controls, and lifecycle events.",
        "widget_doc": "widget-reference.md#window",
    },
    "gui_widget_container": {
        "title": "Container",
        "category": "widget",
        "description": "Flexible layout container organizing child controls with automatic spacing and alignment.",
        "widget_doc": "widget-reference.md#container",
    },
    "gui_widget_container_directions": {
        "title": "Container Directions",
        "category": "widget",
        "description": "Demonstration of vertical, horizontal, and nested layout directions for structured composition.",
        "widget_doc": "widget-reference.md#container",
    },
    "gui_widget_container_scroll": {
        "title": "Scrollable Container",
        "category": "widget",
        "description": "Viewport container with automatic horizontal and vertical scrollbars for overflow content.",
        "widget_doc": "widget-reference.md#container",
    },
    "gui_widget_label": {
        "title": "Label",
        "category": "widget",
        "description": "Static text display control supporting typography, truncation, and alignment.",
        "widget_doc": "widget-reference.md#label",
    },
    "gui_widget_link_label": {
        "title": "LinkLabel",
        "category": "widget",
        "description": "Hyperlink-styled interactive label triggering URL opening or custom click events.",
        "widget_doc": "widget-reference.md#linklabel",
    },
    "gui_widget_button": {
        "title": "Button",
        "category": "widget",
        "description": "Standard clickable push button control with active, hover, focused, and disabled states.",
        "widget_doc": "widget-reference.md#button",
    },
    "gui_widget_checkbox": {
        "title": "Checkbox",
        "category": "widget",
        "description": "Two-state boolean toggle checkbox with customizable label and change notifications.",
        "widget_doc": "widget-reference.md#checkbox",
    },
    "gui_widget_radio_button": {
        "title": "RadioButton",
        "category": "widget",
        "description": "Mutually exclusive group selection options with keyboard and focus navigation.",
        "widget_doc": "widget-reference.md#radiobutton",
    },
    "gui_widget_combo_box": {
        "title": "ComboBox",
        "category": "widget",
        "description": "Dropdown selection control presenting a pop-up list of choices.",
        "widget_doc": "widget-reference.md#combobox",
    },
    "gui_widget_slider": {
        "title": "Slider",
        "category": "widget",
        "description": "Continuous or stepped numeric range selector with thumb dragging and keyboard adjustments.",
        "widget_doc": "widget-reference.md#slider",
    },
    "gui_widget_spin_box": {
        "title": "SpinBox",
        "category": "widget",
        "description": "Numeric input box with increment/decrement stepper buttons and range constraints.",
        "widget_doc": "widget-reference.md#spinbox",
    },
    "gui_widget_separator": {
        "title": "Separator",
        "category": "widget",
        "description": "Horizontal or vertical visual dividing rule for structuring grouped UI elements.",
        "widget_doc": "widget-reference.md#separator",
    },
    "gui_widget_group_box": {
        "title": "GroupBox",
        "category": "widget",
        "description": "Titled visual container border grouping logically related controls together.",
        "widget_doc": "widget-reference.md#groupbox",
    },
    "gui_widget_tabs": {
        "title": "Tabs",
        "category": "widget",
        "description": "Multi-page tabbed container switching between distinct content views.",
        "widget_doc": "widget-reference.md#tabs",
    },
    "gui_widget_image": {
        "title": "Image",
        "category": "widget",
        "description": "Raster image display widget supporting PNG, JPEG, and bitmap assets.",
        "widget_doc": "widget-reference.md#image",
    },
    "gui_widget_date_picker": {
        "title": "DatePicker",
        "category": "widget",
        "description": "Native calendar and date selection control adhering to host OS date conventions.",
        "widget_doc": "widget-reference.md#datepicker",
    },
    "gui_widget_list_view": {
        "title": "ListView",
        "category": "widget",
        "description": "Selectable single-column or multi-column item list with keyboard navigation and index selection.",
        "widget_doc": "widget-reference.md#listview",
    },
    "gui_widget_tree_view": {
        "title": "TreeView",
        "category": "widget",
        "description": "Hierarchical tree structure with expandable nodes, nested levels, and selection tracking.",
        "widget_doc": "widget-reference.md#treeview",
    },
    "gui_widget_split_pane": {
        "title": "SplitPane",
        "category": "widget",
        "description": "Adjustable split layout container with draggable divider bar between adjacent views.",
        "widget_doc": "widget-reference.md#splitpane",
    },
    "gui_widget_progress_bar": {
        "title": "ProgressBar",
        "category": "widget",
        "description": "Determinate or indeterminate progress indicator representing task completion.",
        "widget_doc": "widget-reference.md#progressbar",
    },
    "gui_widget_data_list": {
        "title": "DataList",
        "category": "widget",
        "description": "High-performance structured item list supporting large item counts and fast filtering.",
        "widget_doc": "widget-reference.md#datalist",
    },
    "gui_widget_data_grid": {
        "title": "DataGrid",
        "category": "widget",
        "description": "Multi-column tabular grid with column sorting, cell rendering, and selection models.",
        "widget_doc": "widget-reference.md#datagrid",
    },
    "gui_widget_toolbar": {
        "title": "Toolbar",
        "category": "widget",
        "description": "Portable tool strip with separators, checkable and exclusive radio tools, drop-down menus, display modes, and programmatic tool state.",
        "widget_doc": "widget-reference.md#toolbar",
    },
    "gui_widget_text_input": {
        "title": "TextInput",
        "category": "widget",
        "description": "Single-line editable text field with placeholder, selection, and change hooks.",
        "widget_doc": "widget-reference.md#textinput",
    },
    "gui_widget_text_area": {
        "title": "TextArea",
        "category": "widget",
        "description": "Multiline scrollable text editor supporting word wrapping and cursor navigation.",
        "widget_doc": "widget-reference.md#textarea",
    },
    "gui_widget_alert_dialog": {
        "title": "AlertDialog",
        "category": "widget",
        "description": "Modal message alert dialog for Information, Warning, Error, and Confirmation prompts.",
        "widget_doc": "widget-reference.md#alertdialog",
    },
    "gui_widget_file_chooser_dialog": {
        "title": "FileChooserDialog",
        "category": "widget",
        "description": "Native file open/save dialog integrating with OS file system pickers.",
        "widget_doc": "widget-reference.md#filechooserdialog",
    },
    "gui_widget_background_colors": {
        "title": "Background Colors",
        "category": "widget",
        "description": "Dynamic background color customization and container color theming.",
        "widget_doc": "widget-reference.md#container",
    },
    "gui_widget_theme": {
        "title": "Theme",
        "category": "widget",
        "description": "Resolved theme tokens applied to native controls: dark/light mode switching, typography, and per-widget overrides.",
        "widget_doc": "widget-reference.md#theme-tokens",
    },
    "gui_widget_vulkan_canvas": {
        "title": "VulkanCanvas",
        "category": "widget",
        "description": "Embedded Vulkan rendering target integrated seamlessly into the native widget tree.",
        "widget_doc": "widget-reference.md#vulkancanvas",
    },
}

# Example-focused copy used by the example gallery tables; falls back to the
# EXAMPLE_METADATA description when an example id is not listed here.
GALLERY_DESCRIPTIONS: Dict[str, str] = {
    # Applications
    "gui_todo_board": "A kanban board with To Do, In Progress, and Done columns. It demonstrates shared app state, task movement, persistence, menus, selection, progress tracking, and a responsive layout root.",
    "gui_file_manager": "A cross-platform file browser with places, folder tree, tabs, breadcrumbs, filtering, bookmarks, dual-pane browsing, context menus, drag-and-drop, copy/move, trash, and properties.",
    "gui_notepad": "A minimal native text editor with New, Open, Save, Save As, dirty-document state, undo/redo, find & replace, a recent-files list, text clipboard operations, file chooser flow, menus, and status feedback.",
    "gui_paint": "A native raster editor: toolbar tools with keyboard shortcuts, brush size and a 16-color palette, pointer drawing on a retained Canvas surface with undo/redo, Save/Save As with the prompt flow, and the unsaved-changes close guard.",
    "gui_photo_gallery": "A keyboard-first photo lighttable: paged thumbnail grid with search/filters/sorts, star ratings and favorites persisted locally, a full-area viewer with fit/1:1, a slideshow, and a live inspector pane.",
    "gui_calculator": "A native calculator with expression evaluation, scientific controls, undo, clipboard integration, error handling, and a status line for transient feedback.",
    "gui_wysiwyg_editor": "A visual UI designer built on native-gui-rs itself. It includes a grouped palette, retained Canvas, click-to-place and hit-test selection, inspector, widget tree, preview, undo/redo, and versioned JSON documents.",
    # Demonstrations & composite patterns
    "gui_multi_widget": "Compact baseline showing several controls attached to one native window.",
    "gui_spin_control": "Composite speed-control pattern built from a checkbox and selector controls.",
    "gui_declarative_demo": "Declarative widget-tree construction and state binding demonstration.",
    "gui_event_dispatch": "Event polling, dispatch, callbacks, and resize-aware layout in one small application.",
    "gui_menu_example": "Native menu bars, menu items, shortcuts, and selection events.",
    "gui_vulkan_paint": "Native window integration for an animated Vulkan drawing surface. Enable `vulkan-demo` for the renderer.",
    "gui_background_tasks": "Worker threads report progress through `UiProxy` without touching `Ui`; the UI thread drains the commands on its event loop and cancels jobs cooperatively.",
    "gui_taborder": "A small form whose tab order is creation-order focusable widgets only: the disabled checkbox, the non-focusable label, and the `set_focusable(false)` delete button are skipped, and the status line reports the current position.",
    "gui_keyboard": "Focus the message field and type: every stroke lands in the log as `KeyDown` -> `Char` -> `KeyUp`, IME preedits arrive as `CompositionChanged`, and the counters flag contract violations.",
    "gui_access": "Every control carries an accessible name/description; the inspector shows role, announced name, projected state, and action vocabulary, and the Delete row flips live when the disable toggle drives `set_enabled`.",
    "gui_artprov": "One row per role with the provider's small (32 px) and large (64 px) 2x rasters, Light/Dark buttons that re-resolve the palette, and a native-tier probe that shows real Win32 system icons or the typed `UnsupportedCapability` message.",
    # Core widgets
    "gui_widget_window": "Creates and shows a native window.",
    "gui_widget_container": "Attaches child widgets in a container.",
    "gui_widget_container_scroll": "Scrollable container content and viewport behavior.",
    "gui_widget_container_directions": "Vertical and horizontal container directions.",
    "gui_widget_label": "Static text display.",
    "gui_widget_button": "Clickable button and click event flow.",
    "gui_widget_radio_button": "Mutually exclusive option selection.",
    "gui_widget_checkbox": "Boolean state and checked-change events.",
    "gui_widget_slider": "Numeric range selection with a slider.",
    "gui_widget_spin_box": "Numeric entry with bounded stepping.",
    "gui_widget_separator": "Native visual separation between groups of controls.",
    "gui_widget_group_box": "Labeled grouping of related controls.",
    "gui_widget_tabs": "Multiple views in a tabbed native surface.",
    "gui_widget_image": "Loads and displays a checked-in raster image asset.",
    "gui_widget_date_picker": "Native date selection control.",
    "gui_widget_link_label": "Link-styled label and activation behavior.",
    "gui_widget_list_view": "Selectable list rows and indexed selection events.",
    "gui_widget_tree_view": "Hierarchical tree data with selection and expansion.",
    "gui_widget_split_pane": "Resizable panes for related content.",
    "gui_widget_file_chooser_dialog": "Native file chooser and selection/cancel events.",
    "gui_widget_alert_dialog": "Native informational, warning, and error alerts.",
    "gui_widget_text_input": "Single-line text entry and submission events.",
    "gui_widget_text_area": "Multiline text editing with word wrapping.",
    "gui_widget_data_list": "Structured list data with selection and clipboard support.",
    "gui_widget_data_grid": "Sortable and filterable task table with selection and activation.",
    "gui_widget_toolbar": "Tool strip with separators, exclusive radio tools, a drop-down menu, a checkable toggle, and programmatic state changes.",
    "gui_widget_combo_box": "Compact option selection from a drop-down.",
    "gui_widget_progress_bar": "Progress reporting for bounded work.",
    "gui_widget_background_colors": "Per-widget background styling through the shared API.",
    "gui_widget_theme": "Theme tokens applied natively: the startup dark theme restyles window, surface, and text colors, the button switches modes at runtime, and per-widget overrides survive the switch.",
    "gui_widget_vulkan_canvas": "Embeds a native host surface for Vulkan rendering.",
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

    # Linux legacy fallback
    if platform_id == "linux":
        candidates.append(SCREENSHOTS_DIR / "widgets" / f"{example_id}.png")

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
            "category": "widget" if ex_id.startswith("gui_widget_") else ("application" if "notepad" in ex_id or "calculator" in ex_id or "file_manager" in ex_id or "todo" in ex_id or "wysiwyg" in ex_id else "demo"),
            "description": "Example demonstration.",
            "widget_doc": "widget-reference.md",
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
            "widget_doc": meta.get("widget_doc", "widget-reference.md"),
            "platforms": platform_records,
        })

    return {
        "version": "1.0",
        "last_updated": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "platforms": PLATFORMS,
        "summary": platform_stats,
        "entries": entries,
    }


def format_matrix_cell(platform_rec: Dict[str, Any], platform_meta: Dict[str, Any], title: str) -> str:
    """Format markdown table cell for a platform column."""
    status = platform_rec.get("status")
    path = platform_rec.get("path")
    if status == "captured" and path:
        return f"[![{title} {platform_meta['name']}]({path})]({path})"
    elif status == "in-development":
        return f"*In Development ({platform_meta['badge']})*"
    elif status == "planned":
        return f"*Planned ({platform_meta['badge']})*"
    else:
        return f"*Pending Capture ({platform_meta['badge']})*"


def generate_matrix_markdown(manifest: Dict[str, Any]) -> str:
    """Generate comprehensive cross-platform Screenshot Matrix Gallery Markdown."""
    lines = []
    lines.append("# Cross-Platform Screenshot Matrix Gallery")
    lines.append("")
    lines.append("> **Visual Gallery Hub**:")
    lines.append("> - [Example Application Gallery](example-gallery.md) — runnable application and widget walkthroughs with code links")
    lines.append("> - [Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md) — 5-platform visual comparison matrix")
    lines.append("> - [Widget Screenshot Gallery](widget-screenshot-gallery.md) — compact visual index of all primitive widgets")
    lines.append("> - [Testing Matrix](testing-matrix.md) — canonical test status & capture evidence")
    lines.append("")
    lines.append("This document is the canonical visual comparison matrix for `native-gui-rs` across all 5 target platform backends:")
    lines.append("- **Windows**: Native Win32 Controls (`windows-backend`)")
    lines.append("- **macOS**: Native Cocoa AppKit (`cocoa-backend`, in development)")
    lines.append("- **Linux**: GTK4 (`gtk-backend`, reference implementation)")
    lines.append("- **Android**: Android View Hierarchy (`android-backend`, planned in 5-year mobile roadmap)")
    lines.append("- **iOS**: UIKit Scene Hierarchy (`ios-backend`, planned in 5-year mobile roadmap)")
    lines.append("")
    lines.append("Capturing screenshots across multiple operating systems is an ongoing initiative. As platform backends achieve parity and test harnesses come online, screenshots are captured and embedded into this single comparative matrix.")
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
        status_label = "Live Reference" if pid == "linux" else ("Live / In-Progress" if pid == "windows" else ("In Development" if pid == "macos" else "Planned (v2 Mobile)"))
        lines.append(f"| **{p['name']}** | {p['backend']} | {status_label} | {captured} / {total_entries} | {pct:.1f}% |")
    lines.append("")

    # Helper function for a table section
    def render_section(title: str, category_name: str, desc: str):
        lines.append(f"## {title}")
        lines.append("")
        lines.append(desc)
        lines.append("")
        lines.append("| Example / Feature | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) | Android (View) | iOS (UIKit) |")
        lines.append("|---|---|---|---|---|---|---|")

        cat_entries = [e for e in manifest["entries"] if e["category"] == category_name]
        for e in cat_entries:
            doc_link = f"[{e['title']}]({e['widget_doc']})<br/>`{e['id']}`"
            desc_text = e["description"]
            win_cell = format_matrix_cell(e["platforms"]["windows"], manifest["platforms"][0], e["title"])
            mac_cell = format_matrix_cell(e["platforms"]["macos"], manifest["platforms"][1], e["title"])
            lin_cell = format_matrix_cell(e["platforms"]["linux"], manifest["platforms"][2], e["title"])
            and_cell = format_matrix_cell(e["platforms"]["android"], manifest["platforms"][3], e["title"])
            ios_cell = format_matrix_cell(e["platforms"]["ios"], manifest["platforms"][4], e["title"])
            lines.append(f"| {doc_link} | {desc_text} | {win_cell} | {mac_cell} | {lin_cell} | {and_cell} | {ios_cell} |")
        lines.append("")

    # Applications
    render_section(
        "Application Examples Matrix",
        "application",
        "Full-fledged native desktop applications built on top of `native-gui-rs`, exercising complex multi-widget state, menus, dialogs, and event flows."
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
    """Render one example-gallery table (header + rows, without markers)."""
    category = GALLERY_SECTIONS[section]
    platforms = sorted(
        (p for p in manifest["platforms"] if p["id"] in GALLERY_PLATFORMS),
        key=lambda p: GALLERY_PLATFORMS.index(p["id"]),
    )

    header = ["Application" if category == "application" else "Example", "Description"]
    if category == "application":
        header += ["Native", "Headless"]
    header += [f"{p['name']} ({p['backend']})" for p in platforms]

    lines = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]

    for entry in manifest["entries"]:
        if entry["category"] != category:
            continue
        row = [
            entry["title"] if category == "application" else f"`{entry['id']}`",
            GALLERY_DESCRIPTIONS.get(entry["id"], entry["description"]),
        ]
        if category == "application":
            twin = mock_twin_for(entry["id"])
            row += [f"`{entry['id']}`", f"`{twin}`" if twin else "—"]
        row += [format_matrix_cell(entry["platforms"][p["id"]], p, entry["title"]) for p in platforms]
        lines.append("| " + " | ".join(row) + " |")

    return "\n".join(lines)


def generate_example_gallery_sections(manifest: Dict[str, Any]) -> Dict[str, str]:
    """Render every generated example-gallery table keyed by marker name."""
    return {name: generate_gallery_section(manifest, name) for name in GALLERY_SECTIONS}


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
                "screenshot": path if path else f"screenshots/widgets/{entry['id']}.png",
                "status": "captured" if (status == "captured" and path) else "pending",
            })
    return {"features": features}


def verify_gallery_and_manifest(
    manifest: Dict[str, Any],
    gallery_md_path: Path,
    example_gallery_md_path: Optional[Path] = None,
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

    if example_gallery_md_path is not None:
        if not example_gallery_md_path.is_file():
            errors.append(f"Example gallery markdown file missing: {example_gallery_md_path}")
        else:
            text = example_gallery_md_path.read_text(encoding="utf-8")
            for name in GALLERY_SECTIONS:
                if (
                    f"<!-- BEGIN GENERATED:{name} -->" not in text
                    or f"<!-- END GENERATED:{name} -->" not in text
                ):
                    errors.append(f"Example gallery is missing the generated '{name}' section markers")
            for rel_path in re.findall(r"\]\((screenshots/[^)\s]+\.(?:png|jpe?g))\)", text):
                abs_path = DOCS_DIR / rel_path
                if not abs_path.is_file():
                    errors.append(f"Example gallery references a missing image: {abs_path}")
                elif abs_path.stat().st_size < 100:
                    errors.append(f"Example gallery image too small / corrupted: {abs_path}")

    return errors


def main():
    parser = argparse.ArgumentParser(description="Generate/Update Cross-Platform Screenshot Matrix Gallery & Manifest")
    parser.add_argument("--verify", action="store_true", help="Verify existing manifest & gallery integrity")
    parser.add_argument("--stats", action="store_true", help="Print platform screenshot coverage stats")
    parser.add_argument("--gallery-out", type=Path, default=DOCS_DIR / "screenshot-matrix-gallery.md", help="Output path for gallery markdown")
    parser.add_argument("--manifest-out", type=Path, default=SCREENSHOTS_DIR / "manifest.json", help="Output path for cross-platform manifest")
    parser.add_argument("--example-gallery-out", type=Path, default=DOCS_DIR / "example-gallery.md", help="Output path for the example gallery markdown")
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
    gallery_md = generate_matrix_markdown(manifest_data)
    with open(args.gallery_out, "w", encoding="utf-8") as f:
        f.write(gallery_md)
    print(f"Wrote matrix gallery document to {args.gallery_out}")

    # Refresh the generated per-platform screenshot tables in the example gallery
    if args.example_gallery_out.is_file():
        original = args.example_gallery_out.read_text(encoding="utf-8")
        sections = generate_example_gallery_sections(manifest_data)
        updated, missing = apply_generated_sections(original, sections)
        if missing:
            print(
                f"Warning: example gallery is missing generated markers: {', '.join(missing)}",
                file=sys.stderr,
            )
        if updated != original:
            args.example_gallery_out.write_text(updated, encoding="utf-8")
            print(f"Updated generated example-gallery tables in {args.example_gallery_out}")
        else:
            print(f"Example gallery tables already up to date in {args.example_gallery_out}")
    else:
        print(f"Example gallery not found at {args.example_gallery_out}; skipped", file=sys.stderr)

    if args.verify:
        errors = verify_gallery_and_manifest(manifest_data, args.gallery_out, args.example_gallery_out)
        if errors:
            print("Verification failed with errors:", file=sys.stderr)
            for err in errors:
                print(f"  - {err}", file=sys.stderr)
            sys.exit(1)
        else:
            print("Verification passed successfully! All captured screenshots exist and are valid.")


if __name__ == "__main__":
    main()
