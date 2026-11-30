# Calendar Widget Recipe

> Normative specification: [CAP-024 Calendar Widget Contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-024-calendar-widget-contract.md)  
> API Reference: [`crate::widgets::CalendarDate`](../../crates/native-gui-core/src/widgets.rs), [`crate::widgets::CalendarSelectionMode`](../../crates/native-gui-core/src/widgets.rs)  
> Tracking Item: `B-611`

In desktop user interfaces, date entry takes two distinct forms: compact transient popups and embedded persistent month grids. While simple forms (such as date of birth entry) work well with a compact single-line [`DatePicker`](../reference/widget-reference.md#datepicker), productivity applications—such as flight and hotel booking systems, shift schedulers, event organizers, and time-tracking dashboards—require an **in-place 2D month-view calendar grid** (`WidgetKind::Calendar`).

This guide details how to embed, configure, and wire `native-gui`'s cross-platform [`WidgetKind::Calendar`](../../crates/native-gui-core/src/widgets.rs) control across Windows, Linux, macOS, and headless Mock test environments.

---

## DatePicker vs Calendar: Architectural Distinctions

Before choosing a date widget, consider their distinct UI roles and native platform bindings:

| Feature / Trait | `WidgetKind::DatePicker` | `WidgetKind::Calendar` |
|---|---|---|
| **Visual Appearance** | Compact single-line text/stepper box | Persistent 2D month-view grid with day numbers |
| **Footprint / Layout** | Standard single-row input (~180×30 DIPs) | Embedded container element (~280×200 DIPs) |
| **Interaction Model** | Transient popup dropdown on button click | Immediate in-place clicks on day cells and header steppers |
| **Selection Capabilities** | Single date selection | Single date, contiguous date range, or multiple dates |
| **Month Navigation** | Within transient popup | Dedicated month/year next and previous steppers |
| **Win32 Control** | `DATETIMEPICK_CLASSW` (`SysDateTimePick32`) | `MONTHCAL_CLASSW` (`SysMonthCal32`) |
| **GTK4 Control** | Custom text entry or popover | Native `gtk::Calendar` |
| **macOS AppKit** | `NSDatePicker` (`NSDatePickerStyleTextFieldAndStepper`) | `NSDatePicker` (`NSDatePickerStyleClockAndCalendar`) |
| **Primary Use Cases** | Forms, profile data, birthday input | Appointment scheduling, hotel/flight booking, shift planning |

---

## Core Data Models and Types

The calendar API lives in `crates/native-gui-core/src/widgets.rs` and `crates/native-gui-core/src/events.rs`.

### 1. `CalendarDate`

`CalendarDate` represents a Gregorian calendar date with strict field typing:

```rust
use native_gui::widgets::CalendarDate;

// Construct a new date: year, month (1..=12), day (1..=31)
let date = CalendarDate::new(2026, 10, 1);

// Built-in validation
assert!(date.is_valid());
assert!(!CalendarDate::new(2023, 2, 29).is_valid()); // 2023 is not a leap year
assert!(CalendarDate::new(2024, 2, 29).is_valid());  // 2024 is a leap year

// Leap year and month length queries
assert!(CalendarDate::is_leap_year(2024));
assert_eq!(CalendarDate::days_in_month(2026, 2), 28);
assert_eq!(CalendarDate::days_in_month(2024, 2), 29);
```

`CalendarDate` implements `Ord` and `PartialOrd`, allowing standard Rust comparison (`<`, `<=`, `>`, `>=`) and sorting.

### 2. `CalendarSelectionMode`

Defines how user interaction alters selected dates:

- `CalendarSelectionMode::Single` (default): Only one date is active. Clicking a day replaces the selection.
- `CalendarSelectionMode::Range`: Two dates define a contiguous range `[start_date, end_date]`. First click sets the anchor; second click completes the range.
- `CalendarSelectionMode::Multiple`: Allows selection of non-contiguous discrete dates.

```rust
use native_gui::widgets::CalendarSelectionMode;

let mode = CalendarSelectionMode::Range;
```

### 3. `CalendarFirstDayOfWeek`

Configures whether the calendar week starts on Sunday or Monday:

- `CalendarFirstDayOfWeek::LocaleDefault` (default): Delegates to the host operating system's regional settings.
- `CalendarFirstDayOfWeek::Sunday`: Common in the United States, Canada, and Japan.
- `CalendarFirstDayOfWeek::Monday`: Conforms to ISO 8601 (standard across Europe and international business systems).

```rust
use native_gui::widgets::CalendarFirstDayOfWeek;

let first_day = CalendarFirstDayOfWeek::Monday;
```

### 4. Date Bounds Clamping

You can restrict selectable dates using optional minimum and maximum bounds:

```rust
let min_bound = Some(CalendarDate::new(2026, 1, 1));
let max_bound = Some(CalendarDate::new(2026, 12, 31));
```

Any attempt by the user to click dates outside this range is dropped by the platform control, ensuring out-of-bounds dates cannot be selected.

---

## Declarative Widget Construction

You can build a calendar widget declaratively using [`WidgetSpec::builder`](../../crates/native-gui-core/src/widgets.rs):

```rust
use native_gui::prelude::*;
use native_gui::widgets::{
    CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, WidgetKind, WidgetSpec,
};

fn create_booking_calendar<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let today = CalendarDate::new(2026, 10, 1);
    let min_date = CalendarDate::new(2026, 10, 1);
    let max_date = CalendarDate::new(2027, 3, 31);

    let spec = WidgetSpec::builder(WidgetKind::Calendar)
        .with_calendar_selection_mode(CalendarSelectionMode::Range)
        .with_calendar_first_day_of_week(CalendarFirstDayOfWeek::Monday)
        .with_calendar_bounds(Some(min_date), Some(max_date))
        .with_calendar_selected_dates(vec![today])
        .build();

    let cal = ui.create_with(spec)?;
    Ok(cal)
}
```

---

## Imperative Runtime Modification

At runtime, update the calendar properties dynamically using `Ui` methods.

### Setting Selected Dates Programmatically

```rust
let start = CalendarDate::new(2026, 10, 12);
let end = CalendarDate::new(2026, 10, 18);

// Programmatic updates are silent: they update UI and native controls
// without dispatching UiEvent::CalendarDateSelected
ui.set_calendar_selected_dates(calendar_id, &[start, end])?;
```

### Modifying Bounds and Locale Settings

```rust
// Adjust selectable bounds
ui.set_calendar_bounds(
    calendar_id,
    Some(CalendarDate::new(2026, 6, 1)),
    Some(CalendarDate::new(2026, 12, 31)),
)?;

// Switch first day of the week
ui.set_calendar_first_day_of_week(calendar_id, CalendarFirstDayOfWeek::Sunday)?;

// Switch selection mode between Single and Range
ui.set_calendar_selection_mode(calendar_id, CalendarSelectionMode::Single)?;
```

---

## Event Wiring & Handling

A calendar widget emits two distinct lifecycle events:

### 1. `UiEvent::CalendarDateSelected`

Dispatched whenever the user clicks an enabled day cell in the active month grid.

```rust
match event {
    UiEvent::CalendarDateSelected { widget_id, date, selected_dates } => {
        println!("User clicked: {}-{:02}-{:02}", date.year, date.month, date.day);
        println!("Total active selection: {} dates", selected_dates.len());
        
        if selected_dates.len() == 2 {
            let start = &selected_dates[0];
            let end = &selected_dates[1];
            println!(
                "Range selected: {}-{:02}-{:02} through {}-{:02}-{:02}",
                start.year, start.month, start.day, end.year, end.month, end.day
            );
        }
    }
    _ => {}
}
```

> **Design Invariant (Silent Programmatic Updates):**  
> Calling `ui.set_calendar_selected_dates(...)` updates the internal widget state and synchronizes the native control **silently**. It does *not* trigger `UiEvent::CalendarDateSelected`. Events are emitted strictly in response to real user interactions.

### 2. `UiEvent::CalendarMonthChanged`

Dispatched when the user navigates between months using the control's previous/next header arrows or month-selector dropdowns.

```rust
match event {
    UiEvent::CalendarMonthChanged { widget_id, year, month } => {
        println!("Active view navigated to: year {}, month {}", year, month);
        // E.g., dynamically load scheduled events or appointments for this month
    }
    _ => {}
}
```

---

## Platform-Specific Architecture

`native-gui` ensures pixel-perfect native fidelity by binding directly to the platform's native calendar controls rather than rendering a custom simulation.

```mermaid
flowchart TD
    App[Rust Application Code] --> Ui[native_gui::Ui API]
    Ui -->|WidgetKind::Calendar| BackendBridge{Platform Backend}
    
    BackendBridge -->|Windows| Win32["Win32 Common Controls (SysMonthCal32)"]
    BackendBridge -->|Linux| Gtk["GTK4 (gtk::Calendar)"]
    BackendBridge -->|macOS| Cocoa["AppKit (NSDatePicker)"]
    BackendBridge -->|Headless Tests| Mock["MockBackend (MockCalendarState)"]

    Win32 --> WinMsg["MCM_SETCURSEL / MCM_SETSELRANGE / MCN_SELECT"]
    Gtk --> GtkSig["day-selected / notify::month"]
    Cocoa --> MacAct["NSDatePickerStyleClockAndCalendar target-action"]
    Mock --> MockSim["click_calendar_date / navigate_calendar_month"]
```

### 1. Windows: Win32 Common Controls (`SysMonthCal32`)
- **Class Name**: `MONTHCAL_CLASSW` (`L"SysMonthCal32"`).
- **Control Styles**: `WS_CHILD | WS_VISIBLE | WS_TABSTOP`. When `CalendarSelectionMode::Range` is configured, `MCS_MULTISELECT` is applied to permit drag and shift-selection of contiguous spans.
- **Messages**:
  - `MCM_SETCURSEL` / `MCM_GETCURSEL`: Single date selection mapped to Win32 `SYSTEMTIME`.
  - `MCM_SETSELRANGE` / `MCM_GETSELRANGE`: Binds start and end dates for range selection.
  - `MCM_SETRANGE`: Enforces min/max selectable bounds (`GDTR_MIN | GDTR_MAX`).
  - `MCM_SETFIRSTDAYOFWEEK`: Configures column start offset (0 = Monday .. 6 = Sunday).
- **Notifications**:
  - `MCN_SELECT`: Emitted when the user explicitly clicks a date; translates to `UiEvent::CalendarDateSelected`.
  - `MCN_SELCHANGE`: Emitted when the visible view changes; translates to `UiEvent::CalendarMonthChanged`.

### 2. Linux: GTK4 (`gtk::Calendar`)
- **Control**: Native `gtk::Calendar`.
- **Signals**:
  - `day-selected`: Connected to callback emitting `UiEvent::CalendarDateSelected`.
  - `notify::month` / `notify::year`: Signals notifying view changes mapped to `UiEvent::CalendarMonthChanged`.
- **Range Display**: In GTK4, individual days within a range selection are highlighted using `gtk_calendar_mark_day`.

### 3. macOS: AppKit (`NSDatePicker`)
- **Control**: `NSDatePicker`.
- **Configuration**:
  - Style: `[picker setDatePickerStyle:NSDatePickerStyleClockAndCalendar]`.
  - Elements: `[picker setDatePickerElements:NSDatePickerElementFlagYearMonthDay]`.
  - Mode: `[picker setDatePickerMode:NSDatePickerModeSingle]` or `NSDatePickerModeRange`.
- **Action**: Native target-action selector invokes event dispatch on user selection.

### 4. Headless Mock Reference Lane
- **Test Oracle**: `MockBackend` tracks `MockCalendarState`:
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
- Injected user clicks call `mock.click_calendar_date(widget_id, date)`.
- Injected month navigation calls `mock.navigate_calendar_month(widget_id, year, month)`.

---

## Complete Runnable Example: Reservation Planner App

Below is a complete, copy-pasteable example of an interactive date range booking application implementing the [`App<B>`](../../crates/native-gui/src/app.rs) trait. It displays an embedded Calendar, listens for selection and month-navigation events, and updates informational labels dynamically.

```rust
use native_gui::app::{self, App, AppFlow};
use native_gui::prelude::*;
use native_gui::widgets::{
    CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, ContainerDirection, WidgetKind,
    WidgetSpec,
};

pub struct ReservationApp {
    window_id: WidgetId,
    calendar_id: WidgetId,
    status_label_id: WidgetId,
    range_summary_id: WidgetId,
    start_date: Option<CalendarDate>,
    end_date: Option<CalendarDate>,
}

impl ReservationApp {
    pub fn new() -> Self {
        Self {
            window_id: WidgetId(0),
            calendar_id: WidgetId(0),
            status_label_id: WidgetId(0),
            range_summary_id: WidgetId(0),
            start_date: None,
            end_date: None,
        }
    }
}

impl<B: Backend> App<B> for ReservationApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        // 1. Root Window
        let window = ui.create_with(
            WidgetSpec::builder(WidgetKind::Window)
                .text("Hotel Reservation & Date Planner")
                .size(500, 480)
                .build(),
        )?;

        // 2. Main vertical layout container
        let container = ui.create_with(
            WidgetSpec::builder(WidgetKind::Container)
                .with_container_direction(ContainerDirection::Vertical)
                .build(),
        )?;
        ui.attach(window, container)?;

        // 3. Header title label
        let header = ui.create_with(
            WidgetSpec::builder(WidgetKind::Label)
                .text("Select your reservation check-in and check-out dates:")
                .build(),
        )?;
        ui.attach(container, header)?;

        // 4. Configure embedded Calendar widget
        let today = CalendarDate::new(2026, 10, 1);
        let min_bound = CalendarDate::new(2026, 10, 1);
        let max_bound = CalendarDate::new(2027, 4, 30);

        let calendar_spec = WidgetSpec::builder(WidgetKind::Calendar)
            .size(320, 240)
            .with_calendar_selection_mode(CalendarSelectionMode::Range)
            .with_calendar_first_day_of_week(CalendarFirstDayOfWeek::Monday)
            .with_calendar_bounds(Some(min_bound), Some(max_bound))
            .with_calendar_selected_dates(vec![today])
            .build();

        let calendar = ui.create_with(calendar_spec)?;
        ui.attach(container, calendar)?;
        self.calendar_id = calendar;

        // 5. Status feedback labels
        let status = ui.create_with(
            WidgetSpec::builder(WidgetKind::Label)
                .text("Active Month: October 2026")
                .build(),
        )?;
        ui.attach(container, status)?;
        self.status_label_id = status;

        let summary = ui.create_with(
            WidgetSpec::builder(WidgetKind::Label)
                .text("Selection: 2026-10-01 (Single date)")
                .build(),
        )?;
        ui.attach(container, summary)?;
        self.range_summary_id = summary;

        self.window_id = window;
        ui.show(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match event {
            // User selected one or more dates
            UiEvent::CalendarDateSelected { widget_id, date, selected_dates }
                if widget_id == self.calendar_id =>
            {
                if selected_dates.len() == 1 {
                    self.start_date = Some(selected_dates[0]);
                    self.end_date = None;
                    let text = format!(
                        "Check-in: {:04}-{:02}-{:02} (select check-out date)",
                        date.year, date.month, date.day
                    );
                    ui.set_text(self.range_summary_id, &text)?;
                } else if selected_dates.len() >= 2 {
                    let start = selected_dates.first().unwrap();
                    let end = selected_dates.last().unwrap();
                    self.start_date = Some(*start);
                    self.end_date = Some(*end);
                    let text = format!(
                        "Reservation: {:04}-{:02}-{:02} to {:04}-{:02}-{:02} ({} nights)",
                        start.year, start.month, start.day,
                        end.year, end.month, end.day,
                        // Note: in a production app, compute actual day delta
                        end.day.saturating_sub(start.day)
                    );
                    ui.set_text(self.range_summary_id, &text)?;
                }
                Ok(AppFlow::Continue)
            }

            // User scrolled or clicked next/previous month stepper
            UiEvent::CalendarMonthChanged { widget_id, year, month }
                if widget_id == self.calendar_id =>
            {
                let month_name = match month {
                    1 => "January", 2 => "February", 3 => "March",
                    4 => "April", 5 => "May", 6 => "June",
                    7 => "July", 8 => "August", 9 => "September",
                    10 => "October", 11 => "November", 12 => "December",
                    _ => "Unknown",
                };
                let status_msg = format!("Active Month: {} {}", month_name, year);
                ui.set_text(self.status_label_id, &status_msg)?;
                Ok(AppFlow::Continue)
            }

            UiEvent::WindowClosed { widget_id } if widget_id == self.window_id => {
                Ok(AppFlow::Exit)
            }

            _ => Ok(AppFlow::Continue),
        }
    }
}

fn main() -> GuiResult<()> {
    app::run("Reservation Planner", ReservationApp::new())
}
```

---

## Headless Unit & Integration Testing

Because `native-gui` maintains a pure headless `MockBackend`, calendar interactions can be fully tested in automated CI pipelines without requiring a display or window manager:

```rust
#[cfg(test)]
mod tests {
    use native_gui::backend::mock::MockBackend;
    use native_gui::prelude::*;
    use native_gui::widgets::{
        CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, WidgetKind,
    };
    use native_gui::UiEvent;

    #[test]
    fn test_calendar_headless_flow() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Test")).unwrap();
        let cal = ui.create(WidgetKind::Calendar, None).unwrap();
        ui.attach(window, cal).unwrap();

        // 1. Configure properties
        let min_bound = CalendarDate::new(2026, 1, 1);
        let max_bound = CalendarDate::new(2026, 12, 31);
        ui.set_calendar_bounds(cal, Some(min_bound), Some(max_bound)).unwrap();
        ui.set_calendar_first_day_of_week(cal, CalendarFirstDayOfWeek::Monday).unwrap();
        ui.set_calendar_selection_mode(cal, CalendarSelectionMode::Range).unwrap();

        // 2. Programmatic updates do NOT emit events (silent update invariant)
        ui.set_calendar_selected_dates(cal, &[CalendarDate::new(2026, 5, 1)]).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);

        // 3. User interaction emits CalendarDateSelected
        let click_d1 = CalendarDate::new(2026, 6, 10);
        let click_d2 = CalendarDate::new(2026, 6, 15);
        ui.backend_mut().click_calendar_date(cal, click_d1).unwrap();
        
        match ui.poll_event().unwrap() {
            Some(UiEvent::CalendarDateSelected { widget_id, date, selected_dates }) => {
                assert_eq!(widget_id, cal);
                assert_eq!(date, click_d1);
                assert_eq!(selected_dates, vec![click_d1]);
            }
            other => panic!("Expected CalendarDateSelected, got {:?}", other),
        }

        ui.backend_mut().click_calendar_date(cal, click_d2).unwrap();
        match ui.poll_event().unwrap() {
            Some(UiEvent::CalendarDateSelected { widget_id, date, selected_dates }) => {
                assert_eq!(widget_id, cal);
                assert_eq!(date, click_d2);
                assert_eq!(selected_dates, vec![click_d1, click_d2]);
            }
            other => panic!("Expected CalendarDateSelected, got {:?}", other),
        }

        // 4. Out-of-bounds clicks are safely ignored
        let oob_date = CalendarDate::new(2025, 12, 31); // Before min_bound
        ui.backend_mut().click_calendar_date(cal, oob_date).unwrap();
        assert_eq!(ui.poll_event().unwrap(), None);

        // 5. Month navigation emits CalendarMonthChanged
        ui.backend_mut().navigate_calendar_month(cal, 2026, 7).unwrap();
        match ui.poll_event().unwrap() {
            Some(UiEvent::CalendarMonthChanged { widget_id, year, month }) => {
                assert_eq!(widget_id, cal);
                assert_eq!(year, 2026);
                assert_eq!(month, 7);
            }
            other => panic!("Expected CalendarMonthChanged, got {:?}", other),
        }
    }
}
```

---

## Edge Case Handling Matrix

| Scenario | Input / Trigger | Expected Behavior | Platform Guarantee |
|---|---|---|---|
| **Leap Day in Leap Year** | `CalendarDate::new(2024, 2, 29)` | Valid date (`is_valid() == true`). Displayed and clickable in leap years. | Gregorian rule: `(y%4==0 && y%100!=0) \|\| (y%400==0)`. |
| **Leap Day in Century Non-Leap Year** | `CalendarDate::new(1900, 2, 29)` | Invalid date (`is_valid() == false`). Programmatic set returns `Err(GuiError::Backend)`. | Correctly enforces 400-year century rule. |
| **Out-of-Bounds User Click** | User clicks day outside `[min_date, max_date]` | Click is ignored; no `CalendarDateSelected` event is queued. | Enforced natively by `MCM_SETRANGE` on Win32, clamped in GTK4 / Cocoa / Mock. |
| **Reversed Range Selection** | User clicks `2026-06-20` then `2026-06-10` | Returned `selected_dates` is sorted chronologically: `[2026-06-10, 2026-06-20]`. | `CalendarDate` implements `Ord`; backend normalizes start/end bounds. |
| **Year-End Month Navigation** | Next month stepper clicked on December 2026 | Navigates to month 1 of year 2027; emits `CalendarMonthChanged { year: 2027, month: 1 }`. | Rollover properly increments year and wraps month. |
| **Zero or Out-of-Range Date** | `CalendarDate::new(0, 13, 32)` | Invalid date (`is_valid() == false`). Rejected before FFI boundary. | Zero-unsafe boundary invariant protects native platform controls. |
| **Silent Programmatic Updates** | `ui.set_calendar_selected_dates(...)` | Control visually reflects new selection without emitting `UiEvent::CalendarDateSelected`. | Invariant ensures programmatic resets do not trigger cascading event loops. |
