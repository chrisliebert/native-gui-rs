# Screen reader audit

This page is the test protocol and the Linux evidence for Native GUI's
screen reader support. It is meant to be re-run on each platform with the
platform's native reader: Orca on Linux/GTK, VoiceOver on macOS, and NVDA
on Windows.

The goal is to record what the reader actually speaks, not only what the
AT-SPI, NSAccessibility, or UI Automation tree contains. A protocol-level
tree walk can agree with the toolkit and still leave a control silent, or
announce the wrong name. For each standard demo, tab through the window and
write down the spoken name, role, state, and description, plus whether the
default action and state changes are announced.

## Protocol

Use the same five examples on every platform, in this order:

1. `gui_access` — names, roles, descriptions, and a live enable/disable
   change (the "Disable Delete button" checkbox).
2. `gui_taborder` — focus order, including that a disabled control is
   skipped.
3. `gui_widget_toolbar` — toolbar tools, toggle pressed state, and icon-only
   tools that should still have a name.
4. `gui_todo_board` — a realistic app: menus, the new-task field, and the
   board.
5. `gui_controls_lab` — a broader catalog (filter, sliders, lists,
   checkboxes, preview).

For each example:

1. Start the screen reader with speech logging enabled (see the platform
   notes below).
2. Launch the example (Linux: `cargo run --features gtk-backend --example <name>`).
3. When the window opens, record the first announcement (window title and
   the widget that takes initial focus).
4. Press Tab through the focusable widgets, at least one full cycle. After
   each stop, record: spoken text, accessible name, role, description,
   state (checked, pressed, disabled, selected, value), and default
   actions.
5. On a checkbox or toggle, press Space and record whether the new state is
   spoken.
6. Note anything silent, anything that uses a wrong role or name, and any
   live update (for example "Text updated") that fires at the same time.
7. Close the example, leave the reader running for the next one, then stop
   the reader when the session is done.

Classify each stop as **correct**, **partial** (right role or text, but a
missing name, description, or action), **silent**, or **wrong**.

### Linux / Orca

- Reader: Orca 46 or later. On Ubuntu: `sudo apt-get install orca at-spi2-core python3-pyatspi speech-dispatcher`.
- Enable the AT-SPI bridge for the app: `GTK_A11Y=atspi`.
- Start Orca so speech is written to a debug log:

  ```bash
  orca --debug-file /tmp/orca-audit.debug
  ```

  Spoken lines appear as `SPEECH OUTPUT: '…'`. Default first-run settings
  are enough; `--user-prefs` can point at a temporary directory so the run
  does not write into `~/.local/share/orca`.
- Tab through the examples on a real desktop session (an X11 or Wayland
  session with a running at-spi registry). An AT-SPI tree dump is useful
  context, but it is not a substitute for the speech log.
- Keep unrelated dialogs closed. An already-open Settings or Display
  window can take focus mid-tour and steal later announcements.

### macOS / VoiceOver

- Enable VoiceOver (`Command-F5`) and, if useful, Accessibility Inspector.
- Launch the same examples with `--features cocoa-backend`.
- Record spoken output (VoiceOver caption panel, or a written transcript).
- A live VoiceOver session on Apple Silicon was already completed on
  2026-10-11 and is summarized under "Other platforms" below.

### Windows / NVDA

- Install NVDA 2024 or later. A portable copy needs no administrator
  rights: `nvda_<version>.exe --create-portable-silent --portable-path=<dir>`.
- Start it with a scratch configuration and an input/output log:

  ```powershell
  nvda.exe --config-path=<scratch>\cfg --log-file=<scratch>\nvda.log --log-level=12 --disable-addons
  ```

  Spoken lines appear as `Speaking [...]` at level 12 ("input/output").
  Setting `synth = silence` under `[speech]` in the scratch `nvda.ini`
  keeps the run quiet and still logs every utterance. NVDA's Speech
  Viewer shows the same text live.
- Launch the same examples with `--features windows-backend`.
- Tab through the same stops. A UI Automation dump of the focused element
  after each key (including the `LegacyIAccessible` name, role, state,
  description, and default action) is useful context next to the log.
