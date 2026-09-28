<!-- markdownlint-disable-file -->

# Task Research Notes: wxWidgets Upstream Samples Catalog

## Research Executed

### File Analysis

- `AGENTS.md`
  - Local comparison target is a small Rust-native GUI library with one shared API, Mock/GTK4/Win32/Cocoa backends, backend-agnostic examples, and Mock/native parity expectations.
- `samples/samples.bkl` at `wxWidgets/wxWidgets@master`
  - Upstream aggregate build manifest enumerates the normal sample subprojects and their feature conditions. It treats `mfc` as an optional MSVC-only subproject because MFC may not be installed.
- `samples/Makefile.in` at `wxWidgets/wxWidgets@master`
  - Unix aggregate makefile delegates build targets to configured `SAMPLES_SUBDIRS`; it is not itself a complete catalog.
- Temporary sparse checkout of `wxWidgets/wxWidgets@f854225f8c6709669b9a26f1d169fea76861fe67`
  - Pinned `master` snapshot committed 2026-09-11T16:55:12+02:00. It contains 89 top-level sample directories, 107 executable targets declared by per-sample Bakefiles, one Win32 sample DLL target, and one conditional GUI renderer plugin.
  - Multi-program areas are `html` (8 executables), `opengl` (4), `ipc` (4), `sockets` (4), `dll` (2 executables plus 1 DLL), and `webview` (main executable plus a conditional CEF helper process).
- `docs/example-gallery.md`
  - Local examples already cover five complete app workflows (TODO board, file manager, notepad, calculator, WYSIWYG designer), baseline/event/menu demonstrations, and focused examples for the implemented widget set.
- `docs/roadmaps/widget-expansion-roadmap.md`
  - Local portability policy prioritizes behavior mapping cleanly to GTK4 and Win32, a small shared API, Mock coverage, and backend parity. Current examples already cover common controls, data views, trees, split panes, dialogs, menus, retained canvas, and Vulkan hosting.

### Code Search Results

- `wxWidgets|sample catalog|example gallery|application-level|diagnostic`
  - Local references establish outcome parity rather than API/ABI cloning and require examples to exercise shared portable behavior. No pre-existing upstream wxWidgets sample catalog was found.
- `samples/*` directory inventory versus `samples/samples.bkl`
  - The upstream tree contains sample directories not included in the aggregate Bakefile enumeration, including `debugrpt`, `fswatcher`, `taskbarbutton`, and `xti`; these must still be cataloged as current source-tree samples.
- `wxIMPLEMENT_APP|IMPLEMENT_APP|IMPLEMENT_WXWIN_MAIN|wxEntry(` plus per-directory `*.bkl`
  - Source entry points and XML target declarations cross-check the program inventory. Build metadata additionally reveals `sdk_exe`, `webview_helper`, and the sample DLL, which application-macro search alone misses.
- `Purpose:` source headers
  - Every top-level area has source-authored purpose evidence; nested programs have distinct purpose headers for HTML, OpenGL, IPC, sockets, DLL consumers, and the WebView helper.
- `__WXMSW__|__WXGTK__|__WXOSX__|PLATFORM_*|#error`
  - Verified truly platform-bound samples separately from cross-platform samples containing optional port-specific branches.

### External Research

- #githubRepo:"wxWidgets/wxWidgets samples tree master"
  - Canonical repository is `wxWidgets/wxWidgets`; GitHub reports `master` as the default branch. The root README describes more than one hundred examples and primary Windows, GTK/Unix, and macOS/Cocoa support.
- #fetch:https://api.github.com/repos/wxWidgets/wxWidgets
  - Verified `default_branch: master`, repository activity through 2026-09-11, and current repository metadata on 2026-09-12.
- #fetch:https://github.com/wxWidgets/wxWidgets/tree/master/samples
  - Verified the canonical top-level samples tree and every visible sample directory.
- #fetch:https://raw.githubusercontent.com/wxWidgets/wxWidgets/master/samples/samples.bkl
  - Verified aggregate subprojects and build conditions: HTML, exceptions, media, property-grid, ribbon, rich-text, STC, XRC, and MSVC/MFC gates.
- #fetch:https://github.com/wxWidgets/wxWidgets/commit/f854225f8c6709669b9a26f1d169fea76861fe67
  - Catalog snapshot identifier used for stable source links and reproducible comparison.
- #fetch:https://docs.wxwidgets.org/latest/page_samples.html
  - Official wxWidgets 3.3.4 Samples Overview generated 2026-09-11. It gives behavioral descriptions, feature notes, locations, and explicit wxMSW-only availability for MFC, native dialogs, OLE Automation, and registry samples.
  - The page itself states that its list of “almost 100” samples is incomplete. Current source areas omitted from its table of contents include `fswatcher`, `preferences`, `ribbon`, `stylus`, `taskbarbutton`, `touchtest`, `treelist`, and `xti`, confirming that repository source/build metadata must remain the inventory authority.
- #fetch:https://docs.wxwidgets.org/latest/overview_helloworld.html
  - Official Hello World guide corroborates the minimal sample’s role as an application skeleton and distinguishes simple code-built examples from more realistic XRC-defined interfaces.
- #fetch:https://docs.wxwidgets.org/latest/classwx_file_system_watcher.html
  - File watching is implemented on MSW, macOS, and GTK, but event fidelity differs: MSW does not report access, macOS reports creation/deletion but not access/modification and does not coalesce rename pairs, and recursive watching is potentially expensive outside MSW/macOS.
- #fetch:https://docs.wxwidgets.org/latest/classwx_task_bar_icon.html
  - Tray/taskbar icons span Windows, macOS, and Unix, but Linux desktop availability and mouse events vary; capability detection and optional UX are required.
