# Batch Renamer Action Tour — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_batch_renamer`](../../apps/native-gui-examples/examples/gui_batch_renamer.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_batch_renamer`.

**Sample data.** Deterministic folder with 9 image, report, and data files for rule-based batch renaming.

## Actions

- [Initial Folder Scan](#initial-scan) — *Startup*
- [Add Prefix Rule](#prefix-rule) — *Prefix input › Preview*
- [Find and Replace Rule](#find-replace-rule) — *Find & Replace inputs › Preview*
- [Sequential Numbering Rule](#numbering-rule) — *Numbering inputs › Preview*
- [Clear All Rules](#clear-rules) — *Clear button*

<a id="initial-scan"></a>

## Initial Folder Scan

**Trigger:** Startup · **Step id:** `initial-scan`

Initial scan of the target folder populated in the file list.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="prefix-rule"></a>

## Add Prefix Rule

**Trigger:** Prefix input › Preview · **Step id:** `prefix-rule`

Specify a custom prefix and preview the computed renamed filename table.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="find-replace-rule"></a>

## Find and Replace Rule

**Trigger:** Find & Replace inputs › Preview · **Step id:** `find-replace-rule`

Replace 'IMG_' with 'photo_' across all matching files in the preview plan.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="numbering-rule"></a>

## Sequential Numbering Rule

**Trigger:** Numbering inputs › Preview · **Step id:** `numbering-rule`

Append 3-digit zero-padded sequential numbers starting from 100.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="clear-rules"></a>

## Clear All Rules

**Trigger:** Clear button · **Step id:** `clear-rules`

Reset all rule inputs and invalidate the current preview plan.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |
