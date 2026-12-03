# PRD: native-gui Photo Gallery Example

## 1. Product overview

### 1.1 Document title and version

- PRD: native-gui photo gallery example
- Version: 1.0
- Date: 2026-09-12
- Epic design for backlog rows `B-233` (epic) and `PG-100`–`PG-117`; see the internal backlog.

User story IDs continue the canonical scheme in [prd-core.md](prd-core.md) (`GH-001`–`GH-019`), the file manager PRD (`GH-020`–`GH-034`), and the WYSIWYG editor (`GH-035`); this epic starts at `GH-036`.

### 1.2 Product summary

This epic delivers a third flagship application example for `native-gui`: a **photo gallery / lighttable** that turns any folder of images into a fast, beautiful, keyboard-first browsing experience. The user opens a folder, watches thumbnails stream in without ever blocking the window, selects and rates photos, opens a distraction-free viewer, and runs a slideshow — all on genuine GTK4 controls on Linux and genuine Win32 controls on Windows, with no webview and no custom-drawn controls.

The application is built exclusively on the shared, backend-agnostic API (`WidgetKind`, `Ui::set_*`, `UiEvent`, menus) plus a small, doc-first set of library additions that photo browsing genuinely needs:

1. **Clickable/activatable `Image`** — a composed thumbnail grid is impossible without per-image click and keyboard activation events.
2. **`ImageFit`** — contain/cover/fill/none semantics so tiles and the viewer render identically on every backend.
3. **Folder-pick mode for `FileChooserDialog`** — "Open Folder…" is the app's primary entry point; the chooser is currently open-file only.

Like the notepad, calculator, file manager, and WYSIWYG editor, the gallery ships as a paired native and headless example (`gui_photo_gallery` + `mock_photo_gallery`). All application logic (library scanning, filtering, sorting, selection, viewer/slideshow state, ratings, thumbnail cache keying, grid layout math) lives in a backend-agnostic core under `apps/native-gui-examples/examples/common/photo_gallery/`, so the complete workflow is unit-testable and CI-testable through the Mock backend without a display.

### 1.3 Why this epic now

- **It is the missing "visual media" proof.** The portfolio covers productivity (file manager, notepad), authoring (WYSIWYG, preferences), and data (DataGrid demo, controls lab). A photo gallery proves the library on image-heavy, asynchronous, keyboard-first consumer UX — the category where most GUI toolkits show their seams.
- **It stress-tests three platform-wide systems at once:** the async UI-thread proxy (`UiProxy`, B-149), image rendering/decoding parity (Image, B-215/B-227), and keyboard/focus navigation (CAP-002). Bugs found here are bugs every image or media app would hit.
- **It is the best marketing artifact available.** Screenshots of a native thumbnail grid, viewer, and slideshow are immediately legible to non-technical audiences and are far more persuasive than per-widget captures.
- **It drives small, honest library additions.** The three gaps above are bounded, portable, and independently valuable; each is delivered doc-first with Mock + GTK + Win32 parity (Cocoa follows the standard Cocoa lanes).

## 2. Goals

### 2.1 Business goals

- Ship a daily-drivable, delightful gallery application that a user could adopt as their default folder viewer for photos.
- Become the README's lead visual example with screenshots in the widget/app galleries and launch materials.
- Exercise the Image widget, scrollable containers, the async proxy, menus/shortcuts, focus/keyboard navigation, persistence, and accessibility in one realistic app, exposing gaps as prioritized doc-first items.
- Attract adopters and contributors by showing that native Rust GUI applications can be both fast and polished.

### 2.2 User goals

- Open a folder and immediately *see* their photos, not filenames.
- Never wait on an unresponsive window: scanning and thumbnail generation happen in the background with visible progress.
- Find a photo quickly with a grid, search, sort, and albums.
- View a photo large, move through an album with the arrow keys, and run a hands-free slideshow.
- Mark favorites and rate photos, and have those choices survive restarts.
- Operate entirely from the keyboard if desired, with sensible defaults and zero configuration.

### 2.3 Non-goals

