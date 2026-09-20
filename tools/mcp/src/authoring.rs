//! Authoring and scaffolding tools (MCP-004, backlog B-284).
//!
//! These tools close the loop between "an agent knows the widget model"
//! (MCP-001) and "an agent can produce working code":
//!
//! - [`widget_props`] — one kind's settable properties (from
//!   [`native_gui_rs::WidgetProperty`], the same table every `Ui::set_*` guard
//!   consults), the universal setters, per-kind defaults, and doc pointers.
//! - [`ui_snippet_code`] / [`ui_snippet`] — a JSON widget tree rendered as a
//!   `ui!` macro block against the real macro grammar. The committed golden
//!   example `examples/dx_ui_snippet.rs` is generated from
//!   `tools/mcp/tests/fixtures/ui_snippet_demo_spec.json`; the integration
//!   test asserts byte equality, so the default-feature `check_examples` lane
//!   proves the generator's output compiles.
//! - [`new_example_pair`] — creates the backend-agnostic core plus the
//!   `gui_*`/`mock_*` entries (refusing to overwrite) and returns the runner
//!   and docs checklist that `check_example_coverage.py` enforces.
//! - [`new_widget_scaffold`] — the `add-widget` skill's ordered checklist with
//!   ready-to-paste stubs for each file. It deliberately writes nothing into
//!   `src/`: every insertion is reviewed in context.
//! - [`docs_lookup`] — heading-first search over `docs/`, `book/`, and the
//!   skills, so answers can cite a file and heading instead of re-grepping.
//! - [`design_validate`] — validates one `.ngrs-design.json` through the
//!   library design model (`native_gui_rs::design`, moved there by B-484) and
//!   returns path-addressed errors plus a document summary (MCP-006b-1,
//!   B-533). `design_to_rust` generation is the second half (B-534).
//!
//! Design decision (MCP-004 scope): the tools stay pure and low-maintenance —
//! `design_validate` is a thin shell over the library so there is no second
//! schema to drift, and code generation is gated on the model move (B-484,
//! landed) plus the builder plan's Bet 4 check.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use native_gui_rs::{abstractable_widget_types, WidgetKind, WidgetProperty, WidgetSpec};
use serde_json::{json, Value};

use crate::{optional_str, to_text, ToolError, ToolResult};

// ---------------------------------------------------------------------------
// widget_props
// ---------------------------------------------------------------------------

/// The universal setters every kind accepts (no kind restriction to encode;
/// see the `WidgetProperty` doc comment for why they stay out of the table).
const UNIVERSAL_PROPERTIES: &[(&str, &str)] = &[
    ("set_text", "text: &str — display text / initial value"),
    ("set_size", "width: i32, height: i32"),
    ("set_position", "x: i32, y: i32"),
    ("set_background_color", "color: Color"),
    ("set_enabled", "enabled: bool"),
    ("set_focusable", "focusable: bool"),
    ("set_tooltip", "text: &str"),
    ("set_accessible_name", "name: &str"),
    ("set_accessible_description", "description: &str"),
    ("set_file_drop_target", "enabled: bool"),
];

/// Value shape of each kind-restricted property, matching the `Ui::set_*`
/// signature in `src/ui.rs`.
fn property_value(property: WidgetProperty) -> &'static str {
    use WidgetProperty as P;
    match property {
        P::Checked => "bool",
        P::Value | P::Step => "value: i32",
        P::Range => "min: i32, max: i32",
        P::SelectedIndex => "index: usize (0-based)",
        P::TabItems | P::DataListItems => "items: &[String]",
        P::SelectedIndices => "indices: &[usize]",
        P::RowDrag => "source: bool, target: bool",
        P::DataGridRows => "rows: &[Vec<String>] (row-major)",
        P::DataGridModel => "model: Box<dyn DataGridModel>",
        P::DataGridRowHeight => "row: usize, height: i32",
        P::DataGridColWidth => "col: usize, width: i32",
        P::DataGridFrozenPanes => "rows: usize, cols: usize",
        P::DataGridSelection => "selection: &[(usize, usize)] (row, column)",
        P::TreeItems => "items: &[TreeItem]",
        P::AlertLevel => "level: AlertLevel (Info | Warning | Error)",
        P::ImageSource => "source: &str (path the backend can load)",
        P::ImageFit => "fit: ImageFit (Contain | Cover | Fill | None)",
        P::FileChooserMode => "mode: FileChooserMode (OpenFile | PickFolder)",
        P::ColorDialogData => "data: ColorDialogData",
        P::FontDialogData => "data: FontDialogData",
        P::ToolbarItems => "items: Vec<ToolbarItem>",
        P::ToolbarOrientation => "orientation: ToolbarOrientation",
        P::DateValue => "iso_date: &str (YYYY-MM-DD)",
        P::LinkUrl => "url: &str",
        P::ContainerDirection => "direction: ContainerDirection (Vertical | Horizontal)",
        P::ContainerScroll => "vertical: bool, horizontal: bool",
        P::CanvasScene => "scene: &CanvasScene",
        P::CanvasSurface => "surface: &CanvasSurface (RGBA8)",
        P::CloseGuard => "guarded: bool",
        P::LayoutRoot => "no argument (marks the window as the declarative layout root)",
        P::WindowCallback => "callbacks: on_window_close, on_window_resize",
        P::VulkanCanvasHandle => "accessor: vulkan_canvas_handle (read-only handle)",
        P::DrawDemoCube => "no argument (draws the built-in demo scene)",
        P::CopyToClipboard => "no argument (copies this widget's content)",
        P::PasteFromClipboard => "no argument (pastes into this widget)",
    }
}

fn kind_from_argument(arguments: &Value) -> Result<WidgetKind, ToolError> {
    let raw = optional_str(arguments, "kind")?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ToolError::InvalidArguments(
                "kind is required: a WidgetKind variant name such as Checkbox".to_owned(),
            )
        })?;
    abstractable_widget_types()
        .iter()
        .copied()
        .find(|kind| format!("{kind:?}").eq_ignore_ascii_case(raw))
        .ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "unknown widget kind {raw:?}; call widget_catalog for the portable kinds"
            ))
        })
}

