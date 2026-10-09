//! Mirror of the WYSIWYG design schema (`.native-gui-design.json`) for the MCP-004
//! authoring tools: `design_validate` and `design_to_rust`.
//!
//! # Schema-home decision (B-284)
//!
//! The executable design model stays in `apps/native-gui-builder/src/wysiwyg/`
//! (`document.rs` + `json.rs`): it is editor application state (document-local
//! `NodeId`s, editor caps, inspector rules), not a GUI contract the library
//! must carry, and example modules are not importable from a workspace
//! member. The authoring tools therefore mirror the *on-disk contract*
//! (schema name/version, window/node shape, kind names, validation rules)
//! here, with two drift guards:
//!
//! - kind names are read from the library's own catalog
//!   ([`native_gui::abstractable_widget_types`] plus `Debug`), so a new
//!   portable `WidgetKind` is accepted without editing this file, and
//! - the golden fixtures under `tools/mcp/tests/fixtures/` pin the remaining
//!   rules; the editor's own validator and this mirror are updated in the
//!   same change whenever the schema moves.
//!
//! If the schema ever moves into the library, this module is replaced by
//! direct calls; until then `design_to_rust` mirrors the preview pipeline in
//! `apps/native-gui-builder/src/wysiwyg/preview.rs` operation for operation.

use std::path::Path;

use native_gui::WidgetKind;
use serde_json::{json, Value};

use crate::{optional_str, to_text, ToolError, ToolResult};

/// On-disk schema identifier (mirrors `document::SCHEMA_NAME`).
pub const SCHEMA_NAME: &str = "native-gui-design";
/// On-disk schema version (mirrors `document::SCHEMA_VERSION`).
pub const SCHEMA_VERSION: u64 = 1;
/// Node cap (mirrors `document::MAX_NODES`).
pub const MAX_NODES: usize = 10_000;
/// Title cap (mirrors `document::MAX_TITLE_LEN`).
pub const MAX_TITLE_LEN: usize = 256;
/// Window dimension cap (mirrors `document::MAX_WINDOW_DIM`).
pub const MAX_WINDOW_DIM: u64 = 16_384;
/// Source files larger than this are refused before parsing.
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;
/// Error lists are capped so a hostile document cannot flood the caller.
const MAX_ERRORS: usize = 50;

/// One field-level validation problem with its JSON path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub path: String,
    pub message: String,
}

impl Validation {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }

    fn json(&self) -> Value {
        json!({ "path": self.path, "message": self.message })
    }
}

// ---------------------------------------------------------------------------
// Kind names: read from the library catalog, never a second list.
// ---------------------------------------------------------------------------

/// Resolves an exact `WidgetKind` variant name (for example `"TextInput"`).
pub(crate) fn kind_from_str(name: &str) -> Option<WidgetKind> {
    native_gui::abstractable_widget_types()
        .iter()
        .copied()
        .find(|kind| format!("{kind:?}") == name)
}

/// The exact `WidgetKind` variant name (for example `"TextInput"`).
pub(crate) fn kind_name(kind: WidgetKind) -> String {
    format!("{kind:?}")
}

/// Kinds whose `WidgetSpec.text` is an editable design property — the same
/// set the editor's inspector exposes (`document::validate_node`).
pub(crate) fn text_capable(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Window
            | WidgetKind::Label
            | WidgetKind::Button
            | WidgetKind::TextInput
            | WidgetKind::TextArea
            | WidgetKind::GroupBox
            | WidgetKind::Checkbox
            | WidgetKind::RadioButton
            | WidgetKind::LinkLabel
            | WidgetKind::FileChooserDialog
            | WidgetKind::AlertDialog
    )
}

/// Kinds that stack, scroll, and space children (`ContainerDirection`,
/// `ContainerScroll`, `ContainerGap`, `ContainerPadding` rows).
pub(crate) fn container_kind(kind: WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Container | WidgetKind::GroupBox | WidgetKind::SplitPane
    )
}

// ---------------------------------------------------------------------------
// Parsed document mirror
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct WindowProps {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub background: Option<(u8, u8, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Layout {
    Absolute {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Flow {
        flex_direction: Option<Direction>,
        flex_grow: f32,
        gap: (f32, f32),
        padding: f32,
        margin: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Props {
    pub text: Option<String>,
    pub checked: Option<bool>,
    pub range: Option<(i32, i32)>,
    pub step: Option<i32>,
    pub value: Option<i32>,
    pub group_name: Option<String>,
    pub tab_items: Vec<String>,
    pub selected_index: Option<usize>,
    pub data_list_items: Vec<String>,
    pub data_grid_rows: Vec<Vec<String>>,
    pub image_source: Option<String>,
    pub date_value: Option<String>,
    pub link_url: Option<String>,
    pub split_ratio: Option<u8>,
    pub background_color: Option<(u8, u8, u8)>,
    pub container_direction: Option<Direction>,
    pub container_scroll_vertical: bool,
    pub container_scroll_horizontal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: u64,
    pub kind: WidgetKind,
    pub parent: Option<u64>,
    pub props: Props,
    pub layout: Layout,
    pub z: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    pub schema: String,
    pub version: u64,
    pub window: WindowProps,
    pub nodes: Vec<Node>,
}

impl Design {
    pub fn find_node(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn window_node(&self) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|node| node.kind == WidgetKind::Window)
    }
}

type PResult<T> = Result<T, Validation>;

fn type_error<T>(path: &str, expected: &str) -> PResult<T> {
    Err(Validation::new(path, format!("must be {expected}")))
}

fn check_fields(
    map: &serde_json::Map<String, Value>,
    allowed: &[&str],
    prefix: &str,
) -> PResult<()> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(Validation::new(format!("{prefix}{key}"), "unknown field"));
        }
    }
    Ok(())
}

fn as_object<'a>(value: &'a Value, path: &str) -> PResult<&'a serde_json::Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| Validation::new(path, "must be a JSON object"))
}

/// `Some(value)` for present, non-null fields (`Option` semantics).
fn present<'a>(map: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.get(key).filter(|value| !value.is_null())
}

fn str_of(value: &Value, path: &str) -> PResult<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| Validation::new(path, "must be a string"))
}

fn u64_of(value: &Value, path: &str) -> PResult<u64> {
    value
        .as_u64()
        .ok_or_else(|| Validation::new(path, "must be a non-negative integer"))
}