- No editing: crop, rotate, red-eye, filters, and non-destructive RAW development are out of scope. (A zoom/pan viewer is a stretch row on top of the Canvas program.)
- No cloud, network, or remote library integration; no import/export pipeline.
- No face recognition, auto-tagging, or ML; ratings and favorites are manual.
- No RAW/HEIC support in v1 (decode depends on the `image` crate's baseline formats); HEIC is an explicit follow-up candidate.
- No webview, HTML/CSS, or custom-drawn widget set; native controls only.
- No true fullscreen / kiosk mode; the slideshow runs in the existing window with shell controls hidden (window-state and fullscreen capabilities are separate roadmap items).
- No packaged installer; the app ships as a cargo example.
- No macOS-specific work in this epic beyond the standard Cocoa parity lanes for the new library APIs.

## 3. User personas

### 3.1 Key user types

- Family archivist — tens of thousands of photos in dated folders.
- Laptop user — wants a quick slideshow or a browse of the last trip.
- Keyboard-driven power user — never touches the mouse for navigation.
- Rust developer evaluating the library — reads the example to learn async pipelines and image composition.
- Library maintainer and contributor — uses the epic to drive doc-first library additions through the parity gate.

### 3.2 Basic persona details

- **Family archivist**: Has 10k–50k photos organized in nested folders. Cares about scan speed, not freezing the UI, browsing by folder, and favoriting a few hundred keepers. Will not tolerate a window that hangs while thumbnails build.
- **Laptop user**: Opens the app occasionally, browses one folder, double-clicks a photo, hits Space and lets it play. Cares that it looks native and starts instantly.
- **Keyboard-driven power user**: Wants arrows, Enter, Space, Esc, digits, and F to do the obvious thing. Cares that selection and focus never get lost.
- **Rust developer evaluating the library**: Studies how the fixed-size tile grid is composed from `Container` + `Image`, how the async proxy keeps the UI thread free, and how ratings persist — then copies the patterns.
- **Maintainer**: Watches for parity gaps discovered by the example and files/consumes them as doc-first backlog items.

### 3.3 Role-based access

- **End user**: Full access to their own folders with OS-user permissions; no elevation.
- **Developer**: Uses the public backend-agnostic API; can substitute `MockPhotoSource` and a fake clock in tests.
- **Maintainer**: Owns new `WidgetKind` metadata, `Ui` accessors, and `UiEvent` variants; enforces Mock + GTK + Win32 parity (Cocoa per the Cocoa lane rules).

There is no authentication model. The application inherits the operating system account's permissions and performs no destructive action without a confirmation (the optional organize actions in GH-049 are the only writes outside the app data directory).

## 4. Functional requirements

- **Open a folder and scan it** (Priority: P0)
  - "Open Folder…" from the File menu (`Ctrl+O`) and from the empty-state button; remember the last folder and restore it on launch if it still exists, otherwise start in the OS Pictures directory.
  - Recursive scan of supported extensions (`jpg`, `jpeg`, `png`, `gif`, `bmp`, `webp` suffix match, case-insensitive) on a background thread with progress reporting and cancellation.
  - The status bar reports "Scanning… N files" during the scan and "N photos" when done; cancellation leaves the previous album intact.
- **Thumbnail grid** (Priority: P0)
  - Fixed tile geometry (thumbnail 160×120 display units, caption line, 8 px gaps); column count derived from the available width and recomputed on `WindowResized`.
  - Placeholder tiles appear immediately after the scan; thumbnails replace them progressively. The grid is paged (default 120 tiles per page, "Show more…" appends) so widget counts stay bounded for very large folders.
  - Single click selects; double click (or Enter) opens the viewer; tooltips show the filename, dimensions, and shortcut hints.
- **Inspector panel** (Priority: P0)
  - Shows the selected photo's larger preview, name, path, pixel dimensions, file size, modified date, and its rating/favorite controls.
  - Multi-select is explicitly deferred to a P2 follow-up; v1 is single-selection, with the architecture keeping selection identity-based so multi-select can be added without rework.
- **Viewer** (Priority: P0)
  - Opens the selected photo in a distraction-free view with prev/next navigation (with wrap-around), home/end, a `1:1` / `Fit` toggle, an index indicator (`42 / 310`), and `Esc` to return focus to the grid.
  - Aspect-preserving display (`ImageFit::Contain`) on a deliberate dark backdrop in both themes; the photo is never distorted.
  - Photos that failed to load show an in-viewer error panel with the reason while prev/next remain functional.
- **Slideshow** (Priority: P1)
  - Play/pause (`Space`), interval selection (2 / 5 / 10 s), loop toggle; starts from the current photo; stops at the end with "End of album — Space to replay" when loop is off; `Esc` exits the slideshow first, then closes the viewer.
  - Shell controls (sidebar, inspector, toolbar) hide while playing; the status line still shows `▶ 5s`.
- **Ratings and favorites** (Priority: P1)
  - 0–5 rating and a favorite toggle, available in the inspector and via digit/`F` keys in the grid and viewer.
  - Stored immediately in a versioned JSON file under `Ui::app_data_dir()` with atomic writes; entries for missing files are pruned on load.
  - A Favorites pseudo-album and a rating filter (`All`, `Favorites`, `★ 3+`) are available in the sidebar/filter controls.
- **Search, filter, and sort** (Priority: P0/P1)
  - Case-insensitive filename filter with `Ctrl+F` focus and `Esc` clear; zero-match empty state.
  - Sort by name, modified date, size, or rating, ascending/descending; selection is preserved across re-sorts and filtering (identity-based).
- **Collections sidebar** (Priority: P1)
  - Places (Home, Pictures, Desktop, Downloads) plus subfolders of the current library root rendered as a `TreeView` of albums with photo counts; a Favorites entry.
- **Async pipeline** (Priority: P0)
  - Scanning and thumbnail generation run off the UI thread through the `UiProxy` task channel (B-149); the UI thread only applies results.
  - Bounded work queue, per-generation cancellation, stale-result dropping, and at most two concurrent image decodes.
  - Thumbnail cache under `<app_data_dir>/native-gui/photo-gallery/cache/`; cache keys include path, source modified time, source size, and target geometry, so a changed file regenerates automatically.
- **Error handling** (Priority: P0)
  - Unreadable/corrupt supported files mark the tile with an error badge and a reason in the inspector; unsupported files are skipped silently; folder-level errors surface in the app (alert/status), never as a panic.
  - The core contains no `unwrap`/`expect` on user-controlled data.
- **Keyboard-first operation** (Priority: P1)
  - Full keyboard map (section 5.6): arrows, Home/End, PageUp/PageDown, Enter, Space, Esc, 0–5, `F`, `Ctrl+O`, `Ctrl+F`, `F5`, `Tab`/`Shift+Tab`.
  - Menus expose the same actions with accelerator labels and shortcut hints in tooltips.
- **Native fidelity, theming, and accessibility** (Priority: P1)
  - Native menus, native folder chooser, native alerts; no custom shell.
  - Accessible names on tiles, viewer, and controls (B-204+ contract); visible native focus; tooltips that explain the action and its key.
  - Shell follows the system/native theme where available; only the viewer backdrop is intentionally dark.
- **Lightweight organize actions** (Priority: P2)
  - Open in the system viewer (`open`), reveal in the file manager, and optional delete-to-trash (`trash`) behind a native confirm dialog.
- **Headless Mock and testable core** (Priority: P0)
  - All logic behind a `PhotoSource` trait with real and in-memory implementations, exercised through `mock_photo_gallery` with deterministic fixtures and a fake clock.

## 5. User experience

### 5.1 Layout

Three panes plus shell controls, sized for a 1100×750 default window:

```
┌ menu bar ───────────────────────────────────────────────────────────────┐
│ File  Edit  View  Go  Help                                              │
├ toolbar ────────────────────────────────────────────────────────────────┤
│ [Open Folder…] [⟳ Refresh] [Fit ▾] [▶ Slideshow]   [search…        ]   │
├──────────────┬──────────────────────────────────────────┬───────────────┤
│ Collections  │  Thumbnail grid (scrollable)             │  Inspector    │
│  Places      │  ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐     │  ┌─────────┐  │
│   Pictures   │  │ img  │ │ img  │ │ img  │ │ img  │     │  │ preview │  │
│   Desktop    │  └──────┘ └──────┘ └──────┘ └──────┘     │  └─────────┘  │
│   Downloads  │  ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐     │  name.jpg     │
│  Albums      │  │ img  │ │ img  │ │ img  │ │ img  │     │  4000×3000    │
│   Favorites  │  └──────┘ └──────┘ └──────┘ └──────┘     │  4.2 MB       │
│   Vacation   │                                          │  ★★★☆☆  ♥     │
│   Family     │  [ Show more… ]                          │               │
├──────────────┴──────────────────────────────────────────┴───────────────┤
│ N photos · M selected · ▶ 5s · scanning…                    status bar  │
└──────────────────────────────────────────────────────────────────────────┘
```

The viewer replaces the grid area in place (grid hidden, viewer container shown — no re-parenting), keeping the menu bar and status bar visible; the slideshow additionally hides the sidebar, inspector, and toolbar.

### 5.2 Primary flows

```mermaid
flowchart LR
    A[Launch] --> B{Last folder exists?}
    B -- yes --> D[Scan folder]
    B -- no --> C[Open Folder…]
    C --> D
    D --> E[Placeholder tiles]
    E --> F[Thumbnails stream in]
    F --> G[Browse / search / sort]
    G --> H[Select photo]
    H --> I[Inspector: rate / favorite]
    H --> J[Viewer: prev / next / fit]
    J --> K[Slideshow: play / pause / loop]
```

### 5.3 Grid interaction specification

- **Tile**: 160×120 thumbnail area + one caption line; 8 px gap; selection = 2 px accent border plus a subtle background tint; hover = tooltip (`IMG_1234.jpg — 4000×3000 — double-click to open`).
- **Loading tile**: neutral placeholder (dimmed rectangle, filename caption, trailing `…`); replaced in place when the thumbnail arrives. No layout shift: geometry is fixed before the image loads.
- **Failed tile**: placeholder with a warning badge; the inspector shows the decode reason.
- **Columns**: `cols = max(2, floor((viewport_width - gap) / (tile_width + gap)))`; recomputed on `WindowResized`; the window is rebuilt row-major from the same photo order so selection stays visible.
- **Paging**: the first 120 photos render; "Show more…" (and PageDown at the last row) appends the next page. Moving the selection beyond the rendered page extends it automatically.
- **Scrolling**: one vertically scrollable container holds row containers (horizontal) of image cells; explicit child sizes keep GTK and Win32 consistent (the Win32 auto-layout lane B-209 is a tracked dependency for correct reflow).

### 5.4 Viewer specification

- Backdrop: near-black (`Color::rgb(16, 16, 18)`) regardless of theme, applied with `set_background_color`; the image is centered and letterboxed.
- Overlay: filename + `42 / 310` in the status line; prev/next as toolbar buttons with tooltips (`← Previous (Left arrow)`); `Fit` and `1:1` toggle; rating keys active.
- Navigation wraps at both ends in the viewer (photo 310 → 1 and back), independent of the slideshow loop setting.
- `Esc` returns to the grid with the *currently viewed* photo selected and, if necessary, its page rendered.

### 5.5 Slideshow specification

- Controls: play/pause button (toolbar + `Space`), interval selection (2/5/10 s) and loop checkbox in the inspector (also reachable from the View menu).
- Behavior: starts at the current photo; advances one photo per interval; with loop off, stops at the last photo and shows `End of album — Space to replay`; `Esc` exits the slideshow (first press) — a second `Esc` closes the viewer.
- Timing: ticks are produced by a background thread (cancellable) and applied on the UI thread through `UiProxy`. On GTK/Cocoa, prompt wake-up depends on B-199; until it lands, PG-113 uses a bounded polling fallback loop and documents the difference.
- During playback the sidebar/inspector/toolbar are hidden; user input (any navigation key) pauses playback rather than fighting the timer.

### 5.6 Keyboard map

| Key | Grid | Viewer | Slideshow |
|-----|------|--------|-----------|
| `←` / `→` | move selection | previous / next photo | pause, then step |
| `↑` / `↓` | move selection by row | — | — |
| `Home` / `End` | first / last photo | first / last photo | — |
| `PageUp` / `PageDown` | page | — | — |
| `Enter` | open viewer | — | — |
| `Space` | — | toggle slideshow | play / pause |
| `Esc` | clear search / selection | close viewer | exit slideshow |
| `0`–`5` | rate selection | rate current | rate current |
| `F` | toggle favorite | toggle favorite | toggle favorite |
| `Ctrl+O` | open folder | open folder | open folder |
| `Ctrl+F` | focus search | focus search | — |
| `F5` | rescan folder | rescan folder | rescan folder |
| `Tab` / `Shift+Tab` | cycle panes | cycle viewer controls | — |

### 5.7 Empty, loading, and error states

| State | Presentation |
|-------|--------------|
| No folder opened | Empty state: short explanation + primary "Open Folder…" button + `Ctrl+O` hint |
| Scanning | Placeholder grid + status "Scanning… N files" + Cancel affordance (`Esc`) |
| Scanning, first page ready | Tiles visible; "Show more…" disabled until the scan completes |
| Folder with no photos | "No photos found — supported formats: JPG, PNG, GIF, BMP, WebP" |
| Filter with no matches | "No photos match" + "Clear filter" button |
| Thumbnail failed | Badge on tile + reason in inspector; album remains fully navigable |
| Folder unreadable | In-window alert/status message; previous album stays loaded |
| Rating/favorites write failure | Status line reports "Could not save ratings"; the in-memory state remains correct |

### 5.8 Accessibility and inclusivity

- Every tile, button, and menu item gets an accessible name/description (`set_accessible_name`); tiles announce `"<filename>, <n> stars"` and update when the rating changes.
- Focus is visible and native; the grid participates in the tab order with a clear focus indication on the focused tile.
- Selection is communicated by border *and* background (not color alone); text contrast follows the native theme.
- Keyboard-only operation reaches every core action; no action is mouse-only.
- Large text/DPI: fixed tile geometry scales with the window; the grid recomputes columns rather than clipping.

### 5.9 Visual polish rules

- Zero custom drawing: everything visible is a native control; the only styling is background colors and spacing.
- Consistent 8 px spacing rhythm; one accent color for selection; muted placeholders that never flash white.
- No layout shift when thumbnails arrive: reserve geometry first, replace pixels second.
- No animation in v1 (fade/transitions belong to the motion program, B-163); the app is smooth by virtue of never blocking.

## 6. User stories

### 6.1 GH-036 — Open and browse a folder of photos (P0)

**As a** user with a folder of photos, **I want to** open it and see my pictures as a grid of thumbnails, **so that** I can find images visually instead of by filename.

Acceptance criteria:

- "Open Folder…" is reachable from the File menu and `Ctrl+O`; the empty state offers the same action as a primary button.
- Choosing a folder starts a background scan; the status bar shows "Scanning… N files"; cancellation (Cancel button or `Esc`) stops the scan within 500 ms and leaves the previous album intact.
- Unsupported files are skipped silently; the status bar reports "N photos" when the scan completes.
- Placeholder tiles for the first page render within 200 ms of scan completion; tiles show filename captions; the first cached thumbnails appear within 1 s on the reference machine.
- The last opened folder is remembered and restored on launch when it still exists; otherwise the app starts in the OS Pictures directory.

Tasks: PG-110, PG-112, PG-114.

### 6.2 GH-037 — Thumbnails build in the background and are cached (P0)

**As a** user opening a large folder, **I want** thumbnails to build in the background and be remembered, **so that** the window never freezes and the second visit is instant.

Acceptance criteria:

- Scanning and thumbnail generation run off the UI thread; the window accepts input throughout (no blocking call in the event loop).
- At most two images are decoded concurrently; thumbnails are written atomically into `<app_data_dir>/native-gui/photo-gallery/cache/`.
- Cache keys include source path, modified time, size, and target geometry; changing a source file regenerates its thumbnail (unit-tested).
- Changing folders cancels pending work; stale thumbnails never appear in the new album (generation check, unit-tested).
- A corrupt image fails only its own tile; the rest of the album continues.

Tasks: PG-111, PG-114.

### 6.3 GH-038 — Select a photo and inspect its details (P0)

**As a** photographer, **I want** to select a photo and see a larger preview with its details, **so that** I can decide what to rate or open.

Acceptance criteria:

- Single click selects a photo; the inspector shows name, path, pixel dimensions, formatted file size, and modified date.
- The selection is highlighted by both border and background so it is visible in light and dark themes.
- Selection is identity-based: it survives sorting, filtering, and page extension (unit test).
- When the selected photo is not on the rendered page, the app renders the page containing it and scrolls it into view.

Tasks: PG-110, PG-112.

### 6.4 GH-039 — View a photo large and navigate with the keyboard (P0)

**As a** user, **I want** to open a photo, see it undistorted, and step through the album with the arrow keys, **so that** browsing feels immediate.

Acceptance criteria:

- `Enter` or double click opens the viewer for the selected photo; the image is aspect-preserving (`ImageFit::Contain`) on the dark backdrop.
- `←`/`→` step with wrap-around; `Home`/`End` jump to the ends; the index indicator shows `42 / 310`.
- The `Fit` / `1:1` toggle switches between fit-to-window and actual size (scrollable when larger than the viewport).
- `Esc` returns to the grid with the currently viewed photo selected.
- A failed photo shows an error panel with the reason; navigation still works.

Tasks: PG-101, PG-102, PG-113.

### 6.5 GH-040 — Run a slideshow hands-free (P1)

**As a** laptop user, **I want** to start a slideshow and have the app advance photos for me, **so that** I can enjoy an album without clicking.

Acceptance criteria:

- `Space` toggles play/pause; the interval is selectable (2 / 5 / 10 s) and can loop.
- Playback starts at the current photo; with loop off it stops on the last photo with a clear "replay" hint; with loop on it wraps to the first.
- Shell controls hide while playing; the status line shows `▶ 5s`; any navigation key pauses playback first.
- Mock tests drive a fake clock and assert the exact advance sequence, including pause, resume, interval change, and end-of-album behavior.
- `Esc` exits the slideshow, then closes the viewer on the next press.

Tasks: PG-110, PG-113 (depends on B-199 for GTK/Cocoa wake-up).

### 6.6 GH-041 — Rate and favorite photos that are remembered (P1)

**As an** archivist, **I want to** rate photos and mark favorites, **so that** I can find my keepers later.

Acceptance criteria:

- 0–5 rating and favorite toggle are reachable from the inspector and from digit/`F` keys in grid, viewer, and slideshow.
- Changes persist immediately and survive restart; the JSON store is versioned, written atomically (temp + rename), and rejects foreign versions without data loss.
- A Favorites pseudo-album and a `★ 3+` filter reflect the store; entries for missing files are pruned on load.
- Write failures surface in the status line while keeping in-memory state correct.

Tasks: PG-110, PG-114.

### 6.7 GH-042 — Find photos with search, filter, and sort (P0)

**As a** user with a large album, **I want to** filter by name and sort by date, size, or rating, **so that** I can find a photo without scrolling.

Acceptance criteria:

- The search box filters by case-insensitive filename substring; `Ctrl+F` focuses it; `Esc` clears it.
- Zero matches shows the "No photos match" state with a clear-filter action.
- Sort by name / modified / size / rating, ascending and descending, is available from the View menu and the inspector.
- Re-sorting or filtering keeps the selected photo selected and visible (unit test).

Tasks: PG-110, PG-112, PG-114.

### 6.8 GH-043 — Browse albums from the collections sidebar (P1)

**As an** archivist, **I want** a sidebar of places and folders, **so that** I can move between collections quickly.

Acceptance criteria:

- The sidebar lists Places (Home, Pictures, Desktop, Downloads) resolved via the existing user-directories dev-dependency, plus a Favorites entry.
- Subfolders of the library root render as a `TreeView` of albums with photo counts; clicking one filters the grid to that subtree.
- Counts update after a scan completes or ratings change; the sidebar reflects nesting depth of at least three levels.

Tasks: PG-110, PG-112.

### 6.9 GH-044 — Operate entirely from the keyboard (P1)

**As a** power user, **I want** every core action on a key, **so that** I never need the mouse.

Acceptance criteria:

- The keyboard map in section 5.6 is implemented and documented in the example and `docs/guides/tutorial.md`.
- Arrow-key navigation moves the grid selection with visible row/column behavior; PageUp/PageDown and Home/End work as specified.
- Tab order cycles sidebar → search → grid → inspector; focus is visible on each pane.
- Menus expose the same actions with native accelerators; tooltips include the shortcut (`Open (Enter)`).

Tasks: PG-112, PG-113.

### 6.10 GH-045 — Fail gracefully and never lose work (P0)

**As a** user, **I want** errors to be contained and explained, **so that** one bad file cannot break my session.

Acceptance criteria:

- A corrupt or unreadable image marks its tile and shows the reason in the inspector; the album stays navigable and no panic occurs.
- Unsupported extensions are skipped silently; a folder-level error shows an in-window message and keeps the previous album loaded.
- Rating/favorites write failures are reported without losing the in-memory change.
- Core modules contain no `unwrap`/`expect` on user-controlled data (reviewed during PG-110).

Tasks: PG-110, PG-111, PG-112.

### 6.11 GH-046 — Stay responsive with very large libraries (P1)

**As an** archivist with tens of thousands of photos, **I want** the app to stay responsive and bounded in memory, **so that** a big folder is not a problem.

Acceptance criteria:

- The grid renders at most 120 tiles per page ("Show more…" appends); live widget count is bounded regardless of folder size.
- Scanning 10,000 entries reports progress at least twice per second and cancels promptly; a generated 10k-file tree is used in the native smoke and a synthetic 10k-entry source in Mock tests.
- Full-size images are never retained after thumbnail generation; only cache paths live in the model (structural review + Mock assertion).
- Moving the selection past the rendered page extends the page automatically (unit test).

Tasks: PG-110, PG-111, PG-112, PG-114.

### 6.12 GH-047 — Native fidelity, accessibility, and theming (P1)

**As a** user, **I want** the gallery to feel like a real native application, **so that** it is pleasant and usable for everyone.

Acceptance criteria:

- Menus, folder chooser, alerts, and focus rings are native on GTK and Win32; there is no custom-drawn shell or webview.
- Tiles, viewer, and controls expose accessible names/descriptions (per the B-204 model) that update with rating/favorite state.
- Shell follows the native/system theme; only the viewer backdrop is intentionally dark.
- Tooltips explain actions and their shortcuts on the toolbar, tiles, and viewer controls.

Tasks: PG-112, PG-113 (consumes B-204+, B-229–B-232 where available).

### 6.13 GH-048 — Prove the workflow headlessly in CI (P0)

**As a** maintainer, **I want** the complete workflow exercised without a display, **so that** CI proves the app on every commit.

Acceptance criteria:

- `mock_photo_gallery` runs with default features and prints PASS/FAIL per scenario; at least 15 scenarios cover scan, page extension, filter, sort, selection stability, viewer navigation, slideshow sequencing, ratings round-trip, missing-file pruning, cache hit/miss, cancellation, and error containment.
- The core has at least 25 unit tests, including grid layout math at several viewport widths and cache-key invalidation.
- `cargo test`, `cargo check --examples`, and `cargo run --example mock_photo_gallery` pass; the Mock walkthrough is wired into the runner scripts.

Tasks: PG-114, PG-115.

### 6.14 GH-049 — Ship docs, screenshots, and release evidence (P2)

**As a** maintainer, **I want** the gallery documented and captured like the other flagship examples, **so that** adopters and the launch material can rely on it.

Acceptance criteria:

- `README.md` lists the gallery in the app-demo section and the example matrix; `docs/quality/testing-matrix.md` gains app coverage rows.
- Runner scripts include `gui_photo_gallery` and `mock_photo_gallery`; screenshots are captured for the Linux and Windows galleries with the standard verification script.
- `docs/guides/tutorial.md` gains a "thumbnail grid + async pipeline" walkthrough section built from this example.
- `CHANGELOG.md` records the epic; `docs/README.md` links this PRD.
- Optional organize actions (open in system viewer, reveal, confirm-then-trash) are documented, including their confirm dialog behavior.

Tasks: PG-115.

## 7. Architecture

### 7.1 Module layout

```
apps/native-gui-examples/examples/common/photo_gallery/
    mod.rs          — GalleryModel facade + re-exports
    library.rs      — PhotoSource trait, RealPhotoSource, MockPhotoSource, scan + album model
    state.rs        — selection, filter/sort/search, page window, viewer state, slideshow state machine
    ratings.rs      — versioned ratings/favorites/settings store (atomic JSON)
    thumbs.rs       — thumbnail requests, cache keys, worker pool, UiProxy messages
    layout.rs       — tile grid math (columns, page windows, content size)
apps/native-gui-examples/examples/gui_photo_gallery.rs    — thin native shell (cfg-gated native + fallback main)
apps/native-gui-examples/examples/mock_photo_gallery.rs   — headless scenario walkthrough (default features)
```

The thin entries contain no application logic; the native shell translates `UiEvent`s into `GalleryModel` actions and renders the model.

### 7.2 Data model (sketch)

```rust
pub trait PhotoSource {
    fn scan(&self, root: &Path, cancel: &TaskToken, on_progress: &mut dyn FnMut(usize)) -> ScanOutcome;
    fn metadata(&self, path: &Path) -> Option<SourceMetadata>; // size, modified
}

pub struct GalleryModel {
    pub photos: Vec<Photo>,          // stable order, identity = canonical path
    pub albums: Vec<Album>,
    pub selection: Option<PhotoId>,
    pub filter: Filter,              // All | Favorites | MinRating(u8)
    pub search: String,
    pub sort: SortKey, sort_descending: bool,
    pub page: usize,                 // rendered window in pages
    pub viewer: Option<ViewerState>, // index into `visible`
}

pub struct ViewerState { pub fit: FitMode, pub slideshow: Option<SlideshowState> }
pub struct SlideshowState { pub playing: bool, pub interval_secs: u32, pub looping: bool }

pub enum ThumbState { Pending, Ready(PathBuf), Failed(String) }
```

`visible()` applies filter + search + sort and returns indices; selection stores a `PhotoId` (stable path), never a row index.

### 7.3 Async pipeline

```mermaid
sequenceDiagram
    participant UI as UI thread (Ui)
    participant P as UiProxy channel
    participant W as Worker threads (≤2 decode)
    UI->>P: ScanRequest(root, generation)
    P->>W: scan(paths)
    W-->>P: ScanProgress(n) / ScanDone(photos, generation)
    UI->>P: ThumbRequest(photo ids, generation)
    W->>W: cache lookup → decode → resize_to_fill → atomic write
    W-->>P: ThumbReady(id, cache path) / ThumbFailed(id, reason)
    P-->>UI: drained in dispatch_events, stale generations dropped
```

- One `generation: u64` per folder/library change; every message carries it; the UI applies only the current generation.
- Queue capacity is the `UiProxy` default (256); workers coalesce duplicate thumbnail requests and skip work whose generation is stale.
- Scanning uses a cancel token checked between directory entries; progress is posted at most every 250 ms.

### 7.4 Thumbnail cache

- Target geometry: 320×240 source pixels (2× the 160×120 display tile), cover-cropped via `resize_to_fill`, encoded JPEG (quality 82) for opacity-free formats; PNG with alpha is letterboxed onto a neutral background before encoding so tiles are uniform.
- Cache path: `<app_data_dir>/native-gui/photo-gallery/cache/<key>.jpg` where `<key>` is a documented, dependency-free FNV-1a hash over `canonical_path | modified_ns | size | "320x240"`. No crypto dependency; stability is unit-tested.
- Writes are atomic (`.tmp` + rename), matching the todo-board/preferences pattern; a torn cache file can never be read.
- Cleanup: v1 does not evict (documented); a size-bounded LRU pass is a follow-up candidate.

### 7.5 Persistence

`<app_data_dir>/native-gui/photo-gallery/library.json`

```json
{
  "version": 1,
  "last_folder": "/home/user/Pictures",
  "ratings": { "/home/user/Pictures/a.jpg": 4 },
  "favorites": ["/home/user/Pictures/a.jpg"],
  "settings": { "sort": "modified", "sort_descending": true, "slide_interval_secs": 5, "loop": true }
}
```

- Load: missing file → defaults; foreign `version` → defaults + status warning (never partial-apply into a newer schema).
- Save: atomic temp + rename, driven by a dirty flag; failures surface in the status line.
- Missing-file entries are pruned on load when the source no longer exists.

### 7.6 Performance budgets

| Scenario | Target | Verification |
|----------|--------|--------------|
| Scan 10k entries (SSD, warm) | completes, progress ≥ 2 Hz, cancel ≤ 500 ms | native smoke + Mock cancellation test |
| First page of placeholder tiles after scan | ≤ 200 ms | native smoke timing note |
| Cached folder (100 photos) first thumbnails | ≤ 500 ms | native smoke timing note |
| Uncached thumbnail (12 MP JPEG) | ≤ 400 ms per image, ≤ 2 concurrent | thumbnail bench in Mock walkthrough (fixture sizes) |
| Widget count with a 50k-file library | bounded (≤ ~300 tiles live) | paged-grid unit test + Mock assertion |
| UI responsiveness | no single event-loop callback exceeds 50 ms | structural review + Mock timing assertion for apply steps |

### 7.7 Platform notes

- **GTK4**: tiles are `gtk::Picture` cells inside nested Box row containers; the grid container is a `ScrolledWindow`. Clickable images use a `GestureClick` (PG-101). Folder picking uses `FileChooserAction::SelectFolder` (PG-103).
- **Win32**: tiles are the owner-drawn `Image` control from B-215; fitting uses the shared `ImageFit` math (PG-102); click events come from `SS_NOTIFY`/`STN_CLICKED` bridged into the event queue (PG-101). Correct child reflow depends on the in-flight B-209 auto-layout lane; PG-112 verifies the grid on Windows after it lands.
- **Cocoa**: the new library APIs ship with Cocoa mappings in their rows (compile-verified cross-target from Windows per the `macos-verify` skill); the gallery example itself remains in the normal example lanes and does not block on live macOS evidence.
- **No custom drawing**: the app never uses `Canvas` in v1; the zoom/pan stretch row (PG-117) consumes the drawing program instead of inventing app-level rendering.

## 8. Library gaps (doc-first)

| Gap | Why the gallery needs it | Proposed API | Parity plan | Backlog |
|-----|--------------------------|--------------|-------------|---------|
| Clickable/activatable `Image` | A composed thumbnail grid needs per-tile click and keyboard activation; images currently emit no events and cannot be focused | `UiEvent::Clicked` (single click) + `UiEvent::Activated { widget_id, index: 0 }` (double click/Enter) from `WidgetKind::Image`; `set_focusable` support; `Ui::on_*` unchanged | Mock records/tests; GTK `GestureClick` on `Picture`; Win32 `SS_NOTIFY` + `STN_CLICKED` bridge; Cocoa click gesture (compile-verified) | PG-101 / B-235 |
| `ImageFit` | Freezes tile and viewer aspect semantics across backends instead of relying on per-backend defaults | `pub enum ImageFit { Contain, Cover, Fill, None }`; `WidgetSpec.image_fit`; `Ui::set_image_fit` | Mock metadata; GTK `ContentFit`; Win32 fit math in the existing owner-draw paint path; Cocoa `NSImageScaling` mapping | PG-102 / B-236 |
| Folder-pick mode for `FileChooserDialog` | "Open Folder…" is the primary entry point; the chooser is open-file only today (GTK uses `FileChooserAction::Open`) | `pub enum FileChooserMode { OpenFile, PickFolder }`; `WidgetSpec.file_chooser_mode`; `Ui::set_file_chooser_mode` | Mock records the mode; GTK `SelectFolder` action + label; Win32 `SHBrowseForFolderW`; Cocoa `NSOpenPanel.canChooseDirectories` | PG-103 / B-237 |
| GTK/Cocoa async wake-up (existing) | Slideshow ticks and thumbnail arrivals should apply promptly on Linux/macOS, not only at the next organic event | `Backend::wake_handle` for GTK/Cocoa | Existing row | B-199 (consume) |
| Win32 automatic child layout (existing, in flight) | The paged grid composes row containers; Windows must honor explicit child sizes and stack rows | `reflow_from`/`reflow_children` | Existing row | B-209 (consume) |
| Accessibility/focus contracts (existing) | Tile names, focus order, and keyboard navigation | `set_accessible_name`, `set_focusable`, `KeyDown` | Existing rows (B-204/B-223–B-225) | consume where landed |

Interim fallbacks if a library row is not yet done: folder picking can fall back to choosing any photo and scanning its parent folder (works on GTK/Win32 today); tile selection can be approximated by a `ListView` filmstrip; the viewer's `1:1` toggle degrades to `Fit`-only. The epic should land PG-101–PG-103 before PG-112/PG-113 so the fallbacks stay unused.

## 9. Delivery plan

| Phase | Task rows | Content | Gate |
|-------|-----------|---------|------|
| A — Design & libraries | PG-100 (roadmap designs), PG-101 (clickable Image), PG-102 (`ImageFit`), PG-103 (folder picker) | doc-first designs, then the three portable APIs with Mock/GTK/Win32 parity and Cocoa mappings | `cargo test`, `cargo check --examples`, GTK lib checks, Cocoa cross-target checks |
| B — Core & pipeline | PG-110 (gallery core), PG-111 (thumbnail pipeline) | model, scan, filter/sort, viewer/slideshow state, ratings store, layout math, cache + workers + fixtures | core unit tests ≥ 25; `cargo test`; Mock walkthrough scenarios pass incrementally |
| C — Shell & UX | PG-112 (native shell), PG-113 (viewer + slideshow) | layout, menus/shortcuts, paged grid, inspector, dark viewer, slideshow controls | `cargo check --examples` (+ gtk-backend), native smoke, screenshots |
| D — Proof & docs | PG-114 (mock walkthrough + tests), PG-115 (docs/scripts/screenshots) | ≥ 15 headless scenarios, runner/docs/gallery/changelog sync | full gates + `mock_photo_gallery` PASS + gallery verify |
| E — Stretch | PG-116 (EXIF orientation + huge-image handling), PG-117 (Canvas zoom/pan) | orientation-aware thumbnails, decode-size limits, zoom/pan viewer on the drawing API | per-row gates; PG-117 additionally depends on B-118/B-122/B-125 |

Sub-rows PG-116/PG-117 are explicitly optional: the epic closes when Phases A–D land and GH-036–GH-048 pass.

## 10. Success metrics

### 10.1 User-centric metrics

- Open a folder → recognizable photos on screen in under 2 s for a 100-photo folder (cold cache), under 500 ms warm.
- Zero window-freeze reports in the native smoke: no scan or thumbnail operation blocks input.
- Every core action (open, select, rate, favorite, view next, play/pause) takes two interactions or fewer; all have keyboard equivalents.
- A returning user's favorites/ratings and last folder are restored on launch 100% of the time in tests.

### 10.2 Business metrics

- The gallery becomes the README's lead visual example with screenshots in the Linux and Windows galleries.
- At least one external demo, article, or social post features the gallery.
- The three library gaps land with Mock + GTK + Win32 parity and paired tests, with Cocoa mappings compile-verified.

### 10.3 Technical metrics

- `cargo test` and `cargo check --examples` pass with default features; GTK lanes pass on Linux.
- `mock_photo_gallery` runs headlessly with ≥ 15 scenarios; the core has ≥ 25 unit tests.
- Core modules contain no `unwrap`/`expect` on user-controlled data and no UI-thread blocking calls.
- No new runtime dependencies; dev-dependencies stay limited to `image` (decode/resize), reusing existing `dirs`/`open`/`trash`.
- The app uses no `#[cfg(target_os = ...)]` workarounds inside the shared example code (AGENTS.md rule).

## 11. Risks and mitigations

| Risk | Impact | Mitigation |
|------|--------|------------|
| Backend-specific image rendering differences | Tiles/viewer look different; UX suffers | Thumbnails are generated to exact fixed geometry by the app; `ImageFit` freezes viewer behavior; per-backend screenshots verify |
| GTK/Cocoa wake-up gap (B-199) makes slideshow ticks laggy | Slideshow feels broken on Linux | PG-113 uses a bounded polling fallback and a comment pointing at B-199; the slideshow is P1, not part of the P0 flow |
| Win32 child layout is mid-repair (B-209) | Grid composition may misrender on Windows | PG-112 verifies after B-209 lands; the grid uses only container composition and explicit sizes, the shapes B-209 targets |
| No virtualization API (no scroll-offset events) | 50k-photo folders could create too many widgets | Paged grid (120/page, bounded widget count); selection auto-extends pages; documented limitation, not a silent cap |
| Huge images (50 MP) exhaust memory during decode | Worker OOM / slowdown | ≤ 2 concurrent decodes; PG-116 adds decode-size limits/downscale-on-load; failures contained per tile |
| EXIF orientation ignored in v1 | Portrait photos may show sideways | Explicit v1 limitation; PG-116 adds orientation handling and regenerates thumbnails |
| Cached thumbnails grow unboundedly | Disk usage creep | Documented v1 limitation; LRU cleanup is a follow-up row candidate |
| `image` dev-dependency adds build weight | Slower example builds | Dev-dependency only (never the library); feature-minimal default formats |
| Scope creep toward editing/organizing | Epic never closes | Non-goals are explicit; organize actions capped at open/reveal/trash; editing has no row |

## 12. Open decisions

- **Multi-select** (P2): v1 is single-selection. The model keeps identity-based selection so Ctrl/Shift click can be added in PG-112 follow-up without reworking state.
- **Caption visibility**: always-visible single-line caption is the default; a "captions off" toggle can be added if the inspector proves sufficient.
- **Favorites representation**: both a sidebar pseudo-album and an inspector heart ship in v1; a dedicated filter chip row is deferred.
- **Cache eviction**: deferred; revisit if the example is used on large libraries by real adopters.
- **`image` crate feature set**: decide in PG-111 whether WebP decode is worth the extra weight (format list in section 4 assumes it is).
