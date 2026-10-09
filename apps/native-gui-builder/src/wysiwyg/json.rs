//! Versioned JSON round-trip for the WYSIWYG designer (design doc §4.6).
//!
//! Files use the `.native-gui-design.json` extension. `WidgetKind` has no serde
//! derives, so the on-disk representation stores the kind as its exact
//! variant name and maps through [`kind_from_str`]/[`kind_name`]. Unknown
//! fields and unknown kinds produce errors that name the JSON path; a
//! newer-than-supported `version` is refused rather than opened lossily.

use serde::{Deserialize, Serialize};

use super::document::{
    validate_node, validate_structure, DesignDocument, DesignNode, LayoutProps, NodeId, NodeProps,
    ValidationError, WindowProps, MAX_NODES, SCHEMA_NAME, SCHEMA_VERSION,
};
use native_gui::WidgetKind;

/// Exact `WidgetKind` variant name, e.g. `"TextInput"` or `"VulkanCanvas"`.
pub fn kind_name(kind: WidgetKind) -> &'static str {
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

pub fn kind_from_str(value: &str) -> Option<WidgetKind> {
    Some(match value {
        "Window" => WidgetKind::Window,
        "Container" => WidgetKind::Container,
        "Label" => WidgetKind::Label,
        "Button" => WidgetKind::Button,
        "RadioButton" => WidgetKind::RadioButton,
        "Slider" => WidgetKind::Slider,
        "SpinBox" => WidgetKind::SpinBox,
        "Separator" => WidgetKind::Separator,
        "GroupBox" => WidgetKind::GroupBox,
        "Tabs" => WidgetKind::Tabs,
        "Image" => WidgetKind::Image,
        "DatePicker" => WidgetKind::DatePicker,
        "LinkLabel" => WidgetKind::LinkLabel,
        "ListView" => WidgetKind::ListView,
        "TreeView" => WidgetKind::TreeView,
        "SplitPane" => WidgetKind::SplitPane,
        "FileChooserDialog" => WidgetKind::FileChooserDialog,
        "AlertDialog" => WidgetKind::AlertDialog,
        "TextInput" => WidgetKind::TextInput,
        "TextArea" => WidgetKind::TextArea,
        "VulkanCanvas" => WidgetKind::VulkanCanvas,
        "Checkbox" => WidgetKind::Checkbox,
        "ComboBox" => WidgetKind::ComboBox,
        "ProgressBar" => WidgetKind::ProgressBar,
        "DataList" => WidgetKind::DataList,
        "DataGrid" => WidgetKind::DataGrid,
        "Canvas" => WidgetKind::Canvas,
        "ColorDialog" => WidgetKind::ColorDialog,
        "FontDialog" => WidgetKind::FontDialog,
        "Toolbar" => WidgetKind::Toolbar,
        "Calendar" => WidgetKind::Calendar,
        "RichText" => WidgetKind::RichText,
        _ => return None,
    })
}

/// On-disk mirror of [`DesignNode`]; `kind` is the variant-name string and
/// `id`/`parent` are plain integers so malformed ids are catchable per-field.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonNode {
    id: u64,
    kind: String,
    #[serde(default)]
    parent: Option<u64>,
    #[serde(default)]
    props: NodeProps,
    layout: LayoutProps,
    #[serde(default)]
    z: u32,
}

/// On-disk mirror of [`DesignDocument`]. `nextNodeId` is recomputed on load.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JsonDocument {
    schema: String,
    version: u32,
    window: WindowProps,
    nodes: Vec<JsonNode>,
}

