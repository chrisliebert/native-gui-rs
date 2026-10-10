//! Authoring and scaffolding tools (MCP-004): `widget_props`, `ui_snippet`,
//! and `new_example_pair`.
//!
//! All three are **pure**: they answer from library metadata and the
//! checkout, and return text the caller applies — no file writes. The design
//! tools (`design_validate`, `design_to_rust`) live in [`crate::design`].
//!
//! - `widget_props` reads the [`native_gui::WidgetProperty`] table: the
//!   single source of truth behind every `Ui::set_*` kind guard.
//! - `ui_snippet` generates `ui!` (DX-006), `Node` (dynamic trees), and
//!   `Bindings` (DX-005) code whose attribute vocabulary is validated against
//!   the same property table.
//! - `new_example_pair` emits `gui_<name>` / `mock_<name>` skeletons plus the
//!   runner and doc checklist that `scripts/check_example_coverage.py`
//!   enforces.

use std::path::Path;

use native_gui::{WidgetKind, WidgetProperty};
use serde_json::{json, Value};

use crate::design;
use crate::{optional_str, to_text, ToolError, ToolResult, EXAMPLES_DIR};

/// Properties with no kind restriction (documented in `WidgetProperty`):
/// lane mapping limits may still raise `UnsupportedCapability`, but no
/// `UnsupportedWidget` kind guard rejects them.
const UNIVERSAL_OPERATIONS: &[&str] = &[
    "set_text",
    "set_size",
    "set_position",
    "set_background_color",
    "set_enabled",
    "set_tooltip",
];

fn property_names() -> Vec<String> {
    WidgetProperty::ALL
        .iter()
        .map(|property| format!("{property:?}"))
        .collect()
}

fn property_kinds(property: WidgetProperty) -> Vec<String> {
    property
        .applicable_kinds()
        .iter()
        .copied()
        .map(design::kind_name)
        .collect()
}

fn find_property(name: &str) -> Option<WidgetProperty> {
    WidgetProperty::ALL
        .iter()
        .copied()
        .find(|property| format!("{property:?}") == name)
}

fn find_kind(name: &str) -> Option<WidgetKind> {
    design::kind_from_str(name)
}

/// Tool: `widget_props` — the property applicability matrix.
pub(crate) fn widget_props(arguments: &Value) -> ToolResult {
    let kind_filter = optional_str(arguments, "kind")?;
    let property_filter = optional_str(arguments, "property")?;

    let kind = match kind_filter {
        Some(name) => Some(find_kind(name).ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "unknown widget kind `{name}`; call widget_catalog for the full list"
            ))
        })?),
        None => None,
    };
    let property = match property_filter {
        Some(name) => Some(find_property(name).ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "unknown property `{name}`; known properties: {}",
                property_names().join(", ")
            ))
        })?),
        None => None,
    };

    let rows: Vec<Value> = WidgetProperty::ALL
        .iter()
        .copied()
        .filter(|candidate| property.is_none_or(|wanted| *candidate == wanted))
        .map(|property| {
            json!({
                "name": format!("{property:?}"),
                "operation": property.operation(),
                "kinds": property_kinds(property),
            })
        })
        .collect();

    let mut payload = json!({
        "count": rows.len(),
        "properties": rows,
        "universal": {
            "operations": UNIVERSAL_OPERATIONS,
            "note": "No kind restriction is encoded in WidgetProperty; a lane that cannot map a valid property reports UnsupportedCapability instead.",
        },
    });

    if let Some(kind) = kind {
        let name = design::kind_name(kind);
        let applicable: Vec<String> = WidgetProperty::ALL
            .iter()
            .filter(|property| property.supports(kind))
            .map(|property| format!("{property:?}"))
            .collect();
        let applicable_operations: Vec<&'static str> = WidgetProperty::ALL
            .iter()
            .filter(|property| property.supports(kind))
            .map(|property| property.operation())
            .collect();
        payload["kind"] = json!(name);
        payload["applicable"] = json!(applicable);
        payload["applicable_operations"] = json!(applicable_operations);
    }
    to_text(&payload)
}

// ---------------------------------------------------------------------------
// ui_snippet
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, PartialEq)]
struct Attrs {
    size: Option<(i32, i32)>,
    tooltip: Option<String>,
    enabled: Option<bool>,
    checked: Option<bool>,
    value: Option<i32>,
    direction: Option<&'static str>,
    gap: Option<i32>,
    padding: Option<i32>,
    bg: Option<(u8, u8, u8)>,
}

#[derive(Debug, Clone, PartialEq)]
struct SnippetNode {
    id: String,
    kind: WidgetKind,
    text: Option<String>,
    attrs: Attrs,
    children: Vec<SnippetNode>,
}

fn snippet_arg<'a>(arguments: &'a Value, key: &str) -> Result<&'a Value, ToolError> {
    arguments.get(key).ok_or_else(|| {
        ToolError::InvalidArguments(format!("missing `{key}`; see the tool's input schema"))
    })
}

fn snippet_str(
    map: &serde_json::Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<Option<String>, ToolError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(ToolError::InvalidArguments(format!(
            "{path}.{key} must be a string"
        ))),
    }
}

fn snippet_bool(
    map: &serde_json::Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<Option<bool>, ToolError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(ToolError::InvalidArguments(format!(
            "{path}.{key} must be a boolean"
        ))),
    }
}

fn snippet_i32(
    map: &serde_json::Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<Option<i32>, ToolError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .map(Some)
            .ok_or_else(|| {
                ToolError::InvalidArguments(format!("{path}.{key} must be a 32-bit integer"))
            }),
    }
}

