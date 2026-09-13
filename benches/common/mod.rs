//! Shared widget-tree builders for the Criterion benchmark suite.
//!
//! Backlog B-326 (DEFENSE-001). Everything runs on the headless `MockBackend`,
//! so the benchmarks need no display server and behave the same on every CI
//! platform. Trees are built through the public `Ui`/`Backend` API only.

#![allow(dead_code)]

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{ContainerDirection, Ui, WidgetId, WidgetKind};

/// A built tree plus the ids and sizes the benchmarks need.
pub struct Tree {
    /// The owning `Ui`; keep it alive for the duration of the measurement.
    pub ui: Ui<MockBackend>,
    /// Root window id (layout root for `compute_layout`).
    pub window: WidgetId,
    /// Root container id (parent of every flat-tree child).
    pub container: WidgetId,
    /// Total widgets in the tree (window + containers + leaves).
    pub widgets: usize,
}

/// Cycled child kinds for flat trees: a deliberate mix of trivial and
/// text-bearing widgets so creation costs are representative.
pub fn child_kind(index: usize) -> WidgetKind {
    match index % 8 {
        0 => WidgetKind::Label,
        1 => WidgetKind::Button,
        2 => WidgetKind::Checkbox,
        3 => WidgetKind::TextInput,
        4 => WidgetKind::ComboBox,
        5 => WidgetKind::ProgressBar,
        6 => WidgetKind::Slider,
        _ => WidgetKind::DataList,
    }
}

/// Text for the cyclic kinds that render a label.
pub fn child_text(index: usize) -> Option<String> {
    match child_kind(index) {
        WidgetKind::Label | WidgetKind::Button | WidgetKind::Checkbox | WidgetKind::TextInput => {
            Some(format!("widget {index}"))
        }
        _ => None,
    }
}

/// Window plus a single vertical container.
pub fn minimal_tree() -> Tree {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("benchmark"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction should be set");
    ui.attach(window, container)
        .expect("container should be attached");
    Tree {
        ui,
        window,
        container,
        widgets: 2,
    }
}

/// Window + vertical container + `count` stacked children.
pub fn flat_tree(count: usize) -> Tree {
    let tree = minimal_tree();
    let Tree {
        mut ui,
        window,
        container,
        widgets,
    } = tree;
    for index in 0..count {
        let child = ui
            .create(child_kind(index), child_text(index).as_deref())
            .expect("child should be created");
        ui.attach(container, child)
            .expect("child should be attached");
    }
    Tree {
        ui,
        window,
        container,
        widgets: widgets + count,
    }
}

/// Window + nested containers: `depth` levels, `breadth` containers per level,
/// each deepest container carrying one label leaf.
pub fn nested_tree(depth: usize, breadth: usize) -> Tree {
    let tree = minimal_tree();
    let Tree {
        mut ui,
        window,
        container,
        mut widgets,
    } = tree;

    let mut level = vec![container];
    for _ in 0..depth {
        let mut next = Vec::new();
        for parent in &level {
            for _ in 0..breadth {
                let child = ui
                    .create(WidgetKind::Container, None)
                    .expect("container should be created");
                ui.set_container_direction(child, ContainerDirection::Vertical)
                    .expect("container direction should be set");
                ui.attach(*parent, child)
                    .expect("container should be attached");
                widgets += 1;
                next.push(child);
            }
        }
        level = next;
    }

    for parent in &level {
        let leaf = ui
            .create(WidgetKind::Label, Some("leaf"))
            .expect("label should be created");
        ui.attach(*parent, leaf).expect("label should be attached");
        widgets += 1;
    }

    Tree {
        ui,
        window,
        container,
        widgets,
    }
}
