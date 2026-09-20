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
//!   B-533).
//! - [`design_skeleton`] / [`design_to_rust`] — renders a valid document as a
//!   compiling app skeleton (window, layout containers, widget calls, id
//!   variables, event-route stub), refuses documents that fail validation
//!   with the same path-addressed errors, and reports props outside the
//!   covered subset instead of dropping them (MCP-006b-2, B-534). The
//!   committed golden example `examples/dx_design_skeleton.rs` is generated
//!   from `tools/mcp/tests/fixtures/design_to_rust_demo.json`; the unit test
//!   asserts equality, so the `check_examples` lane proves it compiles.
//! - [`design_scaffold`] / [`design_audit`] — seeds a valid empty document
//!   through the library serializer, and audits one against the deterministic
//!   builder rules (bounds, overlap, snap drift, minimum sizes, duplicate
//!   sibling z, contrast, missing accessible labels, node budget) with
//!   seeded-defect fixtures (MCP-008, B-486).
//!
//! Design decision (MCP-004 scope): the tools stay pure and low-maintenance —
//! both design tools are thin shells over the library so there is no second
//! schema to drift.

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

// ---------------------------------------------------------------------------
// design_to_rust
// ---------------------------------------------------------------------------

/// A rendered app skeleton plus the document props the covered subset cannot
/// express.
pub struct DesignSkeleton {
    /// The Rust skeleton (column-zero code; see the tool docs).
    pub code: String,
    /// Prop paths with no public `Ui::set_*` setter in the subset, reported
    /// instead of being dropped silently.
    pub unsupported: Vec<String>,
}

fn push_line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push('\n');
}

/// A Rust string literal for `value` (debug formatting escapes quotes,
/// backslashes, and newlines, so multi-line text stays one source line).
fn rust_literal(value: &str) -> String {
    format!("{value:?}")
}