fn i32_of(value: &Value, path: &str) -> PResult<i32> {
    value
        .as_i64()
        .and_then(|number| i32::try_from(number).ok())
        .ok_or_else(|| Validation::new(path, "must be a 32-bit integer"))
}

fn f32_of(value: &Value, path: &str) -> PResult<f32> {
    value
        .as_f64()
        .map(|number| number as f32)
        .ok_or_else(|| Validation::new(path, "must be a number"))
}

fn bool_of(value: &Value, path: &str) -> PResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| Validation::new(path, "must be a boolean"))
}

fn rgb_of(value: &Value, path: &str) -> PResult<(u8, u8, u8)> {
    let map = as_object(value, path)?;
    let channel = |key: &str| -> PResult<u8> {
        match map.get(key) {
            None => Err(Validation::new(
                format!("{path}.{key}"),
                format!("missing field `{key}`"),
            )),
            Some(value) => u64_of(value, &format!("{path}.{key}")).and_then(|number| {
                u8::try_from(number)
                    .map_err(|_| Validation::new(format!("{path}.{key}"), "must be 0..=255"))
            }),
        }
    };
    let r = channel("r")?;
    let g = channel("g")?;
    let b = channel("b")?;
    Ok((r, g, b))
}

fn direction_of(value: &Value, path: &str) -> PResult<Direction> {
    match value.as_str() {
        Some("vertical") => Ok(Direction::Vertical),
        Some("horizontal") => Ok(Direction::Horizontal),
        _ => type_error(path, "\"vertical\" or \"horizontal\""),
    }
}

fn string_vec_of(value: &Value, path: &str) -> PResult<Vec<String>> {
    let items = value
        .as_array()
        .ok_or_else(|| Validation::new(path, "must be an array of strings"))?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| str_of(item, &format!("{path}[{index}]")))
        .collect()
}

fn string_rows_of(value: &Value, path: &str) -> PResult<Vec<Vec<String>>> {
    let rows = value
        .as_array()
        .ok_or_else(|| Validation::new(path, "must be an array of string arrays"))?;
    rows.iter()
        .enumerate()
        .map(|(index, row)| string_vec_of(row, &format!("{path}[{index}]")))
        .collect()
}

fn props_of(map: &serde_json::Map<String, Value>, path: &str) -> PResult<Props> {
    check_fields(
        map,
        &[
            "text",
            "checked",
            "range",
            "step",
            "value",
            "groupName",
            "tabItems",
            "selectedIndex",
            "dataListItems",
            "dataGridRows",
            "imageSource",
            "dateValue",
            "linkUrl",
            "splitRatio",
            "backgroundColor",
            "containerDirection",
            "containerScrollVertical",
            "containerScrollHorizontal",
        ],
        &format!("{path}."),
    )?;

    let mut props = Props::default();
    let field = |key: &str| format!("{path}.{key}");

    if let Some(value) = present(map, "text") {
        props.text = Some(str_of(value, &field("text"))?);
    }
    if let Some(value) = present(map, "checked") {
        props.checked = Some(bool_of(value, &field("checked"))?);
    }
    if let Some(value) = present(map, "range") {
        let range = value
            .as_array()
            .filter(|items| items.len() == 2)
            .ok_or_else(|| Validation::new(field("range"), "must be a [min, max] integer pair"))?;
        props.range = Some((
            i32_of(&range[0], &field("range"))?,
            i32_of(&range[1], &field("range"))?,
        ));
    }
    if let Some(value) = present(map, "step") {
        props.step = Some(i32_of(value, &field("step"))?);
    }
    if let Some(value) = present(map, "value") {
        props.value = Some(i32_of(value, &field("value"))?);
    }
    if let Some(value) = present(map, "groupName") {
        props.group_name = Some(str_of(value, &field("groupName"))?);
    }
    if let Some(value) = present(map, "tabItems") {
        props.tab_items = string_vec_of(value, &field("tabItems"))?;
    }
    if let Some(value) = present(map, "selectedIndex") {
        props.selected_index = Some(u64_of(value, &field("selectedIndex"))? as usize);
    }
    if let Some(value) = present(map, "dataListItems") {
        props.data_list_items = string_vec_of(value, &field("dataListItems"))?;
    }
    if let Some(value) = present(map, "dataGridRows") {
        props.data_grid_rows = string_rows_of(value, &field("dataGridRows"))?;
    }
    if let Some(value) = present(map, "imageSource") {
        props.image_source = Some(str_of(value, &field("imageSource"))?);
    }
    if let Some(value) = present(map, "dateValue") {
        props.date_value = Some(str_of(value, &field("dateValue"))?);
    }
    if let Some(value) = present(map, "linkUrl") {
        props.link_url = Some(str_of(value, &field("linkUrl"))?);
    }
    if let Some(value) = present(map, "splitRatio") {
        let ratio = u64_of(value, &field("splitRatio"))?;
        props.split_ratio = Some(
            u8::try_from(ratio)
                .map_err(|_| Validation::new(field("splitRatio"), "must be 0..=255"))?,
        );
    }
    if let Some(value) = present(map, "backgroundColor") {
        props.background_color = Some(rgb_of(value, &field("backgroundColor"))?);
    }
    if let Some(value) = present(map, "containerDirection") {
        props.container_direction = Some(direction_of(value, &field("containerDirection"))?);
    }
    if let Some(value) = present(map, "containerScrollVertical") {
        props.container_scroll_vertical = bool_of(value, &field("containerScrollVertical"))?;
    }
    if let Some(value) = present(map, "containerScrollHorizontal") {
        props.container_scroll_horizontal = bool_of(value, &field("containerScrollHorizontal"))?;
    }
    Ok(props)
}

fn layout_of(value: &Value, path: &str) -> PResult<Layout> {
    let map = as_object(value, path)?;
    if let Some(absolute) = map.get("absolute") {
        check_fields(map, &["absolute"], &format!("{path}."))?;
        let inner = as_object(absolute, &format!("{path}.absolute"))?;
        check_fields(
            inner,
            &["x", "y", "width", "height"],
            &format!("{path}.absolute."),
        )?;
        let number = |key: &str| -> PResult<i32> {
            match inner.get(key) {
                None => Err(Validation::new(
                    format!("{path}.absolute.{key}"),
                    format!("missing field `{key}`"),
                )),
                Some(value) => i32_of(value, &format!("{path}.absolute.{key}")),
            }
        };
        return Ok(Layout::Absolute {
            x: number("x")?,
            y: number("y")?,
            width: number("width")?,
            height: number("height")?,
        });
    }
    if let Some(flow) = map.get("flow") {
        check_fields(map, &["flow"], &format!("{path}."))?;
        let inner = as_object(flow, &format!("{path}.flow"))?;
        check_fields(
            inner,
            &["flexDirection", "flexGrow", "gap", "padding", "margin"],
            &format!("{path}.flow."),
        )?;
        let field = |key: &str| format!("{path}.flow.{key}");
        let required = |key: &str| -> PResult<&Value> {
            inner
                .get(key)
                .ok_or_else(|| Validation::new(field(key), format!("missing field `{key}`")))
        };
        let flex_direction = match present(inner, "flexDirection") {
            Some(value) => Some(direction_of(value, &field("flexDirection"))?),
            None => None,
        };
        let flex_grow = f32_of(required("flexGrow")?, &field("flexGrow"))?;
        let gap_value = required("gap")?;
        let gap = gap_value
            .as_array()
            .filter(|items| items.len() == 2)
            .ok_or_else(|| Validation::new(field("gap"), "must be a [width, height] pair"))?;
        let gap = (
            f32_of(&gap[0], &field("gap"))?,
            f32_of(&gap[1], &field("gap"))?,
        );
        let padding = f32_of(required("padding")?, &field("padding"))?;
        let margin = f32_of(required("margin")?, &field("margin"))?;
        return Ok(Layout::Flow {
            flex_direction,
            flex_grow,
            gap,
            padding,
            margin,
        });
    }
    type_error(path, "an `absolute` or `flow` layout object")
}

fn parse(source: &str) -> PResult<Design> {
    let root: Value = serde_json::from_str(source).map_err(|err| {
        Validation::new(
            "$",
            format!(
                "invalid JSON near line {} column {}: {err}",
                err.line(),
                err.column()
            ),
        )
    })?;
    let map = as_object(&root, "$")?;
    check_fields(map, &["schema", "version", "window", "nodes"], "")?;

    let schema = match map.get("schema") {
        None => return Err(Validation::new("schema", "missing field `schema`")),
        Some(value) => str_of(value, "schema")?,
    };
    let version = match map.get("version") {
        None => return Err(Validation::new("version", "missing field `version`")),
        Some(value) => u64_of(value, "version")?,
    };

    // Version gate first, mirroring `json.rs::load`: newer documents are
    // refused before their shape is inspected.
    if version != SCHEMA_VERSION {
        return Err(Validation::new(
            "version",
            format!("unsupported version {version} (this build supports {SCHEMA_VERSION})"),
        ));
    }
    if schema != SCHEMA_NAME {
        return Err(Validation::new(
            "schema",
            format!("must equal \"{SCHEMA_NAME}\""),
        ));
    }

    let window_value = match map.get("window") {
        None => return Err(Validation::new("window", "missing field `window`")),
        Some(value) => value,
    };
    let window_map = as_object(window_value, "window")?;
    check_fields(
        window_map,
        &["title", "width", "height", "background"],
        "window.",
    )?;
    let title = match window_map.get("title") {
        None => return Err(Validation::new("window.title", "missing field `title`")),
        Some(value) => str_of(value, "window.title")?,
    };
    let width = match window_map.get("width") {
        None => return Err(Validation::new("window.width", "missing field `width`")),
        Some(value) => u64_of(value, "window.width")?,
    };
    let height = match window_map.get("height") {
        None => return Err(Validation::new("window.height", "missing field `height`")),
        Some(value) => u64_of(value, "window.height")?,
    };
    let background = match present(window_map, "background") {
        Some(value) => Some(rgb_of(value, "window.background")?),
        None => None,
    };
    let window = WindowProps {
        title,
        width: u32::try_from(width)
            .map_err(|_| Validation::new("window.width", "must fit a u32"))?,
        height: u32::try_from(height)
            .map_err(|_| Validation::new("window.height", "must fit a u32"))?,
        background,
    };

    let nodes_value = match map.get("nodes") {
        None => return Err(Validation::new("nodes", "missing field `nodes`")),
        Some(value) => value,
    };
    let nodes_array = nodes_value
        .as_array()
        .ok_or_else(|| Validation::new("nodes", "must be an array"))?;
    if nodes_array.len() > MAX_NODES {
        return Err(Validation::new(
            "nodes",
            format!("must have <= {MAX_NODES} entries"),
        ));
    }

    let mut nodes = Vec::with_capacity(nodes_array.len());
    for (index, raw) in nodes_array.iter().enumerate() {
        let node_path = format!("nodes[{index}]");
        let node_map = as_object(raw, &node_path)?;
        check_fields(
            node_map,
            &["id", "kind", "parent", "props", "layout", "z"],
            &format!("{node_path}."),
        )?;

        let id = match node_map.get("id") {
            None => {
                return Err(Validation::new(
                    format!("{node_path}.id"),
                    "missing field `id`",
                ))
            }
            Some(value) => u64_of(value, &format!("{node_path}.id"))?,
        };
        let kind = match node_map.get("kind") {
            None => {
                return Err(Validation::new(
                    format!("{node_path}.kind"),
                    "missing field `kind`",
                ))
            }
            Some(value) => {
                let name = str_of(value, &format!("{node_path}.kind"))?;
                kind_from_str(&name).ok_or_else(|| {
                    Validation::new(
                        format!("{node_path}.kind"),
                        format!("unknown widget kind \"{name}\""),
                    )
                })?
            }
        };
        let parent = match present(node_map, "parent") {
            Some(value) => Some(u64_of(value, &format!("{node_path}.parent"))?),
            None => None,
        };
        let props = match present(node_map, "props") {
            Some(value) => props_of(
                as_object(value, &format!("{node_path}.props"))?,
                &format!("{node_path}.props"),
            )?,
            None => Props::default(),
        };
        let layout_value = match node_map.get("layout") {
            None => {
                return Err(Validation::new(
                    format!("{node_path}.layout"),
                    "missing field `layout`",
                ))
            }
            Some(value) => value,
        };
        let layout = layout_of(layout_value, &format!("{node_path}.layout"))?;
        let z = match present(node_map, "z") {
            Some(value) => {
                let z = u64_of(value, &format!("{node_path}.z"))?;
                u32::try_from(z)
                    .map_err(|_| Validation::new(format!("{node_path}.z"), "must fit a u32"))?
            }
            None => 0,
        };

        nodes.push(Node {
            id,
            kind,
            parent,
            props,
            layout,
            z,
        });
    }

    let design = Design {
        schema,
        version,
        window,
        nodes,
    };
    Ok(design)
}

