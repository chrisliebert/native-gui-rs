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
    ContainerDirection, FontDescriptor, FontDialogData, GuiResult, LoopFlow, Ui, UiEvent,
    WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsFontDialog").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("FontDialog widget example"))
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
    let font_dialog = ui
        .create(WidgetKind::FontDialog, Some("Choose a font..."))
        .expect("font dialog should be created");
    let status = ui
        .create(WidgetKind::Label, Some("Selected font: Helvetica 16 pt"))
        .expect("status label should be created");

    ui.set_font_dialog_data(
        font_dialog,
        FontDialogData::new(FontDescriptor::new("Helvetica", 16.0)),
    )
    .expect("font dialog preferences should be set");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, font_dialog)
        .expect("attach font dialog button");
    ui.attach(container, status).expect("attach status label");
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    println!("Click the button to open the system font panel.");
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_FONT_DIALOG_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            if let UiEvent::FontSelected {
                widget_id,
                selection: Some((descriptor, _effects)),
            } = event
            {
                if widget_id == font_dialog {
                    let text = format!(
                        "Selected font: {} {:.0} pt",
                        descriptor.family, descriptor.size_pt
                    );
                    ui.set_text(status, &text)?;
                    println!("{text}");
                }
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
