# Decision Contract: CAP-024 Native Calendar / Date Selection Widget Specification

- **ID:** B-264 / CAP-024
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L3 cap-024-calendar-widget
- **Scope:** `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-mock,native-gui-win32,native-gui-gtk,native-gui-cocoa}/src/lib.rs`

---

## 1. Context and Problem Statement

`native-gui` currently provides `WidgetKind::DatePicker`, which represents a single-date picker control displaying formatted date text with a popup drop-down calendar or stepper. 

However, productivity desktop applications (e.g. scheduling assistants, appointment planners, hotel/flight booking systems, time-tracking dashboards) require an **embedded, in-place month-view calendar grid** (`Calendar`).

### Distinctions between DatePicker and Calendar
1. **Layout Placement**: `DatePicker` is a compact single-line input with a transient popup; `Calendar` is a persistent 2D visual month grid displaying day numbers, weekday column headers, and month navigation controls.
2. **Selection Models**: `DatePicker` selects a single date; `Calendar` supports single-date selection, multiple discrete dates, or contiguous date ranges (`[start_date, end_date]`).
3. **Locale and First Day of Week**: Desktop OS platforms allow configuring whether a week begins on Sunday (US standard) or Monday (ISO 8601 / European standard).
4. **Range Clamping**: Applications must be able to specify valid selectable minimum and maximum dates, visually disabling out-of-range dates.

---

## 2. Shared Data Model and Public API

The shared calendar specification is integrated into `crates/native-gui-core/src/widgets.rs`:

```rust
// In crates/native-gui-core/src/widgets.rs
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u32, // 1..=12
    pub day: u32,   // 1..=31
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum CalendarFirstDayOfWeek {
    #[default]
    LocaleDefault,
    Sunday,
    Monday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum CalendarSelectionMode {
    #[default]
    Single,
    Range,
    Multiple,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CalendarSpec {
    pub selected_dates: Vec<CalendarDate>,
    pub min_date: Option<CalendarDate>,
    pub max_date: Option<CalendarDate>,
    pub first_day_of_week: CalendarFirstDayOfWeek,
    pub selection_mode: CalendarSelectionMode,
}
```

### Widget Registration
- `WidgetKind::Calendar` is added to `crates/native-gui-core/src/widgets.rs` and included in `ALL_KINDS` and `abstractable_widget_types()`.
- Default sizing: 280 x 200 logical DIPs.
- Accessible role: `AccessibleRole::Group` or platform-native calendar element.

---

## 3. Events Lifecycle

The calendar emits two primary events in `crates/native-gui-core/src/events.rs`:

```rust
// In crates/native-gui-core/src/events.rs
pub enum UiEvent {
    // ...
    CalendarDateSelected {
        widget_id: WidgetId,
        date: CalendarDate,
        selected_dates: Vec<CalendarDate>,
    },
    CalendarMonthChanged {
        widget_id: WidgetId,
        year: i32,
        month: u32,
    },
}
```

### Event Invariants
1. Clicking an enabled day emits `CalendarDateSelected` with the clicked date and updated selection list.
2. Navigating to a different month via next/prev buttons emits `CalendarMonthChanged`.
3. Programmatic date selection via `Ui::set_calendar_selected_dates` updates internal and native state **silently** without raising `CalendarDateSelected`.

---

## 4. Win32 Platform Mapping (`SysMonthCal32`)

On Windows, `WidgetKind::Calendar` maps directly to the Common Controls month calendar window class:
- **Class Name**: `MONTHCAL_CLASSW` (`L"SysMonthCal32"`).
- **Styles**: `WS_CHILD | WS_VISIBLE | WS_TABSTOP`. If `selection_mode == Range`, includes `MCS_MULTISELECT`.
- **Messages**:
  - `MCM_SETCURSEL` / `MCM_GETCURSEL`: Set and retrieve selected single date (`SYSTEMTIME`).
  - `MCM_SETRANGE`: Enforce min/max date bounds.
  - `MCM_SETFIRSTDAYOFWEEK`: 0 = Monday, 6 = Sunday.
  - `MCM_SETSELRANGE` / `MCM_GETSELRANGE`: Multi-date range selection.
- **Notifications**:
  - `MCN_SELECT`: Emitted when user explicitly clicks a date -> maps to `CalendarDateSelected`.
  - `MCN_SELCHANGE`: Emitted when active visible month changes -> maps to `CalendarMonthChanged`.

