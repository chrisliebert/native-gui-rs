# Preferences — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_preferences`](../../apps/native-gui-examples/examples/gui_preferences.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_preferences`.

**Sample data.** Customized multi-tab settings document covering general startup, editor typography, and advanced diagnostic options with live bounds validation.

## Actions

- [Preferences Dialog Overview](#overview) — *Launch*
- [Set Application Theme](#select-theme) — *General tab › Theme combo › Light*
- [Toggle Automatic Update Check](#toggle-updates) — *General tab › Checkbox*
- [Customize Editor Font Size](#customize-font) — *Editor tab › Font spin*
- [Font Size Validation Error](#validation-error) — *Editor tab › Font size 40*
- [Toggle Advanced Options Section](#expand-advanced) — *Advanced tab › Toggle button*
- [Save Preferences](#save-preferences) — *Actions › Save*
- [Reset to Default Settings](#reset-defaults) — *Actions › Reset Defaults*

<a id="overview"></a>

## Preferences Dialog Overview

**Trigger:** Launch · **Step id:** `overview`

Initial preferences dialog loaded with customized user settings.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/overview.png"><img src="../screenshots/windows/showcase/gui_preferences/overview.png" width="480" alt="Preferences: Preferences dialog overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/overview.png"><img src="../screenshots/macos/showcase/gui_preferences/overview.png" width="480" alt="Preferences: Preferences dialog overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/overview.png"><img src="../screenshots/linux/showcase/gui_preferences/overview.png" width="480" alt="Preferences: Preferences dialog overview (Linux)"></a> |

<a id="select-theme"></a>

## Set Application Theme

**Trigger:** General tab › Theme combo › Light · **Step id:** `select-theme`

Updates theme preference marking document dirty.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/select-theme.png"><img src="../screenshots/windows/showcase/gui_preferences/select-theme.png" width="480" alt="Preferences: Set application theme (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/select-theme.png"><img src="../screenshots/macos/showcase/gui_preferences/select-theme.png" width="480" alt="Preferences: Set application theme (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/select-theme.png"><img src="../screenshots/linux/showcase/gui_preferences/select-theme.png" width="480" alt="Preferences: Set application theme (Linux)"></a> |

<a id="toggle-updates"></a>

## Toggle Automatic Update Check

**Trigger:** General tab › Checkbox · **Step id:** `toggle-updates`

Toggles update checking behavior.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/toggle-updates.png"><img src="../screenshots/windows/showcase/gui_preferences/toggle-updates.png" width="480" alt="Preferences: Toggle automatic update check (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/toggle-updates.png"><img src="../screenshots/macos/showcase/gui_preferences/toggle-updates.png" width="480" alt="Preferences: Toggle automatic update check (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/toggle-updates.png"><img src="../screenshots/linux/showcase/gui_preferences/toggle-updates.png" width="480" alt="Preferences: Toggle automatic update check (Linux)"></a> |

<a id="customize-font"></a>

## Customize Editor Font Size

**Trigger:** Editor tab › Font spin · **Step id:** `customize-font`

Sets editor font size to 18pt within allowed bounds.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/customize-font.png"><img src="../screenshots/windows/showcase/gui_preferences/customize-font.png" width="480" alt="Preferences: Customize editor font size (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/customize-font.png"><img src="../screenshots/macos/showcase/gui_preferences/customize-font.png" width="480" alt="Preferences: Customize editor font size (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/customize-font.png"><img src="../screenshots/linux/showcase/gui_preferences/customize-font.png" width="480" alt="Preferences: Customize editor font size (Linux)"></a> |

<a id="validation-error"></a>

## Font Size Validation Error

**Trigger:** Editor tab › Font size 40 · **Step id:** `validation-error`

Attempting to exceed maximum font size 32 displays validation error message.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/validation-error.png"><img src="../screenshots/windows/showcase/gui_preferences/validation-error.png" width="480" alt="Preferences: Font size validation error (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/validation-error.png"><img src="../screenshots/macos/showcase/gui_preferences/validation-error.png" width="480" alt="Preferences: Font size validation error (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/validation-error.png"><img src="../screenshots/linux/showcase/gui_preferences/validation-error.png" width="480" alt="Preferences: Font size validation error (Linux)"></a> |

<a id="expand-advanced"></a>

## Toggle Advanced Options Section

**Trigger:** Advanced tab › Toggle button · **Step id:** `expand-advanced`

Expands or collapses diagnostic options container.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/expand-advanced.png"><img src="../screenshots/windows/showcase/gui_preferences/expand-advanced.png" width="480" alt="Preferences: Toggle advanced options section (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/expand-advanced.png"><img src="../screenshots/macos/showcase/gui_preferences/expand-advanced.png" width="480" alt="Preferences: Toggle advanced options section (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/expand-advanced.png"><img src="../screenshots/linux/showcase/gui_preferences/expand-advanced.png" width="480" alt="Preferences: Toggle advanced options section (Linux)"></a> |

<a id="save-preferences"></a>

## Save Preferences

**Trigger:** Actions › Save · **Step id:** `save-preferences`

Saves customized preferences to disk.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/save-preferences.png"><img src="../screenshots/windows/showcase/gui_preferences/save-preferences.png" width="480" alt="Preferences: Save preferences (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/save-preferences.png"><img src="../screenshots/macos/showcase/gui_preferences/save-preferences.png" width="480" alt="Preferences: Save preferences (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/save-preferences.png"><img src="../screenshots/linux/showcase/gui_preferences/save-preferences.png" width="480" alt="Preferences: Save preferences (Linux)"></a> |

<a id="reset-defaults"></a>

## Reset to Default Settings

**Trigger:** Actions › Reset Defaults · **Step id:** `reset-defaults`

Restores factory default preferences.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_preferences/reset-defaults.png"><img src="../screenshots/windows/showcase/gui_preferences/reset-defaults.png" width="480" alt="Preferences: Reset to default settings (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_preferences/reset-defaults.png"><img src="../screenshots/macos/showcase/gui_preferences/reset-defaults.png" width="480" alt="Preferences: Reset to default settings (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_preferences/reset-defaults.png"><img src="../screenshots/linux/showcase/gui_preferences/reset-defaults.png" width="480" alt="Preferences: Reset to default settings (Linux)"></a> |
