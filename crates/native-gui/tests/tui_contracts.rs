//! TUI e2e contract suite (B-1202).
//!
//! This is the acceptance suite designed in
//! `docs/design/e2e-testing-framework.md` (section "TUI Backend Lane"). It runs
//! the shared, backend-generic [`Driver`] directly over [`TuiBackend`] plus the
//! lane's deterministic [`settle`] seam. Nothing here needs a display server,
//! a TTY, a PTY, or a browser; the lane is a portability cell, not a native
//! rendering claim.
//!
//! The target declares `required-features = ["tui-backend"]`, so a bare
//! `cargo test -p native-gui` cannot silently compile this file to zero tests.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use native_gui::backend::tui::e2e::{sanitize_artifact_name, settle, SettleBudget};
use native_gui::backend::tui::TuiBackend;
use native_gui::e2e::{CaptureImage, Driver, Locator};
use native_gui::{
    Backend, Capability, GuiError, GuiResult, InputMode, LoopFlow, Operation, Ui, UiEvent,
    WidgetId, WidgetKind,
};

type Handler = Box<dyn FnMut(&mut Ui<TuiBackend>, UiEvent) -> GuiResult<LoopFlow>>;

struct Fixture {
    driver: Driver<TuiBackend, Handler>,
    events: Rc<RefCell<Vec<UiEvent>>>,
    window: WidgetId,
    button: WidgetId,
    input: WidgetId,
    checkbox: WidgetId,
}

/// Builds one shared widget tree and wraps it in the normal Driver.
fn build_fixture() -> Fixture {
    let mut ui = Ui::new(TuiBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("TUI contract"))
        .expect("window");
    let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
    let input = ui
        .create(WidgetKind::TextInput, Some("abc"))
        .expect("text input");
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Enabled"))
        .expect("checkbox");
    let label = ui.create(WidgetKind::Label, Some("Status")).expect("label");
    for child in [button, input, checkbox, label] {
        ui.attach(window, child).expect("attach child");
    }
    ui.show(window).expect("show window");
    ui.set_layout_root(window).expect("layout root");
    ui.compute_layout(window, 640.0, 384.0).expect("layout");

    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let driver = Driver::new(
        ui,
        Box::new(move |_ui: &mut Ui<TuiBackend>, event: UiEvent| {
            sink.borrow_mut().push(event);
            Ok(LoopFlow::Continue)
        }) as Handler,
    )
    .with_action_timeout(Duration::from_secs(1));

    Fixture {
        driver,
        events,
        window,
        button,
        input,
        checkbox,
    }
}

fn recorded(fixture: &Fixture) -> Vec<UiEvent> {
    fixture.events.borrow().clone()
}

#[test]
fn lifecycle_keeps_the_shared_tree_and_layout_consistent() {
    let mut fixture = build_fixture();

    {
        let ui = fixture.driver.ui();
        assert_eq!(
            ui.widget(fixture.button).and_then(|spec| spec.parent),
            Some(fixture.window),
            "attached child keeps its parent edge"
        );
        assert!(ui.is_visible(fixture.window));
        let spec = ui.widget(fixture.button).expect("button spec");
        assert!(
            spec.position.is_some() && spec.size.is_some(),
            "the owned layout pass applied geometry"
        );
        assert!(
            spec.position.expect("position").0 >= 0 && spec.position.expect("position").1 >= 0,
            "geometry is on-canvas"
        );
        assert!(ui
            .backend()
            .child_ids(fixture.window)
            .contains(&fixture.button));
    }

    fixture
        .driver
        .ui_mut()
        .remove(fixture.button)
        .expect("remove button");
    let ui = fixture.driver.ui_mut();
    assert!(ui.widget(fixture.button).is_none());
    assert!(ui.backend().widget(fixture.button).is_none());
    assert!(
        !ui.backend()
            .child_ids(fixture.window)
            .contains(&fixture.button),
        "the child list follows removal"
    );
}

#[test]
fn click_type_and_check_each_deliver_exactly_one_event() {
    let mut fixture = build_fixture();

    let button = fixture
        .driver
        .expect_one(&Locator::id(fixture.button))
        .expect("button element");
    button.click(&mut fixture.driver).expect("click");
    assert_eq!(
        recorded(&fixture),
        vec![UiEvent::Clicked {
            widget_id: fixture.button
        }]
    );

    fixture.events.borrow_mut().clear();
    let input = fixture
        .driver
        .expect_one(&Locator::id(fixture.input))
        .expect("input element");
    input
        .type_text(&mut fixture.driver, "def")
        .expect("type text");
    assert_eq!(
        recorded(&fixture),
        vec![UiEvent::TextChanged {
            widget_id: fixture.input,
            text: "abcdef".to_owned()
        }]
    );

    fixture.events.borrow_mut().clear();
    let checkbox = fixture
        .driver
        .expect_one(&Locator::id(fixture.checkbox))
        .expect("checkbox element");
    checkbox
        .check(&mut fixture.driver, true)
        .expect("check once");
    assert_eq!(
        recorded(&fixture),
        vec![UiEvent::Toggled {
            widget_id: fixture.checkbox,
            checked: true
        }]
    );

    // A second `check(true)` is a no-op: no duplicate Toggled, no state churn.
    fixture.events.borrow_mut().clear();
    checkbox
        .check(&mut fixture.driver, true)
        .expect("check again");
    assert!(recorded(&fixture).is_empty(), "unchanged state is silent");
}

#[test]
fn readback_agrees_with_the_backend_and_the_projected_spec() {
    let mut fixture = build_fixture();
    let input = fixture
        .driver
        .expect_one(&Locator::id(fixture.input))
        .expect("input element");
    let checkbox = fixture
        .driver
        .expect_one(&Locator::id(fixture.checkbox))
        .expect("checkbox element");

    input
        .type_text(&mut fixture.driver, "-tail")
        .expect("type text");
    checkbox.check(&mut fixture.driver, true).expect("check");

    let backend_text = fixture
        .driver
        .ui()
        .backend()
        .e2e_text(fixture.input)
        .expect("backend text");
    let spec_text = fixture
        .driver
        .ui()
        .widget(fixture.input)
        .and_then(|spec| spec.text.clone())
        .expect("projected text");
    assert_eq!(backend_text, "abc-tail");
    assert_eq!(spec_text, backend_text);
    assert_eq!(
        input.text(&fixture.driver).expect("element text"),
        backend_text
    );

    let backend_checked = fixture
        .driver
        .ui()
        .backend()
        .e2e_checked(fixture.checkbox)
        .expect("backend checked");
    let spec_checked = fixture
        .driver
        .ui()
        .widget(fixture.checkbox)
        .and_then(|spec| spec.checked)
        .expect("projected checked");
    assert!(backend_checked);
    assert_eq!(spec_checked, backend_checked);
    assert!(checkbox
        .is_checked(&fixture.driver)
        .expect("element checked"));
}

#[test]
fn capability_is_honest_and_refused_actions_are_transactional() {
    let mut fixture = build_fixture();
    let button = fixture
        .driver
        .expect_one(&Locator::id(fixture.button))
        .expect("button element");
    let input = fixture
        .driver
        .expect_one(&Locator::id(fixture.input))
        .expect("input element");
    let checkbox = fixture
        .driver
        .expect_one(&Locator::id(fixture.checkbox))
        .expect("checkbox element");

    let supported = |capability: Capability| {
        assert_eq!(
            capability,
            Capability::Supported {
                mode: InputMode::Simulated
            }
        );
    };
    let refused = |capability: Capability| {
        assert!(matches!(capability, Capability::Unsupported { .. }));
    };

    supported(
        fixture
            .driver
            .capability(&button, Operation::Click)
            .expect("button click capability"),
    );
    refused(
        fixture
            .driver
            .capability(&button, Operation::TypeText)
            .expect("button type capability"),
    );
    supported(
        fixture
            .driver
            .capability(&input, Operation::TypeText)
            .expect("input type capability"),
    );
    refused(
        fixture
            .driver
            .capability(&input, Operation::Click)
            .expect("input click capability"),
    );
    supported(
        fixture
            .driver
            .capability(&checkbox, Operation::Check)
            .expect("checkbox check capability"),
    );
    supported(
        fixture
            .driver
            .capability(&checkbox, Operation::Checked)
            .expect("checkbox readback capability"),
    );
    supported(
        fixture
            .driver
            .capability(&button, Operation::Text)
            .expect("text readback capability"),
    );
    supported(
        fixture
            .driver
            .capability(&button, Operation::Screenshot)
            .expect("screenshot capability"),
    );
    for operation in [
        Operation::Press,
        Operation::Select,
        Operation::SetValue,
        Operation::Scroll,
        Operation::DragTo,
        Operation::Close,
    ] {
        refused(
            fixture
                .driver
                .capability(&button, operation)
                .expect("refused capability"),
        );
    }

    let spec_before = fixture.driver.ui().widget(fixture.input).cloned();
    let backend_before = fixture.driver.ui().backend().widget(fixture.input).cloned();
    let error = input
        .click(&mut fixture.driver)
        .expect_err("a text input does not click");
    assert!(matches!(error, GuiError::UnsupportedWidget(_)));
    assert_eq!(
        fixture.driver.ui().widget(fixture.input),
        spec_before.as_ref(),
        "a refused action must not touch WidgetSpec"
    );
    assert_eq!(
        fixture.driver.ui().backend().widget(fixture.input),
        backend_before.as_ref(),
        "a refused action must not touch the backend record"
    );
}

#[test]
fn capture_is_deterministic_sized_and_crops_clamped() {
    let mut ui = Ui::new(TuiBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("capture"))
        .expect("window");
    let label = ui
        .create(WidgetKind::Label, Some("Hello TUI"))
        .expect("label");
    ui.attach(window, label).expect("attach");
    ui.show(window).expect("show");
    ui.set_layout_root(window).expect("layout root");

    let mut handler = |_ui: &mut Ui<TuiBackend>, _event: UiEvent| Ok(LoopFlow::Continue);
    let report = settle(&mut ui, &mut handler, SettleBudget::default()).expect("settle");
    assert!(ui.backend().is_settled());
    assert!(report.render_passes >= 2);
    assert_eq!(ui.backend().frame_seq(), report.frame_seq);

    let (width, height, rgba) = ui
        .backend()
        .capture_window_rgba(window, false)
        .expect("window capture");
    assert_eq!((width, height), (80 * 8, 24 * 16));
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    assert!(rgba.iter().any(|byte| *byte != 0), "frame is not blank");

    let (again_w, again_h, again) = ui
        .backend()
        .capture_window_rgba(window, false)
        .expect("second capture");
    assert_eq!((again_w, again_h, &again), (width, height, &rgba));
    let (snap_w, snap_h, snap) = ui.backend().snapshot_rgba();
    assert_eq!((snap_w, snap_h), (width, height));
    assert_eq!(snap, rgba, "snapshot reads the settled frame");

    assert!(
        ui.backend().capture_window_rgba(window, true).is_err(),
        "a terminal has no window decorations to include"
    );

    // Clamp a rect that runs past the bottom-right corner: a 64x64 px crop at
    // (632, 376) leaves exactly 8x8 px inside the 640x384 frame.
    let crop = ui.create(WidgetKind::Label, Some("crop")).expect("crop");
    ui.attach(window, crop).expect("attach crop");
    ui.set_position(crop, 632, 376).expect("position");
    ui.set_size(crop, 64, 64).expect("size");
    let (crop_w, crop_h, crop_data) = ui
        .backend()
        .capture_widget_rgba(crop)
        .expect("clamped crop");
    assert_eq!((crop_w, crop_h), (8, 8));
    assert_eq!(crop_data.len(), 8 * 8 * 4);

    ui.set_position(crop, 700, 400)
        .expect("off-canvas position");
    assert!(
        ui.backend().capture_widget_rgba(crop).is_err(),
        "an entirely off-canvas rect is refused, not zero-filled"
    );

    ui.remove(crop).expect("remove crop");
    assert!(matches!(
        ui.backend().capture_widget_rgba(crop),
        Err(GuiError::WidgetNotFound(_))
    ));
}

#[test]
fn stale_and_foreign_element_handles_fail_explicitly() {
    let mut fixture = build_fixture();
    let stale = fixture
        .driver
        .expect_one(&Locator::id(fixture.button))
        .expect("button element");
    let window = fixture.window;
    fixture
        .driver
        .ui_mut()
        .remove(fixture.button)
        .expect("remove button");
    assert!(matches!(
        stale.click(&mut fixture.driver),
        Err(GuiError::WidgetNotFound(_))
    ));

    // A recreated widget gets a fresh id; the old element never retargets it.
    let recreated = fixture
        .driver
        .ui_mut()
        .create(WidgetKind::Button, Some("Run again"))
        .expect("recreate");
    fixture
        .driver
        .ui_mut()
        .attach(window, recreated)
        .expect("attach recreated");
    assert_ne!(recreated, fixture.button);
    assert!(matches!(
        stale.click(&mut fixture.driver),
        Err(GuiError::WidgetNotFound(_))
    ));

    // An element from another Driver session is refused before lookup.
    let first = build_fixture();
    let foreign = first
        .driver
        .expect_one(&Locator::id(first.button))
        .expect("first button");
    let mut second = build_fixture();
    let error = foreign
        .click(&mut second.driver)
        .expect_err("foreign session");
    assert!(
        matches!(error, GuiError::Backend(ref message) if message.contains("session")),
        "expected a session error, got {error}"
    );
}

#[test]
fn failing_scenarios_write_sanitized_artifacts_beneath_the_root() {
    let mut fixture = build_fixture();
    fixture.driver.ui_mut().backend_mut().render();

    let root = std::env::temp_dir().join(format!(
        "native-gui-tui-contracts-{}-{}",
        std::process::id(),
        "artifacts"
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("artifact root");

    let scenario = "../../escape/../capture failure";
    let safe = sanitize_artifact_name(scenario);
    assert_eq!(safe, "escape_capture_failure");
    assert!(!safe.contains('/') && !safe.contains('\\') && safe != "..");
    let dir = root.join(&safe);
    assert!(dir.starts_with(&root));
    std::fs::create_dir_all(&dir).expect("artifact dir");

    let (width, height, rgba) = fixture
        .driver
        .ui()
        .backend()
        .capture_window_rgba(fixture.window, false)
        .expect("capture");
    CaptureImage::new(width, height, rgba)
        .save_png(dir.join("screenshot.png"))
        .expect("save screenshot");
    std::fs::write(
        dir.join("widget_tree.txt"),
        native_gui::e2e::dump_widget_tree(fixture.driver.ui()),
    )
    .expect("widget tree");
    let events = recorded(&fixture);
    let mut event_log = String::new();
    for (index, event) in events.iter().enumerate() {
        event_log.push_str(&format!("[{index:03}] {event:?}\n"));
    }
    std::fs::write(dir.join("events.log"), event_log).expect("event log");
    std::fs::write(
        dir.join("error.txt"),
        "Error: e2e.assert: expected label 'Nope'\n",
    )
    .expect("error log");

    let png = std::fs::read(dir.join("screenshot.png")).expect("read png");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "valid PNG signature");
    assert_eq!(&png[12..16], b"IHDR", "first chunk is IHDR");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), width);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), height);
    let tree = std::fs::read_to_string(dir.join("widget_tree.txt")).expect("tree");
    assert!(tree.contains("Window"), "tree names the window: {tree}");
    assert!(dir.join("events.log").is_file());
    assert!(dir.join("error.txt").is_file());

    std::fs::remove_dir_all(&root).expect("cleanup artifacts");
}