/// Loads and validates the design from a source string (the only entry
/// point callers get; a design that fails validation never reaches codegen).
pub fn load(source: &str) -> Result<Design, Vec<Validation>> {
    match parse(source) {
        Ok(design) => {
            let mut errors = validate_structure(&design);
            for (index, node) in design.nodes.iter().enumerate() {
                errors.extend(validate_node(index, node));
            }
            if errors.is_empty() {
                Ok(design)
            } else {
                errors.truncate(MAX_ERRORS);
                Err(errors)
            }
        }
        Err(error) => Err(vec![error]),
    }
}

fn node_index(design: &Design, id: u64) -> usize {
    design
        .nodes
        .iter()
        .position(|node| node.id == id)
        .unwrap_or(0)
}

fn prop_error(index: usize, field: &str, message: &str) -> Validation {
    Validation::new(format!("nodes[{index}].props.{field}"), message)
}

/// Structural invariants, mirroring `document::validate_structure`.
pub fn validate_structure(design: &Design) -> Vec<Validation> {
    let mut errors = Vec::new();

    if design.schema != SCHEMA_NAME {
        errors.push(Validation::new(
            "schema",
            format!("must equal \"{SCHEMA_NAME}\""),
        ));
    }
    if design.version != SCHEMA_VERSION {
        errors.push(Validation::new(
            "version",
            format!(
                "unsupported version {} (expected {SCHEMA_VERSION})",
                design.version
            ),
        ));
    }

    if design.window.title.is_empty() {
        errors.push(Validation::new("window.title", "must not be empty"));
    }
    if design.window.title.chars().count() > MAX_TITLE_LEN {
        errors.push(Validation::new(
            "window.title",
            format!("must be <= {MAX_TITLE_LEN} characters"),
        ));
    }
    for (field, value) in [
        ("window.width", u64::from(design.window.width)),
        ("window.height", u64::from(design.window.height)),
    ] {
        if !(1..=MAX_WINDOW_DIM).contains(&value) {
            errors.push(Validation::new(
                field,
                format!("must be in 1..={MAX_WINDOW_DIM}"),
            ));
        }
    }

    if design.nodes.len() > MAX_NODES {
        errors.push(Validation::new(
            "nodes",
            format!("must have <= {MAX_NODES} entries"),
        ));
    }

    // Id uniqueness and non-zero.
    let mut seen = std::collections::HashSet::new();
    for (index, node) in design.nodes.iter().enumerate() {
        if node.id == 0 {
            errors.push(Validation::new(
                format!("nodes[{index}].id"),
                "must be non-zero",
            ));
        } else if !seen.insert(node.id) {
            errors.push(Validation::new(
                format!("nodes[{index}].id"),
                format!("duplicate id {}", node.id),
            ));
        }
    }

    // Exactly one Window, with no parent; every other node has a valid parent.
    let windows = design
        .nodes
        .iter()
        .filter(|node| node.kind == WidgetKind::Window)
        .count();
    if windows != 1 {
        errors.push(Validation::new(
            "nodes",
            format!("exactly one Window node required (found {windows})"),
        ));
    }
    for node in &design.nodes {
        match node.parent {
            None => {
                if node.kind != WidgetKind::Window {
                    errors.push(Validation::new(
                        format!("nodes[{}].parent", node_index(design, node.id)),
                        "only the Window node may have no parent",
                    ));
                }
            }
            Some(parent) => {
                if parent == node.id {
                    errors.push(Validation::new(
                        format!("nodes[{}].parent", node_index(design, node.id)),
                        "a node cannot be its own parent",
                    ));
                }
                if !seen.contains(&parent) {
                    errors.push(Validation::new(
                        format!("nodes[{}].parent", node_index(design, node.id)),
                        format!("parent {parent} does not exist"),
                    ));
                }
            }
        }
    }

    // No parent cycles: walking parents must terminate at the Window.
    for node in &design.nodes {
        let mut hops = 0usize;
        let mut cursor = Some(node.id);
        while let Some(id) = cursor {
            let Some(current) = design.find_node(id) else {
                break;
            };
            cursor = current.parent;
            hops += 1;
            if hops > design.nodes.len() {
                errors.push(Validation::new(
                    format!("nodes[{}].parent", node_index(design, node.id)),
                    "parent cycle detected",
                ));
                break;
            }
        }
    }

    // `z` unique within each sibling group.
    let mut sibling_z: std::collections::HashMap<Option<u64>, Vec<u32>> =
        std::collections::HashMap::new();
    for node in &design.nodes {
        let group = sibling_z.entry(node.parent).or_default();
        if group.contains(&node.z) {
            errors.push(Validation::new(
                format!("nodes[{}].z", node_index(design, node.id)),
                format!("z {} duplicates a sibling's stacking order", node.z),
            ));
        } else {
            group.push(node.z);
        }
    }

    errors
}

