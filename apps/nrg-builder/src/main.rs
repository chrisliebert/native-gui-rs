use nrg_builder::wysiwyg::shell::EditorShell;
use nrg_builder::wysiwyg::document::DesignDocument;
use nrg_builder::wysiwyg::workspace::Workspace;
use nrg_builder::wysiwyg::strings::LocaleStore;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::GuiResult;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use nrg::GuiError;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use nrg::backend::linux_gtk::GtkBackend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use gtk4 as gtk;

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
use nrg::backend::windows_win32::Win32Backend;

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use nrg::backend::macos_cocoa::MacosBackend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::fs;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use std::time::Duration;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::{ContainerDirection, Ui, UiEvent, WidgetKind};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn make_backend(app_id: &str) -> GuiResult<GtkBackend> {
    gtk::init().map_err(|err| GuiError::Backend(err.to_string()))?;
    Ok(GtkBackend::new(&normalize_gtk_app_id(app_id)))
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn normalize_gtk_app_id(source: &str) -> String {
    let suffix: String = source
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let cleaned = suffix.trim_matches('-');
    let fallback = "nrg-builder-app";
    let segment = if cleaned.is_empty() {
        fallback
    } else {
        cleaned
    };

    format!("com.example.{segment}")
}

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
fn make_backend(class_name: &str) -> GuiResult<Win32Backend> {
    Win32Backend::new(class_name)
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn make_backend(_app_id: &str) -> GuiResult<MacosBackend> {
    // AppKit configures the shared `NSApplication` inside `MacosBackend::new`;
    // there is no per-app identifier to normalize like GTK/Win32.
    MacosBackend::new()
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[derive(Clone)]
struct BuilderItem {
    kind: WidgetKind,
    text: Option<String>,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedItem {
    kind: String,
    text: Option<String>,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedLayout {
    items: Vec<PersistedItem>,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn parse_widget_kind(label: &str) -> WidgetKind {
    match label.trim() {
        "Button" => WidgetKind::Button,
        "FileChooserDialog" => WidgetKind::FileChooserDialog,
        "AlertDialog" => WidgetKind::AlertDialog,
        "TextInput" => WidgetKind::TextInput,
        "TextArea" => WidgetKind::TextArea,
        "Checkbox" => WidgetKind::Checkbox,
        "ComboBox" => WidgetKind::ComboBox,
        "ProgressBar" => WidgetKind::ProgressBar,
        "Calendar" => WidgetKind::Calendar,
        "RichText" => WidgetKind::RichText,
        _ => WidgetKind::Label,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn kind_name(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Window => "Window",
        WidgetKind::Container => "Container",
        WidgetKind::Label => "Label",
        WidgetKind::Button => "Button",
        WidgetKind::RadioButton => "RadioButton",
        WidgetKind::Slider => "Slider",
        WidgetKind::SpinBox => "SpinBox",
        WidgetKind::Separator => "Separator",
        WidgetKind::GroupBox => "GroupBox",
        WidgetKind::Tabs => "Tabs",
        WidgetKind::Image => "Image",
        WidgetKind::DatePicker => "DatePicker",
        WidgetKind::LinkLabel => "LinkLabel",
        WidgetKind::ListView => "ListView",
        WidgetKind::TreeView => "TreeView",
        WidgetKind::SplitPane => "SplitPane",
        WidgetKind::FileChooserDialog => "FileChooserDialog",
        WidgetKind::AlertDialog => "AlertDialog",
        WidgetKind::TextInput => "TextInput",
        WidgetKind::TextArea => "TextArea",
        WidgetKind::VulkanCanvas => "VulkanCanvas",
        WidgetKind::Checkbox => "Checkbox",
        WidgetKind::ComboBox => "ComboBox",
        WidgetKind::ProgressBar => "ProgressBar",
        WidgetKind::DataList => "DataList",
        WidgetKind::DataGrid => "DataGrid",
        WidgetKind::Canvas => "Canvas",
        WidgetKind::ColorDialog => "ColorDialog",
        WidgetKind::FontDialog => "FontDialog",
        WidgetKind::Toolbar => "Toolbar",
        WidgetKind::Calendar => "Calendar",
        WidgetKind::RichText => "RichText",
        _ => "Unknown",
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn escape_rust_string(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('"', "\\\"")
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn builder_item_text(kind: WidgetKind, draft: &str) -> Option<String> {
    let trimmed = draft.trim();
    match kind {
        WidgetKind::ComboBox => {
            if trimmed.is_empty() {
                Some("Option A|Option B|Option C".to_owned())
            } else {
                Some(trimmed.to_owned())
            }
        }
        WidgetKind::ProgressBar => {
            if trimmed.is_empty() {
                Some("35%".to_owned())
            } else {
                Some(trimmed.to_owned())
            }
        }
        WidgetKind::FileChooserDialog => {
            if trimmed.is_empty() {
                Some("Choose File…".to_owned())
            } else {
                Some(trimmed.to_owned())
            }
        }
        WidgetKind::AlertDialog => {
            if trimmed.is_empty() {
                Some("Something happened".to_owned())
            } else {
                Some(trimmed.to_owned())
            }
        }
        _ => {
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn parse_kind_name(label: &str) -> WidgetKind {
    match label {
        "Button" => WidgetKind::Button,
        "FileChooserDialog" => WidgetKind::FileChooserDialog,
        "AlertDialog" => WidgetKind::AlertDialog,
        "TextInput" => WidgetKind::TextInput,
        "TextArea" => WidgetKind::TextArea,
        "Checkbox" => WidgetKind::Checkbox,
        "ComboBox" => WidgetKind::ComboBox,
        "ProgressBar" => WidgetKind::ProgressBar,
        _ => WidgetKind::Label,
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn save_builder_items(path: &str, items: &[BuilderItem]) -> Result<(), String> {
    let layout = PersistedLayout {
        items: items
            .iter()
            .map(|item| PersistedItem {
                kind: kind_name(item.kind).to_owned(),
                text: item.text.clone(),
            })
            .collect(),
    };
    let json =
        serde_json::to_string_pretty(&layout).map_err(|err| format!("serialize layout: {err}"))?;
    fs::write(path, json).map_err(|err| format!("write {path}: {err}"))
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn load_builder_items(path: &str) -> Result<Vec<BuilderItem>, String> {
    let text = fs::read_to_string(path).map_err(|err| format!("read {path}: {err}"))?;
    let layout: PersistedLayout =
        serde_json::from_str(&text).map_err(|err| format!("parse json from {path}: {err}"))?;

    Ok(layout
        .items
        .into_iter()
        .map(|item| BuilderItem {
            kind: parse_kind_name(&item.kind),
            text: item.text,
        })
        .collect())
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn render_builder_code(items: &[BuilderItem]) -> String {
    let mut output = String::new();
    output.push_str("use nrg::{ContainerDirection, Ui, WidgetKind};\n\n");
    output.push_str("fn build_ui<B: nrg::Backend>(ui: &mut Ui<B>) -> nrg::GuiResult<()> {\n");
    output.push_str("    let window = ui.create(WidgetKind::Window, Some(\"Generated UI\"))?;\n");
    output.push_str("    let container = ui.create(WidgetKind::Container, None)?;\n");
    output.push_str("    ui.set_container_direction(container, ContainerDirection::Vertical)?;\n");
    output.push_str("    ui.attach(window, container)?;\n\n");

    for (index, item) in items.iter().enumerate() {
        let var = format!("widget_{}", index + 1);
        let kind = kind_name(item.kind);
        match &item.text {
            Some(text) => {
                let escaped = escape_rust_string(text);
                output.push_str(&format!(
                    "    let {var} = ui.create(WidgetKind::{kind}, Some(\"{escaped}\"))?;\n"
                ));
            }
            None => {
                output.push_str(&format!(
                    "    let {var} = ui.create(WidgetKind::{kind}, None)?;\n"
                ));
            }
        }
        output.push_str(&format!("    ui.attach(container, {var})?;\n"));
    }

    output.push_str("\n    ui.show(window)?;\n");
    output.push_str("    Ok(())\n");
    output.push_str("}\n");
    output
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = make_backend("NativeGuiRsBuilderApp").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("nrg Builder (MVP)"))
        .expect("window should be created");
    ui.set_size(window, 1200, 760)
        .expect("window size should be set");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Horizontal)
        .expect("root direction should be set");

    let controls = ui
        .create(WidgetKind::Container, None)
        .expect("controls container should be created");
    ui.set_container_direction(controls, ContainerDirection::Vertical)
        .expect("controls direction should be set");

    let canvas = ui
        .create(WidgetKind::Container, None)
        .expect("canvas container should be created");
    ui.set_container_direction(canvas, ContainerDirection::Vertical)
        .expect("canvas direction should be set");

    let controls_title = ui
        .create(WidgetKind::Label, Some("Palette"))
        .expect("controls title should be created");
    let kind_label = ui
        .create(WidgetKind::Label, Some("Widget kind"))
        .expect("kind label should be created");
    let kind_combo = ui
        .create(
            WidgetKind::ComboBox,
            Some("Label|Button|FileChooserDialog|AlertDialog|TextInput|TextArea|Checkbox|ComboBox|ProgressBar"),
        )
        .expect("kind combo should be created");

    let text_label = ui
        .create(
            WidgetKind::Label,
            Some("Widget text/options (ComboBox uses |, ProgressBar uses percent)"),
        )
        .expect("text label should be created");
    let text_input = ui
        .create(WidgetKind::TextInput, Some("Hello from builder"))
        .expect("text input should be created");
    let layout_label = ui
        .create(WidgetKind::Label, Some("Layout JSON path"))
        .expect("layout label should be created");
    let layout_path_input = ui
        .create(WidgetKind::TextInput, Some("builder_layout.json"))
        .expect("layout path input should be created");
    let add_button = ui
        .create(WidgetKind::Button, Some("Add widget to preview"))
        .expect("add button should be created");
    let status = ui
        .create(
            WidgetKind::Label,
            Some("Ready: choose kind/text and click Add. Use menu for Save/Load JSON."),
        )
        .expect("status label should be created");

    let preview_title = ui
        .create(WidgetKind::Label, Some("Live preview"))
        .expect("preview title should be created");
    let preview = ui
        .create(WidgetKind::Container, None)
        .expect("preview container should be created");
    ui.set_container_direction(preview, ContainerDirection::Vertical)
        .expect("preview direction should be set");
    ui.set_size(preview, 760, 360)
        .expect("preview size should be set");

    let code_title = ui
        .create(WidgetKind::Label, Some("Generated Rust code"))
        .expect("code title should be created");
    let code_output = ui
        .create(WidgetKind::TextArea, Some(""))
        .expect("code output should be created");
    ui.set_size(code_output, 760, 280)
        .expect("code output size should be set");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, controls).expect("attach controls");
    ui.attach(root, canvas).expect("attach canvas");

    ui.attach(controls, controls_title)
        .expect("attach controls title");
    ui.attach(controls, kind_label).expect("attach kind label");
    ui.attach(controls, kind_combo).expect("attach kind combo");
    ui.attach(controls, text_label).expect("attach text label");
    ui.attach(controls, text_input).expect("attach text input");
    ui.attach(controls, layout_label)
        .expect("attach layout label");
    ui.attach(controls, layout_path_input)
        .expect("attach layout path input");
    ui.attach(controls, add_button).expect("attach add button");
    ui.attach(controls, status).expect("attach status");

    ui.attach(canvas, preview_title)
        .expect("attach preview title");
    ui.attach(canvas, preview)
        .expect("attach preview container");
    ui.attach(canvas, code_title).expect("attach code title");
    ui.attach(canvas, code_output).expect("attach code output");

    let mut items: Vec<BuilderItem> = Vec::new();
    let mut selected_kind = WidgetKind::Label;
    let mut draft_text = "Hello from builder".to_owned();
    let mut layout_path = "builder_layout.json".to_owned();

    ui.set_text(code_output, &render_builder_code(&items))
        .expect("initial code should render");

    let menu = ui.create_menu().expect("create menu");
    let save_layout_item = ui
        .add_menu_item_with_shortcut(menu, "Save JSON", Some("Ctrl+S"))
        .expect("add save menu item");
    let load_layout_item = ui
        .add_menu_item_with_shortcut(menu, "Load JSON", Some("Ctrl+O"))
        .expect("add load menu item");
    ui.attach_menu_to_window(window, menu)
        .expect("attach menu to window");

    ui.show(window).expect("show window");

    let mut closed = false;
    while !closed {
        let mut refresh_code = false;
        let mut add_requested = false;
        let mut save_requested = false;
        let mut load_requested = false;
        let mut pending_status: Option<String> = None;

        ui.dispatch_events(|event| match event {
            UiEvent::WindowClosed { widget_id } if widget_id == window => {
                closed = true;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(ref kind_text),
                index: _,
            } if widget_id == kind_combo => {
                selected_kind = parse_widget_kind(kind_text);
                pending_status = Some(format!("Selected: {}", kind_name(selected_kind)));
            }

            UiEvent::TextChanged { widget_id, text } if widget_id == text_input => {
                draft_text = text;
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == layout_path_input => {
                layout_path = text;
            }
            UiEvent::Clicked { widget_id } if widget_id == add_button => {
                add_requested = true;
            }
            UiEvent::MenuItemSelected { item_id, .. } if item_id == save_layout_item => {
                save_requested = true;
            }
            UiEvent::MenuItemSelected { item_id, .. } if item_id == load_layout_item => {
                load_requested = true;
            }
            _ => {}
        })
        .expect("dispatch events should succeed");

        if add_requested {
            let item_text = builder_item_text(selected_kind, &draft_text);
            let preview_widget = ui
                .create(selected_kind, item_text.as_deref())
                .expect("preview widget should be created");

            if selected_kind == WidgetKind::Checkbox {
                ui.set_checked(preview_widget, true)
                    .expect("checkbox should be checkable");
            }

            ui.attach(preview, preview_widget)
                .expect("preview widget should attach");

            items.push(BuilderItem {
                kind: selected_kind,
                text: item_text,
            });

            pending_status = Some(format!(
                "Added {} (total widgets: {})",
                kind_name(selected_kind),
                items.len()
            ));
            refresh_code = true;
        }

        if save_requested {
            let target = layout_path.trim();
            if target.is_empty() {
                pending_status = Some("Save failed: layout path is empty".to_owned());
            } else {
                match save_builder_items(target, &items) {
                    Ok(()) => {
                        pending_status =
                            Some(format!("Saved {} widgets to {}", items.len(), target));
                    }
                    Err(err) => {
                        pending_status = Some(format!("Save failed: {err}"));
                    }
                }
            }
        }

        if load_requested {
            let target = layout_path.trim();
            if target.is_empty() {
                pending_status = Some("Load failed: layout path is empty".to_owned());
            } else {
                match load_builder_items(target) {
                    Ok(loaded_items) => {
                        for item in &loaded_items {
                            let preview_widget = ui
                                .create(item.kind, item.text.as_deref())
                                .expect("loaded preview widget should be created");
                            if item.kind == WidgetKind::Checkbox {
                                ui.set_checked(preview_widget, true)
                                    .expect("loaded checkbox should be checkable");
                            }
                            ui.attach(preview, preview_widget)
                                .expect("loaded preview widget should attach");
                            items.push(item.clone());
                        }

                        pending_status = Some(format!(
                            "Loaded {} widgets from {} (appended)",
                            loaded_items.len(),
                            target
                        ));
                        refresh_code = true;
                    }
                    Err(err) => {
                        pending_status = Some(format!("Load failed: {err}"));
                    }
                }
            }
        }

        if let Some(status_text) = pending_status {
            ui.set_text(status, &status_text)
                .expect("status should update");
        }

        if refresh_code {
            ui.set_text(code_output, &render_builder_code(&items))
                .expect("code should update");
        }

        if !closed {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