/// `widget_props(kind)` — the settable surface of one widget kind.
pub fn widget_props(_repo_root: &Path, arguments: &Value) -> ToolResult {
    let kind = kind_from_argument(arguments)?;
    let name = format!("{kind:?}");

    let properties: Vec<Value> = WidgetProperty::ALL
        .iter()
        .filter(|property| property.supports(kind))
        .map(|property| {
            json!({
                "property": format!("{property:?}"),
                "setter": property.operation(),
                "value": property_value(*property),
            })
        })
        .collect();

    let universal: Vec<Value> = UNIVERSAL_PROPERTIES
        .iter()
        .map(|(setter, value)| json!({ "setter": setter, "value": value }))
        .collect();

    // Defaults come from `WidgetSpec::new`, so a generator or reviewer sees the
    // same starting state the library creates.
    let spec = WidgetSpec::new(native_gui_rs::WidgetId(0), kind);
    let defaults = json!({
        "container_direction": spec.container_direction.map(|direction| format!("{direction:?}")),
        "alert_level": spec.alert_level.map(|level| format!("{level:?}")),
        "image_fit": format!("{:?}", spec.image_fit),
        "file_chooser_mode": format!("{:?}", spec.file_chooser_mode),
        "toolbar_orientation": format!("{:?}", spec.toolbar_orientation),
        "focusable": native_gui_rs::default_focusable(kind),
    });

    to_text(&json!({
        "kind": name,
        "portable": abstractable_widget_types().contains(&kind),
        "is_container": WidgetProperty::ContainerDirection.supports(kind),
        "focusable_by_default": native_gui_rs::default_focusable(kind),
        "property_count": properties.len(),
        "properties": properties,
        "universal_properties": universal,
        "defaults": defaults,
        "docs": [
            "docs/widget-reference.md",
            "docs/widget-expansion-roadmap.md",
        ],
        "notes": [
            "Property rows come from WidgetProperty, the same table every Ui::set_* guard consults; a kind outside a row gets the typed UnsupportedWidget error.",
            "Widening a row is an ADR-level change (docs/architecture/ADR-001-widgetspec-typing.md); do not add per-backend arms for model-inapplicable properties.",
            "Event wiring is documented per kind in docs/widget-reference.md; UiEvent variants (Clicked, Toggled, TextChanged, …) are shared across kinds.",
        ],
    }))
}

// ---------------------------------------------------------------------------
// ui_snippet
// ---------------------------------------------------------------------------

/// Kinds the `ui!` macro declares natively, with the text rule for each.
fn macro_leaf(kind: WidgetKind) -> Option<(&'static str, bool)> {
    // (macro keyword, requires text)
    Some(match kind {
        WidgetKind::Label => ("label", true),
        WidgetKind::Button => ("button", true),
        WidgetKind::Checkbox => ("checkbox", true),
        WidgetKind::TextInput => ("text_input", true),
        WidgetKind::TextArea => ("text_area", true),
        WidgetKind::Slider => ("slider", false),
        WidgetKind::ProgressBar => ("progress_bar", false),
        _ => return None,
    })
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "abstract", "become", "box", "do", "final", "macro", "override", "priv",
    "typeof", "unsized", "virtual", "yield", "try", "ui",
];

/// Sanitizes one widget name into a unique, non-keyword Rust identifier.
fn sanitize_identifier(raw: &str, fallback: &str, used: &mut BTreeSet<String>) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    while cleaned.contains("__") {
        cleaned = cleaned.replace("__", "_");
    }
    let trimmed = cleaned.trim_matches('_').to_owned();
    let mut candidate = if trimmed.is_empty() {
        fallback.to_owned()
    } else {
        trimmed
    };
    if candidate
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        candidate = format!("w_{candidate}");
    }
    if RUST_KEYWORDS.contains(&candidate.as_str()) {
        candidate.push_str("_widget");
    }
    let mut unique = candidate.clone();
    let mut suffix = 2;
    while used.contains(&unique) {
        unique = format!("{candidate}_{suffix}");
        suffix += 1;
    }
    used.insert(unique.clone());
    unique
}

/// A text literal that survives copy-paste into Rust source.
fn literal(text: &str) -> String {
    format!("{text:?}")
}

/// Renders `native_gui_rs::Color::rgb(r, g, b)` from a spec `bg` array.
fn color_expression(value: &Value) -> Result<String, ToolError> {
    let channels = value.as_array().ok_or_else(|| {
        ToolError::InvalidArguments("bg must be an array [r, g, b] of 0..=255".to_owned())
    })?;
    if channels.len() != 3 {
        return Err(ToolError::InvalidArguments(
            "bg must hold exactly three channels [r, g, b]".to_owned(),
        ));
    }
    let mut parts = Vec::new();
    for channel in channels {
        let number = channel
            .as_u64()
            .filter(|value| *value <= 255)
            .ok_or_else(|| {
                ToolError::InvalidArguments("bg channels must be integers 0..=255".to_owned())
            })?;
        parts.push(number.to_string());
    }
    Ok(format!(
        "native_gui_rs::Color::rgb({}, {}, {})",
        parts[0], parts[1], parts[2]
    ))
}

/// One node's rendered macro declaration plus the follow-up calls it needs.
struct Rendered {
    declaration: Vec<String>,
    follow_ups: Vec<String>,
}

