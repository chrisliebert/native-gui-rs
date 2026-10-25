//! Dogfood report #5: function-style file dialogs with filters, a suggested
//! name and a starting folder, answered headlessly on Mock.
#![cfg(feature = "mock")]

use std::path::PathBuf;

use native_gui::backend::mock::MockBackend;
use native_gui::prelude::*;
use native_gui::{FileChooserMode, FileDialog};

#[test]
fn show_file_dialog_records_the_request_and_answers_with_paths() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Jobs"))?;
    ui.show(window)?;

    let token = ui.show_file_dialog(
        FileDialog::save()
            .title("Save jobs")
            .filter("JSON", &["*.json"])
            .suggested_name("jobs.json")
            .folder("/tmp"),
    )?;
    let (recorded_token, request) = ui.backend().file_dialog_requests[0].clone();
    assert_eq!(recorded_token, token);
    assert_eq!(request.mode, FileChooserMode::SaveFile);
    assert_eq!(request.suggested_name.as_deref(), Some("jobs.json"));
    assert_eq!(request.filters[0].patterns, vec!["*.json".to_owned()]);

    ui.backend_mut()
        .inject_file_dialog_result(token, vec![PathBuf::from("/tmp/jobs.json")])?;
    assert_eq!(
        ui.poll_event()?,
        Some(UiEvent::FileDialogResponse {
            token,
            paths: vec![PathBuf::from("/tmp/jobs.json")],
        })
    );
    // Answered once: the token is no longer pending.
    assert!(ui
        .backend_mut()
        .inject_file_dialog_result(token, Vec::new())
        .is_err());
    Ok(())
}

#[test]
fn cancel_is_an_empty_path_list_and_tokens_are_distinct() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let first = ui.show_file_dialog(FileDialog::open())?;
    let second = ui.show_file_dialog(FileDialog::open_multiple().filter("Text", &["*.txt"]))?;
    assert_ne!(first, second);

    ui.backend_mut()
        .inject_file_dialog_result(first, Vec::new())?;
    assert_eq!(
        ui.poll_event()?,
        Some(UiEvent::FileDialogResponse {
            token: first,
            paths: Vec::new()
        })
    );
    // Single-selection dialogs refuse several paths; multi accepts them.
    let mut ui2 = Ui::new(MockBackend::default());
    let single = ui2.show_file_dialog(FileDialog::open())?;
    assert!(ui2
        .backend_mut()
        .inject_file_dialog_result(single, vec!["a".into(), "b".into()])
        .is_err());
    ui.backend_mut()
        .inject_file_dialog_result(second, vec!["a.txt".into(), "b.txt".into()])?;
    assert!(matches!(
        ui.poll_event()?,
        Some(UiEvent::FileDialogResponse { paths, .. }) if paths.len() == 2
    ));
    Ok(())
}

#[test]
fn invalid_requests_are_refused_before_reaching_the_backend() {
    let mut ui = Ui::new(MockBackend::default());
    assert!(ui
        .show_file_dialog(FileDialog::open().title("bad\0title"))
        .is_err());
    assert!(ui.backend().file_dialog_requests.is_empty());
}
