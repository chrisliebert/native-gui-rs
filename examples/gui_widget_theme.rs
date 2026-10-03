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
use native_gui_rs::{Theme, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetKind};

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

    ui.attach(window, status).expect("attach status label");
    ui.attach(window, heading).expect("attach heading label");
    ui.attach(window, body).expect("attach body label");
    ui.attach(window, input).expect("attach text input");
    ui.attach(window, area).expect("attach text area");
    ui.attach(window, checkbox).expect("attach checkbox");
    ui.attach(window, combo).expect("attach combo box");
    ui.attach(window, progress).expect("attach progress bar");
    ui.attach(window, panel).expect("attach panel");
    ui.attach(window, toggle).expect("attach toggle button");

    ui.set_position(status, 20, 16).expect("position status");
    ui.set_size(status, 580, 24).expect("size status");
    ui.set_position(heading, 20, 52).expect("position heading");
    ui.set_size(heading, 320, 30).expect("size heading");
    ui.set_position(body, 20, 92).expect("position body");
    ui.set_size(body, 420, 24).expect("size body");
    ui.set_position(input, 20, 128).expect("position input");
    ui.set_size(input, 280, 32).expect("size input");
    ui.set_position(area, 20, 176).expect("position area");
    ui.set_size(area, 280, 120).expect("size area");
    ui.set_position(checkbox, 330, 128)
        .expect("position checkbox");
    ui.set_size(checkbox, 240, 28).expect("size checkbox");
    ui.set_position(combo, 330, 168).expect("position combo");
    ui.set_size(combo, 220, 32).expect("size combo");
    ui.set_position(progress, 330, 212)
        .expect("position progress");
    ui.set_size(progress, 220, 24).expect("size progress");
    ui.set_position(panel, 20, 316).expect("position panel");
    ui.set_size(panel, 530, 40).expect("size panel");
    ui.set_position(toggle, 330, 372).expect("position toggle");
    ui.set_size(toggle, 220, 36).expect("size toggle");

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
    while let Ok(event) = ui.wait_event() {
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
