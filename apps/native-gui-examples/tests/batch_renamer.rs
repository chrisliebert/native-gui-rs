#[path = "../examples/common/batch_renamer/mod.rs"]
mod batch_renamer;

use batch_renamer::shell::RenamerApp;
#[cfg(unix)]
use batch_renamer::EntryKind;
use batch_renamer::{
    preview, preview_targets, scan, scan_with_cancel, validate_name, Numbering, Rules, APPLY_GATE,
    MAX_ENTRIES,
};
use native_gui::app::{App, AppFlow};
use native_gui::backend::mock::MockBackend;
use native_gui::{FileChooserMode, Ui, UiEvent, WidgetId};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    files: Vec<PathBuf>,
    directories: Vec<PathBuf>,
}

impl Fixture {
    fn new() -> Self {
        let base = fs::canonicalize(std::env::temp_dir()).expect("fixture base");
        let root = loop {
            let name = format!(
                "native-gui-b714-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = base.join(name);
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create private fixture: {error}"),
            }
        };
        Self {
            root,
            files: Vec::new(),
            directories: Vec::new(),
        }
    }

    fn file(&mut self, name: &str, contents: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("owned file");
        self.files.push(path.clone());
        file.write_all(contents).expect("fixture contents");
        path
    }

    fn directory(&mut self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir(&path).expect("owned directory");
        self.directories.push(path.clone());
        path
    }

    #[cfg(unix)]
    fn symlink(&mut self, name: &str, target: &Path) {
        let path = self.root.join(name);
        std::os::unix::fs::symlink(target, &path).expect("owned symlink");
        self.files.push(path);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Only explicitly owned entries; never recursively delete a directory.
        for file in &self.files {
            fs::remove_file(file).expect("remove exact owned file/symlink");
        }
        for directory in self.directories.iter().rev() {
            fs::remove_dir(directory).expect("remove exact empty owned directory");
        }
        fs::remove_dir(&self.root).expect("remove exact empty fixture root");
    }
}

fn mappings(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(a, b)| ((*a).into(), (*b).into()))
        .collect()
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|name| (*name).into()).collect()
}

#[test]
fn rules_operate_on_stem_and_preserve_extension() {
    let rules = Rules {
        prefix: "2026_field_".into(),
        suffix: "_v2".into(),
        replacement: None,
        numbering: Some(Numbering { start: 1, width: 3 }),
    };
    // DSC_1040.JPG + prefix/number/suffix -> 2026_field_DSC_1040002_v2.JPG (index 1 is second item)
    assert_eq!(
        rules.destination("DSC_1040.JPG", 1).unwrap(),
        "2026_field_DSC_1040002_v2.JPG"
    );

    // .bashrc (dotfile: no extension)
    let dotfile_rules = Rules {
        prefix: "backup_".into(),
        suffix: "_old".into(),
        replacement: None,
        numbering: Some(Numbering { start: 1, width: 2 }),
    };
    assert_eq!(
        dotfile_rules.destination(".bashrc", 0).unwrap(),
        "backup_.bashrc01_old"
    );

    // noext (no dot: no extension)
    let noext_rules = Rules {
        prefix: "bin_".into(),
        suffix: "_v1".into(),
        replacement: None,
        numbering: None,
    };
    assert_eq!(noext_rules.destination("noext", 0).unwrap(), "bin_noext_v1");

    // archive.tar.gz (compound double extension preserved)
    let tar_rules = Rules {
        prefix: "backup_".into(),
        suffix: "_2026".into(),
        replacement: None,
        numbering: Some(Numbering { start: 5, width: 3 }),
    };
    assert_eq!(
        tar_rules.destination("archive.tar.gz", 0).unwrap(),
        "backup_archive005_2026.tar.gz"
    );

    // Replacement matches text in extension: replacement touches stem only, preserving extension
    let ext_match_rules = Rules {
        prefix: "pre-".into(),
        suffix: "-end".into(),
        replacement: Some((".txt".into(), ".dat".into())),
        numbering: Some(Numbering { start: 8, width: 3 }),
    };
    assert_eq!(
        ext_match_rules.destination("a.txt", 1).unwrap(),
        "pre-a009-end.txt"
    );

    // Replacement matches text in stem: DSC_4821_RAW.cr2 -> 2026_field_DSC_4821001.cr2
    let sample_rules = Rules {
        prefix: "2026_field_".into(),
        suffix: "".into(),
        replacement: Some(("_RAW".into(), "".into())),
        numbering: Some(Numbering { start: 1, width: 3 }),
    };
    assert_eq!(
        sample_rules.destination("DSC_4821_RAW.cr2", 0).unwrap(),
        "2026_field_DSC_4821001.cr2"
    );

    // Dot replacement in stem only (preserves extension)
    assert_eq!(
        Rules {
            replacement: Some((".".into(), "_".into())),
            ..Rules::default()
        }
        .destination("a.b.txt", 0)
        .unwrap(),
        "a_b.txt"
    );

    // Validation: nonempty search text required
    assert!(Rules {
        replacement: Some(("".into(), "x".into())),
        ..Rules::default()
    }
    .destination("a", 0)
    .unwrap_err()
    .to_string()
    .contains("nonempty"));

    // Validation: numbering overflow check
    assert!(Rules {
        numbering: Some(Numbering {
            start: u64::MAX,
            width: 0
        }),
        ..Rules::default()
    }
    .destination("a", 1)
    .unwrap_err()
    .to_string()
    .contains("overflow"));

    // Validation: number width check
    assert!(Rules {
        numbering: Some(Numbering {
            start: 0,
            width: 21
        }),
        ..Rules::default()
    }
    .destination("a", 0)
    .unwrap_err()
    .to_string()
    .contains("width"));
}

#[test]
fn preview_warns_when_destination_changes_or_drops_extension() {
    let mut fixture = Fixture::new();
    fixture.file("a.txt", b"alpha");
    fixture.file("b.jpg", b"beta");
    let snapshot = scan(&fixture.root).unwrap();

    // Destination drops extension
    let targets_drop = vec![("a.txt".into(), "a_noext".into())];
    let plan_drop = preview_targets(snapshot.clone(), &targets_drop).unwrap();
    assert!(!plan_drop.has_conflicts());
    assert!(plan_drop.has_warnings());
    assert!(plan_drop.operations[0].warnings[0].contains("drops file extension"));

    // Destination changes extension
    let targets_change = vec![("b.jpg".into(), "b.png".into())];
    let plan_change = preview_targets(snapshot, &targets_change).unwrap();
    assert!(!plan_change.has_conflicts());
    assert!(plan_change.has_warnings());
    assert!(plan_change.operations[0].warnings[0].contains("changes file extension"));
}

#[test]
fn portable_names_reject_reserved_invalid_and_unsupported_unicode() {
    for name in [
        "",
        ".",
        "..",
        "CON",
        "con.txt",
        "PRN.log",
        "AUX",
        "NUL",
        "COM1.dat",
        "lpt9",
        "con .txt",
        "CONIN$",
        "CONOUT$.log",
        "a/b",
        "a\\b",
        "a:b",
        "a<b",
        "a>b",
        "a\"b",
        "a|b",
        "a?b",
        "a*b",
        "a\0b",
        "a\nb",
        "a\u{7f}b",
        "trailing.",
        "trailing ",
        "caf\u{e9}.txt",
    ] {
        assert!(validate_name(name).is_err(), "{name:?}");
    }
    assert!(validate_name(&"x".repeat(256)).is_err());
    for name in [
        "a.txt",
        "COM0",
        "COM10",
        "lpt0",
        "console.txt",
        ".hidden",
        "two words.txt",
    ] {
        validate_name(name).unwrap();
    }
    validate_name(&"x".repeat(255)).unwrap();
}

#[test]
fn swaps_cycles_and_case_only_pass_preflight_without_mutation() {
    let mut fixture = Fixture::new();
    for name in ["a", "b", "c"] {
        fixture.file(name, name.as_bytes());
    }
    for map in [
        mappings(&[("a", "b"), ("b", "a")]),
        mappings(&[("a", "b"), ("b", "c"), ("c", "a")]),
        mappings(&[("a", "A")]),
        mappings(&[("a", "a")]),
    ] {
        let plan = preview_targets(scan(&fixture.root).unwrap(), &map).unwrap();
        assert!(!plan.has_conflicts(), "{:?}", plan.operations);
        plan.request_apply().unwrap();
        for name in ["a", "b", "c"] {
            assert_eq!(fs::read(fixture.root.join(name)).unwrap(), name.as_bytes());
        }
        assert_eq!(scan(&fixture.root).unwrap().entries.len(), 3);
    }
}

#[test]
fn detects_duplicate_targets_existing_destinations_and_not_vacated_sources() {
    let mut fixture = Fixture::new();
    fixture.file("a", b"alpha");
    fixture.file("b", b"beta");
    fixture.file("unrelated", b"untouched");
    fixture.directory("folder");
    for map in [
        mappings(&[("a", "target"), ("b", "TARGET")]),
        mappings(&[("a", "UNRELATED")]),
        mappings(&[("a", "FOLDER")]),
        mappings(&[("a", "b"), ("b", "b")]),
    ] {
        let plan = preview_targets(scan(&fixture.root).unwrap(), &map).unwrap();
        assert!(plan.has_conflicts());
        assert!(plan.request_apply().is_err());
    }
    assert_eq!(
        fs::read(fixture.root.join("unrelated")).unwrap(),
        b"untouched"
    );
    assert_eq!(fs::read(fixture.root.join("a")).unwrap(), b"alpha");
    assert_eq!(fs::read(fixture.root.join("b")).unwrap(), b"beta");
}

#[test]
fn missing_non_file_invalid_and_duplicate_selections_are_actionable() {
    let mut fixture = Fixture::new();
    fixture.file("a", b"alpha");
    fixture.directory("folder");
    let plan = preview_targets(
        scan(&fixture.root).unwrap(),
        &mappings(&[("missing", "new"), ("folder", "other"), ("a", "NUL.txt")]),
    )
    .unwrap();
    assert!(plan.operations[0].conflicts[0].contains("missing"));
    assert!(plan.operations[1].conflicts[0].contains("regular file"));
    assert!(plan.operations[2].conflicts[0].contains("Invalid portable"));
    assert!(preview_targets(
        scan(&fixture.root).unwrap(),
        &mappings(&[("a", "x"), ("a", "y"),])
    )
    .unwrap_err()
    .to_string()
    .contains("more than once"));
    assert!(preview_targets(scan(&fixture.root).unwrap(), &mappings(&[("../a", "x"),])).is_err());
    assert!(preview_targets(scan(&fixture.root).unwrap(), &[]).is_err());
}

#[test]
fn rules_preview_reports_invalid_destination_without_losing_original_path() {
    let mut fixture = Fixture::new();
    fixture.file("a", b"alpha");
    let plan = preview(
        scan(&fixture.root).unwrap(),
        &names(&["a"]),
        &Rules {
            prefix: "../".into(),
            ..Rules::default()
        },
    )
    .unwrap();
    assert_eq!(plan.operations[0].source, "a");
    assert_eq!(plan.operations[0].destination, "../a");
    assert!(plan.has_conflicts());
}

#[test]
fn observable_external_changes_require_rescan_and_apply_always_fails_closed() {
    let mut fixture = Fixture::new();
    let source = fixture.file("a", b"a");
    let plan = preview(
        scan(&fixture.root).unwrap(),
        &names(&["a"]),
        &Rules {
            prefix: "new-".into(),
            ..Rules::default()
        },
    )
    .unwrap();
    plan.recheck_advisory().unwrap();
    fs::remove_file(&source).unwrap();
    {
        let mut replacement = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&source)
            .unwrap();
        replacement
            .write_all(b"replacement has different length")
            .unwrap();
    }
    assert!(plan
        .recheck_advisory()
        .unwrap_err()
        .to_string()
        .contains("changed"));
    assert!(plan.request_apply().is_err());
    let fresh = preview(
        scan(&fixture.root).unwrap(),
        &names(&["a"]),
        &Rules::default(),
    )
    .unwrap();
    fixture.file("external", b"new destination");
    assert!(fresh.recheck_advisory().is_err());
    assert!(fresh.request_apply().is_err());
    assert_eq!(
        fs::read(source).unwrap(),
        b"replacement has different length"
    );
}

#[test]
fn cancellation_at_each_preview_entry_boundary_leaves_no_artifacts() {
    let mut fixture = Fixture::new();
    for name in ["a", "b", "c"] {
        fixture.file(name, name.as_bytes());
    }
    for boundary in 0..=3 {
        let mut checks = 0;
        let error = scan_with_cancel(&fixture.root, || {
            let cancel = checks == boundary;
            checks += 1;
            cancel
        })
        .unwrap_err();
        assert!(error.to_string().contains("cancelled"));
        assert_eq!(scan(&fixture.root).unwrap().entries.len(), 3);
    }
}

#[test]
fn directory_and_io_errors_are_explicit_and_bounded() {
    let mut fixture = Fixture::new();
    let file = fixture.file("a", b"a");
    assert!(scan(Path::new("relative"))
        .unwrap_err()
        .to_string()
        .contains("absolute"));
    assert!(scan(&file)
        .unwrap_err()
        .to_string()
        .contains("non-directory"));
    assert!(scan(&fixture.root.join("missing"))
        .unwrap_err()
        .to_string()
        .contains("Inspect"));
    let too_many = vec![("a".to_owned(), "b".to_owned()); MAX_ENTRIES + 1];
    assert!(preview_targets(scan(&fixture.root).unwrap(), &too_many)
        .unwrap_err()
        .to_string()
        .contains("limit"));
}

#[test]
fn real_directory_entry_limit_accepts_exact_budget_and_refuses_overflow() {
    let mut fixture = Fixture::new();
    for index in 0..MAX_ENTRIES {
        fixture.file(&format!("file-{index:04}"), b"");
    }
    assert_eq!(scan(&fixture.root).unwrap().entries.len(), MAX_ENTRIES);
    fixture.file("over-budget", b"");
    assert!(scan(&fixture.root)
        .unwrap_err()
        .to_string()
        .contains("limit"));
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root));
    app.build(&mut ui).unwrap();
    assert!(app.directory.is_none());
    assert!(app.plan.is_none());
    assert!(ui_text(&ui, app.controls.unwrap().status).contains("limit"));
}

#[test]
fn equal_metadata_replacement_is_not_identity_evidence_and_still_cannot_apply() {
    let mut fixture = Fixture::new();
    let path = fixture.file("a", b"original");
    let plan = preview(
        scan(&fixture.root).unwrap(),
        &names(&["a"]),
        &Rules::default(),
    )
    .unwrap();
    let modified = plan.snapshot.entries[0].modified;
    // Keep the handle open across remove + replacement to prevent immediate
    // inode reuse, then drop it before reading back on desktop OSes
    // (`std::fs::File` does not implement `Drop` on wasm32).
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    let original_handle = fs::File::open(&path).unwrap();
    fs::remove_file(&path).unwrap();
    {
        let mut replacement = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .unwrap();
        replacement.write_all(b"replaced").unwrap();
        replacement
            .set_times(std::fs::FileTimes::new().set_modified(modified))
            .unwrap();
    }
    // Same length and mtime are insufficient proof of the original object.
    plan.recheck_advisory().unwrap();
    assert!(plan
        .request_apply()
        .unwrap_err()
        .to_string()
        .contains("identity changed"));
    #[cfg(not(target_arch = "wasm32"))]
    drop(original_handle);
    assert_eq!(fs::read(path).unwrap(), b"replaced");
}

#[cfg(unix)]
#[test]
fn symlink_sources_destinations_and_directory_components_are_refused() {
    let mut fixture = Fixture::new();
    let mut target = Fixture::new();
    let target_file = target.file("outside", b"outside remains untouched");
    fixture.file("a", b"a");
    fixture.symlink("link", &target_file);
    fixture.symlink("dangling", &target.root.join("missing"));
    fixture.symlink("alias", &target.root);
    let snapshot = scan(&fixture.root).unwrap();
    assert_eq!(
        snapshot
            .entries
            .iter()
            .find(|entry| entry.name == "link")
            .unwrap()
            .kind,
        EntryKind::Symlink
    );
    for map in [
        mappings(&[("link", "new")]),
        mappings(&[("a", "link")]),
        mappings(&[("a", "DANGLING")]),
    ] {
        assert!(preview_targets(snapshot.clone(), &map)
            .unwrap()
            .has_conflicts());
    }
    assert!(scan(&fixture.root.join("alias"))
        .unwrap_err()
        .to_string()
        .contains("symlink"));
    assert_eq!(fs::read(target_file).unwrap(), b"outside remains untouched");
}

#[cfg(unix)]
#[test]
fn case_distinct_sources_are_rejected_on_case_sensitive_host() {
    let mut fixture = Fixture::new();
    fixture.file("a", b"a");
    // Only this explicitly case-sensitive fixture can represent both entries.
    if fixture.root.join("A").exists() {
        return;
    }
    fixture.file("A", b"A");
    let plan = preview_targets(scan(&fixture.root).unwrap(), &mappings(&[("a", "new")])).unwrap();
    assert!(plan.operations[0]
        .conflicts
        .iter()
        .any(|issue| issue.contains("source ambiguity")));
}

fn clicked(id: WidgetId) -> UiEvent {
    UiEvent::Clicked { widget_id: id }
}

fn ui_text(ui: &Ui<MockBackend>, id: WidgetId) -> String {
    ui.widget(id).unwrap().text.clone().unwrap_or_default()
}

#[test]
fn mock_shell_folder_rules_preview_staleness_and_blocked_apply() {
    let mut fixture = Fixture::new();
    fixture.file("a.txt", b"alpha");
    fixture.file("b.txt", b"beta");
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::default();
    let window = app.build(&mut ui).unwrap();
    ui.show(window).unwrap();
    let ids = app.controls.unwrap();
    assert_eq!(
        ui.widget(ids.folder).unwrap().file_chooser_mode,
        FileChooserMode::PickFolder
    );
    assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
    assert_eq!(
        ui.widget(ids.prefix).unwrap().accessibility.name.as_deref(),
        Some("Prefix")
    );
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.folder,
            selected: Some(fixture.root.to_str().unwrap().into()),
            index: None,
        },
    )
    .unwrap();
    assert_eq!(ui_text(&ui, ids.selection), "a.txt\nb.txt");
    app.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.prefix,
            text: "new-".into(),
        },
    )
    .unwrap();
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    assert_eq!(
        app.plan.as_ref().unwrap().operations[0].destination,
        "new-a.txt"
    );
    assert_eq!(ui.widget(ids.rows).unwrap().data_list_items.len(), 2);
    app.update(&mut ui, clicked(ids.apply)).unwrap();
    assert_eq!(
        ui_text(&ui, ids.status),
        "Read-only preview mode; no files changed"
    );
    assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
    app.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.suffix,
            text: "-v2".into(),
        },
    )
    .unwrap();
    assert!(app.plan.is_none());
    assert!(ui.widget(ids.rows).unwrap().data_list_items.is_empty());
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    app.update(&mut ui, clicked(ids.clear)).unwrap();
    assert!(app.plan.is_none());
    assert_eq!(fs::read(fixture.root.join("a.txt")).unwrap(), b"alpha");
    assert_eq!(fs::read(fixture.root.join("b.txt")).unwrap(), b"beta");
    assert_eq!(
        app.update(&mut ui, UiEvent::WindowClosed { widget_id: window })
            .unwrap(),
        AppFlow::Exit
    );
}

#[test]
fn mock_shell_errors_clear_old_preview_and_picker_cancel_preserves_directory() {
    let mut fixture = Fixture::new();
    fixture.file("a", b"a");
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::default();
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    assert!(ui_text(&ui, ids.status).contains("Choose"));
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.folder,
            selected: Some(fixture.root.to_str().unwrap().into()),
            index: None,
        },
    )
    .unwrap();
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.folder,
            selected: None,
            index: None,
        },
    )
    .unwrap();
    assert_eq!(app.directory.as_ref(), Some(&fixture.root));
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    assert!(app.plan.is_some());
    app.update(&mut ui, clicked(ids.recheck)).unwrap();
    assert!(ui_text(&ui, ids.status).contains("Apply will verify identity again"));
    fixture.file("external", b"external");
    app.update(&mut ui, clicked(ids.recheck)).unwrap();
    assert!(app.plan.is_none());
    assert!(ui_text(&ui, ids.status).contains("changed"));
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    assert!(app.plan.is_some());
    app.update(
        &mut ui,
        UiEvent::TextChanged {
            widget_id: ids.number,
            text: "-1".into(),
        },
    )
    .unwrap();
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    assert!(app.plan.is_none());
    assert!(ui_text(&ui, ids.status).contains("unsigned"));
    assert!(ui.widget(ids.rows).unwrap().data_list_items.is_empty());
    app.update(
        &mut ui,
        UiEvent::SelectionChanged {
            widget_id: ids.folder,
            selected: Some(fixture.root.join("missing").to_str().unwrap().into()),
            index: None,
        },
    )
    .unwrap();
    assert!(app.directory.is_none());
    assert!(ui_text(&ui, ids.status).contains("Inspect"));
    assert!(ui_text(&ui, ids.selection).is_empty());
}

#[test]
fn startup_without_fixture_projects_no_directory_selection_or_preview() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(None);
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();
    assert!(app.directory.is_none());
    assert!(app.plan.is_none());
    assert!(ui_text(&ui, ids.selection).is_empty());
    assert!(ui_text(&ui, ids.prefix).is_empty());
    assert!(ui.widget(ids.rows).unwrap().data_list_items.is_empty());
    assert_eq!(ui_text(&ui, ids.status), APPLY_GATE);
    assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
}

#[test]
fn startup_fixture_projects_sorted_bounded_preview_and_never_mutates() {
    let mut fixture = Fixture::new();
    fixture.file("b.txt", b"beta");
    fixture.file("a.txt", b"alpha");
    fixture.directory("excluded");
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root));
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();
    assert_eq!(app.directory.as_ref(), Some(&fixture.root));
    assert_eq!(ui_text(&ui, ids.selection), "a.txt\nb.txt");
    assert_eq!(ui_text(&ui, ids.prefix), "preview-");
    let plan = app.plan.as_ref().unwrap();
    assert_eq!(plan.operations.len(), 2);
    assert_eq!(plan.operations[0].destination, "preview-a.txt");
    assert_eq!(plan.operations[1].destination, "preview-b.txt");
    assert!(!plan.has_conflicts());
    assert_eq!(ui.widget(ids.rows).unwrap().data_list_items, plan.rows());
    // Native setters can echo the same value as a queued TextChanged event.
    for id in [ids.selection, ids.prefix] {
        let text = ui_text(&ui, id);
        app.update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: id,
                text,
            },
        )
        .unwrap();
    }
    assert!(app.plan.is_some());
    app.update(&mut ui, clicked(ids.apply)).unwrap();
    assert_eq!(
        ui_text(&ui, ids.status),
        "Read-only preview mode; no files changed"
    );
    assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
    assert_eq!(fs::read(fixture.root.join("a.txt")).unwrap(), b"alpha");
    assert_eq!(fs::read(fixture.root.join("b.txt")).unwrap(), b"beta");
    assert_eq!(scan(&fixture.root).unwrap().entries.len(), 3);
}

#[test]
fn invalid_startup_fixture_surfaces_errors_without_a_plan_or_scan_fallback() {
    let fixture = Fixture::new();
    for path in [
        fixture.root.join("missing"),
        PathBuf::new(),
        PathBuf::from("relative"),
    ] {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = RenamerApp::with_startup_folder(Some(&path));
        app.build(&mut ui).unwrap();
        let ids = app.controls.unwrap();
        assert!(app.directory.is_none());
        assert!(app.plan.is_none());
        assert!(ui.widget(ids.rows).unwrap().data_list_items.is_empty());
        assert!(ui_text(&ui, ids.selection).is_empty());
        let status = ui_text(&ui, ids.status);
        assert!(
            status.contains("Inspect") || status.contains("absolute"),
            "{status}"
        );
        assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
    }
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root));
    app.build(&mut ui).unwrap();
    assert!(app.plan.is_none());
    assert!(ui_text(&ui, app.controls.unwrap().status).contains("Select at least one"));
}

#[test]
fn mock_apply_requires_confirmation_and_clear_invalidates_old_response() {
    let mut fixture = Fixture::new();
    fixture.file("a.txt", b"alpha");
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root)).with_mutation(true);
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();
    app.update(&mut ui, clicked(ids.apply)).unwrap();
    let token = ui.backend().confirm_requests.last().unwrap().0;
    assert!(fixture.root.join("a.txt").exists());
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: false,
        },
    )
    .unwrap();
    assert!(fixture.root.join("a.txt").exists());
    app.update(&mut ui, clicked(ids.apply)).unwrap();
    let token = ui.backend().confirm_requests.last().unwrap().0;
    app.update(&mut ui, clicked(ids.clear)).unwrap();
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: true,
        },
    )
    .unwrap();
    assert!(fixture.root.join("a.txt").exists());
    app.update(&mut ui, clicked(ids.preview)).unwrap();
    app.update(&mut ui, clicked(ids.apply)).unwrap();
    let token = ui.backend().confirm_requests.last().unwrap().0;
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(
        fs::read(fixture.root.join("preview-a.txt")).unwrap(),
        b"alpha"
    );
    assert!(!fixture.root.join("a.txt").exists());
    assert!(app.plan.is_none());
    fs::rename(
        fixture.root.join("preview-a.txt"),
        fixture.root.join("a.txt"),
    )
    .unwrap();
}