/// `["a".to_owned(), "b".to_owned()]`-style list of owned strings (the
/// library's list setters take `&[String]`).
fn string_literals(items: &[String]) -> String {
    items
        .iter()
        .map(|item| format!("{}.to_owned()", rust_literal(item)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The variable a design node's code binds: the window is `window`, every
/// other node is `node_<document id>`.
fn design_node_var(node: &native_gui_rs::design::document::DesignNode) -> String {
    if node.kind == WidgetKind::Window {
        "window".to_owned()
    } else {
        format!("node_{}", node.id.0)
    }
}

/// Renders a valid design document as a compiling app skeleton
/// (MCP-006b-2, backlog B-534).
///
/// The covered subset is the design schema mapped through public `Ui` calls:
/// window title/size/background, absolute and flow placement, container
/// direction and scroll flags, text, checked, value, range, step, selected
/// index, and tab/list/grid items. Everything else lands in
/// [`DesignSkeleton::unsupported`] (path-addressed), so the agent sees what
/// the file contains but the skeleton does not build - never silently
/// dropped.
pub fn design_skeleton(doc: &native_gui_rs::design::document::DesignDocument) -> DesignSkeleton {
    use native_gui_rs::design::document::LayoutProps;

    let mut code = String::new();
    let mut unsupported: Vec<String> = Vec::new();

    push_line(
        &mut code,
        "// Generated by the ngrs-mcp `design_to_rust` tool (MCP-006b-2).",
    );
    push_line(
        &mut code,
        &format!(
            "// Source: {} - {} design node(s).",
            rust_literal(&doc.window.title),
            doc.nodes.len()
        ),
    );
    push_line(
        &mut code,
        "// Expected imports: native_gui_rs::{Backend, Color, ContainerDirection, GuiResult, Ui, UiEvent, WidgetId, WidgetKind}.",
    );
    push_line(
        &mut code,
        "// The skeleton covers the tool's documented subset; props it cannot express are",
    );
    push_line(
        &mut code,
        "// listed in the tool result's `unsupported` array.",
    );
    push_line(
        &mut code,
        "// `#[rustfmt::skip]` keeps the generated items byte-stable for the golden drift test;",
    );
    push_line(
        &mut code,
        "// drop the attributes once the skeleton becomes your own code.",
    );
    push_line(&mut code, "");
    push_line(
        &mut code,
        "/// Builds the document's widget tree; returns the root window id.",
    );
    push_line(&mut code, "#[rustfmt::skip]");
    push_line(
        &mut code,
        "pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {",
    );

    for node in &doc.nodes {
        push_line(
            &mut code,
            &format!(
                "    // DesignNode {} ({}).",
                node.id.0,
                native_gui_rs::design::json::kind_name(node.kind)
            ),
        );

        if node.kind == WidgetKind::Window {
            // The window's geometry and background come from the document's
            // `window` block, which is the schema's source of truth for it.
            push_line(
                &mut code,
                &format!(
                    "    let window = ui.create(WidgetKind::Window, Some({}))?;",
                    rust_literal(&doc.window.title)
                ),
            );
            push_line(
                &mut code,
                &format!(
                    "    ui.set_size(window, {}, {})?;",
                    doc.window.width, doc.window.height
                ),
            );
            if let Some(background) = doc.window.background {
                push_line(
                    &mut code,
                    &format!(
                        "    ui.set_background_color(window, Color::rgb({}, {}, {}))?;",
                        background.r, background.g, background.b
                    ),
                );
            }
            if node.props.text.is_some() {
                unsupported
                    .push("window.props.text (the window title lives in window.title)".to_owned());
            }
            continue;
        }

        let var = design_node_var(node);
        let text_arg = match &node.props.text {
            Some(text) => format!("Some({})", rust_literal(text)),
            None => "None".to_owned(),
        };
        push_line(
            &mut code,
            &format!(
                "    let {var} = ui.create(WidgetKind::{}, {text_arg})?;",
                native_gui_rs::design::json::kind_name(node.kind)
            ),
        );

        if let Some(parent) = node.parent {
            let parent_var = match doc.find_node(parent) {
                Some(parent) => design_node_var(parent),
                None => {
                    unsupported.push(format!(
                        "nodes[{}].parent (references missing node {})",
                        node.id.0, parent.0
                    ));
                    continue;
                }
            };
            push_line(&mut code, &format!("    ui.attach({parent_var}, {var})?;"));
        } else {
            unsupported.push(format!(
                "nodes[{}].parent (every non-window node needs a parent)",
                node.id.0
            ));
        }

        match &node.layout {
            LayoutProps::Absolute {
                x,
                y,
                width,
                height,
            } => {
                push_line(
                    &mut code,
                    &format!("    ui.set_position({var}, {x}, {y})?;"),
                );
                push_line(
                    &mut code,
                    &format!("    ui.set_size({var}, {width}, {height})?;"),
                );
            }
            LayoutProps::Flow {
                flex_direction,
                flex_grow,
                gap,
                padding,
                margin,
            } => {
                if let Some(direction) = flex_direction {
                    push_line(
                        &mut code,
                        &format!(
                            "    ui.set_container_direction({var}, ContainerDirection::{direction:?})?;"
                        ),
                    );
                }
                if *flex_grow != 0.0
                    || gap.0 != 0.0
                    || gap.1 != 0.0
                    || *padding != 0.0
                    || *margin != 0.0
                {
                    unsupported.push(format!(
                        "nodes[{}].layout.flow (gap/padding/margin/flex-grow have no runtime setter yet)",
                        node.id.0
                    ));
                }
            }
        }

        let props = &node.props;
        if let Some(direction) = props.container_direction {
            push_line(
                &mut code,
                &format!(
                    "    ui.set_container_direction({var}, ContainerDirection::{direction:?})?;"
                ),
            );
        }
        if props.container_scroll_vertical || props.container_scroll_horizontal {
            push_line(
                &mut code,
                &format!(
                    "    ui.set_container_scroll({var}, {}, {})?;",
                    props.container_scroll_vertical, props.container_scroll_horizontal
                ),
            );
        }
        if let Some(checked) = props.checked {
            push_line(
                &mut code,
                &format!("    ui.set_checked({var}, {checked})?;"),
            );
        }
        if let Some(value) = props.value {
            push_line(&mut code, &format!("    ui.set_value({var}, {value})?;"));
        }
        if let Some((min, max)) = props.range {
            push_line(
                &mut code,
                &format!("    ui.set_range({var}, {min}, {max})?;"),
            );
        }
        if let Some(step) = props.step {
            push_line(&mut code, &format!("    ui.set_step({var}, {step})?;"));
        }
        if let Some(index) = props.selected_index {
            push_line(
                &mut code,
                &format!("    ui.set_selected_index({var}, {index})?;"),
            );
        }
        if !props.tab_items.is_empty() {
            push_line(
                &mut code,
                &format!(
                    "    ui.set_tab_items({var}, &[{}])?;",
                    string_literals(&props.tab_items)
                ),
            );
        }
        if !props.data_list_items.is_empty() {
            push_line(
                &mut code,
                &format!(
                    "    ui.set_data_list_items({var}, &[{}])?;",
                    string_literals(&props.data_list_items)
                ),
            );
        }
        if !props.data_grid_rows.is_empty() {
            let rows = props
                .data_grid_rows
                .iter()
                .map(|row| format!("vec![{}]", string_literals(row)))
                .collect::<Vec<_>>()
                .join(", ");
            push_line(
                &mut code,
                &format!("    ui.set_data_grid_rows({var}, &[{rows}])?;"),
            );
        }
        if let Some(color) = props.background_color {
            push_line(
                &mut code,
                &format!(
                    "    ui.set_background_color({var}, Color::rgb({}, {}, {}))?;",
                    color.r, color.g, color.b
                ),
            );
        }
        for (prop, present) in [
            ("imageSource", props.image_source.is_some()),
            ("dateValue", props.date_value.is_some()),
            ("linkUrl", props.link_url.is_some()),
            ("splitRatio", props.split_ratio.is_some()),
            ("groupName", props.group_name.is_some()),
        ] {
            if present {
                unsupported.push(format!(
                    "nodes[{}].props.{prop} (outside the covered subset)",
                    node.id.0
                ));
            }
        }
    }

    push_line(&mut code, "");
    push_line(&mut code, "    Ok(window)");
    push_line(&mut code, "}");
    push_line(&mut code, "");
    push_line(
        &mut code,
        "/// Event-route stub: dispatch the app's events on the generated node ids.",
    );
    push_line(&mut code, "#[rustfmt::skip]");
    push_line(
        &mut code,
        "pub fn route<B: Backend>(_ui: &mut Ui<B>, _event: &UiEvent) -> GuiResult<()> {",
    );
    push_line(&mut code, "    // match _event {");
    push_line(
        &mut code,
        "    //     UiEvent::Clicked { widget_id } if *widget_id == node_3 => { /* TODO */ }",
    );
    push_line(&mut code, "    //     _ => {}");
    push_line(&mut code, "    // }");
    push_line(&mut code, "    Ok(())");
    push_line(&mut code, "}");

    DesignSkeleton { code, unsupported }
}

/// Emits a compiling app skeleton from one `.ngrs-design.json` document
/// (MCP-006b-2, backlog B-534).
///
/// Validation gates generation: a document that fails the library loader
/// comes back with `generated: false` and the same path-addressed errors as
/// `design_validate`, so an agent fixes the document instead of chasing
/// broken output. A valid document returns the skeleton, a widget summary,
/// and the path-addressed `unsupported` list.
pub fn design_to_rust(repo_root: &Path, arguments: &Value) -> ToolResult {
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
            let skeleton = design_skeleton(&doc);
            to_text(&json!({
                "generated": true,
                "code": skeleton.code,
                "summary": {
                    "title": doc.window.title,
                    "nodes": doc.nodes.len(),
                    "widgets": doc.nodes.len().saturating_sub(1),
                },
                "unsupported": skeleton.unsupported,
                "notes": [
                    "Paste the skeleton into an example (examples/dx_design_skeleton.rs is the generated golden sample) and call build(ui) once the Ui exists.",
                    "The skeleton covers the documented subset only; `unsupported` lists document props it cannot express, path-addressed.",
                    "Codegen tracks the public DX APIs; when a setter changes, regenerate the golden sample and this tool's tests.",
                ],
            }))
        }
        Err(errors) => to_text(&json!({
            "generated": false,
            "errors": errors
                .iter()
                .map(|error| json!({ "path": error.path, "message": error.message }))
                .collect::<Vec<_>>(),
            "notes": [
                "Generation is refused until the document passes the same validation design_validate reports.",
            ],
        })),
    }
}

// ---------------------------------------------------------------------------
// design_scaffold
// ---------------------------------------------------------------------------

/// The builder's edit grid in logical pixels (design doc §4.5); the audit
/// enforces it and `design_scaffold` seeds documents on it.
const SNAP_GRID: i32 = 8;

/// Minimum target size for interactive kinds (WCAG 2.2 SC 2.5.8, 24×24 CSS
/// px).
const MIN_TARGET: (i32, i32) = (24, 24);

/// Floor for non-interactive kinds: below one grid cell nothing renders
/// usefully in the editor.
const MIN_GRID_CELL: (i32, i32) = (8, 8);

/// Contrast the audit reports surfaces for. WCAG AAA normal text is 7:1; the
/// design schema v1 has no text-color property, so the audit flags
/// backgrounds where *neither* black nor white text can reach it (a band the
/// black-or-white pair leaves non-empty only above 4.58:1).
const CONTRAST_AAA: f64 = 7.0;

/// Largest window `design_scaffold` accepts, so a seed typo cannot mint a
/// nonsense document.
const MAX_SCAFFOLD_WINDOW: u32 = 16_384;

fn optional_u32(arguments: &Value, key: &str) -> Result<Option<u32>, ToolError> {
    match arguments.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .and_then(|raw| u32::try_from(raw).ok())
            .map(Some)
            .ok_or_else(|| ToolError::InvalidArguments(format!("{key} must be a u32 integer"))),
    }
}