#[test]
fn exhausted_settle_budget_is_a_typed_timeout_without_a_settled_frame() {
    let mut ui = Ui::new(TuiBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("timeout"))
        .expect("window");
    let button = ui.create(WidgetKind::Button, Some("Run")).expect("button");
    ui.attach(window, button).expect("attach");
    ui.show(window).expect("show");
    ui.backend_mut().e2e_click(button).expect("queue click");

    let mut handler = |_ui: &mut Ui<TuiBackend>, _event: UiEvent| Ok(LoopFlow::Continue);
    let error = settle(
        &mut ui,
        &mut handler,
        SettleBudget::new(0, 8, Duration::from_millis(1000)),
    )
    .expect_err("zero event budget cannot settle a queued event");
    assert!(
        matches!(&error, GuiError::Backend(message) if message.starts_with("e2e.timeout:")),
        "typed settle timeout, got {error}"
    );
    assert!(
        !ui.backend().is_settled(),
        "a failed settle must leave the capture gate closed"
    );
}

#[test]
fn the_whole_lane_runs_without_a_terminal() {
    let mut ui = Ui::new(TuiBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("headless"))
        .expect("window");
    ui.show(window).expect("show");

    assert_eq!(ui.backend().backend_name(), "tui");
    assert!(
        matches!(
            ui.backend_mut().wait_event(),
            Err(GuiError::UnsupportedCapability(_))
        ),
        "the lane must never block waiting for a TTY"
    );

    let mut handler = |_ui: &mut Ui<TuiBackend>, _event: UiEvent| Ok(LoopFlow::Continue);
    settle(&mut ui, &mut handler, SettleBudget::default()).expect("headless settle");
    assert!(ui.backend().is_settled());
    assert_eq!(
        ui.backend().capture_ready_marker("gui_headless"),
        "NATIVE_GUI_CAPTURE_READY gui_headless 80x24"
    );
}

