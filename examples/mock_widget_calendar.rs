use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{CalendarDate, CalendarFirstDayOfWeek, Ui, UiEvent, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Calendar widget example"))
        .unwrap();
    let calendar = ui
        .create_with(WidgetKind::Calendar, |spec| {
            spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
        })
        .unwrap();

    ui.attach(window, calendar).unwrap();
    ui.set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])
        .unwrap();
    ui.set_calendar_bounds(
        calendar,
        Some(CalendarDate::new(2026, 1, 1)),
        Some(CalendarDate::new(2026, 12, 31)),
    )
    .unwrap();
    ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday)
        .unwrap();
    ui.show(window).unwrap();
    ui.backend_mut()
        .click_calendar_date(calendar, CalendarDate::new(2026, 10, 4))
        .unwrap();
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::CalendarDateSelected { .. })
    ));

    println!("Calendar example created {} widgets", ui.widget_count());
}