- If NVDA misses the first foreground change (the log says "Foreground
  took too long to change"), switch to another window and back once.

## Linux run (2026-11-29)

- **Host:** chris-rtx, Ubuntu 24.04 LTS, XFCE on X11 (`DISPLAY=:0`).
- **Commit:** `4305664a`.
- **Tools:** Orca 46.1, at-spi2-core 2.52.0, GTK 4.14.5, speech-dispatcher
  0.12.0. Orca was already installed on the host (`orca` 46.1-1ubuntu1);
  no extra packages were required. PyAT-SPI 2.46.1 was used to walk the
  tree alongside the speech log.
- **Time:** 11:02–11:05 AM PST on 29 November 2026.
- **Method:** Orca was started with a temporary preferences directory and
  `--debug-file`. The default HDMI output was muted for the duration so
  the speech pipeline still ran and logged, without playing audio. Each
  example was launched with `GTK_A11Y=atspi`. Tab was sent with XTEST
  after the example window was raised. Speech came from the Orca debug
  log; names, roles, descriptions, states, and actions came from AT-SPI.

The AT-SPI application node for every example was named `Unnamed` with
description "No description". Window frames used the correct title, and
Orca announced those titles when a window opened.

An already-open Display dialog on the desktop took focus after the Plan
list in `gui_access` and `gui_taborder`, and shortly after the new-task
field in `gui_todo_board`. Later stops in those three windows were not
spoken. The AT-SPI tree for those widgets was still recorded. The
toolbar and Controls Lab tours completed far enough to cycle or to cover
the main catalog.

### `gui_access`

Initial focus was the User name field. When the window opened, Orca
spoke:

- "Accessibility inspector — accessible names, roles, state"
- "User name text."
- "Ada Lovelace selected."
- "Name of the account owner; typed edits announce as text changes."
- "opens popup" (the field reports the `has-popup` state)
- "Text updated"

Tab tour (spoken text in quotes):

| Stop | Focus (AT-SPI) | Spoken | Verdict |
|------|----------------|--------|---------|
| 1 | check box "Send release notes", checked, description present, no actions | "Send release notes check box checked." plus the description | Correct name, role, and state. Missing toggle action. |
| 2 | slider "Volume", value 40, description present, no actions | "Volume horizontal slider 40." plus the description | Correct name, role, and value. Description mentions increment and decrement actions, but AT-SPI lists none. |
| 3 | list item with an empty name, selected | "List with 3 items." then "Team." | Partial. Orca spoke the visible "Team" label, but the list and its items have empty accessible names. |
| 4 | list item with an empty name, selected | "Enterprise." | Partial, same name gap. |

The tour was interrupted here by the Display dialog. The AT-SPI tree
still showed, after the Plan list:

- A **Save** push button whose accessible name was empty. The visible
  "Save" caption sat on a child label. The description was present:
  "Writes the document to disk (press action)." Default action: `click`.
- A **Delete** push button, also with an empty name, description
  "Disabled until the document has been saved; announces as unavailable.",
  action `click`, and no `sensitive` state (the "Disable Delete button"
  checkbox starts checked, so Delete is disabled). The child label is
  "Delete".
- A "Disable Delete button" checkbox, named and described correctly,
  checked, focusable, no actions.
- The live "Accessibility inspector (live)" heading and readout. Progress
  "Import progress" was correctly named and described, and is not
  focusable.

Both action buttons use an icon plus a caption. The cause turned out to
be GTK's caption relation: `GtkButton` points a `labelled-by` relation at
its caption label, and GTK ranks that relation above the accessible
`label` property. When the backend replaced the caption with an
icon-plus-caption child, the relation kept pointing at the detached
label, so the name read as empty. Both buttons are fixed; see "Linux
re-run after fixes" below.

### `gui_taborder`

Initial focus was the first text field. Window title "Tab order — focus
traversal" is correct. Spoken stops:

| Stop | Focus (AT-SPI) | Spoken | Verdict |
|------|----------------|--------|---------|
| 1 | text "Second focus candidate" | "Second focus candidate text." "ada@example.com selected." "opens popup" | Correct for the accessible name the demo assigned (the visible label is "Email"). |
| 2 | check box "Send release notes", description "Third focus candidate", checked | "Send release notes check box checked." "Third focus candidate." | Correct. |
| 3–4 | unnamed list items | "List with 3 items." "Team." then "Enterprise." | Partial, same list-item name gap as `gui_access`. |

The disabled "Legacy renderer (disabled)" checkbox is in the tree as
focusable but not sensitive, and Tab skipped it, which matches the demo
text. The tour was then interrupted by another desktop window, so later
buttons were not spoken.

### `gui_widget_toolbar`

This was the complete tour. Initial focus was the New tool. Orca
announced each tool's name, the "toggle button" or "push button" role,
pressed state, and, where set, the description. A full cycle returned to
New, then Open and Save.

| Stop | Focus | Spoken | Verdict |
|------|-------|--------|---------|
| Open | toggle button "Open" | "Open toggle button not pressed." "Open a document (icon only; hover shows the label)" | Correct, including the icon-only description. |
| Save | toggle button "Save" | "Save toggle button not pressed." "Save the current document." | Correct. |
| Left, Center, Right, Bold, Layout | toggle buttons | "<Name> toggle button not pressed." | Correct. |
| Check Left, Toggle Bold, Disable New, Try vertical | push buttons | "<Name> push button." | Correct. Toggle Bold's speech arrived one stop late once, then was spoken. |
| Wrap to New / Open / Save | same tools again | Names and roles repeated | Focus order cycles through the toolbar and the action row. |

Space on the focused Save toggle was spoken as "space", "not pressed",
and "Text updated". The control stayed "not pressed" in AT-SPI, so the
key was heard but a pressed-state change was not.

### `gui_todo_board`

Orca announced the window title "Task Board — Native GUI". The first Tab
landed on the new-task field and spoke "Type a task, then press Enter
text." plus "opens popup". That name and role are correct. The AT-SPI
tree also includes the File menu and the rest of the board (93 nodes).
The tour lost focus to the desktop after the new-task field, so later
board widgets were not spoken in this run.

### `gui_controls_lab`

Initial focus was the catalog filter. When the window opened, Orca
spoke "Controls Lab" and "Type to filter the catalog (name, category, or
description) text."

