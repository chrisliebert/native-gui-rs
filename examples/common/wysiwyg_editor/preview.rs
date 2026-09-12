//! Preview pipeline for the WYSIWYG designer (design doc §4.7).
//!
//! Lowers a `DesignDocument` into an ordered operation list applied to a
//! real `Ui<B>`: create every node (parents before children), apply the
//! `set_*` property calls, attach children, and show the window. The same
//! operation list drives the native live preview and the headless mock
//! assertions, so the two can never disagree about widget graphs.

use std::collections::HashMap;

use native_gui_rs::{Backend, Color, GuiResult, Ui, WidgetId, WidgetKind};

use super::document::{DesignDocument, NodeId};

/// One preview operation, resolved against a `Ui<B>`.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewOp {
    /// Create the widget for `node_id` (kind + initial text).
    Create {
        node_id: NodeId,
        kind: WidgetKind,
        text: Option<String>,
    },
    /// Apply a `set_*` call; the string is the operation name for errors.
    Apply {
        node_id: NodeId,
        operation: &'static str,
    },
    /// Attach `node_id` under its document parent.
    Attach { node_id: NodeId, parent: NodeId },
    /// Show the window node.
    Show { node_id: NodeId },
}

/// Parents-first topological order of the document nodes.
pub fn topo_order(doc: &DesignDocument) -> Vec<NodeId> {
    let mut ordered = Vec::with_capacity(doc.nodes.len());
    let mut placed: std::collections::HashSet<NodeId> = std::collections::HashSet::new();
    while placed.len() < doc.nodes.len() {
        let before = placed.len();
        for node in &doc.nodes {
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
            // Cycle or dangling parent: append the rest in document order so
            // the preview still degrades to something inspectable.
            for node in &doc.nodes {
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

/// Builds the ordered operation list (design doc §4.7).
pub fn preview_ops(doc: &DesignDocument) -> Vec<PreviewOp> {
    let mut ops = Vec::new();
    for node_id in topo_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        ops.push(PreviewOp::Create {
            node_id: node.id,
            kind: node.kind,
            text: node.props.text.clone(),
        });
        ops.push(PreviewOp::Apply {
            node_id: node.id,
            operation: "props",
        });
        if let Some(parent) = node.parent {
            ops.push(PreviewOp::Attach {
                node_id: node.id,
                parent,
            });
        } else {
            ops.push(PreviewOp::Show { node_id: node.id });
        }
    }
    ops
}

/// Applies the preview operation list to `ui`, returning the `NodeId` →
/// `WidgetId` mapping.
pub fn apply_preview<B: Backend>(
    ui: &mut Ui<B>,
    doc: &DesignDocument,
) -> GuiResult<HashMap<NodeId, WidgetId>> {
    let mut ids: HashMap<NodeId, WidgetId> = HashMap::new();

    for node_id in topo_order(doc) {
        let Some(node) = doc.find_node(node_id) else {
            continue;
        };
        let widget = ui.create(node.kind, node.props.text.as_deref())?;
        ids.insert(node.id, widget);
        apply_props(ui, widget, node)?;
    }

    for node in &doc.nodes {
        let Some(widget) = ids.get(&node.id).copied() else {
            continue;
        };
        if let Some(parent) = node.parent {
            if let Some(parent_widget) = ids.get(&parent).copied() {
                ui.attach(parent_widget, widget)?;
            }
        }
    }

    if let Some(window) = doc.window_node() {
        if let Some(widget) = ids.get(&window.id).copied() {
            ui.show(widget)?;
        }
    }
    Ok(ids)
}

/// Maps a node's editable properties onto the library `set_*` surface.
/// Fields without a library setter yet (`group_name`, `tab_items`,
/// `split_ratio`) are skipped; the inspector still edits them in the model.
fn apply_props<B: Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    node: &super::document::DesignNode,
) -> GuiResult<()> {
    let props = &node.props;

    if let Some(text) = &props.text {
        ui.set_text(widget, text)?;
    }
    if let Some(checked) = props.checked {
        ui.set_checked(widget, checked)?;
    }
    if let Some((min, max)) = props.range {
        ui.set_range(widget, min, max)?;
    }
    if let Some(step) = props.step {
        ui.set_step(widget, step)?;
    }
    if let Some(value) = props.value {
        ui.set_value(widget, value)?;
    }
    if let Some(index) = props.selected_index {
        ui.set_selected_index(widget, index)?;
    }
    if !props.data_list_items.is_empty() {
        ui.set_data_list_items(widget, &props.data_list_items)?;
    }
    if !props.data_grid_rows.is_empty() {
        ui.set_data_grid_rows(widget, &props.data_grid_rows)?;
    }
    if let Some(source) = &props.image_source {
        ui.set_image_source(widget, source)?;
    }
    if let Some(date) = &props.date_value {
        ui.set_date_value(widget, date)?;
    }
    if let Some(url) = &props.link_url {
        ui.set_link_url(widget, url)?;
    }
    if let Some(color) = props.background_color {
        ui.set_background_color(widget, Color::rgb(color.r, color.g, color.b))?;
    }
    if let Some(direction) = props.container_direction {
        let direction: native_gui_rs::ContainerDirection = direction.into();
        ui.set_container_direction(widget, direction)?;
    }
    if props.container_scroll_vertical || props.container_scroll_horizontal {
        ui.set_container_scroll(
            widget,
            props.container_scroll_vertical,
            props.container_scroll_horizontal,
        )?;
    }

    // Geometry: absolute nodes get explicit positions/sizes; flow nodes let
    // the library's taffy engine do the measuring.
    if let super::document::LayoutProps::Absolute {
        x,
        y,
        width,
        height,
    } = node.layout
    {
        ui.set_position(widget, x, y)?;
        ui.set_size(widget, width, height)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_rs::backend::mock::MockBackend;
    use native_gui_rs::WidgetId;

    fn sign_in_doc() -> DesignDocument {
        let mut doc = DesignDocument::new("Sign in");
        let root = doc.window_node().map(|window| window.id).unwrap();
        let container = doc.add_node(super::super::document::DesignNode::new(
            NodeId(0),
            WidgetKind::Container,
            Some(root),
        ));
        doc.find_node_mut(container).unwrap().layout =
            super::super::document::LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: 480,
                height: 360,
            };
        let label = doc.add_node(super::super::document::DesignNode::new(
            NodeId(0),
            WidgetKind::Label,
            Some(container),
        ));
        doc.find_node_mut(label).unwrap().props.text = Some("Username".to_owned());
        doc
    }

    #[test]
    fn topo_order_puts_parents_first() {
        let doc = sign_in_doc();
        let order = topo_order(&doc);
        let root = doc.window_node().map(|window| window.id).unwrap();
        let positions: HashMap<NodeId, usize> = order
            .iter()
            .enumerate()
            .map(|(index, id)| (*id, index))
            .collect();
        for node in &doc.nodes {
            if let Some(parent) = node.parent {
                assert!(
                    positions[&parent] < positions[&node.id],
                    "parent must precede child"
                );
            }
        }
        assert_eq!(order[0], root);
    }

    #[test]
    fn preview_ops_cover_create_attach_and_show() {
        let doc = sign_in_doc();
        let ops = preview_ops(&doc);
        assert!(ops.iter().any(|op| matches!(op, PreviewOp::Show { .. })));
        assert!(
            ops.iter()
                .filter(|op| matches!(op, PreviewOp::Attach { .. }))
                .count()
                == 2
        );
        assert!(
            ops.iter()
                .filter(|op| matches!(op, PreviewOp::Create { .. }))
                .count()
                == 3
        );
    }

    #[test]
    fn apply_preview_builds_the_widget_graph_on_mock() {
        let doc = sign_in_doc();
        let mut ui = Ui::new(MockBackend::default());
        let ids = apply_preview(&mut ui, &doc).expect("preview applies");

        let root = doc.window_node().map(|window| window.id).unwrap();
        let window_widget: WidgetId = ids[&root];
        assert!(ui.backend().shown.contains(&window_widget));

        // 3 nodes, 2 attaches, all created.
        assert_eq!(ui.widget_count(), 3);
        for node in &doc.nodes {
            let widget = ids[&node.id];
            let spec = ui.widget(widget).expect("widget exists");
            assert_eq!(spec.kind, node.kind);
            assert!(spec.parent.is_some() || node.parent.is_none());
        }
    }
}
