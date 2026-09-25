# GTK Sample Audit

This audit compares the upstream GTK example catalog (`gtk4-demo`, GTK
widget-factory, the `gtk-rs` example suite) and the GNOME application set with
the portable surface and examples in `native-gui-rs`. It follows the method of
[`docs/audits/wxwidgets-sample-audit.md`](wxwidgets-sample-audit.md) and
[`docs/audits/qt-sample-audit.md`](qt-sample-audit.md): an example is worth adding when it
teaches a portable workflow, exposes a real API gap, or strengthens backend
conformance - not because a page exists upstream.

## Snapshot and method

- Audited on 2026-09-13 against the GTK 4 demo catalog (`gtk4-demo` page set,
  categories: accessibility, CSS, drawing, gestures, input, layout, lists,
  menus, navigation, printing, text, theming, windows), GTK widget-factory, the
  `gtk-rs` (`gtk4-rs`) example suite, and the common GNOME application set
  (calculator, clocks, calendar, text editor, nautilus, screenshot,
  system monitor, characters, font viewer, totem, epiphany, baobab, weather).
- The upstream catalog was not fetched over the network in this session; page
  and application *titles* are used instead of file paths so minor upstream
  moves do not invalidate the audit.
- GTK is also our primary reference backend, so several families that are
  "examples" upstream are test/conformance work here (accessibility, gestures,
  theming) and are mapped to their program rows rather than duplicated as demos.
- Multi-page families are assessed together.

Each family receives one disposition:

- **Covered**: an existing native-gui-rs example, widget, or tracked program
  already teaches the portable lesson.
- **Add now**: a useful native/Mock example pair (or a widget built from the
  current shared API) can be delivered without new platform services.
- **API first**: the idea is useful, but an example would otherwise require a
  backend workaround or make a portability promise the library cannot keep.
- **Defer**: primarily a GTK implementation test, platform chrome, or domain
  utility with little value as a portable GUI example.

## Findings

The GTK catalog overlaps heavily with the wxWidgets and Qt catalogs, so this
audit files only what those audits could not justify. The controls lab (B-145),
preferences (B-146), keyboard/taborder pairs (B-226), file manager, photo
gallery, and WYSIWYG/paint programs already cover the bulk of `gtk4-demo`'s
lists, menus, input, and navigation pages. The theming/accessibility pages are
tracked as programs (B-182…B-185, B-229…B-232), and the drawing pages are
conformance scenarios for the Canvas program (B-118…B-131).

The genuinely untracked gaps are:

| Proposed work | Backlog label | GTK inspiration | What it proves |
|---|---|---|---|
| Month-grid calendar widget + example pair | CAL-001 | Calendar (GtkCalendar) | GTK, Qt, and wxWidgets all ship a month grid; we only have the field-style `DatePicker`. Native `GtkCalendar` / `SysMonthCal32` / Cocoa calendar style, with Mock metadata, navigation, and day selection. |
| Editable-data demo pair | GRID-001 | Editable Cells, Column View editing | DataGrid editing already exists in the library (`GridCellEditor`, `GridCellAttr`, `GridCellEditingFinished`) but no example exercises it. The GTK backend's `Popover`/`Entry` editor path is currently untested by any example. |
| Deepened `TreeView` (hierarchy/expansion + inline editing) | TREE-001 | Tree View, Editable Cells in trees | B-039 landed TreeView as a reduced first cut (indented rows). The wx audit explicitly anticipated deepening it before a full workbench port; GTK's editable tree adds inline label editing. |
| Text input completion | INPUT-001 | Entry Completion | No completion API exists in `src/`. GTK, Qt (completer), and wxWidgets (text completer) all treat it as baseline. |
| Password/echo mode + read-only text | INPUT-002 | Entry (visibility toggle), Text View (read-only) | The wx audit flagged password/read-only as remaining gaps in the `text` family; nothing was filed. |
| Window-state persistence | WSTATE-001 | GNOME apps persist geometry/state via GSettings | Product roadmap M14 is "Planned" with no backlog row. |
| Cursor styles | CAP-024 | Cursor | No `set_cursor` API exists (only an internal Win32 link cursor). |
| Indeterminate progress/spinner | CAP-025 | Spinner, Progress Bar | `ProgressBar` is determinate-only (range/value); GTK spinner, wxWidgets gauge pulse, and Qt busy bars all offer an indefinite mode. |
| Checkable/radio menu items | CAP-027 | Menu (check/radio items) | The menu API has plain items only; View-menu toggles in our examples cannot show state. |
| Screen/region capture | CAP-026 | Screenshot (GNOME), gtk4-demo screenshot page | Capability-gated capture, also usable by the B-203 paint-evidence harness. |
| Document polish pack (undo/redo, find & replace, Open Recent) | APP-001 | Text Editor (gedit-style), GNOME Text Editor | The notepad core has none of these; WYSIWYG already proves the command/history pattern in-repo. |
| Async examples on the shipped proxy | ASYNC-003…ASYNC-006 | GNOME System Monitor, Clocks-style polling, download tools | B-149 shipped the UI-thread proxy; the wx audit recorded these follow-on examples as "still to be filed". |