fn render_node(
    node: &Value,
    indent: usize,
    used: &mut BTreeSet<String>,
) -> Result<Rendered, ToolError> {
    let object = node
        .as_object()
        .ok_or_else(|| ToolError::InvalidArguments("each node must be a JSON object".to_owned()))?;
    const NODE_KEYS: &[&str] = &[
        "kind",
        "name",
        "text",
        "tooltip",
        "size",
        "enabled",
        "checked",
        "value",
        "direction",
        "bg",
        "children",
    ];
    for key in object.keys() {
        if !NODE_KEYS.contains(&key.as_str()) {
            return Err(ToolError::InvalidArguments(format!(
                "unknown node field {key:?}; allowed: {NODE_KEYS:?}"
            )));
        }
    }

    let kind_name = object
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidArguments("each node needs a string kind".to_owned()))?;
    let kind = abstractable_widget_types()
        .iter()
        .copied()
        .find(|candidate| format!("{candidate:?}") == kind_name)
        .ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "unknown node kind {kind_name:?}; call widget_catalog for the portable kinds"
            ))
        })?;

    let default_name = format!("{kind:?}").to_ascii_lowercase();
    let raw_name = object.get("name").and_then(Value::as_str).unwrap_or("");
    let name = sanitize_identifier(raw_name, &default_name, used);
    let text = object.get("text").and_then(Value::as_str);
    let children = object.get("children");

    if children.is_some() && kind != WidgetKind::Container {
        return Err(ToolError::InvalidArguments(format!(
            "{kind_name} cannot nest children in a ui! block: only `container` recurses. \
             (GroupBox and SplitPane take children through the library API, but the macro has \
             no form for them; build those with the imperative Ui calls.)"
        )));
    }

    // Attribute group, in a stable order, validated against the library's own
    // property table so generated code cannot panic at its `.expect` sites.
    let mut attrs: Vec<String> = Vec::new();
    if let Some(tooltip) = object.get("tooltip").and_then(Value::as_str) {
        attrs.push(format!("tooltip: {}", literal(tooltip)));
    }
    if let Some(size) = object.get("size") {
        let pair = size
            .as_array()
            .filter(|value| value.len() == 2)
            .ok_or_else(|| {
                ToolError::InvalidArguments("size must be [width, height]".to_owned())
            })?;
        let width = pair[0].as_i64().filter(|value| *value > 0).ok_or_else(|| {
            ToolError::InvalidArguments("size values must be positive integers".to_owned())
        })?;
        let height = pair[1].as_i64().filter(|value| *value > 0).ok_or_else(|| {
            ToolError::InvalidArguments("size values must be positive integers".to_owned())
        })?;
        attrs.push(format!("size: ({width}, {height})"));
    }
    if let Some(checked) = object.get("checked") {
        let checked = checked
            .as_bool()
            .ok_or_else(|| ToolError::InvalidArguments("checked must be a boolean".to_owned()))?;
        if !WidgetProperty::Checked.supports(kind) {
            return Err(ToolError::InvalidArguments(format!(
                "{kind_name} has no checked state; supported: Checkbox, RadioButton"
            )));
        }
        attrs.push(format!("checked: {checked}"));
    }
    if let Some(value) = object.get("value") {
        let value = value
            .as_i64()
            .ok_or_else(|| ToolError::InvalidArguments("value must be an integer".to_owned()))?;
        if !WidgetProperty::Value.supports(kind) {
            return Err(ToolError::InvalidArguments(format!(
                "{kind_name} has no value; supported: Slider, SpinBox, ProgressBar"
            )));
        }
        attrs.push(format!("value: {value}"));
    }
    if let Some(enabled) = object.get("enabled") {
        let enabled = enabled
            .as_bool()
            .ok_or_else(|| ToolError::InvalidArguments("enabled must be a boolean".to_owned()))?;
        attrs.push(format!("enabled: {enabled}"));
    }
    if let Some(direction) = object.get("direction") {
        let direction = direction.as_str().ok_or_else(|| {
            ToolError::InvalidArguments(
                "direction must be \"horizontal\" or \"vertical\"".to_owned(),
            )
        })?;
        if !WidgetProperty::ContainerDirection.supports(kind) {
            return Err(ToolError::InvalidArguments(format!(
                "{kind_name} has no stacking direction; supported: Container, GroupBox, SplitPane"
            )));
        }
        let direction = match direction {
            "horizontal" => "horizontal",
            "vertical" => "vertical",
            other => {
                return Err(ToolError::InvalidArguments(format!(
                    "direction must be \"horizontal\" or \"vertical\", got {other:?}"
                )))
            }
        };
        attrs.push(format!("direction: {direction}"));
    }
    if let Some(bg) = object.get("bg") {
        attrs.push(format!("bg: {}", color_expression(bg)?));
    }

    let attr_group = if attrs.is_empty() {
        String::new()
    } else {
        format!(" ({})", attrs.join(", "))
    };
    let pad = " ".repeat(indent);
    let mut follow_ups = Vec::new();

    let mut declaration = Vec::new();
    if kind == WidgetKind::Container {
        let nested = children
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        declaration.push(format!("{pad}container {name}{attr_group}: {{"));
        for child in nested {
            let rendered = render_node(child, indent + 4, used)?;
            declaration.extend(rendered.declaration);
            follow_ups.extend(rendered.follow_ups);
        }
        declaration.push(format!("{pad}}},"));
        return Ok(Rendered {
            declaration,
            follow_ups,
        });
    }

    if let Some((keyword, requires_text)) = macro_leaf(kind) {
        match (requires_text, text) {
            (true, Some(text)) => declaration.push(format!(
                "{pad}{keyword} {name}{attr_group}: {},",
                literal(text)
            )),
            (true, None) => {
                return Err(ToolError::InvalidArguments(format!(
                    "{kind_name} needs text; the ui! macro has no textless {keyword} form"
                )))
            }
            (false, Some(text)) => {
                declaration.push(format!("{pad}{keyword} {name}{attr_group},"));
                follow_ups.push(format!(
                    "ui.set_text({name}, {}).expect(\"ui_snippet: set_text\");",
                    literal(text)
                ));
            }
            (false, None) => declaration.push(format!("{pad}{keyword} {name}{attr_group},")),
        }
        return Ok(Rendered {
            declaration,
            follow_ups,
        });
    }

    // Escape hatch: `any <name> [(attrs)]: [WidgetKind::X],` — text is set by a
    // follow-up call because the escape hatch has no text form.
    let attr_group_any = if attrs.is_empty() {
        format!("{pad}any {name}: [WidgetKind::{kind_name}],")
    } else {
        format!("{pad}any {name}{attr_group}: [WidgetKind::{kind_name}],")
    };
    declaration.push(attr_group_any);
    if let Some(text) = text {
        follow_ups.push(format!(
            "ui.set_text({name}, {}).expect(\"ui_snippet: set_text\");",
            literal(text)
        ));
    }
    Ok(Rendered {
        declaration,
        follow_ups,
    })
}

/// Renders a `ui!` block (plus follow-up calls) from a snippet spec.
///
/// Spec shape: `{ "title": "...", "window_name": "root",
/// "window_size": [w, h], "children": [node, ...] }` where each node is
/// `{ "kind", "name"?, "text"?, "tooltip"?, "size"?, "enabled"?, "checked"?,
/// "value"?, "direction"?, "bg"?, "children"? }`.
pub fn ui_snippet_code(spec: &Value) -> Result<String, ToolError> {
    let object = spec
        .as_object()
        .ok_or_else(|| ToolError::InvalidArguments("spec must be a JSON object".to_owned()))?;
    const SPEC_KEYS: &[&str] = &["title", "window_name", "window_size", "children"];
    for key in object.keys() {
        if !SPEC_KEYS.contains(&key.as_str()) {
            return Err(ToolError::InvalidArguments(format!(
                "unknown spec field {key:?}; allowed: {SPEC_KEYS:?}"
            )));
        }
    }
    let title = object
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidArguments("spec.title is required".to_owned()))?;
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ToolError::InvalidArguments("spec.children must be an array of nodes".to_owned())
        })?;

    let mut used = BTreeSet::new();
    let window_name = sanitize_identifier(
        object
            .get("window_name")
            .and_then(Value::as_str)
            .unwrap_or("root"),
        "root",
        &mut used,
    );

    let mut window_attrs = Vec::new();
    if let Some(size) = object.get("window_size") {
        let pair = size
            .as_array()
            .filter(|value| value.len() == 2)
            .ok_or_else(|| {
                ToolError::InvalidArguments("window_size must be [width, height]".to_owned())
            })?;
        let width = pair[0].as_i64().filter(|value| *value > 0).ok_or_else(|| {
            ToolError::InvalidArguments("window_size values must be positive integers".to_owned())
        })?;
        let height = pair[1].as_i64().filter(|value| *value > 0).ok_or_else(|| {
            ToolError::InvalidArguments("window_size values must be positive integers".to_owned())
        })?;
        window_attrs.push(format!("size: ({width}, {height})"));
    }
    let window_group = if window_attrs.is_empty() {
        String::new()
    } else {
        format!(" ({})", window_attrs.join(", "))
    };

    let mut lines = Vec::new();
    lines.push("native_gui_rs::ui! { ui =>".to_owned());
    lines.push(format!(
        "    window {window_name}{window_group}: {} => {{",
        literal(title)
    ));
    let mut follow_ups = Vec::new();
    for child in children {
        let rendered = render_node(child, 8, &mut used)?;
        lines.extend(rendered.declaration);
        follow_ups.extend(rendered.follow_ups);
    }
    lines.push("    }".to_owned());
    lines.push("}".to_owned());
    for call in &follow_ups {
        lines.push(call.clone());
    }
    Ok(lines.join("\n"))
}

