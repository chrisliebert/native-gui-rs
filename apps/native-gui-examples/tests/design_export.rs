#[path = "../examples/common/design_export/mod.rs"]
mod design_export;

use native_gui_builder::wysiwyg::{json, preview, shell};

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use design_export::{preview_project, preview_rust, write, write_with, ExportFs, ExportKind};
use native_gui::backend::mock::MockBackend;
use native_gui::{Color, ContainerDirection, Ui, WidgetKind};
use native_gui_builder::wysiwyg::document::{
    DesignDocument, DesignNode, Direction, LayoutProps, NodeId, Rgb,
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(1);

fn document() -> DesignDocument {
    let mut doc = DesignDocument::new("Designer \"Demo\"\nEscaped");
    doc.window.width = 800;
    doc.window.height = 500;
    doc.window.background = Some(Rgb {
        r: 11,
        g: 22,
        b: 33,
    });
    let root = doc.window_node().expect("root window").id;

    let container = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Container,
        Some(root),
    ));
    {
        let node = doc.find_node_mut(container).expect("container");
        node.props.container_direction = Some(Direction::Vertical);
        node.props.container_scroll_vertical = true;
        node.layout = LayoutProps::Absolute {
            x: 9,
            y: 12,
            width: 420,
            height: 300,
        };
    }

    let button = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Button,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(button).expect("button");
        node.props.text = Some("Say \"hello\"\\there\nnext".to_owned());
        node.layout = LayoutProps::Absolute {
            x: 14,
            y: 18,
            width: 160,
            height: 36,
        };
    }

    let checkbox = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Checkbox,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(checkbox).expect("checkbox");
        node.props.text = Some("I agree".to_owned());
        node.props.checked = Some(true);
        node.props.background_color = Some(Rgb {
            r: 40,
            g: 50,
            b: 60,
        });
    }

    let tabs = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Tabs,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(tabs).expect("tabs");
        node.props.tab_items = vec!["One".to_owned(), "Two".to_owned()];
        node.props.selected_index = Some(1);
    }

    let radio = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::RadioButton,
        Some(container),
    ));
    doc.find_node_mut(radio).expect("radio").props.group_name = Some("choice".to_owned());

    let split = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::SplitPane,
        Some(container),
    ));
    doc.find_node_mut(split).expect("split").props.split_ratio = Some(45);

    let flow = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::GroupBox,
        Some(container),
    ));
    doc.find_node_mut(flow).expect("flow").layout = LayoutProps::Flow {
        flex_direction: Some(Direction::Horizontal),
        flex_grow: 1.0,
        gap: (4.0, 8.0),
        padding: 2.0,
        margin: 3.0,
    };

    let slider = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Slider,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(slider).expect("slider");
        node.props.range = Some((0, 10));
        node.props.step = Some(2);
        node.props.value = Some(4);
    }

    let progress = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::ProgressBar,
        Some(container),
    ));
    doc.find_node_mut(progress).unwrap().props.value = Some(60);

    let list = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::DataList,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(list).expect("data list");
        node.props.data_list_items = vec!["Alpha".to_owned(), "Beta".to_owned()];
        node.props.selected_index = Some(1);
    }

    let grid = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::DataGrid,
        Some(container),
    ));
    doc.find_node_mut(grid).unwrap().props.data_grid_rows =
        vec![vec!["Cell".to_owned(), "A|B".to_owned()]];

    let image = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::Image,
        Some(container),
    ));
    doc.find_node_mut(image).unwrap().props.image_source = Some("assets/icon.png".to_owned());

    let date = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::DatePicker,
        Some(container),
    ));
    doc.find_node_mut(date).unwrap().props.date_value = Some("2026-10-03".to_owned());

    let link = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::LinkLabel,
        Some(container),
    ));
    {
        let node = doc.find_node_mut(link).expect("link");
        node.props.text = Some("Open docs".to_owned());
        node.props.link_url = Some("https://example.invalid/?a=\"b\"".to_owned());
    }

    let combo = doc.add_node(DesignNode::new(
        NodeId(0),
        WidgetKind::ComboBox,
        Some(container),
    ));
    doc.find_node_mut(combo).unwrap().props.selected_index = Some(0);

    doc
}

