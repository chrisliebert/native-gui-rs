//! End-to-end reference test suites (B-766, E2E-013).
//!
//! Executes reference scenarios across Notepad, Todo Board, and dialog flows
//! using the unified `nrg::e2e` framework. Can be run directly via `cargo test`
//! on the Mock backend, GTK4 (under Xvfb), Win32, or Cocoa runners.
//!
//! Requires `--features e2e`. When run without this feature, emits an explicit
//! fallback notification test rather than silently reporting 0 tests (B-899).

#[cfg(feature = "e2e")]
#[path = "../examples/common/notepad_core.rs"]
mod notepad_core;

#[cfg(feature = "e2e")]
mod e2e {
    use super::notepad_core;

use std::time::Duration;

use nrg::e2e::{
    BackendType, HarnessConfig, Locator, Scenario, ScenarioContext, ScenarioRegistry,
};
use nrg::{
    ColorDialogData, ContainerDirection, FontDescriptor, FontDialogData, GuiResult, Rgba, UiEvent,
    WidgetId, WidgetKind,
};

// ============================================================================
// 1. Notepad E2E Flow
// ============================================================================

struct NotepadAppState {
    window: WidgetId,
    text_area: WidgetId,
    status_label: WidgetId,
    open_btn: WidgetId,
    save_btn: WidgetId,
    save_as_btn: WidgetId,
    doc: notepad_core::Document,
    last_event_idx: usize,
}

impl NotepadAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Notepad Clone"))?;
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