/// The `ui_snippet` tool: `{ "spec": { ... } }`.
pub fn ui_snippet(_repo_root: &Path, arguments: &Value) -> ToolResult {
    let spec = arguments.get("spec").ok_or_else(|| {
        ToolError::InvalidArguments("spec is required: the window/children object".to_owned())
    })?;
    let code = ui_snippet_code(spec)?;
    let widget_count = count_nodes(spec) + 1;
    to_text(&json!({
        "code": code,
        "widget_count": widget_count,
        "template": "ui!",
        "notes": [
            "Paste inside a function where `ui` is the Ui value; the block declares one `let` binding per named node.",
            "The block creates and attaches the window plus every node; call ui.show(window) after it.",
            "Text on kinds the macro has no text form for (the `any` escape hatch) is emitted as a follow-up Ui::set_text call.",
            "Check the result with cargo check --examples; examples/dx_ui_snippet.rs is the generated golden sample.",
        ],
    }))
}

fn count_nodes(spec: &Value) -> usize {
    fn walk(node: &Value) -> usize {
        let mut count = 1;
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                count += walk(child);
            }
        }
        count
    }
    spec.get("children")
        .and_then(Value::as_array)
        .map(|children| children.iter().map(walk).sum())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// new_example_pair
// ---------------------------------------------------------------------------

/// Example names: lowercase words; the tool adds the `gui_`/`mock_` prefixes.
fn validate_example_name(raw: &str) -> Result<(), ToolError> {
    let ok = !raw.is_empty()
        && raw.len() <= 40
        && raw.chars().next().is_some_and(|ch| ch.is_ascii_lowercase())
        && raw
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_');
    if !ok {
        return Err(ToolError::InvalidArguments(
            "name must be 1..=40 lowercase letters/digits/underscores and start with a letter \
             (the tool adds gui_/mock_ prefixes)"
                .to_owned(),
        ));
    }
    if raw.starts_with("gui_") || raw.starts_with("mock_") {
        return Err(ToolError::InvalidArguments(
            "pass the bare name (for example `inspector`), not a gui_/mock_ prefixed one"
                .to_owned(),
        ));
    }
    Ok(())
}

fn humanize(name: &str) -> String {
    let words: Vec<String> = name
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect();
    words.join(" ")
}

fn camelize(name: &str) -> String {
    humanize(name).replace(' ', "")
}

fn write_new_file(path: &Path, content: &str) -> Result<(), ToolError> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::AlreadyExists {
                ToolError::Conflict(format!(
                    "{} already exists; refusing to overwrite",
                    path.display()
                ))
            } else {
                ToolError::Io(format!("create {}: {err}", path.display()))
            }
        })?;
    file.write_all(content.as_bytes())
        .map_err(|err| ToolError::Io(format!("write {}: {err}", path.display())))
}

const CORE_TEMPLATE: &str = r#"//! Backend-agnostic core for the `__NAME__` example pair (__GUI__ / __MOCK__).
//!
//! Both entry points drive this module; it only uses the shared `Ui` API and
//! never backend or platform types. Grow the demo here, keep the entries thin.

#![allow(dead_code)]

use native_gui_rs::{Backend, GuiResult, Ui, WidgetId, WidgetKind};

/// Widgets created by [`Demo::build`].
#[derive(Debug, Clone, Copy)]
pub struct DemoWidgets {
    pub window: WidgetId,
    pub root: WidgetId,
    pub heading: WidgetId,
    pub action: WidgetId,
    pub status: WidgetId,
}

/// State shared by the native and headless entries.
pub struct Demo {
    pub widgets: DemoWidgets,
    pub actions: u32,
}

impl Demo {
    /// Creates the demo's widget tree on any backend.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let window = ui.create(WidgetKind::Window, Some("__TITLE__"))?;
        let root = ui.create(WidgetKind::Container, None)?;
        let heading = ui.create(WidgetKind::Label, Some("__TITLE__"))?;
        let action = ui.create(WidgetKind::Button, Some("Run action"))?;
        let status = ui.create(WidgetKind::Label, Some("0 actions run"))?;

        ui.attach(window, root)?;
        ui.attach(root, heading)?;
        ui.attach(root, action)?;
        ui.attach(root, status)?;
        ui.show(window)?;

        Ok(Self {
            widgets: DemoWidgets { window, root, heading, action, status },
            actions: 0,
        })
    }

    /// Runs the demo action once and renders the status line.
    pub fn run_action<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        self.actions += 1;
        ui.set_text(self.widgets.status, &format!("{} actions run", self.actions))
    }
}
"#;

const MOCK_TEMPLATE: &str = r#"//! Headless walkthrough for `__NAME__` (default features, CI-runnable).
//!
//! Drives `examples/common/__NAME___core.rs` through its scenarios and prints
//! a `[pass]`/`[fail]` summary, so `example_run:__MOCK__` can read it.

#[path = "common/__NAME___core.rs"]
mod __NAME___core;

use __NAME___core::Demo;
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::Ui;

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let mut demo = Demo::build(&mut ui).expect("build the demo");

    let mut scenarios = 0usize;
    let mut failures = 0usize;

    scenarios += 1;
    if ui.widget(demo.widgets.window).is_some() {
        println!("  [pass] window is created");
    } else {
        println!("  [fail] window is created");
        failures += 1;
    }

    scenarios += 1;
    if ui.widget(demo.widgets.action).and_then(|spec| spec.parent)
        == Some(demo.widgets.root)
    {
        println!("  [pass] action button is attached to the root container");
    } else {
        println!("  [fail] action button is attached to the root container");
        failures += 1;
    }

    scenarios += 1;
    if demo.run_action(&mut ui).is_ok()
        && ui.widget(demo.widgets.status).and_then(|spec| spec.text.as_deref())
            == Some("1 actions run")
    {
        println!("  [pass] one action updates the status line");
    } else {
        println!("  [fail] one action updates the status line");
        failures += 1;
    }

    if failures == 0 {
        println!("__MOCK__ PASS — {scenarios} scenario(s)");
    } else {
        println!("__MOCK__ FAIL — {failures} scenario(s) failed");
        std::process::exit(1);
    }
}
"#;

