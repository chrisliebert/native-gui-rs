# Widget Reference

This document is a detailed reference for every shared `WidgetKind` in `native-gui-rs`.

It covers:
- Purpose and common usage.
- Supported options (metadata and `Ui` setter APIs).
- Emitted events (`UiEvent`).
- Example source file.

Screenshots are not embedded here: every widget capture, with per-lane status,
lives in the single [Screenshot Gallery](screenshot-gallery.md#core-widget-matrix),
produced by `scripts/capture_gui_widget_screenshots.sh` and the per-platform
capture scripts.

## Shared option model

Most widgets can use these shared APIs:
- `Ui::set_size(widget_id, width, height)`
- `Ui::set_position(widget_id, x, y)`
- `Ui::set_background_color(widget_id, Color::rgb(r, g, b))` — GTK paints via CSS, Win32 paints child controls via `WM_CTLCOLOR*` brush props (B-011) and flips push buttons to owner-draw so the face actually paints (B-360), Mock records the color.
- `Ui::set_text(widget_id, text)`

Widget lifecycle APIs (all widgets, all backends):
- `Ui::create(kind, text)` — the terse constructor; `Ui::create_with_spec(spec)` (B-400) takes a builder-built `WidgetSpec` and applies every field at creation (toolbar rows and orientation, geometry, colours, accessibility, focusability), which is how creation-time-only state — Win32 `CCS_VERT` for a vertical `Toolbar` — is reachable; the registry stamps the id (`spec.id` is a placeholder) and a refused kind leaves nothing registered
- `Ui::hide(widget_id)` — hides a widget without removing it (`Ui::show(...)` shows it again)
- `Ui::remove(widget_id)` — removes a widget and, recursively, its descendants
- `Ui::set_enabled(widget_id, enabled)` — enables/disables interaction (`WidgetSpec::enabled` records the state)
- `Ui::app_data_dir()` — platform app-data directory (XDG data home / `%APPDATA%` / temp dir on Mock) for persisting app state

Widget-family-specific APIs:
- Checkable: `Ui::set_checked(...)`
- Numeric/range: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`
- Selection: `Ui::set_selected_index(...)`, `Ui::clear_selection(...)` — `clear_selection` clears the shared state and forwards to lanes that implement `Backend::clear_selection` (Mock today; native lane keyed apply is B-524)
- Data views: `Ui::set_data_list_items(...)`, `Ui::set_data_grid_rows(...)`, `Ui::set_rows_keyed(...)` — keyed row updates by `RowKey` (DX-009, [Keyed row updates](#keyed-row-updates-dx-009))
- Clipboard: `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)` — works on `DataList`/`ListView`/`DataGrid` and text widgets (`TextInput`/`TextArea`/`Label`); GTK and Win32 route through the OS clipboard (Win32 `CF_UNICODETEXT` via `OpenClipboard`/`GlobalAlloc`, B-053), with an in-memory `Ui` mirror fallback
- Containers/layout: `Ui::set_container_direction(...)`, `Ui::set_container_scroll(...)`
- Dialog/image/date/link: `Ui::set_alert_level(...)`, `Ui::set_image_source(...)`, `Ui::set_date_value(...)`, `Ui::set_link_url(...)`
- Tooltips: `Ui::set_tooltip(...)` (Mock/GTK/Win32 paint natively; Win32 uses per-widget `TOOLTIPS_CLASSW` controls, B-051 — compile-verified on Windows CI)
- Accessibility: `Ui::set_accessible_name(...)`, `Ui::set_accessible_description(...)`, `Ui::accessibility(...)` — see [Accessibility metadata](#accessibility-metadata) (CAP-001a)

Event surface (`UiEvent`) relevant to widgets:
- `Clicked`
- `Toggled`
- `TextChanged`
- `TextSubmitted` (TextInput, Enter pressed)
- `SelectionChanged` — carries `selected: Option<String>` plus `index: Option<usize>`; prefer `index` for row identity (titles are not unique)
- `Activated` — `{ widget_id, index }` row/line activation (double-click on `ListView`/`DataList`/`TreeView` rows and `DataGrid` lines)
- `ValueChanged`
- `DateChanged`
- `LinkActivated`
- `ProgressChanged`
- `PointerDown`, `PointerMove`, `PointerUp` — Canvas pointer input with local coordinates and button identity.
- `KeyDown`, `KeyUp` — raw keyboard input on any backend-owned widget with key name and modifier state (CAP-002c; was Canvas-only from B-058).
- `Char` — committed text (direct typing or IME result), one event per commit.
- `CompositionChanged` — IME preedit lifecycle: `Some(preedit)` while composing, one `None` when the composition ends.

Blocking dispatch: `Ui::wait_event()` blocks inside the platform event system
(GTK main context / Win32 `GetMessageW`) until the next event, then returns it
after running the layout-root and callback hooks; `Ui::poll_event()` stays
non-blocking for legacy busy loops.

Handler-context runners (DX-003): `Ui::run_until_closed_with(|ui, event| ...)`
and `Ui::dispatch_events_with(|ui, event| ...)` deliver `&mut Ui` to the
handler so widgets can be updated inline. Registered `Ui::on_*` callbacks run
before the handler for the same event, exactly like the `FnMut(UiEvent)`
variants; a handler may call any `Ui` API (re-entering a runner is prevented by
the borrow); events produced by a handler are queued and delivered on later
iterations, never dropped. Handlers return `LoopFlow::{Continue, Exit}` —
`Exit` stops `run_until_closed_with` (or the current `dispatch_events_with`
drain) early; `WindowClosed` always stops the loop after the handler sees it.
The `app` bootstrap (`app::run`) builds on this runner and mirrors the flow as
`app::AppFlow`.

Event routes (DX-004): `Routes<M>` maps events on registered widget/menu ids
to application-defined messages, so apps answer typed messages instead of
matching `UiEvent` variants and comparing ids. Register fixed messages with
`Routes::on`/`on_menu` and payload-bearing events with
`on_event`/`on_menu_event`; `translate` matches menu selections by
`MenuItemId` first and every other widget-addressed event by `WidgetId`.
Routing is ignore-by-default (no route, or a mapper returning `None`, drops
the event) and re-registering an id replaces the earlier route.
`Ui::run_routed` / `Ui::dispatch_routed` pair the table with the handler
runners: registered `Ui::on_*` callbacks still fire before translation, a
callback and a matching route both run for the same event, and the handler
receives the typed message with `&mut Ui` plus `LoopFlow` control. The todo
board core is the reference adopter (`examples/common/todo_board.rs`:
`BoardMessage` + `build_routes`).

Retained widget bindings (DX-005): `Bindings` memoizes the last value written
per widget and performs the `Ui::set_*` call only when the value changed, so a
render pass that syncs the model unconditionally performs zero native work
when nothing changed. Five writers cover the common properties — `text`,
`checked`, `value`, `enabled`, `rows` — each returning whether it actually
wrote, with `writes()`/`skipped()` counters for tests. The flow is one-way
(model → widget); `Bindings::clear()` forgets the cache to force a full
rewrite after out-of-band widget changes. Two-way text binding stays
unshipped until the IME echo rules (B-016/B-225/B-228) settle. The todo board
core is the reference adopter: its former per-column dirty flags are now
`Bindings`, with `mock_todo_board` asserting zero idle writes before and after
mutations.

## Accessibility metadata

Every widget carries portable accessibility metadata (CAP-001):
- `WidgetSpec.accessibility: AccessibilitySpec { name, description, role }` — the role is derived from the widget kind at creation time (`AccessibleRole::for_kind`); `name`/`description` start empty and native mappings fall back to the control's visible text where the platform derives one.
- `Ui::set_accessible_name(widget_id, name)` / `Ui::set_accessible_description(widget_id, description)` — update the shared spec and forward to the backend.
- `Ui::accessibility(widget_id) -> Option<&AccessibilitySpec>` — read-only access to the metadata.
- `WidgetSpec::with_accessible_name(...)` / `with_accessible_description(...)` — builders for declarative specs.
- `AccessibilityState::of(&WidgetSpec)` derives `enabled`/`checked`/`selected` at announcement time; `AccessibleRole::default_actions()` reports the action vocabulary (`press`, `toggle`, `increment`, `decrement`, `expand`, `collapse`, `open`, `select`).

Backend contract: `Backend::set_accessible_name`/`set_accessible_description` default to a typed `GuiError::UnsupportedCapability` — a backend without a native accessibility bridge fails loudly instead of silently ignoring the request. Mock stores the metadata; Win32 serves it through `WM_GETOBJECT`/`IAccessible` for every widget kind — the backend-owned window classes answer directly (B-206) and the standard controls are subclassed to serve the same shared metadata, with parent/sibling navigation and location resolved through window handles while the system standard object keeps providing children, values, and default actions (B-221); Cocoa applies the metadata through the `NSAccessibility` selectors for every mapped widget (`setAccessibilityLabel:`/`setAccessibilityHelp:` on create and on update, plus `setAccessibilityRole:` where AppKit derives no honest role — B-207, live macOS smoke pending); GTK applies `Label` and `Description` through `gtk::Accessible::update_property` at creation and through the live setters, with AT-SPI tree evidence captured in [`docs/accessibility/gtk-atspi-2026-09-19.txt`](accessibility/gtk-atspi-2026-09-19.txt) (B-205). GTK drawing areas are the documented exception: `Canvas` and `VulkanCanvas` have no accessible implementation upstream, so creation skips the silent no-op write and the live setters return the typed `GuiError::UnsupportedCapability` (B-499).

Example pair: `gui_access` / `mock_access` label a form's controls with accessible names/descriptions and render the live inspector readout — role, announced name, projected state, and the role's action vocabulary — with the Delete row flipping between available and unavailable as the disable toggle drives `set_enabled`; the Mock walkthrough is the CI oracle for the metadata and state-projection rules.

## Focus and tab order

Portable focus model (CAP-002):
- `Ui::set_focusable(widget_id, focusable)` — overrides the per-kind focusability default (`WidgetSpec.focusable`).
- `Ui::is_focusable(widget_id) -> Option<bool>` — resolved focusability (explicit override, else the per-kind default).
- `Ui::focus(widget_id)` / `Ui::focused() -> Option<WidgetId>` — programmatic focus and the current focus record.
- `Ui::focus_order() -> Vec<WidgetId>` — tab order: focusable widgets whose own and ancestors' `enabled` flags allow input, in creation order.
- `Ui::focus_next()` / `Ui::focus_previous()` — wrap-around traversal; returns the newly focused widget, or `None` when nothing is focusable.
- `UiEvent::FocusChanged { widget_id, focused }` — focus transitions (Mock and Win32 report every programmatic focus change; GTK/Cocoa emit the focus-in/out transitions they observe).

Backend contract: `Backend::set_focus`/`set_focusable` default to a typed `GuiError::UnsupportedCapability`, so a backend without a focus mapping fails loudly. Win32 applies `SetFocus`/`WS_TABSTOP` and bridges `WM_SETFOCUS`/`WM_KILLFOCUS` into `FocusChanged` (runtime-tested), GTK applies `set_can_focus`/`grab_focus` and reports `GtkEventControllerFocus` enter/leave, and Cocoa checks `acceptsFirstResponder` and calls `makeFirstResponder:` — the GTK and macOS lanes are compile-verified and await their CI smoke evidence (B-224). Removing the focused widget clears the focus record.

Example pair: `gui_taborder` / `mock_taborder` demonstrate creation-order traversal, disabled-widget and disabled-subtree skipping, `set_focusable(false)` overrides, wrap-around in both directions, focus gain/loss logging, and focus removal; the Mock walkthrough is the CI oracle for the traversal rules.

## Keyboard, char, IME, and accelerator precedence

Portable keyboard contract (CAP-002c, B-225):
- `UiEvent::KeyDown` / `KeyUp { widget_id, key, ctrl, shift, alt }` — raw strokes for every focusable widget the backend owns; `key` is a backend-defined logical name, not committed text.
- `UiEvent::Char { widget_id, text }` — committed text. One event per commit, potentially several scalars (IME result, dead-key sequence); control characters never surface.
- `UiEvent::CompositionChanged { widget_id, text: Option<String> }` — IME composition lifecycle. `Some(preedit)` (possibly empty at start) while composing, de-duplicated against the previous preedit; one `None` ends the composition for both commits and cancels.

Ordering contract: a text-producing stroke reports `KeyDown` → `Char` → `KeyUp`. IME commits may arrive without a preceding `KeyDown` (candidate chosen with the pointer); the relative order of a commit `Char` and the ending `CompositionChanged(None)` is platform-defined (Win32 commits first, GTK clears the preedit first), so apps must not depend on it.

Accelerator precedence: a registered menu accelerator claims its stroke — the app receives `MenuItemSelected` and no `KeyDown`/`Char` for it, and the would-be character is dropped; the `KeyUp` still arrives so apps can clear pressed-key state. Unclaimed strokes reach the focused widget.

Backend coverage: Win32 bridges `WM_KEYDOWN`/`WM_KEYUP` (and the `WM_SYS*` variants) from both the backend-owned windows and the standard-control subclass, joins surrogate-pair `WM_CHAR` into one `Char`, and reads IME preedits through `ImmGetCompositionStringW` at pump time (runtime-tested with `keyboard_text_input_follows_the_ordering_contract`, `menu_accelerators_take_precedence_over_widget_keys`, `ime_composition_lifecycle_reports_preedit_and_end`); GTK attaches a capture-phase `EventControllerKey` to focusable widgets - capture so a text control's input context cannot consume a typed press before the lane reports it - bridges the canvas `IMMulticontext` commit/preedit signals, and resolves registered accelerators itself so a claimed stroke never surfaces as `KeyDown` (runtime-tested with `real_x_keyboard_strokes_follow_ordering_and_accelerator_precedence` over real X events, plus the focus and IME-commit smokes); Cocoa reports the canvas `keyDown:`/`keyUp:` plus its committed characters, with full `NSTextInputClient` IME coverage still to come (B-155). The macOS lane carries implementation only and awaits its CI smoke; standard text controls also report committed text through `Char` (B-228): Win32 snapshots the IME result string (`GCS_RESULTSTR`) in the standard-control subclass — where `Edit`/`TextArea` handle compositions internally and never emit `WM_CHAR` for them, while direct typing keeps its single `WM_CHAR` path — and GTK observes the widget's own `IMMulticontext` through its internal `EventControllerKey`, so no second context is installed; `TextChanged` remains the value-level signal. The Mock oracle is `tests/functional_flow.rs::functional_keyboard_text_and_ime_events_preserve_contract`.

Example pair: `gui_keyboard` / `mock_keyboard` show the live stream — `KeyDown` → `Char` → `KeyUp`, preedits and commits, the guard rules (duplicate composition end marker, stray `KeyUp`), and the rendered counters; the Mock walkthrough pushes the same streams through the real `MockBackend` queue.

Caret contract (documentation only): caret geometry for custom editors is owned by the text/Canvas work — `Canvas` text layout (B-126) and `StyledText` (B-079) supply caret position and metrics; the keyboard events above are the input half, and no caret engine or caret event exists in the shared API yet.

## Theme tokens

Portable theming model (CAP-004):
- `Ui::set_theme(theme)` / `Ui::set_theme_mode(ThemeMode::Light | ThemeMode::Dark)` — replaces the active resolved token set; `Ui::theme()` / `Ui::theme_mode()` read it back.
- `Theme` tokens: `colors` (background, surface, text, text_muted, accent, border, warning, error), `spacing` (xs/sm/md/lg/xl in logical pixels), `typography` (body/label/title/heading sizes in points). `Theme::light()`/`Theme::dark()` are the built-in sets; `Theme::for_mode` resolves one.
- Per-widget overrides: `Ui::set_theme_override(widget_id, ThemeOverride::{Background, Foreground, Padding, FontSize})`, `Ui::theme_overrides(widget_id)`, `Ui::clear_theme_overrides(widget_id)`.

Backend contract: `Backend::set_theme`/`set_theme_override`/`clear_theme_overrides` default to a typed `GuiError::UnsupportedCapability`, so backends without a mapping fail loudly; `MockBackend` records the resolved theme and overrides. Native application (B-230):
- **GTK**: one display `CssProvider` is rebuilt from the tokens — window/surface/text/border colors, `font-size` for typography, and padding rules for the spacing scale, plus `.ngrs-{title,heading,muted,accent,warning,error}` utility classes. Overrides become per-widget CSS classes and `clear_theme_overrides` removes them.
- **Win32**: the window fills from a theme brush in `WM_ERASEBKGND`, controls answer `WM_CTLCOLOR*` with the theme text/surface colors (static labels inherit the nearest themed ancestor's brush), typography becomes the control font, and windows get the immersive dark title bar where the OS supports it. `ThemeOverride::{Background, Foreground, FontSize}` map to brushes, text color, and fonts; `Padding` reports `UnsupportedCapability` (windowed controls have no portable padding knob).
- **Cocoa**: the window background takes the theme `NSColor`, the app adopts `NSAppearanceNameAqua`/`NSAppearanceNameDarkAqua`, text controls take `setTextColor:`/`setFont:`, and overrides layer on top; `Padding` reports `UnsupportedCapability`.

The backends re-apply recorded per-widget overrides after a theme or mode switch, so switching modes never clobbers them. Styling example: `examples/gui_widget_theme.rs` applies the dark theme at startup, switches modes from a button, and shows foreground, font-size, and background overrides.

System light/dark detection (CAP-004c):
- `Ui::theme_capabilities()` returns `ThemeCapabilities { system_detection, change_events }`. A backend without detection reports `ThemeCapabilities::none()` (the trait default) and `Ui::system_theme_mode()` returns `None` instead of guessing.
- `Ui::system_theme_mode()` reads the OS preference: Win32 `AppsUseLightTheme` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, GTK `gtk-theme-name` / `gtk-application-prefer-dark-theme`, Cocoa `NSApp.effectiveAppearance`. The Mock never reads the OS: `MockBackend::inject_system_theme_mode(mode)` records a mode, flips the capability flags on, and queues the transition event.
- `UiEvent::ThemeChanged { mode }` reports real light/dark transitions (backends de-duplicate): Win32 re-reads the registry on `WM_SETTINGCHANGE`, GTK listens to `gtk-theme-name` / `gtk-application-prefer-dark-theme` notifications, and Cocoa observes `AppleInterfaceThemeChangedNotification`. The event is informational — the active `Theme` is unchanged until the app decides to follow the system with `Ui::set_theme_mode`.

## Stock art and icon provider (CAP-004d)

Role-based icon lookup with DPI variants and theme-aware resolution:

- `IconRole` — 24 portable stock roles (`New`, `Open`, `Save`, `Close`, `Delete`, `Copy`, `Paste`, `Undo`, `Redo`, `Refresh`, `Search`, `Preferences`, `Home`, `Folder`, `File`, `Information`, `Warning`, `Error`, `Question`, `Help`, `Play`, `Stop`, `NavigateUp`, `Application`), each with a stable `as_str()` identifier, a freedesktop `xdg_name()`, and a deterministic portable glyph. `IconRole::ALL` is the enumeration canary for coverage tests.
- `IconSize` — DPI variants `Small` (16 logical px) and `Large` (32 logical px); `pixels()` returns the base edge.
- `Ui::stock_icon(role, size)` / `Ui::stock_icon_at_scale(role, size, scale)` — resolve a portable raster (`StockIcon { role, size, mode, scale, source, width, height, pixels }`). The palette follows the active theme mode (severity roles use `warning`/`error`, actions use `accent`, structure uses `text`, cut-outs use `surface`), so light and dark mode yield different pixels from the same role; `scale` models the display density (1 = 96 dpi, clamped to 1..=4) and the raster edge is `size.pixels() * scale`. Rendering is deterministic and dependency-free.
- `StockIcon::to_bmp(background)` — encodes the raster as a 24-bit BMP with straight alpha composited over `background`; `Image` widgets decode BMP on every lane, which is the bridge to `Ui::set_image_source` until typed image resources accept pixels directly.
- `Ui::native_stock_icon(role, size)` — the lane's OS-native tier: Win32 resolves `Application`/`Error`/`Question`/`Warning`/`Information` through `LoadImageW` + `GetIconInfo` (color/mask bitmaps composed to RGBA), GTK looks the role's `xdg_name()` up in the icon theme, and Cocoa maps `Application`/`Folder`/`Information`/`Warning` to `NSImageName*` assets. Lanes without a mapping for a role return the typed `GuiError::UnsupportedCapability` with the role and size in the message — never a fabricated placeholder; the portable renderer covers every role on every lane.
- `Ui::art_capabilities()` — `ArtCapabilities { native_icons, dpi_variants, theme_aware }`, describing the native tier only (the trait default is `none()`; Mock and headless lanes report no OS art). `theme_aware` is `false` where system art ignores the application `ThemeMode`.

Example pair: `gui_artprov` / `mock_artprov` show eight roles in both DPI variants at 2x, Light/Dark buttons that re-resolve every preview, and a native-tier probe per severity role that renders the system icon where one exists and the typed capability message otherwise; the Mock walkthrough runs 21 scenarios over role/size/mode coverage, determinism, the BMP bridge, idle-render no-ops, and the capability error contract.

## Display and monitor metrics (CAP-005)

- `Ui::display_capabilities() -> DisplayCapabilities { enumeration, dpi_change_events }` — honest capability query; a lane that cannot enumerate reports `enumeration: false` instead of an error.
- `Ui::displays() -> GuiResult<Vec<DisplayInfo>>` — connected displays with `id` (a stable hash of the device/connector name), `name`, `bounds`/`work_area` (`DisplayRect`), `scale_factor` (`1.0` = 96 dpi), and `primary`. A lane that cannot enumerate returns the typed `GuiError::UnsupportedCapability("display_metrics")` rather than fabricated geometry.
- `Ui::primary_display() -> GuiResult<Option<DisplayInfo>>` — the primary display, or `None` when a lane enumerates but reports no primary.
- `UiEvent::DisplayChanged { display }` — a fresh `DisplayInfo` reported when the backend advertises `dpi_change_events`; informational, so apps decide whether to re-layout or re-query `Ui::displays()`.
- Lane status: Win32 enumerates `EnumDisplayMonitors` (device names, FNV ids, primary first) and bridges `WM_DPICHANGED` (B-158); GTK enumerates `gdk::Display::monitors()` with connector-derived names and GDK's integer scale factor, sorts left-to-right/top-to-bottom, and bridges monitor `invalidate` plus the monitor-list `items-changed` signal (B-383). GDK4 dropped the work-area getter and has no primary-monitor API, so the GTK lane mirrors `work_area` onto `bounds` and reports `primary: false` for every monitor instead of guessing (documented, not silent). The Cocoa lane is tracked as B-516, and the deterministic Mock fixture (`set_displays`/`set_display_capabilities`/`inject_display_change`) is the CI oracle.
- Example: the showcase's A11y & i18n page prints the lane's real enumeration answer (names, geometry, scale, and the capability pair).

## Category index

Use this quick index to jump directly to a widget section.

| Category | Widgets |
|---|---|
| Core layout | [Window](#window), [Container](#container), [GroupBox](#groupbox), [Tabs](#tabs), [SplitPane](#splitpane), [Separator](#separator), [Toolbar](#toolbar) |
| Text and actions | [Label](#label), [Button](#button), [LinkLabel](#linklabel), [TextInput](#textinput), [TextArea](#textarea) |
| Choice and value controls | [Checkbox](#checkbox), [RadioButton](#radiobutton), [ComboBox](#combobox), [Slider](#slider), [SpinBox](#spinbox), [ProgressBar](#progressbar), [DatePicker](#datepicker) |
| Data and views | [DataList](#datalist), [DataGrid](#datagrid), [ListView](#listview), [TreeView](#treeview), [Image](#image), [Canvas](#canvas) |
| Dialogs and graphics | [FileChooserDialog](#filechooserdialog), [AlertDialog](#alertdialog), [ColorDialog](#colordialog), [FontDialog](#fontdialog), [VulkanCanvas](#vulkancanvas) |

## Widget details

### Window

- Kind: `WidgetKind::Window`
- Purpose: top-level native app window.
- Key options:
  - `text`: window title.
  - `size`, `position`, `background_color`.
- Common APIs:
  - `Ui::show(window_id)`
  - `Ui::on_window_close(window_id, callback)`
  - `Ui::on_window_resize(window_id, callback)`
  - `Ui::attach_menu_to_window(window_id, menu_id)`
  - `Ui::attach_context_menu(widget_id, menu_id)` — right-click popup menu on any widget (Mock/GTK/Win32); selections emit `UiEvent::MenuItemSelected`
  - `Ui::set_menu_item_enabled(item_id, enabled)` — enables/disables a menu item so state-dependent commands (Undo/Redo/Clear) grey out; Mock/GTK/Win32/Cocoa mappings, typed `UnsupportedCapability` elsewhere
  - `Ui::set_menu_item_checked(item_id, checked)` — sets checkable state on the item (CAP-027); a radio-group member also clears its peers, the call returns every item that actually changed (item first, then peers in declaration order), and lanes without a mapping answer the typed `UnsupportedCapability("menu_item_checked")`
  - `Ui::declare_menu_radio_group(item_ids)` — declares a radio group (non-destructive validation: empty, duplicated, or already-grouped declarations are rejected); the shared model owns exclusivity, GTK/Cocoa render check marks, Win32 draws `MF_RADIOCHECK`
  - `Ui::menu_item_checked(item_id)` — reads the shared checked state (`None` for an unknown item)
  - `Ui::set_menu_item_text(item_id, text)`, `Ui::insert_menu_item(menu_id, index, text)`, `Ui::insert_menu_item_with_shortcut(...)`, `Ui::remove_menu_item(item_id)`, and `Ui::remove_submenu(menu_id)` — mutable menu rows for session-driven lists; Mock, Win32, GTK (`gio::Menu` model rebuilds from an ordered mirror), and Cocoa (`NSMenu` mutation) implement the full contract (B-395, B-466); a lane that cannot rebuild a real bar answers the typed `UnsupportedCapability("dynamic_menu_items")`
  - `Ui::set_row_drag(widget_id, source, target)` — row drag-source/drop-target on `ListView`/`DataList`/`DataGrid`/`TreeView`; drags emit `UiEvent::DragStarted`, drops emit `UiEvent::Dropped`
  - `Ui::set_file_drop_target(widget_id, enabled)` — enables external file drops from the native OS shell (Explorer, Finder, Nautilus); drops emit `UiEvent::FilesDropped { widget_id, paths }`
  - `Ui::show_confirm_dialog(title, message) -> token` — modal Yes/No dialog; the answer arrives as `UiEvent::DialogResponse { token, confirmed }`
  - `Ui::reparent(widget_id, new_parent)` — moves a widget under another parent without destroying it (self- and cycle-parenting are rejected)
- Events:
  - `UiEvent::WindowClosed`
  - `UiEvent::WindowResized`
  - `UiEvent::FilesDropped { widget_id, paths }`
  - `UiEvent::MenuItemSelected { menu_id, item_id }` and `UiEvent::MenuItemToggled { menu_id, item_id, checked }` — a plain row reports the first, a checkable row reports the second (exactly one per interaction; lanes that cannot observe the toggle report selection and the app updates the model)
- Example: `examples/gui_widget_window.rs`

### Container

- Kind: `WidgetKind::Container`
- Purpose: generic parent layout container.
- Key options:
  - `container_direction` (`Vertical`/`Horizontal`, defaults vertical on `WidgetSpec::new`).
  - `container_scroll_vertical`, `container_scroll_horizontal`.
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::attach(parent, child)`
- Events: none container-specific.
- Example: `examples/gui_widget_container.rs`

