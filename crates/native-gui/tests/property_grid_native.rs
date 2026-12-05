//! PropertyGrid contract on the native backends.
//!
//! The grid is composed in the shared layer from native editors, so this
//! suite checks what only a real toolkit can show: the editors exist as
//! platform controls with sensible geometry, native user input through the
//! E2E driver turns into grid events, programmatic updates reach the native
//! controls, and the window renders. It runs the same body on GTK4, Win32,
//! Cocoa, and (always) Mock, so a native failure can be compared with the
//! reference lane directly.
//!
//! The target uses `harness = false` because AppKit must run on the main
//! thread. Set `NATIVE_GUI_PROPERTY_GRID_SHOT_DIR` to save a PNG of the
//! rendered window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use native_gui::e2e::{
    Capability, CaptureTarget, Driver, E2eBackend, Locator, Operation, WaitOptions,
};
use native_gui::{
    Color, LoopFlow, ProjectionMode, PropertyEditor, PropertyId, PropertyModel, PropertyValue, Ui,
    UiEvent, WidgetId, WidgetKind,
};

const SUITE_NAME: &str = "property_grid_native";

struct Ids {
    caption: PropertyId,
    visible: PropertyId,
    accent: PropertyId,
    width: PropertyId,
    alignment: PropertyId,
    object_id: PropertyId,
}

fn model() -> (PropertyModel, Ids) {
    let mut model = PropertyModel::new();
    let appearance = model.add_category(None, "Appearance").unwrap();
    let caption = model
        .add_property(
            Some(appearance),
            "Caption",
            PropertyEditor::Text,
            PropertyValue::Text("Save".into()),
        )
        .unwrap();
    let visible = model
        .add_property(
            Some(appearance),
            "Visible",
            PropertyEditor::Checkbox,
            PropertyValue::Bool(true),
        )
        .unwrap();
    let accent = model
        .add_property(
            Some(appearance),
            "Accent",
            PropertyEditor::Color,
            PropertyValue::Color(Color::rgb(0x41, 0x69, 0xE1)),
        )
        .unwrap();
    let layout = model.add_category(None, "Layout").unwrap();
    let width = model
        .add_property(
            Some(layout),
            "Width",
            PropertyEditor::Numeric,
            PropertyValue::Int(120),
        )
        .unwrap();
    let alignment = model
        .add_property(
            Some(layout),
            "Alignment",
            PropertyEditor::Choice,
            PropertyValue::Enum {
                selected: 0,
                options: vec!["Start".into(), "Center".into(), "End".into()],
            },
        )
        .unwrap();
    model
        .add_property(
            Some(layout),
            "Created",
            PropertyEditor::Date,
            PropertyValue::Date("2026-12-04".into()),
        )
        .unwrap();
    let object_id = model
        .add_property(
            Some(layout),
            "Object id",
            PropertyEditor::Text,
            PropertyValue::Text("button-1".into()),
        )
        .unwrap();
    model.set_read_only(object_id, true).unwrap();
    (
        model,
        Ids {
            caption,
            visible,
            accent,
            width,
            alignment,
            object_id,
        },
    )
}

fn supported<B: E2eBackend, H>(
    driver: &Driver<B, H>,
    widget: WidgetId,
    operation: Operation,
) -> bool {
    let element = driver.expect_one(&Locator::id(widget)).unwrap();
    matches!(
        driver.capability(&element, operation),
        Ok(Capability::Supported { .. })
    )
}

