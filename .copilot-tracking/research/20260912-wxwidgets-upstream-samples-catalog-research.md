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

### Code Search Results

- `wxWidgets|sample catalog|example gallery|application-level|diagnostic`
  - Local references establish outcome parity rather than API/ABI cloning and require examples to exercise shared portable behavior. No pre-existing upstream wxWidgets sample catalog was found.
- `samples/*` directory inventory versus `samples/samples.bkl`
  - The upstream tree contains sample directories not included in the aggregate Bakefile enumeration, including `debugrpt`, `fswatcher`, `taskbarbutton`, and `xti`; these must still be cataloged as current source-tree samples.

### External Research

- #githubRepo:"wxWidgets/wxWidgets samples tree master"
  - Canonical repository is `wxWidgets/wxWidgets`; GitHub reports `master` as the default branch. The root README describes more than one hundred examples and primary Windows, GTK/Unix, and macOS/Cocoa support.
- #fetch:https://api.github.com/repos/wxWidgets/wxWidgets
  - Verified `default_branch: master`, repository activity through 2026-09-11, and current repository metadata on 2026-09-12.
- #fetch:https://github.com/wxWidgets/wxWidgets/tree/master/samples
  - Verified the canonical top-level samples tree and every visible sample directory.
- #fetch:https://raw.githubusercontent.com/wxWidgets/wxWidgets/master/samples/samples.bkl
  - Verified aggregate subprojects and build conditions: HTML, exceptions, media, property-grid, ribbon, rich-text, STC, XRC, and MSVC/MFC gates.

### Project Conventions

- Standards referenced: `AGENTS.md`, `docs/advanced-controls-five-year-plan.md`, `docs/test-plan.md`
- Instructions followed: research-only analysis; no source/configuration changes; compare portable behavior rather than wxWidgets API identity; distinguish application workflows from narrow API probes.

## Key Discoveries

### Project Structure

The authoritative scope is the complete `samples/` source tree on the current `master` branch, not only the aggregate default-build list. Top-level directories can contain one executable, multiple cooperating executables, or nested variants, so program-level enumeration must be derived from per-directory build manifests and source entry points.

### Implementation Patterns

Pending complete source and build-manifest analysis.

### Complete Examples

```text
Pending verified representative examples.
```

### API and Schema Documentation

Pending complete catalog and classification schema.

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

## Recommended Approach

Use the complete upstream source tree at a pinned `master` commit. Treat per-directory build definitions and source entry points as the program inventory authority, source header comments and UI/menu behavior as the purpose authority, and preprocessor/build gates as the platform authority. Recommend only concepts that fit a small backend-agnostic Rust API and can be covered by Mock plus native backends.

## Implementation Guidance

- **Objectives**: Produce a compact, exhaustive, source-backed comparison catalog.
- **Key Tasks**: Pin commit; enumerate directories/program targets; inspect purpose and platform gates; classify; compare with local examples; rank portable gaps.
- **Dependencies**: GitHub canonical tree, per-sample build manifests/source, local example gallery and widget roadmap.
- **Success Criteria**: Every current sample directory/program appears once with a source path/URL, purpose, classification, platform note, and a defensible portability disposition.