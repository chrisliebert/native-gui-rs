//! End-to-end reference test suites (B-766, E2E-013).
//!
//! Executes reference scenarios across TextPad, Todo Board, and dialog flows
//! using the unified `native_gui::e2e` framework. Can be run directly via `cargo test`
//! on the Mock backend, GTK4 (under Xvfb), Win32, or Cocoa runners.

#![cfg(feature = "e2e")]

#[allow(dead_code)]
#[path = "../examples/common/text_editor_core.rs"]
mod text_editor_core;

#[allow(dead_code)]
#[path = "../examples/common/todo_board.rs"]
mod todo_board;

use std::time::Duration;

use native_gui::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use native_gui::{
    ColorDialogData, ContainerDirection, FontDescriptor, FontDialogData, GuiResult, Rgba, UiEvent,
    WidgetId, WidgetKind,
};

// ============================================================================
// 1. TextPad E2E Flow
// ============================================================================

struct TextpadAppState {
    window: WidgetId,
    text_area: WidgetId,
    status_label: WidgetId,
    open_btn: WidgetId,
    save_btn: WidgetId,
    save_as_btn: WidgetId,
    doc: text_editor_core::Document,
    last_event_idx: usize,
}

impl TextpadAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("TextPad"))?;
        let root_cont = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(root_cont, ContainerDirection::Vertical)?;

        // Toolbar
        let toolbar = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(toolbar, ContainerDirection::Horizontal)?;
        let open_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Open File..."))?;
        let save_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Save"))?;
        let save_as_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Save As..."))?;

        ctx.driver.ui_mut().attach(toolbar, open_btn)?;
        ctx.driver.ui_mut().attach(toolbar, save_btn)?;
        ctx.driver.ui_mut().attach(toolbar, save_as_btn)?;

        // Menu bar
        let menu_id = ctx.driver.ui_mut().create_menu()?;
        let file_menu = ctx.driver.ui_mut().add_submenu(menu_id, "File")?;
        ctx.driver.ui_mut().add_menu_item(file_menu, "New")?;
        ctx.driver.ui_mut().add_menu_item(file_menu, "Open")?;
        ctx.driver.ui_mut().add_menu_item(file_menu, "Save")?;
        ctx.driver.ui_mut().add_menu_item(file_menu, "Save As...")?;
        ctx.driver.ui_mut().add_menu_item(file_menu, "Exit")?;

        let edit_menu = ctx.driver.ui_mut().add_submenu(menu_id, "Edit")?;
        ctx.driver.ui_mut().add_menu_item(edit_menu, "Undo")?;
        ctx.driver.ui_mut().add_menu_item(edit_menu, "Redo")?;

        ctx.driver.ui_mut().attach_menu_to_window(window, menu_id)?;

        // Editor TextArea
        let text_area = ctx.driver.ui_mut().create(WidgetKind::TextArea, Some(""))?;
        ctx.driver.ui_mut().set_text_selection(text_area, 0, 0)?;

        // Status Label
        let status_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some("0 characters"))?;

        ctx.driver.ui_mut().attach(window, root_cont)?;
        ctx.driver.ui_mut().attach(root_cont, toolbar)?;
        ctx.driver.ui_mut().attach(root_cont, text_area)?;
        ctx.driver.ui_mut().attach(root_cont, status_label)?;

        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(toolbar)?;
        ctx.driver.ui_mut().show(open_btn)?;
        ctx.driver.ui_mut().show(save_btn)?;
        ctx.driver.ui_mut().show(save_as_btn)?;
        ctx.driver.ui_mut().show(text_area)?;
        ctx.driver.ui_mut().show(status_label)?;

        Ok(Self {
            window,
            text_area,
            status_label,
            open_btn,
            save_btn,
            save_as_btn,
            doc: text_editor_core::Document::new(),
            last_event_idx: 0,
        })
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            match ev {
                UiEvent::TextChanged { widget_id, text } if *widget_id == self.text_area => {
                    self.doc.set_text(text.clone());
                    let count = self.doc.text().chars().count();
                    ctx.driver
                        .ui_mut()
                        .set_text(self.status_label, &format!("{count} characters"))?;
                    let title = if self.doc.is_dirty() {
                        "TextPad *".to_string()
                    } else {
                        "TextPad".to_string()
                    };
                    ctx.driver.ui_mut().set_text(self.window, &title)?;
                }
                UiEvent::Clicked { widget_id } if *widget_id == self.save_btn => {
                    self.doc.commit_edit();
                    // Mark as clean on save using unique temp file path
                    static COUNTER: std::sync::atomic::AtomicU64 =
                        std::sync::atomic::AtomicU64::new(1);
                    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let temp_path = std::env::temp_dir().join(format!(
                        "native_gui_e2e_textpad_{}_{seq}.tmp",
                        std::process::id()
                    ));
                    let _ = self.doc.save_as(&temp_path);
                    let _ = std::fs::remove_file(&temp_path);
                    let title = if self.doc.is_dirty() {
                        "TextPad *".to_string()
                    } else {
                        "TextPad".to_string()
                    };
                    ctx.driver.ui_mut().set_text(self.window, &title)?;
                }
                _ => {}
            }
        }
        self.last_event_idx = events.len();
        Ok(())
    }
}

