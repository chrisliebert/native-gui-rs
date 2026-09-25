//! First-run design templates and the in-app tutorial (PLAN-008 / B-299).
//!
//! Six first-party designs cover the requested shapes — dialog form,
//! list-detail, settings page, calculator-style grid, data-heavy table, and
//! multi-pane layout. Every template
//!
//! - builds with absolute geometry, so the editor canvas and the live
//!   preview agree about where things are,
//! - uses only kinds the coverage ledger marks as builder- and
//!   preview-supported, and
//! - passes the versioned design schema.
//!
//! The module tests prove all three claims, and rebuild every template
//! through the JSON round-trip and the Mock preview so a schema or
//! capability change cannot silently strand the gallery.

use native_gui_rs::WidgetKind;

use super::document::{DesignDocument, DesignNode, Direction, LayoutProps, NodeId};

/// One first-party template.
#[derive(Debug, Clone, Copy)]
pub struct Template {
    pub name: &'static str,
    pub description: &'static str,
    build: fn() -> DesignDocument,
}

/// The six first-party templates, in gallery order.
pub const TEMPLATES: [Template; 6] = [
    Template {
        name: "Dialog form",
        description: "Modal-style form: labels, inputs, a combo box, and action buttons.",
        build: dialog_form,
    },
    Template {
        name: "List-detail",
        description: "Master list on the left, the selected item's detail on the right.",
        build: list_detail,
    },
    Template {
        name: "Settings page",
        description: "Grouped preferences with radios, checkboxes, a slider, and a spin box.",
        build: settings_page,
    },
    Template {
        name: "Calculator grid",
        description: "A display label over a four-by-four keypad, placed with absolute geometry.",
        build: calculator_grid,
    },
    Template {
        name: "Data-heavy table",
        description: "Filter field plus a dense data grid with a row-count status line.",
        build: data_table,
    },
    Template {
        name: "Multi-pane layout",
        description: "A split pane with a session list and a detail pane holding mixed controls.",
        build: multi_pane,
    },
];

/// Builds every template's document in gallery order.
pub fn templates() -> &'static [Template] {
    &TEMPLATES
}

/// The template at `index`.
pub fn template(index: usize) -> Option<&'static Template> {
    TEMPLATES.get(index)
}

/// Builds the template at `index`.
pub fn build(index: usize) -> Option<DesignDocument> {
    TEMPLATES.get(index).map(|template| (template.build)())
}

/// Ordered walkthrough behind the editor's View > Tutorial menu item
/// (PLAN-008's tutorial path).
pub const TUTORIAL_STEPS: [(&str, &str); 6] = [
    (
        "1. Start from a template",
        "File > New from Template opens a ready design in its own tab.",
    ),
    (
        "2. Place widgets",
        "Pick a kind in the palette, then click the canvas to place it.",
    ),
    (
        "3. Edit properties",
        "Select a node and use the inspector: Apply Text, Toggle Checked.",
    ),
    (
        "4. Arrange",
        "Drag a node to move it, drag a handle to resize; Undo and Redo cover both.",
    ),
    (
        "5. Preview",
        "View > Run Preview opens the live preview, which then refreshes as you edit.",
    ),
    (
        "6. Keep your work",
        "File > Save writes the design; recent designs stay one click away and the journal protects unsaved edits.",
    ),
];

/// The tutorial step at `index`.
pub fn tutorial_step(index: usize) -> Option<(&'static str, &'static str)> {
    TUTORIAL_STEPS.get(index).copied()
}

/// Small placement DSL: every node gets a parent and an absolute rectangle,
/// and [`DesignDocument::add_node`] keeps ids and stacking valid.
struct Builder {
    doc: DesignDocument,
    root: NodeId,
}

impl Builder {
    fn new(title: &str, width: u32, height: u32) -> Self {
        let mut doc = DesignDocument::new(title);
        doc.window.width = width;
        doc.window.height = height;
        let root = doc
            .window_node()
            .map(|window| window.id)
            .expect("window root");
        if let Some(node) = doc.find_node_mut(root) {
            node.layout = LayoutProps::Absolute {
                x: 0,
                y: 0,
                width: width as i32,
                height: height as i32,
            };
        }
        Self { doc, root }
    }

    fn place(
        &mut self,
        parent: NodeId,
        mut node: DesignNode,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        node.parent = Some(parent);
        node.layout = LayoutProps::Absolute {
            x: rect.0,
            y: rect.1,
            width: rect.2,
            height: rect.3,
        };
        self.doc.add_node(node)
    }

    fn node(&self, kind: WidgetKind) -> DesignNode {
        DesignNode::new(NodeId(0), kind, None)
    }

    fn label(&mut self, parent: NodeId, text: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::Label);
        node.props.text = Some(text.to_owned());
        self.place(parent, node, rect)
    }

    fn button(&mut self, parent: NodeId, text: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::Button);
        node.props.text = Some(text.to_owned());
        self.place(parent, node, rect)
    }

    fn input(&mut self, parent: NodeId, text: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::TextInput);
        node.props.text = Some(text.to_owned());
        self.place(parent, node, rect)
    }

    fn text_area(&mut self, parent: NodeId, text: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::TextArea);
        node.props.text = Some(text.to_owned());
        self.place(parent, node, rect)
    }

    fn checkbox(
        &mut self,
        parent: NodeId,
        text: &str,
        checked: bool,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::Checkbox);
        node.props.text = Some(text.to_owned());
        node.props.checked = Some(checked);
        self.place(parent, node, rect)
    }

    fn radio(
        &mut self,
        parent: NodeId,
        text: &str,
        checked: bool,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::RadioButton);
        node.props.text = Some(text.to_owned());
        node.props.checked = Some(checked);
        self.place(parent, node, rect)
    }

    /// A combo box. The design model has no combo-items field (items belong
    /// to `Tabs`, `DataList`, `ListView`, and `DataGrid` only), so the
    /// template ships the control exactly as the palette places it.
    fn combo(&mut self, parent: NodeId, rect: (i32, i32, i32, i32)) -> NodeId {
        let node = self.node(WidgetKind::ComboBox);
        self.place(parent, node, rect)
    }

    fn list(
        &mut self,
        parent: NodeId,
        items: &[&str],
        selected: Option<usize>,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::DataList);
        node.props.data_list_items = items.iter().map(|item| (*item).to_owned()).collect();
        node.props.selected_index = selected;
        self.place(parent, node, rect)
    }

    fn table(&mut self, parent: NodeId, rows: &[&[&str]], rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::DataGrid);
        node.props.data_grid_rows = rows
            .iter()
            .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
            .collect();
        self.place(parent, node, rect)
    }

    fn slider(
        &mut self,
        parent: NodeId,
        range: (i32, i32),
        value: i32,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::Slider);
        node.props.range = Some(range);
        node.props.value = Some(value);
        self.place(parent, node, rect)
    }

    fn spin(
        &mut self,
        parent: NodeId,
        range: (i32, i32),
        value: i32,
        step: i32,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::SpinBox);
        node.props.range = Some(range);
        node.props.value = Some(value);
        node.props.step = Some(step);
        self.place(parent, node, rect)
    }

    fn progress(&mut self, parent: NodeId, value: i32, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::ProgressBar);
        node.props.value = Some(value);
        self.place(parent, node, rect)
    }

    fn separator(&mut self, parent: NodeId, rect: (i32, i32, i32, i32)) -> NodeId {
        let node = self.node(WidgetKind::Separator);
        self.place(parent, node, rect)
    }

    fn groupbox(
        &mut self,
        parent: NodeId,
        text: &str,
        rect: (i32, i32, i32, i32),
    ) -> NodeId {
        let mut node = self.node(WidgetKind::GroupBox);
        node.props.text = Some(text.to_owned());
        self.place(parent, node, rect)
    }

    fn container(&mut self, parent: NodeId, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::Container);
        node.props.container_direction = Some(Direction::Vertical);
        self.place(parent, node, rect)
    }

    fn split(&mut self, parent: NodeId, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::SplitPane);
        node.props.container_direction = Some(Direction::Horizontal);
        self.place(parent, node, rect)
    }

    fn date(&mut self, parent: NodeId, value: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::DatePicker);
        node.props.date_value = Some(value.to_owned());
        self.place(parent, node, rect)
    }

    fn link(&mut self, parent: NodeId, text: &str, url: &str, rect: (i32, i32, i32, i32)) -> NodeId {
        let mut node = self.node(WidgetKind::LinkLabel);
        node.props.text = Some(text.to_owned());
        node.props.link_url = Some(url.to_owned());
        self.place(parent, node, rect)
    }
}