const GUI_TEMPLATE: &str = r#"//! Native __NAME__ demo: the shared core on a real backend.
//!
//! The backend-agnostic model lives in `examples/common/__NAME___core.rs`; the
//! headless counterpart is `examples/mock___NAME__.rs`.
//!
//! Run:
//!   cargo run --features gtk-backend --example __GUI__      # Linux
//!   cargo run --features windows-backend --example __GUI__  # Windows
//!   cargo run --features cocoa-backend --example __GUI__    # macOS

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/__NAME___core.rs"]
mod __NAME___core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::Ui;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRs__CAMEL__").expect("create backend");
    let mut ui = Ui::new(backend);
    let _demo = __NAME___core::Demo::build(&mut ui).expect("build the demo");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, \
         Windows --features windows-backend, or macOS --features cocoa-backend"
    );
}
"#;

/// `new_example_pair(name, title?)` — scaffold a `gui_*`/`mock_*` pair.
pub fn new_example_pair(repo_root: &Path, arguments: &Value) -> ToolResult {
    let name = optional_str(arguments, "name")?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ToolError::InvalidArguments("name is required".to_owned()))?;
    validate_example_name(name)?;
    let title = optional_str(arguments, "title")?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| humanize(name));

    let gui = format!("gui_{name}");
    let mock = format!("mock_{name}");
    let core_path = repo_root
        .join("examples")
        .join("common")
        .join(format!("{name}_core.rs"));
    let gui_path = repo_root.join("examples").join(format!("{gui}.rs"));
    let mock_path = repo_root.join("examples").join(format!("{mock}.rs"));

    let fill = |template: &str| -> String {
        template
            .replace("__NAME__", name)
            .replace("__TITLE__", &title)
            .replace("__GUI__", &gui)
            .replace("__MOCK__", &mock)
            .replace("__CAMEL__", &camelize(name))
    };

    if let Some(parent) = core_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| ToolError::Io(format!("create {}: {err}", parent.display())))?;
    }
    write_new_file(&core_path, &fill(CORE_TEMPLATE))?;
    write_new_file(&gui_path, &fill(GUI_TEMPLATE))?;
    write_new_file(&mock_path, &fill(MOCK_TEMPLATE))?;

    let relative = |path: &PathBuf| {
        path.strip_prefix(repo_root)
            .map(|value| value.display().to_string().replace('\\', "/"))
            .unwrap_or_else(|_| path.display().to_string())
    };

    to_text(&json!({
        "created": [relative(&core_path), relative(&gui_path), relative(&mock_path)],
        "name": name,
        "title": title,
        "twin": { "gui": gui, "mock": mock },
        "next": [
            "cargo check --examples".to_string(),
            format!("cargo run --example {mock}"),
            format!("run the verification lanes: example_run:{mock}, check_examples, mcp_tests"),
        ],
        "checklist": [
            { "target": "scripts/run_mock_widget_examples.sh", "change": format!("add `{mock}` to the examples array so the mock runner lane covers it") },
            { "target": "scripts/run_widget_examples.sh", "change": format!("add `{gui}` to the native runner list (also run_widget_examples_headless.sh when it fits the headless set)") },
            { "target": "examples/common/{name}_core.rs", "change": "replace the placeholder demo with the real state, layout, and interactions (keep it backend-agnostic)" },
            { "target": "tests/functional_flow.rs", "change": "add coverage when the pair exercises a widget kind end to end" },
            { "target": "docs/widget-reference.md", "change": "link the example from the widget's section when the pair demonstrates one" },
            { "target": "docs/example-gallery.md", "change": "add the pair to the gallery table (captures land through the platform capture scripts)" },
            { "target": "docs/backlog.md", "change": "file or claim the row this example belongs to, and record the lanes you ran" },
        ],
        "verify": [
            "python scripts/check_example_coverage.py --report the wiring gaps this checklist covers",
            "run_lane check_examples — proves both entries compile (default features)",
            "run_lane example_run:<mock> — runs the headless walkthrough and reads its PASS/FAIL summary",
        ],
        "notes": [
            "Writes are confined to examples/; existing files are never overwritten (a second call is a typed conflict).",
            "The gui entry is feature-gated exactly like the other gui_* examples, so default-feature builds keep a fallback main().",
        ],
    }))
}

// ---------------------------------------------------------------------------
// new_widget_scaffold
// ---------------------------------------------------------------------------