| Stop | Focus | Spoken | Verdict |
|------|-------|--------|---------|
| 1 | text "Preview text (Ui::set_text)" | "Preview text (Ui::set_text) text." "Preview text selected." "opens popup" | Correct name and role. |
| 2 | slider "Preview value (Ui::set_value)", value 35 | "Preview value (Ui::set_value) horizontal slider 35." | Correct name, role, and value. No AT-SPI increment/decrement actions. |
| 3 | unnamed list item | "List with 8 items." "All." | Partial: category spoken from child text, list item name empty. |
| 4–8 | unnamed list items | "Text." "Input." "Choice." "Data." "Layout." "Feedback." "Drawing." | Partial, same pattern. |
| next list | unnamed items | "List with 3 items." "Canvas · Retained scene surface for custom drawing." "Image · Raster image view." "VulkanCanvas · GPU demo surface (GPU backends only)" | Partial: useful spoken text, empty item names. |
| Enabled | check box checked | "Enabled check box checked." | Correct. |
| Hidden | check box not checked | "Hidden check box not checked." | Correct. |

The File, Categories, and Help menus are in the tree as named, focusable
menu items. A push button whose description is "Restore default preview
values" had an empty accessible name.

## Cross-cutting Linux findings

**Announced correctly**

- Window titles.
- Text fields: name, "text" role, current value, and (when set) description.
- Checkboxes: name, "check box" role, checked / not checked.
- Sliders: name, "horizontal slider" role, and the numeric value.
- Toolbar tools: name, toggle vs push button, "not pressed", and
  descriptions on New / Open / Save.
- Disabled checkbox skipped in the tab order in `gui_taborder`.
- Delete starts disabled in the AT-SPI state set (`sensitive` absent)
  when "Disable Delete button" is checked.
- Live "Text updated" announcements from the access inspector.

**Partial or missing (first run; the first four are fixed, see below)**

- Every example's application node is named `Unnamed`.
- Icon-plus-text push buttons in `gui_access` (Save, Delete) have empty
  accessible names; the caption is a child label and the description is
  set. Icon-only toolbar tools were named correctly.
