#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use nrg::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use nrg::{GuiError, Ui, WidgetKind};

/// THEOREM-001b (B-529): Cocoa native contract verification.
///
/// Asserts that the Cocoa backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn main() {
    let backend = MacosBackend::new().expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Native Contracts"))
        .expect("create window");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let button = ui
        .create(WidgetKind::Button, Some("Submit"))
        .expect("create button");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, button).expect("attach button");

    // 1. Refusal Taxonomy (transactional no-mutation on the native record)
    let refusal = ui.set_range(button, 0, 100);
    assert!(
        matches!(refusal, Err(GuiError::UnsupportedWidget(_))),
        "Cocoa must reject invalid properties transactionally"
    );

    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let range_err = ui.set_range(slider, 100, 0); // min > max
    assert!(
        matches!(range_err, Err(GuiError::Backend(_))),
        "Cocoa must reject inverted ranges"
    );

    // 2. Tree Invariants (attach/reparent, cycles)
    let cycle_err = ui.attach(button, window);
    assert!(cycle_err.is_err(), "Cocoa must reject cycle attachments");

    // 3. Remove Cascade
    assert_eq!(ui.widget_count(), 4);
    ui.remove(window).expect("remove root window");
    assert_eq!(
        ui.widget_count(),
        1,
        "Remove cascade must leave only the slider in the native record"
    );

    automatic_flow_layout(&mut ui);
    link_and_toolbar_affordances(&mut ui);
    separator_and_grid_stacking(&mut ui);
}

/// B-650: AppKit has no box layout, so the backend flows a container's
/// children itself. Live `NSView` frames must stack without overlap, fill
/// the window, and keep a SpinBox's value field next to its stepper.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn automatic_flow_layout(ui: &mut Ui<MacosBackend>) {
    let window = ui.create(WidgetKind::Window, Some("Flow")).expect("window");
    ui.set_size(window, 500, 400).expect("window size");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    let label = ui.create(WidgetKind::Label, Some("Value")).expect("label");
    let spin = ui.create(WidgetKind::SpinBox, None).expect("spin");
    let tree = ui
        .create(WidgetKind::TreeView, Some("Root\n  Child"))
        .expect("tree");
    ui.attach(window, root).expect("attach root");
    for child in [label, spin, tree] {
        ui.attach(root, child).expect("attach child");
    }

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");
    assert_eq!(
        frame(ui, root),
        (0, 0, 500, 400),
        "root container fills the window"
    );
    let (lx, ly, _, lh) = frame(ui, label);
    let (sx, sy, sw, sh) = frame(ui, spin);
    let (tx, ty, tw, th) = frame(ui, tree);
    assert_eq!((lx, ly), (0, 0));
    assert_eq!((sx, sy), (0, ly + lh + 8), "spin box flows below the label");
    assert_eq!((tx, ty), (0, sy + sh + 8), "tree flows below the spin box");
    assert_eq!(tw, 500, "collections fill the cross axis");
    assert!(sw >= 100 && th > 0);
    assert_eq!(ui.backend().native_subview_count(spin), Some(2));
    assert_eq!(
        ui.backend().native_row_count(tree),
        Some(2),
        "indented tree text becomes an expanded outline"
    );

    ui.set_container_direction(root, nrg::ContainerDirection::Horizontal)
        .expect("direction");
    let (_, label_y, label_w, _) = frame(ui, label);
    let (spin_x, spin_y, _, _) = frame(ui, spin);
    assert_eq!((label_y, spin_y), (0, 0));
    assert_eq!(
        spin_x,
        label_w + 8,
        "horizontal flow places the spin box right of the label"
    );

    ui.remove(window).expect("remove flow window");
}

/// B-651: a LinkLabel reads as a hyperlink (system link color + underline,
/// kept across `set_text`), and a text-only toolbar tool gets a titled
/// item instead of an empty bezel.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn link_and_toolbar_affordances(ui: &mut Ui<MacosBackend>) {
    use nrg::{IconRole, ToolDisplay, ToolId, ToolSpec, ToolbarItem};

    let window = ui
        .create(WidgetKind::Window, Some("Links"))
        .expect("window");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    let link = ui
        .create(WidgetKind::LinkLabel, Some("Open the docs"))
        .expect("link");
    let toolbar = ui.create(WidgetKind::Toolbar, None).expect("toolbar");
    ui.attach(window, root).expect("attach root");
    ui.attach(root, toolbar).expect("attach toolbar");
    ui.attach(root, link).expect("attach link");

    assert_eq!(ui.backend().native_link_styled(link), Some(true));
    ui.set_text(link, "Release notes").expect("relabel link");
    assert_eq!(
        ui.backend().native_link_styled(link),
        Some(true),
        "set_text keeps the link presentation"
    );

    ui.set_toolbar_items(
        toolbar,
        vec![
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(1), "Sort task").with_display(ToolDisplay::TextOnly),
            ),
            ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Save").with_icon(IconRole::Save)),
        ],
    )
    .expect("toolbar items");
    let items = ui.backend().native_toolbar_items(toolbar).expect("items");
    assert_eq!(items.len(), 2);
    assert_eq!(
        items[0],
        ("Sort task".to_owned(), false),
        "text-only tool is titled"
    );
    assert!(items[1].1, "icon tool carries its image");

    ui.remove(window).expect("remove links window");
}

/// B-652: a separator flows as a full-width 1 pt rule between its
/// neighbours (a full-height rule in a row), and a data grid's status
/// label sits below the grid rather than over its header.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn separator_and_grid_stacking(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Rules"))
        .expect("window");
    ui.set_size(window, 400, 300).expect("window size");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    let above = ui.create(WidgetKind::Label, Some("Above")).expect("above");
    let rule = ui.create(WidgetKind::Separator, None).expect("rule");
    let below = ui.create(WidgetKind::Label, Some("Below")).expect("below");
    let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
    let status = ui
        .create(WidgetKind::Label, Some("Status"))
        .expect("status");
    ui.attach(window, root).expect("attach root");
    for child in [above, rule, below, grid, status] {
        ui.attach(root, child).expect("attach child");
    }

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");
    let (_, ay, _, ah) = frame(ui, above);
    let (rx, ry, rw, rh) = frame(ui, rule);
    let (_, by, _, bh) = frame(ui, below);
    let (_, gy, _, gh) = frame(ui, grid);
    let (_, sy, _, _) = frame(ui, status);
    assert_eq!((rx, rw, rh), (0, 400, 1), "separator spans the container");
    assert_eq!(ry, ay + ah + 8, "separator flows below the top label");
    assert_eq!(by, ry + rh + 8, "bottom label flows below the separator");
    assert_eq!(gy, by + bh + 8);
    assert!(gh > 0);
    assert_eq!(sy, gy + gh + 8, "status label sits below the grid");

    ui.set_container_direction(root, nrg::ContainerDirection::Horizontal)
        .expect("direction");
    let (_, ry, rw, rh) = frame(ui, rule);
    assert_eq!(
        (ry, rw, rh),
        (0, 1, 300),
        "separator in a row is a vertical rule"
    );

    ui.remove(window).expect("remove rules window");
}

#[cfg(not(all(target_os = "macos", feature = "cocoa-backend")))]
fn main() {}
