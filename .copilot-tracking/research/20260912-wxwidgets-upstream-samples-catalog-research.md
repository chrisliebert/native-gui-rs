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
- `docs/widget-expansion-roadmap.md`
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

Classification uses three evidence-based labels:

- **APP**: a coherent end-user workflow or usable utility (for example archive manipulation, media playback, rich-text editing, or web browsing).
- **LAB**: a broad interactive showcase/workbench combining many facets of one subsystem; useful as a reference but primarily diagnostic.
- **PROBE**: a focused control, API, integration, or platform diagnostic. Helper processes are marked **INFRA** rather than counted as user-facing examples.

Feature gates are distinct from platform restrictions. For example OpenGL, HTML, media, rich-text, ribbon, property-grid, exceptions, and STC samples require optional wxWidgets build features but are not inherently single-platform.

The official manual explicitly characterizes `typetest` as more a set of tests than a didactic sample and recommends moving it under tests. This supports classifying it as a diagnostic **PROBE**, not an application example.

### Complete Examples

```text
Pending verified representative examples.
```

### API and Schema Documentation

- Snapshot: `wxWidgets/wxWidgets@f854225f8c6709669b9a26f1d169fea76861fe67` (`master`, observed 2026-09-12).
- Scope: 89 sample directories; 107 declared executable targets; one declared DLL target (`my_dll`); one conditional shared renderer plugin (`renddll`).
- Unit of catalog: one row per top-level directory, with every nested or cooperating program named in that row.
- Port notation: `All` means conceptually cross-platform across primary wxWidgets desktop ports, subject to feature availability; explicit `Win`, `macOS`, or backend notes identify source/build restrictions.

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

Use the complete upstream source tree at a pinned `master` commit. Treat per-directory build definitions and source entry points as the program inventory authority, source header comments and UI/menu behavior as the purpose authority, and preprocessor/build gates as the platform authority. Recommend only concepts that fit a small backend-agnostic Rust API and can be covered by Mock plus native backends.

## Implementation Guidance

- **Objectives**: Produce a compact, exhaustive, source-backed comparison catalog.
- **Key Tasks**: Pin commit; enumerate directories/program targets; inspect purpose and platform gates; classify; compare with local examples; rank portable gaps.
- **Dependencies**: GitHub canonical tree, per-sample build manifests/source, local example gallery and widget roadmap.
- **Success Criteria**: Every current sample directory/program appears once with a source path/URL, purpose, classification, platform note, and a defensible portability disposition.