- Lists and list items often have empty accessible names. Orca still
  speaks the child label ("Team", "All", "Canvas · …").
- Checkboxes and sliders expose no AT-SPI actions. Buttons expose
  `click`. The Volume slider's description refers to increment and
  decrement actions that are not in the action list.
- Many text fields report `has-popup` and Orca appends "opens popup".
  That is easy to mistake for a real completion popup.

**Not spoken in this run (environment)**

- Save, Delete, and "Disable Delete button" in `gui_access`, and most of
  the todo board, because an already-open Display dialog took focus.
  They remain in the AT-SPI tree as described above.

## Linux re-run after fixes (2026-11-29)

- **Host and tools:** the same as the first run (chris-rtx, Orca 46.1,
  GTK 4.14.5, at-spi2-core 2.52.0).
- **Time:** 1:17–1:19 PM PST on 29 November 2026.
- **Method:** the same Orca wrapper (muted output, `--debug-file`,
  XTEST Tab), on `gui_access`, `gui_controls_lab`, and `gui_taborder`,
  plus a PyAT-SPI tree dump of all five examples and a script that calls
  the new actions through the AT-SPI action interface. All three tours
  ran to completion this time.

What changed in the GTK backend:

| Gap | Fix | AT-SPI before | AT-SPI after |
|-----|-----|---------------|--------------|
| Button names | Setting an accessible name now clears GTK's `labelled-by` caption relation before setting the `label` property. The backend keeps the application's name and re-applies it after a caption or icon rebuild. Icon-plus-caption and icon-only buttons without an application name are named from the caption. | Save `''`, Delete `''`, Controls Lab reset button `''` | `Save document`, `Delete document`, `Reset preview` |
| List names | The accessible name and description go on the list itself instead of its scroller. Each row is named from its non-empty cells, joined with ", ", whenever rows are added, updated, or replaced. | list `''`, items `''` | list `Plan`, items `Starter` / `Team` / `Enterprise`; Controls Lab items `All`, `Text`, …, `Canvas  ·  Retained scene surface…` |
| Application node | The backend seeds the GLib program name from the executable name (what `GApplication::run` would do) and names the application after the first titled window unless the program named it. | `Unnamed` / "No description" | `gui_access` / "Accessibility inspector — accessible names, roles, state" |
| Checkbox and slider actions | GTK 4.14 serves fixed AT-SPI actions only for `GtkButton`, `GtkSwitch`, `GtkExpander`, and the entries. `GtkCheckButton` is not a `GtkButton` in GTK 4, and `GtkScale` installs no actions, so both listed none. The backend now inserts an action group on each one. | `[]` | check box `checkbox.toggle`; slider `slider.increment`, `slider.decrement` |

The action names carry a group prefix because GTK lists a widget's own
actions as `<group>.<action>`. Calling them over AT-SPI works:
`checkbox.toggle` flipped "Send release notes" from checked to not
checked, and on Volume `slider.increment` moved 40 to 41 and two
`slider.decrement` calls moved it to 39. A disabled checkbox lists no
actions, because GTK hides the actions of an insensitive widget.

Orca now speaks (from the speech log):

- `gui_access`: "Plan. List with 3 items. Team." then "Enterprise.",
  "Save document push button. Writes the document to disk (press
  action).", and "Disable Delete button check box checked." Delete is
  disabled at start, so Tab skips it; its AT-SPI name is "Delete
  document".
- `gui_controls_lab`: "List with 8 items. All." through "Drawing.",
  "List with 3 items. Canvas · Retained scene surface for custom
  drawing.", and "Reset preview push button."
- `gui_taborder`: "List with 3 items. Team.", "Save push button. Fifth
  focus candidate."

Follow-up on Linux (29 November 2026, chris-rtx, GTK 4.14.5, Orca):

- Plain text fields no longer say "opens popup". `GtkEntry` claims a
  popup for every entry, so the backend clears that claim on each text
  field and sets it again only while a completion list is attached,
  which is the one popup a field can open. Orca now reads "User name
  text. Ada Lovelace selected." and "Second focus candidate text.
  ada@example.com selected." with no popup, and the AT-SPI trees of
  `gui_access`, `gui_controls_lab` and `gui_taborder` show no text
  field with `has-popup`.
