#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    CalendarDate, CalendarFirstDayOfWeek, ContainerDirection, GuiError, Ui, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn report_optional_calendar_setting(feature: &str, result: Result<(), GuiError>) {
    match result {
        Ok(()) => {}
        Err(GuiError::UnsupportedWidget(_)) | Err(GuiError::UnsupportedCapability(_)) => {
            eprintln!("Calendar setting '{feature}' is not supported by this backend");
        }
        Err(error) => panic!("setting calendar {feature} should succeed: {error}"),
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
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
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container should be vertical");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, calendar).expect("attach calendar");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_min_size(calendar, 320, 260)
        .expect("calendar minimum size");
    ui.set_flex_grow(calendar, 1.0)
        .expect("calendar should grow");
    ui.set_calendar_selected_dates(calendar, &[CalendarDate::new(2026, 10, 3)])
        .expect("set selected date");
    report_optional_calendar_setting(
        "date bounds",
        ui.set_calendar_bounds(
            calendar,
            Some(CalendarDate::new(2026, 1, 1)),
            Some(CalendarDate::new(2026, 12, 31)),
        ),
    );
    report_optional_calendar_setting(
        "first day of week",
        ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday),
    );
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 400, 320).expect("window size");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