---

## 5. Linux GTK4 Platform Mapping (`GtkCalendar`)

On Linux, `WidgetKind::Calendar` maps to `gtk::Calendar`:
- **Signals**:
  - `day-selected`: Triggered when the user selects a date -> maps to `CalendarDateSelected`.
  - `notify::month` / `notify::year`: Triggered on month/year navigation -> maps to `CalendarMonthChanged`.
- **APIs**:
  - `calendar.set_day(d)`, `calendar.set_month(m)`, `calendar.set_year(y)`.
  - Range selection in GTK4 is represented by marking dates via `calendar.mark_day(d)`.

---

## 6. macOS Cocoa Platform Mapping (`NSDatePicker`)

On macOS, AppKit provides calendar grids through `NSDatePicker`:
- **Class**: `NSDatePicker`.
- **Style**: `[picker setDatePickerStyle:NSDatePickerStyleClockAndCalendar]`.
- **Elements**: `[picker setDatePickerElements:NSDatePickerElementFlagYearMonthDay]`.
- **Mode**: `[picker setDatePickerMode:NSDatePickerModeSingle]` or `NSDatePickerModeRange`.
- **Action**: Target/action callback triggers `CalendarDateSelected`.

---

## 7. Headless Mock Reference Oracle

In tests (`MockBackend`):
```rust
pub struct MockCalendarState {
    pub selected_dates: Vec<CalendarDate>,
    pub min_date: Option<CalendarDate>,
    pub max_date: Option<CalendarDate>,
    pub first_day_of_week: CalendarFirstDayOfWeek,
    pub selection_mode: CalendarSelectionMode,
    pub visible_year: i32,
    pub visible_month: u32,
}
```
- Injected user clicks call `mock.click_calendar_date(widget_id, date)` which updates `selected_dates` and queues `CalendarDateSelected`.
- Injected month changes call `mock.navigate_calendar_month(widget_id, year, month)` and queue `CalendarMonthChanged`.

---

## 8. Validation Rules and Bounds Clamping

1. **Date Validity**: Months must be in `1..=12`. Days must be within valid range for that month and year (leap-year February checked).
2. **Min/Max Enforcement**: If a user clicks a date outside `[min_date, max_date]`, the selection is rejected and no event is emitted.
3. **Range Ordering**: For `CalendarSelectionMode::Range`, `selected_dates` returns sorted dates from earliest to latest.

---

## 9. Error Handling and Unsupported Capabilities

1. **Unsupported Capabilities**: If `selection_mode: Multiple` is requested on platforms supporting only single/range selection, `GuiError::UnsupportedCapability("calendar_multi_select")` is returned if strict mode is set.
2. **Invalid Dates**: Passing year 0 or month 13 returns `GuiError::InvalidArgument`.

---

## 10. Conformance Test Suite (CAP-CAL-001..015)

1. **CAP-CAL-001**: `WidgetKind::Calendar` instantiates with default 280x200 size.
2. **CAP-CAL-002**: Calendar is registered in `ALL_KINDS` and abstractable types table.
3. **CAP-CAL-003**: Single date selection updates internal state and emits `CalendarDateSelected`.
4. **CAP-CAL-004**: Navigating to next month emits `CalendarMonthChanged`.
5. **CAP-CAL-005**: Programmatic `set_calendar_selected_dates` updates state silently.
6. **CAP-CAL-006**: Setting `min_date` and `max_date` prevents out-of-bounds selection.
7. **CAP-CAL-007**: Sunday first-day-of-week configuration sets column header offset.
8. **CAP-CAL-008**: Monday first-day-of-week configuration conforms to ISO 8601.
9. **CAP-CAL-009**: Range selection stores both start and end bounds in chronological order.
10. **CAP-CAL-010**: Leap year February 29th validates correctly.
11. **CAP-CAL-011**: Win32 `SysMonthCal32` receives `MCM_SETCURSEL` on update.
12. **CAP-CAL-012**: GTK4 `GtkCalendar` receives day-selected signal.
13. **CAP-CAL-013**: Cocoa `NSDatePicker` configures clock and calendar style.
14. **CAP-CAL-014**: Removing a calendar widget cleans up backend registries.
15. **CAP-CAL-015**: Mock reference oracle validates all date calculations deterministically.