#[test]
fn interrupted_journal_rollback_is_explicit_and_restores_original_identity() {
    use batch_renamer::{
        AnchoredDirectory, FileIdentity, GuardedRenameEngine, ItemStatus, JournalItem,
        RenameJournal,
    };
    let mut fixture = Fixture::new();
    fixture.file("a.txt", b"alpha");
    let anchored = AnchoredDirectory::open(&fixture.root).unwrap();
    let identity = FileIdentity::from_path_no_follow(&fixture.root.join("a.txt")).unwrap();
    let stage = anchored.generate_stage_name(0).unwrap();
    let engine = GuardedRenameEngine::new(&anchored);
    let journal = RenameJournal::new(vec![JournalItem {
        original_name: "a.txt".into(),
        destination_name: "b.txt".into(),
        stage_name: Some(stage.clone()),
        identity: Some(identity),
        status: ItemStatus::Planned,
    }]);
    journal.flush_to(&engine.journal_path, &anchored).unwrap();
    anchored
        .guarded_rename_step("a.txt", &stage, Some(identity))
        .unwrap(); // crash before status flush
    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root)).with_mutation(true);
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();
    app.update(&mut ui, clicked(ids.recover)).unwrap();
    assert!(!fixture.root.join("a.txt").exists());
    let token = ui.backend().confirm_requests.last().unwrap().0;
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(fs::read(fixture.root.join("a.txt")).unwrap(), b"alpha");
    assert!(!fixture.root.join(stage).exists());
    assert!(!engine.journal_path.exists());
}

#[test]
fn guarded_execution_atomic_journal_and_collision_prevention() {
    use batch_renamer::{AnchoredDirectory, GuardedRenameEngine, GuardedRenameError};
    let mut fixture = Fixture::new();
    fixture.file("file1.txt", b"payload 1");
    fixture.file("file2.txt", b"payload 2");
    fixture.file("existing_dest.txt", b"untouchable occupant");

    let anchored = AnchoredDirectory::open(&fixture.root).unwrap();
    let engine = GuardedRenameEngine::new(&anchored);

    // file1 renames to new1.txt, but file2 tries to rename to existing_dest.txt (which collides)
    let mappings = vec![
        ("file1.txt".to_string(), "new1.txt".to_string()),
        ("file2.txt".to_string(), "existing_dest.txt".to_string()),
    ];

    let result = engine.execute_batch(&mappings, || false);
    assert!(
        matches!(result, Err(GuardedRenameError::DestinationAlreadyExists(_))),
        "Must refuse to overwrite existing destination: {result:?}"
    );

    // Collision prevention and rollback invariant:
    // Neither original file is lost; file1 is rolled back to file1.txt, file2 stays at file2.txt.
    assert_eq!(
        fs::read(fixture.root.join("file1.txt")).unwrap(),
        b"payload 1"
    );
    assert_eq!(
        fs::read(fixture.root.join("file2.txt")).unwrap(),
        b"payload 2"
    );
    // Occupant is completely preserved.
    assert_eq!(
        fs::read(fixture.root.join("existing_dest.txt")).unwrap(),
        b"untouchable occupant"
    );
    // Target was not left created.
    assert!(!fixture.root.join("new1.txt").exists());
    // Journal cleaned up after clean rollback.
    assert!(!engine.journal_path.exists());
}