fn temp_dir(tag: &str) -> PathBuf {
    let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(manifest_dir);
    let path = repo_root
        .join("target")
        .join(format!("design-export-{tag}-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&path).expect("create test output directory");
    path
}

fn cleanup(path: &Path) {
    std::fs::remove_dir_all(path).expect("remove the test-owned output directory");
}

#[test]
fn save_reopen_generate_and_mock_preview_preserve_tree_and_properties() {
    let original = document();
    let saved = json::save(&original).expect("save validates and serializes");
    let reopened = json::load(&saved).expect("saved design reopens");
    assert_eq!(reopened, original);

    let rust_preview = preview_rust(&reopened, Path::new("/tmp/preview.rs"))
        .expect("valid design generates source");
    assert_eq!(rust_preview.kind, ExportKind::Rust);
    let generated_source = &rust_preview.files[0].contents;
    assert!(generated_source.contains("Say \\\"hello\\\"\\\\there\\nnext"));
    for operation in [
        "set_text",
        "set_checked",
        "set_range",
        "set_step",
        "set_value",
        "set_selected_index",
        "set_tab_items",
        "set_data_list_items",
        "set_data_grid_rows",
        "set_image_source",
        "set_date_value",
        "set_link_url",
        "set_background_color",
        "set_container_direction",
        "set_container_scroll",
        "set_position",
        "set_size",
    ] {
        assert!(
            generated_source.contains(&format!(".{operation}(")),
            "generated Rust omits preview operation {operation}"
        );
    }
    assert!(rust_preview
        .confirmation_text()
        .contains("Unsupported design capabilities"));
    assert!(rust_preview.confirmation_text().contains("preview.rs"));
    assert!(rust_preview
        .diagnostics
        .iter()
        .any(|entry| entry.contains("groupName")));
    assert!(rust_preview
        .diagnostics
        .iter()
        .any(|entry| entry.contains("splitRatio")));
    assert!(rust_preview
        .diagnostics
        .iter()
        .any(|entry| entry.contains("flow layout")));

    let mut ui = Ui::new(MockBackend::default());
    let ids = preview::apply_preview(&mut ui, &reopened).expect("Mock preview builds");
    assert_eq!(ui.widget_count(), reopened.nodes.len());
    for node in &reopened.nodes {
        let widget = ui.widget(ids[&node.id]).expect("preview widget exists");
        assert_eq!(widget.kind, node.kind);
        assert_eq!(widget.parent, node.parent.map(|parent| ids[&parent]));
    }

    let root = reopened.window_node().expect("window root").id;
    let root_spec = ui.widget(ids[&root]).expect("window spec");
    assert_eq!(
        root_spec.text.as_deref(),
        Some(reopened.window.title.as_str())
    );
    assert_eq!(root_spec.size, Some((800, 500)));
    assert_eq!(root_spec.background_color, Some(Color::rgb(11, 22, 33)));
    let button = reopened
        .nodes
        .iter()
        .find(|node| node.kind == WidgetKind::Button)
        .expect("button node");
    assert_eq!(
        ui.widget(ids[&button.id]).unwrap().text.as_deref(),
        button.props.text.as_deref()
    );
    let checkbox = reopened
        .nodes
        .iter()
        .find(|node| node.kind == WidgetKind::Checkbox)
        .expect("checkbox node");
    let checkbox_spec = ui.widget(ids[&checkbox.id]).unwrap();
    assert_eq!(checkbox_spec.checked, Some(true));
    assert_eq!(checkbox_spec.background_color, Some(Color::rgb(40, 50, 60)));
    let tabs = reopened
        .nodes
        .iter()
        .find(|node| node.kind == WidgetKind::Tabs)
        .expect("tabs node");
    let tabs_spec = ui.widget(ids[&tabs.id]).unwrap();
    assert_eq!(
        tabs_spec.tab_items,
        vec!["One".to_owned(), "Two".to_owned()]
    );
    assert_eq!(tabs_spec.selected_index, Some(1));
    assert_eq!(
        ui.widget(ids[&reopened.nodes[1].id])
            .unwrap()
            .container_direction,
        Some(ContainerDirection::Vertical)
    );
    assert!(
        ui.widget(ids[&reopened.nodes[1].id])
            .unwrap()
            .container_scroll_vertical
    );
    let slider_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::Slider)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(slider_spec.range, Some((0, 10)));
    assert_eq!(slider_spec.step, Some(2));
    assert_eq!(slider_spec.value, Some(4));
    let list_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::DataList)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(
        list_spec.data_list_items,
        vec!["Alpha".to_owned(), "Beta".to_owned()]
    );
    assert_eq!(list_spec.selected_index, Some(1));
    let grid_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::DataGrid)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(
        grid_spec.data_grid_rows.as_ref().clone(),
        vec![vec!["Cell".to_owned(), "A|B".to_owned()]]
    );
    let image_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::Image)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(image_spec.image_source.as_deref(), Some("assets/icon.png"));
    let date_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::DatePicker)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(date_spec.date_value.as_deref(), Some("2026-10-03"));
    let link_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::LinkLabel)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(
        link_spec.link_url.as_deref(),
        Some("https://example.invalid/?a=\"b\"")
    );
    let progress_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::ProgressBar)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(progress_spec.value, Some(60));
    let combo_spec = ui
        .widget(
            ids[&reopened
                .nodes
                .iter()
                .find(|node| node.kind == WidgetKind::ComboBox)
                .unwrap()
                .id],
        )
        .unwrap();
    assert_eq!(combo_spec.selected_index, Some(0));
    assert!(ui.backend().shown.contains(&ids[&root]));
}