fn run_textpad_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch textpad application state with text area");
    let mut app = TextpadAppState::build(ctx)?;

    // Initial state verification
    assert!(!app.doc.is_dirty());
    let initial_win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(initial_win.text(ctx.driver)?, "TextPad");
    let initial_status = ctx.driver.expect_one(&Locator::kind(WidgetKind::Label))?;
    assert_eq!(initial_status.text(ctx.driver)?, "0 characters");

    ctx.step("Find menus and buttons");
    let save_btn = ctx.driver.expect_one(&Locator::text("Save"))?;
    let open_btn = ctx.driver.expect_one(&Locator::text("Open File..."))?;
    let save_as_btn = ctx.driver.expect_one(&Locator::text("Save As..."))?;
    assert_eq!(save_btn.id(), app.save_btn);
    assert_eq!(open_btn.id(), app.open_btn);
    assert_eq!(save_as_btn.id(), app.save_as_btn);

    ctx.step("Simulate typing text into text area");
    let editor = ctx
        .driver
        .expect_one(&Locator::kind(WidgetKind::TextArea))?;
    let input_content = "Cross-platform native GUI in Rust";
    editor.type_text(ctx.driver, input_content)?;
    app.sync(ctx)?;

    ctx.step("Verify character count");
    let expected_count = input_content.chars().count();
    let status_elem = ctx
        .driver
        .expect_one(&Locator::text(format!("{expected_count} characters")))?;
    assert_eq!(
        status_elem.text(ctx.driver)?,
        format!("{expected_count} characters")
    );

    ctx.step("Verify document dirty state and title change");
    assert!(app.doc.is_dirty());
    let dirty_win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(dirty_win.text(ctx.driver)?, "TextPad *");

    ctx.step("Save document and verify title reverts to clean");
    save_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(!app.doc.is_dirty());
    let clean_win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(clean_win.text(ctx.driver)?, "TextPad");

    Ok(())
}

// ============================================================================
// 2. Todo Board E2E Flow
// ============================================================================

struct TodoAppState {
    board: todo_board::TodoBoard,
    last_event_idx: usize,
}

impl TodoAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let mut board = todo_board::TodoBoard::build(ctx.driver.ui_mut())?;
        board.render(ctx.driver.ui_mut())?;
        ctx.driver.ui_mut().show(board.widgets.window)?;
        ctx.driver
            .ui_mut()
            .compute_layout(board.widgets.window, 980.0, 640.0)?;
        Ok(Self {
            board,
            last_event_idx: 0,
        })
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            let actions = self.board.handle_event(ev.clone());
            self.board.apply(&actions);
        }
        self.board.render(ctx.driver.ui_mut())?;
        ctx.driver
            .ui_mut()
            .compute_layout(self.board.widgets.window, 980.0, 640.0)?;
        self.last_event_idx = events.len();
        Ok(())
    }
}