#[test]
fn interactive_terminal_keyboard_navigation_and_resize() {
    let mut ui = Ui::new(TuiBackend::new_interactive(24, 80));
    assert!(ui.backend().is_interactive());

    let window = ui
        .create(WidgetKind::Window, Some("Interactive TUI"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    ui.attach(window, container).expect("attach container");

    let btn1 = ui.create(WidgetKind::Button, Some("Submit")).expect("btn1");
    let input = ui.create(WidgetKind::TextInput, Some("")).expect("input");
    let chk = ui
        .create(WidgetKind::Checkbox, Some("Enable"))
        .expect("chk");
    ui.attach(container, btn1).expect("attach btn1");
    ui.attach(container, input).expect("attach input");
    ui.attach(container, chk).expect("attach chk");
    ui.show(window).expect("show");

    // 1. Tab navigation cycles through focusable controls (B-1449)
    let events = ui
        .backend_mut()
        .feed_terminal_input(b"\t")
        .expect("feed tab");
    assert_eq!(events.len(), 1);
    assert_eq!(ui.backend().focused_widget(), Some(btn1));

    let events2 = ui
        .backend_mut()
        .feed_terminal_input(b"\t")
        .expect("feed tab 2");
    assert_eq!(events2.len(), 1);
    assert_eq!(ui.backend().focused_widget(), Some(input));

    // 2. Typing into focused text input produces TextChanged events
    let events_text = ui
        .backend_mut()
        .feed_terminal_input(b"abc")
        .expect("feed abc");
    assert_eq!(events_text.len(), 3);
    assert_eq!(
        ui.backend().widget(input).unwrap().text.as_deref(),
        Some("abc")
    );

    // 3. Backspace deletes characters
    let events_bs = ui
        .backend_mut()
        .feed_terminal_input(b"\x7f")
        .expect("feed backspace");
    assert_eq!(events_bs.len(), 1);
    assert_eq!(
        ui.backend().widget(input).unwrap().text.as_deref(),
        Some("ab")
    );

    // 4. Tab to checkbox and toggle with Space
    ui.backend_mut()
        .feed_terminal_input(b"\t")
        .expect("tab to chk");
    assert_eq!(ui.backend().focused_widget(), Some(chk));
    let events_toggle = ui
        .backend_mut()
        .feed_terminal_input(b" ")
        .expect("space toggle");
    assert_eq!(
        events_toggle,
        vec![UiEvent::Toggled {
            widget_id: chk,
            checked: true
        }]
    );

    // 5. Shift-Tab (BackTab) cycles backward
    ui.backend_mut()
        .feed_terminal_input(b"\x1b[Z")
        .expect("shift-tab");
    assert_eq!(ui.backend().focused_widget(), Some(input));

    // 6. Terminal resize event handling
    ui.backend_mut().resize(40, 120);
    assert_eq!(ui.backend().rows(), 40);
    assert_eq!(ui.backend().cols(), 120);
    let mut resize_ev = None;
    while let Ok(Some(ev)) = ui.poll_event() {
        if matches!(ev, UiEvent::WindowResized { .. }) {
            resize_ev = Some(ev);
            break;
        }
    }
    assert_eq!(
        resize_ev,
        Some(UiEvent::WindowResized {
            widget_id: window,
            width: 120 * 8,
            height: 40 * 16
        })
    );

    // 7. ANSI rendering buffer check
    let mut ansi_buf = Vec::new();
    ui.backend_mut()
        .render_ansi(&mut ansi_buf)
        .expect("render ansi");
    assert!(!ansi_buf.is_empty());
    let ansi_str = String::from_utf8_lossy(&ansi_buf);
    assert!(ansi_str.contains("\x1b[H"));
}

#[test]
fn test_b1474_interactive_calculator_key_sequence_and_ctrl_q() {
    let mut ui = Ui::new(TuiBackend::new_interactive(24, 80));
    let win = ui
        .create(WidgetKind::Window, Some("Calculator"))
        .expect("win");
    let display = ui
        .create(WidgetKind::TextInput, Some("0"))
        .expect("display");
    let btn1 = ui.create(WidgetKind::Button, Some("1")).expect("btn1");
    let btn_plus = ui.create(WidgetKind::Button, Some("+")).expect("btn_plus");
    let btn2 = ui.create(WidgetKind::Button, Some("2")).expect("btn2");
    let btn_eq = ui.create(WidgetKind::Button, Some("=")).expect("btn_eq");
    ui.attach(win, display).expect("attach");
    ui.attach(win, btn1).expect("attach");
    ui.attach(win, btn_plus).expect("attach");
    ui.attach(win, btn2).expect("attach");
    ui.attach(win, btn_eq).expect("attach");
    ui.show(win).expect("show");

    // Feed Tab to navigate to btn1 and activate with Enter
    let events_tab = ui
        .backend_mut()
        .feed_terminal_input(b"\t\t\r")
        .expect("feed 1");
    assert_eq!(ui.backend().focused_widget(), Some(btn1));
    assert!(events_tab.contains(&UiEvent::Clicked { widget_id: btn1 }));

    // Feed arrow navigation
    let _events_arrow = ui
        .backend_mut()
        .feed_terminal_input(b"\x1b[C")
        .expect("arrow right");
    assert_eq!(ui.backend().focused_widget(), Some(btn_plus));

    // Feed Ctrl-Q to cleanly request WindowClosed
    let events_close = ui
        .backend_mut()
        .feed_terminal_input(b"\x11")
        .expect("ctrl-q");
    assert_eq!(events_close, vec![UiEvent::WindowClosed { widget_id: win }]);
}
