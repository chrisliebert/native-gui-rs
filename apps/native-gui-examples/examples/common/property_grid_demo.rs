//! Shared inspector model for the PropertyGrid examples: the properties of a
//! button in a form designer.

use native_gui::{Color, PropertyEditor, PropertyId, PropertyModel, PropertyValue};

/// Ids of the properties the examples refer to by name.
#[allow(dead_code)]
pub struct InspectorIds {
    pub caption: PropertyId,
    pub visible: PropertyId,
    pub accent: PropertyId,
    pub width: PropertyId,
    pub alignment: PropertyId,
    pub anchors: PropertyId,
    pub padding: PropertyId,
    pub opacity: PropertyId,
    pub created: PropertyId,
    pub object_id: PropertyId,
}

/// Builds the inspector model: three categories covering every editor.
pub fn inspector_model() -> (PropertyModel, InspectorIds) {
    let mut model = PropertyModel::new();
    let appearance = model.add_category(None, "Appearance").expect("category");
    let caption = model
        .add_property(
            Some(appearance),
            "Caption",
            PropertyEditor::Text,
            PropertyValue::Text("Save changes".into()),
        )
        .expect("caption");
    let visible = model
        .add_property(
            Some(appearance),
            "Visible",
            PropertyEditor::Checkbox,
            PropertyValue::Bool(true),
        )
        .expect("visible");
    let accent = model
        .add_property(
            Some(appearance),
            "Accent color",
            PropertyEditor::Color,
            PropertyValue::Color(Color::rgb(0x41, 0x69, 0xE1)),
        )
        .expect("accent");
    let opacity = model
        .add_property(
            Some(appearance),
            "Opacity",
            PropertyEditor::Numeric,
            PropertyValue::Float(0.9),
        )
        .expect("opacity");

    let layout = model.add_category(None, "Layout").expect("category");
    let width = model
        .add_property(
            Some(layout),
            "Width",
            PropertyEditor::Numeric,
            PropertyValue::Int(120),
        )
        .expect("width");
    let alignment = model
        .add_property(
            Some(layout),
            "Alignment",
            PropertyEditor::Choice,
            PropertyValue::Enum {
                selected: 1,
                options: vec!["Start".into(), "Center".into(), "End".into()],
            },
        )
        .expect("alignment");
    let padding = model
        .add_property(
            Some(layout),
            "Padding (x, y)",
            PropertyEditor::Composite,
            PropertyValue::Aggregate(vec![PropertyValue::Int(8), PropertyValue::Int(4)]),
        )
        .expect("padding");
    let anchors = model
        .add_property(
            Some(layout),
            "Anchors",
            PropertyEditor::Choice,
            PropertyValue::Flags {
                selected: vec![0, 3],
                options: vec!["Left".into(), "Top".into(), "Right".into(), "Bottom".into()],
            },
        )
        .expect("anchors");

    let details = model.add_category(None, "Details").expect("category");
    let created = model
        .add_property(
            Some(details),
            "Created",
            PropertyEditor::Date,
            PropertyValue::Date("2026-12-04".into()),
        )
        .expect("created");
    let object_id = model
        .add_property(
            Some(details),
            "Object id",
            PropertyEditor::Text,
            PropertyValue::Text("button-1".into()),
        )
        .expect("object id");
    model.set_read_only(object_id, true).expect("read only");

    (
        model,
        InspectorIds {
            caption,
            visible,
            accent,
            width,
            alignment,
            anchors,
            padding,
            opacity,
            created,
            object_id,
        },
    )
}