/// Per-node layout and property guards, mirroring `document::validate_node`.
pub fn validate_node(index: usize, node: &Node) -> Vec<Validation> {
    let mut errors = Vec::new();

    match &node.layout {
        Layout::Absolute { width, height, .. } => {
            if *width <= 0 || *height <= 0 {
                errors.push(Validation::new(
                    format!("nodes[{index}].layout.absolute"),
                    "width and height must be > 0",
                ));
            }
        }
        Layout::Flow {
            flex_grow,
            gap,
            padding,
            margin,
            ..
        } => {
            if !flex_grow.is_finite() || *flex_grow < 0.0 {
                errors.push(Validation::new(
                    format!("nodes[{index}].layout.flow.flexGrow"),
                    "must be >= 0",
                ));
            }
            if gap.0 < 0.0 || gap.1 < 0.0 || !gap.0.is_finite() || !gap.1.is_finite() {
                errors.push(Validation::new(
                    format!("nodes[{index}].layout.flow.gap"),
                    "must be >= 0",
                ));
            }
            if *padding < 0.0 || !padding.is_finite() {
                errors.push(Validation::new(
                    format!("nodes[{index}].layout.flow.padding"),
                    "must be >= 0",
                ));
            }
            if *margin < 0.0 || !margin.is_finite() {
                errors.push(Validation::new(
                    format!("nodes[{index}].layout.flow.margin"),
                    "must be >= 0",
                ));
            }
        }
    }

    let props = &node.props;
    let kind = node.kind;

    if props.text.is_some() && !text_capable(kind) {
        errors.push(prop_error(
            index,
            "text",
            "not supported for this widget kind",
        ));
    }
    if props.checked.is_some() && !matches!(kind, WidgetKind::Checkbox | WidgetKind::RadioButton) {
        errors.push(prop_error(
            index,
            "checked",
            "not supported for this widget kind",
        ));
    }
    if props.range.is_some() && !matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
        errors.push(prop_error(
            index,
            "range",
            "not supported for this widget kind",
        ));
    }
    if let Some((min, max)) = props.range {
        if min > max {
            errors.push(Validation::new(
                format!("nodes[{index}].props.range"),
                "min must be <= max",
            ));
        }
    }
    if props.step.is_some() && !matches!(kind, WidgetKind::Slider | WidgetKind::SpinBox) {
        errors.push(prop_error(
            index,
            "step",
            "not supported for this widget kind",
        ));
    }
    if let Some(step) = props.step {
        if step <= 0 {
            errors.push(Validation::new(
                format!("nodes[{index}].props.step"),
                "must be > 0",
            ));
        }
    }
    if props.value.is_some()
        && !matches!(
            kind,
            WidgetKind::Slider | WidgetKind::SpinBox | WidgetKind::ProgressBar
        )
    {
        errors.push(prop_error(
            index,
            "value",
            "not supported for this widget kind",
        ));
    }
    if props.group_name.is_some() && kind != WidgetKind::RadioButton {
        errors.push(prop_error(
            index,
            "groupName",
            "not supported for this widget kind",
        ));
    }
    if !props.tab_items.is_empty() && kind != WidgetKind::Tabs {
        errors.push(prop_error(
            index,
            "tabItems",
            "not supported for this widget kind",
        ));
    }
    if props.selected_index.is_some()
        && !matches!(
            kind,
            WidgetKind::Tabs | WidgetKind::ComboBox | WidgetKind::DataList
        )
    {
        errors.push(prop_error(
            index,
            "selectedIndex",
            "not supported for this widget kind",
        ));
    }
    if !props.data_list_items.is_empty()
        && !matches!(kind, WidgetKind::DataList | WidgetKind::ListView)
    {
        errors.push(prop_error(
            index,
            "dataListItems",
            "not supported for this widget kind",
        ));
    }
    if !props.data_grid_rows.is_empty() && kind != WidgetKind::DataGrid {
        errors.push(prop_error(
            index,
            "dataGridRows",
            "not supported for this widget kind",
        ));
    }
    if props.image_source.is_some() && kind != WidgetKind::Image {
        errors.push(prop_error(
            index,
            "imageSource",
            "not supported for this widget kind",
        ));
    }
    if props.date_value.is_some() && kind != WidgetKind::DatePicker {
        errors.push(prop_error(
            index,
            "dateValue",
            "not supported for this widget kind",
        ));
    }
    if props.link_url.is_some() && kind != WidgetKind::LinkLabel {
        errors.push(prop_error(
            index,
            "linkUrl",
            "not supported for this widget kind",
        ));
    }
    if props.split_ratio.is_some() && kind != WidgetKind::SplitPane {
        errors.push(prop_error(
            index,
            "splitRatio",
            "not supported for this widget kind",
        ));
    }
    if props.container_direction.is_some() && !container_kind(kind) {
        errors.push(prop_error(
            index,
            "containerDirection",
            "not supported for this widget kind",
        ));
    }
    if (props.container_scroll_vertical || props.container_scroll_horizontal)
        && !container_kind(kind)
    {
        errors.push(prop_error(
            index,
            "containerScroll",
            "not supported for this widget kind",
        ));
    }

    errors
}

// ---------------------------------------------------------------------------
// Code generation (mirrors `apps/native-gui-builder/src/wysiwyg/preview.rs`)
// ---------------------------------------------------------------------------

/// Parents-first topological order of the document nodes (document order
/// breaks ties; cycles are impossible after validation).
fn topo_order(design: &Design) -> Vec<u64> {
    let mut ordered = Vec::with_capacity(design.nodes.len());
    let mut placed: std::collections::HashSet<u64> = std::collections::HashSet::new();
    while placed.len() < design.nodes.len() {
        let before = placed.len();
        for node in &design.nodes {
            if placed.contains(&node.id) {
                continue;
            }
            let parent_ready = node.parent.is_none_or(|parent| placed.contains(&parent));
            if parent_ready {
                placed.insert(node.id);
                ordered.push(node.id);
            }
        }
        if placed.len() == before {
            for node in &design.nodes {
                if !placed.contains(&node.id) {
                    placed.insert(node.id);
                    ordered.push(node.id);
                }
            }
            break;
        }
    }
    ordered
}

/// Rust string literal for `value` (`Debug` escaping, unicode kept literal).
fn literal(value: &str) -> String {
    format!("{value:?}")
}

fn set_line(widget: &str, call: &str, argument: &str) -> String {
    format!("{widget}.{call}({argument}).expect(\"design_to_rust: {call}\");")
}

