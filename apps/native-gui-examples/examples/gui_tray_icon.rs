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
use native_gui::{
    declarative::{Button, Container, DeclarativeUi, Label, Window},
    Color, GuiError, TrayIconId, Ui, UiEvent, WidgetId,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiTrayIconExample").expect("create backend");
    let mut ui = Ui::new(backend);

    let mut status_label = WidgetId(0);
    let mut ping_button = WidgetId(0);
    let mut toggle_button = WidgetId(0);
    let mut hide_button = WidgetId(0);
    let mut quit_button = WidgetId(0);

    let mut window_builder = Window::new("Native GUI System Tray & Daemon Service (CAP-006)")
        .size(560.0, 320.0)
        .child(
            Container::vertical()
                .percent_size(1.0, 1.0)
                .padding(20.0)
                .gap(0.0, 12.0)
                .child(
                    Label::new("Native System Tray & Notification Area Service")
                        .bg_color(Color::rgb(30, 41, 59)),
                )
                .child(
                    Label::new(
                        "Demonstrates portable tray icon lifecycle, tooltip dynamic updates,\n\
                         context menu activation, and minimize-to-tray window management.",
                    )
                    .bg_color(Color::rgb(100, 116, 139)),
                )
                .child(
                    Label::new("Status: Initializing...")
                        .bg_color(Color::rgb(16, 185, 129))
                        .bind_id(&mut status_label),
                )
                .child(
                    Container::horizontal()
                        .gap(10.0, 0.0)
                        .child(Button::new("Update Tooltip (+1 Ping)").bind_id(&mut ping_button))
                        .child(Button::new("Toggle Visibility").bind_id(&mut toggle_button))
                        .child(Button::new("Hide Window (To Tray)").bind_id(&mut hide_button))
                        .child(Button::new("Exit").bind_id(&mut quit_button)),
                ),
        );

    // Render the declarative tree into a real native window, size it, and lay
    // it out — the same sequence as `gui_declarative_demo`.
    let window = ui
        .render(&mut window_builder)
        .expect("render declarative UI");
    ui.set_size(window, 560, 320).expect("size tray window");
    ui.compute_layout(window, 560.0, 320.0)
        .expect("compute tray window layout");
    ui.show(window).expect("show window");
    ui.set_layout_root(window).expect("register layout root");

    // Create context menu for tray icon
    let menu = ui.create_menu().expect("create tray context menu");
    let menu_restore = ui
        .add_menu_item(menu, "Show Window")
        .expect("add restore item");
    let menu_sync = ui
        .add_menu_item(menu, "Ping Daemon (+1)")
        .expect("add sync item");
    let menu_quit = ui
        .add_menu_item(menu, "Exit Application")
        .expect("add exit item");

    // Attempt to register native system tray icon
    let mut ping_count: u64 = 0;
    let mut tray_visible = true;

    let tray_res = ui.create_tray_icon("Native GUI Background Service (Ready)");
    let tray_id_opt: Option<TrayIconId> = match tray_res {
        Ok(id) => {
            ui.set_tray_icon_menu(id, Some(menu))
                .expect("bind context menu to tray icon");
            ui.set_text(
                status_label,
                "Status: Tray icon active. Right-click tray for context menu.",
            )
            .ok();
            Some(id)
        }
        Err(GuiError::UnsupportedCapability(cap)) => {
            ui.set_text(
                status_label,
                &format!("Status: Tray unsupported on this host ({cap}). Running window-only."),
            )
            .ok();
            None
        }
        Err(err) => {
            ui.set_text(
                status_label,
                &format!("Status: Tray registration failed: {err}"),
            )
            .ok();
            None
        }
    };

    // Keep tray actions and cleanup on the same path for manual and bounded runs.
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::announce_capture_ready(&mut ui);
    let mut running = true;
    while running {
        if autoclose.expired() {
            autoclose.report();
            break;
        }

        let mut trigger_ping = false;
        let mut trigger_toggle = false;
        let mut trigger_hide = false;
        let mut trigger_restore = false;

        ui.dispatch_events(|event| match event {
            UiEvent::Clicked { widget_id } => {
                if widget_id == ping_button {
                    trigger_ping = true;
                } else if widget_id == toggle_button {
                    trigger_toggle = true;
                } else if widget_id == hide_button {
                    trigger_hide = true;
                } else if widget_id == quit_button {
                    running = false;
                } else if Some(widget_id) == tray_id_opt.map(|id| WidgetId(id.0)) {
                    trigger_restore = true;
                }
            }
            UiEvent::Activated { widget_id, .. } => {
                if Some(widget_id) == tray_id_opt.map(|id| WidgetId(id.0)) {
                    trigger_restore = true;
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == menu_restore {
                    trigger_restore = true;
                } else if item_id == menu_sync {
                    trigger_ping = true;
                } else if item_id == menu_quit {
                    running = false;
                }
            }
            UiEvent::WindowClosed { widget_id } if widget_id == window => {
                running = false;
            }
            _ => {}
        })
        .expect("dispatch events");

        if trigger_ping {
            ping_count += 1;
            let tooltip = format!("Native GUI Background Service (Pings: {ping_count})");
            if let Some(tray_id) = tray_id_opt {
                ui.set_tray_icon_tooltip(tray_id, &tooltip).ok();
            }
            ui.set_text(status_label, &format!("Status: {tooltip}"))
                .ok();
        }

        if trigger_toggle {
            if let Some(tray_id) = tray_id_opt {
                tray_visible = !tray_visible;
                ui.set_tray_icon_visible(tray_id, tray_visible).ok();
                ui.set_text(
                    status_label,
                    &format!(
                        "Status: Tray visibility set to {}",
                        if tray_visible { "visible" } else { "hidden" }
                    ),
                )
                .ok();
            }
        }

        if trigger_hide {
            ui.hide(window).ok();
            ui.set_text(
                status_label,
                "Status: Window hidden to tray. Click or right-click tray icon to restore.",
            )
            .ok();
        }

        if trigger_restore {
            ui.show(window).ok();
            ui.set_text(
                status_label,
                "Status: Window restored from tray. Right-click tray for context menu.",
            )
            .ok();
        }

        std::thread::sleep(Duration::from_millis(16));
    }

    // Clean up tray icon on exit
    if let Some(tray_id) = tray_id_opt {
        ui.destroy_tray_icon(tray_id).ok();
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
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, \
         Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