- #fetch:https://docs.wxwidgets.org/latest/classwx_power_event.html
  - Power suspend/resume events are generated on MSW, Linux, and Cocoa, with resource acquisition required on Linux/macOS and some event/veto differences.
- #fetch:https://docs.wxwidgets.org/latest/classwx_task_bar_button.html
  - Taskbar progress, overlays, thumbnail clipping/toolbars, and jump-list-adjacent behavior are wxMSW-only.
- #fetch:https://docs.wxwidgets.org/latest/classwx_accessible.html
  - The sampled `wxAccessible` API implements Microsoft Active Accessibility only and is wxMSW-only; the broader accessibility concept remains a cross-platform requirement but cannot be ported by copying this API.
- #fetch:https://docs.wxwidgets.org/latest/classwx_media_ctrl.html
  - Media playback is a portable concept backed by platform runtimes (DirectShow/WMP, QuickTime, GStreamer), with backend-dependent playback-rate, native-controls, codec, and URI behavior.

### Project Conventions

- Standards referenced: `AGENTS.md`, `docs/advanced-controls-five-year-plan.md`, `docs/test-plan.md`
- Instructions followed: research-only analysis; no source/configuration changes; compare portable behavior rather than wxWidgets API identity; distinguish application workflows from narrow API probes.

## Key Discoveries

### Project Structure

The authoritative scope is the complete `samples/` source tree on pinned commit `f854225`, not only the aggregate default-build list. Top-level directories can contain one executable, multiple cooperating executables, infrastructure helpers, or nested variants, so program-level enumeration comes from per-directory Bakefiles cross-checked against source entry points. The adjacent upstream `demos/`, `tests/`, and `utils/` trees are outside this catalog.

### Implementation Patterns

Classification uses evidence-based labels:

- **APP**: a coherent end-user workflow or usable utility (for example archive manipulation, media playback, rich-text editing, or web browsing).
- **LAB**: a broad interactive showcase/workbench combining many facets of one subsystem; useful as a reference but primarily diagnostic.
- **PROBE**: a focused control, API, integration, or platform diagnostic. Helper processes are marked **INFRA** rather than counted as user-facing examples.

Feature gates are distinct from platform restrictions. For example OpenGL, HTML, media, rich-text, ribbon, property-grid, exceptions, and STC samples require optional wxWidgets build features but are not inherently single-platform.

The official manual explicitly characterizes `typetest` as more a set of tests than a didactic sample and recommends moving it under tests. This supports classifying it as a diagnostic **PROBE**, not an application example.

The upstream collection is predominantly a control/API test bench, not an application gallery. The clearly application-level or application-shaped subset is:

- **APP**: `archive`, `fswatcher`, `regtest`, `secretstore`, and nested `html/helpview`.
- **APP/LAB**: `docview`, `mediaplayer`, `richtext`, `stc`, and `webview`.
- Everything else is a broad subsystem **LAB**, focused **PROBE**, or companion **INFRA** artifact even when it has a frame, menus, and an app entry point.

For local comparison, `native-gui-rs` already covers the main intent of `minimal`, most `widgets` pages, calendar/date, combo, list/tree/grid/data views, notebook/tabs, splitter, scrolling, image display, menus/shortcuts/context menus, file and alert dialogs, text editing, progress, retained 2D Canvas, and OpenGL-style native GPU hosting through Vulkan. It also already has stronger app-level examples (file manager, notepad, calculator, TODO board, WYSIWYG designer) and row-level in-app drag/drop. Upstream equivalents in those areas are best used as parity-test inventories, not copied as more examples.

### Complete Examples

```yaml
# Representative complete catalog record, verified at f854225.
source: samples/fswatcher
programs: [fswatcher]
classification: APP
category: file utility
demonstrates: directory/tree watches, lifecycle, symlink policy, live event log
ports: [MSW, macOS, GTK]
caveat: event fidelity and recursive-watch cost differ by backend
```

### API and Schema Documentation

- Snapshot: `wxWidgets/wxWidgets@f854225f8c6709669b9a26f1d169fea76861fe67` (`master`, observed 2026-09-12).
- Scope: 89 sample directories; 107 declared executable targets; one declared DLL target (`my_dll`); one conditional shared renderer plugin (`renddll`).
- Unit of catalog: one row per top-level directory, with every nested or cooperating program named in that row.
- Port notation: `All` means conceptually cross-platform across primary wxWidgets desktop ports, subject to feature availability; explicit `Win`, `macOS`, or backend notes identify source/build restrictions.

### Complete Upstream Catalog

Classification: **APP** is a usable end-user workflow or utility; **APP/LAB** is an application-shaped shell intentionally exposing many subsystem knobs; **LAB** is a broad interactive framework workbench; **PROBE** is a narrow API/control/integration diagnostic; **INFRA** is a companion binary or library rather than a user-facing sample. “All” below means the Windows, GTK/Unix, and Cocoa intent of the API, not guaranteed behavioral identity.

#### A-D