/// Generates the statement block for one design, mirroring `apply_preview`
/// operation for operation: create + properties (parents before children in
/// `topo_order`), then attaches in document order, then `show`.
pub fn render_rust(design: &Design) -> (String, Vec<String>) {
    let mut code = String::new();
    let mut warnings = Vec::new();

    code.push_str(
        "// Generated by `native-gui-mcp design_to_rust` from a `native-gui-design` v1 document.\n\
         // Paste into a function that owns a `&mut Ui<B>` named `ui` (for example\n\
         // `App::build`'s parameter); `nrg` must be a dependency.\n",
    );

    // Pass 1: create + properties, parents before children.
    for id in topo_order(design) {
        let Some(node) = design.find_node(id) else {
            continue;
        };
        let widget = format!("node_{id}");
        let kind = kind_name(node.kind);
        let text = match &node.props.text {
            Some(text) => format!("Some({})", literal(text)),
            None => "None".to_owned(),
        };
        code.push_str(&format!(
            "let {widget} = ui.create(native_gui::WidgetKind::{kind}, {text}).expect(\"design_to_rust: create {kind}\");\n"
        ));

        // Property calls in the preview's order.
        if let Some(text) = &node.props.text {
            code.push_str(&set_line(
                "ui",
                "set_text",
                &format!("{widget}, {}", literal(text)),
            ));
            code.push('\n');
        }
        if let Some(checked) = node.props.checked {
            code.push_str(&set_line(
                "ui",
                "set_checked",
                &format!("{widget}, {checked}"),
            ));
            code.push('\n');
        }
        if let Some((min, max)) = node.props.range {
            code.push_str(&set_line(
                "ui",
                "set_range",
                &format!("{widget}, {min}, {max}"),
            ));
            code.push('\n');
        }
        if let Some(step) = node.props.step {
            code.push_str(&set_line("ui", "set_step", &format!("{widget}, {step}")));
            code.push('\n');
        }
        if let Some(value) = node.props.value {
            code.push_str(&set_line("ui", "set_value", &format!("{widget}, {value}")));
            code.push('\n');
        }
        if let Some(index) = node.props.selected_index {
            code.push_str(&set_line(
                "ui",
                "set_selected_index",
                &format!("{widget}, {index}"),
            ));
            code.push('\n');
        }
        if !node.props.tab_items.is_empty() {
            let items: Vec<String> = node
                .props
                .tab_items
                .iter()
                .map(|item| literal(item))
                .collect();
            code.push_str(&set_line(
                "ui",
                "set_tab_items",
                &format!("{widget}, &[{}]", items.join(", ")),
            ));
            code.push('\n');
        }
        if !node.props.data_list_items.is_empty() {
            let items: Vec<String> = node
                .props
                .data_list_items
                .iter()
                .map(|item| literal(item))
                .collect();
            code.push_str(&set_line(
                "ui",
                "set_data_list_items",
                &format!("{widget}, &[{}]", items.join(", ")),
            ));
            code.push('\n');
        }
        if !node.props.data_grid_rows.is_empty() {
            let rows: Vec<String> = node
                .props
                .data_grid_rows
                .iter()
                .map(|row| {
                    let cells: Vec<String> = row.iter().map(|cell| literal(cell)).collect();
                    format!("vec![{}]", cells.join(", "))
                })
                .collect();
            code.push_str(&set_line(
                "ui",
                "set_data_grid_rows",
                &format!("{widget}, vec![{}]", rows.join(", ")),
            ));
            code.push('\n');
        }
        if let Some(source) = &node.props.image_source {
            code.push_str(&set_line(
                "ui",
                "set_image_source",
                &format!("{widget}, {}", literal(source)),
            ));
            code.push('\n');
        }
        if let Some(date) = &node.props.date_value {
            code.push_str(&set_line(
                "ui",
                "set_date_value",
                &format!("{widget}, {}", literal(date)),
            ));
            code.push('\n');
        }
        if let Some(url) = &node.props.link_url {
            code.push_str(&set_line(
                "ui",
                "set_link_url",
                &format!("{widget}, {}", literal(url)),
            ));
            code.push('\n');
        }
        if let Some((r, g, b)) = node.props.background_color {
            code.push_str(&set_line(
                "ui",
                "set_background_color",
                &format!("{widget}, native_gui::Color::rgb({r}, {g}, {b})"),
            ));
            code.push('\n');
        }
        if let Some(direction) = node.props.container_direction {
            let variant = match direction {
                Direction::Vertical => "Vertical",
                Direction::Horizontal => "Horizontal",
            };
            code.push_str(&set_line(
                "ui",
                "set_container_direction",
                &format!("{widget}, native_gui::ContainerDirection::{variant}"),
            ));
            code.push('\n');
        }
        if node.props.container_scroll_vertical || node.props.container_scroll_horizontal {
            code.push_str(&set_line(
                "ui",
                "set_container_scroll",
                &format!(
                    "{widget}, {}, {}",
                    node.props.container_scroll_vertical, node.props.container_scroll_horizontal
                ),
            ));
            code.push('\n');
        }

        // Geometry: absolute nodes get explicit positions and sizes; flow
        // nodes are measured by the host layout root (preview.rs §4.7).
        match node.layout {
            Layout::Absolute {
                x,
                y,
                width,
                height,
            } => {
                code.push_str(&set_line(
                    "ui",
                    "set_position",
                    &format!("{widget}, {x}, {y}"),
                ));
                code.push('\n');
                code.push_str(&set_line(
                    "ui",
                    "set_size",
                    &format!("{widget}, {width}, {height}"),
                ));
                code.push('\n');
            }
            Layout::Flow { .. } => {
                warnings.push(format!(
                    "node {id} ({kind}): flow layout is measured by the host layout root; no explicit geometry is generated"
                ));
            }
        }

        // The document root carries its own WindowProps (B-411).
        if node.kind == WidgetKind::Window {
            if node.props.text.is_none() {
                code.push_str(&set_line(
                    "ui",
                    "set_text",
                    &format!("{widget}, {}", literal(&design.window.title)),
                ));
                code.push('\n');
            }
            code.push_str(&set_line(
                "ui",
                "set_size",
                &format!(
                    "{widget}, {}, {}",
                    design.window.width, design.window.height
                ),
            ));
            code.push('\n');
            if let Some((r, g, b)) = design.window.background {
                code.push_str(&set_line(
                    "ui",
                    "set_background_color",
                    &format!("{widget}, native_gui::Color::rgb({r}, {g}, {b})"),
                ));
                code.push('\n');
            }
        }

        // Fields without a library setter yet (documented in
        // docs/design/wysiwyg-coverage.md); the preview skips them too.
        if node.props.group_name.is_some() {
            warnings.push(format!(
                "node {id} ({kind}): `groupName` has no library setter; skipped (the preview skips it too)"
            ));
        }
        if node.props.split_ratio.is_some() {
            warnings.push(format!(
                "node {id} ({kind}): `splitRatio` has no library setter; skipped (the preview skips it too)"
            ));
        }
    }

    // Pass 2: attaches in document order (preview.rs applies them after all
    // creates, so parents can be referenced regardless of document order).
    for node in &design.nodes {
        if let Some(parent) = node.parent {
            code.push_str(&format!(
                "ui.attach(node_{parent}, node_{}).expect(\"design_to_rust: attach\");\n",
                node.id
            ));
        }
    }

    // Pass 3: show the window root.
    if let Some(window) = design.window_node() {
        code.push_str(&format!(
            "ui.show(node_{}).expect(\"design_to_rust: show\");\n",
            window.id
        ));
    }

    (code, warnings)
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

/// Resolves the design source from `design` (inline object or JSON string) or
/// `path` (repository-relative, or absolute inside the repository root).
fn design_source(repo_root: &Path, arguments: &Value) -> Result<String, ToolError> {
    if let Some(design) = arguments.get("design") {
        return match design {
            Value::String(source) => Ok(source.clone()),
            Value::Object(_) | Value::Array(_) => {
                serde_json::to_string(design).map_err(|err| ToolError::Io(err.to_string()))
            }
            _ => Err(ToolError::InvalidArguments(
                "design must be a JSON object or a JSON string".to_owned(),
            )),
        };
    }
    let Some(path) = optional_str(arguments, "path")? else {
        return Err(ToolError::InvalidArguments(
            "provide `design` (inline document) or `path` (repository-relative file)".to_owned(),
        ));
    };

    let requested = Path::new(path);
    let absolute = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        repo_root.join(requested)
    };
    let canonical = std::fs::canonicalize(&absolute)
        .map_err(|err| ToolError::Io(format!("read {}: {err}", absolute.display())))?;
    let canonical_root = std::fs::canonicalize(repo_root)
        .map_err(|err| ToolError::Io(format!("read {}: {err}", repo_root.display())))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(ToolError::InvalidArguments(format!(
            "path must stay inside the repository root: {}",
            canonical.display()
        )));
    }
    let metadata = std::fs::metadata(&canonical)
        .map_err(|err| ToolError::Io(format!("read {}: {err}", canonical.display())))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(ToolError::InvalidArguments(format!(
            "design file is larger than {MAX_SOURCE_BYTES} bytes"
        )));
    }
    std::fs::read_to_string(&canonical)
        .map_err(|err| ToolError::Io(format!("read {}: {err}", canonical.display())))
}

