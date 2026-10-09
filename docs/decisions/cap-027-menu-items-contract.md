# CAP-027 Decision: Checkable and Radio Menu Items Contract

- **Backlog row:** B-278 (`CAP-027`), Lane L3 (`design-checkable-menu-items`) of Wave 24 concurrent backlog dispatch (2026-10-01).
- **Status:** **Accepted Normative Design Contract** — Ready for implementation across Mock, Win32, GTK4, and Cocoa.
- **Date:** 2026-10-01
- **Author:** Antigravity (cli-dispatch L3 design-checkable-menu-items)
- **Sources consulted:**
  - `docs/audits/qt-sample-audit.md` (QAction checkable, action groups).
  - `docs/audits/gtk-sample-audit.md` (gio::Menu stateful boolean/string SimpleAction models).
  - `crates/native-gui-core/src/menus.rs` (`MenuId`, `MenuItemId`, `menu!` macro).
  - `docs/reference/widget-reference.md` (Menu models and accelerator bindings).

---

## 1. Executive Summary

This decision contract defines the normative state model, mutual exclusivity rules, declarative syntax, and
cross-backend platform mappings for **Checkable and Radio Menu Items** (`CAP-027`).

### Key Decisions

1. **`MenuItemKind` Enum:**
   Items in menus are classified into four variants: `Action` (standard push command), `Checkable` (independent boolean toggle),
   `Radio { group_id: u32 }` (mutually exclusive group member), and `Separator`.
2. **Mutual Exclusivity Invariant:**
   Checking a radio item automatically unchecks any previously checked item sharing the same `group_id`.
3. **Native Substrate Mappings:**
   - **Win32:** `CheckMenuItem(hmenu, id, MF_CHECKED/MF_UNCHECKED)` and `CheckMenuRadioItem(hmenu, first, last, check, MF_BYCOMMAND)`.
   - **GTK4:** Backed by `gio::SimpleAction::new_stateful` with boolean states for checkable items and string states for radio groups.
   - **Cocoa:** Sets `NSMenuItem.state` to `NSControlStateValueOn` or `NSControlStateValueOff`.
   - **Mock:** Tracks checked state and enforces radio group mutual exclusivity.
4. **Conformance Test Suite:** 15 comprehensive conformance scenarios (`MENU-001` through `MENU-015`).

---

## 2. Core Domain Model & Public API

```rust
/// Classification of a menu item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuItemKind {
    /// Standard push command item.
    Action,
    /// Independent boolean toggle item.
    Checkable,
    /// Mutually exclusive radio item belonging to a group.
    Radio { group_id: u32 },
    /// Visual divider line.
    Separator,
}
```

### Public API on `Ui<B>`

```rust
impl<B: Backend> Ui<B> {
    /// Configures the checked state of a checkable or radio menu item.
    pub fn set_menu_item_checked(&mut self, item_id: MenuItemId, checked: bool) -> GuiResult<()>;

    /// Queries whether a menu item is currently checked.
    pub fn is_menu_item_checked(&self, item_id: MenuItemId) -> GuiResult<bool>;

    /// Enables or disables a menu item.
    pub fn set_menu_item_enabled(&mut self, item_id: MenuItemId, enabled: bool) -> GuiResult<()>;
}
```

---

## 3. Conformance Test Suite (MENU-001..015)

| ID | Title | Verification Condition |
|---|---|---|
| `MENU-001` | Action Item Default Unchecked | Standard action item reports `is_menu_item_checked == false`. |
| `MENU-002` | Checkable Item Toggle | `set_menu_item_checked(true)` toggles check mark. |
| `MENU-003` | Radio Group Exclusivity | Checking a radio item unchecks previous checked peer in same group. |
| `MENU-004` | Non-Existent Item Error | Operating on invalid `MenuItemId` returns `Err(WidgetNotFound)`. |
| `MENU-005` | Separator Checked Rejection | Setting checked on a `Separator` returns `Err(InvalidParameter)`. |
| `MENU-006` | Win32 CheckMenuItem Flag | Win32 calls `CheckMenuItem` with `MF_CHECKED`. |
| `MENU-007` | Win32 CheckMenuRadioItem Flag | Win32 calls `CheckMenuRadioItem` with group bounds. |
| `MENU-008` | GTK Stateful SimpleAction | GTK binds checkable item to boolean `SimpleAction`. |
| `MENU-009` | Cocoa NSMenuItem State | Cocoa sets `NSControlStateValueOn` / `NSControlStateValueOff`. |
| `MENU-010` | Disabling Preserves Checked | Disabling an item preserves its checked state. |
| `MENU-011` | Accelerator Firing Checked Toggle | Triggering accelerator on checkable item emits `MenuItemSelected`. |
| `MENU-012` | Mock Reference Exclusivity | Mock backend enforces radio mutual exclusivity in test oracle. |
| `MENU-013` | Re-Checking Active Radio No-op | Re-checking an already checked radio item is a silent success. |
| `MENU-014` | Group Isolation | Checking a radio item in group 1 does not affect radio group 2. |
| `MENU-015` | Programmatic Silence Invariant | `set_menu_item_checked` does not emit synthetic `MenuItemSelected`. |