### Label

- Kind: `WidgetKind::Label`
- Purpose: display non-editable text.
- Key options: `text`, `size`, `position`, `background_color`.
- Common APIs: `Ui::set_text(...)`.
- Events: none label-specific.
- Example: `examples/gui_widget_label.rs`

### Button

- Kind: `WidgetKind::Button`
- Purpose: clickable action control.
- Key options: `text`, `size`, `position`, `background_color`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::Clicked`.
- Example: `examples/gui_widget_button.rs`

### RadioButton

- Kind: `WidgetKind::RadioButton`
- Purpose: toggleable option selector (radio-style semantics by backend).
- Key options:
  - `text`
  - `checked`
  - optional metadata `group_name` (for grouping semantics).
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: `examples/gui_widget_radio_button.rs`

### Slider

- Kind: `WidgetKind::Slider`
- Purpose: continuous/discrete numeric value control.
- Key options:
  - `value`
  - `range` (`min`, `max`)
  - `step`
- Common APIs:
  - `Ui::set_value(...)`
  - `Ui::set_range(...)`
  - `Ui::set_step(...)`
- Events: `UiEvent::ValueChanged`.
- Example: `examples/gui_widget_slider.rs`

### SpinBox

- Kind: `WidgetKind::SpinBox`
- Purpose: numeric input with increment/decrement semantics.
- Key options: `value`, `range`, `step`.
- Common APIs: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`.
- Events: `UiEvent::ValueChanged`.
- Example: `examples/gui_widget_spin_box.rs`