- The examples now name their lists, so Orca reads the list name
  before the item count: "Plan. List with 3 items. Team." in
  `gui_taborder`, "Categories. List with 8 items. All.", "Controls.
  List with 3 items." and "Event log. List with 1 item." in
  `gui_controls_lab`.

## Windows run (2026-11-29)

- **Host:** YogaCL, Windows 11 26H2 (build 26300) on ARM64. The first
  pass ran at 150% display scale; the second pass ran at 100%, where the
  display has stayed.
- **Commits:** `6ef395e2` plus the first set of Windows backend fixes
  (Tab traversal, live focus state, tooltips), which landed with the
  first version of this section. The second set (toolbar, list focus
  events, sibling order) landed with the second pass below.
- **Tools:** NVDA 2026.3 (portable copy, scratch configuration, silent
  synthesizer, log level 12), Python 3.13 with `comtypes` for the UI
  Automation dump.
- **Time:** first pass 1:34–1:54 PM PST; second pass 2:35 PM PST (toolbar
  before the fixes) and 3:04–3:09 PM PST (all five examples after them),
  on 29 November 2026.
- **Method:** each example (debug build) was started, brought to the
  foreground, and driven with Tab, Shift+Tab, Space, and arrow keys sent
  as real key strokes. After every key a script recorded the focused
  element from UI Automation. Speech came from the NVDA log. Arrow keys
  must be sent as extended keys: in the first pass they were not, so
  NVDA took them as numeric keypad review commands, which is where the
  "Bottom", "blank" toolbar speech below came from.

### Gaps found and fixed in the Windows backend