/// Serializes a valid design document to pretty JSON.
pub fn save(doc: &DesignDocument) -> Result<String, Vec<ValidationError>> {
    let mut errors = validate_structure(doc);
    for node in &doc.nodes {
        errors.extend(validate_node(node));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let json = JsonDocument {
        schema: doc.schema.clone(),
        version: doc.version,
        window: doc.window.clone(),
        nodes: doc
            .nodes
            .iter()
            .map(|node| JsonNode {
                id: node.id.0,
                kind: kind_name(node.kind).to_owned(),
                parent: node.parent.map(|parent| parent.0),
                props: node.props.clone(),
                layout: node.layout.clone(),
                z: node.z,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&json).map_err(|err| {
        vec![ValidationError::new(
            "$",
            format!("failed to serialize: {err}"),
        )]
    })
}

/// Parses and validates a `.native-gui-design.json` document. Field-level problems
/// are returned as path-addressed [`ValidationError`]s (design doc §4.6).
pub fn load(source: &str) -> Result<DesignDocument, Vec<ValidationError>> {
    let json: JsonDocument = match serde_json::from_str(source) {
        Ok(json) => json,
        Err(err) => {
            return Err(vec![ValidationError::new(
                "$",
                format!(
                    "invalid JSON near line {} column {}: {err}",
                    err.line(),
                    err.column()
                ),
            )]);
        }
    };

    // Version gate: newer documents are refused; v1 is current so there are
    // no migrations to run yet (they would chain here, oldest first).
    if json.version != SCHEMA_VERSION {
        return Err(vec![ValidationError::new(
            "version",
            format!(
                "unsupported version {} (this build supports {SCHEMA_VERSION})",
                json.version
            ),
        )]);
    }
    if json.schema != SCHEMA_NAME {
        return Err(vec![ValidationError::new(
            "schema",
            format!("must equal \"{SCHEMA_NAME}\""),
        )]);
    }
    if json.nodes.len() > MAX_NODES {
        return Err(vec![ValidationError::new(
            "nodes",
            format!("must have <= {MAX_NODES} entries"),
        )]);
    }

    let mut nodes = Vec::with_capacity(json.nodes.len());
    for (index, raw) in json.nodes.iter().enumerate() {
        let Some(kind) = kind_from_str(&raw.kind) else {
            return Err(vec![ValidationError::new(
                format!("nodes[{index}].kind"),
                format!("unknown widget kind \"{}\"", raw.kind),
            )]);
        };
        nodes.push(DesignNode {
            id: NodeId(raw.id),
            kind,
            parent: raw.parent.map(NodeId),
            props: raw.props.clone(),
            layout: raw.layout.clone(),
            z: raw.z,
        });
    }

    let next_node_id = nodes.iter().map(|node| node.id.0).max().unwrap_or(0) + 1;
    let doc = DesignDocument {
        schema: json.schema,
        version: json.version,
        window: json.window,
        nodes,
        next_node_id,
    };

    // Structural invariants first, then per-node property guards.
    let mut errors = validate_structure(&doc);
    for node in &doc.nodes {
        errors.extend(validate_node(node));
    }
    if errors.is_empty() {
        Ok(doc)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_a_sign_in_design() {
        let mut doc = DesignDocument::new("Sign in");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let container = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));
        doc.find_node_mut(container).unwrap().layout = LayoutProps::Absolute {
            x: 0,
            y: 0,
            width: 480,
            height: 360,
        };
        let label = doc.add_node(DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            Some(container),
        ));
        doc.find_node_mut(label).unwrap().props.text = Some("Username".to_owned());

        let json = save(&doc).expect("save");
        let loaded = load(&json).expect("load");
        assert_eq!(loaded, doc);
        assert!(json.contains("\"schema\": \"native-gui-design\""));
        assert!(json.contains("\"kind\": \"Label\""));
    }

    #[test]
    fn refuses_unknown_kinds_fields_and_versions() {
        // A valid minimal document (one parentless Window node) loads clean;
        // the checks below exercise the rejection paths.
        assert!(load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[{"id":1,"kind":"Window","parent":null,
                          "props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}]}"#,
        )
        .is_ok());

        // B-1081: Legacy schema identifier is explicitly rejected without fallback.
        let legacy_schema = load(
            r#"{"schema":"ngrs-design","version":1,
                "window":{"title":"t","width":10,"height":10},"nodes":[]}"#,
        )
        .unwrap_err();
        assert_eq!(legacy_schema[0].path, "schema");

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
        assert!(newer[0].path == "version");
    }

    #[test]
    fn rejects_documents_that_fail_invariants() {
        // Two windows with no parent, duplicate ids, and a bad parent.
        let err = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(err.iter().any(|error| error.message.contains("Window")));
        assert!(err.iter().any(|error| error.message.contains("duplicate")));
    }

    #[test]
    fn validates_per_node_props_on_load() {
        let err = load(
            r#"{"schema":"native-gui-design","version":1,
                "window":{"title":"t","width":10,"height":10},
                "nodes":[
                  {"id":1,"kind":"Window","parent":null,"props":{},"layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0},
                  {"id":2,"kind":"Label","parent":1,"props":{"checked":true},
                   "layout":{"absolute":{"x":0,"y":0,"width":10,"height":10}},"z":0}
                ]}"#,
        )
        .unwrap_err();
        assert!(err.iter().any(|error| error.path.contains("checked")));
    }
}