| Source area and declared program(s) | Category; class | What it demonstrates | Port or build note |
|---|---|---|---|
| [`samples/access`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/access) — `accesstest` | Accessibility; **PROBE** | Custom accessible objects, names/roles, child hierarchy, hit-testing, navigation, selection, and inspecting the accessibility tree. | **MSW-only capability** (`wxAccessible` is Microsoft Active Accessibility); `wxUSE_ACCESSIBILITY`. |
| [`samples/animate`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/animate) — `anitest` | Media control; **PROBE** | Loading animations, animation handlers, playback/stop, inactive bitmap, background colour, and `wxAnimationCtrl` styles. | All where animation support and relevant codecs/handlers are built. |
| [`samples/archive`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/archive) — `archive` | CLI utility; **APP** | Command-line create/list/extract workflows using archive/filter stream factories, ZIP/TAR formats, and ZIP64. | Portable `wxBase`; format support is build-dependent. |
| [`samples/artprov`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/artprov) — `arttest` | Resources/theming; **LAB** | Browsing stock art IDs/clients/sizes and pushing a custom `wxArtProvider` to replace standard dialog/application imagery. | All; returned native art naturally differs by port. |
| [`samples/aui`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/aui) — `auidemo` | Docking/workspace; **LAB** | Dockable/floating panes, AUI notebooks/toolbars, pane flags, notebook styles, and saving/loading perspectives. | All with AUI; aggregate sample build is HTML-gated. |
| [`samples/calendar`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/calendar) — `calendar` | Control; **PROBE** | Calendar/date selection, style toggles, date limits, attributes/holidays, hit-testing, and date/page events. | All where calendar control is enabled. |
| [`samples/caret`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/caret) — `caret` | Input/rendering; **PROBE** | Creating, moving, sizing, showing/hiding, and blinking a custom caret in a window. | All. |
| [`samples/collpane`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/collpane) — `collpane` | Layout/control; **PROBE** | Collapsible panes, nested content, expand/collapse events, and parent relayout. | All. |
| [`samples/combo`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/combo) — `combo` | Control; **LAB** | Standard combo boxes, generic combo controls, custom popup controls, bitmap combos, owner-drawn combos, styles, and popup events. | All; `wxUSE_COMBOCTRL`. |
| [`samples/config`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/config) — `conftest` | Persistence; **PROBE** | Hierarchical configuration reads/writes, path changes, enumeration, delete/rename, and local-vs-global config semantics. | All; native registry on Windows and file-backed config on Unix by default. |
| [`samples/console`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/console) — `console` | Runtime/CLI; **PROBE** | Non-GUI library initialization, command-line parsing, console I/O, strings, and clean shutdown. | Portable `wxBase`; also the only unconditional sample in a GUI-disabled build. |
| [`samples/dataview`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dataview) — `dataview` | Data control; **LAB** | List/tree data models and stores, columns/renderers/editing, sorting, selection, drag/drop, virtual data, and native-vs-generic behavior. | All where data-view support is enabled; some header attributes vary by port. |
| [`samples/debugrpt`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/debugrpt) — `debugrpt` | Diagnostics; **PROBE** | Generating reports after a deliberate or simulated crash, adding files, previewing report contents, and optional form upload. | Unix/Win32 support; requires `wxUSE_DEBUGREPORT` and fatal-exception handling. |
| [`samples/dialogs`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dialogs) — `dialogs` | Dialogs; **LAB** | Common file/directory, colour, font, message, text, number, progress, find/replace, credentials, choice, about, and related dialog variants/options. | All; individual dialogs/options are capability-dependent. |
| [`samples/dialup`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dialup) — `nettest` | Network/OS; **PROBE** | Online-state polling/events, modem dial/hangup, permanent-connection status, and ISP enumeration. | Windows and Unix implementations; configure disables it on macOS. ISP enumeration is Windows-only. Legacy-oriented. |
| [`samples/display`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/display) — `display` | Window/system; **PROBE** | Enumerating displays, geometry/client areas, scale/PPI, video modes, primary display, and moving a window between displays. | All; reported modes/metrics vary by backend. |
| [`samples/dll`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dll) — `my_dll` (DLL), `wx_exe`, `sdk_exe` | Host integration; **PROBE/INFRA** | Hosting a statically linked wx UI inside a foreign application, isolating event loops/symbols, with wxWidgets and raw Win32 consumer executables. | **Win32-only**; `wx_exe` additionally requires static wxWidgets. |
| [`samples/dnd`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dnd) — `dnd` | Data transfer; **LAB** | Clipboard plus text/file/bitmap/custom-format drag and drop, custom data objects, inter-window/inter-process transfers, and drag feedback. | All where clipboard/data-object/DnD support exists; metafile path is Windows-specific. |
| [`samples/docview`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/docview) — `docview` | Document application; **APP/LAB** | Document/view architecture, document templates, serialization, views/frames, commands, and SDI/MDI-style document workflows. | All; `wxUSE_DOC_VIEW_ARCHITECTURE`. |
| [`samples/dragimag`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/dragimag) — `dragimag` | Pointer feedback; **PROBE** | `wxDragImage`, dragging bitmaps/text with cursor offsets, bounding windows, and full-screen drag feedback. | All with backend visual differences. |
| [`samples/drawing`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/drawing) — `drawing` | 2D graphics; **LAB** | Device-context primitives, text, pens/brushes, bitmaps, clipping, logical functions, coordinate transforms, buffered/graphics contexts, and print-oriented drawing. | All; renderer/DC capabilities differ. |

#### E-L

