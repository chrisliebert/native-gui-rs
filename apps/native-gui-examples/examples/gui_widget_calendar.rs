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
    CalendarDate, CalendarFirstDayOfWeek, ContainerDirection, GuiError, LoopFlow, Ui, UiEvent,
    WidgetKind,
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
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container should be vertical");
    ui.set_container_gap(container, 12).expect("container gap");
    ui.set_container_padding(container, 16)
        .expect("container padding");

    let calendar = ui
        .create_with(WidgetKind::Calendar, |spec| {
            spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
        })
        .expect("calendar should be created");

    let status_label = ui
        .create(WidgetKind::Label, Some("Selected date: 2026-10-03"))
        .expect("status label should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, calendar).expect("attach calendar");
    ui.attach(container, status_label)
        .expect("attach status label");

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
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 340, 280).expect("window size");
    ui.show(window).expect("show window");

    let autoclose = platform_backend::Autoclose::from_env();
    while !autoclose.expired() {
        let mut closed = false;
        ui.dispatch_events_with(|ui, event| {
            match event {
                UiEvent::CalendarDateSelected { date, .. } => {
                    let text = format!(
                        "Selected date: {:04}-{:02}-{:02}",
                        date.year,
                        date.month,
                        date.day
                    );
                    let _ = ui.set_text(status_label, &text);
                }
                UiEvent::WindowClosed { .. } => {
                    closed = true;
                    return Ok(LoopFlow::Exit);
                }
                _ => {}
            }
            Ok(LoopFlow::Continue)
        })
        .expect("dispatch events");
        if closed {
            break;
        }
        std::thread::sleep(platform_backend::AUTOCLOSE_POLL_INTERVAL);
    }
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