fn attrs_of(map: &serde_json::Map<String, Value>, path: &str) -> Result<Attrs, ToolError> {
    let allowed = [
        "size",
        "tooltip",
        "enabled",
        "checked",
        "value",
        "direction",
        "gap",
        "padding",
        "bg",
    ];
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.{key} is not a known attribute (known: {})",
                allowed.join(", ")
            )));
        }
    }
    let mut attrs = Attrs {
        tooltip: snippet_str(map, "tooltip", path)?,
        enabled: snippet_bool(map, "enabled", path)?,
        checked: snippet_bool(map, "checked", path)?,
        value: snippet_i32(map, "value", path)?,
        gap: snippet_i32(map, "gap", path)?,
        padding: snippet_i32(map, "padding", path)?,
        ..Attrs::default()
    };
    if let Some(size) = map.get("size") {
        let pair = size
            .as_array()
            .filter(|items| items.len() == 2)
            .ok_or_else(|| {
                ToolError::InvalidArguments(format!("{path}.size must be [width, height]"))
            })?;
        let number = |value: &Value, axis: &str| -> Result<i32, ToolError> {
            value
                .as_i64()
                .and_then(|number| i32::try_from(number).ok())
                .ok_or_else(|| {
                    ToolError::InvalidArguments(format!("{path}.size {axis} must be an integer"))
                })
        };
        attrs.size = Some((number(&pair[0], "width")?, number(&pair[1], "height")?));
    }
    if let Some(direction) = map.get("direction") {
        attrs.direction = match direction.as_str() {
            Some("vertical") => Some("vertical"),
            Some("horizontal") => Some("horizontal"),
            _ => {
                return Err(ToolError::InvalidArguments(format!(
                    "{path}.direction must be \"vertical\" or \"horizontal\""
                )))
            }
        };
    }
    if let Some(bg) = map.get("bg") {
        let (r, g, b) = match bg {
            Value::Array(channels) if channels.len() == 3 => {
                let channel = |index: usize| -> Result<u8, ToolError> {
                    channels[index]
                        .as_u64()
                        .and_then(|number| u8::try_from(number).ok())
                        .ok_or_else(|| {
                            ToolError::InvalidArguments(format!(
                                "{path}.bg[{index}] must be 0..=255"
                            ))
                        })
                };
                (channel(0)?, channel(1)?, channel(2)?)
            }
            Value::Object(channels) => {
                let channel = |key: &str| -> Result<u8, ToolError> {
                    channels
                        .get(key)
                        .and_then(Value::as_u64)
                        .and_then(|number| u8::try_from(number).ok())
                        .ok_or_else(|| {
                            ToolError::InvalidArguments(format!("{path}.bg.{key} must be 0..=255"))
                        })
                };
                (channel("r")?, channel("g")?, channel("b")?)
            }
            _ => {
                return Err(ToolError::InvalidArguments(format!(
                    "{path}.bg must be [r, g, b] or {{ \"r\": .., \"g\": .., \"b\": .. }}"
                )))
            }
        };
        attrs.bg = Some((r, g, b));
    }
    Ok(attrs)
}

fn is_rust_ident(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while", "yield",
    ];
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first == '_')
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        && !KEYWORDS.contains(&name)
}

fn auto_id(kind: WidgetKind) -> String {
    let mut name = String::new();
    for (index, ch) in design::kind_name(kind).chars().enumerate() {
        if ch.is_ascii_uppercase() && index > 0 {
            name.push('_');
        }
        name.push(ch.to_ascii_lowercase());
    }
    name
}

fn snippet_node_of(
    value: &Value,
    path: &str,
    allocated: &mut Vec<String>,
) -> Result<SnippetNode, ToolError> {
    let map = value
        .as_object()
        .ok_or_else(|| ToolError::InvalidArguments(format!("{path} must be a JSON object")))?;
    for key in map.keys() {
        if !["id", "kind", "text", "attrs", "children"].contains(&key.as_str()) {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.{key} is not a known node field (known: id, kind, text, attrs, children)"
            )));
        }
    }
    let kind_name = match map.get("kind") {
        None => {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.kind is required (an exact WidgetKind name)"
            )))
        }
        Some(value) => value
            .as_str()
            .ok_or_else(|| ToolError::InvalidArguments(format!("{path}.kind must be a string")))?,
    };
    let kind = find_kind(kind_name).ok_or_else(|| {
        ToolError::InvalidArguments(format!(
            "{path}.kind: unknown widget kind `{kind_name}`; call widget_catalog for the full list"
        ))
    })?;

    let mut id = match snippet_str(map, "id", path)? {
        Some(id) => id,
        None => auto_id(kind),
    };
    if !is_rust_ident(&id) {
        return Err(ToolError::InvalidArguments(format!(
            "{path}.id: `{id}` is not a usable Rust variable name"
        )));
    }
    let base = id.clone();
    let mut suffix = 2;
    while allocated.contains(&id) {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    allocated.push(id.clone());

    let text = snippet_str(map, "text", path)?;
    if text.is_some() && !design::text_capable(kind) {
        return Err(ToolError::InvalidArguments(format!(
            "{path}.text: {} does not carry text (text-capable kinds: Window, Label, Button, TextInput, TextArea, GroupBox, Checkbox, RadioButton, LinkLabel, FileChooserDialog, AlertDialog)",
            design::kind_name(kind)
        )));
    }

    let attrs = match map.get("attrs") {
        None | Some(Value::Null) => Attrs::default(),
        Some(value) => attrs_of(
            value.as_object().ok_or_else(|| {
                ToolError::InvalidArguments(format!("{path}.attrs must be a JSON object"))
            })?,
            &format!("{path}.attrs"),
        )?,
    };

    // Attribute/kind compatibility comes from the same table `widget_props`
    // serves, so the generator cannot drift from the runtime guards.
    let require =
        |present: bool, attribute: &str, property: WidgetProperty| -> Result<(), ToolError> {
            if present && !property.supports(kind) {
                let kinds: Vec<String> = property_kinds(property);
                return Err(ToolError::InvalidArguments(format!(
                    "{path}.attrs.{attribute}: {} does not support {} (supported kinds: {})",
                    design::kind_name(kind),
                    property.operation(),
                    kinds.join(", ")
                )));
            }
            Ok(())
        };
    require(attrs.checked.is_some(), "checked", WidgetProperty::Checked)?;
    require(attrs.value.is_some(), "value", WidgetProperty::Value)?;
    require(
        attrs.direction.is_some(),
        "direction",
        WidgetProperty::ContainerDirection,
    )?;
    require(attrs.gap.is_some(), "gap", WidgetProperty::ContainerGap)?;
    require(
        attrs.padding.is_some(),
        "padding",
        WidgetProperty::ContainerPadding,
    )?;

    let children = match map.get("children") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                snippet_node_of(item, &format!("{path}.children[{index}]"), allocated)
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.children must be an array"
            )))
        }
    };
    if !children.is_empty() && kind != WidgetKind::Container && kind != WidgetKind::Window {
        return Err(ToolError::InvalidArguments(format!(
            "{path}: {} cannot hold children in generated snippets (Container and the Window root can)",
            design::kind_name(kind)
        )));
    }

    Ok(SnippetNode {
        id,
        kind,
        text,
        attrs,
        children,
    })
}

#[derive(Debug, Clone, PartialEq)]
struct Binding {
    writer: String,
    id: String,
    value: Value,
}

fn bindings_of(arguments: &Value, known_ids: &[String]) -> Result<Vec<Binding>, ToolError> {
    let Some(value) = arguments.get("bindings") else {
        return Ok(Vec::new());
    };
    let items = value
        .as_array()
        .ok_or_else(|| ToolError::InvalidArguments("bindings must be an array".to_owned()))?;
    let mut bindings = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let path = format!("bindings[{index}]");
        let map = item
            .as_object()
            .ok_or_else(|| ToolError::InvalidArguments(format!("{path} must be a JSON object")))?;
        let writer = map.get("writer").and_then(Value::as_str).ok_or_else(|| {
            ToolError::InvalidArguments(format!(
                "{path}.writer must be one of text, checked, value, enabled, rows"
            ))
        })?;
        if !["text", "checked", "value", "enabled", "rows"].contains(&writer) {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.writer must be one of text, checked, value, enabled, rows"
            )));
        }
        let id = map
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::InvalidArguments(format!("{path}.id must be a string")))?
            .to_owned();
        if !known_ids.contains(&id) {
            return Err(ToolError::InvalidArguments(format!(
                "{path}.id: `{id}` is not a node id in this snippet"
            )));
        }
        let value = map
            .get("value")
            .cloned()
            .ok_or_else(|| ToolError::InvalidArguments(format!("{path}.value is required")))?;
        match writer {
            "text" => {
                if !value.is_string() {
                    return Err(ToolError::InvalidArguments(format!(
                        "{path}.value must be a string"
                    )));
                }
            }
            "checked" | "enabled" => {
                if !value.is_boolean() {
                    return Err(ToolError::InvalidArguments(format!(
                        "{path}.value must be a boolean"
                    )));
                }
            }
            "value" => {
                if !value.is_i64() && !value.is_u64() {
                    return Err(ToolError::InvalidArguments(format!(
                        "{path}.value must be an integer"
                    )));
                }
            }
            "rows" => {
                let rows = value.as_array().ok_or_else(|| {
                    ToolError::InvalidArguments(format!("{path}.value must be an array of strings"))
                })?;
                if !rows.iter().all(Value::is_string) {
                    return Err(ToolError::InvalidArguments(format!(
                        "{path}.value must be an array of strings"
                    )));
                }
            }
            _ => unreachable!(),
        }
        bindings.push(Binding {
            writer: writer.to_owned(),
            id,
            value,
        });
    }
    Ok(bindings)
}

fn literal(value: &str) -> String {
    format!("{value:?}")
}

/// Canonical attribute order for deterministic output.
fn attr_parts(attrs: &Attrs) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some((width, height)) = attrs.size {
        parts.push(format!("size: ({width}, {height})"));
    }
    if let Some(direction) = attrs.direction {
        parts.push(format!("direction: {direction}"));
    }
    if let Some(gap) = attrs.gap {
        parts.push(format!("gap: {gap}"));
    }
    if let Some(padding) = attrs.padding {
        parts.push(format!("padding: {padding}"));
    }
    if let Some(tooltip) = &attrs.tooltip {
        parts.push(format!("tooltip: {}", literal(tooltip)));
    }
    if let Some(enabled) = attrs.enabled {
        parts.push(format!("enabled: {enabled}"));
    }
    if let Some(checked) = attrs.checked {
        parts.push(format!("checked: {checked}"));
    }
    if let Some(value) = attrs.value {
        parts.push(format!("value: {value}"));
    }
    if let Some((r, g, b)) = attrs.bg {
        parts.push(format!("bg: native_gui::Color::rgb({r}, {g}, {b})"));
    }
    parts
}

fn macro_keyword(kind: WidgetKind) -> Option<&'static str> {
    match kind {
        WidgetKind::Label => Some("label"),
        WidgetKind::Button => Some("button"),
        WidgetKind::Checkbox => Some("checkbox"),
        WidgetKind::TextInput => Some("text_input"),
        WidgetKind::TextArea => Some("text_area"),
        WidgetKind::ProgressBar => Some("progress_bar"),
        WidgetKind::Slider => Some("slider"),
        WidgetKind::Container => Some("container"),
        _ => None,
    }
}

struct UiMacroWriter {
    code: String,
    follow_ups: Vec<String>,
}

