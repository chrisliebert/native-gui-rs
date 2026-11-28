# Setup Wizard — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_wizard`](../../apps/native-gui-examples/examples/gui_wizard.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_wizard`.

**Sample data.** Multi-step setup flow walking through user details, subscription plans, credit card billing, review confirmation, and final completion.

## Actions

- [Wizard step 1: User details](#overview) — *Launch*
- [Invalid email validation error](#validation-error) — *Next without valid email*
- [Wizard step 2: Subscription plan](#fill-details-next) — *Fill valid details › Next*
- [Wizard step 3: Billing details](#select-plan-next) — *Select Team plan › Next*
- [Wizard step 4: Review and confirmation](#fill-card-next) — *Enter credit card › Next*
- [Terms agreement requirement](#terms-validation) — *Finish without agreeing to terms*
- [Wizard step 5: Setup complete](#complete-wizard) — *Agree to terms › Finish*
- [Navigate back to previous step](#back-navigation) — *Plan page › Back*

<a id="overview"></a>

## Wizard step 1: User details

**Trigger:** Launch · **Step id:** `overview`

Initial page of the setup wizard collecting user name and email.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/overview.png"><img src="../screenshots/windows/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/overview.png"><img src="../screenshots/macos/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/overview.png"><img src="../screenshots/linux/showcase/gui_wizard/overview.png" width="480" alt="Setup Wizard: Wizard step 1: User details (Linux)"></a> |

<a id="validation-error"></a>

## Invalid email validation error

**Trigger:** Next without valid email · **Step id:** `validation-error`

Attempting forward navigation with an invalid email shows error status.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/validation-error.png"><img src="../screenshots/windows/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/validation-error.png"><img src="../screenshots/macos/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/validation-error.png"><img src="../screenshots/linux/showcase/gui_wizard/validation-error.png" width="480" alt="Setup Wizard: Invalid email validation error (Linux)"></a> |

<a id="fill-details-next"></a>

## Wizard step 2: Subscription plan

**Trigger:** Fill valid details › Next · **Step id:** `fill-details-next`

Submits valid user details and advances to the plan selection page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/windows/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/macos/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/fill-details-next.png"><img src="../screenshots/linux/showcase/gui_wizard/fill-details-next.png" width="480" alt="Setup Wizard: Wizard step 2: Subscription plan (Linux)"></a> |

<a id="select-plan-next"></a>

## Wizard step 3: Billing details

**Trigger:** Select Team plan › Next · **Step id:** `select-plan-next`

Selects paid Team plan and transitions to the payment billing page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/windows/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/macos/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/select-plan-next.png"><img src="../screenshots/linux/showcase/gui_wizard/select-plan-next.png" width="480" alt="Setup Wizard: Wizard step 3: Billing details (Linux)"></a> |

<a id="fill-card-next"></a>

## Wizard step 4: Review and confirmation

**Trigger:** Enter credit card › Next · **Step id:** `fill-card-next`

Submits card details and advances to the review and confirmation page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/windows/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/macos/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/fill-card-next.png"><img src="../screenshots/linux/showcase/gui_wizard/fill-card-next.png" width="480" alt="Setup Wizard: Wizard step 4: Review and confirmation (Linux)"></a> |

<a id="terms-validation"></a>

## Terms agreement requirement

**Trigger:** Finish without agreeing to terms · **Step id:** `terms-validation`

Displays validation requiring agreement before completing setup.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/windows/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/macos/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/terms-validation.png"><img src="../screenshots/linux/showcase/gui_wizard/terms-validation.png" width="480" alt="Setup Wizard: Terms agreement requirement (Linux)"></a> |

<a id="complete-wizard"></a>

## Wizard step 5: Setup complete

**Trigger:** Agree to terms › Finish · **Step id:** `complete-wizard`

Accepts terms and finishes the flow arriving at the Done page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/windows/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/macos/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/complete-wizard.png"><img src="../screenshots/linux/showcase/gui_wizard/complete-wizard.png" width="480" alt="Setup Wizard: Wizard step 5: Setup complete (Linux)"></a> |

<a id="back-navigation"></a>

## Navigate back to previous step

**Trigger:** Plan page › Back · **Step id:** `back-navigation`

Navigates backwards from Plan selection to User details page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/windows/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/macos/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wizard/back-navigation.png"><img src="../screenshots/linux/showcase/gui_wizard/back-navigation.png" width="480" alt="Setup Wizard: Navigate back to previous step (Linux)"></a> |
