//! Theming demonstration (CAP-004): applies a resolved `Theme` so the
//! backend restyles native controls, switches light/dark at runtime from the
//! toggle button, and shows per-widget `ThemeOverride`s.
//!
//! The screenshot evidence for B-230 captures the dark theme applied at
//! startup: the window background, control surfaces, and text colors all
//! change, which is the observable token application the row requires.
//!
//! The TUI lane has no native theming: it keeps the resolved theme and
//! overrides on the shared `Ui` record and renders its default cell palette,
//! saying so in the status line instead of failing the capture (B-1214).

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
    ContainerDirection, GuiError, IconRole, Theme, ThemeMode, ThemeOverride, Ui, UiEvent, WidgetId,
    WidgetKind,
};

/// Whether this build targets the headless cell-grid lane.
///
/// The TUI backend has no native theming (it inherits the core `Backend`
/// defaults for `set_theme`/`set_theme_override`), so the example keeps the
/// resolved theme on the shared `Ui` record and lets the cell grid render its
/// default palette. Desktop and Web lanes keep the strict `expect` paths:
/// a missing native mapping there is a real failure (B-1214).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TUI_LANE: bool = cfg!(all(
    not(target_arch = "wasm32"),
    feature = "tui-backend",
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    )),
));

/// Applies a resolved theme mode (CAP-004).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn apply_theme_mode(ui: &mut Ui<platform_backend::NativeBackend>, mode: ThemeMode) {
    if TUI_LANE {
        // Typed capability error, not an example failure: `Ui::set_theme_mode`
        // still records the resolved theme, and the cell-grid painter uses its
        // built-in palette.
        if let Err(error) = ui.set_theme_mode(mode) {
            debug_assert!(
                matches!(error, GuiError::UnsupportedCapability(_)),
                "TUI theme mode degraded with an unexpected error: {error}"
            );
        }
    } else {
        ui.set_theme_mode(mode).expect("switch theme mode");
    }
}

/// Applies one per-widget theme override (CAP-004).
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn apply_theme_override(
    ui: &mut Ui<platform_backend::NativeBackend>,
    widget: WidgetId,
    theme_override: ThemeOverride,
) {
    if TUI_LANE {
        // Same documented degrade as [`apply_theme_mode`]: the cell grid has
        // no per-widget recolor, so the override is recorded but not painted.
        if let Err(error) = ui.set_theme_override(widget, theme_override) {
            debug_assert!(
                matches!(error, GuiError::UnsupportedCapability(_)),
                "TUI theme override degraded with an unexpected error: {error}"
            );
        }
    } else {
        ui.set_theme_override(widget, theme_override)
            .expect("theme override");
    }
}

/// Status-line text; the TUI lane states that it renders the default palette.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn theme_status(mode: ThemeMode) -> String {
    if TUI_LANE {
        format!(
            "Theme mode: {} (TUI renders the default cell palette)",
            mode.as_str()
        )
    } else {
        format!("Theme mode: {}", mode.as_str())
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
        .create(WidgetKind::Label, Some(&theme_status(ThemeMode::Dark)))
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
    let _ = ui.set_icon(toggle, Some(IconRole::ThemeToggle));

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
    apply_theme_override(
        &mut ui,
        heading,
        ThemeOverride::Foreground(Theme::dark().colors.accent),
    );
    apply_theme_override(&mut ui, heading, ThemeOverride::FontSize(20.0));
    // Increased min height AND width to ensure the larger text fits without clipping
    ui.set_min_size(heading, 400, 50)
        .expect("heading minimum size");
    // Add vertical padding/gap to ensure content doesn't overlap
    ui.set_container_gap(root, 16)
        .expect("root gap should be set");
    apply_theme_override(
        &mut ui,
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    );

    // Dark theme at startup: the captured state shows token application.
    apply_theme_mode(&mut ui, ThemeMode::Dark);

    ui.set_layout_root(window).expect("layout root");
    // Calculate total required size: ~580px to safely fit all widgets with padding/gaps
    ui.set_size(window, 480, 650).expect("set window size");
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
                apply_theme_mode(&mut ui, mode);
                let toggle_label = match mode {
                    ThemeMode::Dark => "Switch to light",
                    ThemeMode::Light => "Switch to dark",
                };
                let _ = ui.set_text(toggle, toggle_label);
                let _ = ui.set_text(status, &theme_status(mode));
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
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
