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
    Color, ColorDialogData, ContainerDirection, GuiResult, LoopFlow, Rgba, Ui, UiEvent, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsColorDialog").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("ColorDialog widget example"))
        .expect("window should be created");
    ui.set_size(window, 420, 220).expect("window size");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction");
    ui.set_container_gap(container, 12).expect("container gap");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    let color_dialog = ui
        .create(WidgetKind::ColorDialog, Some("Choose a color..."))
        .expect("color dialog should be created");

    let preview_row = ui
        .create(WidgetKind::Container, None)
        .expect("preview container should be created");
    ui.set_container_direction(preview_row, ContainerDirection::Horizontal)
        .expect("preview direction");
    ui.set_container_gap(preview_row, 12).expect("preview gap");

    let initial_color = Color::rgb(65, 105, 225);

    let color_swatch = ui
        .create(WidgetKind::Button, Some(""))
        .expect("color swatch should be created");
    ui.set_size(color_swatch, 48, 28).expect("swatch size");
    ui.set_min_size(color_swatch, 48, 28)
        .expect("swatch min size");
    ui.set_background_color(color_swatch, initial_color)
        .expect("swatch color");
    let _ = ui.set_tooltip(color_swatch, "Current selected color (click to change)");
    let _ = ui.set_accessible_name(color_swatch, "Current selected color swatch");

    let status = ui
        .create(WidgetKind::Label, Some("Selected color: #4169E1"))
        .expect("status label should be created");
    ui.set_theme_override(status, native_gui::ThemeOverride::Foreground(initial_color))
        .expect("status color");

    ui.set_color_dialog_data(color_dialog, ColorDialogData::new(Rgba::rgb(65, 105, 225)))
        .expect("color dialog preferences should be set");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, color_dialog)
        .expect("attach color dialog button");
    ui.attach(preview_row, color_swatch).expect("attach swatch");
    ui.attach(preview_row, status).expect("attach status label");
    ui.attach(container, preview_row)
        .expect("attach preview row");
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    println!("Click the button to open the system color panel.");
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_COLOR_DIALOG_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            match event {
                UiEvent::ColorSelected {
                    widget_id,
                    color: Some(color),
                } if widget_id == color_dialog => {
                    let text = format!(
                        "Selected color: #{:02X}{:02X}{:02X}",
                        color.r, color.g, color.b
                    );
                    let selected_color = Color::rgb(color.r, color.g, color.b);
                    ui.set_text(status, &text)?;
                    let _ = ui.clear_theme_overrides(status);
                    let _ = ui.set_theme_override(
                        status,
                        native_gui::ThemeOverride::Foreground(selected_color),
                    );
                    let _ = ui.set_background_color(color_swatch, selected_color);
                    println!("{text}");
                }
                UiEvent::Clicked { widget_id } if widget_id == color_swatch => {
                    let _ = ui.activate(color_dialog);
                }
                _ => {}
            }
            Ok(LoopFlow::Continue)
        },
    )
    .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a supported backend: --features gtk-backend, windows-backend, cocoa-backend, web-backend, or tui-backend.");
}
