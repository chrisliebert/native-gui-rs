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
| <a href="../screenshots/windows/showcase/gui_batch_renamer/initial-scan.png"><img src="../screenshots/windows/showcase/gui_batch_renamer/initial-scan.png" width="480" alt="Batch Renamer Action Tour: Initial Folder Scan (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_batch_renamer/initial-scan.png"><img src="../screenshots/macos/showcase/gui_batch_renamer/initial-scan.png" width="480" alt="Batch Renamer Action Tour: Initial Folder Scan (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_batch_renamer/initial-scan.png"><img src="../screenshots/linux/showcase/gui_batch_renamer/initial-scan.png" width="480" alt="Batch Renamer Action Tour: Initial Folder Scan (Linux)"></a> |

<a id="prefix-rule"></a>

## Add Prefix Rule

**Trigger:** Prefix input › Preview · **Step id:** `prefix-rule`

Specify a custom prefix and preview the computed renamed filename table.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_batch_renamer/prefix-rule.png"><img src="../screenshots/windows/showcase/gui_batch_renamer/prefix-rule.png" width="480" alt="Batch Renamer Action Tour: Add Prefix Rule (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_batch_renamer/prefix-rule.png"><img src="../screenshots/macos/showcase/gui_batch_renamer/prefix-rule.png" width="480" alt="Batch Renamer Action Tour: Add Prefix Rule (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_batch_renamer/prefix-rule.png"><img src="../screenshots/linux/showcase/gui_batch_renamer/prefix-rule.png" width="480" alt="Batch Renamer Action Tour: Add Prefix Rule (Linux)"></a> |

<a id="find-replace-rule"></a>

## Find and Replace Rule

**Trigger:** Find & Replace inputs › Preview · **Step id:** `find-replace-rule`

Replace 'IMG_' with 'photo_' across all matching files in the preview plan.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_batch_renamer/find-replace-rule.png"><img src="../screenshots/windows/showcase/gui_batch_renamer/find-replace-rule.png" width="480" alt="Batch Renamer Action Tour: Find and Replace Rule (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_batch_renamer/find-replace-rule.png"><img src="../screenshots/macos/showcase/gui_batch_renamer/find-replace-rule.png" width="480" alt="Batch Renamer Action Tour: Find and Replace Rule (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_batch_renamer/find-replace-rule.png"><img src="../screenshots/linux/showcase/gui_batch_renamer/find-replace-rule.png" width="480" alt="Batch Renamer Action Tour: Find and Replace Rule (Linux)"></a> |

<a id="numbering-rule"></a>

## Sequential Numbering Rule

**Trigger:** Numbering inputs › Preview · **Step id:** `numbering-rule`

Append 3-digit zero-padded sequential numbers starting from 100.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_batch_renamer/numbering-rule.png"><img src="../screenshots/windows/showcase/gui_batch_renamer/numbering-rule.png" width="480" alt="Batch Renamer Action Tour: Sequential Numbering Rule (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_batch_renamer/numbering-rule.png"><img src="../screenshots/macos/showcase/gui_batch_renamer/numbering-rule.png" width="480" alt="Batch Renamer Action Tour: Sequential Numbering Rule (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_batch_renamer/numbering-rule.png"><img src="../screenshots/linux/showcase/gui_batch_renamer/numbering-rule.png" width="480" alt="Batch Renamer Action Tour: Sequential Numbering Rule (Linux)"></a> |

<a id="clear-rules"></a>

## Clear All Rules

**Trigger:** Clear button · **Step id:** `clear-rules`

Reset all rule inputs and invalidate the current preview plan.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_batch_renamer/clear-rules.png"><img src="../screenshots/windows/showcase/gui_batch_renamer/clear-rules.png" width="480" alt="Batch Renamer Action Tour: Clear All Rules (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_batch_renamer/clear-rules.png"><img src="../screenshots/macos/showcase/gui_batch_renamer/clear-rules.png" width="480" alt="Batch Renamer Action Tour: Clear All Rules (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_batch_renamer/clear-rules.png"><img src="../screenshots/linux/showcase/gui_batch_renamer/clear-rules.png" width="480" alt="Batch Renamer Action Tour: Clear All Rules (Linux)"></a> |