#[test]
fn guarded_execution_transactional_rollback_confirmation_in_shell() {
    use batch_renamer::{
        AnchoredDirectory, FileIdentity, GuardedRenameEngine, ItemStatus, JournalItem,
        RenameJournal,
    };
    let mut fixture = Fixture::new();
    fixture.file("document.txt", b"important document text");
    let anchored = AnchoredDirectory::open(&fixture.root).unwrap();
    let identity = FileIdentity::from_path_no_follow(&fixture.root.join("document.txt")).unwrap();
    let stage = anchored.generate_stage_name(0).unwrap();
    let engine = GuardedRenameEngine::new(&anchored);

    // Simulate an interrupted/crashed batch operation
    let journal = RenameJournal::new(vec![JournalItem {
        original_name: "document.txt".into(),
        destination_name: "new_document.txt".into(),
        stage_name: Some(stage.clone()),
        identity: Some(identity),
        status: ItemStatus::Planned,
    }]);
    journal.flush_to(&engine.journal_path, &anchored).unwrap();
    anchored
        .guarded_rename_step("document.txt", &stage, Some(identity))
        .unwrap();

    let mut ui = Ui::new(MockBackend::default());
    let mut app = RenamerApp::with_startup_folder(Some(&fixture.root)).with_mutation(true);
    app.build(&mut ui).unwrap();
    let ids = app.controls.unwrap();

    // 1. Click rollback -> confirm dialog appears
    app.update(&mut ui, clicked(ids.recover)).unwrap();
    let token = ui.backend().confirm_requests.last().unwrap().0;
    assert_eq!(
        ui.backend().confirm_requests.last().unwrap().1,
        "Roll back interrupted batch?"
    );

    // 2. Reject/cancel confirmation -> status reports cancellation, no change
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token,
            confirmed: false,
        },
    )
    .unwrap();
    assert_eq!(
        ui_text(&ui, ids.status),
        "Rollback cancelled; no files changed"
    );
    assert!(!fixture.root.join("document.txt").exists());
    assert!(fixture.root.join(&stage).exists());

    // 3. Click rollback again and confirm -> transactional rollback succeeds
    app.update(&mut ui, clicked(ids.recover)).unwrap();
    let token2 = ui.backend().confirm_requests.last().unwrap().0;
    app.update(
        &mut ui,
        UiEvent::DialogResponse {
            token: token2,
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(
        ui_text(&ui, ids.status),
        "Rollback complete: 1 file(s) restored; preview again"
    );
    assert_eq!(
        fs::read(fixture.root.join("document.txt")).unwrap(),
        b"important document text"
    );
    assert!(!fixture.root.join(&stage).exists());
    assert!(!engine.journal_path.exists());
}

#[test]
fn guarded_execution_opt_in_mutation_toggle() {
    let mut fixture = Fixture::new();
    fixture.file("sample.txt", b"content");

    // Case 1: Read-only mode (with_mutation(false))
    {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = RenamerApp::with_startup_folder(Some(&fixture.root)).with_mutation(false);
        let win = app.build(&mut ui).unwrap();
        let ids = app.controls.unwrap();

        assert_eq!(ui_text(&ui, win), "Batch Renamer - Preview Only");

        // Preview is conflict-free, but Apply stays disabled in read-only mode
        app.update(&mut ui, clicked(ids.preview)).unwrap();
        assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(false));
        assert_eq!(
            ui_text(&ui, ids.status),
            "Read-only preview mode; Apply disabled."
        );

        // Clicking Apply is blocked
        app.update(&mut ui, clicked(ids.apply)).unwrap();
        assert_eq!(
            ui_text(&ui, ids.status),
            "Read-only preview mode; no files changed"
        );

        // Recover is blocked
        app.update(&mut ui, clicked(ids.recover)).unwrap();
        assert_eq!(
            ui_text(&ui, ids.status),
            "Choose a folder in writable mode before rollback"
        );
    }

    // Case 2: Mutation-enabled mode (with_mutation(true))
    {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = RenamerApp::with_startup_folder(Some(&fixture.root)).with_mutation(true);
        let win = app.build(&mut ui).unwrap();
        let ids = app.controls.unwrap();

        assert_eq!(ui_text(&ui, win), "Batch Renamer");

        // Generate preview
        app.update(&mut ui, clicked(ids.preview)).unwrap();
        assert_eq!(ui.widget(ids.apply).unwrap().enabled, Some(true));
        assert!(ui_text(&ui, ids.status).contains("Conflict-free preview"));

        // Click Apply -> requests confirmation
        app.update(&mut ui, clicked(ids.apply)).unwrap();
        let token = ui.backend().confirm_requests.last().unwrap().0;
        assert_eq!(
            ui.backend().confirm_requests.last().unwrap().1,
            "Apply batch rename?"
        );

        // Confirm Apply -> executes guarded rename
        app.update(
            &mut ui,
            UiEvent::DialogResponse {
                token,
                confirmed: true,
            },
        )
        .unwrap();

        assert!(ui_text(&ui, ids.status).contains("Applied 1 rename(s) successfully"));
        assert!(fixture.root.join("preview-sample.txt").exists());
        assert!(!fixture.root.join("sample.txt").exists());
        // Restore name so Fixture::drop finds its registered path
        fs::rename(
            fixture.root.join("preview-sample.txt"),
            fixture.root.join("sample.txt"),
        )
        .unwrap();
    }
}
