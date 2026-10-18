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
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{Color, ContainerDirection, Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn parse_speed(text: &str) -> Option<f32> {
    text.trim()
        .trim_end_matches('x')
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsSpinControl").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Spin control example"))
        .expect("window should be created");
    ui.set_size(window, 440, 220)
        .expect("window size should be set");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");

    let title = ui
        .create(WidgetKind::Label, Some("Basic spin controls"))
        .expect("title should be created");
    let status = ui
        .create(WidgetKind::Label, Some("Spinning: on | Speed: 1.0x"))
        .expect("status should be created");
    let spin_checkbox = ui
        .create(WidgetKind::Checkbox, Some("Spin enabled"))
        .expect("checkbox should be created");
    ui.set_checked(spin_checkbox, true)
        .expect("checkbox should be checked");

    let spin_speed = ui
        .create(WidgetKind::ComboBox, Some("1.0x|0.5x|0.25x|2.0x|4.0x"))
        .expect("speed combo should be created");
    let preview = ui
        .create(
            WidgetKind::TextArea,
            Some(
                "Preview\n\nResize this window: controls keep their natural height while this preview pane grows.",
            ),
        )
        .expect("preview should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, title).expect("attach title");
    ui.attach(container, status).expect("attach status");
    ui.attach(container, spin_checkbox)
        .expect("attach checkbox");
    ui.attach(container, spin_speed)
        .expect("attach speed combo");
    ui.attach(container, preview).expect("attach preview");
    ui.set_min_size(preview, 320, 120)
        .expect("preview minimum size should be set");
    ui.set_flex_grow(preview, 1.0).expect("preview should grow");
    ui.set_background_color(preview, Color::rgb(245, 248, 252))
        .expect("preview background should be set");

    ui.set_layout_root(window).expect("register layout root");
    ui.show(window).expect("show window");

    let mut spinning = true;
    let mut speed = 1.0_f32;
    let mut closed = false;

    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_SPIN_CONTROL_AUTOCLOSE_MS (or NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    while !closed {
        if autoclose.expired() {
            autoclose.report();
            break;
        }
        let mut status_changed = false;

        ui.dispatch_events(|event| match event {
            UiEvent::WindowClosed { widget_id } if widget_id == window => {
                closed = true;
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == spin_checkbox => {
                spinning = checked;
                status_changed = true;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index: _,
            } if widget_id == spin_speed => {
                if let Some(value) = selected.as_deref().and_then(parse_speed) {
                    speed = value;
                    status_changed = true;
                }
            }
            _ => {}
        })
        .expect("dispatch events should succeed");

        if status_changed {
            let state = if spinning { "on" } else { "off" };
            ui.set_text(status, &format!("Spinning: {state} | Speed: {speed:.2}x"))
                .expect("status text should update");
        }

        if !closed {
            std::thread::sleep(Duration::from_millis(16));
        }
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