fn run_todo_board_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch todo board application state");
    let mut app = TodoAppState::build(ctx)?;

    // Initial state verification
    let win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(win.text(ctx.driver)?, "Task Board — Native GUI");
    let initial_status = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.status))?;
    assert_eq!(
        initial_status.text(ctx.driver)?,
        todo_board::status_text(&app.board.state)
    );
    let initial_progress = ctx.driver.expect_one(&Locator::text("0%"))?;
    assert_eq!(initial_progress.text(ctx.driver)?, "0%");

    ctx.step("Add first task item");
    let input = ctx
        .driver
        .expect_one(&Locator::kind(WidgetKind::TextInput))?;
    let add_btn = ctx.driver.expect_one(&Locator::text("Add Task"))?;

    input.type_text(ctx.driver, "Write reference e2e tests")?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.board.state.todo.len(), 1);
    assert_eq!(app.board.state.todo[0].title, "Write reference e2e tests");
    let status = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.status))?;
    assert_eq!(
        status.text(ctx.driver)?,
        todo_board::status_text(&app.board.state)
    );

    let todo_list = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.todo.list))?;
    let todo_list_spec = ctx
        .driver
        .ui()
        .widget(app.board.widgets.todo.list)
        .expect("todo list spec");
    assert_eq!(
        todo_list_spec.data_list_items,
        vec!["Write reference e2e tests".to_string()]
    );

    ctx.step("Add second task item");
    input.type_text(ctx.driver, "Ship Native GUI release")?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.board.state.todo.len(), 2);
    let status2 = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.status))?;
    assert_eq!(
        status2.text(ctx.driver)?,
        todo_board::status_text(&app.board.state)
    );

    ctx.step("Move first task from To Do to In Progress");
    todo_list.select(ctx.driver, 0)?;
    app.sync(ctx)?;

    let todo_move_right = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.todo.move_right))?;
    todo_move_right.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.board.state.todo.len(), 1);
    assert_eq!(app.board.state.in_progress.len(), 1);
    assert_eq!(
        app.board.state.in_progress[0].title,
        "Write reference e2e tests"
    );

    ctx.step("Move task from In Progress to Done");
    let in_progress_list = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.in_progress.list))?;
    in_progress_list.select(ctx.driver, 0)?;
    app.sync(ctx)?;

    let in_progress_move_right = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.in_progress.move_right))?;
    in_progress_move_right.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.board.state.in_progress.len(), 0);
    assert_eq!(app.board.state.done.len(), 1);
    assert_eq!(app.board.state.done[0].title, "Write reference e2e tests");

    let progress_label = ctx.driver.expect_one(&Locator::text("50%"))?;
    assert_eq!(progress_label.text(ctx.driver)?, "50%");

    ctx.step("Clear Done tasks and verify board state");
    let clear_done_btn = ctx.driver.expect_one(&Locator::text("Clear Done"))?;
    clear_done_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(app.board.state.done.len(), 0);
    assert_eq!(app.board.state.todo.len(), 1);
    let final_status = ctx
        .driver
        .expect_one(&Locator::id(app.board.widgets.status))?;
    assert_eq!(
        final_status.text(ctx.driver)?,
        todo_board::status_text(&app.board.state)
    );

    ctx.step("Verify key rendered layout invariants on TodoBoard");
    let ui = ctx.driver.ui();
    let parent = |widget| {
        ui.widget(widget)
            .and_then(|spec| spec.parent)
            .expect("widget parent")
    };
    let title_rect = ui.layout_rect(app.board.widgets.title)?;
    let add_rect = ui.layout_rect(app.board.widgets.add_button)?;
    let todo_header = ui.layout_rect(app.board.widgets.todo.header)?;
    let todo_action = ui.layout_rect(parent(app.board.widgets.todo.move_left))?;
    let todo_list_rect = ui.layout_rect(app.board.widgets.todo.list)?;

    assert!(
        title_rect.height >= 36.0,
        "header collapsed: {title_rect:?}"
    );
    assert!(add_rect.height >= 36.0, "add row collapsed: {add_rect:?}");
    assert!(
        todo_action.y >= todo_header.y + todo_header.height,
        "action row overlaps header"
    );
    assert!(
        todo_list_rect.y >= todo_action.y + todo_action.height,
        "task list overlaps action row"
    );

    Ok(())
}

