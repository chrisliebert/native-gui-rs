#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{CalendarDate, CalendarFirstDayOfWeek, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsCalendarWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Calendar widget example"))
        .expect("window should be created");
    let calendar = ui
        .create_with(WidgetKind::Calendar, |spec| {
            spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
        })
        .expect("calendar should be created");

    ui.attach(window, calendar).expect("attach calendar");
    ui.set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])
        .expect("set selected date");
    ui.set_calendar_bounds(
        calendar,
        Some(CalendarDate::new(2026, 1, 1)),
        Some(CalendarDate::new(2026, 12, 31)),
    )
    .expect("set selectable date bounds");
    ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday)
        .expect("set first day of week");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