/// A centered dialog form: project title, fields, options, and actions.
fn dialog_form() -> DesignDocument {
    let mut b = Builder::new("Dialog form", 420, 320);
    let root = b.root;
    b.label(root, "New task", (24, 20, 200, 24));
    b.separator(root, (24, 52, 372, 2));
    b.label(root, "Title", (24, 68, 120, 20));
    b.input(root, "Write the quarterly report", (24, 90, 372, 28));
    b.label(root, "Assignee", (24, 130, 120, 20));
    b.combo(root, (24, 152, 200, 28));
    b.checkbox(root, "High priority", true, (24, 194, 220, 24));
    b.separator(root, (24, 228, 372, 2));
    b.button(root, "Cancel", (204, 264, 88, 32));
    b.button(root, "Create", (300, 264, 96, 32));
    b.doc
}

/// Master list plus the selected item's detail.
fn list_detail() -> DesignDocument {
    let mut b = Builder::new("List detail", 720, 420);
    let root = b.root;
    b.list(
        root,
        &["Alpha", "Beta", "Gamma", "Delta", "Epsilon"],
        Some(0),
        (24, 24, 200, 372),
    );
    b.label(root, "Alpha", (248, 24, 300, 28));
    b.label(root, "Owner: Ada Lovelace", (248, 60, 300, 20));
    b.label(root, "Updated: 2026-09-24", (248, 84, 300, 20));
    b.text_area(
        root,
        "Notes about the selected item: status, blockers, next steps.",
        (248, 116, 440, 220),
    );
    b.button(root, "Open", (248, 352, 96, 32));
    b.button(root, "Delete", (352, 352, 96, 32));
    b.doc
}

/// Grouped preferences with the mixed control set a settings page needs.
/// Children sit on absolute canvas coordinates inside their group frame,
/// which is the model's convention for every node.
fn settings_page() -> DesignDocument {
    let mut b = Builder::new("Settings page", 520, 460);
    let root = b.root;
    let appearance = b.groupbox(root, "Appearance", (24, 24, 472, 180));
    b.radio(appearance, "Light", true, (44, 64, 140, 24));
    b.radio(appearance, "Dark", false, (44, 92, 140, 24));
    b.checkbox(appearance, "Use system theme", false, (44, 120, 220, 24));
    b.slider(appearance, (0, 100), 60, (44, 152, 300, 20));
    let notifications = b.groupbox(root, "Notifications", (24, 220, 472, 160));
    b.checkbox(notifications, "Email digest", true, (44, 260, 220, 24));
    b.checkbox(notifications, "Desktop alerts", false, (44, 288, 220, 24));
    b.spin(notifications, (0, 60), 15, 5, (44, 320, 120, 28));
    b.progress(root, 60, (24, 392, 472, 16));
    b.button(root, "Reset", (320, 420, 80, 28));
    b.button(root, "Save", (408, 420, 88, 28));
    b.doc
}

/// Display plus a four-by-four keypad, laid out on a 68 px pitch.
fn calculator_grid() -> DesignDocument {
    let mut b = Builder::new("Calculator", 320, 400);
    let root = b.root;
    b.label(root, "0", (24, 24, 272, 56));
    let keys = [
        ["7", "8", "9", "/"],
        ["4", "5", "6", "*"],
        ["1", "2", "3", "-"],
        ["0", ".", "=", "+"],
    ];
    for (row, keys) in keys.iter().enumerate() {
        for (column, key) in keys.iter().enumerate() {
            b.button(
                root,
                key,
                (
                    24 + column as i32 * 68,
                    104 + row as i32 * 68,
                    60,
                    60,
                ),
            );
        }
    }
    b.doc
}

/// Filter field, dense grid, and a row-count status line.
fn data_table() -> DesignDocument {
    let mut b = Builder::new("Orders", 720, 460);
    let root = b.root;
    b.input(root, "Filter rows…", (24, 20, 240, 28));
    b.button(root, "Refresh", (272, 20, 96, 28));
    let rows: [&[&str]; 11] = [
        &["#", "Customer", "Total", "Status"],
        &["10241", "Ada Lovelace", "128.00", "Paid"],
        &["10242", "Grace Hopper", "64.50", "Paid"],
        &["10243", "Linus Torvalds", "512.00", "Pending"],
        &["10244", "Barbara Liskov", "32.75", "Paid"],
        &["10245", "Alan Turing", "204.10", "Refunded"],
        &["10246", "Margaret Hamilton", "89.99", "Paid"],
        &["10247", "Donald Knuth", "17.25", "Pending"],
        &["10248", "Katherine Johnson", "301.60", "Paid"],
        &["10249", "Edsger Dijkstra", "44.00", "Paid"],
        &["10250", "Radia Perlman", "156.80", "Pending"],
    ];
    b.table(root, &rows, (24, 60, 672, 340));
    b.label(root, "10 rows · sorted by order id", (24, 412, 400, 20));
    b.doc
}