| Gap | Effect under NVDA | Fix |
|-----|-------------------|-----|
| No Tab traversal | Backend windows are plain windows, not dialogs, so nothing handled Tab: focus stayed where it was, and a window that opened without a focused control left the user on the bare frame. Buttons and check boxes were also created without `WS_TABSTOP`. | The message pump moves focus on Tab / Shift+Tab between visible, enabled tab stops of the same window in creation order (the order of `Ui::focus_order`), wrapping at both ends. Every widget the shared model treats as focusable starts as a tab stop. A multi-line edit or a canvas keeps Tab, and Ctrl+Tab leaves it. When a window itself takes focus, focus moves to the control that had it when the window was last deactivated, or else to the first focusable control. |
| Focused controls not announced | The MSAA object served for standard controls reported state from the shared snapshot only, so the focused control never carried `STATE_SYSTEM_FOCUSED`. NVDA drops a focus event whose object is not focused, so Tab onto buttons, check boxes, text fields, and sliders was silent. A check box toggled from the keyboard also kept reporting its creation-time state. | The object takes focus, pressed, checked, mixed, read-only, and expanded/collapsed bits from the live control (the system object, plus the owning thread's focus window). The snapshot still decides availability and selection. |
| Tooltips not exposed | GTK exposes a tooltip as the description, and as the name of a field that has no label. On Windows the tooltip was not exposed, so text fields read a guessed neighbour label ("Email" on the name field in `gui_taborder`) or nothing, and descriptions such as "Fifth focus candidate" were missing. | The tooltip is stored with the accessibility snapshot. It names an unnamed text field, combo box, spin box, or slider, and otherwise serves as the description. An explicit accessible name or description still wins. |
| Toolbar had no name and no current tool | The toolbar took Tab focus as an unnamed "tool bar". No tool was current, so the arrow keys did nothing, and the icon-only Open tool had no name at all. | The toolbar's text ("Main") names it. When the toolbar takes focus, its first enabled tool becomes current and is announced as the focused child of the toolbar; the control announces the tools the arrow keys move to. Tools are simple children of the named toolbar object and report the system role (button, radio button, check box, split button), checked state, and a focusable/focused state. Every tool is named by its label, an icon-only one included, and a tooltip that differs from the label is its description. |
| Extra focus event on standard controls | On every focus change the backend raised its own focus event for the control on top of the ones Windows raises. For a list, NVDA read the row and then "<list name>, window". | Only backend-drawn windows (canvas, data grid, split pane, window, container) raise their own focus event; standard controls keep the events Windows raises. |
| Controls stacked in reverse order | Attaching a control put it at the top of its siblings, so siblings stacked last-first. Object navigation ran bottom-up, and a control without a name took the label after it rather than the one before it ("Preview" on the Controls Lab catalog list, which has no label). | Attaching a control sends it to the bottom of its siblings, so sibling order is attach order, as in a dialog. A spin box's stepper sits just above its edit. Screenshots of all 75 example windows in the gallery at the time were taken before and after this change and compared pixel by pixel: only the title bar, window corners, and one status label whose timing varies between runs differed. |

Tests in `crates/native-gui-win32`: `tab_key_moves_focus_between_tab_stops`,
`msaa_state_reports_live_focus_and_check_state`,
`tooltip_names_unlabelled_fields_and_describes_buttons`,
`toolbar_focus_reports_the_current_tool`,
`standard_controls_raise_a_single_focus_event`, and
`attach_order_is_sibling_order`.

### What NVDA speaks (second pass)

Speech is quoted from the NVDA log, with NVDA's separate speech items
joined by commas.

**`gui_access`.** On open: "Accessibility inspector — accessible names,
roles, state, window", then "User name, edit, Name of the account owner;
typed edits announce as text changes., selected Ada Lovelace".

| Stop | Spoken | Verdict |
|------|--------|---------|
| Send release notes | "Send release notes, check box, checked, Checked while release notes should be emailed; …" | Correct. |
| Volume | "Volume, slider, 40, Preview volume; …" | Correct. |
| Plan list | "Plan, list, Selects the account plan; …", "Team", "Team" | Correct. The stray "Plan, window" is gone. NVDA reads the row twice for any Win32 list box (see below). |
| Save document | "Save document, button, Writes the document to disk (press action)." | Correct. |
| Disable Delete button | "Disable Delete button, check box, checked, Toggles the Delete button …" | Correct. Space spoke "not checked", then "checked". |
| Delete document | not reached | Correct: disabled at start, so Tab skips it. |

Tab then wrapped to User name, and Shift+Tab went back to Disable Delete
button.

**`gui_taborder`.** "Tab order — focus traversal, window", then "First
focus candidate in the tab order, edit, Ada Lovelace". Tab: "Second focus
candidate, edit, selected ada@example.com"; "Send release notes, check
box, checked, Third focus candidate"; "Plan, list, Fourth focus
candidate", "Team", "Team"; "Save, button, Fifth focus candidate"; then a
wrap to the first field. The disabled "Legacy renderer" check box was
skipped. Shift+Tab from the first field went to Save. Correct; the list
now takes its name from the "Plan" label before it.

**`gui_widget_toolbar`.** "Toolbar widget example, window", then "Check
Left, button". Tab: "Toggle Bold, button", "Disable New, button", "Try
vertical, button", then "Main, tool bar", "New, button, Start a new
document (icon + text)". Right Arrow: "Open, button, Open a document
(icon only; hover shows the label)"; "Save, button, Save the current
document"; "Left, radio button, not checked"; "Center, radio button, not
checked"; "Right, radio button, not checked"; "Bold, check box, not
checked". Space: "checked". Left Arrow: "Right, radio button, not
checked". Left Arrow from New wraps to "Layout, split button", skipping
the disabled Off tool. Correct. Before the fix (2:35 PM PST) the same
Tab spoke only "tool bar".

**`gui_todo_board`.** "Task Board — Native GUI, window", then "Type a
task, then press Enter, edit, blank". Tab: "Add Task, button, Add the
task from the input"; "Clear Done, button, Remove all completed tasks";
"Move left, button, Move the selected task to nothing (already
leftmost)"; "Move right, button, Move the selected task to In Progress";
"Delete task, button, Delete the selected task"; "To Do · 2, list",
"Draft the example plan, not selected" (twice); then the next column's
buttons. Correct: the column list now takes its name from the column
header before it, and the stray "window" is gone.

