//! Validated export helpers for the WYSIWYG designer.
//!
//! The editor document and JSON codec remain the schema authority. Generated
//! Rust follows the same create/set/attach/show sequence as `preview`.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use native_gui::WidgetKind;

use native_gui_builder::wysiwyg::document::{DesignDocument, LayoutProps, NodeId};
use native_gui_builder::wysiwyg::{json, preview};

/// Widget families a generated project must build with.
///
/// The generated manifest keeps `default-features = false` so the export does
/// not pull in unselected backends, but the design document can reference any
/// `WidgetKind`. Without these families the generated project stops compiling
/// as soon as the design uses a gated kind (for example `WidgetKind::Image`,
/// which lives behind `widgets-media`).
const GENERATED_WIDGET_FAMILIES: [&str; 8] = [
    "widgets-text",
    "widgets-choice",
    "widgets-range",
    "widgets-data",
    "widgets-media",
    "widgets-canvas",
    "widgets-containers",
    "widgets-pickers",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Rust,
    Project,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportFile {
    pub path: PathBuf,
    pub contents: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPreview {
    pub kind: ExportKind,
    pub destination: PathBuf,
    pub files: Vec<ExportFile>,
    pub diagnostics: Vec<String>,
}

impl ExportPreview {
    pub fn confirmation_text(&self) -> String {
        let mut message = format!("Destination:\n{}\n\nFiles:\n", self.destination.display());
        for file in &self.files {
            let display = match self.kind {
                ExportKind::Rust => file.path.file_name().unwrap_or(file.path.as_os_str()),
                ExportKind::Project => file
                    .path
                    .strip_prefix(&self.destination)
                    .unwrap_or(&file.path)
                    .as_os_str(),
            };
            message.push_str(&format!("  {}\n", display.display()));
        }
        if self.kind == ExportKind::Rust {
            message.push_str(
                "\nThis source uses the `native-gui` crate. Add it to your project with `cargo add native-gui`, or use Export runnable project for a Cargo.toml and backend instructions.\n",
            );
        }
        if !self.diagnostics.is_empty() {
            message.push_str("\nUnsupported design capabilities (omitted from generated code):\n");
            for diagnostic in &self.diagnostics {
                message.push_str(&format!("  • {diagnostic}\n"));
            }
        }
        message.push_str("\nExisting files are never overwritten. Continue?");
        message
    }
}

pub fn project_name(title: &str) -> String {
    let mut name = String::new();
    let mut separator = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            if separator && !name.is_empty() {
                name.push('_');
            }
            name.push(ch.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    if name.is_empty() {
        return "native_gui_design".to_owned();
    }
    name.truncate(name.len().min(48));
    let reserved = matches!(
        name.as_str(),
        "con"
            | "prn"
            | "aux"
            | "nul"
            | "com1"
            | "com2"
            | "com3"
            | "com4"
            | "com5"
            | "com6"
            | "com7"
            | "com8"
            | "com9"
            | "lpt1"
            | "lpt2"
            | "lpt3"
            | "lpt4"
            | "lpt5"
            | "lpt6"
            | "lpt7"
            | "lpt8"
            | "lpt9"
    );
    if reserved || name.as_bytes()[0].is_ascii_digit() {
        format!("native_gui_{name}")
    } else {
        name
    }
}

pub fn preview_rust(doc: &DesignDocument, destination: &Path) -> Result<ExportPreview, String> {
    validate(doc)?;
    if destination.exists() {
        return Err(format!(
            "refusing to overwrite existing export destination {}",
            destination.display()
        ));
    }
    let (source, diagnostics) = render_rust(doc)?;
    Ok(ExportPreview {
        kind: ExportKind::Rust,
        destination: destination.to_path_buf(),
        files: vec![ExportFile {
            path: destination.to_path_buf(),
            contents: source,
        }],
        diagnostics,
    })
}

pub fn preview_project(
    doc: &DesignDocument,
    destination: &Path,
    checkout_root: &Path,
) -> Result<ExportPreview, String> {
    validate(doc)?;
    if destination.exists() {
        return Err(format!(
            "refusing to overwrite existing project destination {}",
            destination.display()
        ));
    }
    if !destination.parent().is_some_and(|parent| parent.is_dir()) {
        return Err(format!(
            "project parent directory does not exist: {}",
            destination.display()
        ));
    }

    let (source, diagnostics) = render_rust(doc)?;
    let source_json = json::save(doc).map_err(format_validation_errors)?;
    let cargo_toml = render_cargo_toml(destination, checkout_root, doc)?;
    let readme = render_readme(destination, doc, &diagnostics);
    let files = vec![
        project_file("Cargo.toml", cargo_toml),
        project_file("README.md", readme),
        project_file("design.native-gui-design.json", source_json),
        project_file("src/main.rs", source),
    ];
    Ok(ExportPreview {
        kind: ExportKind::Project,
        destination: destination.to_path_buf(),
        files,
        diagnostics,
    })
}

pub fn write(preview: &ExportPreview) -> Result<(), String> {
    write_with(preview, &RealFs)
}

pub fn write_with(preview: &ExportPreview, fs_ops: &dyn ExportFs) -> Result<(), String> {
    match preview.kind {
        ExportKind::Rust => write_rust(preview, fs_ops),
        ExportKind::Project => write_project(preview, fs_ops),
    }
}

fn validate(doc: &DesignDocument) -> Result<(), String> {
    json::save(doc)
        .map(|_| ())
        .map_err(format_validation_errors)
}

fn format_validation_errors(
    errors: Vec<native_gui_builder::wysiwyg::document::ValidationError>,
) -> String {
    errors
        .into_iter()
        .map(|error| format!("{}: {}", error.path, error.message))
        .collect::<Vec<_>>()
        .join("\n")
}

fn project_file(path: &str, contents: String) -> ExportFile {
    ExportFile {
        path: PathBuf::from(path),
        contents,
    }
}

fn render_cargo_toml(
    destination: &Path,
    checkout_root: &Path,
    doc: &DesignDocument,
) -> Result<String, String> {
    let checkout_root = checkout_root.canonicalize().map_err(|error| {
        format!(
            "cannot resolve native-gui checkout {}: {error}",
            checkout_root.display()
        )
    })?;
    let checkout_path = toml_string(&checkout_root.to_string_lossy());
    let package_name = project_name(
        &destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
    );
    let app_name = project_name(&doc.window.title);
    let widget_features = GENERATED_WIDGET_FAMILIES
        .iter()
        .map(|feature| format!("\"{feature}\""))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "[package]\nname = \"{package_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n\n[dependencies]\nnative-gui = {{ path = \"{checkout_path}\", default-features = false, features = [{widget_features}] }}\n\n[features]\ndefault = [\"mock\"]\nmock = [\"native-gui/mock\"]\nwindows-backend = [\"native-gui/windows-backend\"]\ngtk-backend = [\"native-gui/gtk-backend\"]\ncocoa-backend = [\"native-gui/cocoa-backend\"]\n\n# This export intentionally points at the current native-gui checkout. native-gui is not\n# advertised as an available crates.io dependency. See README.md before moving\n# this project outside that checkout.\n# Application id: {app_name}\n"
    ))
}

fn toml_string(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn render_readme(destination: &Path, doc: &DesignDocument, diagnostics: &[String]) -> String {
    let name = project_name(
        &destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
    );
    let mut readme = format!(
        "# {name}\n\nGenerated by the Native GUI WYSIWYG designer from `{}`.\n\n\
         This project uses a **checkout-local path dependency** on Native GUI, so it builds \
         against the same version the design was made with. Keep the source \
         checkout at the path recorded in `Cargo.toml`, or edit that path when \
         moving the project to another checkout. To use the crates.io release \
         instead, replace the path with `version = \"1\"`.\n\n\
         ## Build and run\n\n\
         ```sh\n\
         cargo run                            # headless Mock backend\n\
         cargo run --no-default-features --features gtk-backend     # GTK4 on Linux\n\
         cargo run --no-default-features --features windows-backend # Win32 on Windows\n\
         cargo run --no-default-features --features cocoa-backend   # AppKit on macOS\n\
         ```\n\n\
         The generated application selects a native backend when a native \
         feature is enabled; otherwise it builds the same design on Mock and \
         exits. No design text is executed as a command, and export does not \
         install dependencies or launch the generated project.\n",
        doc.window.title
    );
    if !diagnostics.is_empty() {
        readme.push_str("\n## Design capabilities not emitted\n\n");
        for diagnostic in diagnostics {
            readme.push_str(&format!("- {diagnostic}\n"));
        }
    }
    readme
}

fn render_rust(doc: &DesignDocument) -> Result<(String, Vec<String>), String> {
    validate(doc)?;
    let mut code = String::from(
        "// Generated by the Native GUI WYSIWYG designer. Review unsupported-capability\n\
         // diagnostics shown by the designer before relying on this projection.\n\
         use native_gui::prelude::*;\n\n\
         struct GeneratedDesign;\n\n\
         impl<B: Backend> App<B> for GeneratedDesign {\n\
         \x20   fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {\n",
    );

    for node_id in preview::topo_order(doc) {
        let node = doc
            .find_node(node_id)
            .ok_or_else(|| format!("validated node {} disappeared", node_id.0))?;
        let variable = node_var(node.id);
        let text = node
            .props
            .text
            .as_deref()
            .map(rust_string)
            .map_or("None".to_owned(), |text| format!("Some({text})"));
        code.push_str(&format!(
            "        let {variable} = ui.create(WidgetKind::{:?}, {text})?;\n",
            node.kind
        ));

        if let Some(text) = &node.props.text {
            emit_call(
                &mut code,
                "set_text",
                &[variable.clone(), rust_string(text)],
            );
        }
        if let Some(checked) = node.props.checked {
            emit_call(
                &mut code,
                "set_checked",
                &[variable.clone(), checked.to_string()],
            );
        }
        if let Some((min, max)) = node.props.range {
            emit_call(
                &mut code,
                "set_range",
                &[variable.clone(), min.to_string(), max.to_string()],
            );
        }
        if let Some(step) = node.props.step {
            emit_call(&mut code, "set_step", &[variable.clone(), step.to_string()]);
        }
        if let Some(value) = node.props.value {
            emit_call(
                &mut code,
                "set_value",
                &[variable.clone(), value.to_string()],
            );
        }
        if let Some(index) = node.props.selected_index {
            emit_call(
                &mut code,
                "set_selected_index",
                &[variable.clone(), index.to_string()],
            );
        }
        if !node.props.tab_items.is_empty() {
            emit_call(
                &mut code,
                "set_tab_items",
                &[variable.clone(), string_slice(&node.props.tab_items)],
            );
        }
        if !node.props.data_list_items.is_empty() {
            emit_call(
                &mut code,
                "set_data_list_items",
                &[variable.clone(), string_slice(&node.props.data_list_items)],
            );
        }
        if !node.props.data_grid_rows.is_empty() {
            let rows = node
                .props
                .data_grid_rows
                .iter()
                .map(|row| {
                    format!(
                        "vec![{}]",
                        row.iter()
                            .map(|cell| format!("String::from({})", rust_string(cell)))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            emit_call(
                &mut code,
                "set_data_grid_rows",
                &[variable.clone(), format!("&[{rows}]")],
            );
        }
        if let Some(source) = &node.props.image_source {
            emit_call(
                &mut code,
                "set_image_source",
                &[variable.clone(), rust_string(source)],
            );
        }
        if let Some(date) = &node.props.date_value {
            emit_call(
                &mut code,
                "set_date_value",
                &[variable.clone(), rust_string(date)],
            );
        }
        if let Some(url) = &node.props.link_url {
            emit_call(
                &mut code,
                "set_link_url",
                &[variable.clone(), rust_string(url)],
            );
        }
        if let Some(color) = node.props.background_color {
            emit_call(
                &mut code,
                "set_background_color",
                &[
                    variable.clone(),
                    format!("Color::rgb({}, {}, {})", color.r, color.g, color.b),
                ],
            );
        }
        if let Some(direction) = node.props.container_direction {
            emit_call(
                &mut code,
                "set_container_direction",
                &[
                    variable.clone(),
                    format!("ContainerDirection::{direction:?}"),
                ],
            );
        }
        if node.props.container_scroll_vertical || node.props.container_scroll_horizontal {
            emit_call(
                &mut code,
                "set_container_scroll",
                &[
                    variable.clone(),
                    node.props.container_scroll_vertical.to_string(),
                    node.props.container_scroll_horizontal.to_string(),
                ],
            );
        }
        if node.kind == WidgetKind::Window {
            emit_call(
                &mut code,
                "set_text",
                &[variable.clone(), rust_string(&doc.window.title)],
            );
            emit_call(
                &mut code,
                "set_size",
                &[
                    variable.clone(),
                    (doc.window.width as i32).to_string(),
                    (doc.window.height as i32).to_string(),
                ],
            );
            if let Some(color) = doc.window.background {
                emit_call(
                    &mut code,
                    "set_background_color",
                    &[
                        variable.clone(),
                        format!("Color::rgb({}, {}, {})", color.r, color.g, color.b),
                    ],
                );
            }
        }
        if let LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } = &node.layout
        {
            emit_call(
                &mut code,
                "set_position",
                &[variable.clone(), x.to_string(), y.to_string()],
            );
            emit_call(
                &mut code,
                "set_size",
                &[variable, width.to_string(), height.to_string()],
            );
        }
    }

    for node in &doc.nodes {
        if let Some(parent) = node.parent {
            emit_call(&mut code, "attach", &[node_var(parent), node_var(node.id)]);
        }
    }
    let window = doc
        .window_node()
        .ok_or_else(|| "validated document has no Window".to_owned())?;
    let window_var = node_var(window.id);
    code.push_str(&format!("        Ok({window_var})\n    }}\n\n"));
    code.push_str(
        "    fn update(&mut self, _ui: &mut Ui<B>, _event: UiEvent) -> GuiResult<AppFlow> {\n\
         \x20       Ok(AppFlow::Continue)\n\
         \x20   }\n\
         }\n\n",
    );
    code.push_str("fn main() -> GuiResult<()> {\n");
    for (target, feature) in [
        ("windows", "windows-backend"),
        ("linux", "gtk-backend"),
        ("macos", "cocoa-backend"),
    ] {
        code.push_str(&format!(
            "    #[cfg(all(target_os = \"{target}\", feature = \"{feature}\"))]\n\
             \x20   if app::has_native_backend() {{\n\
             \x20       return app::run({}, GeneratedDesign);\n\
             \x20   }}\n",
            rust_string(&doc.window.title)
        ));
    }
    code.push_str(
        "    #[cfg(feature = \"mock\")]\n\
         \x20   {\n\
         \x20       let mut ui = Ui::new(MockBackend::default());\n\
         \x20       let mut app = GeneratedDesign;\n\
         \x20       let window = app.build(&mut ui)?;\n\
         \x20       ui.show(window)?;\n\
         \x20       println!(\"Built on Mock ({} widgets)\", ui.widget_count());\n\
         \x20       return Ok(());\n\
         \x20   }\n\
         \x20   Err(GuiError::Backend(\"No backend is enabled for this target\".to_owned()))\n\
         }\n",
    );
    Ok((code, diagnostics(doc)))
}

fn emit_call(code: &mut String, method: &str, arguments: &[String]) {
    code.push_str(&format!(
        "        ui.{method}({})?;\n",
        arguments.join(", ")
    ));
}

fn rust_string(value: &str) -> String {
    format!("{value:?}")
}

fn string_slice(values: &[String]) -> String {
    format!(
        "&[{}]",
        values
            .iter()
            .map(|value| format!("String::from({})", rust_string(value)))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn node_var(id: NodeId) -> String {
    format!("node_{}", id.0)
}

fn diagnostics(doc: &DesignDocument) -> Vec<String> {
    let mut diagnostics = Vec::new();
    let mut siblings: BTreeMap<Option<NodeId>, Vec<(usize, u32)>> = BTreeMap::new();
    for node in &doc.nodes {
        let index = siblings.entry(node.parent).or_default().len();
        siblings
            .entry(node.parent)
            .or_default()
            .push((index, node.z));
        let id = node.id.0;
        let kind = format!("{:?}", node.kind);
        if node.props.group_name.is_some() {
            diagnostics.push(format!(
                "node {id} ({kind}): `groupName` has no portable radio-group setter and is omitted."
            ));
        }
        if node.props.split_ratio.is_some() {
            diagnostics.push(format!(
                "node {id} ({kind}): `splitRatio` has no portable setter and is omitted."
            ));
        }
        if let LayoutProps::Flow {
            flex_direction,
            flex_grow,
            gap,
            padding,
            margin,
        } = &node.layout
        {
            if flex_direction.is_some()
                || *flex_grow != 0.0
                || *gap != (0.0, 0.0)
                || *padding != 0.0
                || *margin != 0.0
            {
                diagnostics.push(format!(
                    "node {id} ({kind}): flow flex direction/growth/gap/padding/margin are editor layout data without matching portable setters and are omitted."
                ));
            }
            diagnostics.push(format!(
                "node {id} ({kind}): flow layout has no explicit geometry in generated Rust; native layout determines placement."
            ));
        }
    }
    for (parent, ordered) in siblings {
        let mut by_z = ordered.clone();
        by_z.sort_by_key(|(_, z)| *z);
        if ordered
            .iter()
            .map(|(index, _)| *index)
            .ne(by_z.iter().map(|(index, _)| *index))
        {
            let parent =
                parent.map_or_else(|| "the Window".to_owned(), |id| format!("node {}", id.0));
            diagnostics.push(format!(
                "{parent}: sibling stacking order differs from document order; generated attachments follow document order."
            ));
        }
    }
    diagnostics
}

/// Filesystem operations used by export writing; injectable so rollback
/// failures can be exercised deterministically.
pub trait ExportFs {
    fn create_dir(&self, path: &Path) -> std::io::Result<()>;
    fn create_new(&self, path: &Path) -> std::io::Result<Box<dyn Write>>;
    fn remove_file(&self, path: &Path) -> std::io::Result<()>;
    fn remove_dir(&self, path: &Path) -> std::io::Result<()>;
}

struct RealFs;

impl ExportFs for RealFs {
    fn create_dir(&self, path: &Path) -> std::io::Result<()> {
        fs::create_dir(path)
    }

    fn create_new(&self, path: &Path) -> std::io::Result<Box<dyn Write>> {
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Box::new(file))
    }

    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        fs::remove_dir(path)
    }
}

/// Appends path-specific cleanup failures to the original error so residual
/// artifacts are never silently left behind.
fn with_cleanup_failures(original: String, failures: Vec<String>) -> String {
    if failures.is_empty() {
        return original;
    }
    format!(
        "{original}; cleanup failed and left residual artifacts: {}",
        failures.join("; ")
    )
}

fn remove_file_reporting(fs_ops: &dyn ExportFs, path: &Path, failures: &mut Vec<String>) {
    if let Err(error) = fs_ops.remove_file(path) {
        failures.push(format!("cannot remove file {}: {error}", path.display()));
    }
}

fn remove_dir_reporting(fs_ops: &dyn ExportFs, path: &Path, failures: &mut Vec<String>) {
    if let Err(error) = fs_ops.remove_dir(path) {
        failures.push(format!(
            "cannot remove directory {}: {error}",
            path.display()
        ));
    }
}

fn write_rust(preview: &ExportPreview, fs_ops: &dyn ExportFs) -> Result<(), String> {
    let file = preview
        .files
        .first()
        .ok_or_else(|| "Rust export preview contains no source file".to_owned())?;
    if file.path.exists() {
        return Err(format!(
            "refusing to overwrite existing export destination {}",
            file.path.display()
        ));
    }
    if !file.path.parent().is_some_and(|parent| parent.is_dir()) {
        return Err(format!(
            "export parent directory does not exist: {}",
            file.path.display()
        ));
    }
    write_new_file(fs_ops, &file.path, &file.contents)
}

fn write_project(preview: &ExportPreview, fs_ops: &dyn ExportFs) -> Result<(), String> {
    fs_ops.create_dir(&preview.destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "refusing to overwrite existing project destination {}",
                preview.destination.display()
            )
        } else {
            format!(
                "cannot create project destination {}: {error}",
                preview.destination.display()
            )
        }
    })?;
    let source_dir = preview.destination.join("src");
    if let Err(error) = fs_ops.create_dir(&source_dir) {
        let mut failures = Vec::new();
        remove_dir_reporting(fs_ops, &preview.destination, &mut failures);
        return Err(with_cleanup_failures(
            format!(
                "cannot create project source directory {}: {error}",
                source_dir.display()
            ),
            failures,
        ));
    }

    let mut created_files = Vec::new();
    for file in &preview.files {
        let path = preview.destination.join(&file.path);
        match write_new_file(fs_ops, &path, &file.contents) {
            Ok(()) => created_files.push(path),
            Err(error) => {
                let mut failures = Vec::new();
                for created in created_files.iter().rev() {
                    remove_file_reporting(fs_ops, created, &mut failures);
                }
                remove_dir_reporting(fs_ops, &source_dir, &mut failures);
                remove_dir_reporting(fs_ops, &preview.destination, &mut failures);
                return Err(with_cleanup_failures(error, failures));
            }
        }
    }
    Ok(())
}

fn write_new_file(fs_ops: &dyn ExportFs, path: &Path, contents: &str) -> Result<(), String> {
    let mut file = fs_ops.create_new(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "refusing to overwrite existing export destination {}",
                path.display()
            )
        } else {
            format!("cannot create export file {}: {error}", path.display())
        }
    })?;
    if let Err(error) = file.write_all(contents.as_bytes()) {
        drop(file);
        let mut failures = Vec::new();
        remove_file_reporting(fs_ops, path, &mut failures);
        return Err(with_cleanup_failures(
            format!("cannot write export file {}: {error}", path.display()),
            failures,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_name_is_safe_and_nonempty() {
        assert_eq!(project_name("Sign in — form!"), "sign_in_form");
        assert_eq!(project_name(""), "native_gui_design");
        assert_eq!(project_name("42"), "native_gui_42");
        assert_eq!(project_name(&"Long".repeat(20)).len(), 48);
    }

    #[test]
    fn project_name_is_not_derived_from_path_syntax() {
        assert_eq!(project_name("../unsafe/name"), "unsafe_name");
        assert_eq!(project_name("NUL"), "native_gui_nul");
    }
}