No GTK-specific capability rows beyond those are filed: popovers/pages under
`gtk4-demo` map to tracked rows (B-161 popups, B-160 notifications, B-170
printing, B-171 progress dialog, B-173 media, B-175 SVG), and GTK-only chrome
(header bars, action bars) is deliberately not part of the portable surface.

## Completeness check

- Every **Add now** / **API first** row below cites an existing example or row,
  or one of the labels above.
- GTK's `access` and `css` pages are the reference implementations for
  B-182/B-205 (accessibility) and B-230 (theming) rather than new examples.
- The new rows are additive; none change existing widget behavior.

## Disposition matrix

| GTK example / family | What it demonstrates | Disposition | native-gui-rs coverage or next action |
|---|---|---|---|
| About Dialog | App metadata dialog | **Defer** | Compose from a window/alerts; a native About convention is not portable. |
| Action Bar / Header Bar | Platform chrome and dialog actions | **Defer** | Native chrome varies per platform; apps compose containers and buttons. |
| Application / Window | GtkApplication lifecycle, window basics | **Covered** | `run_until_closed`, `data_dir`, window examples; window state is WSTATE-001. |
| Builder (GtkBuilder) | Declarative UI files | **Covered** | Declarative API + WYSIWYG JSON program B-055…B-060. |
| Button / Labels / Links / Images / Pictures | Basic controls | **Covered** | Per-widget examples + controls lab B-145. |
| Calendar | Month grid and selection | **Add now** | CAL-001. |
| Clipboard | Text clipboard | **Covered** | OS clipboard B-052/B-053. |
| Color Button / Font Chooser | Picker dialogs | **API first** | ColorDialog/FontDialog programs B-091…B-097; stock art B-232. |
| Column View / List View / List Box | Model-backed list widgets | **Covered** | ListView/DataList/DataGrid examples; editing gap is GRID-001. |
| Combo Box | Selection controls | **Covered** | Controls lab + `gui_widget_combo_box`. |
| CSS pages (Basics, Multiple Backgrounds, Shadows, Pixbufs) | Styling and themes | **API first** | Theme token/application programs B-229…B-231 (screenshot evidence required). |
| Cursor | Cursor shapes | **API first** | CAP-024. |
| Dialogs (message/standard) | MessageBox/dialog semantics | **API first** | Alerts/confirm B-032; standard dialogs B-091+; progress dialog B-171. |
| Drag-and-Drop | Text/file/widget DnD | **API first** | In-app B-047 (done); files B-153 (claimed); text/custom MIME + preview B-162. |
| Drawing Area | Custom drawing | **API first** | Canvas program B-118…B-131 (B-124 native replay, B-127 damage). |
| Editable Cells | Inline editor in list/column views | **Add now** | GRID-001 (grid) and TREE-001 (tree). |
| Emoji Chooser | Emoji picker popover | **Defer** | Platform picker; no portable contract. |
| Entry | Text entry, validation, visibility | **API first** | Completion INPUT-001; password/read-only INPUT-002; validators B-147. |
| Expander / Collapsible sections | Disclosure UI | **Covered** | Preferences advanced section (`show`/`hide` + relayout). |
| File Chooser | Open/save dialogs | **Covered** | `FileChooserDialog`; folder-pick mode is PG-103. |
| Gestures | Swipe/pinch/long-press controllers | **API first** | Pen/touch/gesture contract B-172. |
| Grid / Size Groups / Layout | Layout composition | **Covered** | Taffy declarative layout; flex-wrap B-167; size groups are a layout nicety (Defer). |
| Icon Browser | Icon theme browsing | **API first** | Stock art provider B-232 (claimed). |
| Markdown | Text rendering demo | **API first** | Rich-text decision B-165; StyledText B-077…B-083 for styled text. |
| Menu / Popover | Menus, context menus, popovers | **API first** | Menus/context menus ship; checkable items CAP-027; popovers B-161. |
| Notification | Desktop notifications | **API first** | B-160 (tray/taskbar/notifications). |
| Overlay | Floating child over content | **Defer** | Compose with containers when needed; no portable overlay API planned. |
| Page Setup / Printing | Print dialogs and jobs | **API first** | Document printing B-170 (Canvas export substrate B-128). |
| Paned | Split panes | **Covered** | `SplitPane` + file manager/WYSIWYG. |
| Pickers (date/time) | Date selection | **Covered** | `DatePicker`; month grid CAL-001. |
| Progress Bar | Determinate progress | **Covered** | `ProgressBar`; indefinite mode CAP-025. |
| Rotating Text | Animation loop | **API first** | Timers/motion B-163; Canvas animation policy B-127. |
| Search Bar | Incremental search | **Covered** | Filter inputs (controls lab, file manager, photo gallery). |
| Shortcuts | Shortcut cheat-sheet window | **Defer** | Compose a window listing menu shortcuts; accelerator precedence is B-225. |
| Sidebar / Stack / Stack Sidebar | Navigation shells | **Defer** | Compose with containers + `show`/`hide`; tabs cover the portable default. |
| Slider / Spin Button | Range controls | **Covered** | Controls lab + per-widget examples. |
| Spinner | Indeterminate activity | **API first** | CAP-025. |
| Statistics | Simple charts | **API first** | Canvas chart scenario B-131. |
| Strings (Unicode) | Text handling | **Covered** | Library unit tests; no GUI lesson. |
| Tabs (Notebook) | Tabbed pages | **Covered** | `Tabs`, preferences, file-manager tabs. |
| Text View | Multiline editing | **Covered** / **API first** | `TextArea`/notepad; rich text B-165; document ops APP-001. |
| Tool Palettes | Grid of controls | **Covered** | Controls lab B-145. |
| Tooltips | Tooltip semantics | **Covered** | Tooltip API + controls lab. |
| Tree View | Hierarchy and models | **API first** | TREE-001 deepening (hierarchy/expansion/inline editing). |
| Video Player | Media playback | **API first** | B-173 optional media provider. |
| Weather | Network + JSON + drawing demo | **Defer** | Demonstrates data fetching; the async example family covers the portable lesson. |
| Accessibility (AT-SPI) | Accessible objects | **API first** | CAP-001 program B-204 (done) + GTK application B-205. |
| gtk-rs: clock | Timer updates | **API first** | B-163. |
| gtk-rs: custom widget | Custom drawing/composition | **Covered** | Canvas + containers. |
| gtk-rs: text viewer / video player / browser | App slices | **API first** | StyledText B-077, media B-173, WebView B-084. |
| GNOME Calculator | Calculator app | **Covered** | `gui_calculator` (B-033). |
| GNOME Clocks / Calendar | Timers and scheduling | **API first** / **Add now** | Timers B-163; calendar planner B-148 + widget CAL-001. |
| GNOME Text Editor | Editor shell | **API first** | StyledText B-077…B-083; document ops APP-001. |
| GNOME Files (Nautilus) | File manager | **Covered** | File-manager epic B-022…B-028. |
| GNOME Screenshot | Screen capture | **API first** | CAP-026. |
| GNOME System Monitor | Live process/CPU monitoring | **Add now** | ASYNC-002 (consumes B-149). |
| GNOME Characters / Font Viewer | Font/glyph tools | **Defer** / **API first** | Font dialog work B-096/B-097; glyph browsers deferred. |
| Totem / Epiphany | Media and browser | **API first** | B-173 and B-084…B-090. |
| Baobab / Weather | Domain utilities | **Defer** | Application-specific, no portable GUI lesson. |

## Recommended sequence

1. **GRID-001** - it exercises an implemented but example-less library path on
   Mock, GTK, and Win32, and the GTK editor path benefits most from coverage.
2. **INPUT-002** and **CAP-027** - smallest app-facing gaps.
3. **APP-001** - the notepad quality pack.
4. **INPUT-001**, then **CAL-001** (doc-first) and **TREE-001** (doc-first).
5. **ASYNC-003…006** examples on the shipped `UiProxy`.
6. **WSTATE-001**, **CAP-024**, **CAP-025**, **CAP-026** as polish capacity
   allows; **CAP-025** must map GTK to `gtk::Spinner` or the pulse style without
   silently pretending determinate.

## Guardrails for ports

- GTK is the reference backend for behavior, not the specification for the
  portable API; the shared contract must read the same on Win32 and Cocoa.
- Do not port GTK-only chrome (header bars, action bars) into the shared API.
- Stored metadata is not native behavior: new capabilities ship only with
  native mappings or typed `UnsupportedCapability` errors.
- Keep `gtk4-demo` pages that already correspond to programs (accessibility,
  CSS, printing, media) as conformance inputs to those programs instead of
  creating duplicate example binaries.
