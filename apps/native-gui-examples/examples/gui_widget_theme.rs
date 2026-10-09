//! Theming demonstration (CAP-004): applies a resolved `Theme` so the
//! backend restyles native controls, switches light/dark at runtime from the
//! toggle button, and shows per-widget `ThemeOverride`s.
//!
//! The screenshot evidence for B-230 captures the dark theme applied at
//! startup: the window background, control surfaces, and text colors all
//! change, which is the observable token application the row requires.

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
use native_gui::{ContainerDirection, Theme, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsTheme").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Widget theming"))
        .expect("window should be created");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root should be vertical");
    ui.set_container_padding(root, 20)
        .expect("root padding should be set");
    ui.set_container_gap(root, 8)
        .expect("root gap should be set");
    let status = ui
        .create(WidgetKind::Label, Some("Theme mode: dark"))
        .expect("status label should be created");
    let heading = ui
        .create(WidgetKind::Label, Some("Theme tokens"))
        .expect("heading label should be created");
    let body = ui
        .create(
            WidgetKind::Label,
            Some("Body text follows the theme foreground color."),
        )
        .expect("body label should be created");
    let input = ui
        .create(WidgetKind::TextInput, Some("Themed text input"))
        .expect("text input should be created");
    let area = ui
        .create(WidgetKind::TextArea, Some("Multiline themed text area"))
        .expect("text area should be created");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Checkbox"))
        .expect("checkbox should be created");
    let combo = ui
        .create(WidgetKind::ComboBox, Some("Red|Green|Blue"))
        .expect("combo box should be created");
    let progress = ui
        .create(WidgetKind::ProgressBar, Some("70"))
        .expect("progress bar should be created");
    let panel = ui
        .create(
            WidgetKind::Label,
            Some("Surface panel: Background(surface) theme override"),
        )
        .expect("panel should be created");
    let toggle = ui
        .create(WidgetKind::Button, Some("Switch to light"))
        .expect("toggle button should be created");

    ui.attach(window, root).expect("attach root container");
    ui.attach(root, status).expect("attach status label");
    ui.attach(root, heading).expect("attach heading label");
    ui.attach(root, body).expect("attach body label");
    ui.attach(root, input).expect("attach text input");
    ui.attach(root, area).expect("attach text area");
    ui.attach(root, checkbox).expect("attach checkbox");
    ui.attach(root, combo).expect("attach combo box");
    ui.attach(root, progress).expect("attach progress bar");
    ui.attach(root, panel).expect("attach panel");
    ui.attach(root, toggle).expect("attach toggle button");
    ui.set_min_size(input, 280, 32)
        .expect("text input minimum size");
    ui.set_min_size(area, 280, 120)
        .expect("text area minimum size");
    ui.set_flex_grow(area, 1.0).expect("text area should grow");
    ui.set_min_size(panel, 0, 40).expect("panel minimum height");

    // Per-widget overrides: they survive the theme switch below because the
    // backends re-apply recorded overrides after theme application.
    ui.set_theme_override(
        heading,
        ThemeOverride::Foreground(Theme::dark().colors.accent),
    )
    .expect("heading foreground override");
    ui.set_theme_override(heading, ThemeOverride::FontSize(20.0))
        .expect("heading font override");
    ui.set_theme_override(
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    )
    .expect("panel background override");

    // Dark theme at startup: the captured state shows token application.
    ui.set_theme_mode(ThemeMode::Dark)
        .expect("apply dark theme");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");

    let mut mode = ThemeMode::Dark;
    // B-442: a capture/smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_THEME_AUTOCLOSE_MS (or the shared NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    while let Ok(Some(event)) = platform_backend::wait_event_bounded(&mut ui, &autoclose) {
        match event {
            UiEvent::Clicked { widget_id } if widget_id == toggle => {
                mode = match mode {
                    ThemeMode::Dark => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                };
                ui.set_theme_mode(mode).expect("switch theme mode");
                let toggle_label = match mode {
                    ThemeMode::Dark => "Switch to light",
                    ThemeMode::Light => "Switch to dark",
                };
                let _ = ui.set_text(toggle, toggle_label);
                let _ = ui.set_text(status, &format!("Theme mode: {}", mode.as_str()));
            }
            UiEvent::WindowClosed { widget_id } if widget_id == window => break,
            _ => {}
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
