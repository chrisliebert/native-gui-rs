//! Composite `MultiSelectDropdown` example.
//!
//! Demonstrates a desktop composite multi-select drop-down component
//! built with native controls: a summary trigger button, an expandable popover
//! container of checkboxes, and live selection tracking.

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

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
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/multi_select_dropdown_core.rs"]
mod multi_select_dropdown_core;

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use multi_select_dropdown_core::MultiSelectDropdown;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::LoopFlow;

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{ContainerDirection, GuiResult, Ui, WidgetId, WidgetKind};

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
struct DemoScene {
    #[cfg_attr(not(test), allow(dead_code))]
    window: WidgetId,
    #[cfg_attr(not(test), allow(dead_code))]
    container: WidgetId,
    multi_select: MultiSelectDropdown,
    status_label: WidgetId,
}

#[cfg(any(
    test,
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn build_demo_scene<B: native_gui::Backend>(ui: &mut Ui<B>) -> GuiResult<DemoScene> {
    let window = ui.create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    let (padding, gap) = if ui.backend().backend_name() == "tui" {
        (0, 0)
    } else {
        (12, 8)
    };
    ui.set_container_padding(container, padding)?;
    ui.set_container_gap(container, gap)?;

    let title = ui.create(WidgetKind::Label, Some("Select Programming Languages:"))?;
    ui.attach(container, title)?;

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let multi_select = MultiSelectDropdown::new(ui, container, options)?;

    let status_label = ui.create(WidgetKind::Label, Some("Current selection: None"))?;
    ui.attach(container, status_label)?;

    ui.attach(window, container)?;
    ui.set_layout_root(window)?;
    ui.set_size(window, 440, 480)?;
    ui.show(window)?;

    // Pre-select Rust and Python
    if let Some(&(rust_cb, _)) = multi_select.items.first() {
        ui.set_checked(rust_cb, true)?;
    }
    if multi_select.items.len() > 2 {
        let py_cb = multi_select.items[2].0;
        ui.set_checked(py_cb, true)?;
    }
    let initial = multi_select.selected_items(ui);
    ui.set_text(
        status_label,
        &format!("Current selection: {}", initial.join(", ")),
    )?;
    multi_select.sync_button_summary(ui, &initial)?;

    Ok(DemoScene {
        window,
        container,
        multi_select,
        status_label,
    })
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
        platform_backend::make_backend("NativeGuiRsMultiSelectDropdown").expect("create backend");
    let mut ui = Ui::new(backend);
    let DemoScene {
        mut multi_select,
        status_label,
        ..
    } = build_demo_scene(&mut ui).expect("build multi-select demo scene");

    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            if let Some(selected) = multi_select.handle_event(ui, &event)? {
                let text = if selected.is_empty() {
                    "Current selection: None".to_string()
                } else {
                    format!("Current selection: {}", selected.join(", "))
                };
                ui.set_text(status_label, &text)?;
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
    eprintln!("This example requires a native backend");
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::{Backend, UiEvent};

    #[test]
    fn mock_backend_uses_desktop_spacing_and_starts_collapsed() {
        let mut ui = Ui::new(MockBackend::default());
        let mut scene = build_demo_scene(&mut ui).expect("build scene on MockBackend");

        assert_eq!(ui.backend().backend_name(), "mock");
        assert_eq!(
            ui.widget(scene.window).and_then(|w| w.size),
            Some((440, 480))
        );
        assert_eq!(
            ui.widget(scene.status_label)
                .and_then(|w| w.text.as_deref()),
            Some("Current selection: Rust, Python")
        );
        assert!(!scene.multi_select.is_open, "MockBackend starts collapsed");
        assert!(
            !ui.is_visible(scene.multi_select.popup),
            "popup is hidden initially on MockBackend"
        );

        let container_spec = ui.widget(scene.container).expect("container spec");
        assert_eq!(container_spec.container_padding, Some(12));
        assert_eq!(container_spec.container_gap, Some(8));

        let popup_spec = ui.widget(scene.multi_select.popup).expect("popup spec");
        assert_eq!(popup_spec.container_padding, Some(6));
        assert_eq!(popup_spec.container_gap, Some(4));

        let button_text = ui
            .widget(scene.multi_select.button)
            .and_then(|w| w.text.as_deref())
            .unwrap_or_default();
        assert!(button_text.contains("2 selected"));
        assert!(button_text.contains('▼'));

        // Opening via the launcher and applying preserves the pre-selected items.
        scene
            .multi_select
            .handle_event(
                &mut ui,
                &UiEvent::Clicked {
                    widget_id: scene.multi_select.button,
                },
            )
            .expect("open dropdown");
        assert!(scene.multi_select.is_open);
        assert!(ui.is_visible(scene.multi_select.popup));
        let applied = scene
            .multi_select
            .handle_event(
                &mut ui,
                &UiEvent::Clicked {
                    widget_id: scene.multi_select.done_btn,
                },
            )
            .expect("apply dropdown");
        assert_eq!(
            applied,
            Some(vec!["Rust".to_string(), "Python".to_string()])
        );
        assert!(!scene.multi_select.is_open);
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "tui-backend"))]
    #[test]
    fn tui_backend_uses_zero_spacing_starts_expanded_and_fits_80x24() {
        let mut ui = Ui::new(native_gui_tui::TuiBackend::default());
        let scene = build_demo_scene(&mut ui).expect("build scene on TuiBackend");

        assert_eq!(ui.backend().backend_name(), "tui");
        assert!(scene.multi_select.is_open, "TuiBackend starts expanded");
        assert!(
            ui.is_visible(scene.multi_select.popup),
            "popup is visible initially on TuiBackend"
        );

        let container_spec = ui.widget(scene.container).expect("container spec");
        assert_eq!(container_spec.container_padding, Some(0));
        assert_eq!(container_spec.container_gap, Some(0));

        let popup_spec = ui.widget(scene.multi_select.popup).expect("popup spec");
        assert_eq!(popup_spec.container_padding, Some(0));
        assert_eq!(popup_spec.container_gap, Some(0));

        let button_text = ui
            .widget(scene.multi_select.button)
            .and_then(|w| w.text.as_deref())
            .unwrap_or_default();
        assert!(button_text.contains("2 selected"));
        assert!(button_text.contains('▲'));

        native_gui_tui::TuiBackend::constrain_root_layout(&mut ui, scene.window)
            .expect("constrain TUI layout");
        ui.compute_layout_if_dirty();
        let backend = ui.backend_mut();
        backend.render();
        backend.render();
        assert_eq!(backend.cols(), 80);
        assert_eq!(backend.rows(), 24);
        assert!(
            backend.overprinted_siblings().is_empty(),
            "unexpected TUI sibling overprint: {:?}",
            backend.overprinted_siblings()
        );
        let text = backend.frame().text();
        assert_eq!(text.lines().count(), 24);
        for expected in [
            "Select Programming Languages:",
            "Search and Select: Options",
            "Rust",
            "TypeScript",
            "Python",
            "Go",
            "C++",
            "Zig",
            "Apply",
            "Cancel",
            "Current selection: Rust, Python",
        ] {
            assert!(
                text.contains(expected),
                "TUI 80x24 frame missing '{expected}':\n{text}"
            );
        }
    }
}
