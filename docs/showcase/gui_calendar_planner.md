# Calendar Planner — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_calendar_planner`](../../apps/native-gui-examples/examples/gui_calendar_planner.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_calendar_planner`.

**Sample data.** Pre-populated schedule with 6 booked appointments across September 15 and September 16, exercising appointment creation, notes editing, selection inspection, date switching, and validation.

## Actions

- [Booked Sample Appointments](#overview) — *Launch*
- [Inspect Appointment Details](#select-appointment) — *Appointments list › Row 1*
- [Book New Appointment](#add-appointment) — *Add appointment form › Add or update*
- [Appointment Title Validation Error](#validation-error) — *Add with empty title*
- [Switch Calendar Date](#switch-date) — *Date picker › 2026-09-16*
- [Delete Selected Appointment](#delete-appointment) — *Delete selected*
- [Save Appointments to Store](#save-planner) — *Save*

<a id="overview"></a>

## Booked Sample Appointments

**Trigger:** Launch · **Step id:** `overview`

Initial planner view on 2026-09-15 showing 4 scheduled appointments.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/overview.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/overview.png" width="480" alt="Calendar Planner: Booked sample appointments (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/overview.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/overview.png" width="480" alt="Calendar Planner: Booked sample appointments (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/overview.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/overview.png" width="480" alt="Calendar Planner: Booked sample appointments (Linux)"></a> |

<a id="select-appointment"></a>

## Inspect Appointment Details

**Trigger:** Appointments list › Row 1 · **Step id:** `select-appointment`

Selecting Design Review loads its title and notes into the edit inputs.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/select-appointment.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/select-appointment.png" width="480" alt="Calendar Planner: Inspect appointment details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/select-appointment.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/select-appointment.png" width="480" alt="Calendar Planner: Inspect appointment details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/select-appointment.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/select-appointment.png" width="480" alt="Calendar Planner: Inspect appointment details (Linux)"></a> |

<a id="add-appointment"></a>

## Book New Appointment

**Trigger:** Add appointment form › Add or update · **Step id:** `add-appointment`

Adds a team dinner appointment to the current date schedule.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/add-appointment.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/add-appointment.png" width="480" alt="Calendar Planner: Book new appointment (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/add-appointment.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/add-appointment.png" width="480" alt="Calendar Planner: Book new appointment (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/add-appointment.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/add-appointment.png" width="480" alt="Calendar Planner: Book new appointment (Linux)"></a> |

<a id="validation-error"></a>

## Appointment Title Validation Error

**Trigger:** Add with empty title · **Step id:** `validation-error`

Attempting to add an appointment without a title triggers validation feedback.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/validation-error.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/validation-error.png" width="480" alt="Calendar Planner: Appointment title validation error (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/validation-error.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/validation-error.png" width="480" alt="Calendar Planner: Appointment title validation error (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/validation-error.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/validation-error.png" width="480" alt="Calendar Planner: Appointment title validation error (Linux)"></a> |

<a id="switch-date"></a>

## Switch Calendar Date

**Trigger:** Date picker › 2026-09-16 · **Step id:** `switch-date`

Switches calendar date to 2026-09-16 displaying 2 booked appointments.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/switch-date.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/switch-date.png" width="480" alt="Calendar Planner: Switch calendar date (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/switch-date.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/switch-date.png" width="480" alt="Calendar Planner: Switch calendar date (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/switch-date.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/switch-date.png" width="480" alt="Calendar Planner: Switch calendar date (Linux)"></a> |

<a id="delete-appointment"></a>

## Delete Selected Appointment

**Trigger:** Delete selected · **Step id:** `delete-appointment`

Deletes the selected appointment from the schedule.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/delete-appointment.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/delete-appointment.png" width="480" alt="Calendar Planner: Delete selected appointment (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/delete-appointment.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/delete-appointment.png" width="480" alt="Calendar Planner: Delete selected appointment (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/delete-appointment.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/delete-appointment.png" width="480" alt="Calendar Planner: Delete selected appointment (Linux)"></a> |

<a id="save-planner"></a>

## Save Appointments to Store

**Trigger:** Save · **Step id:** `save-planner`

Persists schedule appointments to file storage.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_calendar_planner/save-planner.png"><img src="../screenshots/windows/showcase/gui_calendar_planner/save-planner.png" width="480" alt="Calendar Planner: Save appointments to store (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_calendar_planner/save-planner.png"><img src="../screenshots/macos/showcase/gui_calendar_planner/save-planner.png" width="480" alt="Calendar Planner: Save appointments to store (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_calendar_planner/save-planner.png"><img src="../screenshots/linux/showcase/gui_calendar_planner/save-planner.png" width="480" alt="Calendar Planner: Save appointments to store (Linux)"></a> |
