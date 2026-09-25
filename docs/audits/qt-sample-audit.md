# Qt Sample Audit

This audit compares the upstream Qt widget-level example catalog and the
widget-relevant Qt Essentials application examples with the portable surface and
examples in `native-gui-rs`. It follows the method of
[`docs/audits/wxwidgets-sample-audit.md`](wxwidgets-sample-audit.md) and is a source of
ideas, not a goal to copy Qt class-for-class: an example is worth adding when it
teaches a portable workflow, exposes a real API gap, or strengthens backend
conformance.

## Snapshot and method

- Audited on 2026-09-13 against the Qt 6 example catalog shipped with `qtbase`
  (`examples/widgets/*`, `examples/dialogs`, `examples/draganddrop`,
  `examples/itemviews`, `examples/layout`, `examples/mainwindows`,
  `examples/painting`, `examples/richtext`, `examples/tools`,
  `examples/animation`, `examples/desktop`, `examples/graphicsview`) plus the
  widget-relevant Qt Essentials categories (Multimedia, Networking, SQL, SVG,
  Charts, WebEngine, WebSockets, VirtualKeyboard, Concurrent).
- The upstream catalog was not fetched over the network in this session; the
  inventory below is the stable Qt 6.x example set. Example *titles* are used
  instead of file paths so minor upstream moves do not invalidate the audit.
- Qt Quick / QML examples are out of scope: they demonstrate a different
  rendering model than the native controls this project wraps. Qt Designer and
  Qt Linguist are judged as tooling, and their portable lessons are already
  covered by the WYSIWYG program (B-055…B-060) and localization (B-184).
- Multi-program families are assessed together.

Each family receives one disposition:

- **Covered**: an existing native-gui-rs example, widget, or tracked program
  already teaches the portable lesson.
- **Add now**: a useful native/Mock example pair (or a widget built from the
  current shared API) can be delivered without new platform services.
- **API first**: the idea is useful, but an example would otherwise require a
  backend workaround or make a portability promise the library cannot keep.
- **Defer**: primarily a Qt implementation test, domain/utility sample, or
  platform-host integration with little value as a portable GUI example.

## Findings

Most of the Qt widget example catalog is already served by the current project
surface: the controls lab (B-145, done) covers the gallery/line-edit/slider/
spin-box/tooltip families; the interactive DataGrid example covers table,
item-view, frozen-column, and sort/filter lessons; the file manager, photo
gallery, WYSIWYG editor, paint app, and Canvas programs cover the application
and drawing families; and the advanced-controls program (B-067…B-099) plus the
Canvas program (B-118…B-131) already track PropertyGrid, StyledText-class code
editing, WebView, color/font dialogs, toolbars, printing, and vector/raster
rendering.

The audit did find **fifteen real gaps** that no existing backlog row covers.
They collapse into seven coherent workstreams rather than fifteen tiny demos:

| Proposed work | Backlog label | Qt inspiration | What it proves |
|---|---|---|---|
| Month-grid calendar widget + `gui_widget_calendar`/`mock_widget_calendar` | CAL-001 | Calendar Widget | Native month navigation and day selection. `DatePicker` is a field; B-148 explicitly does not claim month-grid parity, so the widget itself needs doc-first design, parity, and an example. GtkCalendar / `SysMonthCal32` / `NSDatePicker` calendar style are the mappings. |
| Spreadsheet-style editable-data demo pair | GRID-001 | Spreadsheet, Spin Box Delegate, Color Editor Factory, Star Delegate, Editable Tree Model | The library already has `set_data_grid_model`, `GridCellEditor`, `GridCellAttr`, and `GridCellEditingFinished` (see CHANGELOG), but **no example uses them** (verified: zero usages outside `src/`). An editing demo (text/number/checkbox editors, commit/cancel, per-cell formatting, totals row) closes the gap with no library work. |
| Deepened `TreeView`: real hierarchy/expansion + inline label editing | TREE-001 | Editable Tree Model | TreeView is a reduced first cut (indented rows, B-039). Native expansion plus inline editing matches Qt's editable tree model and the wxWidgets `treectrl` deepening the wx audit anticipated. |
| Text input completion + echo modes | INPUT-001, INPUT-002 | Tree Model Completer, Completer, Custom Completer, Line Edits | Two independent gaps: suggestion popups/filtering/commit (nothing exists in `src/` today) and password/read-only modes (flagged as a gap by the wx audit `text` family but never filed). |
| Window-state persistence, cursor styles, indeterminate progress, checkable menus, screen capture | WSTATE-001, CAP-024, CAP-025, CAP-026, CAP-027 | Application (saveGeometry), Cursor, progress-bar busy mode, Menus (checkable/radio items), Screenshot | Small, broadly used app-facing capabilities that every toolkit ships and our shared API lacks. Each returns typed capability errors where a backend cannot comply; none may be a silent no-op. |
| Document polish pack: undo/redo, find & replace, Open Recent | APP-001 | Undo Framework, Undo, Text Edit (find), Recent Files | The WYSIWYG core already demonstrates the command/history pattern; the notepad core has no undo, in-document find, or MRU list. This is the cheapest high-visibility application lesson left. |
| Desktop integration examples after the async proxy | ASYNC-003, ASYNC-004, ASYNC-005, ASYNC-006 | Process/progress patterns, Download Manager, QNetworkClient, WebSockets echo | B-149 shipped the UI-thread command proxy (`UiProxy`, cancellation, wakeups) and its own example. The wx audit recorded the follow-on examples as "still to be filed"; this audit files them: process monitor, folder watcher, download manager, and a socket echo/chat client. |