/// Split pane: session list on the left, a detail pane with mixed controls
/// on the right (exactly two split children, which the native Paned backs).
fn multi_pane() -> DesignDocument {
    let mut b = Builder::new("Workspace", 860, 520);
    let root = b.root;
    let split = b.split(root, (24, 24, 812, 472));
    let sessions = b.container(split, (32, 32, 248, 456));
    b.label(sessions, "Sessions", (44, 44, 200, 20));
    b.list(
        sessions,
        &[
            "Nightly build",
            "Docs preview",
            "GTK smoke",
            "Win32 capture",
            "macOS cross-check",
            "Benchmarks",
        ],
        Some(0),
        (44, 72, 224, 404),
    );
    let details = b.container(split, (288, 32, 540, 456));
    b.label(details, "Nightly build", (300, 44, 300, 24));
    b.text_area(
        details,
        "Run notes: what changed, what failed, links to logs.",
        (300, 76, 516, 180),
    );
    b.label(details, "Next run", (300, 272, 100, 20));
    b.date(details, "2026-10-01", (300, 294, 160, 28));
    b.link(
        details,
        "Open the runbook",
        "https://example.com/runbook",
        (300, 334, 220, 20),
    );
    b.button(details, "Apply", (300, 372, 96, 32));
    b.doc
}

#[cfg(test)]
mod tests {
    use super::super::{coverage::coverage_for, json, preview};
    use super::*;
    use native_gui_rs::{backend::mock::MockBackend, Ui};

    #[test]
    fn gallery_and_tutorial_surface_is_stable() {
        assert_eq!(templates().len(), 6, "six first-party templates");
        assert!(template(0).is_some());
        assert!(template(templates().len()).is_none(), "galley is bounded");
        assert!(build(0).is_some());
        assert!(build(templates().len()).is_none());
        for template in templates() {
            assert!(!template.name.is_empty(), "every template is named");
            assert!(
                !template.description.is_empty(),
                "every template carries a gallery description"
            );
        }
        assert_eq!(TUTORIAL_STEPS.len(), 6);
        assert!(tutorial_step(0).is_some());
        assert!(tutorial_step(TUTORIAL_STEPS.len()).is_none());
    }

    #[test]
    fn every_template_passes_the_versioned_design_schema() {
        for template in templates() {
            let doc = (template.build)();
            let saved = json::save(&doc)
                .unwrap_or_else(|errors| panic!("{}: save failed: {errors:?}", template.name));
            let reloaded = json::load(&saved)
                .unwrap_or_else(|errors| panic!("{}: load failed: {errors:?}", template.name));
            assert_eq!(reloaded, doc, "{}: round-trips losslessly", template.name);
        }
    }

    #[test]
    fn every_template_stays_within_covered_capabilities() {
        for template in templates() {
            let doc = (template.build)();
            for node in &doc.nodes {
                assert!(
                    coverage_for(node.kind).builder,
                    "{}: {:?} is not builder-covered",
                    template.name,
                    node.kind
                );
                assert!(
                    coverage_for(node.kind).preview,
                    "{}: {:?} is not preview-covered",
                    template.name,
                    node.kind
                );
            }
        }
    }

    #[test]
    fn every_template_previews_on_mock() {
        for template in templates() {
            let doc = (template.build)();
            let mut ui = Ui::new(MockBackend::default());
            let ids = preview::apply_preview(&mut ui, &doc)
                .unwrap_or_else(|err| panic!("{}: preview failed: {err}", template.name));
            assert_eq!(
                ids.len(),
                doc.nodes.len(),
                "{}: every node projects",
                template.name
            );
            assert_eq!(ui.widget_count(), doc.nodes.len());
        }
    }

    #[test]
    fn every_template_stacks_siblings_distinctly() {
        for template in templates() {
            let doc = (template.build)();
            let mut pairs = std::collections::HashSet::new();
            for node in &doc.nodes {
                assert!(
                    pairs.insert((node.parent, node.z)),
                    "{}: duplicate stacking pair for #{}",
                    template.name,
                    node.id.0
                );
            }
        }
    }
}