### Separator

- Kind: `WidgetKind::Separator`
- Purpose: visual divider between sections.
- Key options: `size`, `position`, `background_color`.
- Common APIs: standard sizing/positioning.
- Events: none separator-specific.
- Example: `examples/gui_widget_separator.rs`

### GroupBox

- Kind: `WidgetKind::GroupBox`
- Purpose: framed container for related controls.
- Key options:
  - `text` (title)
  - `container_direction`
  - `container_scroll_vertical`, `container_scroll_horizontal`
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::attach(group_box, child)`
- Events: none group-box-specific.
- Example: `examples/gui_widget_group_box.rs`

### Tabs

- Kind: `WidgetKind::Tabs`
- Purpose: multi-page content host.
- Key options:
  - `selected_index`
  - `tab_items` (page labels; set at runtime with `Ui::set_tab_items`).
- Common APIs:
  - `Ui::set_selected_index(...)`
  - `Ui::set_tab_items(tabs, &labels)` — labels follow attached pages in attach order
  - `Ui::attach(tabs, child_page_widget)`
- Events: `UiEvent::SelectionChanged`.
- Example: `examples/gui_widget_tabs.rs`

### Image

- Kind: `WidgetKind::Image`
- Purpose: render image/media source by path/URI depending on backend support.
- Key options: `image_source`, `image_fit` (`ImageFit::{Contain, Cover, Fill, None}`; `Contain` is the default).
- Common APIs: `Ui::set_image_source(...)`, `Ui::set_image_fit(...)`.
- Events: `UiEvent::Clicked` on single click and `UiEvent::Activated { index: None }` on double click; `Enter`/`Space` activates a focused image (PG-101).
- Fit: `Contain`/`Cover`/`Fill` map natively (GTK `ContentFit`, Win32 owner-draw geometry, Cocoa `NSImageScaling`); `None` returns a typed `UnsupportedCapability("image_fit_none")` on GTK and `Cover` returns `image_fit_cover` on Cocoa until their documented lane upgrades land (PG-102).
- Focus: not focusable by default; a tile opts in with `Ui::set_focusable(...)` so grids are keyboard-reachable while decorative images stay out of the tab order.
- Example: `examples/gui_widget_image.rs`
- Design: `docs/widget-expansion-roadmap.md` section 10.1; `ImageFit` and folder-pick mode are PG-102/PG-103.

### DatePicker

- Kind: `WidgetKind::DatePicker`
- Purpose: date input (shared API uses ISO date string).
- Key options: `date_value` (`YYYY-MM-DD`).
- Common APIs: `Ui::set_date_value(...)`.
- Events: `UiEvent::DateChanged` — reported for committed values only: GTK
  reports once typed text becomes a complete, real `YYYY-MM-DD` date (or a
  calendar day is picked) and stays silent on half-typed text, the same
  settled-value semantics the Win32 and Cocoa pickers have (B-351).
- Backend mapping: GTK is a formatted `gtk::Entry` with a calendar-icon popover
  calendar (B-351); Win32 is `DATETIMEPICK_CLASSW` (B-214); Cocoa is
  `NSDatePicker` (B-190).
- Example: `examples/gui_widget_date_picker.rs`

### LinkLabel

- Kind: `WidgetKind::LinkLabel`
- Purpose: clickable hyperlink label/button.
- Key options:
  - `text` (display label)
  - `link_url` (target URL)
- Common APIs: `Ui::set_link_url(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::LinkActivated`.
- Example: `examples/gui_widget_link_label.rs`

### ListView

- Kind: `WidgetKind::ListView`
- Purpose: list-style selectable items.
- Key options:
  - `data_list_items`
  - `selected_index`
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_selected_index(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (after `Ui::set_selected_indices(...)`), `UiEvent::Activated` (double-click).
- Backend coverage: Mock/GTK/Win32 store or render the rows natively; Cocoa maps the list to a single-column `NSTableView` in an `NSScrollView` with the `NGRSTableBridge` data source/delegate (B-200; live macOS smoke pending).
- Example: `examples/gui_widget_list_view.rs`

### TreeView

- Kind: `WidgetKind::TreeView`
- Purpose: hierarchical/tree-like content. First cut renders the tree as selectable indented rows (single-select); expansion is app-driven by re-populating the items.
- Key options:
  - `tree_items` (`TreeItem { label, children }`)
- Common APIs:
  - `Ui::set_tree_items(...)`
- Events: `UiEvent::SelectionChanged` with `index` (row position) and `selected` (row text); `UiEvent::MultiSelectionChanged` after `Ui::set_selected_indices(...)`; `UiEvent::Activated` (double-click).
- Backend coverage: Mock/GTK/Win32 render the tree as indented rows; Cocoa maps it to an `NSOutlineView` (real hierarchy, expanded on load, `NGRSTableBridge` data source/delegate — B-200; live macOS smoke pending). Expansion events are not part of the shared contract yet.
- Example: `examples/gui_widget_tree_view.rs`

### SplitPane

- Kind: `WidgetKind::SplitPane`
- Purpose: two-pane split container.
- Key options:
  - `container_direction`
  - optional metadata `split_ratio` (`0..=100`)
- Behavior: when `container_direction` is unset, GTK4 and Win32 lay the panes
  side by side (`Horizontal`); pass `ContainerDirection::Vertical` to stack
  them. Children with an explicit `set_position` keep their pinned location.
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::attach(split_pane, child)` (first attached child becomes one pane, second child becomes other pane).
- Events: none split-pane-specific.
- Example: `examples/gui_widget_split_pane.rs`

### FileChooserDialog

- Kind: `WidgetKind::FileChooserDialog`
- Purpose: open native system file picker from a widget button.
- Key options: `text` (button label), `size`, `file_chooser_mode` (`FileChooserMode::{OpenFile, PickFolder}`; `OpenFile` is the default).
- Common APIs: `Ui::set_text(...)`, `Ui::set_file_chooser_mode(...)`.
- Events: `UiEvent::SelectionChanged` (`Some(path)` on choose, `None` on cancel).
- Mode: `PickFolder` maps to GTK `FileChooserAction::SelectFolder`, Win32 `SHBrowseForFolderW` (classic-dialog fallback when COM initialization fails), and Cocoa `NSOpenPanel.canChooseDirectories`; a backend without a folder picker returns the typed `UnsupportedCapability("file_chooser_pick_folder")` (PG-103).
- Example: `examples/gui_widget_file_chooser_dialog.rs`

### AlertDialog

- Kind: `WidgetKind::AlertDialog`
- Purpose: native info/warning/error alert dialog trigger.
- Key options:
  - `text` (dialog message/button label semantics by backend)
  - `alert_level` (`Info`, `Warning`, `Error`, defaults to `Info`)
- Common APIs: `Ui::set_alert_level(...)`, `Ui::set_text(...)`.
- Events: no dedicated alert event; click triggers native dialog.
- Lane notes: GTK paints the placeholder with a per-level left-border accent
  (`.ngrs-alert-info` / `.ngrs-alert-warning` / `.ngrs-alert-error` CSS classes
  from a base provider, applied at creation and swapped by `set_alert_level`,
  B-481); Win32 and Cocoa still show the shared label without a level accent.
- Example: `examples/gui_widget_alert_dialog.rs`

### ColorDialog

- Kind: `WidgetKind::ColorDialog`
- Purpose: portable RGBA colour picker with an application-owned palette and preferences.
- Key options: `text` (button label), `color_dialog_data` (`ColorDialogData { initial, custom, full_mode, show_alpha }`, settable through the `WidgetSpec` builder or `Ui::set_color_dialog_data`).
- Common APIs: `Ui::set_color_dialog_data(...)` (kind-guarded; the shared 16-entry `MAX_CUSTOM_COLORS` cap is enforced and a rejected update leaves the stored preferences untouched).
- Events: `UiEvent::ColorChanged { color }` — live preview while the dialog is open, capability-gated, so callers must restore their previous state if the final selection is a cancel; `UiEvent::ColorSelected { color: Option<Rgba> }` — exactly one per activation, `None` meaning cancelled. An accepted colour refreshes the stored `initial` so reopening starts where the user finished.
- Status: the shared model, events, and deterministic Mock behaviour (including `MockBackend::inject_color_dialog_result`) are landed (NPC-003, B-094); the native mappings — GTK `gtk::ColorDialog`, Win32 `ChooseColorW`, Cocoa `NSColorPanel` sheet — are tracked as NPC-004 (B-095), so those lanes currently answer `UnsupportedWidget("color_dialog")` instead of faking a chooser.
- Example: pending with the native mappings (B-095)

### FontDialog

- Kind: `WidgetKind::FontDialog`
- Purpose: portable font picker with effects, a size-range restriction, and (lane-gated) help.
- Key options: `text` (button label), `font_dialog_data` (`FontDialogData { initial, effects, show_effects, min_size_pt, max_size_pt, fixed_pitch_only }`, settable through the `WidgetSpec` builder or `Ui::set_font_dialog_data`).
- Common APIs: `Ui::set_font_dialog_data(...)` (kind-guarded; the shared validation rejects non-finite or inverted size ranges before anything is recorded, leaving the stored preferences untouched).
- Events: `UiEvent::FontChanged { descriptor }` — live preview with the size already clamped to the configured range, capability-gated so callers restore their previous state on a cancel; `UiEvent::FontSelected { selection: Option<(FontDescriptor, FontEffects)> }` — exactly one per activation, `None` meaning cancelled; `UiEvent::HelpRequested { widget_id }` for lanes that offer a help affordance (capability `font_dialog_help`).
- Range and cancel rules: the accepted descriptor is clamped through `FontDialogData::clamp_size` where the answer is produced (Mock clamps before emitting and the stored `initial` is clamped again on refresh), and a cancel preserves the previously stored descriptor and effects.
- Status: shared model, events, and deterministic Mock behaviour (`MockBackend::inject_font_dialog_result`) are landed (NPC-005, B-096); the native mappings — GTK `gtk::FontDialog`, Win32 `ChooseFontW`, Cocoa `NSFontPanel` — are tracked as NPC-006 (B-097), so those lanes currently answer `UnsupportedWidget("font_dialog")` instead of faking a chooser.
- Example: pending with the native mappings (B-097)

### Toolbar

- Kind: `WidgetKind::Toolbar`
- Purpose: a real tool strip with stable tool ids, replacing ad-hoc horizontal `Container` toolbars.
- Key options: `toolbar_items` (`Vec<ToolbarItem>` — `ToolbarItem::Tool(ToolSpec { .. })` rows and `ToolbarItem::Separator` gaps, settable through the `WidgetSpec` builder or `Ui::set_toolbar_items`) and `toolbar_orientation` (`Horizontal` by default, `Vertical` where the lane supports it).
- Model: `ToolId(u64)` is application-owned and never reused by the model, so a `ToolActivated` maps back to a command without title matching. `ToolSpec` carries `label`, `tooltip`, `icon` (an `IconRole`), `display` (`IconAndText`/`IconOnly`/`TextOnly`), `enabled`/`visible`, `checkable`/`checked`, `radio_group` (the id of the group's first member, which owns the group), `dropdown`, and `accessible_label` (an optional announced-name override for icon-only glyph tools; `ToolSpec::accessible_name()` resolves it with a fallback to `label`). Separators carry no state.
- Common APIs: `Ui::set_toolbar_items(...)` (kind-guarded; validates unique ids and that every radio group is anchored on a checkable owner before anything is recorded, so a rejected list leaves the previous rows untouched), `Ui::set_toolbar_orientation(...)`, `Ui::update_tool(widget_id, tool_id, ToolUpdate { .. })` (patches label/tooltip/icon/display/enabled/visible/dropdown in place), and `Ui::set_tool_state(widget_id, tool_id, checked)` — the programmatic path, which applies radio exclusivity (checking a member unchecks its group peers), emits no events, and returns the tools whose state changed in toolbar order.
- Events: `UiEvent::ToolActivated { tool_id }` for a plain tool, `UiEvent::ToolToggled { tool_id, checked }` for a user toggle (one event per changed tool, so switching a radio group reports the uncheck and the check), `UiEvent::ToolDropdown { tool_id }` (the app composes the menu with the existing menu API), `UiEvent::ToolHovered { tool_id: Option<ToolId> }` (capability-gated hot-item tracking), and `UiEvent::ToolContext { tool_id }` for a right-click. A click produces exactly one of activated/toggled/dropdown, and a disabled or hidden tool consumes it silently.
- Status: the shared model, rules, events, and deterministic Mock behaviour (`MockBackend::click_tool`/`hover_tool`/`context_tool`) are landed (NPC-007, B-098), and Win32 now composes the real control (NPC-008a, B-390): a `TOOLBARCLASSNAME` in list mode with one auto-sized text button per row, separators, `BTNS_CHECK`/`BTNS_GROUP` check and radio state, `BTNS_DROPDOWN` menu requests, native hot-item and `WM_CONTEXTMENU` reporting, per-tool tooltips, and state applied from the shared model (including `pre_dispatch`-mirrored user toggles). Win32 orientation is applied at creation (`CCS_VERT` for a vertical spec) because the control cannot be restyled afterwards — a later switch reports the typed `UnsupportedCapability("toolbar_vertical")`. GTK composes the kind from a `gtk::Box` of native controls (NPC-008b, B-435/B-391): a `Button` per plain tool, a `ToggleButton` per checkable tool (radio exclusivity rewritten from the shared model), cross-axis separators, real in-place orientation switching, per-tool `EventControllerMotion` hover (`ToolHovered`, `None` on leave) and button-3 `GestureClick` right-click (`ToolContext`) reporting, `ToolDisplay` presentation with a text fallback when the stock-art role has no icon, and dropdown tools on the proven click path with a chevron affordance — a model-less or empty-model `GtkMenuButton` never emits `activate` on GTK 4.14, so the lane keeps `ToolDropdown` on `clicked` and the app composes the menu exactly as on Win32. Cocoa still answers `UnsupportedWidget("toolbar")` until its `NSToolbar` composition lands (NPC-008c, B-392).
- Example: `gui_widget_toolbar` (native) + `mock_widget_toolbar` (headless) — the pair rebuilds a toolbar from the same `ToolbarItem` list, drives clicks/hover/context, and asserts the silent radio-exclusive `set_tool_state`; the native twin also reports the lane's answer for a runtime `Vertical` switch (B-393).

### TextInput

- Kind: `WidgetKind::TextInput`
- Purpose: single-line text entry.
- Key options: `text`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::TextChanged`.
- Example: `examples/gui_widget_text_input.rs`

### TextArea

- Kind: `WidgetKind::TextArea`
- Purpose: multiline text editing/display.
- Key options: `text`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::TextChanged`.
- Example: `examples/gui_widget_text_area.rs`

### VulkanCanvas

- Kind: `WidgetKind::VulkanCanvas`
- Purpose: native drawable host for Vulkan rendering.
- Key options: `size`, `position`.
- Common APIs:
  - `Ui::vulkan_canvas_handle(...)`
  - `Ui::draw_demo_cube(...)`
- Events: none canvas-specific.
- Example: `examples/gui_widget_vulkan_canvas.rs`

### Checkbox

- Kind: `WidgetKind::Checkbox`
- Purpose: boolean on/off toggle.
- Key options: `text`, `checked`.
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: `examples/gui_widget_checkbox.rs`

### ComboBox

- Kind: `WidgetKind::ComboBox`
- Purpose: select one option from a drop-down list.
- Key options:
  - `text` can carry option source in examples (`Option A|Option B|...`).
  - `selected_index`.
- Common APIs: `Ui::set_selected_index(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::SelectionChanged`.
- Example: `examples/gui_widget_combo_box.rs`

### ProgressBar

- Kind: `WidgetKind::ProgressBar`
- Purpose: indicate progress state.
- Key options:
  - `value` (commonly 0..100)
  - `text` parsing is backend-dependent in examples (`"35%"` pattern used in builder/mappings).
- Common APIs: `Ui::set_value(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::ProgressChanged` may be emitted by backend when supported.
- Example: `examples/gui_widget_progress_bar.rs`

### DataList

- Kind: `WidgetKind::DataList`
- Purpose: list-oriented data display.
- Key options: `data_list_items`, `selected_index`.
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_selected_index(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (after `Ui::set_selected_indices(...)`), `UiEvent::Activated` (double-click).
- Backend coverage: Mock/GTK/Win32 store or render the rows natively; Cocoa maps the list to a single-column `NSTableView` in an `NSScrollView` with the `NGRSTableBridge` data source/delegate (B-200; live macOS smoke pending).
- Example: `examples/gui_widget_data_list.rs`

### DataGrid

- Kind: `WidgetKind::DataGrid`
- Purpose: tabular row/column data display.
- Key options: `data_grid_rows`.
- Common APIs:
  - `Ui::set_data_grid_rows(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged` (click a line — `index` = row position, `selected` = first column) and `UiEvent::Activated` (double-click a line).
- Backend coverage: Mock stores the rows; GTK/Win32 draw a custom 2D grid (frozen panes, cell selection); Cocoa maps the grid to a multi-column `NSTableView` (`NGRSTableBridge` data source/delegate) where frozen leading rows float as group rows — frozen columns and cell-range `set_data_grid_selection` return a typed `GuiError::UnsupportedCapability` because `NSTableView` selects whole rows (B-200; live macOS smoke pending).
- Example: `examples/gui_widget_data_grid.rs`

### Keyed row updates (DX-009)

`Ui::set_rows_keyed(widget_id, &[RowSet]) -> GuiResult<RowDelta>` applies a row set whose identity is an application-owned `RowKey`, for `DataList`, `ListView`, and `DataGrid`. The submitted vector defines display order; cells replace verbatim; the returned `RowDelta` classifies `inserted`/`updated`/`removed`/`moved`/`unchanged`.

- Duplicate keys are rejected with `GuiError::Backend("duplicate row key <n>")`; the previous rows and selection stay untouched.
- A no-op call (equal keys, order, and cells) returns an all-zero delta and performs no backend write at all.
- Selection follows keys: the widget keeps the selected *key*, not the index. A surviving key keeps the user's place across inserts, removals, and reorders (one `UiEvent::SelectionChanged` when its index changed), a removed key clears the selection with one `SelectionChanged { selected: None, index: None }`, and multi-select membership is filtered by key with a `MultiSelectionChanged` only when the index set actually changed.
- `Ui::clear_selection(widget_id)` clears selection state on selection-capable widgets; `Ui::visible_anchor(widget_id)` reports the scroll anchor when a lane can observe it (capability id `scroll_anchor`; `Ok(None)` means no anchor to preserve, the typed capability error means the lane cannot report one — Mock answers `Ok(None)`); `Ui::keyed_row_capabilities(widget_id)` reports which of in-place patching (`keyed_apply`), native `clear_selection`, and the scroll anchor the lane implements.
- When the lane reports an anchor, `Ui::set_rows_keyed` captures the anchor key before the apply and re-anchors it on its new row afterwards (capability id `scroll_anchor`); lanes without the capability skip re-anchoring instead of guessing.

Shared model: `native_gui_rs::{RowKey, RowSet, RowDelta, KeyedRowCapabilities}` plus the pure `native_gui_rs::rows::diff`. Status: the shared core plus Mock reference landed (B-523), and the GTK lane's native keyed apply landed (B-528) — `DataList`/`ListView` reuse row widgets (create/remove only for inserted/removed keys), `DataGrid` patches its model, `clear_selection` unselects natively, and the scroll anchor is reported and restored through the enclosing `ScrolledWindow`. Win32 item patching and the Cocoa `beginUpdates`/`endUpdates` lane are B-529/B-530; until they land those lanes apply keyed sets through the portable whole-set default, and Mock reports `keyed_apply: false, clear_selection: true, scroll_anchor: false`.

### Canvas

- Kind: `WidgetKind::Canvas`
- Purpose: retained custom-drawing surface for editor overlays, diagrams, and application scenes.
- Key options: `CanvasScene { logical_width, logical_height, primitives }` plus an optional `CanvasSurface` raster layer (PA-101a).
- Primitive types: `Rect`, `Line`, `Text`, and `Image` placeholders.
- Common APIs: `Ui::set_canvas_scene(...)`, `Ui::set_canvas_surface(...)` (RGBA8 surface painted beneath the scene; transparent pixels show the canvas background).
- Events: `PointerDown`, `PointerMove`, `PointerUp`, `KeyDown`, `KeyUp`, `Char` (IME commit and direct typing), and `CompositionChanged` (IME preedit lifecycle).
- Example consumer: `examples/gui_wysiwyg_editor.rs`.
- Backend coverage: Mock stores the scene; GTK draws it through Cairo (a backend-injected white background and grid are scheduled for removal in B-202); Win32 replays Rect/Line/Text through GDI when painting, invalidates on scene replacement and resize, and returns a typed `UnsupportedWidget("canvas_image")` for scenes containing `Image` primitives; Cocoa replays Rect/Line/Text/Image through the `NGRSCanvasView` `drawRect:` override (B-191). A `CanvasSurface` raster layer (PA-101a, B-272) composites over the white background and paints beneath the scene on Mock (recorded), Win32 (DIB blit from a window property; runtime probe `canvas_surface_paints_pixels_and_scene_overlays`), GTK (premultiplied Cairo surface; grid dots are suppressed while a surface is present; Linux CI lane pending) and Cocoa (premultiplied `NSBitmapImageRep`; cross-target check green).

## Related examples and docs

- Composite baseline: `examples/gui_multi_widget.rs`
- Styling showcase: `examples/gui_widget_background_colors.rs`
- Menu flow: `examples/gui_menu_example.rs`
- Event polling flow: `examples/gui_event_dispatch.rs`
- App template (kanban board): `examples/gui_todo_board.rs` (+ `examples/mock_todo_board.rs`)
- Tutorial: `docs/tutorial.md`
- Screenshot gallery: `docs/screenshot-gallery.md`
- Screenshot automation script: `scripts/capture_gui_widget_screenshots.sh`
- Documentation map: `docs/README.md`