| Source area and declared program(s) | Category; class | What it demonstrates | Port or build note |
|---|---|---|---|
| [`samples/erase`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/erase) — `erase` | Painting; **PROBE** | Background erase and paint event ordering, custom background clearing, refresh behavior, and flicker diagnostics. | All; intentionally backend-sensitive. |
| [`samples/event`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/event) — `event` | Event system; **LAB** | Static and dynamic handlers, bind/unbind, handler stacks, propagation, custom event classes, timers, update-UI events, and logging event flow. | All. |
| [`samples/except`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/except) — `except` | Error handling; **PROBE** | Throwing/catching exceptions through event dispatch and application-level exception hooks. | All with C++ exceptions; `wxUSE_EXCEPTIONS`. |
| [`samples/exec`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/exec) — `exec` | Process integration; **LAB** | Synchronous/asynchronous process and shell launch, redirected stdout/stderr/stdin, termination events, PID existence, and process killing. | All; shell commands/signals differ by OS. |
| [`samples/font`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/font) — `font` | Typography; **LAB** | Font enumeration, families/faces/encodings, font mapping, native descriptors, sizing/styles, and displaying a font’s character repertoire. | All; fonts and encoding support are system-dependent. |
| [`samples/fswatcher`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/fswatcher) — `fswatcher` | File utility; **APP** | Add/remove directory or recursive watches, start/stop monitoring, symlink policy, command-line initial path, and a live create/delete/modify/rename event log. | Implemented on MSW/macOS/GTK with explicitly different event fidelity and recursive-watch cost. |
| [`samples/grid`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/grid) — `grid` | Data control; **LAB** | Grid/table models, cell values and attributes, custom editors/renderers, spans, selection, sorting, sizing, labels, frozen rows/columns, and event handling. | All with grid feature. |
| [`samples/help`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/help) — `help` | Help integration; **PROBE** | Initializing help controllers, opening contents/topics/search, context-sensitive help, and selecting available help backends. | All with HTML/help support; native help engines vary. |
| [`samples/htlbox`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/htlbox) — `htlbox` | Content control; **PROBE** | HTML-rendered list rows, virtual item markup, selection, variable content, and custom link/event handling. | All; HTML feature required. |
| [`samples/html`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/html) — `test`, `widget`, `about`, `zip`, `virtual`, `htmlprinting`, `htmlhelp`, `helpview` | HTML/content; **7 PROBE/LAB + 1 APP** | `test`: HTML window/tags/history; `widget`: embedded controls and custom tags; `about`: HTML about box; `zip`: archived pages via virtual FS; `virtual`: runtime-generated pages; `htmlprinting`: easy print/preview; `htmlhelp`: embedded help controller; `helpview`: command-line help-book viewer (**APP**). | All with HTML; printing/help/archive subfeatures as applicable. |
| [`samples/image`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/image) — `image` | Image processing; **LAB** | Loading/saving many formats, bitmap/image conversion, alpha/masks, rotation, scaling, replacing colours, raw access, monochrome images, and animation frames. | All; enabled image handlers determine formats. |
| [`samples/internat`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/internat) — `internat` | Localization; **LAB** | Locale selection, message catalogs, plural/context translation, language switching/restart behavior, Unicode, and locale-sensitive display. | All; catalogs must be built/installed. It demonstrates localization rather than the full i18n surface. |
| [`samples/ipc`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/ipc) — `ipcclient`, `ipcserver`, `baseipcclient`, `baseipcserver` | IPC; **LAB** | GUI and console client/server pairs using `wxConnection`: connect/disconnect, execute, request, poke, and advise transactions. | All with IPC; GUI pair is conditionally built, transport is DDE on Windows and sockets elsewhere. |
| [`samples/joytest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/joytest) — `joytest` | Hardware input; **PROBE** | Joystick discovery/capture, axes, buttons, POV/rudder capabilities, polling ranges, and movement/button events. | Requires a supported backend and joystick hardware. |
| [`samples/keyboard`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/keyboard) — `keyboard` | Keyboard input; **PROBE** | Key-down/up/character event sequence and metadata, accelerators overriding normal keys, modifiers, Unicode, and the effect of consuming/skipping events. | All; emitted key codes vary by backend/layout. |
| [`samples/layout`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/layout) — `layout` | Layout; **LAB** | Legacy layout constraints, box/grid sizers, proportion/expand/borders, resizing, and sizers inside dialogs/notebooks. | All; constraints are legacy compared with sizers. |
| [`samples/listctrl`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/listctrl) — `listctrl` | Data control; **LAB** | Icon/small-icon/list/report/virtual modes, columns and images, item CRUD/editing, sorting, selection, styles/events, and bulk-operation timings. | All; some header attributes are unavailable on some ports. |

#### M-S

| Source area and declared program(s) | Category; class | What it demonstrates | Port or build note |
|---|---|---|---|
| [`samples/mdi`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/mdi) — `mdi` | Window architecture; **PROBE** | MDI parent/child creation, child activation, window menus, cascading/tiling, and MDI toolbars/status. | All where MDI is enabled, but native presentation differs substantially. |
| [`samples/mediaplayer`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/mediaplayer) — `mediaplayer` | Media application; **APP/LAB** | Open local/remote media, backend choice, play/pause/stop, seek, volume, playback rate, native controls, events, and video sizing. | All with `wxMediaCtrl`; codecs/runtime and advanced operations differ across DirectShow/WMP, GStreamer, and macOS backends. |
| [`samples/menu`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/menu) — `menu` | Commands; **LAB** | Menu bars/popups/submenus, normal/check/radio items, dynamic insertion/removal, enable/check state, bitmaps/fonts, accelerators, labels/help, and event/update-UI handling. | All; a few layout/owner-draw behaviors are MSW-specific. |
| [`samples/mfc`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/mfc) — `mfctest` | Host integration; **PROBE** | Sharing the event loop and window parenting between wxWidgets and MFC, starting from either framework, and adapting wx windows as MFC `CWnd`s. | **wxMSW + MSVC/MFC only**; intentionally excluded from default aggregate builds. |
| [`samples/minimal`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/minimal) — `minimal` | Application skeleton; **PROBE** | Minimal app/frame lifecycle, menu commands/accelerators, status bar, about dialog, event binding, and platform resources/bundle setup. | All; canonical starting sample. |
| [`samples/nativdlg`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/nativdlg) — `nativdlg` | Native resource integration; **PROBE** | Loading and handling a dialog defined in a native Windows resource script. | **wxMSW-only**, non-Universal port. |
| [`samples/notebook`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/notebook) — `notebook` | Book controls; **LAB** | Notebook, listbook, choicebook, treebook, and toolbook variants; page CRUD, selection/veto events, images, orientation, multiline/fixed-width styles. | All; control variants/styles differ by port. |
| [`samples/oleauto`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/oleauto) — `oleauto` | Automation; **PROBE** | Creating/attaching to OLE Automation servers and invoking/getting/setting object methods and properties. | **wxMSW-only** with OLE Automation enabled. |
| [`samples/opengl`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/opengl) — `cube`, `isosurf`, `penguin`, `pyramid` | GPU canvas; **LAB** | `cube`: basic interactive/spinning GL canvas; `isosurf`: DAT surface rendering; `penguin`: DXF model renderer; `pyramid`: OpenGL 3.2 core/GLSL, text, modern context negotiation. | All with `wxGLCanvas`/OpenGL; driver/context caveats, especially modern core profile. |
| [`samples/ownerdrw`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/ownerdrw) — `ownerdrw` | Custom controls; **LAB** | Owner-drawn menus, checklist/listbox rows, custom item fonts/colours/bitmaps, and comparison with native items. | **MSW-oriented**; configure includes it only for non-Universal MSW and most custom item styling is MSW-gated. |
| [`samples/popup`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/popup) — `popup` | Window/control; **PROBE** | Transient popup creation, focus/dismissal behavior, custom popup content, positioning, and popup events. | All where transient popups are implemented. |
| [`samples/power`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/power) — `power` | System lifecycle; **PROBE** | Battery/power-source queries, suspend/resume events, and acquiring/releasing power-resource blockers. | Power events on MSW, Linux, and Cocoa; acquisition/event details differ. |
| [`samples/preferences`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/preferences) — `preferences` | Settings workflow; **PROBE** | Native preferences editor/pages, stock and custom pages, model-to-control transfer, dismissal, and immediate apply on macOS/GNOME versus modal accept on MSW. | All; presentation and commit semantics intentionally follow each platform. |
| [`samples/printing`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/printing) — `printing` | Document output; **LAB** | Printout/page rendering, print preview, print/page-setup dialogs, paper/orientation/margins, multi-page output, and printer DC use. | All with `wxUSE_PRINTING_ARCHITECTURE`; native spooler/dialog behavior differs. |
| [`samples/propgrid`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/propgrid) — `propgrid` | Advanced data control; **LAB** | Property grid/manager pages and categories, built-in/custom property types and editors, attributes, validation/events, state save/restore, XRC, and an in-process minimal frame. | All with property-grid, XRC, and HTML libraries; `propgrid_minimal.cpp` is not a separate executable. |
| [`samples/regtest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/regtest) — `regtest` | System utility; **APP** | Registry tree browsing, 32/64-bit views, key/value create/edit/delete, refresh/properties, inline rename, and tree drag/drop. | **wxMSW-only** (`wxRegKey`/native config). |
| [`samples/render`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/render) — `render`; `renddll` plugin | Rendering extension; **LAB + INFRA** | Replacing the native widget renderer, exercising renderer primitives, and loading/unloading a custom renderer from a shared plugin. | Main app is portable; `renddll` is built only with `SHARED=1` and dynamic loading support. |
| [`samples/ribbon`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/ribbon) — `ribbon` | Command surface; **LAB** | Ribbon pages/panels, button bars, galleries, toolbars, dropdown/hybrid/check tools, art providers, dynamic page/panel changes, layout orientation, DPI, and keyboard key tips. | All with ribbon feature; generic renderers may differ from native conventions. |
| [`samples/richtext`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/richtext) — `richtext` | Document editor; **APP/LAB** | Rich-text editing, character/paragraph styles, images, bullets/lists, tables, style sheets, undo/redo, load/save/export, dialogs, and printing. | Current sample is cross-platform with rich-text + HTML features; capabilities/formats vary. |
| [`samples/sashtest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/sashtest) — `sashtest` | Layout/window; **PROBE** | Legacy sash windows, draggable edges, pane visibility, and manual layout updates. | All where sash layout classes are enabled; largely superseded by splitter/AUI patterns. |
| [`samples/scroll`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/scroll) — `scroll` | Scrolling/painting; **LAB** | Scrolled windows, scroll units/ranges, target windows, child controls, virtual canvas drawing, exposure checks, and anti-flicker optimization. | All. |
| [`samples/secretstore`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/secretstore) — `secretstore` | CLI security utility; **APP** | Saving, loading, and deleting a password by service/user through the operating system credential store. | Portable `wxBase` concept; fails explicitly where no native secret-store backend is available. |
| [`samples/shaped`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/shaped) — `shaped` | Top-level window; **PROBE** | Non-rectangular window regions, translucency, borderless dragging, and show/hide effects. | All where compositor/window-manager capabilities permit; visual behavior varies. |
| [`samples/sockets`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/sockets) — `client`, `server`, `baseclient`, `baseserver` | Networking; **LAB** | GUI and console TCP client/server pairs, event-driven accept/read/lost handling, basic and message I/O, flags, multiple clients, and URL retrieval. | All with sockets; GUI pair is conditionally built. Diagnostic protocol, not a production app. |
| [`samples/sound`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/sound) — `sound` | Audio; **LAB** | Simple sound loading/playback from files and memory, synchronous/asynchronous/looping modes, stop/status, and backend-supported formats. | All where `wxSound` has a backend; formats and features differ, with additional MSW paths. |
| [`samples/splash`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/splash) — `splash` | Application lifecycle; **PROBE** | Timed and click-dismissed splash screens, bitmap/mask use, startup sequencing, and delayed main-window display. | All where splash/image support exists; aggregate Bakefile currently gates it with media. |
| [`samples/splitter`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/splitter) — `splitter` | Layout/control; **LAB** | Horizontal/vertical split, split/unsplit/re-split, sash position/gravity/minimum pane size, live update, and vetoable sash events. | All; style details vary. |
| [`samples/statbar`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/statbar) — `statbar` | Window chrome; **LAB** | Creating/recreating multi-field status bars, widths/styles, text, icons/bitmaps, and embedded controls. | All with status-bar support. |
| [`samples/stc`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/stc) — `stctest` | Source editor; **APP/LAB** | Styled text editing, lexer/style preferences, folding, line numbers/margins, markers, find/replace, file operations, zoom, split views, and minimap. | All with STC/Scintilla; optional rendering features differ. |
| [`samples/stylus`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/stylus) — `stylus` | Pen input; **LAB** | A retained bitmap drawing pad driven only by stylus down/update/up, pressure-sensitive stroke width, eraser detection, colour commands, and resize repainting. | New event API since wxWidgets 3.3.3; requires backend and tablet/stylus support. |
| [`samples/svg`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/svg) — `svgtest` | Vector output; **PROBE** | Emitting drawing commands through `wxSVGFileDC` to create SVG output and exercising supported DC primitives. | Portable file output; SVG feature required. |

#### T-X

| Source area and declared program(s) | Category; class | What it demonstrates | Port or build note |
|---|---|---|---|
| [`samples/taborder`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/taborder) — `taborder` | Keyboard/focus; **PROBE** | Inspecting and changing focus traversal with move-before/after APIs and programmatic forward/backward navigation. | All; essential accessibility behavior. |
| [`samples/taskbar`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/taskbar) — `taskbar` | Desktop integration; **LAB** | Tray/menu-bar/Dock icon creation/removal, tooltips, popup menus, click events, icon animation, and Windows balloons. | Windows/macOS/Unix concept; Linux tray availability and events vary and should be capability-checked. |
| [`samples/taskbarbutton`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/taskbarbutton) — `taskbarbutton` | Desktop integration; **LAB** | Taskbar progress/value/state, visibility, overlay icon, thumbnail tooltip/clip/content, thumbnail toolbar buttons, and jump-list categories/tasks. | **wxMSW-only** (Windows 7+ API); not in the aggregate Bakefile list. |
| [`samples/text`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/text) — `text` | Text control; **LAB** | Single/multiline/password/read-only/rich text controls, selection/edit operations, key-event logging, styles, files, clipboard/primary selection, hints, autocomplete, and tooltip policy. | All; rich/native and GTK primary-selection capabilities vary. |
| [`samples/thread`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/thread) — `thread` | Concurrency; **LAB** | Worker thread lifecycle, detached/joinable threads, cancellation, pause/resume, synchronization, posting events to the GUI thread, and keeping GUI mutation on the main thread. | All with thread support. |
| [`samples/toolbar`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/toolbar) — `toolbar` | Commands; **LAB** | Normal/check/radio/dropdown tools, embedded controls, orientation/styles, tool state and update-UI handlers, and dynamic insert/delete/recreate. | All; embedded controls and native styles vary. |
| [`samples/touchtest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/touchtest) — `touchtest` | Touch input; **LAB** | Enabling raw touch events, tracking independent sequence IDs through begin/move/end/cancel, and drawing concurrent coloured traces with mouse fallback. | Requires raw-touch backend and hardware; touch events are opt-in. |
| [`samples/treectrl`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/treectrl) — `treectrl` | Data control; **LAB** | Tree item/branch CRUD, icons/state images, expand/collapse, selection, label editing, sorting/comparators, drag events, hit-testing, and event sequencing. | All; individual styles differ. |
| [`samples/treelist`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/treelist) — `treelist` | Data control; **LAB** | Hierarchical multi-column rows, sortable/resizable columns, numeric custom comparator, single/multi-select, 2/3-state checkboxes, flat mode, activation/context/expand events, and images. | All with `wxUSE_TREELISTCTRL`. |
| [`samples/typetest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/typetest) — `typetest` | Core diagnostics; **PROBE** | Variants, byte order, Unicode, text/data/file/memory/buffered stream behavior, seek/error/peek/unget, and MIME database access. | All; official docs call it a test collection that belongs under tests rather than a didactic sample. |
| [`samples/uiaction`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/uiaction) — `uiaction` | UI automation; **PROBE** | Synthesizing mouse movement/clicks and keyboard text/keys to drive visible controls through `wxUIActionSimulator`. | Backend support required; useful for native smoke testing rather than app UX. |
| [`samples/validate`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/validate) — `validate` | Forms; **LAB** | Validator/data-transfer lifecycle, text/numeric ranges and filters, custom validation, recursive transfer, error feedback, and dialog acceptance veto. | All with validators. |
| [`samples/vscroll`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/vscroll) — `vstest` | Virtualization; **LAB** | Virtual scrolling by logical rows, variable row heights, virtual listbox rendering/selection, scrolling-to-row, and very large logical content. | All; custom/generic rendering. |
| [`samples/webrequest`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/webrequest) — `webrequest` | Networking; **LAB** | Asynchronous HTTP/HTTPS text requests, file downloads, headers/authentication, progress, cancellation, and processing data as it arrives. | All with `wxUSE_WEBREQUEST`; native/network backend capabilities vary. |
| [`samples/webview`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/webview) — `webview`; `webview_helper` | Browser application; **APP/LAB + INFRA** | Browser shell with navigation/history, URL/search, zoom, source/text, script execution and messages, custom schemes/archive browsing, editing/context menu/devtools, and supported printing. `webview_helper` is the minimal CEF subprocess. | Requires a WebView backend; aggregate build is STC-gated. Helper is **macOS + autoconf + Chromium/CEF-only**. Feature parity is backend-dependent. |
| [`samples/widgets`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/widgets) — `widgets` | Control gallery; **LAB** | Interactive pages for activity indicator; button/check/choice/combo/list/radio/toggle controls; bitmap/owner-drawn combos; colour/date/time/directory/file/font pickers; directory/file/editable lists; gauge/header/hyperlink/search/slider/spin; static bitmap/text; text controls; book controls; and native-control hosting, including styles/events/runtime mutation. | All, with pages compiled by feature and port; native-host page has explicit platform implementations. |
| [`samples/wizard`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/wizard) — `wizard` | Multi-step workflow; **LAB** | Wizard pages and bitmaps, data validation before navigation, forward/back/cancel control, vetoes, and dynamically branching page order based on user choices. | All with wizard support. |
| [`samples/wrapsizer`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/wrapsizer) — `wrapsizer` | Layout; **PROBE** | Horizontal/vertical wrapping layout, available-space response, item flags, and runtime item add/remove. | All. |
| [`samples/xrc`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/xrc) — `xrcdemo` | Declarative UI/resources; **LAB** | XML-defined frames/dialogs/menus/toolbars, derived and custom classes, object references, ID ranges, art provider resources, platform-specific resources, and runtime loading. | All with XRC; aggregate build currently requires HTML + ribbon because the sample exercises them. |
| [`samples/xti`](https://github.com/wxWidgets/wxWidgets/tree/f854225f8c6709669b9a26f1d169fea76861fe67/samples/xti) — `xti` | Reflection/tooling; **LAB** | Extended runtime metadata, dynamically constructing controls, enumerating registered classes/properties/handlers, XML persistence/de-persistence, and generating C++ from persisted UI metadata. | Experimental `wxUSE_EXTENDED_RTTI`; not in aggregate Bakefile list. |

### Portability Ranking for native-gui-rs

The score is out of 25: cross-platform semantic fit, user/workflow value, architectural leverage, feasibility for the small stated team, and size of the unmet local gap are each scored 0–5. Rank is for a reference scenario and its minimum enabling API, not permission to absorb unrelated wxWidgets subsystems. Ties are ordered by dependency value and fit with the existing roadmap.

| Rank | Upstream concept(s) | Score | Local evidence and recommended port shape |
|---:|---|---:|---|
| 1 | Wizard + validators (`wizard`, `validate`) | 24 | Build first as a composed native + Mock workflow using existing tabs/containers, inputs, buttons, `set_enabled`, and app-owned validation. It proves multi-step state without adding a `Wizard` widget. |
| 2 | Responsive background work (`thread`, `webrequest`, `exec`) | 23 | Direct acceptance scenario for planned M4/M15: a cancellable download/process task posts progress/results through a typed UI-thread proxy. This unlocks many production apps. |
| 3 | Accessibility/focus/input conformance (`access`, `taborder`, `keyboard`, `uiaction`) | 22 | Implement planned M7 as portable names/roles/labels/focus order and keyboard-only completion, then make a diagnostic app and native automation smoke tests. Do not copy wxAccessible’s MSAA-only object model. |
| 4 | Theme, display, DPI, fonts, and stock art (`artprov`, `display`, `font`, `image`) | 22 | Joint acceptance lab for planned M2/M3/M11: system-theme changes, scale/display moves, DPI-aware icon bundles, font enumeration, and image scaling. |
| 5 | Preferences + config + window state (`preferences`, `config`) | 22 | Build a settings workflow over current controls and app-owned serde storage; add only portable preferences placement/apply semantics and M14 geometry/state helpers to the library. |
| 6 | Localization (`internat`) | 22 | Direct M6 scenario: locale injection, translated labels/menu text, plural/context lookup, and locale-aware date/number formatting with deterministic Mock locale tests. |
| 7 | Native dialog expansion (`dialogs`) | 22 | Implement the already-planned ColorDialog and FontDialog plus cancellable progress; keep result data typed and tokenized rather than making every dialog a `WidgetKind`. |
| 8 | Toolbar and command state (`toolbar`, selected `menu`/`statbar` behavior) | 21 | Continue B-098/B-099: stable tool IDs, command enable/check/radio state, overflow, DPI icons, separators, and embedded controls; migrate app-local “toolbar containers” after parity. |
| 9 | Property inspector (`propgrid`) | 21 | Follow the existing advanced-control plan: typed Rust model, validation, Mock-first behavior, native child editors, and the WYSIWYG inspector as adopter. High leverage, but larger than ranks 1–8. |
| 10 | File watcher monitor (`fswatcher`) | 21 | Low-cost app example using a proven Rust watcher crate and existing list/text widgets; normalize event categories in app code and document backend differences. It need not expand the core GUI trait. |
| 11 | OS file/custom-data drag and drop (`dnd`, `dragimag`) | 20 | Extend current row-only DnD under M13 to typed text/file/custom payloads, external drops, actions, cancellation, and Mock injection; keep drag imagery optional. |
| 12 | Secret-store utility (`secretstore`) | 20 | Add as an application example using a mature credential-store crate and capability errors, not as a mandatory GUI backend method. Useful for auth-bearing desktop apps. |
| 13 | Printing/preview/export (`printing`, `html/printing`, `svg`) | 19 | Build after the retained drawing API gains non-screen targets; share one document renderer across Canvas, preview, printer/PDF, and SVG where semantics permit. |
| 14 | Styled source editor (`stc`) | 19 | Follow the existing bounded Scintilla/Lexilla plan and feature gate. Port the editor workflow and conformance scenarios, not the raw wxStyledTextCtrl surface. |
| 15 | Document/view commands (`docview`) | 18 | Extract reusable document dirty/save/undo command patterns from existing notepad/WYSIWYG cores before considering framework API. Much of the application evidence already exists locally. |
| 16 | Tray/background application (`taskbar`) | 18 | Capability-gated system-tray extension with reusable popup menu, icon, tooltip, and lifecycle semantics; make it optional on Linux and retain a normal-window fallback. |
| 17 | Suspend/resume integration (`power`) | 18 | Small typed lifecycle event extension for saving state and pausing/restarting work; useful after async/window-state contracts exist. |
| 18 | Help/document viewer (`help`, `html/helpview`, `html/zip`, `html/virtual`) | 18 | Start with local packaged content and app-owned navigation/search; defer rich HTML to the optional WebView tier rather than adding a second HTML renderer. |
| 19 | Touch/stylus canvas (`touchtest`, `stylus`) | 16 | Extend Canvas input only after pointer semantics are stable: contact IDs, cancel, pressure, tilt, eraser, and Mock injection; capability-gate unsupported hardware/backends. |
| 20 | Embedded browser (`webview`) | 16 | Retain the existing long-range optional extension-trait plan with runtime capabilities and security policy. It is not appropriate for the base crate or an early sample. |
| 21 | Docking/ribbon workspaces (`aui`, `ribbon`) | 15 | Defer. A bounded dock/pane model could eventually be portable, but native conventions, persistence, accessibility, and custom rendering are too large for the current small core. |
| 22 | Native media player (`mediaplayer`, `sound`) | 14 | Defer to an optional provider integration; codec/runtime distribution and backend mismatch are disproportionate to the current product focus. |

Not ranked for a portable shared API:

- **Already represented locally**: basic controls/layout, data lists/grids/trees, menus, text, image, Canvas/drawing, and GPU canvas examples. Mine upstream options/events for tests instead.
- **Platform-specific escape hatches**: `dll`, `mfc`, `nativdlg`, `oleauto`, `ownerdrw`, `regtest`, and `taskbarbutton`. They may justify backend extension crates, never mandatory cross-platform trait methods.
- **Legacy or test-only material**: `dialup`, `sashtest`, `typetest`, erase-event diagnostics, and low-level stream/type probes belong in targeted tests or external crates.
- **Outside GUI ownership**: archive, raw sockets/IPC, joystick, and most console utilities should use focused Rust ecosystem crates unless a concrete GUI workflow requires them.

### Configuration Examples

```xml
<!-- samples/samples.bkl: representative conditional aggregate entries -->
<subproject id="propgrid" template="sub" cond="USE_PROPGRID=='1'"/>
<subproject id="richtext" template="sub" cond="USE_HTML=='1' and USE_RICHTEXT=='1'"/>
<subproject id="mfc" template="optsub"/>
```

### Technical Requirements

- Freeze the catalog to a verified `master` commit observed on 2026-09-12.
- Enumerate every top-level sample directory and every distinct executable/program within nested sample suites.
- Summarize demonstrated APIs/workflows, classify application-level versus focused framework/API diagnostic, and identify platform/feature constraints.
- Rank concepts for a small cross-platform Rust native GUI library using portability, user value, backend-neutrality, implementation cost, and overlap with the local repository.
- Treat the conditional macOS Chromium `webview_helper` as infrastructure and `my_dll` as a library target, while still reporting both so target counts reconcile.

## Recommended Approach

Adopt a **workflow-first, gap-driven porting ladder** rather than mirroring wxWidgets sample-for-sample:

1. Ship the composed wizard/validation and preferences/config workflows first; they exercise current primitives and Mock without growing `Backend`.
2. Use the downloader/process, accessibility/focus, localization, and theme/DPI labs as executable acceptance tests for already-planned cross-cutting contracts.
3. Add bounded native capabilities in this order: dialogs, toolbar/commands, OS drag/drop, printing/export, tray, and power lifecycle. Each needs Mock semantics, explicit capability errors, and GTK/Win32/Cocoa evidence before being called portable.
4. Keep PropertyGrid, StyledText, and WebView in feature-gated extension traits under the existing advanced-controls strategy. Use external crates for file watching, secrets, networking, archives, and media wherever the GUI abstraction does not own the behavior.

This approach preserves the project’s small shared API, converts high-value wxWidgets concepts into application-level conformance scenarios, and avoids spending scarce backend capacity duplicating upstream diagnostics or Windows-only integrations.

## Implementation Guidance

- **Objectives**: Preserve this catalog as a comparison baseline and turn only the highest-ranked unmet workflows into native + Mock conformance examples.
- **Key Tasks**: Start with wizard/validation; define the async proxy and accessibility/focus contracts; then execute the ranked bounded-capability sequence. Track upstream by pinned commit and regenerate directory/target counts before future comparisons.
- **Dependencies**: Cocoa parity for any portable claim; existing M2–M7/M11–M15 roadmap; B-091–B-099 for dialogs/toolbar; advanced-control extension traits; mature Rust crates for non-GUI services.
- **Success Criteria**: No mandatory backend API is added solely to imitate wxWidgets; each selected workflow has a shared app core, Mock walkthrough, GTK/Win32/Cocoa parity evidence, capability-failure tests, and documentation linking back to the upstream scenario it supersedes.