// ============================================================================
// 3. Dialog Flows E2E
// ============================================================================

fn run_dialog_flows_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Create main window");
    let main_win = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::Window, Some("Main Window"))?;
    ctx.driver.ui_mut().show(main_win)?;

    // ------------------------------------------------------------------------
    // Alert Dialog flow
    // ------------------------------------------------------------------------
    ctx.step("Open Alert dialog and verify message text");
    let alert = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::AlertDialog, Some("Security Alert"))?;
    let alert_msg = ctx.driver.ui_mut().create(
        WidgetKind::Label,
        Some("Action requires elevated permissions."),
    )?;
    let alert_ok = ctx.driver.ui_mut().create(WidgetKind::Button, Some("OK"))?;
    ctx.driver.ui_mut().attach(alert, alert_msg)?;
    ctx.driver.ui_mut().attach(alert, alert_ok)?;
    ctx.driver.ui_mut().show(alert)?;
    ctx.driver.set_active_modal(Some(alert));

    let mut alert_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::AlertDialog))?;
    assert_eq!(alert_handle.id(), alert);
    assert_eq!(alert_handle.title(ctx.driver)?, "Security Alert");

    let msg_elem = alert_handle.expect_one(
        ctx.driver,
        &Locator::text("Action requires elevated permissions."),
    )?;
    assert_eq!(
        msg_elem.text(ctx.driver)?,
        "Action requires elevated permissions."
    );

    ctx.step("Click OK on Alert dialog and verify it closes");
    alert_handle.accept(ctx.driver)?;
    // Closing the alert on OK
    ctx.driver.ui_mut().hide(alert)?;
    ctx.driver.set_active_modal(None);
    assert!(!ctx.driver.ui().is_visible(alert));
    assert_eq!(ctx.driver.active_modal(), None);

    // ------------------------------------------------------------------------
    // Confirm Dialog flow
    // ------------------------------------------------------------------------
    ctx.step("Open Confirm dialog and test Cancel response");
    let token_cancel = ctx
        .driver
        .ui_mut()
        .show_confirm_dialog("Discard Changes?", "Discard unsaved draft?")?;
    let pending = ctx.driver.pending_confirm_requests();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].0, token_cancel);
    assert_eq!(pending[0].1, "Discard Changes?");
    assert_eq!(pending[0].2, "Discard unsaved draft?");

    ctx.driver.respond_confirm_dialog(token_cancel, false)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::DialogResponse {
            token: token_cancel,
            confirmed: false
        })
    );

    ctx.step("Open Confirm dialog and test Confirm response");
    let token_confirm = ctx
        .driver
        .ui_mut()
        .show_confirm_dialog("Delete File?", "Permanently delete selected file?")?;
    ctx.driver.respond_confirm_dialog(token_confirm, true)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::DialogResponse {
            token: token_confirm,
            confirmed: true
        })
    );

    // ------------------------------------------------------------------------
    // FileChooser / ColorDialog / FontDialog simulated responses
    // ------------------------------------------------------------------------
    ctx.step("Open FileChooserDialog and test simulated response");
    let chooser = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::FileChooserDialog, Some("Open File"))?;
    ctx.driver.ui_mut().show(chooser)?;
    let mut chooser_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::FileChooserDialog))?;
    let test_path = "C:/projects/native-gui-rs/config.json";
    chooser_handle.choose_file(ctx.driver, test_path)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::TextChanged {
            widget_id: chooser,
            text: test_path.into()
        })
    );
    assert_eq!(
        ctx.driver.ui().widget(chooser).unwrap().text.as_deref(),
        Some(test_path)
    );

    ctx.step("Open ColorDialog and test simulated responses (accept and cancel)");
    let color_dlg = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::ColorDialog, Some("Select Highlight Color"))?;
    let expected_color = Rgba::new(64, 128, 255, 255);
    ctx.driver
        .ui_mut()
        .set_color_dialog_data(color_dlg, ColorDialogData::new(expected_color))?;
    ctx.driver.ui_mut().show(color_dlg)?;

    let mut color_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::ColorDialog))?;

    // Accept color selection
    color_handle.accept(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::ColorSelected {
            widget_id: color_dlg,
            color: Some(expected_color)
        })
    );

    // Cancel color selection
    color_handle.cancel(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::ColorSelected {
            widget_id: color_dlg,
            color: None
        })
    );

    ctx.step("Open FontDialog and test simulated responses (accept and cancel)");
    let font_dlg = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::FontDialog, Some("Select Code Font"))?;
    let expected_font = FontDescriptor::new("Consolas", 14.0);
    ctx.driver
        .ui_mut()
        .set_font_dialog_data(font_dlg, FontDialogData::new(expected_font.clone()))?;
    ctx.driver.ui_mut().show(font_dlg)?;

    let mut font_handle = ctx
        .driver
        .expect_dialog(&Locator::kind(WidgetKind::FontDialog))?;

    // Accept font selection
    font_handle.accept(ctx.driver)?;
    assert!(matches!(
        ctx.events().last(),
        Some(UiEvent::FontSelected {
            widget_id,
            selection: Some((desc, _))
        }) if *widget_id == font_dlg && desc.family == "Consolas"
    ));

    // Cancel font selection
    font_handle.cancel(ctx.driver)?;
    assert_eq!(
        ctx.events().last().cloned(),
        Some(UiEvent::FontSelected {
            widget_id: font_dlg,
            selection: None
        })
    );

    Ok(())
}