/// Parses `#RGB` or `#RRGGBB` into the schema's RGB triple.
fn parse_hex_color(text: &str) -> Option<native_gui_rs::design::document::Rgb> {
    use native_gui_rs::design::document::Rgb;
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let hex = text.trim().strip_prefix('#')?;
    let bytes = hex.as_bytes();
    match bytes.len() {
        3 => Some(Rgb {
            r: nibble(bytes[0])? * 17,
            g: nibble(bytes[1])? * 17,
            b: nibble(bytes[2])? * 17,
        }),
        6 => {
            let pair = |index: usize| Some(nibble(bytes[index])? * 16 + nibble(bytes[index + 1])?);
            Some(Rgb {
                r: pair(0)?,
                g: pair(2)?,
                b: pair(4)?,
            })
        }
        _ => None,
    }
}

/// Seeds a valid, empty `.ngrs-design.json` document (MCP-008, backlog
/// B-486).
///
/// The seed is produced by the library's own
/// `native_gui_rs::design::json::save`, so it passes `design_validate` by
/// construction: there is no second schema to drift. Parameters: `title`
/// (default `WindowProps`'s `Untitled`), `width`/`height` (default 640×480,
/// accepted range 1..=16384), and `background` as `#RRGGBB`/`#RGB`. The root
/// `Window` node's rectangle always matches the window size, the way the
/// editor's placement keeps them in sync.
pub fn design_scaffold(_repo_root: &Path, arguments: &Value) -> ToolResult {
    use native_gui_rs::design::document::{DesignDocument, LayoutProps, WindowProps};

    let defaults = WindowProps::default();
    let title = optional_str(arguments, "title")?
        .map(str::to_owned)
        .unwrap_or(defaults.title);
    let width = optional_u32(arguments, "width")?.unwrap_or(defaults.width);
    let height = optional_u32(arguments, "height")?.unwrap_or(defaults.height);
    for (name, value) in [("width", width), ("height", height)] {
        if value == 0 || value > MAX_SCAFFOLD_WINDOW {
            return Err(ToolError::InvalidArguments(format!(
                "{name} must be between 1 and {MAX_SCAFFOLD_WINDOW}"
            )));
        }
    }
    let background = match optional_str(arguments, "background")? {
        Some(text) => Some(parse_hex_color(text).ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "background must be #RRGGBB or #RGB (got {text:?})"
            ))
        })?),
        None => None,
    };

    let mut doc = DesignDocument::new(&title);
    doc.window.width = width;
    doc.window.height = height;
    doc.window.background = background;
    if let Some(root) = doc.nodes.first_mut() {
        root.layout = LayoutProps::Absolute {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        };
    }

    let text = native_gui_rs::design::json::save(&doc).map_err(|errors| {
        ToolError::Io(format!(
            "the library refused the scaffold it just built: {errors:?}"
        ))
    })?;
    to_text(&json!({
        "document": text,
        "summary": {
            "schema": doc.schema,
            "version": doc.version,
            "title": doc.window.title,
            "width": width,
            "height": height,
            "background": background.map(|rgb| format!("#{:02X}{:02X}{:02X}", rgb.r, rgb.g, rgb.b)),
            "nodes": doc.nodes.len(),
        },
        "notes": [
            "The seed is serialized by native_gui_rs::design::json::save, so design_validate accepts it by construction; paste it into a .ngrs-design.json and grow it in the editor or with design_to_rust.",
            "Defaults mirror design::document::WindowProps: title \"Untitled\", 640x480, no background; width/height accept 1..=16384 and background accepts #RRGGBB or #RGB.",
            "The root Window node's rectangle always matches the window size, the way the editor's placement keeps them in sync.",
        ],
    }))
}