/// `new_widget_scaffold(kind, widget?)` — the add-widget checklist as data.
pub fn new_widget_scaffold(_repo_root: &Path, arguments: &Value) -> ToolResult {
    let raw = optional_str(arguments, "kind")?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ToolError::InvalidArguments("kind is required (the new WidgetKind name)".to_owned())
        })?;
    let valid = raw.len() <= 40
        && raw.chars().next().is_some_and(|ch| ch.is_ascii_uppercase())
        && raw
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    if !valid {
        return Err(ToolError::InvalidArguments(
            "kind must be a CamelCase Rust identifier (for example Timeline)".to_owned(),
        ));
    }
    if abstractable_widget_types()
        .iter()
        .any(|kind| format!("{kind:?}") == raw)
    {
        return Err(ToolError::InvalidArguments(format!(
            "{raw} already exists; use widget_props({raw}) for its current surface"
        )));
    }
    let mut snake = String::new();
    for (index, ch) in raw.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if index > 0 {
                snake.push('_');
            }
            snake.push(ch.to_ascii_lowercase());
        } else {
            snake.push(ch);
        }
    }
    let example = format!("widget_{snake}");

    to_text(&json!({
        "kind": raw,
        "snake_name": snake,
        "example_pair": { "gui": format!("gui_{example}"), "mock": format!("mock_{example}") },
        "files": [
            {
                "path": "src/widgets.rs",
                "action": "Add the WidgetKind variant, then the ALL_KINDS entry (the guard-matrix test walks it).",
                "stub": format!("    {raw},"),
            },
            {
                "path": "src/widgets.rs",
                "action": "Add a WidgetProperty row only if the widget needs kind-restricted state; otherwise reuse an existing row or a universal setter.",
                "stub": format!("    /// <what it controls> (`{raw}`).\n    <PropertyName>,\n    // in applicable_kinds():\n    WidgetProperty::<PropertyName> => &[WidgetKind::{raw}],\n    // in operation():\n    WidgetProperty::<PropertyName> => \"set_<operation>\","),
            },
            {
                "path": "src/ui.rs",
                "action": "Add Ui::set_<x> only for new state; follow the require_property + backend-forward pattern.",
                "stub": "    pub fn set_<x>(&mut self, widget_id: WidgetId, <args>) -> GuiResult<()> {\n        let spec = self.require_property(widget_id, WidgetProperty::<PropertyName>)?;\n        spec.<field> = <value>;\n        self.backend.set_<x>(widget_id, <args>)\n    }".to_string(),
            },
            {
                "path": "src/backend/mock.rs",
                "action": "Implement the new set_* (and guard UnsupportedWidget when the property only applies to some kinds).",
                "stub": "fn set_<x>(&mut self, id: WidgetId, <args>) -> GuiResult<()> { /* store on the spec */ }",
            },
            {
                "path": "src/backend/linux_gtk.rs",
                "action": "Add the create_widget arm and wire GTK signals into the UiEvent queue; add set_* apply logic.",
                "stub": format!("WidgetKind::{raw} => {{ /* gtk::Widget mapping; see the add-widget skill table */ }}"),
            },
            {
                "path": "src/backend/windows_win32.rs",
                "action": "Add the create_widget arm, a default size, set_* apply logic, and a notification-code arm when the widget emits events.",
                "stub": format!("WidgetKind::{raw} => {{ /* Win32 control mapping */ }}"),
            },
            {
                "path": "tests/functional_flow.rs",
                "action": "Add the kind to functional_all_widget_kinds_create_attach_show (the test must enumerate every variant).",
                "stub": format!("// in the kinds list: WidgetKind::{raw},"),
            },
            {
                "path": "src/widgets.rs / src/ui.rs",
                "action": "Add unit tests for new setters: the positive path plus WidgetNotFound and UnsupportedWidget.",
                "stub": "#[test] fn set_<x>_rejects_other_kinds() { /* MockBackend::default(), Ui::new, create/attach/show */ }",
            },
            {
                "path": "examples/",
                "action": format!("Scaffold the pair with new_example_pair(name: \"{example}\") — it writes the core plus gui_/mock_ entries and returns the runner checklist."),
                "stub": format!("{{\"name\": \"{example}\"}}"),
            },
            {
                "path": "docs/widget-reference.md",
                "action": "Document the widget: creation, setters, events, backend notes.",
                "stub": "## <Widget>\n\n<one-paragraph mapping + setters + events>",
            },
            {
                "path": "docs/widget-expansion-roadmap.md",
                "action": "Mark the design row done (or add it first — the roadmap is the source of truth for new widgets).",
                "stub": "<!-- update the plan/status cell for this widget -->",
            },
            {
                "path": "README.md",
                "action": "Add the widget to the supported-widgets table.",
                "stub": format!("| {raw} | ✅ Mock · ✅ GTK · ✅ Win32 | <notes> |"),
            },
            {
                "path": "book/appendices/ap-a-widget-quick-reference.md",
                "action": "Add the kind to Appendix A (it enumerates every WidgetKind) and refresh the outline/polish log per the book-update skill.",
                "stub": format!("| `{raw}` | <one-line contract> |"),
            },
        ],
        "order": [
            "docs/widget-expansion-roadmap.md (design first — it is the source of truth)",
            "src/widgets.rs (kind + metadata)",
            "src/ui.rs (setters + guards)",
            "src/backend/mock.rs (Mock first)",
            "src/backend/linux_gtk.rs and src/backend/windows_win32.rs (parity gate)",
            "examples (pair via new_example_pair) + tests",
            "docs + README + book",
        ],
        "validate": [
            "cargo test",
            "cargo check --examples",
            "cargo check --features gtk-backend --lib",
            "cargo nextest run --profile ci",
            "run_lane gtk_lib_check / gtk_examples_check (Linux host)",
            "run_lane check_examples_win32 / lib_tests_win32 (Windows host)",
            "run_lane cocoa_cross_check (any host)",
            "run_lane check_examples, mock_tests, example_coverage when the tree is back green",
        ],
        "notes": [
            "This tool returns stubs and the ordered checklist; it writes nothing into src/ because every insertion is reviewed in context.",
            "The Cocoa lane is not yet part of the Mock + GTK + Win32 parity gate (see the cocoa-backend skill).",
            "Reuse existing UiEvent variants when semantics match; a new variant must be emitted by both native backends.",
        ],
    }))
}

// ---------------------------------------------------------------------------
// docs_lookup
// ---------------------------------------------------------------------------

/// Files and directories `docs_lookup` searches, in scan order.
const LOOKUP_ROOTS: &[&str] = &[
    "README.md",
    "AGENTS.md",
    "CONTRIBUTING.md",
    "prd.md",
    "docs",
    "book",
    ".github/skills",
];

fn collect_markdown(path: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 || out.len() >= 500 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let child = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if child.is_dir() {
            collect_markdown(&child, out, depth + 1);
        } else if child.extension().and_then(|ext| ext.to_str()) == Some("md") {
            out.push(child);
        }
    }
}

/// `docs_lookup(topic, limit?)` — heading-first markdown search.
pub fn docs_lookup(repo_root: &Path, arguments: &Value) -> ToolResult {
    let topic = optional_str(arguments, "topic")?
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ToolError::InvalidArguments(
                "topic is required (case-insensitive substring matched against headings and lines)"
                    .to_owned(),
            )
        })?;
    if topic.len() > 200 {
        return Err(ToolError::InvalidArguments(
            "topic must be 1..=200 characters".to_owned(),
        ));
    }
    let limit = match arguments.get("limit") {
        None | Some(Value::Null) => 20usize,
        Some(value) => value
            .as_u64()
            .filter(|value| (1..=50).contains(value))
            .map(|value| value as usize)
            .ok_or_else(|| ToolError::InvalidArguments("limit must be 1..=50".to_owned()))?,
    };
    let needle = topic.to_lowercase();

    let mut files: Vec<PathBuf> = Vec::new();
    for root in LOOKUP_ROOTS {
        let path = repo_root.join(root);
        if path.is_file() {
            files.push(path);
        } else if path.is_dir() {
            collect_markdown(&path, &mut files, 0);
        }
    }
    files.sort();

    let mut heading_matches = Vec::new();
    let mut body_matches = Vec::new();
    let mut total = 0usize;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let relative = file
            .strip_prefix(repo_root)
            .map(|value| value.display().to_string().replace('\\', "/"))
            .unwrap_or_else(|_| file.display().to_string());
        let mut heading = String::new();
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if let Some(title) = trimmed.strip_prefix('#') {
                heading = title.trim_start_matches('#').trim().to_owned();
                if heading.to_lowercase().contains(&needle) {
                    total += 1;
                    heading_matches.push(json!({
                        "file": relative,
                        "line": index + 1,
                        "heading": heading,
                        "excerpt": trimmed,
                    }));
                }
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.to_lowercase().contains(&needle) {
                total += 1;
                let excerpt: String = trimmed.chars().take(200).collect();
                body_matches.push(json!({
                    "file": relative,
                    "line": index + 1,
                    "heading": heading,
                    "excerpt": excerpt,
                }));
            }
        }
    }

    let mut matches = heading_matches;
    matches.append(&mut body_matches);
    let truncated = matches.len() > limit;
    matches.truncate(limit);

    to_text(&json!({
        "topic": topic,
        "scanned_files": files.len(),
        "total_matches": total,
        "returned": matches.len(),
        "truncated": truncated,
        "matches": matches,
        "notes": [
            "Heading matches come first; body matches carry their enclosing heading.",
            "Read a file in full with resources/read (ngrs://repo/<path>).",
        ],
    }))
}