/// Returns true when `cargo --offline` failed because a dependency or index
/// entry is missing, yanked, or uncached locally rather than due to a Rust
/// compile, test, or manifest error.
fn is_offline_resolution_error(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    [
        "failed to select a version",
        "no matching package named",
        "offline mode",
        "can't update registry",
        "--offline was specified",
        "retry without `--offline`",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Runs `cargo <subcommand> --offline <args...>` first to keep the offline fast
/// path and air-gapped compatibility, retrying once without `--offline` only
/// when Cargo fails because an uncached dependency or index entry is unavailable
/// offline (for example a Linux-only transitive dependency on a macOS runner).
fn run_cargo_offline_with_fallback(
    cargo: &OsStr,
    subcommand: &str,
    args: &[&str],
    context: &str,
) -> Output {
    let offline = Command::new(cargo)
        .arg(subcommand)
        .arg("--offline")
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("{context} (offline): {err}"));
    if offline.status.success() {
        return offline;
    }
    let stderr = String::from_utf8_lossy(&offline.stderr);
    if !is_offline_resolution_error(&stderr) {
        return offline;
    }
    Command::new(cargo)
        .arg(subcommand)
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("{context} (online fallback): {err}"))
}

#[test]
fn generated_project_compiles_and_runs_with_mock_from_checkout_local_path() {
    let dir = temp_dir("generated-run");
    let project = dir.join("generated_app");
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(manifest_dir);
    let checkout = repo_root.join("crates").join("native-gui");
    let export = preview_project(&document(), &project, &checkout)
        .expect("project preview uses the current checkout");
    assert_eq!(export.kind, ExportKind::Project);
    assert_eq!(export.files.len(), 4);
    assert!(export.confirmation_text().contains("Cargo.toml"));
    assert!(export.confirmation_text().contains("src/main.rs"));
    let cargo_toml = &export
        .files
        .iter()
        .find(|file| file.path == Path::new("Cargo.toml"))
        .unwrap()
        .contents;
    assert!(cargo_toml.contains("native-gui = { path = \""));
    assert!(cargo_toml.contains("default-features = false"));
    let native_gui_dependency = cargo_toml
        .lines()
        .find(|line| line.starts_with("native-gui = "))
        .expect("generated manifest declares the native-gui dependency");
    assert!(
        native_gui_dependency.contains("default-features = false"),
        "generated native-gui dependency must not opt back into default features:\n{native_gui_dependency}"
    );
    for feature in [
        "widgets-text",
        "widgets-choice",
        "widgets-range",
        "widgets-data",
        "widgets-media",
        "widgets-canvas",
        "widgets-containers",
        "widgets-pickers",
    ] {
        assert!(
            native_gui_dependency.contains(&format!("\"{feature}\"")),
            "generated native-gui dependency is missing widget family {feature}:\n{native_gui_dependency}"
        );
    }
    assert!(cargo_toml.contains("default = [\"mock\"]"));
    assert!(cargo_toml.contains("mock = [\"native-gui/mock\"]"));
    for feature in ["windows-backend", "gtk-backend", "cocoa-backend"] {
        assert!(cargo_toml.contains(&format!("{feature} = [\"native-gui/{feature}\"]")));
    }
    let generated_source = &export
        .files
        .iter()
        .find(|file| file.path == Path::new("src/main.rs"))
        .unwrap()
        .contents;
    assert!(generated_source.contains("#[cfg(feature = \"mock\")]"));
    assert!(generated_source
        .contains("#[cfg(all(target_os = \"macos\", feature = \"cocoa-backend\"))]"));
    let readme = &export
        .files
        .iter()
        .find(|file| file.path == Path::new("README.md"))
        .unwrap()
        .contents;
    assert!(readme.contains("not being advertised as a published crates.io package"));
    assert!(readme.contains("cargo run --no-default-features --features cocoa-backend"));

    write(&export).expect("write project files without replacing anything");
    let target_dir = dir.join("cargo-target");
    let cargo = std::env::var_os("CARGO").expect("cargo test provides its cargo executable");
    let manifest_path = project.join("Cargo.toml");
    let manifest_arg = manifest_path.to_str().unwrap();
    let target_arg = target_dir.to_str().unwrap();

    let check = run_cargo_offline_with_fallback(
        &cargo,
        "check",
        &["--manifest-path", manifest_arg, "--target-dir", target_arg],
        "run generated project's cargo check",
    );
    assert!(
        check.status.success(),
        "generated project cargo check failed:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );

    let run = run_cargo_offline_with_fallback(
        &cargo,
        "run",
        &["--manifest-path", manifest_arg, "--target-dir", target_arg],
        "run generated project's Mock application",
    );
    assert!(
        run.status.success(),
        "generated project Mock run failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("Built on Mock (16 widgets)"));

    let native_tree = run_cargo_offline_with_fallback(
        &cargo,
        "tree",
        &[
            "--manifest-path",
            manifest_arg,
            "--no-default-features",
            "--features",
            "cocoa-backend",
            "-e",
            "normal",
        ],
        "inspect generated project's native dependency tree",
    );
    assert!(
        native_tree.status.success(),
        "generated project's Cocoa dependency tree failed:\n{}",
        String::from_utf8_lossy(&native_tree.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&native_tree.stdout).contains("native-gui-mock"),
        "native-only generated dependency tree includes native-gui-mock"
    );

    let native_check = run_cargo_offline_with_fallback(
        &cargo,
        "check",
        &[
            "--manifest-path",
            manifest_arg,
            "--no-default-features",
            "--features",
            "cocoa-backend",
            "--target-dir",
            target_arg,
        ],
        "check generated project's native-only profile",
    );
    assert!(
        native_check.status.success(),
        "generated project's native-only cargo check failed:\n{}",
        String::from_utf8_lossy(&native_check.stderr)
    );
    cleanup(&dir);
}

#[test]
fn invalid_schema_properties_and_export_collisions_are_refused() {
    let invalid_schema = json::save(&document())
        .unwrap()
        .replace("\"schema\": \"native-gui-design\"", "\"schema\": \"other\"");
    let errors = json::load(&invalid_schema).expect_err("unknown schema is rejected");
    assert_eq!(errors[0].path, "schema");

    let mut bad_property = document();
    let root = bad_property.window_node().unwrap().id;
    let label = bad_property.add_node(DesignNode::new(NodeId(0), WidgetKind::Label, Some(root)));
    bad_property.find_node_mut(label).unwrap().props.checked = Some(true);
    let error = preview_rust(&bad_property, Path::new("/tmp/bad.rs"))
        .expect_err("unsupported widget property is rejected");
    assert!(error.contains("checked"));
    assert!(error.contains("not supported"));

    let dir = temp_dir("collision");
    let rust_output = dir.join("created.rs");
    let rust_export = preview_rust(&document(), &rust_output).unwrap();
    let rust_source = rust_export.files[0].contents.clone();
    write(&rust_export).expect("Rust source exports to a new destination");
    assert_eq!(std::fs::read_to_string(&rust_output).unwrap(), rust_source);

    let rust_path = dir.join("existing.rs");
    std::fs::write(&rust_path, "keep").unwrap();
    let collision = preview_rust(&document(), &rust_path).expect_err("Rust collision refused");
    assert!(collision.contains("refusing to overwrite"));
    assert_eq!(std::fs::read_to_string(&rust_path).unwrap(), "keep");

    let project_path = dir.join("existing_project");
    std::fs::create_dir(&project_path).unwrap();
    let collision = preview_project(
        &document(),
        &project_path,
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .expect_err("project collision refused");
    assert!(collision.contains("refusing to overwrite"));
    assert!(std::fs::read_dir(&project_path).unwrap().next().is_none());

    let missing_parent = dir.join("missing").join("out.rs");
    let valid_preview = preview_rust(&document(), &missing_parent).unwrap();
    let error = write(&valid_preview).expect_err("write failure is surfaced");
    assert!(error.contains("parent directory does not exist"));

    let blocked_parent = dir.join("not-a-folder");
    std::fs::write(&blocked_parent, "blocker").unwrap();
    let error = preview_project(
        &document(),
        &blocked_parent.join("out"),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .expect_err("project export reports an invalid destination");
    assert!(error.contains("project parent directory does not exist"));
    cleanup(&dir);
}

#[test]
fn undo_redo_remain_in_sync_with_the_live_mock_preview() {
    let mut shell = shell::EditorShell::new("Undo live preview");
    let root = shell.doc.window_node().unwrap().id;
    let button = shell
        .doc
        .add_node(DesignNode::new(NodeId(0), WidgetKind::Button, Some(root)));
    shell.set_text(button, Some("before".to_owned()));

    let mut ui = Ui::new(MockBackend::default());
    let mut session =
        preview::PreviewSession::open(&mut ui, &shell.doc).expect("initial preview opens");
    shell.set_text(button, Some("after".to_owned()));
    let batch = shell.take_preview_batch();
    session
        .refresh(&mut ui, &shell.doc, &batch.commands)
        .expect("edited text refreshes live preview");
    let widget = session.widget_id(button).unwrap();
    assert_eq!(ui.widget(widget).unwrap().text.as_deref(), Some("after"));

    assert!(shell.undo());
    let batch = shell.take_preview_batch();
    session
        .refresh(&mut ui, &shell.doc, &batch.commands)
        .expect("undo refreshes live preview");
    assert_eq!(ui.widget(widget).unwrap().text.as_deref(), Some("before"));

    assert!(shell.redo());
    let batch = shell.take_preview_batch();
    session
        .refresh(&mut ui, &shell.doc, &batch.commands)
        .expect("redo refreshes live preview");
    assert_eq!(ui.widget(widget).unwrap().text.as_deref(), Some("after"));
}

/// Real filesystem with injectable failures; never relies on permissions.
#[derive(Default)]
struct FaultyFs {
    fail_write_after_create: bool,
    fail_create_suffix: Option<&'static str>,
    fail_remove: bool,
}

struct FailingWriter;

impl std::io::Write for FailingWriter {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("injected write failure"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl ExportFs for FaultyFs {
    fn create_dir(&self, path: &Path) -> std::io::Result<()> {
        if self.fail_create_suffix.is_some_and(|s| path.ends_with(s)) {
            return Err(std::io::Error::other("injected create_dir failure"));
        }
        std::fs::create_dir(path)
    }

    fn create_new(&self, path: &Path) -> std::io::Result<Box<dyn std::io::Write>> {
        if self.fail_create_suffix.is_some_and(|s| path.ends_with(s)) {
            return Err(std::io::Error::other("injected create failure"));
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        if self.fail_write_after_create && path.ends_with("Cargo.toml") {
            return Ok(Box::new(FailingWriter));
        }
        Ok(Box::new(file))
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        if self.fail_remove {
            return Err(std::io::Error::other("injected remove_file failure"));
        }
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        if self.fail_remove {
            return Err(std::io::Error::other("injected remove_dir failure"));
        }
        std::fs::remove_dir(path)
    }
}

#[test]
fn export_failure_reports_original_and_cleanup_errors_with_residual_paths() {
    let dir = temp_dir("cleanup-failure");

    let project = dir.join("proj");
    let preview =
        preview_project(&document(), &project, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let fs_ops = FaultyFs {
        fail_write_after_create: true,
        fail_remove: true,
        ..FaultyFs::default()
    };
    let error = write_with(&preview, &fs_ops).expect_err("injected failure surfaces");
    assert!(error.contains("cannot write export file"), "{error}");
    assert!(error.contains("injected write failure"), "{error}");
    assert!(error.contains("residual artifacts"), "{error}");
    assert!(error.contains("injected remove_file failure"), "{error}");
    assert!(error.contains("injected remove_dir failure"), "{error}");
    assert!(error.contains(&project.join("src").display().to_string()));
    assert!(error.contains(&project.display().to_string()));
    assert!(project.is_dir(), "residue is real and was reported");
    cleanup(&project);

    // Cleanup succeeds: original error stays unadorned and nothing remains.
    let fs_ops = FaultyFs {
        fail_write_after_create: true,
        ..FaultyFs::default()
    };
    let error = write_with(&preview, &fs_ops).expect_err("injected failure surfaces");
    assert!(error.contains("injected write failure"));
    assert!(!error.contains("residual"));
    assert!(!project.exists());

    // Source directory creation failure reports the destination residue.
    let fs_ops = FaultyFs {
        fail_create_suffix: Some("src"),
        fail_remove: true,
        ..FaultyFs::default()
    };
    let error = write_with(&preview, &fs_ops).expect_err("src failure surfaces");
    assert!(error.contains("cannot create project source directory"));
    assert!(error.contains("injected create_dir failure"));
    assert!(error.contains("injected remove_dir failure"));
    assert!(error.contains(&project.display().to_string()));
    cleanup(&project);

    // Collision refusal still never removes the pre-existing destination.
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("keep"), "x").unwrap();
    let fs_ops = FaultyFs {
        fail_remove: true,
        ..FaultyFs::default()
    };
    let error = write_with(&preview, &fs_ops).expect_err("collision refused");
    assert!(error.contains("refusing to overwrite"));
    assert!(!error.contains("residual"));
    assert!(project.join("keep").exists());
    cleanup(&dir);
}

// B-1781 regression: fallback runs only for Cargo offline dependency/index
// failures (such as mock-macos missing or yanked Linux-only transitive crates),
// never masking ordinary Rust compiler, manifest, or runtime errors.
#[test]
fn offline_fallback_predicate_matches_resolution_errors_only() {
    let macos_ci_pin_project_lite = "\
error: failed to select a version for the requirement `pin-project-lite = \"^0.2\"`
  version 0.2.17 is yanked
location searched: crates.io index
required by package `gio v0.22.10`
    ... which satisfies dependency `gio = \"^0.22.0\"` of package `gtk4 v0.11.5`
note: offline mode (via `--offline`) can sometimes cause surprising resolution failures
help: if this error is too confusing you may wish to retry without `--offline`";
    assert!(is_offline_resolution_error(macos_ci_pin_project_lite));

    let missing_index_entry = "\
error: no matching package named `pin-project-lite` found
location searched: crates.io index
required by package `futures-util v0.3.34`
As a reminder, you're using offline mode (--offline) which can sometimes cause surprising resolution failures, if this error is too confusing you may wish to retry without `--offline`.";
    assert!(is_offline_resolution_error(missing_index_entry));

    let missing_cached_crate = "\
error: failed to download `pin-project-lite v0.2.17`

Caused by:
  attempting to make an HTTP request, but --offline was specified";
    assert!(is_offline_resolution_error(missing_cached_crate));

    assert!(is_offline_resolution_error(
        "error: can't update registry `crates-io`: offline"
    ));

    for non_offline_error in [
        "",
        "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `missing_mod`\n --> src/main.rs:1:5",
        "error[E0308]: mismatched types\n --> src/main.rs:4:12",
        "error: could not compile `generated_app` (bin \"generated_app\") due to 1 previous error",
        "error: failed to parse manifest at `Cargo.toml`",
        "thread 'main' panicked at src/main.rs:10:5:\nassertion failed",
    ] {
        assert!(
            !is_offline_resolution_error(non_offline_error),
            "ordinary error must not trigger online retry:\n{non_offline_error}"
        );
    }
}