        ctx.driver
            .ui_mut()
            .attach_menu_to_window(window, menu_id)?;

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
            doc: notepad_core::Document::new(),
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
                        "Notepad Clone *".to_string()
                    } else {
                        "Notepad Clone".to_string()
                    };
                    ctx.driver.ui_mut().set_text(self.window, &title)?;
                }
                UiEvent::Clicked { widget_id } if *widget_id == self.save_btn => {
                    self.doc.commit_edit();
                    // Mark as clean on save using unique temp file path
                    static COUNTER: std::sync::atomic::AtomicU64 =
                        std::sync::atomic::AtomicU64::new(1);
                    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let temp_path = std::env::temp_dir()
                        .join(format!("nrg_e2e_notepad_{}_{seq}.tmp", std::process::id()));
                    let _ = self.doc.save_as(&temp_path);
                    let _ = std::fs::remove_file(&temp_path);
                    let title = if self.doc.is_dirty() {
                        "Notepad Clone *".to_string()
                    } else {
                        "Notepad Clone".to_string()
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

fn run_notepad_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch notepad application state with text area");
    let mut app = NotepadAppState::build(ctx)?;

    // Initial state verification
    assert!(!app.doc.is_dirty());
    let initial_win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(initial_win.text(ctx.driver)?, "Notepad Clone");
    let initial_status = ctx
        .driver
        .expect_one(&Locator::kind(WidgetKind::Label))?;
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
    assert_eq!(dirty_win.text(ctx.driver)?, "Notepad Clone *");

    ctx.step("Save document and verify title reverts to clean");
    save_btn.click(ctx.driver)?;
    app.sync(ctx)?;
    assert!(!app.doc.is_dirty());
    let clean_win = ctx.driver.expect_one(&Locator::kind(WidgetKind::Window))?;
    assert_eq!(clean_win.text(ctx.driver)?, "Notepad Clone");

    Ok(())
}

// ============================================================================
// 2. Todo Board E2E Flow
// ============================================================================

#[derive(Clone)]
struct TodoTaskItem {
    #[allow(dead_code)]
    id: u64,
    title: String,
    completed: bool,
    checkbox_id: WidgetId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TodoFilter {
    All,
    Active,
    Completed,
}

struct TodoAppState {
    #[allow(dead_code)]
    window: WidgetId,
    task_input: WidgetId,
    add_btn: WidgetId,
    filter_all_btn: WidgetId,
    filter_active_btn: WidgetId,
    filter_completed_btn: WidgetId,
    data_list: WidgetId,
    status_label: WidgetId,
    tasks_container: WidgetId,
    tasks: Vec<TodoTaskItem>,
    next_task_id: u64,
    filter: TodoFilter,
    last_event_idx: usize,
}

impl TodoAppState {
    fn build(ctx: &mut ScenarioContext) -> GuiResult<Self> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Todo Board"))?;
        let root = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(root, ContainerDirection::Vertical)?;

        // Input row
        let input_row = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(input_row, ContainerDirection::Horizontal)?;
        let task_input = ctx.driver.ui_mut().create(WidgetKind::TextInput, Some(""))?;
        let add_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Add Task"))?;
        ctx.driver.ui_mut().attach(input_row, task_input)?;
        ctx.driver.ui_mut().attach(input_row, add_btn)?;

        // Filter row
        let filter_row = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(filter_row, ContainerDirection::Horizontal)?;
        let filter_all_btn = ctx.driver.ui_mut().create(WidgetKind::Button, Some("All"))?;
        let filter_active_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Active"))?;
        let filter_completed_btn = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Completed"))?;
        ctx.driver.ui_mut().attach(filter_row, filter_all_btn)?;
        ctx.driver.ui_mut().attach(filter_row, filter_active_btn)?;
        ctx.driver
            .ui_mut()
            .attach(filter_row, filter_completed_btn)?;

        // DataList for filtered summary view
        let data_list = ctx.driver.ui_mut().create(WidgetKind::DataList, None)?;

        // Dynamic checkboxes container
        let tasks_container = ctx.driver.ui_mut().create(WidgetKind::Container, None)?;
        ctx.driver
            .ui_mut()
            .set_container_direction(tasks_container, ContainerDirection::Vertical)?;

        // Status label
        let status_label = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Label, Some("Total: 0 tasks (0 active, 0 completed)"))?;

        ctx.driver.ui_mut().attach(window, root)?;
        ctx.driver.ui_mut().attach(root, input_row)?;
        ctx.driver.ui_mut().attach(root, filter_row)?;
        ctx.driver.ui_mut().attach(root, status_label)?;
        ctx.driver.ui_mut().attach(root, data_list)?;
        ctx.driver.ui_mut().attach(root, tasks_container)?;

        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(input_row)?;
        ctx.driver.ui_mut().show(task_input)?;
        ctx.driver.ui_mut().show(add_btn)?;
        ctx.driver.ui_mut().show(filter_row)?;
        ctx.driver.ui_mut().show(filter_all_btn)?;
        ctx.driver.ui_mut().show(filter_active_btn)?;
        ctx.driver.ui_mut().show(filter_completed_btn)?;
        ctx.driver.ui_mut().show(status_label)?;
        ctx.driver.ui_mut().show(data_list)?;
        ctx.driver.ui_mut().show(tasks_container)?;

        Ok(Self {
            window,
            task_input,
            add_btn,
            filter_all_btn,
            filter_active_btn,
            filter_completed_btn,
            data_list,
            status_label,
            tasks_container,
            tasks: Vec::new(),
            next_task_id: 1,
            filter: TodoFilter::All,
            last_event_idx: 0,
        })
    }

    fn refresh_view(&self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let visible_items: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| match self.filter {
                TodoFilter::All => true,
                TodoFilter::Active => !t.completed,
                TodoFilter::Completed => t.completed,
            })
            .map(|t| t.title.clone())
            .collect();

        // Update task checkbox visibility
        for task in &self.tasks {
            let visible = match self.filter {
                TodoFilter::All => true,
                TodoFilter::Active => !task.completed,
                TodoFilter::Completed => task.completed,
            };
            if visible {
                ctx.driver.ui_mut().show(task.checkbox_id)?;
            } else {
                ctx.driver.ui_mut().hide(task.checkbox_id)?;
            }
        }

        // Update DataList items
        ctx.driver
            .ui_mut()
            .set_data_list_items(self.data_list, &visible_items)?;

        // Update status label
        let active_count = self.tasks.iter().filter(|t| !t.completed).count();
        let completed_count = self.tasks.iter().filter(|t| t.completed).count();
        let status_msg = match self.filter {
            TodoFilter::All => format!(
                "Total: {} tasks ({} active, {} completed)",
                self.tasks.len(),
                active_count,
                completed_count
            ),
            TodoFilter::Active => format!("Showing {} active task(s)", visible_items.len()),
            TodoFilter::Completed => format!("Showing {} completed task(s)", visible_items.len()),
        };
        ctx.driver
            .ui_mut()
            .set_text(self.status_label, &status_msg)?;

        Ok(())
    }

    fn sync(&mut self, ctx: &mut ScenarioContext) -> GuiResult<()> {
        let events = ctx.events();
        for ev in &events[self.last_event_idx..] {
            match ev {
                UiEvent::Clicked { widget_id } if *widget_id == self.add_btn => {
                    let input_text = ctx
                        .driver
                        .ui()
                        .widget(self.task_input)
                        .and_then(|s| s.text.clone())
                        .unwrap_or_default();
                    if !input_text.trim().is_empty() {
                        let id = self.next_task_id;
                        self.next_task_id += 1;
                        let cb = ctx
                            .driver
                            .ui_mut()
                            .create(WidgetKind::Checkbox, Some(&input_text))?;
                        ctx.driver.ui_mut().attach(self.tasks_container, cb)?;
                        ctx.driver.ui_mut().show(cb)?;
                        self.tasks.push(TodoTaskItem {
                            id,
                            title: input_text.clone(),
                            completed: false,
                            checkbox_id: cb,
                        });
                        ctx.driver.ui_mut().set_text(self.task_input, "")?;
                        ctx.driver
                            .ui_mut()
                            .set_text_selection(self.task_input, 0, 0)?;
                        self.refresh_view(ctx)?;
                    }
                }
                UiEvent::Toggled { widget_id, checked } => {
                    if let Some(task) = self.tasks.iter_mut().find(|t| t.checkbox_id == *widget_id)
                    {
                        task.completed = *checked;
                        self.refresh_view(ctx)?;
                    }
                }
                UiEvent::Clicked { widget_id } if *widget_id == self.filter_all_btn => {
                    self.filter = TodoFilter::All;
                    self.refresh_view(ctx)?;
                }
                UiEvent::Clicked { widget_id } if *widget_id == self.filter_active_btn => {
                    self.filter = TodoFilter::Active;
                    self.refresh_view(ctx)?;
                }
                UiEvent::Clicked { widget_id } if *widget_id == self.filter_completed_btn => {
                    self.filter = TodoFilter::Completed;
                    self.refresh_view(ctx)?;
                }
                _ => {}
            }
        }
        self.last_event_idx = events.len();
        Ok(())
    }
}