impl UiMacroWriter {
    fn write_children(&mut self, nodes: &[SnippetNode], depth: usize) {
        for node in nodes {
            let indent = "    ".repeat(depth);
            let attrs = attr_parts(&node.attrs);
            let attr_group = if attrs.is_empty() {
                String::new()
            } else {
                format!(" ({})", attrs.join(", "))
            };
            let name = &node.id;
            let keyword = macro_keyword(node.kind);
            match keyword {
                Some("container") => {
                    self.code
                        .push_str(&format!("{indent}container {name}{attr_group}: {{\n"));
                    self.write_children(&node.children, depth + 1);
                    self.code.push_str(&format!("{indent}}},\n"));
                }
                Some(keyword @ ("label" | "button" | "checkbox" | "text_input" | "text_area")) => {
                    let text = node.text.as_deref().unwrap_or("");
                    self.code.push_str(&format!(
                        "{indent}{keyword} {name}{attr_group}: {},\n",
                        literal(text)
                    ));
                }
                Some(keyword @ ("progress_bar" | "slider")) => {
                    self.code
                        .push_str(&format!("{indent}{keyword} {name}{attr_group},\n"));
                }
                _ => {
                    let kind = design::kind_name(node.kind);
                    self.code.push_str(&format!(
                        "{indent}any {name}{attr_group}: [native_gui::WidgetKind::{kind}],\n"
                    ));
                    if let Some(text) = &node.text {
                        self.follow_ups.push(format!(
                            "ui.set_text({name}, {}).expect(\"ui_snippet: set_text\");",
                            literal(text)
                        ));
                    }
                }
            }
        }
    }
}

