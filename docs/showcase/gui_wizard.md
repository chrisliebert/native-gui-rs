# Setup Wizard — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_wizard`](../../apps/native-gui-examples/examples/gui_wizard.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_wizard`.

**Sample data.** Multi-step setup flow walking through user details, subscription plans, credit card billing, review confirmation, and final completion.

## Actions

- [Wizard Step 1: User Details](#overview) — *Launch*
- [Invalid Email Validation Error](#validation-error) — *Next without valid email*
- [Wizard Step 2: Subscription Plan](#fill-details-next) — *Fill valid details › Next*
- [Wizard Step 3: Billing Details](#select-plan-next) — *Select Team plan › Next*
- [Wizard Step 4: Review and Confirmation](#fill-card-next) — *Enter credit card › Next*
- [Terms Agreement Requirement](#terms-validation) — *Finish without agreeing to terms*
- [Wizard Step 5: Setup Complete](#complete-wizard) — *Agree to terms › Finish*
- [Navigate Back to Previous Step](#back-navigation) — *Plan page › Back*

<a id="overview"></a>

## Wizard Step 1: User Details

**Trigger:** Launch · **Step id:** `overview`

Initial page of the setup wizard collecting user name and email.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/overview.png"><img src="../screenshots/windows/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/overview.png"><img src="../screenshots/macos/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/overview.png"><img src="../screenshots/linux/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (Linux)"></a> |

<a id="validation-error"></a>

## Invalid Email Validation Error

**Trigger:** Next without valid email · **Step id:** `validation-error`

Attempting forward navigation with an invalid email shows error status.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/validation-error.png"><img src="../screenshots/windows/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/validation-error.png"><img src="../screenshots/macos/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/validation-error.png"><img src="../screenshots/linux/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (Linux)"></a> |

<a id="fill-details-next"></a>

## Wizard Step 2: Subscription Plan

**Trigger:** Fill valid details › Next · **Step id:** `fill-details-next`

Submits valid user details and advances to the plan selection page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/windows/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/macos/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/linux/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (Linux)"></a> |

<a id="select-plan-next"></a>

## Wizard Step 3: Billing Details

**Trigger:** Select Team plan › Next · **Step id:** `select-plan-next`

Selects paid Team plan and transitions to the payment billing page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/windows/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/macos/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/linux/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (Linux)"></a> |

<a id="fill-card-next"></a>

## Wizard Step 4: Review and Confirmation

**Trigger:** Enter credit card › Next · **Step id:** `fill-card-next`

Submits card details and advances to the review and confirmation page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/windows/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/macos/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/linux/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (Linux)"></a> |

<a id="terms-validation"></a>

## Terms Agreement Requirement

**Trigger:** Finish without agreeing to terms · **Step id:** `terms-validation`

Displays validation requiring agreement before completing setup.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/windows/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/macos/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/linux/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (Linux)"></a> |

<a id="complete-wizard"></a>

## Wizard Step 5: Setup Complete

**Trigger:** Agree to terms › Finish · **Step id:** `complete-wizard`

Accepts terms and finishes the flow arriving at the Done page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/windows/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/macos/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/linux/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (Linux)"></a> |

<a id="back-navigation"></a>

## Navigate Back to Previous Step

**Trigger:** Plan page › Back · **Step id:** `back-navigation`

Navigates backwards from Plan selection to User details page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/windows/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/macos/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/linux/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (Linux)"></a> |