// ---------------------------------------------------------------------------
// design_validate
// ---------------------------------------------------------------------------

/// Validates one `.ngrs-design.json` document through the library model
/// (MCP-006b-1, backlog B-533).
///
/// `native_gui_rs::design::json::load` runs the version gate, the structural
/// invariants (schema, ids, parentage, ordering), and the per-kind property
/// guards, so this tool is a thin shell: a valid document comes back with a
/// summary (schema/version/title/node count/kind histogram) and an invalid one
/// with the library's path-addressed errors, both as a normal result so an
/// agent can iterate on the document text. Only malformed *arguments* are tool
/// errors.
pub fn design_validate(repo_root: &Path, arguments: &Value) -> ToolResult {
    let _ = repo_root;
    let source = optional_str(arguments, "json")?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            ToolError::InvalidArguments(
                "json is required (the `.ngrs-design.json` document text)".to_owned(),
            )
        })?;
    if source.len() > 2_000_000 {
        return Err(ToolError::InvalidArguments(
            "json must be at most 2,000,000 bytes".to_owned(),
        ));
    }

    match native_gui_rs::design::json::load(source) {
        Ok(doc) => {
            let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
            for node in &doc.nodes {
                *kinds
                    .entry(native_gui_rs::design::json::kind_name(node.kind))
                    .or_default() += 1;
            }
            to_text(&json!({
                "valid": true,
                "errors": [],
                "summary": {
                    "schema": doc.schema,
                    "version": doc.version,
                    "title": doc.window.title,
                    "width": doc.window.width,
                    "height": doc.window.height,
                    "nodes": doc.nodes.len(),
                    "kinds": kinds,
                },
                "notes": [
                    "Paths in errors are document-relative (schema/version/nodes[i]...).",
                    "The model lives in native_gui_rs::design (B-484); generation is design_to_rust (B-534).",
                ],
            }))
        }
        Err(errors) => to_text(&json!({
            "valid": false,
            "errors": errors
                .iter()
                .map(|error| json!({ "path": error.path, "message": error.message }))
                .collect::<Vec<_>>(),
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Server;

    fn spec() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/ui_snippet_demo_spec.json"))
            .expect("fixture parses")
    }

    #[test]
    fn widget_props_reports_the_library_table_for_checkbox() {
        let repo = Server::default_repo_root();
        let payload = widget_props(&repo, &json!({ "kind": "checkbox" })).expect("props");
        let parsed: Value = serde_json::from_str(&payload).expect("JSON");
        assert_eq!(parsed["kind"], "Checkbox");
        let properties = parsed["properties"].as_array().expect("properties");
        assert!(properties
            .iter()
            .any(|entry| entry["setter"] == "set_checked"));
        assert!(
            !properties
                .iter()
                .any(|entry| entry["setter"] == "set_data_grid_rows"),
            "Checkbox must not report DataGrid-only setters: {properties:?}"
        );
        let universal = parsed["universal_properties"]
            .as_array()
            .expect("universal");
        assert!(universal.iter().any(|entry| entry["setter"] == "set_text"));
        assert_eq!(parsed["defaults"]["focusable"], true);
    }

    #[test]
    fn widget_props_rejects_unknown_and_missing_kinds() {
        let repo = Server::default_repo_root();
        let err = widget_props(&repo, &json!({ "kind": "Nope" })).expect_err("unknown");
        assert_eq!(err.kind(), "invalid_arguments");
        let err = widget_props(&repo, &json!({})).expect_err("missing");
        assert_eq!(err.kind(), "invalid_arguments");
    }

    /// Normalizes a text block's common leading indentation; the generator
    /// emits column-zero code, while the example indents it inside `main`.
    fn dedent(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let indent = lines
            .iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.len() - line.trim_start().len())
            .min()
            .unwrap_or(0);
        lines
            .iter()
            .map(|line| {
                if line.len() >= indent {
                    &line[indent..]
                } else {
                    line.trim_start()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn ui_snippet_reproduces_the_golden_example_block() {
        let code = ui_snippet_code(&spec()).expect("render");
        let example =
            std::fs::read_to_string(Server::default_repo_root().join("examples/dx_ui_snippet.rs"))
                .expect("golden example readable");
        let start = example
            .find("// >>> ui_snippet (generated)")
            .expect("start marker");
        let start = example[start..].find('\n').expect("marker line") + start + 1;
        let end = example
            .find("// <<< ui_snippet (generated)")
            .expect("end marker");
        let block = example[start..end].trim_end();
        assert_eq!(
            dedent(block),
            dedent(&code),
            "examples/dx_ui_snippet.rs is stale; regenerate it from the fixture with the ui_snippet tool"
        );
    }

    #[test]
    fn ui_snippet_validates_kinds_attrs_and_text() {
        // checked is only valid where the library says so.
        let err = ui_snippet_code(&json!({
            "title": "T",
            "children": [{ "kind": "Label", "text": "x", "checked": true }],
        }))
        .expect_err("checked on Label");
        assert_eq!(err.kind(), "invalid_arguments");

        // Text-bearing macro kinds require text.
        let err = ui_snippet_code(&json!({
            "title": "T",
            "children": [{ "kind": "Button" }],
        }))
        .expect_err("Button without text");
        assert!(err.message().contains("needs text"), "{err}");

        // Children only on the kind whose macro form recurses.
        let err = ui_snippet_code(&json!({
            "title": "T",
            "children": [{ "kind": "Label", "text": "x", "children": [] }],
        }))
        .expect_err("children on Label");
        assert!(err.message().contains("cannot nest children"), "{err}");

        // Unknown fields are refused, not ignored.
        let err = ui_snippet_code(&json!({
            "title": "T",
            "children": [{ "kind": "Label", "text": "x", "colour": "red" }],
        }))
        .expect_err("unknown field");
        assert!(err.message().contains("colour"), "{err}");
    }

    #[test]
    fn ui_snippet_emits_follow_ups_for_text_on_escape_hatch_kinds() {
        let code = ui_snippet_code(&json!({
            "title": "T",
            "children": [{ "kind": "DataGrid", "name": "grid", "text": "placeholder" }],
        }))
        .expect("render");
        assert!(code.contains("any grid: [WidgetKind::DataGrid],"), "{code}");
        assert!(
            code.contains("ui.set_text(grid, \"placeholder\")"),
            "{code}"
        );
    }

    #[test]
    fn new_example_pair_writes_three_files_and_refuses_overwrites() {
        let root = std::env::temp_dir().join(format!("ngrs-mcp-pair-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("examples")).expect("temp examples");

        let payload = new_example_pair(&root, &json!({ "name": "inspector" })).expect("pair");
        let parsed: Value = serde_json::from_str(&payload).expect("JSON");
        let created = parsed["created"].as_array().expect("created");
        assert_eq!(created.len(), 3);
        for path in created {
            let path = root.join(path.as_str().unwrap());
            assert!(path.is_file(), "{} missing", path.display());
            assert!(!std::fs::read_to_string(&path).unwrap().contains("__NAME__"));
        }
        let core = std::fs::read_to_string(root.join("examples/common/inspector_core.rs")).unwrap();
        assert!(core.contains("pub fn build<B: Backend>"));
        let checklist = parsed["checklist"].as_array().expect("checklist");
        assert!(checklist.iter().any(|entry| entry["target"]
            .as_str()
            .unwrap()
            .contains("run_mock_widget_examples.sh")));

        // Second call conflicts instead of overwriting.
        let err = new_example_pair(&root, &json!({ "name": "inspector" })).expect_err("conflict");
        assert_eq!(err.kind(), "conflict");

        // Bad names are refused before any write.
        for bad in ["Inspector", "gui_inspector", "1nspector", ""] {
            let err = new_example_pair(&root, &json!({ "name": bad })).expect_err("bad name");
            assert_eq!(err.kind(), "invalid_arguments", "{bad}");
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn new_widget_scaffold_returns_stubs_and_checklist() {
        let repo = Server::default_repo_root();
        let payload = new_widget_scaffold(&repo, &json!({ "kind": "Timeline" })).expect("scaffold");
        let parsed: Value = serde_json::from_str(&payload).expect("JSON");
        assert_eq!(parsed["snake_name"], "timeline");
        assert_eq!(parsed["example_pair"]["mock"], "mock_widget_timeline");
        let files = parsed["files"].as_array().expect("files");
        assert!(files.iter().any(|entry| entry["path"] == "src/widgets.rs"));
        assert!(files.iter().any(|entry| entry["path"] == "examples/"));
        assert!(parsed["order"].as_array().unwrap().len() >= 5);

        // Existing kinds and malformed names are refused.
        let err = new_widget_scaffold(&repo, &json!({ "kind": "Label" })).expect_err("exists");
        assert!(err.message().contains("already exists"), "{err}");
        let err = new_widget_scaffold(&repo, &json!({ "kind": "lowercase" })).expect_err("case");
        assert_eq!(err.kind(), "invalid_arguments");
    }

    #[test]
    fn docs_lookup_finds_headings_before_body_text() {
        let repo = Server::default_repo_root();
        let payload =
            docs_lookup(&repo, &json!({ "topic": "widget", "limit": 5 })).expect("lookup");
        let parsed: Value = serde_json::from_str(&payload).expect("JSON");
        assert!(parsed["total_matches"].as_u64().unwrap() > 0);
        assert_eq!(parsed["returned"], 5);
        let first = &parsed["matches"][0];
        assert!(first["file"].as_str().unwrap().ends_with(".md"));
        assert!(first["line"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn docs_lookup_rejects_empty_topics() {
        let repo = Server::default_repo_root();
        let err = docs_lookup(&repo, &json!({ "topic": "  " })).expect_err("empty");
        assert_eq!(err.kind(), "invalid_arguments");
        let err = docs_lookup(&repo, &json!({ "topic": "x", "limit": 0 })).expect_err("limit");
        assert_eq!(err.kind(), "invalid_arguments");
    }

    /// Round-trips a document built (and saved) by the library itself, so the
    /// tool's acceptance is exactly the library's: the same model the WYSIWYG
    /// example and `design_to_rust` consume.
    fn valid_design_json() -> String {
        let mut doc = native_gui_rs::design::document::DesignDocument::new("Tool test");
        let window = doc.window_node().expect("a new document owns a window").id;
        let mut label = native_gui_rs::design::document::DesignNode::new(
            native_gui_rs::design::document::NodeId(0),
            WidgetKind::Label,
            Some(window),
        );
        label.props.text = Some("Hello".to_owned());
        doc.add_node(label);
        native_gui_rs::design::json::save(&doc).expect("a valid document serializes")
    }

    #[test]
    fn design_validate_round_trips_a_library_document() {
        let result = design_validate(Path::new("."), &json!({ "json": valid_design_json() }))
            .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["valid"], true);
        assert_eq!(payload["errors"], json!([]));
        assert_eq!(payload["summary"]["title"], "Tool test");
        assert_eq!(payload["summary"]["nodes"], 2);
        assert_eq!(payload["summary"]["version"], 1);
        assert_eq!(payload["summary"]["kinds"]["Window"], 1);
        assert_eq!(payload["summary"]["kinds"]["Label"], 1);
    }

    #[test]
    fn design_validate_reports_path_addressed_errors() {
        let mut value: Value = serde_json::from_str(&valid_design_json()).expect("json");
        let duplicate = value["nodes"][1].clone();
        value["nodes"]
            .as_array_mut()
            .expect("nodes array")
            .push(duplicate);
        let result = design_validate(Path::new("."), &json!({ "json": value.to_string() }))
            .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["valid"], false);
        let errors = payload["errors"].as_array().expect("errors array");
        assert!(!errors.is_empty(), "a duplicate id is rejected");
        assert!(
            errors
                .iter()
                .all(|error| error["path"].as_str().is_some_and(|path| !path.is_empty())),
            "every error is path-addressed: {errors:?}"
        );
    }

    #[test]
    fn design_validate_rejects_missing_and_malformed_input() {
        let err = design_validate(Path::new("."), &json!({})).expect_err("missing json");
        assert_eq!(err.kind(), "invalid_arguments");
        let err = design_validate(Path::new("."), &json!({ "json": "   " })).expect_err("blank");
        assert_eq!(err.kind(), "invalid_arguments");

        let result =
            design_validate(Path::new("."), &json!({ "json": "{ not json" })).expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["valid"], false);
        assert_eq!(payload["errors"][0]["path"], "$");
    }
}