fn binding_lines(bindings: &[Binding]) -> Vec<String> {
    let mut lines = Vec::new();
    if bindings.is_empty() {
        return lines;
    }
    lines.push("let mut bindings = native_gui::Bindings::new();".to_owned());
    for binding in bindings {
        let call = match binding.writer.as_str() {
            "text" => format!(
                "bindings.text(ui, {}, {}).expect(\"ui_snippet: bind text\");",
                binding.id,
                literal(binding.value.as_str().unwrap_or_default())
            ),
            "checked" => format!(
                "bindings.checked(ui, {}, {}).expect(\"ui_snippet: bind checked\");",
                binding.id,
                binding.value.as_bool().unwrap_or(false)
            ),
            "value" => format!(
                "bindings.value(ui, {}, {}).expect(\"ui_snippet: bind value\");",
                binding.id,
                binding.value.as_i64().unwrap_or(0)
            ),
            "enabled" => format!(
                "bindings.enabled(ui, {}, {}).expect(\"ui_snippet: bind enabled\");",
                binding.id,
                binding.value.as_bool().unwrap_or(false)
            ),
            "rows" => {
                let rows: Vec<String> = binding
                    .value
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| {
                                format!("{}.to_owned()", literal(item.as_str().unwrap_or_default()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                format!(
                    "bindings.rows(ui, {}, &[{}]).expect(\"ui_snippet: bind rows\");",
                    binding.id,
                    rows.join(", ")
                )
            }
            _ => unreachable!(),
        };
        lines.push(call);
    }
    lines
}

fn generate_ui_macro(root: &SnippetNode, title: &str, bindings: &[Binding]) -> String {
    let mut writer = UiMacroWriter {
        code: String::new(),
        follow_ups: Vec::new(),
    };
    let attrs = attr_parts(&root.attrs);
    let attr_group = if attrs.is_empty() {
        String::new()
    } else {
        format!(" ({})", attrs.join(", "))
    };
    let mut code = String::new();
    code.push_str(&format!(
        "native_gui::ui! {{ ui =>\n    window {}{attr_group}: {} => {{\n",
        root.id,
        literal(title)
    ));
    writer.write_children(&root.children, 2);
    code.push_str(&writer.code);
    code.push_str("    }\n}\n");
    if !writer.follow_ups.is_empty() {
        code.push('\n');
        for line in &writer.follow_ups {
            code.push_str(line);
            code.push('\n');
        }
    }
    let lines = binding_lines(bindings);
    if !lines.is_empty() {
        code.push('\n');
        code.push_str(&lines.join("\n"));
        code.push('\n');
    }
    code
}

fn generate_node_tree(original: &SnippetNode, title: &str, bindings: &[Binding]) -> String {
    // The window title rides on the root node's `.text(...)`; fall back to
    // the `title` argument when the root node carries no text.
    let mut root = original.clone();
    if root.text.is_none() {
        root.text = Some(title.to_owned());
    }
    let root = &root;
    let mut ids = String::new();
    let mut declarations = String::new();
    let mut setters = String::new();

    // Post-order: children must exist before their parent's `.child(...)`.
    fn walk(
        node: &SnippetNode,
        is_root: bool,
        ids: &mut String,
        declarations: &mut String,
        setters: &mut String,
    ) {
        ids.push_str(&format!("let mut {} = native_gui::WidgetId(0);\n", node.id));
        for child in &node.children {
            walk(child, false, ids, declarations, setters);
        }
        let kind = design::kind_name(node.kind);
        let bind = if is_root { "let mut" } else { "let" };
        let mut lines = vec![format!(
            "{bind} node_{0} = native_gui::declarative::Node::new(native_gui::WidgetKind::{kind})",
            node.id
        )];
        if let Some(text) = &node.text {
            lines.push(format!(".text({})", literal(text)));
        }
        if let Some((width, height)) = node.attrs.size {
            lines.push(format!(".size({width}.0, {height}.0)"));
        }
        if let Some(direction) = node.attrs.direction {
            let variant = if direction == "horizontal" {
                "Row"
            } else {
                "Column"
            };
            lines.push(format!(
                ".flex_direction(native_gui::layout::FlexDirection::{variant})"
            ));
        }
        if let Some(gap) = node.attrs.gap {
            lines.push(format!(".gap({gap}.0, {gap}.0)"));
        }
        if let Some(padding) = node.attrs.padding {
            lines.push(format!(".padding({padding}.0)"));
        }
        if let Some((r, g, b)) = node.attrs.bg {
            lines.push(format!(".bg_color(native_gui::Color::rgb({r}, {g}, {b}))"));
        }
        for child in &node.children {
            lines.push(format!(".child(node_{})", child.id));
        }
        lines.push(format!(".bind_id(&mut {})", node.id));
        declarations.push_str(&lines.join("\n    "));
        declarations.push_str(";\n");

        // Attributes with no `Node` builder are applied after `render`.
        let mut post = Vec::new();
        if let Some(tooltip) = &node.attrs.tooltip {
            post.push(format!(
                "ui.set_tooltip({}, {}).expect(\"ui_snippet: set_tooltip\");",
                node.id,
                literal(tooltip)
            ));
        }
        if let Some(enabled) = node.attrs.enabled {
            post.push(format!(
                "ui.set_enabled({}, {enabled}).expect(\"ui_snippet: set_enabled\");",
                node.id
            ));
        }
        if let Some(checked) = node.attrs.checked {
            post.push(format!(
                "ui.set_checked({}, {checked}).expect(\"ui_snippet: set_checked\");",
                node.id
            ));
        }
        if let Some(value) = node.attrs.value {
            post.push(format!(
                "ui.set_value({}, {value}).expect(\"ui_snippet: set_value\");",
                node.id
            ));
        }
        for line in post {
            setters.push_str(&line);
            setters.push('\n');
        }
    }
    walk(root, true, &mut ids, &mut declarations, &mut setters);

    let mut code = String::new();
    code.push_str(&ids);
    code.push_str(&declarations);
    code.push_str(&format!(
        "native_gui::declarative::DeclarativeUi::render(ui, &mut node_{}).expect(\"ui_snippet: render\");\n",
        root.id
    ));
    code.push_str(&setters);
    let lines = binding_lines(bindings);
    if !lines.is_empty() {
        code.push('\n');
        code.push_str(&lines.join("\n"));
        code.push('\n');
    }
    code
}

fn validate_macro_shapes(node: &SnippetNode, path: String) -> Result<(), ToolError> {
    if node.kind == WidgetKind::GroupBox && !node.children.is_empty() {
        return Err(ToolError::InvalidArguments(format!(
            "{path}: GroupBox cannot hold children in the `ui!` grammar; use style \"node\""
        )));
    }
    for (child_index, child) in node.children.iter().enumerate() {
        validate_macro_shapes(child, format!("{path}.children[{child_index}]"))?;
    }
    Ok(())
}

/// Tool: `ui_snippet` — generate `ui!` / `Node` / `Bindings` code.
pub(crate) fn ui_snippet(arguments: &Value) -> ToolResult {
    let style = optional_str(arguments, "style")?.unwrap_or("ui");
    if !["ui", "node"].contains(&style) {
        return Err(ToolError::InvalidArguments(
            "style must be \"ui\" (static `ui!` tree) or \"node\" (dynamic `Node` tree)".to_owned(),
        ));
    }
    let title_argument = optional_str(arguments, "title")?.map(str::to_owned);

    let root_value = snippet_arg(arguments, "root")?;
    let mut allocated = Vec::new();
    let root = snippet_node_of(root_value, "root", &mut allocated)?;
    if root.kind != WidgetKind::Window {
        return Err(ToolError::InvalidArguments(format!(
            "root.kind must be Window (got {})",
            design::kind_name(root.kind)
        )));
    }
    if style == "ui" {
        for (index, child) in root.children.iter().enumerate() {
            validate_macro_shapes(child, format!("root.children[{index}]"))?;
        }
    }

    let known_ids: Vec<String> = {
        fn collect(node: &SnippetNode, ids: &mut Vec<String>) {
            ids.push(node.id.clone());
            for child in &node.children {
                collect(child, ids);
            }
        }
        let mut ids = Vec::new();
        collect(&root, &mut ids);
        ids
    };
    let bindings = bindings_of(arguments, &known_ids)?;

    let title = root
        .text
        .clone()
        .or(title_argument)
        .unwrap_or_else(|| "Demo".to_owned());
    let code = if style == "ui" {
        generate_ui_macro(&root, &title, &bindings)
    } else {
        generate_node_tree(&root, &title, &bindings)
    };

    let notes = if style == "ui" {
        vec![
            "Static tree: `ui!` creates and attaches every widget once and binds ordinary WidgetId values.",
            "Kinds outside the macro's keyword set use the `any <id>: [WidgetKind::X]` escape hatch; their text is applied by the follow-up `set_text` call.",
            "Generated calls assume `ui` is a `&mut Ui<B>` (for example `App::build`'s parameter).",
        ]
    } else {
        vec![
            "Dynamic tree: `Node` carries layout style and re-renders per call; ids are bound through `bind_id`.",
            "Attributes without a `Node` builder (tooltip/enabled/checked/value) are applied after `render` on the bound ids.",
            "Generated calls assume `ui` is a `&mut Ui<B>` (for example `App::build`'s parameter).",
        ]
    };
    to_text(&json!({
        "style": style,
        "code": code,
        "ids": known_ids,
        "notes": notes,
    }))
}

// ---------------------------------------------------------------------------
// new_example_pair
// ---------------------------------------------------------------------------

const GUI_TEMPLATE: &str = r#"//! __TITLE__ — native half of the `__NAME__` example pair.
//!
//! The headless walkthrough lives in `mock___NAME__.rs`; keep the two in
//! sync. State and rules that grow beyond this demo move into
//! `apps/native-gui-examples/examples/common/__NAME___core.rs` with the pair consuming it (AGENTS.md).

use native_gui::app::{self, App, AppFlow};
use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

struct __APP_STRUCT__ {
    status: WidgetId,
    clicks: u32,
}

impl<B: Backend> App<B> for __APP_STRUCT__ {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("__TITLE__"))?;
        let button = ui.create(WidgetKind::Button, Some("Click me"))?;
        self.status = ui.create(WidgetKind::Label, Some("ready"))?;
        ui.attach(window, button)?;
        ui.attach(window, self.status)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let UiEvent::Clicked { .. } = event {
            self.clicks += 1;
            ui.set_text(self.status, &format!("clicked {} time(s)", self.clicks))?;
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run(
        "__TITLE__",
        __APP_STRUCT__ {
            status: WidgetId(0),
            clicks: 0,
        },
    )
}
"#;

const MOCK_TEMPLATE: &str = r#"//! Headless walkthrough for the `__NAME__` example pair.
//!
//! Drives the same `UiEvent`s the native twin consumes and asserts the
//! behavior without a display; runs headlessly with default features.

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());

    let window = ui
        .create(WidgetKind::Window, Some("__TITLE__"))
        .expect("window should be created");
    let button = ui
        .create(WidgetKind::Button, Some("Click me"))
        .expect("button should be created");
    let status = ui
        .create(WidgetKind::Label, Some("ready"))
        .expect("status label should be created");
    ui.attach(window, button).expect("button attaches");
    ui.attach(window, status).expect("status label attaches");

    let mut scenarios = 0;

    // 1. The initial widget graph matches the native twin's build step.
    scenarios += 1;
    assert_eq!(ui.widget_count(), 3);
    assert_eq!(
        ui.widget(status).and_then(|spec| spec.text.as_deref()),
        Some("ready")
    );

    // 2. A click dispatches through the same event path the native app uses.
    scenarios += 1;
    ui.backend_mut().push_event(UiEvent::Clicked { widget_id: button });
    match ui.poll_event().expect("event should dispatch") {
        Some(UiEvent::Clicked { widget_id }) => assert_eq!(widget_id, button),
        other => panic!("expected Clicked, got {other:?}"),
    }

    ui.show(window).expect("window should be shown");
    assert_eq!(ui.backend().shown, vec![window]);

    println!(
        "mock___NAME__ PASS — {scenarios} scenarios, {} widgets",
        ui.widget_count()
    );
}
"#;

fn pascal_case(name: &str) -> String {
    let mut result = String::new();
    for part in name.split('_') {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            result.push(first.to_ascii_uppercase());
            result.push_str(chars.as_str());
        }
    }
    result
}