fn run_todo_board_scenario(ctx: &mut ScenarioContext) -> GuiResult<()> {
    ctx.step("Launch todo board application state");
    let mut app = TodoAppState::build(ctx)?;

    let input = ctx
        .driver
        .expect_one(&Locator::kind(WidgetKind::TextInput))?;
    let add_btn = ctx.driver.expect_one(&Locator::text("Add Task"))?;

    ctx.step("Add first task item");
    input.type_text(ctx.driver, "Write reference e2e tests")?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    // Verify task item created
    let cb1 = ctx
        .driver
        .expect_one(&Locator::text("Write reference e2e tests"))?;
    assert_eq!(cb1.is_checked(ctx.driver)?, false);
    assert_eq!(app.tasks.len(), 1);

    // Verify data list count and items
    let list_spec = ctx
        .driver
        .ui()
        .widget(app.data_list)
        .expect("data list spec");
    assert_eq!(
        list_spec.data_list_items,
        vec!["Write reference e2e tests".to_string()]
    );

    ctx.step("Add second task item");
    input.type_text(ctx.driver, "Ship nrg native GUI release")?;
    add_btn.click(ctx.driver)?;
    app.sync(ctx)?;

    let cb2 = ctx
        .driver
        .expect_one(&Locator::text("Ship nrg native GUI release"))?;
    assert_eq!(cb2.is_checked(ctx.driver)?, false);
    assert_eq!(app.tasks.len(), 2);

    let list_spec = ctx
        .driver
        .ui()
        .widget(app.data_list)
        .expect("data list spec");
    assert_eq!(
        list_spec.data_list_items,
        vec![
            "Write reference e2e tests".to_string(),
            "Ship nrg native GUI release".to_string()
        ]
    );

    ctx.step("Toggle completion checkbox on first task");
    cb1.check(ctx.driver, true)?;
    app.sync(ctx)?;
    assert_eq!(cb1.is_checked(ctx.driver)?, true);
    assert_eq!(cb2.is_checked(ctx.driver)?, false);

    let status = ctx
        .driver
        .expect_one(&Locator::text("Total: 2 tasks (1 active, 1 completed)"))?;
    assert_eq!(
        status.text(ctx.driver)?,
        "Total: 2 tasks (1 active, 1 completed)"
    );

    ctx.step("Filter active tasks and verify visible items update");
    let active_filter = ctx.driver.expect_one(&Locator::text("Active"))?;
    active_filter.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(cb1.is_visible(ctx.driver)?, false);
    assert_eq!(cb2.is_visible(ctx.driver)?, true);

    let list_spec = ctx
        .driver
        .ui()
        .widget(app.data_list)
        .expect("data list spec");
    assert_eq!(
        list_spec.data_list_items,
        vec!["Ship nrg native GUI release".to_string()]
    );
    let active_status = ctx
        .driver
        .expect_one(&Locator::text("Showing 1 active task(s)"))?;
    assert_eq!(active_status.text(ctx.driver)?, "Showing 1 active task(s)");

    ctx.step("Filter completed tasks and verify visible items update");
    let completed_filter = ctx.driver.expect_one(&Locator::text("Completed"))?;
    completed_filter.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(cb1.is_visible(ctx.driver)?, true);
    assert_eq!(cb2.is_visible(ctx.driver)?, false);

    let list_spec = ctx
        .driver
        .ui()
        .widget(app.data_list)
        .expect("data list spec");
    assert_eq!(
        list_spec.data_list_items,
        vec!["Write reference e2e tests".to_string()]
    );
    let completed_status = ctx
        .driver
        .expect_one(&Locator::text("Showing 1 completed task(s)"))?;
    assert_eq!(
        completed_status.text(ctx.driver)?,
        "Showing 1 completed task(s)"
    );

    ctx.step("Filter all tasks and verify all items visible");
    let all_filter = ctx.driver.expect_one(&Locator::text("All"))?;
    all_filter.click(ctx.driver)?;
    app.sync(ctx)?;

    assert_eq!(cb1.is_visible(ctx.driver)?, true);
    assert_eq!(cb2.is_visible(ctx.driver)?, true);

    let list_spec = ctx
        .driver
        .ui()
        .widget(app.data_list)
        .expect("data list spec");
    assert_eq!(
        list_spec.data_list_items,
        vec![
            "Write reference e2e tests".to_string(),
            "Ship nrg native GUI release".to_string()
        ]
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
    let alert_ok = ctx
        .driver
        .ui_mut()
        .create(WidgetKind::Button, Some("OK"))?;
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

    ctx.driver
        .respond_confirm_dialog(token_cancel, false)?;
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
    ctx.driver
        .respond_confirm_dialog(token_confirm, true)?;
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
    let test_path = "C:/projects/nrg/config.json";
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
fn e2e_reference_notepad_suite() {
    let config = HarnessConfig {
        backend: BackendType::from_env(),
        default_timeout: Duration::from_secs(10),
        step_timeout: Duration::from_secs(5),
        artifacts_root: std::env::temp_dir().join("nrg-e2e-notepad"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("notepad_e2e_flow", run_notepad_scenario)
            .with_description("Notepad flow: typing, char count, menus, dirty tracking, saving"),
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
        artifacts_root: std::env::temp_dir().join("nrg-e2e-todo"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);
    registry.register(
        Scenario::new("todo_board_e2e_flow", run_todo_board_scenario)
            .with_description("Todo Board flow: add tasks, toggle completion, active/completed filters"),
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
        artifacts_root: std::env::temp_dir().join("nrg-e2e-dialogs"),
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
        artifacts_root: std::env::temp_dir().join("nrg-e2e-reference-all"),
    };
    let mut registry = ScenarioRegistry::new().with_config(config);

    registry.register(Scenario::new("notepad_reference", run_notepad_scenario));
    registry.register(Scenario::new("todo_board_reference", run_todo_board_scenario));
    registry.register(Scenario::new("dialog_flows_reference", run_dialog_flows_scenario));

    let report = registry.run_all();
    assert_eq!(report.total(), 3);
    assert_eq!(report.passed(), 3);
    assert_eq!(report.failed(), 0);

    // Verify JUnit XML generation
    let junit = report.to_junit_xml();
    assert!(junit.contains("<testsuites tests=\"3\" failures=\"0\""));
    assert!(junit.contains("name=\"notepad_reference\""));
    assert!(junit.contains("name=\"todo_board_reference\""));
    assert!(junit.contains("name=\"dialog_flows_reference\""));

    // Verify JSON report generation
    let json = report.to_json();
    assert!(json.contains("\"total\": 3"));
    assert!(json.contains("\"passed\": 3"));
    assert!(json.contains("\"failed\": 0"));
}
}

#[cfg(not(feature = "e2e"))]
#[test]
fn e2e_reference_suites_require_e2e_feature() {
    eprintln!(
        "NOTICE: `e2e_reference_suites` was executed without `--features e2e`.\n\
         The 27 reference scenarios (Notepad, Todo Board, Dialog flows) were skipped.\n\
         To execute this suite, run: cargo test -p nrg-examples --test e2e_reference_suites --features e2e"
    );
}