// ---------------------------------------------------------------------------
// design_audit
// ---------------------------------------------------------------------------

/// One deterministic `design_audit` finding.
struct AuditFinding {
    rule: &'static str,
    severity: &'static str,
    path: String,
    message: String,
}

fn note_finding(
    findings: &mut Vec<AuditFinding>,
    rule: &'static str,
    severity: &'static str,
    path: String,
    message: String,
) {
    findings.push(AuditFinding {
        rule,
        severity,
        path,
        message,
    });
}

/// Stable report order (the spike's rule list).
fn audit_rule_order(rule: &str) -> u8 {
    match rule {
        "out-of-bounds" => 0,
        "overlap" => 1,
        "snap-drift" => 2,
        "min-size" => 3,
        "duplicate-z" => 4,
        "contrast" => 5,
        "missing-label" => 6,
        "node-budget" => 7,
        _ => 8,
    }
}

/// Kinds a user targets directly, so WCAG 2.2 SC 2.5.8's 24×24 minimum
/// applies; containers, labels, separators, and images are exempt.
fn interactive_kind(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Button
            | WidgetKind::RadioButton
            | WidgetKind::Checkbox
            | WidgetKind::Slider
            | WidgetKind::SpinBox
            | WidgetKind::LinkLabel
            | WidgetKind::TextInput
            | WidgetKind::TextArea
            | WidgetKind::ComboBox
            | WidgetKind::DatePicker
            | WidgetKind::ListView
            | WidgetKind::TreeView
            | WidgetKind::DataList
            | WidgetKind::DataGrid
            | WidgetKind::Tabs
            | WidgetKind::SplitPane
            | WidgetKind::Canvas
            | WidgetKind::VulkanCanvas
    )
}

/// Kinds whose accessible name comes from `props.text` (schema v1 has no
/// separate name property, which is why the audit checks the text instead).
fn labeled_kind(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Button
            | WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::LinkLabel
            | WidgetKind::TextInput
            | WidgetKind::TextArea
    )
}

fn absolute_rect(
    layout: &native_gui_rs::design::document::LayoutProps,
) -> Option<(i32, i32, i32, i32)> {
    match layout {
        native_gui_rs::design::document::LayoutProps::Absolute {
            x,
            y,
            width,
            height,
        } => Some((*x, *y, *width, *height)),
        _ => None,
    }
}

