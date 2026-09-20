# wxWidgets Sample Audit

This audit compares the upstream wxWidgets sample catalog with the portable
surface and examples in `native-gui-rs`. It is a source of ideas, not a goal to
copy wxWidgets class-for-class: an example is worth adding when it teaches a
portable workflow, exposes a real API gap, or strengthens backend conformance.

Companion audits for the other toolkit catalogs:
[`qt-sample-audit.md`](qt-sample-audit.md) and
[`gtk-sample-audit.md`](gtk-sample-audit.md). New gaps found there are filed in
the same backlog.

## Snapshot and method

- Audited on 2026-09-12 against wxWidgets `master` commit
  [`f854225f`](https://github.com/wxWidgets/wxWidgets/commit/f854225f8c6709669b9a26f1d169fea76861fe67).
- Inventory source: all 89 top-level directories in
  [`samples/`](https://github.com/wxWidgets/wxWidgets/tree/master/samples);
  the raw catalog research note behind this audit lives in
  [`research/20260912-wxwidgets-upstream-samples-catalog-research.md`](research/20260912-wxwidgets-upstream-samples-catalog-research.md).
- Descriptions were checked against the upstream
  [Samples Overview](https://github.com/wxWidgets/wxWidgets/blob/master/docs/doxygen/mainpages/samples.h)
  and [CMake sample targets](https://github.com/wxWidgets/wxWidgets/blob/master/build/cmake/samples/CMakeLists.txt).
- Multi-program families are assessed together: `dll`, `html`, `ipc`,
  `opengl`, `render`, `sockets`, and `webview` each contain more than one
  executable or scenario.

Each family receives one disposition:

- **Covered**: an existing native-gui-rs example already teaches the portable
  lesson. The implementations need not be structurally identical.
- **Add now**: a useful native/Mock example pair can be built from the current
  shared API, without platform code in the example.
- **API first**: the idea is useful, but an example would otherwise require a
  backend workaround or make a portability promise the library cannot keep.
- **Defer**: primarily a wxWidgets implementation test, obsolete facility,
  console-only utility, or platform-host integration with little value as a
  portable GUI example.

## Findings

The catalog contains seven **Add now** families, but they collapse into four
coherent example pairs instead of seven tiny demos:

| Proposed example pair | Backlog | Upstream inspiration | What it proves with today's API |
|---|---|---|---|
| `gui_controls_lab` / `mock_controls_lab` | B-145 | `widgets` | A searchable, categorized control explorer with live value/event state, programmatic updates, enable/hide controls, and one place to inspect the supported widget vocabulary. |
| `gui_preferences` / `mock_preferences` | B-146 | `config`, `preferences`, `collpane` | A tabbed settings editor with an expandable advanced section, validation, defaults, dirty state, and versioned atomic persistence under `Ui::app_data_dir()`. |
| `gui_wizard` / `mock_wizard` | B-147 | `wizard`, `validate` | A multi-step onboarding flow with Back/Next, conditional pages, per-page validation, cancellation, and a review page, composed from ordinary containers. |
| `gui_calendar_planner` / `mock_calendar_planner` | B-148 | `calendar` | Date selection driving an appointment list and detail form, demonstrating `DateChanged`, list identity, validation, and persistence without claiming a full month-grid control. |

The highest-leverage **API first** cluster is not another widget. A UI-thread
command proxy and task runner would unlock honest versions of `thread`, `exec`,
`fswatcher`, `sockets`, and `webrequest` without blocking the event loop or
letting worker threads touch `Ui` directly. B-149 records that prerequisite and
its first background-work example pair.

The drawing-related samples reinforce the existing migration-first Canvas
program: `drawing`, `erase`, `dragimag`, `svg`, and the drawing parts of
`image`, `scroll`, and `ownerdrw` should become conformance scenarios for the
retained drawing API rather than separate ad hoc backends.

## Capability gap register

Of the 45 **API first** families, 12 are unblocked by capability work already in
the backlog. The remaining 33 depend on capabilities that had no tracking; they
collapse into 23 capability items, filed as B-158-B-176 and B-182-B-185 (the
four P1 rows avoid the concurrent COCOA-00x IDs). Every row in
the disposition matrix above is therefore either covered, composable now,
traceable to an existing backlog item, or traceable to a new capability item.

### Capabilities already tracked

| Capability | Unblocks families | Backlog |
|---|---|---|
| Retained Canvas drawing, resources, damage, and export | `drawing`, `dragimag` (preview gap remains), `svg` (export) | B-118-B-131 (B-125 resources, B-128 export) |
| PropertyGrid | `propgrid` | B-071-B-076 |
| StyledText editor | `stc` | B-077-B-083 |
| Optional WebView | `webview`, `html` (general view) | B-084-B-090 |
| Color/Font dialogs and font descriptors | `dialogs` (color/font part), `font` | B-091-B-097 |
| Toolbar | `toolbar` | B-098/B-099 |
| UI-thread command proxy and async operations | `thread`, `exec`, `fswatcher`, `sockets`, `ipc`, `webrequest` | B-149 (with B-069/B-138 primitives); follow-on examples still to be filed |
| In-app row drag-and-drop and OS file payloads | `dnd` (file part) | B-047 (done), B-153 |

### Capabilities newly tracked

| Capability | Unblocks families | Backlog | Entry condition |
|---|---|---|---|
| Desktop accessibility semantics | `access` | B-182 | Native accessibility evidence per backend, not stored metadata |
| Focus, tab order, keyboard/char/IME, shortcut precedence | `keyboard`, `taborder`, `caret` | B-183 | Event-order contract and Mock fixtures; caret metrics land with B-126/B-079 |
| Localization | `internat` | B-184 | Missing-key and fallback rules defined |
| Theming, system theme, art provider | `artprov` | B-185 | Theme tokens, light/dark change events, screenshot evidence |
| Display and monitor metrics | `display` | B-158 | Multi-display Mock fixture; vocabulary shared with B-135 |
| Power and session lifecycle | `power` | B-159 | Unsupported states return capability errors |
| Tray/taskbar, notifications, notification sound | `taskbar`, `taskbarbutton`, `sound` | B-160 | Headless Mock semantics and lifecycle ownership |
| Extended window capabilities (popups, splash, shaped/effects) | `popup`, `splash`, `shaped` | B-161 | Per-capability support matrix; popup focus/accessibility rules |
| Drag-and-drop completion (text/custom MIME, drag preview) | `dnd` remainder, `dragimag` | B-162 | Extends B-153; preview uses B-125 resources |
| Motion, timers, animated images | `animate` | B-163 | Mock-deterministic timers that stop on remove/hide |
| Content/help viewer strategy | `help`, `html` sub-features, `htlbox` | B-164 | Uses optional WebView or typed renderers; no baseline HTML engine |
| Rich-text document model | `richtext` | B-165 | Scope decision on top of B-077 before any example |
| Tree-grid data widget | `treelist` | B-166 | Doc-first design note plus Mock conformance |
| Wrapping/flow layout | `wrapsizer` | B-167 | Taffy flex-wrap exposure and responsive tests |
| Docking and workspace layout | `aui` | B-168 | Demand/design gate; persistence aligned with M14 |
| Diagnostics and crash reporting | `debugrpt` | B-169 | Privacy/security review; opt-in only |
| Document printing and preview | `printing` | B-170 | Rendering substrate from B-128; platform support matrix |
| Modal progress/cancel contract | `dialogs` remainder | B-171 | Integrates with B-149 without blocking the event loop |
| Pen/stylus and touch/gesture input | `stylus`, `touchtest` | B-172 | Extends Canvas pointer events; shares vocabulary with mobile |
| Optional media playback provider | `mediaplayer` | B-173 | Evaluation with kill criteria; no baseline codecs |
| Secret store and credential access | `secretstore` | B-174 | Threat model and zeroization rules first |
| Typed image codec coverage (SVG decode and more) | `svg` remainder | B-175 | Extends B-125; raster fallback rules defined |
| Ribbon navigation model | `ribbon` | B-176 | Gated on B-099 and documented adopter demand |

Families not listed in either table are Covered, Add now, or Defer in the
disposition matrix. Update this register whenever a capability lands, a
disposition changes, or a new upstream sample family appears.

## Complete disposition matrix

| wxWidgets family | What it demonstrates | Disposition | native-gui-rs coverage or next action |
|---|---|---|---|
| `access` | Accessible objects and actions | **API first** | M7 needs roles, names, focus, actions, and backend accessibility mappings before an example can make a credible claim. |
| `animate` | Animated image control | **API first** | Needs animation/timer semantics and an animated-image resource contract; related to M12. |
| `archive` | ZIP/TAR stream processing | **Defer** | Console/domain functionality is better taught by Rust archive crates, not the GUI layer. |
| `artprov` | Stock art and replaceable icon provider | **API first** | Needs typed image resources, stock icons, DPI variants, and theme-aware lookup under M11. |
| `aui` | Docking, panes, detachable notebooks, saved layouts | **API first** | Tabs and SplitPane cover static composition; docking/floating and layout persistence need a designed window-management API. |
| `calendar` | Calendar selection and notifications | **Add now** | Build a planner around the existing `DatePicker`; do not imply month-grid parity. |
| `caret` | Explicit caret creation and movement | **API first** | Relevant to custom editors, but requires focus, IME, text metrics, and Canvas accessibility contracts. |
| `collpane` | Collapsible pane | **Add now** | Compose a disclosure button with `show`/`hide` and relayout inside the preferences example. |
| `combo` | Combo-box variants and owner-drawn choices | **Covered** | `gui_widget_combo_box` covers portable selection; owner drawing belongs to typed/custom rendering work. |
| `config` | Platform-independent preferences persistence | **Add now** | Add versioned application settings using `app_data_dir`; keep persistence in a shared core. |
| `console` | Non-GUI wx application plumbing | **Defer** | Outside the purpose of native-gui-rs examples. |
| `dataview` | Model-backed tabular/tree data views | **Covered** | Interactive DataGrid and file-manager examples cover model projection, sorting, filtering, selection, and activation. |
| `debugrpt` | Crash reports and upload | **API first** | Needs a diagnostics/crash-reporting service and explicit privacy/security policy, not backend-specific example code. |
| `dialogs` | Common native dialogs and progress dialogs | **API first** | File chooser, alerts, and confirm dialogs exist; ColorDialog/FontDialog are tracked by B-091, and progress/cancel needs a modal task contract. |
| `dialup` | Legacy dial-up connection management | **Defer** | Obsolete and not a useful cross-platform GUI abstraction target. |
| `display` | Monitor enumeration and geometry | **Covered** | Delivered by CAP-005 (B-158): `Ui::displays`/`primary_display` + `DisplayCapabilities` with the typed `UnsupportedCapability` fallback, Win32 enumeration with runtime evidence, a deterministic Mock fixture, and `UiEvent::DisplayChanged` on DPI changes; the GTK lane now enumerates monitors and reports changes (B-383) and the Cocoa lane is tracked by B-516. |
| `dll` | Hosting wx UI from a foreign Windows process | **Defer** | Windows-specific embedding and ABI ownership are separate integration guidance, not a portable example. |
| `dnd` | Clipboard plus text/file/custom drag and drop | **API first** | File manager covers in-app row drag and text clipboard; OS file/text/custom MIME transfer remains an M13 capability gap. |
| `docview` | Document/view application architecture | **Covered** | Notepad and WYSIWYG shared cores already separate documents, commands, persistence, and native shells idiomatically in Rust. |
| `dragimag` | Drag feedback images | **API first** | Requires OS drag sessions and portable drag-preview resources after full drag-and-drop support. |
| `drawing` | Immediate 2D drawing primitives | **API first** | Covered by the B-118 migration-first Canvas epic; add its scenarios there rather than bypassing the retained scene contract. |
| `erase` | Background erase and repaint behavior | **Defer** | This is backend conformance for B-119, not a user-facing example. |
| `event` | Event binding, dispatch, and handler changes | **Covered** | `gui_event_dispatch`, callbacks, Mock event injection, and `Ui::activate` cover the portable event model. |
| `except` | C++ exception boundaries | **Defer** | Rust `Result`, panic containment, and backend FFI tests are the relevant mechanisms. |
| `exec` | Sync/async process execution and captured output | **Covered** | Delivered as ASYNC-003 (B-270): `gui_process_monitor`/`mock_process_monitor` run a cancellable process monitor behind a `ProcessSource` trait — a real `std::process` child on the native lane, a scripted double under test. |
| `font` | Font enumeration, mapping, and character display | **API first** | FontDialog and portable font descriptors are tracked by B-096/B-097; enumeration needs capability semantics. |
| `fswatcher` | Filesystem change notifications | **API first** | Add after the UI-thread command proxy, then use a proven watcher crate in a live folder-monitor example. |
| `grid` | Editable and formatted grid control | **Covered** | `gui_widget_data_grid` is already interactive; deepen it as DataGrid phases and native parity mature. |
| `help` | Native/HTML help controller | **API first** | Requires a help/content viewer decision, likely consuming optional WebView rather than a bespoke HTML engine. |
| `htlbox` | HTML-rendered list rows | **API first** | Prefer typed rich cells/renderers; do not make arbitrary HTML a baseline list dependency. |
| `html` | HTML view, help, virtual pages, archives, printing | **API first** | Optional WebView covers general content; help, virtual resources, and printing need separate typed services. |
| `image` | Image codecs, transforms, save/load, raw pixels | **Covered** | `gui_widget_image` covers display. Editing/codec/export scenarios belong to typed image resources and Canvas, not the widget itself. |
| `internat` | Message localization | **API first** | M6 needs locale injection, translation lookup, formatting, runtime behavior, and test fixtures first. |
| `ipc` | Client/server IPC and connection events | **API first** | Use a Rust IPC crate after the UI-thread command proxy; keep transport outside the GUI abstraction. |
| `joytest` | Joystick events | **Defer** | Device input is better supplied by a dedicated crate unless concrete adopters require GUI-level routing. |
| `keyboard` | Raw keys, characters, and accelerator precedence | **API first** | Canvas key events are too narrow; M7 needs general focus, key, text/IME, and shortcut precedence contracts. |
| `layout` | Constraints, box layout, and notebook layout | **Covered** | Taffy-backed declarative layout, layout roots, containers, and `gui_declarative_demo` cover the portable lesson. |
| `listctrl` | List/icon/report modes and large-list timing | **Covered** | ListView/DataGrid examples cover portable row views; icon modes and virtualization should extend those APIs only when justified. |
| `mdi` | Multiple-document interface windows | **Defer** | Tabs and document models are the portable default; classic MDI is platform-specific and declining. |
| `mediaplayer` | Audio/video playback control | **API first** | Needs an optional media provider, lifecycle, codecs/capabilities, async events, and native hosting contract. |
| `menu` | Menu bars, submenus, items, and shortcuts | **Covered** | `gui_menu_example` plus app menus and context menus cover the current contract. |
| `mfc` | Mixing wxWidgets and MFC | **Defer** | Framework-specific Windows interop is outside the shared example catalog. |
| `minimal` | Smallest native application | **Covered** | `gui_widget_window` and `gui_widget_button` are the minimal starting points. |
| `nativdlg` | Embedding a raw Windows dialog resource | **Defer** | Conflicts with the backend-agnostic example rule. |
| `notebook` | Notebook/listbook/choicebook/treebook/toolbook variants | **Covered** | Tabs and the file manager demonstrate portable pages; the other navigation styles can be composed or added only with adopter demand. |
| `oleauto` | Windows OLE automation | **Defer** | Use a Windows integration crate in application code; it has no GTK/Cocoa equivalent. |
| `opengl` | Four hardware-accelerated 3D samples | **Covered** | VulkanCanvas and `gui_vulkan_paint` already demonstrate the portable native-surface boundary and animated 3D rendering. |
| `ownerdrw` | Owner-drawn menus and list controls | **Defer** | Arbitrary overpainting of native controls is intentionally non-portable; use Canvas or future typed cell renderers. |
| `popup` | Transient popup windows | **API first** | Context menus exist, but anchored transient windows need focus-dismissal, placement, ownership, and accessibility semantics. |
| `power` | Suspend/resume and power-state events | **API first** | Add a platform lifecycle/power service with explicit capabilities before a monitor example. |
| `preferences` | Platform preferences editor | **Add now** | A portable tabbed settings app can be composed now; native preference-window conventions may remain backend capabilities. |
| `printing` | Print setup, preview, and document printing | **API first** | B-128 tracks target-independent rendering/export; printer dialogs and paginated jobs need a separate capability layer. |
| `propgrid` | Typed hierarchical property editor | **API first** | The PropertyGrid program is tracked by B-071 through B-076. |
| `regtest` | Windows registry access | **Defer** | The portable settings example should use application data; raw registry access is not a shared GUI concern. |
| `render` | Replacing the toolkit renderer with a plugin | **Defer** | Native-gui-rs intentionally preserves native controls; theme tokens and Canvas renderers are the portable extension points. |
| `ribbon` | Ribbon bar, pages, groups, and tools | **API first** | Consider only after Toolbar ships and adopter demand justifies the larger navigation model. |
| `richtext` | Rich text editing, formatting, files, and printing | **API first** | Coordinate with the StyledText program B-077 through B-083; do not fake rich text with `TextArea`. |
| `sashtest` | Sash-managed panes | **Covered** | `SplitPane` is the portable replacement and has native/Mock examples. |
| `scroll` | Scrolled child content and drawing optimization | **Covered** | Scrollable containers are demonstrated; Canvas damage/repaint optimization belongs to B-127. |
| `secretstore` | OS credential storage | **API first** | A useful optional platform service, but it needs threat modeling, zeroization/lifetime rules, and a proven provider crate first. |
| `shaped` | Non-rectangular/translucent windows and show effects | **API first** | Low-priority window capabilities; require explicit per-backend support rather than silent approximation. |
| `sockets` | Event-driven TCP client/server and URL fetch | **API first** | Transport belongs in Rust networking crates; a chat example becomes useful after the UI-thread command proxy exists. |
| `sound` | Simple notification audio | **API first** | Needs a small optional audio/notification capability with resource and lifecycle semantics. |
| `splash` | Splash screen window | **API first** | Requires undecorated/always-on-top window options, timer/task readiness, and accessible startup behavior. |
| `splitter` | Resizable two-pane window | **Covered** | `gui_widget_split_pane`, file manager, and WYSIWYG use the shared SplitPane. |
| `statbar` | Multi-field status bar with controls | **Covered** | Existing apps use ordinary labels/containers as portable status regions; add a widget only if native field behavior is required. |
| `stc` | Scintilla-based code editor and minimap | **API first** | The StyledText program is tracked by B-077 through B-083. |
| `stylus` | Pen pressure, tilt, rotation, and stylus events | **API first** | Extend Canvas pointer events with typed pen capabilities and device metadata only after desktop pointer semantics are stable. |
| `svg` | SVG drawing/export | **API first** | B-128 tracks vector export; SVG image decoding belongs to typed image-resource capabilities. |
| `taborder` | Focus traversal and programmatic tab order | **API first** | M7 must define focusability, order, focus movement, and accessible keyboard behavior first. |
| `taskbar` | System tray/taskbar icon and menu | **API first** | A high-value optional desktop service needing lifecycle, notifications, menus, and headless Mock semantics. |
| `taskbarbutton` | Windows taskbar progress/thumb buttons | **API first** | Keep as an explicit Windows capability extension after a portable taskbar service, not a baseline promise. |
| `text` | Text variants, key events, clipboard, and tooltips | **Covered** | TextInput, TextArea, Notepad, clipboard, submit events, and tooltips cover the main portable workflow; password/read-only modes remain gaps. |
| `thread` | Worker threads communicating with the UI thread | **API first** | Highest-priority prerequisite: implement M4's sendable UI command proxy, cancellation, teardown, and ordering contract. |
| `toolbar` | Stateful tools, embedded controls, and updates | **API first** | Toolbar is tracked by B-091/B-098/B-099. |
| `touchtest` | Multitouch gestures and touch events | **API first** | Canvas pointer input lacks contact IDs and gesture semantics; design this with stylus and mobile input work. |
| `treectrl` | Dynamic tree mutation, sorting, expansion, and events | **Covered** | TreeView and file manager cover hierarchy/selection, but native expansion and incremental mutation should deepen the widget before a full workbench port. |
| `treelist` | Hierarchical multi-column data | **API first** | Needs a tree-grid model or explicit composition contract; neither indented TreeView rows nor a flat DataGrid is equivalent. |
| `typetest` | wxWidgets type diagnostics | **Defer** | Upstream itself identifies this as test-like; Rust type behavior belongs in unit tests. |
| `uiaction` | Programmatic UI input simulation | **Covered** | `Ui::activate` and Mock event injection cover deterministic shared tests; OS-level automation belongs to external test tooling. |
| `validate` | Data transfer and field validation | **Add now** | Demonstrate a pure-Rust form model with field errors, disabled Next/Save, and native/Mock parity. |
| `vscroll` | Variable/virtual scrolling | **Covered** | Scroll containers and model-backed DataGrid establish the current path; benchmarked virtualization should evolve data widgets, not spawn a special example API. |
| `webrequest` | Async HTTP, streaming, download progress | **API first** | After the UI-thread proxy, build a download manager with a proven HTTP client and cancellation. |
| `webview` | Embedded browser and advanced navigation | **API first** | The optional WebView program is tracked by B-084 through B-090. |
| `widgets` | Interactive catalog of most controls | **Add now** | Individual pairs exist, but a unified controls lab would materially improve discovery and manual parity testing. |
| `wizard` | Conditional multi-page workflow and validation | **Add now** | Compose pages with containers and lifecycle APIs; keep the state machine in a shared core. |
| `wrapsizer` | Wrapping flow layout | **API first** | Expose a stable flex-wrap/alignment API and responsive tests before demonstrating it. |
| `xrc` | Declarative UI resources and runtime loading | **Covered** | `gui_declarative_demo` and WYSIWYG versioned JSON cover native-gui-rs's typed/declarative direction. |
| `xti` | Extended runtime type information | **Defer** | Rust traits/serde and the WYSIWYG schema are the relevant mechanisms; a GUI sample would not teach a portable user workflow. |

## Recommended sequence

1. Build B-145 (`gui_controls_lab`) first. It reuses only existing widget APIs and gives
   every later backend change a high-density manual smoke surface.
2. Build B-146 (`gui_preferences`) next. It combines three upstream ideas into one
   realistic app and exercises persistence, dirty state, validation, tabs, and
   dynamic visibility.
3. Build B-147 (`gui_wizard`) and B-148 (`gui_calendar_planner`) as shared-core
  native/Mock pairs. Keep them application examples, not new widget kinds.
4. Prioritize B-149, the M4 UI-thread command proxy. Its first process or
  download example establishes the architecture for filesystem, network, and
  worker-thread variants.
5. Continue the already-planned Toolbar, PropertyGrid, StyledText, WebView, and
   Canvas programs instead of creating examples that pretend those APIs exist.

## Guardrails for ports

- Port the lesson, not wxWidgets' class hierarchy or names.
- Every stateful application gets a backend-agnostic core and a Mock walkthrough.
- Example code uses only shared `Ui`/`Backend` APIs; platform work lands in the
  library with Mock, GTK, and Win32 parity first.
- Prefer one coherent app that covers several related upstream samples over a
  collection of nearly identical binaries.
- Do not count stored metadata as native behavior: screenshots or native event
  evidence are required for drawing, input, accessibility, and system services.

## Coverage refresh - 2026-09-13

Several families in the disposition matrix have progressed since the
2026-09-12 snapshot; the matrix above is preserved as the audit record.

- `keyboard` and `taborder` are now **Covered**: focus/tab-order (B-223),
  native focus (B-224), keyboard/IME/shortcut precedence (B-225), and the
  `gui_keyboard`/`gui_taborder` + Mock example pairs (B-226) all landed.
- `internat` is implemented (B-184) with the `mock_i18n` walkthrough; a native
  locale-switcher example remains unfiled.
- `access` is partially delivered: the portable model (B-204) and the Win32
  bridge (B-206/B-221) landed; GTK/Cocoa application and the example pair
  remain in B-205/B-207/B-208.
- `artprov`/theming: theme tokens, native application, and system light/dark
  detection landed (B-229…B-231); the stock-art provider and its example are
  B-232 (claimed).
- `thread`/`exec`/`fswatcher`/`sockets`/`webrequest`: the UI-thread proxy
  shipped (B-149); ASYNC-003 delivered the `exec` follow-on as
  `gui_process_monitor`/`mock_process_monitor` (B-270), and the remaining
  follow-on examples stay filed as ASYNC-004…ASYNC-006 in `docs/backlog.md`
  (filed from the Qt/GTK audits).
- `calendar` now has both levels: the B-148 planner application pair and the
  month-grid widget CAL-001.
- `text` remaining gaps (password/read-only modes) are filed as INPUT-002;
  text completion is INPUT-001.
- `dialogs` color/font parts remain tracked by B-091…B-097.