Everything else is Covered, already tracked, or a deliberate Defer (see the
matrix). In particular: no new drawing rows are filed - Qt's painting and
graphics-view families are conformance scenarios for B-118…B-131, including the
resizable-chart and zoom/pan acceptance scenarios named in B-131.

## Completeness check

- Every **Covered** row maps to a shipped example or tracked program, and every
  **Add now**/**API first** row either maps to an existing program row or cites
  one of the labels above.
- Regression risk of the new rows is low: all are additive examples or
  capability-gated APIs, none change existing widget behavior.
- The largest new piece of platform work is CAL-001 (three native mappings);
  the cheapest is INPUT-002 (echo/read-only flags). Neither blocks the other.

## Disposition matrix

| Qt example / family | What it demonstrates | Disposition | native-gui-rs coverage or next action |
|---|---|---|---|
| Application | Main-window skeleton, settings, geometry save/restore | **API first** | WSTATE-001 files window-state persistence (roadmap M14). |
| Address Book | Form + list + persistence tutorial | **Covered** | Module boundaries live in `examples/common/` cores (notepad, todo, preferences); a second address-book shell would duplicate them. |
| Analog Clock | Timer-driven custom drawing | **Covered** | B-163 (timers/motion) plus the Canvas program B-118…B-131. |
| Basic Drawing / Composition Modes / Concentric Circles / Gradients / Image Composition / Path Stroking / Shared Painting / Transformations | Painting primitives, buffers, perf | **API first** | Canvas program B-118…B-131 (B-124 renderer parity, B-127 damage/perf, B-128 export). |
| Border Layout / Basic Layouts / Dynamic Layouts / Flow Layout | Layout composition | **Covered** | Taffy-backed declarative layout; flex-wrap shipped under B-167. |
| Calculator | Calculator app | **Covered** | `gui_calculator`/`mock_calculator` (B-033). |
| Calendar Widget | Month grid, navigation, selection | **Add now** | CAL-001. `DatePicker` stays the field-style control. |
| Character Map | Glyph browsing | **Defer** | Font-tool specific; revisit with the font work B-096/B-097 only if an adopter needs it. |
| Chart (itemviews) / Qt Charts | Charts and plots | **API first** | Chart scenarios are part of Canvas B-131 acceptance; no chart widget is planned. |
| Class Wizard / License Wizard / Trivial Wizard | Multi-page workflows | **Add now** | B-147 (`gui_wizard`/`mock_wizard`). |
| Code Editor / Syntax Highlighter | Code editing, highlighting | **API first** | StyledText program B-077…B-083 (B-079 document core, B-080 lexing). |
| Combo Widget Mapper / Interview / Simple Widget Mapper | Model/view binding and adapters | **Covered** | App cores own state; the DX research row B-246 covers binding ergonomics. |
| Cursor | Cursor shapes and hot spots | **API first** | CAP-024 files `Ui::set_cursor` with Mock/GTK/Win32/Cocoa mappings. |
| Digital Clock | Timer + label updates | **API first** | B-163 timers; a clock example naturally follows when B-163 lands. |
| Dir View / Find Files | Filesystem browsing and search | **Covered** | `gui_file_manager` (B-022…B-028) with tree, tabs, and recursive search. |
| Dock Widgets / MDI | Docking and document frames | **API first** / **Defer** | B-168 gates docking/workspace layout; classic MDI stays deferred (tabs are the portable default). |
| Drag and Drop (all variants) | Text, custom MIME, drag preview | **API first** | In-app rows B-047 (done), OS file payloads B-153 (claimed), text/custom MIME and drag preview B-162. |
| Editable Tree Model | Inline editing in a hierarchical model | **API first** | TREE-001. |
| Elided Label | Text elision policy | **Covered** | `Label` covers static text; elision is a minor enhancement if demand appears. |
| Extension | Dynamically extended dialogs | **Defer** | Compose pages with containers/`show`/`hide`; no extra API. |
| Fetch More | Incremental list loading | **Covered** | Photo-gallery paging (PG-112) and DataGrid virtualization. |
| Frozen Column | Pinned rows/columns | **Covered** | DataGrid frozen panes already ship (`set_data_grid_frozen_panes`). |
| Icons | Icon modes, sizes, DPI | **API first** | Stock art/icon provider B-232 (claimed). |
| Image Viewer | Zoom/rotate image browsing | **Covered** | Photo-gallery viewer/slideshow (PG-112/PG-113); zoom is stretch PG-117. |
| Line Edits | Echo modes, validators, alignment | **API first** | INPUT-002 files password/read-only; validators are B-147. |
| Menus | Menu bars, shortcuts, checkable/radio items | **API first** | CAP-027 files checkable/radio item state and enabled/disabled state. |
| Mouse Buttons | Pointer button semantics | **Covered** | Pointer events B-058 and the canvas input contract. |
| Movie | Animated image control | **API first** | B-163 (motion/timers/animated images). |
| Order Form / Text Edit | Rich text and form documents | **API first** | Rich-text scope decision B-165; plain-text editing is covered by notepad/`TextArea`. |
| Pad Navigator / Diagram Scene / Elastic Nodes | Interactive canvas scenes | **API first** | Canvas program B-118…B-131 (zoom/pan diagram is a B-131 acceptance scenario). |
| Pixelator | Threaded item-view updates | **Covered** | Background task proxy B-149 plus the photo-gallery thumbnail pipeline PG-111. |
| Plug & Paint / Style Plugin / Echo Plugin | Plugin loading | **Defer** | Rust crate/trait boundaries are the mechanism; not a GUI lesson. |
| Puzzle / Fridge Magnets / Drop Site | Drag-and-drop interactions | **Covered** / **API first** | Covered in-app (B-047); OS/custom payloads B-153/B-162. |
| Recent Files | MRU menu integration | **Add now** | APP-001 files undo/redo + find & replace + Open Recent for the notepad pair. |
| Regular Expression | Regex tooling UI | **Defer** | Utility app; Rust `regex` already serves this outside the GUI layer. |
| Screenshot | Region/window capture to file | **API first** | CAP-026 files a capability-gated capture API plus an example; may also feed the B-203 paint-evidence harness. |
| Settings Editor | Tree of settings with typed editors | **API first** | PropertyGrid program B-071…B-076. |
| Sliders / Spin Boxes / Tooltips / Group Box / Line Edits (base) | Standard controls | **Covered** | Controls lab B-145 plus per-widget examples. |
| Spreadsheet / Spin Box Delegate / Color Editor Factory / Star Delegate | Editable tables, cell editors, cell rendering | **Add now** | GRID-001 (library support already exists; the example is the gap). |
| Standard Dialogs / Tab Dialog | Common dialogs | **API first** | Alerts/confirm/file chooser ship; color/font dialogs B-091…B-097; progress dialog B-171; EXIF-free tab dialog pattern is the preferences example. |
| Star Delegate (custom cell content) | Custom cell painting | **Defer** | Folded into GRID-001 as a stretch note; typed cell renderers are the portable direction. |
| Styles / Stylesheet | Theming and style sheets | **API first** | Theme tokens B-229, native application B-230, system mode B-231. |
| System Tray | Tray icon, menu, notifications | **API first** | B-160 (tray/taskbar/notifications). |
| Table | Table widget with delegates | **Covered** | Interactive DataGrid example (B-061) + GRID-001 for editing. |
| Tetrix | Game loop and key handling | **Defer** | The animation/timer pattern is B-163; game logic is not a GUI lesson. |
| Text Edit (find/replace) | Document editing operations | **Add now** | APP-001. |
| Transformations | Affine transforms | **API first** | Canvas B-122 (transforms) and B-124 (native replay). |
| Tree Model Completer / Completer / Custom Completer | Autocomplete popups | **API first** | INPUT-001. |
| Undo / Undo Framework | Command-pattern undo/redo UI | **Add now** | APP-001 (notepad); the WYSIWYG command model already proves the pattern in-repo. |
| Validators | Field validation | **Add now** | B-147 (`mock_wizard` validation scenarios) and the preferences core validators. |
| Widget Gallery | Catalog of controls | **Covered** | Controls lab B-145 (done). |
| Wiggly | Mouse-driven animation | **API first** | Canvas damage/animation policy B-127; timers B-163. |
| Window Flags / Shaped Clock | Frameless/translucent windows, effects | **API first** | B-161 extended window capabilities. |
| Qt Designer | Visual UI building | **Covered** | WYSIWYG program B-055…B-060 and the declarative API. |
| Qt Linguist | Translation workflow | **Covered** | Localization runtime B-184 (done; Mock walkthrough `mock_i18n`; a native locale-switcher example remains unfiled). |
| Qt Essentials: Multimedia Player | Media playback | **API first** | Optional media provider B-173. |
| Qt Essentials: WebEngine Simple Browser | Embedded browser | **API first** | Optional WebView program B-084…B-090. |
| Qt Essentials: Download Manager / QNetworkClient | Async HTTP with progress | **Add now** | ASYNC-004 (consumes B-149). |
| Qt Essentials: QtConcurrent Progress | Background work + progress dialog | **Covered** / **API first** | B-149 (done) plus modal progress/cancel B-171. |
| Qt Essentials: Qt SQL (Books, Query Model) | Database-backed views | **Defer** | Database drivers are application/domain concerns, not a GUI abstraction. |
| Qt Essentials: Qt SVG Viewer | SVG rendering | **API first** | Typed image codec coverage B-175. |
| Qt Essentials: Virtual Keyboard | On-screen keyboard/IME | **API first** | IME contract B-225 and touch profiles B-172; mobile vocabulary in B-135. |
| Qt Essentials: WebSockets Echo Client/Server | Event-driven sockets in the UI | **Add now** | ASYNC-005 (consumes B-149). |
| Qt Essentials: Serial Port Terminal | Device I/O | **Defer** | Use a Rust serial crate in application code; no portable GUI value. |
| State Machine examples (Traffic Light, Ping Pong, Rogue) | Qt state-machine framework | **Defer** | Rust enums/FSMs in app cores (WYSIWYG interaction, wizard) are the mechanism. |
| Qt Quick / QML examples | Declarative-renderer UI | **Defer** | Out of scope: different rendering model from native controls. |

## Recommended sequence

1. **GRID-001** first: the library support exists, the example gap is verifiable,
   and it reuses Mock/Win32/GTK code paths that already ship.
2. **INPUT-002** (echo/read-only) and **CAP-027** (checkable menus) next: small,
   low-risk, high-frequency app needs.
3. **APP-001** (undo/find/recent) as the next application-quality lesson; it
   mirrors the already-proven WYSIWYG command/history pattern.
4. **INPUT-001** (completion) and **CAL-001** (month grid) are the two larger
   widget programs; run CAL-001 doc-first through
   `docs/roadmaps/widget-expansion-roadmap.md` before code.
5. **ASYNC-003…006** examples as capacity allows on top of the shipped
   `UiProxy`; **WSTATE-001**, **CAP-024**, **CAP-025**, **CAP-026** and
   **TREE-001** are the remaining polish/backlog stream.

## Guardrails for ports

- Port the lesson, not the Qt class hierarchy or names.
- Every stateful application gets a backend-agnostic core and a Mock walkthrough.
- Example code uses only shared `Ui`/`Backend` APIs; platform work lands in the
  library with Mock, GTK, and Win32 parity first.
- Do not count stored metadata as native behavior: new capabilities need native
  evidence or a typed `UnsupportedCapability` error where a backend cannot comply.
- Qt Quick patterns are not an argument for a renderer; native-gui-rs wraps
  native controls by design.