/// WCAG relative luminance of one sRGB triple.
fn relative_luminance(rgb: native_gui_rs::design::document::Rgb) -> f64 {
    fn channel(value: u8) -> f64 {
        let scaled = f64::from(value) / 255.0;
        if scaled <= 0.039_28 {
            scaled / 12.92
        } else {
            ((scaled + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
}

fn contrast_ratio(a: f64, b: f64) -> f64 {
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

fn hex_color(rgb: native_gui_rs::design::document::Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb.r, rgb.g, rgb.b)
}

/// Findings available from the raw JSON alone: the loader refuses duplicate
/// sibling z and an over-budget node list, so an audit that only ever saw
/// *loadable* documents could never report either.
fn audit_raw(raw: &Value, findings: &mut Vec<AuditFinding>) {
    let Some(nodes) = raw.get("nodes").and_then(Value::as_array) else {
        return;
    };
    if nodes.len() > native_gui_rs::design::document::MAX_NODES {
        note_finding(
            findings,
            "node-budget",
            "error",
            "nodes".to_owned(),
            format!(
                "{} nodes exceed the schema budget of {}",
                nodes.len(),
                native_gui_rs::design::document::MAX_NODES
            ),
        );
    }

    let mut by_parent: BTreeMap<String, BTreeMap<u64, Vec<usize>>> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let Some(z) = node.get("z").and_then(Value::as_u64) else {
            continue;
        };
        let parent = node
            .get("parent")
            .map_or_else(|| "null".to_owned(), Value::to_string);
        by_parent
            .entry(parent)
            .or_default()
            .entry(z)
            .or_default()
            .push(index);
    }
    for (parent, z_values) in by_parent {
        for (z, indices) in z_values {
            for index in indices.iter().skip(1) {
                note_finding(
                    findings,
                    "duplicate-z",
                    "error",
                    format!("nodes[{index}].z"),
                    format!(
                        "z {z} is already used by a sibling under parent {parent}; sibling z must be unique, so the loader refuses this document"
                    ),
                );
            }
        }
    }
}

/// Findings that need the loaded model: geometry (bounds, overlap, snap,
/// minimum size), surfaces whose contrast cannot work with either text
/// polarity, and interactive kinds without a label to derive a name from.
fn audit_document(
    doc: &native_gui_rs::design::document::DesignDocument,
    findings: &mut Vec<AuditFinding>,
    flow_nodes: &mut usize,
) {
    let kind_name = native_gui_rs::design::json::kind_name;

    let mut rects: BTreeMap<native_gui_rs::design::document::NodeId, (i32, i32, i32, i32)> =
        BTreeMap::new();
    for node in &doc.nodes {
        if let Some(rect) = absolute_rect(&node.layout) {
            rects.insert(node.id, rect);
        }
    }

    for (index, node) in doc.nodes.iter().enumerate() {
        let Some((x, y, width, height)) = rects.get(&node.id).copied() else {
            *flow_nodes += 1;
            continue;
        };

        for (field, value) in [("x", x), ("y", y), ("width", width), ("height", height)] {
            if value % SNAP_GRID != 0 {
                let nearest =
                    ((f64::from(value) / f64::from(SNAP_GRID)).round() as i32) * SNAP_GRID;
                note_finding(
                    findings,
                    "snap-drift",
                    "warning",
                    format!("nodes[{index}].layout.{field}"),
                    format!(
                        "{field} {value} is off the {SNAP_GRID} px edit grid (nearest {nearest}); the editor snaps placements to the grid"
                    ),
                );
            }
        }

        let (min_width, min_height, policy) = if interactive_kind(node.kind) {
            (MIN_TARGET.0, MIN_TARGET.1, "WCAG 2.2 SC 2.5.8 target size")
        } else {
            (MIN_GRID_CELL.0, MIN_GRID_CELL.1, "grid-cell floor")
        };
        if width < min_width || height < min_height {
            note_finding(
                findings,
                "min-size",
                "warning",
                format!("nodes[{index}].layout"),
                format!(
                    "{} is {width}x{height}, below the {min_width}x{min_height} minimum ({policy})",
                    kind_name(node.kind)
                ),
            );
        }

        if let Some(parent_id) = node.parent {
            if let Some((px, py, pw, ph)) = rects.get(&parent_id).copied() {
                if x < px || y < py || x + width > px + pw || y + height > py + ph {
                    note_finding(
                        findings,
                        "out-of-bounds",
                        "error",
                        format!("nodes[{index}].layout"),
                        format!(
                            "node {} at ({x},{y}) {width}x{height} extends beyond parent node {} rect ({px},{py}) {pw}x{ph}",
                            node.id.0, parent_id.0
                        ),
                    );
                }
            }
        }

        if let Some(rgb) = node.props.background_color {
            let luminance = relative_luminance(rgb);
            let black = contrast_ratio(luminance, 0.0);
            let white = contrast_ratio(luminance, 1.0);
            if black < CONTRAST_AAA && white < CONTRAST_AAA {
                note_finding(
                    findings,
                    "contrast",
                    "warning",
                    format!("nodes[{index}].props.background_color"),
                    format!(
                        "background {} leaves neither black ({black:.2}:1) nor white ({white:.2}:1) text at {CONTRAST_AAA:.0}:1 AAA; use a darker or lighter surface",
                        hex_color(rgb)
                    ),
                );
            }
        }

        if labeled_kind(node.kind)
            && node
                .props
                .text
                .as_deref()
                .is_none_or(|text| text.trim().is_empty())
        {
            note_finding(
                findings,
                "missing-label",
                "warning",
                format!("nodes[{index}].props.text"),
                format!(
                    "{} has no text, so it exposes no accessible name (schema v1 has no name property)",
                    kind_name(node.kind)
                ),
            );
        }
    }

    if let Some(rgb) = doc.window.background {
        let luminance = relative_luminance(rgb);
        let black = contrast_ratio(luminance, 0.0);
        let white = contrast_ratio(luminance, 1.0);
        if black < CONTRAST_AAA && white < CONTRAST_AAA {
            note_finding(
                findings,
                "contrast",
                "warning",
                "window.background".to_owned(),
                format!(
                    "background {} leaves neither black ({black:.2}:1) nor white ({white:.2}:1) text at {CONTRAST_AAA:.0}:1 AAA; use a darker or lighter surface",
                    hex_color(rgb)
                ),
            );
        }
    }

    let mut by_parent: BTreeMap<Option<native_gui_rs::design::document::NodeId>, Vec<usize>> =
        BTreeMap::new();
    for (index, node) in doc.nodes.iter().enumerate() {
        if rects.contains_key(&node.id) {
            by_parent.entry(node.parent).or_default().push(index);
        }
    }
    for indices in by_parent.values() {
        for (offset, &left) in indices.iter().enumerate() {
            for &right in &indices[offset + 1..] {
                let a = rects[&doc.nodes[left].id];
                let b = rects[&doc.nodes[right].id];
                let overlap_x = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
                let overlap_y = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
                if overlap_x > 0 && overlap_y > 0 {
                    note_finding(
                        findings,
                        "overlap",
                        "warning",
                        format!("nodes[{right}].layout"),
                        format!(
                            "node {} overlaps sibling node {} by {overlap_x}x{overlap_y} px; separate them or make the stacking deliberate with z",
                            doc.nodes[right].id.0, doc.nodes[left].id.0
                        ),
                    );
                }
            }
        }
    }
}

/// Audit policy, stated once (the output carries it so callers never have to
/// reverse-engineer a finding).
const AUDIT_NOTES: &[&str] = &[
    "Rules: out-of-bounds, overlap, snap-drift, min-size, duplicate-z, contrast, missing-label, node-budget.",
    "snap-drift: the editor's 8 px edit grid (design doc §4.5); x/y/width/height must be multiples of 8.",
    "min-size: interactive kinds need 24x24 (WCAG 2.2 SC 2.5.8); other kinds need one 8 px grid cell.",
    "contrast: schema v1 has no text-color property, so the audit reports backgrounds where neither black nor white text reaches 7:1 (WCAG AAA).",
    "missing-label: interactive kinds whose accessible name is props.text, flagged when it is empty or missing.",
    "duplicate-z and node-budget come from the raw JSON because the loader refuses those documents; an audit that only saw loadable files could never report them.",
    "Load errors are reported next to the findings: design_validate is the loading gate, design_to_rust is codegen.",
];

/// Audits one `.ngrs-design.json` document against the deterministic rule set
/// (MCP-008, backlog B-486).
///
/// Unlike `design_validate`/`design_to_rust`, this tool never refuses a
/// document: malformed JSON, loader-rejected structure, and audit findings
/// all come back as data (`valid`, `loadErrors`, `findings`) so an agent can
/// fix the file in one pass. Model-based rules need the library loader to
/// accept the document; the raw-JSON rules (duplicate sibling z, node budget)
/// run regardless, and flow-layout nodes are excluded from the geometry
/// rules (their final rectangles come from the layout engine), which the
/// summary reports as `flowLayoutNodes`.
pub fn design_audit(_repo_root: &Path, arguments: &Value) -> ToolResult {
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

    let raw: Value = match serde_json::from_str(source) {
        Ok(raw) => raw,
        Err(err) => {
            return to_text(&json!({
                "valid": false,
                "findings": [],
                "summary": { "nodes": 0, "findings": 0, "byRule": {}, "flowLayoutNodes": 0 },
                "loadErrors": [{
                    "path": "$",
                    "message": format!("invalid JSON near line {} column {}: {err}", err.line(), err.column()),
                }],
                "notes": AUDIT_NOTES,
            }));
        }
    };

    let mut findings: Vec<AuditFinding> = Vec::new();
    audit_raw(&raw, &mut findings);

    let mut flow_nodes = 0usize;
    let mut valid = true;
    let mut load_errors: Vec<Value> = Vec::new();
    match native_gui_rs::design::json::load(source) {
        Ok(doc) => audit_document(&doc, &mut findings, &mut flow_nodes),
        Err(errors) => {
            valid = false;
            load_errors = errors
                .iter()
                .map(|error| json!({ "path": error.path, "message": error.message }))
                .collect();
        }
    }

    findings.sort_by_key(|finding| (audit_rule_order(finding.rule), finding.path.clone()));
    let mut by_rule: BTreeMap<&'static str, usize> = BTreeMap::new();
    for finding in &findings {
        *by_rule.entry(finding.rule).or_default() += 1;
    }
    let node_count = raw
        .get("nodes")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);

    to_text(&json!({
        "valid": valid,
        "findings": findings
            .iter()
            .map(|finding| json!({
                "rule": finding.rule,
                "severity": finding.severity,
                "path": finding.path,
                "message": finding.message,
            }))
            .collect::<Vec<_>>(),
        "summary": {
            "nodes": node_count,
            "findings": findings.len(),
            "byRule": by_rule,
            "flowLayoutNodes": flow_nodes,
        },
        "loadErrors": load_errors,
        "notes": AUDIT_NOTES,
    }))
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

    fn design_to_rust_fixture() -> &'static str {
        include_str!("../tests/fixtures/design_to_rust_demo.json")
    }

    /// The `design_to_rust` golden acceptance: the committed example block is
    /// exactly what the tool generates for the committed fixture, so the
    /// default-feature `cargo check --examples` lane proves the generator's
    /// output compiles unmodified.
    #[test]
    fn design_to_rust_generates_the_golden_example_block() {
        let result = design_to_rust(Path::new("."), &json!({ "json": design_to_rust_fixture() }))
            .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["generated"], true);
        assert_eq!(payload["summary"]["title"], "Design to Rust demo");
        assert_eq!(payload["summary"]["nodes"], 11);
        assert_eq!(payload["unsupported"], json!([]));

        let code = payload["code"].as_str().expect("code string");
        let example = std::fs::read_to_string(
            Server::default_repo_root().join("examples/dx_design_skeleton.rs"),
        )
        .expect("golden example readable");
        let start = example
            .find("// >>> design_to_rust (generated)")
            .expect("start marker");
        let start = example[start..].find('\n').expect("marker line") + start + 1;
        let end = example
            .find("// <<< design_to_rust (generated)")
            .expect("end marker");
        let block = example[start..end].trim();
        assert_eq!(
            block,
            code.trim(),
            "examples/dx_design_skeleton.rs is stale; regenerate it with the design_to_rust tool"
        );
    }

    /// Generation is refused for documents the loader rejects, with the same
    /// path-addressed errors `design_validate` reports.
    #[test]
    fn design_to_rust_refuses_invalid_documents() {
        let err = design_to_rust(Path::new("."), &json!({})).expect_err("missing json");
        assert_eq!(err.kind(), "invalid_arguments");

        let result =
            design_to_rust(Path::new("."), &json!({ "json": "{ not json" })).expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["generated"], false);
        assert_eq!(payload["errors"][0]["path"], "$");

        let mut value: Value = serde_json::from_str(design_to_rust_fixture()).expect("json");
        value["nodes"][0]["kind"] = json!("FooBar");
        let result = design_to_rust(Path::new("."), &json!({ "json": value.to_string() }))
            .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["generated"], false);
        assert!(
            payload["errors"]
                .as_array()
                .expect("errors array")
                .iter()
                .any(|error| error["path"]
                    .as_str()
                    .is_some_and(|path| path.contains("kind"))),
            "the unknown kind is path-addressed: {:?}",
            payload["errors"]
        );
    }

    /// Props outside the covered subset are reported path-addressed instead
    /// of being dropped from the skeleton.
    #[test]
    fn design_to_rust_reports_unsupported_props() {
        let mut value: Value = serde_json::from_str(design_to_rust_fixture()).expect("json");
        let nodes = value["nodes"].as_array_mut().expect("nodes array");
        let mut link = nodes[2].clone();
        link["id"] = json!(99);
        link["kind"] = json!("LinkLabel");
        link["z"] = json!(99);
        link["props"]["text"] = json!("Docs");
        link["props"]["linkUrl"] = json!("https://example.com");
        nodes.push(link);

        let result = design_to_rust(Path::new("."), &json!({ "json": value.to_string() }))
            .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["generated"], true);
        let unsupported = payload["unsupported"]
            .as_array()
            .expect("unsupported array");
        assert!(
            unsupported
                .iter()
                .any(|entry| entry.as_str().is_some_and(|text| text.contains("linkUrl"))),
            "the unsupported prop is reported: {unsupported:?}"
        );
        let code = payload["code"].as_str().expect("code string");
        assert!(
            code.contains("WidgetKind::LinkLabel"),
            "the node is still part of the skeleton"
        );
        assert!(
            !code.contains("linkUrl"),
            "the skeleton never pretends to set an unsupported prop"
        );
    }

    fn audit_fixture(name: &str) -> &'static str {
        match name {
            "clean" => include_str!("../tests/fixtures/design_audit_clean.json"),
            "defects" => include_str!("../tests/fixtures/design_audit_defects.json"),
            "duplicate-z" => include_str!("../tests/fixtures/design_audit_duplicate_z.json"),
            other => panic!("unknown audit fixture {other}"),
        }
    }

    fn audit_payload(name: &str) -> Value {
        let result =
            design_audit(Path::new("."), &json!({ "json": audit_fixture(name) })).expect("result");
        serde_json::from_str(&result).expect("json")
    }

    /// The scaffold's acceptance is the library's own: the seed it returns
    /// loads through the same loader `design_validate` uses, and the audit
    /// finds nothing in it.
    #[test]
    fn design_scaffold_seeds_a_valid_document() {
        let result = design_scaffold(Path::new("."), &json!({})).expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        let document = payload["document"].as_str().expect("document text");
        let doc = native_gui_rs::design::json::load(document).expect("the seed always loads");
        assert_eq!(doc.window.title, "Untitled");
        assert_eq!((doc.window.width, doc.window.height), (640, 480));
        assert_eq!(doc.nodes.len(), 1);
        assert_eq!(payload["summary"]["schema"], "ngrs-design");
        assert_eq!(payload["summary"]["version"], 1);
        assert_eq!(payload["summary"]["nodes"], 1);

        let audit =
            design_audit(Path::new("."), &json!({ "json": document })).expect("tool result");
        let audit: Value = serde_json::from_str(&audit).expect("json");
        assert_eq!(audit["valid"], true);
        assert_eq!(audit["findings"], json!([]));

        let result = design_scaffold(
            Path::new("."),
            &json!({
                "title": "Seed",
                "width": 800,
                "height": 600,
                "background": "#102040",
            }),
        )
        .expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["summary"]["background"], "#102040");
        let document = payload["document"].as_str().expect("document text");
        let doc = native_gui_rs::design::json::load(document).expect("loads");
        assert_eq!(doc.window.title, "Seed");
        assert_eq!((doc.window.width, doc.window.height), (800, 600));
        assert_eq!(
            doc.window.background,
            Some(native_gui_rs::design::document::Rgb {
                r: 0x10,
                g: 0x20,
                b: 0x40
            })
        );
        assert_eq!(
            doc.nodes[0].layout,
            native_gui_rs::design::document::LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: 800,
                height: 600
            },
            "the root rectangle tracks the window size"
        );
        let audit =
            design_audit(Path::new("."), &json!({ "json": document })).expect("tool result");
        let audit: Value = serde_json::from_str(&audit).expect("json");
        assert_eq!(audit["findings"], json!([]), "a dark seed audits clean");
    }

    /// Argument problems are tool errors; a scaffold that silently accepted
    /// them would mint documents the editor cannot open.
    #[test]
    fn design_scaffold_rejects_bad_arguments() {
        for arguments in [
            json!({ "background": "blue" }),
            json!({ "background": "#12345" }),
            json!({ "width": 0 }),
            json!({ "height": 20000 }),
            json!({ "width": "wide" }),
        ] {
            let err = design_scaffold(Path::new("."), &arguments).expect_err("rejected");
            assert_eq!(err.kind(), "invalid_arguments", "for {arguments}");
        }
    }

    /// The clean fixture is the golden acceptance: a hand-placed document on
    /// the grid, in bounds, labelled, and without overlap audits as empty.
    #[test]
    fn design_audit_clean_fixture_reports_nothing() {
        let payload = audit_payload("clean");
        assert_eq!(payload["valid"], true);
        assert_eq!(payload["loadErrors"], json!([]));
        assert_eq!(payload["findings"], json!([]));
        assert_eq!(payload["summary"]["nodes"], 4);
        assert_eq!(payload["summary"]["byRule"], json!({}));
        assert_eq!(payload["summary"]["flowLayoutNodes"], 0);
    }

    /// The seeded-defect fixture carries exactly one violation per loadable
    /// rule, path-addressed, so a rule regression fails with the rule name.
    #[test]
    fn design_audit_defects_fixture_flags_each_rule() {
        let payload = audit_payload("defects");
        assert_eq!(payload["valid"], true, "the defect document still loads");
        assert_eq!(payload["loadErrors"], json!([]));
        let findings = payload["findings"].as_array().expect("findings array");
        let observed = findings
            .iter()
            .map(|finding| {
                (
                    finding["rule"].as_str().expect("rule"),
                    finding["severity"].as_str().expect("severity"),
                    finding["path"].as_str().expect("path"),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            observed,
            vec![
                ("out-of-bounds", "error", "nodes[3].layout"),
                ("overlap", "warning", "nodes[2].layout"),
                ("snap-drift", "warning", "nodes[4].layout.x"),
                ("min-size", "warning", "nodes[5].layout"),
                ("contrast", "warning", "nodes[6].props.background_color"),
                ("missing-label", "warning", "nodes[7].props.text"),
            ],
            "one finding per seeded rule, in report order"
        );
        for finding in findings {
            let message = finding["message"].as_str().expect("message");
            assert!(!message.is_empty(), "findings explain themselves");
        }
        assert_eq!(
            payload["summary"]["byRule"],
            json!({
                "contrast": 1,
                "min-size": 1,
                "missing-label": 1,
                "out-of-bounds": 1,
                "overlap": 1,
                "snap-drift": 1,
            })
        );
    }

    /// The raw-JSON rules cover documents the loader refuses, which is what
    /// makes the audit useful on a broken file: `design_validate` explains
    /// why it will not open, the audit still names the stacking collision.
    #[test]
    fn design_audit_reports_rules_the_loader_refuses() {
        let payload = audit_payload("duplicate-z");
        assert_eq!(payload["valid"], false);
        assert_eq!(payload["loadErrors"][0]["path"], "nodes[2].z");
        assert_eq!(
            payload["findings"],
            json!([{
                "rule": "duplicate-z",
                "severity": "error",
                "path": "nodes[2].z",
                "message": "z 0 is already used by a sibling under parent 1; sibling z must be unique, so the loader refuses this document",
            }])
        );

        let mut nodes = Vec::new();
        for id in 1..=native_gui_rs::design::document::MAX_NODES + 1 {
            nodes.push(json!({
                "id": id,
                "kind": "Label",
                "parent": null,
                "props": { "text": "row" },
                "layout": {"absolute": {"x": 0, "y": 0, "width": 32, "height": 16}},
                "z": id,
            }));
        }
        let over_budget = json!({
            "schema": "ngrs-design",
            "version": 1,
            "window": {"title": "Budget", "width": 640, "height": 480},
            "nodes": nodes,
        })
        .to_string();
        let result = design_audit(Path::new("."), &json!({ "json": over_budget })).expect("result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["valid"], false);
        assert_eq!(
            payload["summary"]["byRule"],
            json!({ "node-budget": 1 }),
            "unique z per sibling group keeps the other raw rule quiet"
        );
        assert_eq!(payload["findings"][0]["path"], "nodes");
    }

    /// Malformed input is reported, not refused: an agent iterating on a
    /// document gets the parse error plus the policy in one response.
    #[test]
    fn design_audit_reports_malformed_input() {
        let err = design_audit(Path::new("."), &json!({})).expect_err("missing json");
        assert_eq!(err.kind(), "invalid_arguments");
        let err = design_audit(Path::new("."), &json!({ "json": "   " })).expect_err("blank");
        assert_eq!(err.kind(), "invalid_arguments");
        let err = design_audit(Path::new("."), &json!({ "json": "x".repeat(2_000_001) }))
            .expect_err("oversized");
        assert_eq!(err.kind(), "invalid_arguments");

        let result =
            design_audit(Path::new("."), &json!({ "json": "{ not json" })).expect("tool result");
        let payload: Value = serde_json::from_str(&result).expect("json");
        assert_eq!(payload["valid"], false);
        assert_eq!(payload["findings"], json!([]));
        assert_eq!(payload["loadErrors"][0]["path"], "$");
        assert!(
            payload["notes"]
                .as_array()
                .is_some_and(|notes| !notes.is_empty()),
            "the policy travels with every response"
        );
    }
}