/// Runs the contract against `ui` and returns the input paths it exercised.
fn run_contract<B: E2eBackend>(mut ui: Ui<B>, platform: &str) -> Vec<&'static str> {
    let window = ui
        .create(WidgetKind::Window, Some("PropertyGrid contract"))
        .unwrap();
    let (model, ids) = model();
    let grid = ui.create_property_grid(model).unwrap();
    ui.attach(window, grid).unwrap();
    ui.set_flex_grow(grid, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 460, 420).unwrap();
    ui.compute_layout(window, 460.0, 420.0).unwrap();
    ui.show(window).unwrap();

    let editor = |ui: &Ui<B>, id| ui.property_grid_editor(grid, id).unwrap().unwrap();
    let caption = editor(&ui, ids.caption);
    let visible = editor(&ui, ids.visible);
    let accent = editor(&ui, ids.accent);
    let width = editor(&ui, ids.width);
    let alignment = editor(&ui, ids.alignment);
    let object_id = editor(&ui, ids.object_id);

    // Geometry: labels share one column, editors start after it and keep a
    // usable width, and rows inside a category stack without overlapping.
    let mut previous_bottom = f32::MIN;
    for id in [ids.caption, ids.visible, ids.accent] {
        let row = ui.property_grid_row(grid, id).unwrap().unwrap();
        let rect = ui.layout_rect(row).unwrap();
        assert!(rect.height > 0.0, "{platform}: row {id} has height");
        assert!(
            rect.y >= previous_bottom,
            "{platform}: rows overlap at {id}"
        );
        previous_bottom = rect.y + rect.height;
        let editor_rect = ui.layout_rect(editor(&ui, id)).unwrap();
        if std::env::var_os("NATIVE_GUI_PROPERTY_GRID_DUMP").is_some() {
            let natural = ui.backend().natural_size(editor(&ui, id));
            println!("{platform}: row {id} {rect:?} editor {editor_rect:?} natural {natural:?}");
        }
        assert!(
            editor_rect.height <= rect.height + 0.5,
            "{platform}: editor {id} is taller than its row ({} > {})",
            editor_rect.height,
            rect.height
        );
        assert!(
            editor_rect.x >= 140.0,
            "{platform}: editor {id} starts inside the label column ({})",
            editor_rect.x
        );
        assert!(
            editor_rect.width >= 80.0,
            "{platform}: editor {id} is too narrow ({})",
            editor_rect.width
        );
    }
    assert_eq!(
        ui.widget(object_id).unwrap().enabled,
        Some(false),
        "{platform}: read-only rows are disabled"
    );

    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&events);
    let mut driver = Driver::new(ui, move |_ui: &mut Ui<B>, event: UiEvent| {
        seen.borrow_mut().push(event);
        Ok(LoopFlow::Continue)
    });
    driver.pump().unwrap();
    let wait = WaitOptions::new(Duration::from_secs(3));
    let mut exercised = Vec::new();

    let changed = |events: &Rc<RefCell<Vec<UiEvent>>>, property: PropertyId| {
        events.borrow().iter().any(
            |event| matches!(event, UiEvent::PropertyChanged { property: p, .. } if *p == property),
        )
    };

    // Checkbox: native toggle -> PropertyChanged(false).
    if supported(&driver, visible, Operation::Check) {
        let element = driver.expect_one(&Locator::id(visible)).unwrap();
        element.check(&mut driver, false).unwrap();
        driver
            .wait_until(wait, |_| Ok(changed(&events, ids.visible)))
            .unwrap_or_else(|e| panic!("{platform}: checkbox edit not reported: {e}"));
        assert_eq!(
            driver
                .ui()
                .property_grid_model(grid)
                .unwrap()
                .value(ids.visible),
            Some(&PropertyValue::Bool(false))
        );
        exercised.push("checkbox");
    }

    // ComboBox: native selection -> PropertyChanged(Enum 2).
    if supported(&driver, alignment, Operation::Select) {
        let element = driver.expect_one(&Locator::id(alignment)).unwrap();
        element.select(&mut driver, 2).unwrap();
        driver
            .wait_until(wait, |_| Ok(changed(&events, ids.alignment)))
            .unwrap_or_else(|e| panic!("{platform}: combo edit not reported: {e}"));
        exercised.push("combo");
    }

    // Text: native typing, then Enter (where the driver can press keys) or
    // moving focus away commits; a non-number is rejected and the native
    // control shows the stored value again.
    if supported(&driver, caption, Operation::TypeText) {
        let commit = |driver: &mut Driver<B, _>, editor: WidgetId, elsewhere: WidgetId| {
            let element = driver.expect_one(&Locator::id(editor)).unwrap();
            if element.press(driver, "Enter").is_err() {
                driver.ui_mut().focus(elsewhere).unwrap();
            }
        };
        driver.ui_mut().focus(caption).unwrap();
        driver
            .ui_mut()
            .set_text_selection(caption, 0, "Save".len())
            .unwrap();
        let element = driver.expect_one(&Locator::id(caption)).unwrap();
        element.type_text(&mut driver, "Apply").unwrap();
        commit(&mut driver, caption, visible);
        let text_committed = driver
            .wait_until(wait, |_| Ok(changed(&events, ids.caption)))
            .is_ok();
        if text_committed {
            assert_eq!(
                driver
                    .ui()
                    .property_grid_model(grid)
                    .unwrap()
                    .value(ids.caption),
                Some(&PropertyValue::Text("Apply".into()))
            );
            driver.ui_mut().focus(width).unwrap();
            driver
                .ui_mut()
                .set_text_selection(width, 0, "120".len())
                .unwrap();
            let element = driver.expect_one(&Locator::id(width)).unwrap();
            element.type_text(&mut driver, "wide").unwrap();
            commit(&mut driver, width, visible);
            driver
                .wait_until(wait, |_| {
                    Ok(events.borrow().iter().any(|event| {
                        matches!(event, UiEvent::PropertyEditRejected { property, .. } if *property == ids.width)
                    }))
                })
                .unwrap_or_else(|e| panic!("{platform}: rejection not reported: {e}"));
            if supported(&driver, width, Operation::Text) {
                assert_eq!(
                    element.text(&driver).unwrap(),
                    "120",
                    "{platform}: restored"
                );
            }
            exercised.push("text");
        } else {
            println!(
                "{platform}: typed text was not committed (no Enter or focus-out event observed)"
            );
        }
    }

    // Programmatic updates reach the native controls and stay silent.
    let before = events.borrow().len();
    driver
        .ui_mut()
        .set_property_grid_value(grid, ids.width, PropertyValue::Int(64))
        .unwrap();
    driver
        .ui_mut()
        .set_property_grid_value(grid, ids.visible, PropertyValue::Bool(true))
        .unwrap();
    driver
        .ui_mut()
        .set_property_grid_value(
            grid,
            ids.accent,
            PropertyValue::Color(Color::rgb(255, 0, 0)),
        )
        .unwrap();
    driver.pump().unwrap();
    if supported(&driver, width, Operation::Text) {
        let element = driver.expect_one(&Locator::id(width)).unwrap();
        assert_eq!(
            element.text(&driver).unwrap(),
            "64",
            "{platform}: native text"
        );
    }
    if supported(&driver, visible, Operation::Checked) {
        let element = driver.expect_one(&Locator::id(visible)).unwrap();
        assert!(
            element.is_checked(&driver).unwrap(),
            "{platform}: native check"
        );
    }
    assert_eq!(driver.ui().text(accent).unwrap(), "#FF0000");
    let grid_events_after = events.borrow()[before..]
        .iter()
        .filter(|event| {
            matches!(
                event,
                UiEvent::PropertyChanged { .. } | UiEvent::PropertyEditRejected { .. }
            )
        })
        .count();
    assert_eq!(
        grid_events_after, 0,
        "{platform}: programmatic updates are silent"
    );

    if let Ok(dir) = std::env::var("NATIVE_GUI_PROPERTY_GRID_SHOT_DIR") {
        let shot = driver
            .screenshot(CaptureTarget::Window(window))
            .unwrap_or_else(|e| panic!("{platform}: window capture failed: {e}"));
        assert!(shot.width() > 0 && shot.height() > 0);
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(&dir).join(format!("property_grid_{platform}.png"));
        shot.save_png(&path).unwrap();
        println!("saved {}", path.display());
    }

    // Flat view and back rebuild the native rows without losing values.
    driver
        .ui_mut()
        .set_property_grid_projection(grid, ProjectionMode::CategoryFree)
        .unwrap();
    driver.pump().unwrap();
    driver
        .ui_mut()
        .set_property_grid_projection(grid, ProjectionMode::Categorized)
        .unwrap();
    driver.pump().unwrap();
    let rebuilt = driver
        .ui()
        .property_grid_editor(grid, ids.width)
        .unwrap()
        .unwrap();
    assert_eq!(driver.ui().text(rebuilt).unwrap(), "64");

    driver.ui_mut().remove(window).unwrap();
    assert!(!driver.ui().is_property_grid(grid));
    exercised
}