**`gui_controls_lab`.** "Controls Lab, window", then "Type to filter the
catalog (name, category, or description), edit, blank". Tab: "list",
"All, not selected"; "list", "Button · Push button that emits Clicked"
(twice); "Preview text (Ui::set_text), edit, selected Preview text";
"Preview value (Ui::set_value), slider, 35"; "Enabled, check box,
checked"; "Hidden, check box, not checked"; "Reset preview, button,
Restore default preview values"; "Button · Choice · Push button that
emits Clicked, list" (the status line above the event log) and the log
row; "Preview, grouping, Preview text:", "Preview text, button"; then a
wrap to the filter. The catalog list is no longer misnamed "Preview".

**Win32 list box baseline.** A plain Win32 window with a "Plan:" label
and a list box, built with no backend code, reads "Plan:, list", "Team",
"Team" under the same NVDA. Windows raises a focus event for the list and
then one for its row; NVDA moves the first to the row and reads the row
for each. The backend lists now match that native behaviour exactly.

### Windows findings by control type

| Control | Name | Role | State / value | Description | Default action (MSAA) |
|---------|------|------|---------------|-------------|-----------------------|
| Window | title | window | — | — | — |
| Button | caption or accessible name | button | unavailable when disabled (skipped by Tab) | accessible description or tooltip | press |
| Check box | caption | check box | checked / not checked, and the change on Space | yes | toggle |
| Text field | accessible name, tooltip, or the label before it | edit | value; text selected on Tab entry | yes | — |
| Slider | accessible name or tooltip | slider | value | yes | increment |
| List | accessible name, or the label before it | list | — | yes | select |
| List item | row text | list item | selected / not selected | — | Double Click (system) |
| Progress bar | accessible name | progress bar | value ("65%") | yes | — |
| Toolbar | accessible name or the toolbar's text | tool bar | current tool is the focused child | — | — |
| Tool | label (icon-only tools too) | button, radio button, check box, or split button | checked / not checked; unavailable when disabled (skipped by the arrows) | tooltip, when it differs from the label | Press / Open |

Follow-up on Windows (29 November 2026, same machine):

- NVDA reads a list's current row twice on Tab ("Plan, list", "Team",
  "Team"). This is expected. A plain Win32 list box built with no Native
  GUI code at all reads the same way: when a list takes focus, NVDA
  follows the list's focus to the selected row and then also handles
  the row's own focus event, and it never drops repeated focus events
  for a child item. The only way to stop it would be for the list to
  report no focused row, which would break the standard accessibility
  contract that other tools depend on, so the backend keeps standard
  behaviour.
- The lists in the examples that had no label before them now have
  accessible names ("Categories" and "Controls" in Controls Lab, each
  todo board column by its title, and the lists in the other examples),
  so NVDA reads "Categories, list" instead of "list". The same names
  reach AT-SPI and VoiceOver through the shared accessible-name API.
- Tabbing back into a toolbar now returns to the tool that was current
  when focus left, as on GTK. In gui_widget_toolbar, Right Arrow twice
  to "Save", Shift+Tab out and Tab back reads "Main, tool bar", "Save,
  button". If that tool has since been disabled or hidden, focus goes
  to the first usable tool.
- Running NVDA roughly doubles the time a Win32 list takes to refill
  after a filter edit: the log viewer latency test measured 97 ms with
  NVDA running against about 46 ms without it (debug build) and 38 ms
  in release. The test's 50 ms limit is meant for a machine with no
  screen reader and no other heavy load running.

## Other platforms

**VoiceOver (macOS).** A live audible VoiceOver session and Accessibility
Inspector walk were recorded on 11 October 2026 on Apple Silicon (macOS
Darwin 27.0.1, 2× Retina). VoiceOver announced native buttons, labels,
text fields, and text areas. That run is already closed out in the
backlog archive (the macOS VoiceOver verification item). It does not
replace a pass over the five examples above if those exact transcripts
are needed later.

**NVDA (Windows).** Recorded on 29 November 2026 on YogaCL with NVDA
2026.3; see "Windows run (2026-11-29)" above.

## Related pages

- [Accessibility conformance recipe](guides/accessibility-conformance-recipe.md)
  for how to set names, descriptions, roles, and state, and for Accerciser
  and Orca setup.
- The quality testing matrix records earlier GTK PyAT-SPI contract tests.
  Those tests check the protocol, not Orca speech.