fn summary(design: &Design) -> Value {
    let mut kind_counts = serde_json::Map::new();
    for node in &design.nodes {
        let name = kind_name(node.kind);
        let count = kind_counts.get(&name).and_then(Value::as_u64).unwrap_or(0);
        kind_counts.insert(name, json!(count + 1));
    }
    json!({
        "schema": design.schema,
        "version": design.version,
        "title": design.window.title,
        "width": design.window.width,
        "height": design.window.height,
        "node_count": design.nodes.len(),
        "kind_counts": kind_counts,
    })
}

/// Tool: `design_validate` — parse + validate a `.native-gui-design.json` document.
pub(crate) fn design_validate(repo_root: &Path, arguments: &Value) -> ToolResult {
    let source = design_source(repo_root, arguments)?;
    match load(&source) {
        Ok(design) => to_text(&json!({
            "valid": true,
            "error_count": 0,
            "errors": [],
            "summary": summary(&design),
        })),
        Err(errors) => to_text(&json!({
            "valid": false,
            "error_count": errors.len(),
            "errors": errors.iter().map(Validation::json).collect::<Vec<_>>(),
        })),
    }
}

/// Tool: `design_to_rust` — generate Rust for a valid design document.
pub(crate) fn design_to_rust(repo_root: &Path, arguments: &Value) -> ToolResult {
    let source = design_source(repo_root, arguments)?;
    let design = load(&source).map_err(|errors| {
        let first = errors
            .first()
            .map(|error| format!("{}: {}", error.path, error.message))
            .unwrap_or_else(|| "unknown error".to_owned());
        ToolError::InvalidArguments(format!(
            "design is invalid ({} error(s)); first: {first} — run design_validate for the full list",
            errors.len()
        ))
    })?;

    let (code, warnings) = render_rust(&design);
    let widgets: Vec<String> = topo_order(&design)
        .iter()
        .map(|id| format!("node_{id}"))
        .collect();
    to_text(&json!({
        "generated": true,
        "node_count": design.nodes.len(),
        "widgets": widgets,
        "warnings": warnings,
        "code": code,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGN_IN: &str = r#"{
        "schema": "native-gui-design",
        "version": 1,
        "window": {"title": "Sign in", "width": 640, "height": 480},
        "nodes": [
            {"id": 1, "kind": "Window", "parent": null, "props": {},
             "layout": {"absolute": {"x": 0, "y": 0, "width": 640, "height": 480}}, "z": 0},
            {"id": 2, "kind": "Container", "parent": 1, "props": {},
             "layout": {"absolute": {"x": 0, "y": 0, "width": 480, "height": 360}}, "z": 0},
            {"id": 3, "kind": "Label", "parent": 2, "props": {"text": "Username"},
             "layout": {"absolute": {"x": 16, "y": 16, "width": 200, "height": 24}}, "z": 0}
        ]
    }"#;

    fn repo_root() -> std::path::PathBuf {
        crate::Server::default_repo_root()
    }

    fn tool(name: &str, arguments: Value) -> (bool, Value) {
        let server = crate::Server::new(repo_root());
        match server.call_tool(name, &arguments) {
            Ok(text) => (false, serde_json::from_str(&text).expect("payload JSON")),
            Err(err) => (
                true,
                serde_json::from_str(&format!("{{\"kind\":\"{}\"}}", err.kind()))
                    .expect("error JSON"),
            ),
        }
    }

    #[test]
    fn sign_in_document_loads_and_summarizes() {
        let design = load(SIGN_IN).expect("fixture must validate");
        assert_eq!(design.nodes.len(), 3);
        assert_eq!(design.window.title, "Sign in");

        let (is_error, payload) = tool("design_validate", json!({ "design": SIGN_IN }));
        assert!(!is_error, "validate must succeed: {payload}");
        assert_eq!(payload["valid"], true);
        assert_eq!(payload["error_count"], 0);
        assert_eq!(payload["summary"]["node_count"], 3);
        assert_eq!(payload["summary"]["kind_counts"]["Label"], 1);
    }

    #[test]
    fn generated_code_follows_the_preview_pipeline() {
        let design = load(SIGN_IN).unwrap();
        let (code, warnings) = render_rust(&design);
        assert!(
            warnings.is_empty(),
            "no warnings for this fixture: {warnings:?}"
        );

        let create_window =
            "let node_1 = ui.create(native_gui::WidgetKind::Window, None).expect(\"design_to_rust: create Window\");";
        let create_container =
            "let node_2 = ui.create(native_gui::WidgetKind::Container, None).expect(\"design_to_rust: create Container\");";
        let create_label =
            "let node_3 = ui.create(native_gui::WidgetKind::Label, Some(\"Username\")).expect(\"design_to_rust: create Label\");";
        let attach = "ui.attach(node_2, node_3).expect(\"design_to_rust: attach\");";
        let show = "ui.show(node_1).expect(\"design_to_rust: show\");";

        for line in [
            create_window,
            create_container,
            create_label,
            "ui.set_text(node_1, \"Sign in\").expect(\"design_to_rust: set_text\");",
            "ui.set_size(node_1, 640, 480).expect(\"design_to_rust: set_size\");",
            "ui.set_position(node_2, 0, 0).expect(\"design_to_rust: set_position\");",
            "ui.set_text(node_3, \"Username\").expect(\"design_to_rust: set_text\");",
            "ui.set_position(node_3, 16, 16).expect(\"design_to_rust: set_position\");",
            "ui.set_size(node_3, 200, 24).expect(\"design_to_rust: set_size\");",
            "ui.attach(node_1, node_2).expect(\"design_to_rust: attach\");",
            attach,
            show,
        ] {
            assert!(
                code.contains(line),
                "missing line: {line}\n--- code ---\n{code}"
            );
        }
        // Creates precede attaches, and attaches precede show.
        let position = |needle: &str| code.find(needle).expect(needle);
        assert!(position(create_window) < position(create_label));
        assert!(position(attach) < position(show));
    }

    #[test]
    fn flow_layout_skips_geometry_and_warns() {
        let source = r#"{
            "schema": "native-gui-design", "version": 1,
            "window": {"title": "Flow", "width": 320, "height": 240},
            "nodes": [
                {"id": 1, "kind": "Window", "parent": null, "props": {},
                 "layout": {"absolute": {"x": 0, "y": 0, "width": 320, "height": 240}}, "z": 0},
                {"id": 2, "kind": "Container", "parent": 1, "props": {},
                 "layout": {"flow": {"flexDirection": "horizontal", "flexGrow": 1.0,
                                      "gap": [6.0, 6.0], "padding": 8.0, "margin": 0.0}}, "z": 0}
            ]
        }"#;
        let design = load(source).expect("flow fixture validates");
        let (code, warnings) = render_rust(&design);
        assert!(
            !code.contains("set_position(node_2"),
            "no geometry for flow nodes"
        );
        assert!(
            warnings.iter().any(|warning| warning.contains("node 2")),
            "{warnings:?}"
        );
    }

    #[test]
    fn rejects_unknown_kind_field_and_version() {
        let unknown_kind = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[{"id":1,"kind":"FooBar","parent":null,
                          "props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}]}"#,
        )
        .unwrap_err();
        assert!(unknown_kind[0].path.ends_with("kind"));

        let unknown_field = load(
            r#"{"schema":"native-gui-design","version":1,"bogusField":true,
                "window":{"title":"t","width":10,"height":10},"nodes":[]}"#,
        );
        assert!(unknown_field.is_err());

        let newer = load(
            r#"{"schema":"native-gui-design","version":99,
                "window":{"title":"t","width":10,"height":10},"nodes":[]}"#,
        )
        .unwrap_err();
        assert_eq!(newer[0].path, "version");

        let bad_schema = load(
            r#"{"schema":"other","version":1,
                "window":{"title":"t","width":10,"height":10},"nodes":[]}"#,
        )
        .unwrap_err();
        assert_eq!(bad_schema[0].path, "schema");

        // B-1081: Legacy schema identifier is explicitly rejected without fallback.
        let legacy_schema = load(
            r#"{"schema":"ngrs-design","version":1,
                "window":{"title":"t","width":10,"height":10},"nodes":[]}"#,
        )
        .unwrap_err();
        assert_eq!(legacy_schema[0].path, "schema");
    }

    #[test]
    fn rejects_documents_that_fail_invariants() {
        // Two windows with no parent, duplicate ids, bad parent, bad z.
        let errors = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"Label","parent":9,"props":{"text":"x"},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":3,"kind":"Label","parent":1,"props":{"text":"x"},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(errors.iter().any(|error| error.message.contains("Window")));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("duplicate")));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("does not exist")));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("stacking")));

        // Parent cycle.
        let cycle = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"Container","parent":3,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":3,"kind":"Container","parent":2,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":1}
                ]}"#,
        )
        .unwrap_err();
        assert!(cycle.iter().any(|error| error.message.contains("cycle")));
    }

    #[test]
    fn validates_per_node_props_and_layout() {
        // `checked` on a Label is rejected with its JSON path.
        let errors = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"Label","parent":1,"props":{"checked":true},
                   "layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| error.path == "nodes[1].props.checked"),
            "{errors:?}"
        );

        // range min > max and a zero-width absolute layout.
        let errors = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"Slider","parent":1,"props":{"range":[10,1]},
                   "layout":{"absolute":{"x":0,"y":0,"width":0,"height":10}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(errors
            .iter()
            .any(|error| error.message.contains("min must be <= max")));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("width and height")));

        // Out-of-range window dims and a bad step.
        let errors = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":0,"height":99999},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"SpinBox","parent":1,"props":{"step":0},
                   "layout":{"flow":{"flexGrow":1.0,"gap":[0.0,0.0],"padding":0.0,"margin":0.0}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(errors.iter().any(|error| error.path == "window.width"));
        assert!(errors.iter().any(|error| error.path == "window.height"));
        assert!(errors
            .iter()
            .any(|error| error.message.contains("must be > 0")));
    }

    #[test]
    fn design_to_rust_refuses_invalid_documents() {
        let (is_error, payload) = tool(
            "design_to_rust",
            json!({ "design": "{\"schema\":\"other\"}" }),
        );
        assert!(is_error, "invalid design must error: {payload}");
        assert_eq!(payload["kind"], "invalid_arguments");
    }

    #[test]
    fn design_source_accepts_paths_inside_the_repo_root() {
        let root = repo_root();
        let relative = "tools/mcp/tests/fixtures/design_sign_in.native-gui-design.json";
        let (is_error, payload) = tool("design_validate", json!({ "path": relative }));
        assert!(!is_error, "fixture must validate: {payload}");
        assert_eq!(payload["valid"], true);
        assert!(root.join(relative).is_file(), "fixture must exist");

        // Paths outside the repository root are refused.
        let outside = if cfg!(windows) {
            "C:/Windows/win.ini"
        } else {
            "/etc/hostname"
        };
        let (is_error, _) = tool("design_validate", json!({ "path": outside }));
        assert!(is_error, "outside paths must be refused");
    }

    #[test]
    fn design_source_requires_an_input() {
        let (is_error, payload) = tool("design_validate", json!({}));
        assert!(is_error);
        assert_eq!(payload["kind"], "invalid_arguments");
    }
}