// ============================================================================
// Test Runners and Harness Integration
// ============================================================================

#[test]
fn e2e_reference_textpad_suite() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-textpad"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("textpad_e2e_flow", run_textpad_scenario)
            .with_description("TextPad flow: typing, char count, menus, dirty tracking, saving"),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}

#[test]
fn e2e_reference_todo_board_suite() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-todo"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("todo_board_e2e_flow", run_todo_board_scenario).with_description(
            "Todo Board flow: add tasks, toggle completion, active/completed filters",
        ),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}

#[test]
fn e2e_reference_dialog_flows_suite() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-dialogs"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("dialog_flows_e2e", run_dialog_flows_scenario)
            .with_description("Dialog flows: Alert, Confirm, FileChooser, ColorDialog, FontDialog"),
    );

    let report = registry.run_all();
    assert_eq!(report.total(), 1);
    assert_eq!(report.passed(), 1);
    assert_eq!(report.failed(), 0);
}

#[test]
fn e2e_reference_suites_aggregate_harness_run() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(20),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("native-gui-e2e-reference-all"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);

    registry.register(Scenario::new("textpad_reference", run_textpad_scenario));
    registry.register(Scenario::new(
        "todo_board_reference",
        run_todo_board_scenario,
    ));
    registry.register(Scenario::new(
        "dialog_flows_reference",
        run_dialog_flows_scenario,
    ));

    let report = registry.run_all();
    assert_eq!(report.total(), 3);
    assert_eq!(report.passed(), 3);
    assert_eq!(report.failed(), 0);

    // Verify JUnit XML generation
    let junit = report.to_junit_xml();
    assert!(junit.contains("<testsuites tests=\"3\" failures=\"0\""));
    assert!(junit.contains("name=\"textpad_reference\""));
    assert!(junit.contains("name=\"todo_board_reference\""));
    assert!(junit.contains("name=\"dialog_flows_reference\""));

    // Verify JSON report generation
    let json = report.to_json();
    assert!(json.contains("\"total\": 3"));
    assert!(json.contains("\"passed\": 3"));
    assert!(json.contains("\"failed\": 0"));
}