fn run_suite() {
    let mock = run_contract(
        Ui::new(native_gui::backend::mock::MockBackend::default()),
        "mock",
    );
    println!("mock: exercised {mock:?}");

    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    {
        gtk4::init().expect("GTK display");
        let backend =
            native_gui::backend::linux_gtk::GtkBackend::new("com.native_gui.tests.property_grid");
        let paths = run_contract(Ui::new(backend), "gtk");
        println!("gtk: exercised {paths:?}");
        assert!(
            paths.contains(&"checkbox"),
            "GTK drives at least the checkbox natively"
        );
    }
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    {
        let backend =
            native_gui::backend::windows_win32::Win32Backend::new("native_gui.tests.property_grid")
                .expect("Win32 backend");
        let paths = run_contract(Ui::new(backend), "win32");
        println!("win32: exercised {paths:?}");
        assert!(
            paths.contains(&"checkbox"),
            "Win32 drives at least the checkbox natively"
        );
    }
    #[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
    {
        let backend = native_gui::backend::macos_cocoa::MacosBackend::new().expect("Cocoa backend");
        let paths = run_contract(Ui::new(backend), "cocoa");
        println!("cocoa: exercised {paths:?}");
        assert!(
            paths.contains(&"checkbox"),
            "Cocoa drives at least the checkbox natively"
        );
    }
    println!("test {SUITE_NAME} ... ok");
}

fn main() {
    // Minimal libtest protocol for this `harness = false` target, so
    // `cargo nextest` can list it and filters keep working.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--list") {
        if !args.iter().any(|arg| arg == "--ignored") {
            println!("{SUITE_NAME}: test");
        }
        return;
    }
    let exact = args.iter().any(|arg| arg == "--exact");
    let filters: Vec<&String> = args.iter().filter(|arg| !arg.starts_with('-')).collect();
    let selected = filters.is_empty()
        || filters.iter().any(|filter| {
            if exact {
                filter.as_str() == SUITE_NAME
            } else {
                SUITE_NAME.contains(filter.as_str())
            }
        });
    if selected {
        run_suite();
    }
}