/// Tool: `new_example_pair` — skeletons plus the runner/doc checklist.
pub(crate) fn new_example_pair(repo_root: &Path, arguments: &Value) -> ToolResult {
    let name = optional_str(arguments, "name")?
        .ok_or_else(|| ToolError::InvalidArguments("name is required".to_owned()))?;
    if name.len() > 48 || !is_rust_ident(name) {
        return Err(ToolError::InvalidArguments(format!(
            "name `{name}` must be a snake_case identifier (prefix `widget_` is reserved for the widget family)"
        )));
    }
    let title = optional_str(arguments, "title")?
        .map(str::to_owned)
        .unwrap_or_else(|| {
            name.split('_')
                .map(|part| {
                    let mut chars = part.chars();
                    match chars.next() {
                        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                        None => String::new(),
                    }
                })
                .collect::<Vec<String>>()
                .join(" ")
        });

    let gui_path = format!("{EXAMPLES_DIR}/gui_{name}.rs");
    let mock_path = format!("{EXAMPLES_DIR}/mock_{name}.rs");
    let mut app_struct = pascal_case(name);
    if !app_struct.ends_with("App") {
        app_struct.push_str("App");
    }
    let gui_content = GUI_TEMPLATE
        .replace("__APP_STRUCT__", &app_struct)
        .replace("__TITLE__", &title)
        .replace("__NAME__", name);
    let mock_content = MOCK_TEMPLATE
        .replace("__TITLE__", &title)
        .replace("__NAME__", name);

    let existing: Vec<String> = [&gui_path, &mock_path]
        .into_iter()
        .filter(|path| repo_root.join(path).is_file())
        .cloned()
        .collect();

    let runner_checklist: Vec<Value> = [
        ("scripts/run_widget_examples.sh", format!("gui_{name}")),
        (
            "scripts/run_widget_examples_headless.sh",
            format!("gui_{name}"),
        ),
        (
            "scripts/run_windows_widget_examples.ps1",
            format!("gui_{name}"),
        ),
        (
            "scripts/run_windows_widget_examples.bat",
            format!("gui_{name}"),
        ),
        (
            "scripts/run_mock_widget_examples.sh",
            format!("mock_{name}"),
        ),
    ]
    .into_iter()
    .map(|(script, entry)| {
        json!({
            "script": script,
            "add": entry,
            "script_present": repo_root.join(script).is_file(),
        })
    })
    .collect();

    let mut notes = vec![
        "Skeletons are returned as text; nothing is written. Create the files, wire the scripts, then run the verification commands.",
        "`scripts/check_example_coverage.py` requires every `gui_*` example in at least one native runner and every `mock_*` example in the mock runner; `example_parity` must report the pair.",
        "Screenshots are owned by the capture/gallery lanes: `gui_widget_*` twins are captured automatically; app pairs are captured on request.",
    ];
    if name.starts_with("widget_") {
        notes.push("Names starting with `widget_` join the widget family; widget twins must also pass the screenshot capture lanes.");
    }

    to_text(&json!({
        "name": name,
        "title": title,
        "files": [
            { "path": gui_path, "content": gui_content },
            { "path": mock_path, "content": mock_content },
        ],
        "existing": existing,
        "runner_checklist": runner_checklist,
        "doc_checklist": [
            "README.md: add the pair to the example table and bump the native example count.",
            "docs/quality/testing-matrix.md: add an app-style coverage row (build + run + capture status).",
            "CHANGELOG.md: record the new pair under Added.",
            "docs/examples-index.md and docs/screenshot-gallery.md are generated; the gallery lane owns captures."
        ],
        "verification": [
            "python scripts/check_example_coverage.py",
            "cargo check -p native-gui-examples --examples",
            format!("cargo run -p native-gui-examples --example mock_{name}"),
            format!("cargo run -p native-gui-examples --features <host-backend> --example gui_{name}")
        ],
        "notes": notes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> std::path::PathBuf {
        crate::Server::default_repo_root()
    }

    fn tool(name: &str, arguments: Value) -> (bool, Value) {
        let server = crate::Server::new(repo_root());
        match server.call_tool(name, &arguments) {
            Ok(text) => (false, serde_json::from_str(&text).expect("payload JSON")),
            Err(err) => {
                let (kind, message) = (err.kind().to_owned(), err.message().to_owned());
                (true, json!({ "kind": kind, "message": message }))
            }
        }
    }

    #[test]
    fn widget_props_lists_the_property_table() {
        let (is_error, payload) = tool("widget_props", json!({}));
        assert!(!is_error, "widget_props must succeed: {payload}");
        let properties = payload["properties"].as_array().unwrap();
        assert!(properties.len() >= 40, "got {}", properties.len());
        let checked = properties
            .iter()
            .find(|property| property["name"] == "Checked")
            .expect("Checked row");
        assert_eq!(checked["operation"], "set_checked");
        assert_eq!(checked["kinds"], json!(["Checkbox", "RadioButton"]));

        let container_gap = properties
            .iter()
            .find(|property| property["name"] == "ContainerGap")
            .expect("ContainerGap row");
        assert_eq!(
            container_gap["kinds"],
            json!(["Container", "GroupBox"]),
            "B-389 restricted gap to flow containers"
        );
    }

    #[test]
    fn widget_props_filters_by_kind_and_property() {
        let (is_error, payload) = tool("widget_props", json!({ "kind": "DataGrid" }));
        assert!(!is_error, "{payload}");
        assert_eq!(payload["kind"], "DataGrid");
        let applicable = payload["applicable"].as_array().unwrap();
        assert!(applicable.iter().any(|name| name == "DataGridRows"));
        assert!(!applicable.iter().any(|name| name == "ContainerGap"));
        assert!(payload["applicable_operations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "set_data_grid_rows"));

        let (is_error, payload) = tool("widget_props", json!({ "property": "ContainerGap" }));
        assert!(!is_error, "{payload}");
        assert_eq!(payload["count"], 1);

        let (is_error, payload) = tool("widget_props", json!({ "kind": "NoSuchKind" }));
        assert!(is_error);
        assert_eq!(payload["kind"], "invalid_arguments");

        let (is_error, payload) = tool("widget_props", json!({ "property": "Bogus" }));
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("known properties"));
    }

    #[test]
    fn ui_snippet_generates_a_macro_tree() {
        let (is_error, payload) = tool(
            "ui_snippet",
            json!({
                "style": "ui",
                "title": "Demo",
                "root": {
                    "id": "root",
                    "kind": "Window",
                    "children": [
                        { "id": "greeting", "kind": "Label", "text": "Hello",
                          "attrs": { "tooltip": "Tip", "size": [120, 24] } },
                        { "id": "panel", "kind": "Container",
                          "attrs": { "direction": "horizontal", "gap": 6 },
                          "children": [ { "id": "zoom", "kind": "Slider", "attrs": { "value": 7 } } ] },
                        { "id": "format", "kind": "ComboBox" }
                    ]
                },
                "bindings": [
                    { "writer": "text", "id": "greeting", "value": "Ready" }
                ]
            }),
        );
        assert!(!is_error, "{payload}");
        let code = payload["code"].as_str().unwrap();
        assert!(code.contains("native_gui::ui! { ui =>"), "{code}");
        assert!(code.contains("window root: \"Demo\" => {"), "{code}");
        assert!(
            code.contains("label greeting (size: (120, 24), tooltip: \"Tip\"): \"Hello\","),
            "{code}"
        );
        assert!(
            code.contains("container panel (direction: horizontal, gap: 6): {"),
            "{code}"
        );
        assert!(code.contains("slider zoom (value: 7),"), "{code}");
        assert!(
            code.contains("any format: [native_gui::WidgetKind::ComboBox],"),
            "{code}"
        );
        assert!(
            code.contains("bindings.text(ui, greeting, \"Ready\")"),
            "{code}"
        );
        assert_eq!(
            payload["ids"],
            json!(["root", "greeting", "panel", "zoom", "format"])
        );
    }

    #[test]
    fn ui_snippet_generates_a_node_tree() {
        let (is_error, payload) = tool(
            "ui_snippet",
            json!({
                "style": "node",
                "root": {
                    "id": "root",
                    "kind": "Window",
                    "text": "Dynamic",
                    "children": [
                        { "id": "status", "kind": "Label", "text": "ready",
                          "attrs": { "tooltip": "State", "enabled": false } }
                    ]
                }
            }),
        );
        assert!(!is_error, "{payload}");
        let code = payload["code"].as_str().unwrap();
        assert!(
            code.contains("let mut status = native_gui::WidgetId(0);"),
            "{code}"
        );
        assert!(
            code.contains("let node_status = native_gui::declarative::Node::new(native_gui::WidgetKind::Label)"),
            "{code}"
        );
        assert!(
            code.contains(
                "let mut node_root = native_gui::declarative::Node::new(native_gui::WidgetKind::Window)"
            ),
            "{code}"
        );
        assert!(code.contains(".text(\"Dynamic\")"), "{code}");
        assert!(code.contains(".child(node_status)"), "{code}");
        assert!(code.contains(".bind_id(&mut root);"), "{code}");
        assert!(
            code.contains("DeclarativeUi::render(ui, &mut node_root)"),
            "{code}"
        );
        assert!(code.contains("ui.set_tooltip(status, \"State\")"), "{code}");
        assert!(code.contains("ui.set_enabled(status, false)"), "{code}");
        // Children are declared before their parent's `.child(..)` call.
        let status_decl = code.find("let node_status").unwrap();
        let root_decl = code.find("let mut node_root").unwrap();
        assert!(status_decl < root_decl, "{code}");
    }

    #[test]
    fn ui_snippet_rejects_bad_input() {
        let base = |root: Value| json!({ "style": "ui", "root": root });

        // Unknown kind.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(json!({ "kind": "Window", "children": [ { "kind": "FooBar" } ] })),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("unknown widget kind"));

        // `checked` on a Label is rejected through WidgetProperty.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(json!({ "kind": "Window", "children": [
                { "id": "greeting", "kind": "Label", "text": "hi", "attrs": { "checked": true } }
            ] })),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("does not support"));

        // Text on a kind that does not carry text.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(json!({ "kind": "Window", "children": [ { "kind": "Slider", "text": "nope" } ] })),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("does not carry text"));

        // Reserved / non-identifier ids.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(json!({ "kind": "Window", "children": [ { "id": "match", "kind": "Slider" } ] })),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("Rust variable name"));

        // Unknown attribute.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(
                json!({ "kind": "Window", "children": [ { "kind": "Slider", "attrs": { "wobble": 1 } } ] }),
            ),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("not a known attribute"));

        // A binding that points at a missing id.
        let (is_error, payload) = tool(
            "ui_snippet",
            json!({
                "style": "ui",
                "root": { "kind": "Window" },
                "bindings": [ { "writer": "text", "id": "ghost", "value": "x" } ]
            }),
        );
        assert!(is_error);
        assert!(payload["message"]
            .as_str()
            .unwrap()
            .contains("not a node id"));

        // GroupBox children are outside the macro grammar.
        let (is_error, payload) = tool(
            "ui_snippet",
            base(json!({ "kind": "Window", "children": [
                { "id": "box", "kind": "GroupBox", "children": [ { "kind": "Slider" } ] }
            ] })),
        );
        assert!(is_error);
        assert!(payload["message"].as_str().unwrap().contains("GroupBox"));
    }

    #[test]
    fn new_example_pair_scaffolds_and_reports_checklists() {
        let (is_error, payload) = tool("new_example_pair", json!({ "name": "download_manager" }));
        assert!(!is_error, "{payload}");
        assert_eq!(payload["title"], "Download Manager");
        let files = payload["files"].as_array().unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(
            files[0]["path"],
            "apps/native-gui-examples/examples/gui_download_manager.rs"
        );
        assert_eq!(
            files[1]["path"],
            "apps/native-gui-examples/examples/mock_download_manager.rs"
        );
        let gui = files[0]["content"].as_str().unwrap();
        assert!(
            gui.contains("app::run("),
            "gui skeleton uses the DX-002 bootstrap: {gui}"
        );
        assert!(gui.contains("struct DownloadManagerApp"), "{gui}");
        assert!(gui.contains("Some(\"Download Manager\")"), "{gui}");
        let mock = files[1]["content"].as_str().unwrap();
        assert!(mock.contains("mock_download_manager PASS"), "{mock}");
        assert!(gui.contains("apps/native-gui-examples/examples/common/download_manager_core.rs"));
        assert_eq!(
            payload["verification"],
            json!([
            "python scripts/check_example_coverage.py",
            "cargo check -p native-gui-examples --examples",
            "cargo run -p native-gui-examples --example mock_download_manager",
            "cargo run -p native-gui-examples --features <host-backend> --example gui_download_manager"
        ])
        );

        let runners: Vec<&str> = payload["runner_checklist"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry["script"].as_str())
            .collect();
        assert!(
            runners.contains(&"scripts/run_mock_widget_examples.sh"),
            "{runners:?}"
        );
        assert!(
            runners.contains(&"scripts/run_widget_examples.sh"),
            "{runners:?}"
        );
        assert!(payload["doc_checklist"].as_array().unwrap().len() >= 3);

        // Invalid names are rejected.
        let (is_error, payload) = tool("new_example_pair", json!({ "name": "Bad-Name" }));
        assert!(is_error);
        assert!(payload["message"].as_str().unwrap().contains("snake_case"));
        let (is_error, _) = tool("new_example_pair", json!({}));
        assert!(is_error);
    }

    /// Acceptance (row B-284): the emitted pair, applied to a scratch repo,
    /// passes `example_parity`.
    #[test]
    fn scaffolded_pair_passes_example_parity() {
        let root = std::env::temp_dir().join(format!("native-gui-mcp-pair-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(EXAMPLES_DIR)).expect("examples dir");
        let server = crate::Server::new(&root);

        let (is_error, payload) = {
            let text = server
                .call_tool("new_example_pair", &json!({ "name": "widget_demo_tool" }))
                .expect("scaffold");
            (
                false,
                serde_json::from_str::<Value>(&text).expect("payload"),
            )
        };
        assert!(!is_error, "{payload}");
        for file in payload["files"].as_array().unwrap() {
            let path = root.join(file["path"].as_str().unwrap());
            std::fs::write(&path, file["content"].as_str().unwrap()).expect("write skeleton");
        }

        let text = server
            .call_tool("example_parity", &json!({}))
            .expect("parity");
        let parity: Value = serde_json::from_str(&text).expect("parity JSON");
        let pairs: Vec<&str> = parity["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(pairs.contains(&"widget_demo_tool"), "pairs: {pairs:?}");
        assert_eq!(parity["gui_only"], json!([]));
        assert_eq!(parity["mock_only"], json!([]));
        let plan: Value = serde_json::from_str(
            &server
                .call_tool(
                    "verification_plan",
                    &json!({
                        "changed_paths": payload["files"].as_array().unwrap().iter()
                            .map(|file| file["path"].clone()).collect::<Vec<_>>()
                    }),
                )
                .expect("plan scaffolded workspace paths"),
        )
        .unwrap();
        let run = plan["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|lane| lane["id"] == "example_run:mock_widget_demo_tool")
            .expect("scaffolded mock example is dispatchable");
        assert_eq!(
            run["command"],
            "cargo run -p native-gui-examples --example mock_widget_demo_tool"
        );
        assert_eq!(plan["paths_without_lanes"], json!([]));

        // Re-running against the same repo reports the files as existing.
        let (_, second) = {
            let text = server
                .call_tool("new_example_pair", &json!({ "name": "widget_demo_tool" }))
                .expect("scaffold again");
            (
                false,
                serde_json::from_str::<Value>(&text).expect("payload"),
            )
        };
        assert_eq!(second["existing"].as_array().unwrap().len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }
}
