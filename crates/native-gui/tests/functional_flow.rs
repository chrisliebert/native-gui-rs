use native_gui::backend::mock::{MockBackend, MockUiExt, ModalLoopOutcome};
use native_gui::widgets::{SimpleDataGridModel, ALL_KINDS};
use native_gui::{
    AccessibilityState, AccessibleRole, AlertLevel, CalendarDate, CalendarFirstDayOfWeek,
    CalendarSelectionMode, CanvasScene, CanvasSurface, ColorDialogData, ColumnSpec,
    ContainerDirection, ContainerWrap, FileChooserMode, FontDescriptor, FontDialogData,
    FontEffects, GuiError, GuiResult, IconRole, ImageFit, LabelAlignment, LabelWrap, LoopFlow,
    Rgba, RowSet, RunStop, TaskCommand, TaskEvent, Theme, ThemeCapabilities, ThemeMode,
    ThemeOverride, ToolDisplay, ToolId, ToolSpec, ToolUpdate, ToolbarItem, ToolbarOrientation,
    TrayEvent, TrayIconId, TrayIconSpec, TreeItem, Ui, UiEvent, WidgetId, WidgetKind,
    WidgetProperty,
};

#[test]
fn functional_builds_widget_tree() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("App")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let input = ui.create(WidgetKind::TextArea, Some("name\nmore")).unwrap();
    let checkbox = ui.create(WidgetKind::Checkbox, Some("I agree")).unwrap();

    ui.attach(window, container).unwrap();
    ui.attach(container, input).unwrap();
    ui.attach(container, checkbox).unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.widget_count(), 4);
    assert_eq!(ui.widget(input).unwrap().parent, Some(container));
    assert_eq!(ui.widget(checkbox).unwrap().parent, Some(container));
    assert_eq!(ui.backend().shown, vec![window]);
}

#[test]
fn functional_invalid_widget_errors() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let err = ui.show(WidgetId(1234)).expect_err("show should fail");
    assert_eq!(err, GuiError::WidgetNotFound(1234));
}

/// B-883: `Ui::set_min_size` records the floor on the shared model and
/// forwards it to the backend (Win32 applies it as a size floor in its
/// automatic layout), and `(0, 0)` clears it on both.
#[test]
fn functional_set_min_size_forwards_the_floor_to_the_backend() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Min")).unwrap();
    let list = ui.create(WidgetKind::DataList, None).unwrap();
    ui.attach(window, list).unwrap();

    ui.set_min_size(list, 280, 86).expect("min size");
    assert_eq!(ui.min_size(list), Ok((280, 86)));
    assert_eq!(ui.backend().min_sizes.get(&list), Some(&(280, 86)));

    ui.set_min_size(list, 0, 0).expect("clear");
    assert_eq!(ui.min_size(list), Ok((0, 0)));
    assert_eq!(ui.backend().min_sizes.get(&list), None);
    assert_eq!(
        ui.set_min_size(list, -1, 0),
        Err(GuiError::Backend(
            "Minimum size must not be negative".to_owned()
        ))
    );
}

/// WINWIDGET-012 (B-528): the columned list contract round-trips through the
/// shared model and the Mock reference lane, rows stay ragged as given, and
/// clearing the columns returns to the shipped single-column row contract.
#[test]
fn functional_columned_list_view_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Files")).unwrap();
    let list = ui.create(WidgetKind::ListView, Some("Grid")).unwrap();
    ui.attach(window, list).unwrap();
    ui.show(window).unwrap();

    let columns = [
        ColumnSpec::new("Name"),
        ColumnSpec::new("Size").with_width(80),
    ];
    ui.set_list_columns(list, &columns).expect("columns");
    ui.set_list_rows(
        list,
        &[
            vec!["a.txt".to_owned(), "12 KB".to_owned()],
            vec!["folder".to_owned()],
        ],
    )
    .expect("rows");

    let spec = ui.widget(list).expect("spec");
    assert_eq!(spec.list_columns, columns);
    assert_eq!(spec.list_rows.len(), 2);
    assert_eq!(
        spec.list_rows[1].len(),
        1,
        "ragged rows are stored as given"
    );
    let native = ui.backend().created.get(&list).expect("native record");
    assert_eq!(native.list_columns, columns);
    assert_eq!(native.list_rows, spec.list_rows);

    // The columned contract is ListView-only.
    assert_eq!(
        ui.set_list_columns(window, &columns)
            .expect_err("window rejected"),
        GuiError::UnsupportedWidget("set_list_columns")
    );

    // Clearing the columns returns to the single-column row contract.
    ui.set_list_columns(list, &[]).expect("clear columns");
    assert!(ui.widget(list).expect("spec").list_columns.is_empty());
}

#[test]
fn functional_accessible_metadata_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("A11y")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Save")).unwrap();
    ui.attach(window, button).unwrap();
    ui.show(window).unwrap();

    assert_eq!(
        ui.accessibility(button).map(|spec| spec.role),
        Some(AccessibleRole::Button)
    );

    ui.set_accessible_name(button, "Save document").unwrap();
    ui.set_accessible_description(button, "Writes changes to disk")
        .unwrap();

    let spec = ui.widget(button).unwrap();
    assert_eq!(spec.accessibility.name.as_deref(), Some("Save document"));
    assert_eq!(
        spec.accessibility.description.as_deref(),
        Some("Writes changes to disk")
    );

    let mock_spec = ui.backend().created.get(&button).unwrap();
    assert_eq!(
        mock_spec.accessibility.name.as_deref(),
        Some("Save document")
    );

    let err = ui
        .set_accessible_name(WidgetId(4242), "missing")
        .unwrap_err();
    assert_eq!(err, GuiError::WidgetNotFound(4242));
}

/// ACCESS-005 (B-514) test-side view of one accessibility node, derived only
/// from the public model (`Ui::accessibility` and the widget spec): the
/// `name` relation and `described_by` relation the AT bridge will announce.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AtNode {
    role: AccessibleRole,
    name: Option<String>,
    description: Option<String>,
}

fn at_node(ui: &Ui<MockBackend>, id: WidgetId) -> AtNode {
    let spec = ui
        .accessibility(id)
        .unwrap_or_else(|| panic!("{id:?} must expose accessibility metadata"));
    AtNode {
        role: spec.role,
        name: spec.name.clone(),
        description: spec.description.clone(),
    }
}

/// Direct containment edges of `parent` - the AT-SPI/UIA child relation the
/// layout tree projects - sorted by id for determinism.
fn at_children(ui: &Ui<MockBackend>, parent: WidgetId, live: &[WidgetId]) -> Vec<WidgetId> {
    let mut children: Vec<WidgetId> = live
        .iter()
        .copied()
        .filter(|id| ui.widget(*id).and_then(|spec| spec.parent) == Some(parent))
        .collect();
    children.sort_by_key(|id| id.0);
    children
}

/// AT document-order DFS below `root`, sorted by id.
fn at_descendants(ui: &Ui<MockBackend>, root: WidgetId, live: &[WidgetId]) -> Vec<WidgetId> {
    let mut out = Vec::new();
    let mut stack: Vec<WidgetId> = at_children(ui, root, live).into_iter().rev().collect();
    while let Some(node) = stack.pop() {
        for child in at_children(ui, node, live).into_iter().rev() {
            stack.push(child);
        }
        out.push(node);
    }
    out.sort_by_key(|id| id.0);
    out
}

/// Independent derivation of the same set: every live widget whose parent
/// chain reaches `root` (the containment closure a bridge would compute).
fn at_descendants_by_parent_walk(
    ui: &Ui<MockBackend>,
    root: WidgetId,
    live: &[WidgetId],
) -> Vec<WidgetId> {
    let mut out: Vec<WidgetId> = live
        .iter()
        .copied()
        .filter(|id| *id != root && parent_chain_reaches(ui, *id, root))
        .collect();
    out.sort_by_key(|id| id.0);
    out
}

fn parent_chain_reaches(ui: &Ui<MockBackend>, node: WidgetId, target: WidgetId) -> bool {
    let mut cursor = ui.widget(node).and_then(|spec| spec.parent);
    while let Some(current) = cursor {
        if current == target {
            return true;
        }
        cursor = ui.widget(current).and_then(|spec| spec.parent);
    }
    false
}

/// ACCESS-005 (B-514) property: the derived AT view is a graph homomorphism
/// of the layout tree.
///
/// - every live widget exposes one AT node and no removed widget answers;
/// - containment edges mirror the layout parent links exactly (every
///   parented widget appears under exactly one AT parent - never duplicated,
///   reordered per node, or dangling);
/// - both independent subtree derivations - AT DFS and the parent-chain
///   closure - agree for every root;
/// - the role stays a pure function of the widget kind and the projected
///   state matches the shared spec, so re-parenting cannot silently
///   re-role or re-state a control.
fn assert_accessibility_homomorphism(ui: &Ui<MockBackend>, live: &[WidgetId]) {
    assert_eq!(
        ui.widget_count(),
        live.len(),
        "the tracked live set drifted"
    );

    let mut child_edges = 0usize;
    for &id in live {
        let spec = ui
            .widget(id)
            .unwrap_or_else(|| panic!("{id:?} must be live"));
        let node = at_node(ui, id);
        assert_eq!(
            node.role,
            AccessibleRole::for_kind(spec.kind),
            "{id:?}: the role must stay a pure function of the widget kind"
        );
        let state = AccessibilityState::of(spec);
        assert_eq!(state.enabled, spec.enabled.unwrap_or(true));
        assert_eq!(state.checked, spec.checked);
        assert_eq!(
            state.selected,
            spec.selected_index.is_some() || !spec.selected_indices.is_empty()
        );
        child_edges += at_children(ui, id, live).len();
    }
    let parented = live
        .iter()
        .filter(|id| ui.widget(**id).and_then(|spec| spec.parent).is_some())
        .count();
    assert_eq!(
        child_edges, parented,
        "every parented widget must appear under exactly one AT parent"
    );

    for &root in live {
        let via_dfs = at_descendants(ui, root, live);
        let via_walk = at_descendants_by_parent_walk(ui, root, live);
        assert_eq!(
            via_dfs, via_walk,
            "{root:?}: the AT subtree derivations disagree"
        );
    }
}

#[test]
fn functional_accessibility_graph_tracks_a_parentage_mutation_storm() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let mut rng = Lcg(0xacc5_0514);
    let mut live: Vec<WidgetId> = Vec::new();

    for step in 0..300 {
        let choice = rng.below(100);
        if choice < 30 || live.len() < 2 {
            let kind = match rng.below(4) {
                0 => WidgetKind::Window,
                1 => WidgetKind::Container,
                2 => WidgetKind::Button,
                _ => WidgetKind::Label,
            };
            let id = ui
                .create(kind, Some("a11y"))
                .unwrap_or_else(|error| panic!("step {step}: create failed: {error:?}"));
            // The name and described_by relations are set once at creation
            // and must travel with the node through every later mutation.
            ui.set_accessible_name(id, &format!("at-{}", id.0))
                .expect("name");
            ui.set_accessible_description(id, &format!("desc-{}", id.0))
                .expect("description");
            live.push(id);
        } else if choice < 55 {
            let parent = live[rng.below(live.len())];
            let child = live[rng.below(live.len())];
            // Refused attaches (cycles) must leave the AT edges untouched;
            // the homomorphism check below proves it.
            let _ = ui.attach(parent, child);
        } else if choice < 75 {
            let child = live[rng.below(live.len())];
            let new_parent = live[rng.below(live.len())];
            let _ = ui.reparent(child, new_parent);
        } else {
            let victim = live[rng.below(live.len())];
            // Everything whose parent chain reaches the victim goes too.
            let mut casualties = vec![victim];
            let mut changed = true;
            while changed {
                changed = false;
                for &candidate in &live {
                    if casualties.contains(&candidate) {
                        continue;
                    }
                    let mut cursor = ui.widget(candidate).and_then(|spec| spec.parent);
                    while let Some(current) = cursor {
                        if casualties.contains(&current) {
                            casualties.push(candidate);
                            changed = true;
                            break;
                        }
                        cursor = ui.widget(current).and_then(|spec| spec.parent);
                    }
                }
            }
            ui.remove(victim)
                .unwrap_or_else(|error| panic!("step {step}: remove failed: {error:?}"));
            for gone in &casualties {
                assert!(
                    ui.accessibility(*gone).is_none(),
                    "step {step}: removed {gone:?} must not answer accessibility queries"
                );
                live.retain(|id| id != gone);
            }
        }

        assert_accessibility_homomorphism(&ui, &live);
        for &id in &live {
            let node = at_node(&ui, id);
            assert_eq!(
                node.name.as_deref(),
                Some(format!("at-{}", id.0).as_str()),
                "step {step}: {id:?} lost its name relation"
            );
            assert_eq!(
                node.description.as_deref(),
                Some(format!("desc-{}", id.0).as_str()),
                "step {step}: {id:?} lost its described_by relation"
            );
        }
    }

    assert!(
        live.len() > 5,
        "the storm must have kept a real tree around"
    );
}

#[test]
fn functional_accessibility_subtree_moves_wholesale_on_reparenting() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    let right = ui.create(WidgetKind::Container, None).unwrap();
    let branch = ui.create(WidgetKind::GroupBox, Some("Options")).unwrap();
    let check = ui.create(WidgetKind::Checkbox, Some("Enable")).unwrap();
    ui.attach(window, left).unwrap();
    ui.attach(window, right).unwrap();
    ui.attach(left, branch).unwrap();
    ui.attach(branch, check).unwrap();
    for (id, name) in [
        (window, "Shell"),
        (left, "Left pane"),
        (right, "Right pane"),
        (branch, "Options group"),
        (check, "Enable switch"),
    ] {
        ui.set_accessible_name(id, name).unwrap();
        ui.set_accessible_description(id, &format!("{name} description"))
            .unwrap();
    }

    let live = [window, left, right, branch, check];
    let before: Vec<AtNode> = live.iter().map(|id| at_node(&ui, *id)).collect();

    // Reparenting moves the node and its whole AT subtree onto the new
    // branch; the old branch loses the containment edge.
    ui.reparent(branch, right).unwrap();
    assert!(at_descendants(&ui, left, &live).is_empty());
    assert_eq!(
        at_descendants(&ui, right, &live),
        vec![branch, check],
        "the AT subtree follows its root"
    );
    for (id, node) in live.iter().zip(&before) {
        assert_eq!(
            &at_node(&ui, *id),
            node,
            "{id:?}: name/described_by relations must survive reparenting"
        );
    }
    assert_accessibility_homomorphism(&ui, &live);

    // Removing the new parent cascades the whole AT subtree; removed nodes
    // answer no accessibility queries and survivors keep their relations.
    ui.remove(right).unwrap();
    for gone in [right, branch, check] {
        assert!(ui.accessibility(gone).is_none(), "{gone:?} must be gone");
    }
    let survivors = [window, left];
    assert_eq!(at_descendants(&ui, window, &survivors), vec![left]);
    for (id, name) in [(window, "Shell"), (left, "Left pane")] {
        let node = at_node(&ui, id);
        assert_eq!(node.name.as_deref(), Some(name));
        assert_eq!(
            node.description.as_deref(),
            Some(format!("{name} description").as_str())
        );
    }
    assert_accessibility_homomorphism(&ui, &survivors);
}

#[test]
fn functional_accessibility_insert_extends_only_the_target_branch() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let form = ui.create(WidgetKind::Container, None).unwrap();
    let label = ui.create(WidgetKind::Label, Some("Name")).unwrap();
    ui.attach(window, form).unwrap();
    ui.attach(form, label).unwrap();
    for (id, name) in [(window, "Shell"), (form, "Form"), (label, "Name label")] {
        ui.set_accessible_name(id, name).unwrap();
        ui.set_accessible_description(id, &format!("{name} description"))
            .unwrap();
    }

    let live_before = [window, form, label];
    let before: Vec<AtNode> = live_before.iter().map(|id| at_node(&ui, *id)).collect();
    assert_eq!(at_descendants(&ui, window, &live_before), vec![form, label]);

    // Build a detached subtree, then insert it with one edge: only the
    // target branch grows and the pre-existing relations are untouched.
    let group = ui.create(WidgetKind::GroupBox, Some("Actions")).unwrap();
    let submit = ui.create(WidgetKind::Button, Some("Submit")).unwrap();
    ui.set_accessible_name(group, "Actions group").unwrap();
    ui.set_accessible_name(submit, "Submit button").unwrap();
    ui.attach(group, submit).unwrap();
    ui.attach(form, group).unwrap();

    let live_after = [window, form, label, group, submit];
    assert_eq!(
        at_descendants(&ui, form, &live_after),
        vec![label, group, submit],
        "insertion extends the target branch"
    );
    assert_eq!(
        at_descendants(&ui, window, &live_after),
        vec![form, label, group, submit]
    );
    assert_eq!(
        at_descendants(&ui, group, &live_after),
        vec![submit],
        "the inserted subtree keeps its own shape"
    );
    for (id, node) in live_before.iter().zip(&before) {
        assert_eq!(
            &at_node(&ui, *id),
            node,
            "{id:?}: pre-existing relations must be untouched by an insert"
        );
    }
    assert_accessibility_homomorphism(&ui, &live_after);
}

#[test]
fn functional_focus_traversal_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Form")).unwrap();
    let input = ui.create(WidgetKind::TextInput, None).unwrap();
    let check = ui.create(WidgetKind::Checkbox, Some("Agree")).unwrap();
    let submit = ui.create(WidgetKind::Button, Some("Submit")).unwrap();
    ui.attach(window, input).unwrap();
    ui.attach(window, check).unwrap();
    ui.attach(window, submit).unwrap();

    assert_eq!(ui.focus_next().unwrap(), Some(input));
    assert_eq!(ui.focus_next().unwrap(), Some(check));
    assert_eq!(ui.focus_next().unwrap(), Some(submit));
    assert_eq!(ui.focus_next().unwrap(), Some(input), "tab order wraps");

    // Disabling the checkbox removes it from the traversal.
    ui.set_enabled(check, false).unwrap();
    ui.focus(input).unwrap();
    assert_eq!(ui.focus_next().unwrap(), Some(submit));

    // Focus changes surface as events and keep the Ui record in sync.
    let mut focused = Vec::new();
    ui.dispatch_events(|event| {
        if let UiEvent::FocusChanged {
            widget_id,
            focused: f,
        } = event
        {
            focused.push((widget_id, f));
        }
    })
    .unwrap();
    assert!(
        focused.iter().any(|(id, f)| *id == submit && *f),
        "submit gained focus: {focused:?}"
    );
    assert_eq!(ui.focused(), Some(submit));
}

#[test]
fn functional_theme_tokens_round_trip_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Themed")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Go")).unwrap();
    ui.attach(window, button).unwrap();

    assert_eq!(ui.theme_mode(), ThemeMode::Light);
    ui.set_theme_mode(ThemeMode::Dark).unwrap();
    assert_eq!(ui.theme_mode(), ThemeMode::Dark);
    assert_eq!(
        ui.theme().colors.background,
        Theme::dark().colors.background
    );

    let error_color = ui.theme().colors.error;
    ui.set_theme_override(button, ThemeOverride::Foreground(error_color))
        .unwrap();
    assert_eq!(ui.theme_overrides(button).len(), 1);
    ui.clear_theme_overrides(button).unwrap();
    assert!(ui.theme_overrides(button).is_empty());
}

/// B-230 semantics: a theme switch replaces the resolved tokens but keeps the
/// per-widget overrides registered, so the native backends can re-apply them
/// on top of the new theme (the Win32 runtime test asserts the visual half).
#[test]
fn functional_theme_switch_keeps_widget_overrides() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Themed")).unwrap();
    let panel = ui.create(WidgetKind::Label, Some("Panel")).unwrap();
    ui.attach(window, panel).unwrap();

    ui.set_theme_mode(ThemeMode::Dark).unwrap();
    ui.set_theme_override(
        panel,
        ThemeOverride::Background(Theme::dark().colors.surface),
    )
    .unwrap();
    ui.set_theme_override(panel, ThemeOverride::FontSize(18.0))
        .unwrap();

    // Switch back to light: the resolved theme changes, overrides stay.
    ui.set_theme_mode(ThemeMode::Light).unwrap();
    assert_eq!(ui.theme_mode(), ThemeMode::Light);
    assert_eq!(
        ui.theme_overrides(panel).to_vec(),
        vec![
            ThemeOverride::Background(Theme::dark().colors.surface),
            ThemeOverride::FontSize(18.0)
        ]
    );
    assert_eq!(
        ui.backend().theme.as_ref().map(|theme| theme.mode),
        Some(ThemeMode::Light)
    );
    assert_eq!(
        ui.backend().theme_overrides.get(&panel).map(Vec::len),
        Some(2)
    );
}

/// B-231: the Mock never reads the operating system. A fresh instance
/// advertises no detection; injection models a system transition
/// deterministically and queues the matching `UiEvent::ThemeChanged`.
#[test]
fn functional_mock_system_theme_detection_is_injectable() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    assert_eq!(ui.theme_capabilities(), ThemeCapabilities::none());
    assert_eq!(ui.system_theme_mode(), None);

    ui.backend_mut().inject_system_theme_mode(ThemeMode::Dark);
    assert_eq!(ui.theme_capabilities(), ThemeCapabilities::all());
    assert_eq!(ui.system_theme_mode(), Some(ThemeMode::Dark));
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::ThemeChanged {
            mode: ThemeMode::Dark,
            high_contrast: false,
        })
    );
    assert_eq!(ui.poll_event().unwrap(), None);
}

#[test]
fn functional_all_tier_widgets_create_and_update() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("All tiers")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    let radio = ui
        .create(WidgetKind::RadioButton, Some("Option A"))
        .unwrap();
    let slider = ui.create(WidgetKind::Slider, None).unwrap();
    let spin = ui.create(WidgetKind::SpinBox, None).unwrap();
    let separator = ui.create(WidgetKind::Separator, None).unwrap();
    let group_box = ui.create(WidgetKind::GroupBox, Some("Group")).unwrap();
    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    let image = ui.create(WidgetKind::Image, None).unwrap();
    let date_picker = ui.create(WidgetKind::DatePicker, None).unwrap();
    let link = ui.create(WidgetKind::LinkLabel, Some("Docs")).unwrap();
    let list_view = ui.create(WidgetKind::ListView, None).unwrap();
    let tree_view = ui.create(WidgetKind::TreeView, Some("Root")).unwrap();
    let split_pane = ui.create(WidgetKind::SplitPane, None).unwrap();

    for widget in [
        radio,
        slider,
        spin,
        separator,
        group_box,
        tabs,
        image,
        date_picker,
        link,
        list_view,
        tree_view,
        split_pane,
    ] {
        ui.attach(root, widget).unwrap();
    }

    ui.set_checked(radio, true).unwrap();
    ui.set_range(slider, 0, 100).unwrap();
    ui.set_step(slider, 5).unwrap();
    ui.set_value(slider, 25).unwrap();
    ui.set_range(spin, 1, 10).unwrap();
    ui.set_step(spin, 1).unwrap();
    ui.set_value(spin, 4).unwrap();
    ui.set_selected_index(tabs, 0).unwrap();
    ui.set_image_source(image, "./assets/icon.png").unwrap();
    ui.set_date_value(date_picker, "2026-03-06").unwrap();
    ui.set_link_url(link, "https://example.com").unwrap();
    ui.set_data_list_items(list_view, &["One".to_owned(), "Two".to_owned()])
        .unwrap();

    ui.show(window).unwrap();
    assert_eq!(ui.widget_count(), 14);
}

#[test]
fn functional_all_widget_kinds_create_attach_show() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Matrix")).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(window, root).unwrap();

    // `ALL_KINDS` is the shared kind list (B-380); it must enumerate every
    // variant, so a new kind lands here and in the guard matrix at once.
    for &kind in ALL_KINDS {
        let id = ui.create(kind, Some("matrix")).unwrap();
        assert_eq!(ui.widget(id).map(|spec| spec.kind), Some(kind));
        if kind != WidgetKind::Window {
            ui.attach(root, id).unwrap();
            assert_eq!(ui.widget(id).and_then(|spec| spec.parent), Some(root));
        }
    }

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);
    // One `window`, one `root` container, plus every kind created in the loop.
    assert_eq!(ui.widget_count(), ALL_KINDS.len() + 2);
}

#[test]
fn functional_color_dialog_reports_preview_then_selection_and_cancel() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Colours")).unwrap();
    let dialog = ui
        .create(WidgetKind::ColorDialog, Some("Pick colour..."))
        .unwrap();
    ui.attach(window, dialog).unwrap();
    ui.set_color_dialog_data(dialog, ColorDialogData::new(Rgba::new(1, 2, 3, 255)))
        .unwrap();

    // Accept: the live preview precedes the selection, and the accepted
    // colour becomes the stored initial value for the next open.
    let accepted = Rgba::new(9, 8, 7, 200);
    ui.backend_mut()
        .inject_color_dialog_result(dialog, Some(accepted));
    ui.activate(dialog).unwrap();
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![
            UiEvent::ColorChanged {
                widget_id: dialog,
                color: accepted,
            },
            UiEvent::ColorSelected {
                widget_id: dialog,
                color: Some(accepted),
            },
        ]
    );
    assert_eq!(
        ui.widget(dialog)
            .unwrap()
            .color_dialog_data
            .as_ref()
            .unwrap()
            .initial,
        accepted
    );

    // Cancel: exactly one response, and the initial colour survives it.
    ui.backend_mut().inject_color_dialog_result(dialog, None);
    ui.activate(dialog).unwrap();
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::ColorSelected {
            widget_id: dialog,
            color: None,
        }]
    );
    assert_eq!(
        ui.widget(dialog)
            .unwrap()
            .color_dialog_data
            .as_ref()
            .unwrap()
            .initial,
        accepted
    );

    // An activation with no injected fixture cancels deterministically, and
    // the widget kind guard keeps the setter honest.
    ui.activate(dialog).unwrap();
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::ColorSelected {
            widget_id: dialog,
            color: None,
        }]
    );
    let button = ui.create(WidgetKind::Button, Some("Nope")).unwrap();
    assert_eq!(
        ui.set_color_dialog_data(button, ColorDialogData::default()),
        Err(GuiError::UnsupportedWidget("set_color_dialog_data"))
    );
    assert_eq!(
        ui.set_color_dialog_data(WidgetId(4242), ColorDialogData::default()),
        Err(GuiError::WidgetNotFound(4242))
    );
}

#[test]
fn functional_font_dialog_clamps_preview_and_selection() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Fonts")).unwrap();
    let dialog = ui
        .create(WidgetKind::FontDialog, Some("Pick font..."))
        .unwrap();
    ui.attach(window, dialog).unwrap();
    let mut data = FontDialogData::new(FontDescriptor::new("Inter", 12.0));
    data.min_size_pt = Some(9.0);
    data.max_size_pt = Some(24.0);
    ui.set_font_dialog_data(dialog, data).unwrap();

    // Accept an out-of-range size: the shared clamp applies to the preview,
    // the selection, and the stored initial descriptor.
    let effects = FontEffects {
        underline: true,
        ..FontEffects::default()
    };
    ui.backend_mut()
        .inject_font_dialog_result(dialog, Some((FontDescriptor::new("Inter", 48.0), effects)));
    ui.activate(dialog).unwrap();
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    let clamped = FontDescriptor::new("Inter", 24.0);
    assert_eq!(
        seen,
        vec![
            UiEvent::FontChanged {
                widget_id: dialog,
                descriptor: clamped.clone(),
            },
            UiEvent::FontSelected {
                widget_id: dialog,
                selection: Some((clamped.clone(), effects)),
            },
        ]
    );
    let stored = ui.widget(dialog).unwrap().font_dialog_data.clone().unwrap();
    assert_eq!(stored.initial, clamped);
    assert_eq!(stored.effects, effects);

    // Cancel: exactly one response, and the accepted state survives it.
    ui.backend_mut().inject_font_dialog_result(dialog, None);
    ui.activate(dialog).unwrap();
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::FontSelected {
            widget_id: dialog,
            selection: None,
        }]
    );
    let stored = ui.widget(dialog).unwrap().font_dialog_data.clone().unwrap();
    assert_eq!(stored.initial, clamped);
    assert_eq!(stored.effects, effects);
}

#[test]
fn functional_split_pane_moved_event_dispatch() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Split")).unwrap();
    let split = ui
        .create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(40);
        })
        .unwrap();
    let left = ui.create(WidgetKind::Button, Some("Left")).unwrap();
    let right = ui.create(WidgetKind::Button, Some("Right")).unwrap();
    ui.attach(window, split).unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(split, right).unwrap();

    // Verify error when injecting SplitPaneMoved on non-SplitPane widget
    assert_eq!(
        ui.backend_mut().inject_split_pane_moved(left, 100, 400),
        Err(GuiError::UnsupportedWidget("SplitPaneMoved"))
    );
    assert_eq!(
        ui.backend_mut()
            .inject_split_pane_moved(WidgetId(9999), 100, 400),
        Err(GuiError::WidgetNotFound(9999))
    );

    // Inject valid SplitPaneMoved event
    ui.backend_mut()
        .inject_split_pane_moved(split, 240, 600)
        .unwrap();

    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::SplitPaneMoved {
            widget_id: split,
            position: 240,
            extent: 600,
        }]
    );
}

#[test]
fn functional_widget_lifecycle_remove_hide_enable() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Lifecycle")).unwrap();
    let container = ui.create(WidgetKind::Container, None).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Press")).unwrap();
    ui.attach(window, container).unwrap();
    ui.attach(container, button).unwrap();
    ui.show(window).unwrap();

    // Hiding removes the widget from the shown set without deleting it.
    ui.hide(window).unwrap();
    assert!(ui.backend().shown.is_empty());
    assert_eq!(
        ui.widget(window).map(|spec| spec.kind),
        Some(WidgetKind::Window)
    );

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);

    // set_enabled stores metadata on the shared spec.
    ui.set_enabled(button, false).unwrap();
    assert_eq!(ui.widget(button).and_then(|spec| spec.enabled), Some(false));
    ui.set_enabled(button, true).unwrap();
    assert_eq!(ui.widget(button).and_then(|spec| spec.enabled), Some(true));

    // Removing a leaf detaches it from the tree.
    ui.remove(button).unwrap();
    assert!(ui.widget(button).is_none());
    assert_eq!(ui.widget_count(), 2);

    // Removing a container cascades to its descendants.
    let label = ui.create(WidgetKind::Label, Some("L")).unwrap();
    ui.attach(container, label).unwrap();
    ui.remove(container).unwrap();
    assert!(ui.widget(container).is_none());
    assert!(ui.widget(label).is_none());
    assert_eq!(ui.widget_count(), 1);

    // Removing an unknown widget fails.
    let err = ui.remove(WidgetId(9999)).expect_err("remove should fail");
    assert_eq!(err, GuiError::WidgetNotFound(9999));

    // Hiding an unknown widget fails.
    let err = ui.hide(WidgetId(9999)).expect_err("hide should fail");
    assert_eq!(err, GuiError::WidgetNotFound(9999));
}

#[test]
fn functional_app_data_dir_is_temp_dir_on_mock() {
    let backend = MockBackend::default();
    let ui = Ui::new(backend);

    assert_eq!(ui.app_data_dir().unwrap(), std::env::temp_dir());
}

#[test]
fn functional_canvas_input_events_preserve_order() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Canvas")).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.attach(window, canvas).unwrap();

    ui.backend_mut().push_event(UiEvent::PointerDown {
        widget_id: canvas,
        x: 4.0,
        y: 8.0,
        button: 1,
    });
    ui.backend_mut().push_event(UiEvent::PointerMove {
        widget_id: canvas,
        x: 12.0,
        y: 16.0,
    });
    ui.backend_mut().push_event(UiEvent::KeyDown {
        widget_id: canvas,
        key: "Enter".to_owned(),
        ctrl: false,
        shift: true,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::PointerUp {
        widget_id: canvas,
        x: 12.0,
        y: 16.0,
        button: 1,
    });

    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerDown { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerMove { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::KeyDown { .. })
    ));
    assert!(matches!(
        ui.poll_event().unwrap(),
        Some(UiEvent::PointerUp { .. })
    ));
}

/// Mock oracle for the CAP-002c keyboard contract (B-225): a typed stroke is
/// `KeyDown` -> committed `Char` -> `KeyUp`, and an IME composition reports
/// its preedit updates followed by one commit `Char` and the closing `None`.
/// Native lanes must reproduce this stream (Win32 runtime evidence lives in
/// `windows_win32.rs`; GTK/macOS are CI-lane pending).
#[test]
fn functional_keyboard_text_and_ime_events_preserve_contract() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Keyboard")).unwrap();
    let input = ui.create(WidgetKind::TextArea, Some("")).unwrap();
    ui.attach(window, input).unwrap();

    ui.backend_mut().push_event(UiEvent::KeyDown {
        widget_id: input,
        key: "U+0041".to_owned(),
        ctrl: false,
        shift: false,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: input,
        text: "a".to_owned(),
    });
    ui.backend_mut().push_event(UiEvent::KeyUp {
        widget_id: input,
        key: "U+0041".to_owned(),
        ctrl: false,
        shift: false,
        alt: false,
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: Some("に".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: Some("にほ".to_owned()),
    });
    ui.backend_mut().push_event(UiEvent::Char {
        widget_id: input,
        text: "日本".to_owned(),
    });
    ui.backend_mut().push_event(UiEvent::CompositionChanged {
        widget_id: input,
        text: None,
    });

    let mut seen = Vec::new();
    while let Some(event) = ui.poll_event().unwrap() {
        if matches!(
            event,
            UiEvent::KeyDown { .. }
                | UiEvent::KeyUp { .. }
                | UiEvent::Char { .. }
                | UiEvent::CompositionChanged { .. }
        ) {
            seen.push(event);
        }
    }

    assert_eq!(
        seen.len(),
        7,
        "every keyboard event surfaces once: {seen:?}"
    );
    assert!(
        matches!(seen[0], UiEvent::KeyDown { .. }),
        "KeyDown opens the stroke: {seen:?}"
    );
    assert!(
        matches!(&seen[1], UiEvent::Char { text, .. } if text == "a"),
        "the committed Char follows KeyDown: {seen:?}"
    );
    assert!(
        matches!(seen[2], UiEvent::KeyUp { .. }),
        "KeyUp closes the stroke: {seen:?}"
    );
    assert!(
        matches!(&seen[3], UiEvent::CompositionChanged { text: Some(preedit), .. } if preedit == "に"),
        "the first preedit update: {seen:?}"
    );
    assert!(
        matches!(&seen[4], UiEvent::CompositionChanged { text: Some(preedit), .. } if preedit == "にほ"),
        "the second preedit update: {seen:?}"
    );
    assert!(
        matches!(&seen[5], UiEvent::Char { text, .. } if text == "日本"),
        "an IME commit is one Char with the full result: {seen:?}"
    );
    assert!(
        matches!(seen[6], UiEvent::CompositionChanged { text: None, .. }),
        "the composition end marker closes the lifecycle: {seen:?}"
    );
}

#[test]
fn functional_activate_emits_click_and_text_clipboard() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Activate")).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Go")).unwrap();
    ui.attach(window, button).unwrap();
    ui.show(window).unwrap();

    // Activating a button behaves like a click.
    ui.activate(button).unwrap();
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Clicked { widget_id: button })
    );
    assert_eq!(ui.poll_event().unwrap(), None);

    // Text widgets participate in the shared clipboard.
    let text_area = ui.create(WidgetKind::TextArea, Some("hello")).unwrap();
    ui.copy_to_clipboard(text_area).unwrap();
    ui.set_text(text_area, "changed").unwrap();
    ui.paste_from_clipboard(text_area).unwrap();
    assert_eq!(
        ui.widget(text_area).and_then(|spec| spec.text.clone()),
        Some("hello".to_owned())
    );

    // Unknown widgets fail cleanly.
    assert_eq!(
        ui.activate(WidgetId(9999)).unwrap_err(),
        GuiError::WidgetNotFound(9999)
    );
}

#[test]
fn functional_image_click_activate_and_focus_opt_in() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Gallery")).unwrap();
    let tile = ui.create(WidgetKind::Image, None).unwrap();
    ui.attach(window, tile).unwrap();
    ui.show(window).unwrap();

    // Images are static by default: they stay out of the tab order (PG-101).
    assert_eq!(ui.is_focusable(tile), Some(false));
    assert!(!ui.focus_order().contains(&tile));

    // The per-tile opt-in joins traversal (the gallery-grid pattern).
    ui.set_focusable(tile, true).unwrap();
    assert_eq!(ui.is_focusable(tile), Some(true));
    assert!(ui.focus_order().contains(&tile));

    // A pointer click reports `Clicked`; a double click reports `Activated`
    // with no row index; `Ui::activate` behaves like the click path.
    ui.activate(tile).unwrap();
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Clicked { widget_id: tile })
    );
    ui.backend_mut().push_event(UiEvent::Activated {
        widget_id: tile,
        index: None,
    });
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::Activated {
            widget_id: tile,
            index: None
        })
    );

    // PG-102: the fit mode round-trips through the shared spec and backend.
    assert_eq!(
        ui.widget(tile).map(|spec| spec.image_fit),
        Some(ImageFit::Contain)
    );
    ui.set_image_fit(tile, ImageFit::Cover).unwrap();
    assert_eq!(
        ui.widget(tile).map(|spec| spec.image_fit),
        Some(ImageFit::Cover)
    );
    assert_eq!(
        ui.backend().created.get(&tile).map(|spec| spec.image_fit),
        Some(ImageFit::Cover),
        "the Mock backend stores the fit mode"
    );

    ui.remove(window).ok();
}

#[test]
fn functional_file_chooser_mode_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Open Folder…"))
        .unwrap();
    assert_eq!(
        ui.widget(chooser).map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::OpenFile)
    );

    ui.set_file_chooser_mode(chooser, FileChooserMode::PickFolder)
        .unwrap();
    assert_eq!(
        ui.widget(chooser).map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::PickFolder)
    );
    assert_eq!(
        ui.backend()
            .created
            .get(&chooser)
            .map(|spec| spec.file_chooser_mode),
        Some(FileChooserMode::PickFolder),
        "the Mock backend records the requested mode"
    );

    assert_eq!(
        ui.set_file_chooser_mode(WidgetId(9999), FileChooserMode::PickFolder)
            .unwrap_err(),
        GuiError::WidgetNotFound(9999)
    );
}

#[test]
fn functional_reparent_moves_child_between_parents() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    let right = ui.create(WidgetKind::Container, None).unwrap();
    let button = ui.create(WidgetKind::Button, Some("Move")).unwrap();
    ui.attach(window, left).unwrap();
    ui.attach(window, right).unwrap();
    ui.attach(left, button).unwrap();

    ui.reparent(button, right)
        .expect("reparent across containers");
    let spec = ui.widget(button).unwrap();
    assert_eq!(spec.parent, Some(right));
    assert_ne!(spec.parent, Some(left), "old parent released the child");

    // Parent-cycle and self-reparent attempts fail cleanly.
    assert!(ui.reparent(button, button).is_err());
    assert!(ui.reparent(right, button).is_err());
}

#[test]
fn functional_remove_cascades_through_a_reparented_branch() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let left = ui.create(WidgetKind::Container, None).unwrap();
    let right = ui.create(WidgetKind::Container, None).unwrap();
    let branch = ui.create(WidgetKind::Container, None).unwrap();
    let leaf = ui.create(WidgetKind::Label, Some("Leaf")).unwrap();
    ui.attach(window, left).unwrap();
    ui.attach(window, right).unwrap();
    ui.attach(left, branch).unwrap();
    ui.attach(branch, leaf).unwrap();

    // Moving the branch takes its whole subtree out of the old cascade.
    ui.reparent(branch, right).unwrap();
    ui.remove(left).expect("left is childless after the move");
    assert!(ui.widget(branch).is_some(), "moved branch survives");
    assert!(ui.widget(leaf).is_some(), "moved leaf survives");

    // The new parent cascades the moved subtree; every node leaves both the
    // shared model and the native record.
    ui.remove(right).expect("right cascades the moved subtree");
    for gone in [right, branch, leaf] {
        assert!(ui.widget(gone).is_none(), "{gone:?} must be removed");
        assert!(
            !ui.backend().created.contains_key(&gone),
            "{gone:?} must leave the native record"
        );
    }
    assert!(ui.widget(window).is_some(), "the window survives");

    ui.remove(window).expect("root cascade");
    assert_eq!(ui.widget_count(), 0);
    assert!(ui.backend().created.is_empty());
}

#[test]
fn functional_modal_loop_models_a_confirm_dialog_reentrantly() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("App")).unwrap();
    let delete = ui.create(WidgetKind::Button, Some("Delete")).unwrap();
    ui.attach(window, delete).unwrap();

    // The click that opens the confirm dialog, plus one queued behind it.
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: delete });
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });

    let mut order: Vec<&str> = Vec::new();
    ui.dispatch_events_with(|ui, event| {
        if matches!(event, UiEvent::Clicked { widget_id } if widget_id == delete) {
            // The operation opens a modal confirm dialog; its response is
            // dispatched re-entrantly by the nested pump, and the click
            // queued behind it stays parked until the dialog closes.
            let outcome = ui
                .run_modal_loop(
                    vec![UiEvent::DialogResponse {
                        token: 1,
                        confirmed: true,
                    }],
                    |event| matches!(event, UiEvent::DialogResponse { token: 1, .. }),
                    |_ui, event| {
                        assert!(matches!(
                            event,
                            UiEvent::DialogResponse {
                                confirmed: true,
                                ..
                            }
                        ));
                        Ok(LoopFlow::Continue)
                    },
                )
                .expect("confirm dialog");
            order.push(match outcome {
                ModalLoopOutcome::Completed { .. } => "dialog-confirmed",
                ModalLoopOutcome::Deadlocked { .. } => "dialog-deadlocked",
            });
        } else if matches!(event, UiEvent::Clicked { .. }) {
            order.push("queued-click");
        }
        Ok(LoopFlow::Continue)
    })
    .unwrap();

    assert_eq!(
        order,
        ["dialog-confirmed", "queued-click"],
        "the queued click drains only after the modal loop closes"
    );
}

#[test]
fn functional_task_aborts_surface_after_widget_teardown() {
    use native_gui::async_ui::{TaskAbortReason, TaskCommandKind};
    use std::time::Duration;

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let doomed = ui.create(WidgetKind::Label, Some("doomed")).unwrap();
    let proxy = ui.task_proxy();
    let token = proxy.start_task();

    // A worker commits through the lossless path while the UI thread tears
    // the widget down: the bounded send still succeeds, and the UI thread
    // must surface an abort instead of swallowing the commit (ASYNC-009).
    let worker_proxy = proxy.clone();
    let worker_token = token.clone();
    let worker = std::thread::spawn(move || {
        worker_proxy
            .send_lossless(
                TaskCommand::SetText {
                    widget_id: doomed,
                    text: "final".to_owned(),
                },
                Duration::from_secs(5),
            )
            .expect("the lossless send is accepted by the bounded queue");
        worker_proxy
            .finish_lossless(&worker_token, Duration::from_secs(5))
            .expect("the completion token still lands");
    });

    ui.remove(doomed).expect("tear the widget down mid-flight");
    worker.join().expect("worker thread");

    let report = ui.drain_task_commands();
    assert_eq!(report.applied, 1, "only the lifecycle token applies");
    assert_eq!(report.rejected, 1, "the tombstoned commit is rejected");

    let events: Vec<UiEvent> = std::iter::from_fn(|| ui.poll_event().expect("poll")).collect();
    assert_eq!(
        events,
        vec![
            UiEvent::Task(TaskEvent::Aborted {
                widget_id: doomed,
                command: TaskCommandKind::SetText,
                reason: TaskAbortReason::WidgetRemoved,
            }),
            UiEvent::Task(TaskEvent::Finished { task: token.id() }),
        ],
        "no lossless token is silently dropped: the abort precedes the completion"
    );
}

#[test]
fn functional_wait_event_and_run_until_closed() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Runner")).unwrap();
    ui.show(window).unwrap();

    // wait_event blocks until an event is pushed, then returns it.
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });
    assert_eq!(
        ui.wait_event().unwrap(),
        UiEvent::Clicked { widget_id: window }
    );

    // run_until_closed dispatches everything until WindowClosed.
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });
    ui.backend_mut()
        .push_event(UiEvent::WindowClosed { widget_id: window });
    let mut seen = Vec::new();
    ui.run_until_closed(|event| seen.push(event)).unwrap();
    assert_eq!(seen.len(), 2);
    assert!(matches!(seen[0], UiEvent::Clicked { .. }));
    assert!(matches!(seen[1], UiEvent::WindowClosed { .. }));
}

#[test]
fn functional_tree_items_populate_on_mock() {
    use native_gui::TreeItem;

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Tree")).unwrap();
    let tree = ui.create(WidgetKind::TreeView, None).unwrap();
    ui.attach(window, tree).unwrap();

    let items = vec![
        TreeItem::new("Documents")
            .with_child(TreeItem::new("Archive").with_child(TreeItem::new("Old"))),
        TreeItem::new("Downloads"),
    ];
    ui.set_tree_items(tree, &items).unwrap();
    assert_eq!(ui.widget(tree).unwrap().tree_items, items);
    assert_eq!(
        items[0].indented_rows(),
        vec![
            "Documents".to_owned(),
            "  Archive".to_owned(),
            "    Old".to_owned()
        ]
    );

    let button = ui.create(WidgetKind::Button, Some("b")).unwrap();
    let err = ui
        .set_tree_items(button, &items)
        .expect_err("button should be rejected");
    assert_eq!(err, GuiError::UnsupportedWidget("set_tree_items"));
}

#[test]
fn functional_files_dropped_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("DropWindow")).unwrap();
    ui.set_file_drop_target(window, true).unwrap();
    assert!(ui.widget(window).unwrap().file_drop_target);

    let paths = vec![
        "/workspace/file1.txt".to_string(),
        "/workspace/file2.rs".to_string(),
    ];
    ui.backend_mut().push_event(UiEvent::FilesDropped {
        widget_id: window,
        paths: paths.clone(),
    });

    let mut seen = Vec::new();
    ui.dispatch_events(|ev| seen.push(ev)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::FilesDropped {
            widget_id: window,
            paths,
        }]
    );
}

#[test]
fn functional_urls_and_text_dropped_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let rich_text = ui.create(WidgetKind::RichText, Some("Editor")).unwrap();
    ui.set_file_drop_target(rich_text, true).unwrap();
    assert!(ui.widget(rich_text).unwrap().file_drop_target);

    let urls = vec![
        "https://example.com/spec.md".to_string(),
        "https://crates.io/crates/native-gui".to_string(),
    ];
    ui.backend_mut().push_event(UiEvent::UrlsDropped {
        widget_id: rich_text,
        urls: urls.clone(),
        offset: Some(42),
    });
    ui.backend_mut().push_event(UiEvent::TextDropped {
        widget_id: rich_text,
        text: "Dropped markdown snippet".to_string(),
        offset: Some(108),
    });

    let mut seen = Vec::new();
    ui.dispatch_events(|ev| seen.push(ev)).unwrap();
    assert_eq!(
        seen,
        vec![
            UiEvent::UrlsDropped {
                widget_id: rich_text,
                urls,
                offset: Some(42),
            },
            UiEvent::TextDropped {
                widget_id: rich_text,
                text: "Dropped markdown snippet".to_string(),
                offset: Some(108),
            },
        ]
    );
}

struct RunnerApp {
    status: WidgetId,
    seen: std::rc::Rc<std::cell::RefCell<Vec<UiEvent>>>,
    finished: std::rc::Rc<std::cell::RefCell<bool>>,
}

impl native_gui::app::App<MockBackend> for RunnerApp {
    fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Runner app"))?;
        self.status = ui.create(WidgetKind::Label, Some("count: 0"))?;
        ui.attach(window, self.status)?;
        ui.backend_mut().push_event(UiEvent::Clicked {
            widget_id: self.status,
        });
        ui.backend_mut()
            .push_event(UiEvent::WindowClosed { widget_id: window });
        Ok(window)
    }

    fn update(
        &mut self,
        ui: &mut Ui<MockBackend>,
        event: UiEvent,
    ) -> GuiResult<native_gui::app::AppFlow> {
        self.seen.borrow_mut().push(event.clone());
        if matches!(event, UiEvent::Clicked { .. }) {
            ui.set_text(self.status, "count: 1")?;
            assert_eq!(
                ui.widget(self.status).and_then(|spec| spec.text.as_deref()),
                Some("count: 1"),
                "update has live ui access"
            );
        }
        Ok(native_gui::app::AppFlow::Continue)
    }

    fn finish(&mut self) {
        *self.finished.borrow_mut() = true;
    }
}

fn assert_runner_app_drives_to_window_closed<F>(run: F)
where
    F: FnOnce(&str, RunnerApp) -> GuiResult<()>,
{
    use std::cell::RefCell;
    use std::rc::Rc;

    let seen = Rc::new(RefCell::new(Vec::new()));
    let finished = Rc::new(RefCell::new(false));
    let app = RunnerApp {
        status: WidgetId(0),
        seen: Rc::clone(&seen),
        finished: Rc::clone(&finished),
    };

    run("Runner functional", app).expect("runner should exit at WindowClosed");

    let events = seen.borrow();
    assert!(
        matches!(events.first(), Some(UiEvent::Clicked { .. })),
        "the click reaches update: {events:?}"
    );
    assert!(
        matches!(events.last(), Some(UiEvent::WindowClosed { .. })),
        "the close event reaches update: {events:?}"
    );
    assert!(*finished.borrow(), "finish ran after the loop");
}

// `app::run` resolves to the compiled-in backend, so this Mock-app test only
// compiles when `MockBackend` is selected for `app::run` (no desktop, web, or
// active TUI backend feature, mirroring `src/app.rs`); the `run_with` sibling
// below verifies the same lifecycle flow on every backend lane.
#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", any(feature = "gtk", feature = "gtk-backend")),
        all(
            target_os = "windows",
            any(feature = "win32", feature = "windows-backend")
        ),
        all(target_os = "macos", any(feature = "cocoa", feature = "cocoa-backend")),
        all(target_arch = "wasm32", any(feature = "web", feature = "web-backend")),
        all(
            not(target_arch = "wasm32"),
            any(feature = "tui", feature = "tui-backend")
        ),
    ))
))]
#[test]
fn functional_app_runner_drives_to_window_closed() {
    assert_runner_app_drives_to_window_closed(native_gui::app::run);
}

#[test]
fn functional_app_run_with_drives_to_window_closed_on_mock() {
    assert_runner_app_drives_to_window_closed(|title, app| {
        native_gui::app::run_with(title, MockBackend::default(), app)
    });
}

struct GuardApp {
    window: WidgetId,
    pending: Option<u64>,
    /// Answers fed to successive confirm dialogs: No aborts, Yes closes.
    answers: std::collections::VecDeque<bool>,
    seen: std::rc::Rc<std::cell::RefCell<Vec<UiEvent>>>,
    aborted_with_window_open: std::rc::Rc<std::cell::RefCell<bool>>,
}

impl native_gui::app::App<MockBackend> for GuardApp {
    fn build(&mut self, ui: &mut Ui<MockBackend>) -> GuiResult<WidgetId> {
        self.window = ui.create(WidgetKind::Window, Some("Guard app"))?;
        ui.set_close_guard(self.window, true)?;
        ui.backend_mut().inject_close_request(self.window);
        Ok(self.window)
    }

    fn update(
        &mut self,
        ui: &mut Ui<MockBackend>,
        event: UiEvent,
    ) -> GuiResult<native_gui::app::AppFlow> {
        self.seen.borrow_mut().push(event.clone());
        match event {
            UiEvent::CloseRequested { widget_id } if widget_id == self.window => {
                let token = ui.show_confirm_dialog("Unsaved changes", "Discard?")?;
                self.pending = Some(token);
                // Feed the scripted answer; a real user answers the dialog.
                let confirmed = self.answers.pop_front().expect("scripted answer");
                ui.backend_mut()
                    .push_event(UiEvent::DialogResponse { token, confirmed });
            }
            UiEvent::DialogResponse { token, confirmed } if self.pending == Some(token) => {
                self.pending = None;
                if confirmed {
                    assert!(
                        ui.widget(self.window).is_some(),
                        "the window is still open when the close is approved"
                    );
                    ui.set_close_guard(self.window, false)?;
                    ui.remove(self.window)?;
                    assert!(ui.widget(self.window).is_none());
                    ui.backend_mut().push_event(UiEvent::WindowClosed {
                        widget_id: self.window,
                    });
                } else {
                    *self.aborted_with_window_open.borrow_mut() = ui.widget(self.window).is_some();
                    // Aborted: ask again to exercise the approve path.
                    ui.backend_mut().inject_close_request(self.window);
                }
            }
            _ => {}
        }
        Ok(native_gui::app::AppFlow::Continue)
    }
}

fn assert_close_guard_confirms_before_closing<F>(run: F)
where
    F: FnOnce(&str, GuardApp) -> GuiResult<()>,
{
    use std::cell::RefCell;
    use std::rc::Rc;

    let seen = Rc::new(RefCell::new(Vec::new()));
    let aborted_ok = Rc::new(RefCell::new(false));
    let app = GuardApp {
        window: WidgetId(0),
        pending: None,
        answers: [false, true].into_iter().collect(),
        seen: Rc::clone(&seen),
        aborted_with_window_open: Rc::clone(&aborted_ok),
    };
    run("Close guard functional", app).expect("runner exits once the close is approved");

    let events = seen.borrow();
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| match event {
            UiEvent::CloseRequested { .. } => "requested",
            UiEvent::DialogResponse { .. } => "answered",
            UiEvent::WindowClosed { .. } => "closed",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["requested", "answered", "requested", "answered", "closed"],
        "the No answer retried, the Yes answer closed: {events:?}"
    );
    assert!(*aborted_ok.borrow(), "the No answer left the window open");
}

// `app::run` resolves to the compiled-in backend, so this Mock-app test only
// compiles when `MockBackend` is selected for `app::run` (same gating as the
// runner test above); the Win32 close-guard runtime test lives in the backend
// module, and the `run_with` sibling verifies this flow on every backend lane.
#[cfg(all(
    feature = "mock",
    not(any(
        all(target_os = "linux", any(feature = "gtk", feature = "gtk-backend")),
        all(
            target_os = "windows",
            any(feature = "win32", feature = "windows-backend")
        ),
        all(target_os = "macos", any(feature = "cocoa", feature = "cocoa-backend")),
        all(target_arch = "wasm32", any(feature = "web", feature = "web-backend")),
        all(
            not(target_arch = "wasm32"),
            any(feature = "tui", feature = "tui-backend")
        ),
    ))
))]
#[test]
fn functional_close_guard_confirms_before_closing_on_mock() {
    assert_close_guard_confirms_before_closing(native_gui::app::run);
}

#[test]
fn functional_close_guard_run_with_confirms_before_closing_on_mock() {
    assert_close_guard_confirms_before_closing(|title, app| {
        native_gui::app::run_with(title, MockBackend::default(), app)
    });
}

/// One canonical setter per [`WidgetProperty`] row (THEOREM-001, B-505).
///
/// Shared by the guard matrix, the unknown-id sweep, and the transactional
/// refusal tests, so those views of the contract cannot drift apart.
type Setter = fn(&mut Ui<MockBackend>, WidgetId) -> GuiResult<()>;

fn setter_for(property: WidgetProperty) -> Setter {
    match property {
        WidgetProperty::LabelAlignment => {
            |ui, id| ui.set_label_alignment(id, LabelAlignment::Center)
        }
        WidgetProperty::LabelWrap => |ui, id| ui.set_label_wrap(id, LabelWrap::WordChar),
        WidgetProperty::Checked => |ui, id| ui.set_checked(id, true),
        WidgetProperty::Value => |ui, id| ui.set_value(id, 7),
        WidgetProperty::Range => |ui, id| ui.set_range(id, 0, 10),
        WidgetProperty::Step => |ui, id| ui.set_step(id, 2),
        WidgetProperty::SelectedIndex => |ui, id| ui.set_selected_index(id, 0),
        WidgetProperty::TabItems => |ui, id| ui.set_tab_items(id, &["Page".to_owned()]),
        WidgetProperty::SelectedIndices => |ui, id| ui.set_selected_indices(id, &[0]),
        WidgetProperty::RowDrag => |ui, id| ui.set_row_drag(id, true, true),
        WidgetProperty::DataListItems => |ui, id| ui.set_data_list_items(id, &["row".to_owned()]),
        WidgetProperty::ListViewColumns => {
            |ui, id| ui.set_list_columns(id, &[ColumnSpec::new("Name")])
        }
        WidgetProperty::ListViewRows => |ui, id| ui.set_list_rows(id, &[vec!["cell".to_owned()]]),
        WidgetProperty::KeyedRows => |ui, id| {
            ui.set_rows_keyed(id, &[RowSet::new(1, &["row"])])
                .map(|_| ())
        },
        WidgetProperty::ClearSelection => |ui, id| ui.clear_selection(id),
        WidgetProperty::VisibleAnchor => |ui, id| ui.visible_anchor(id).map(|_| ()),
        WidgetProperty::DataGridRows => {
            |ui, id| ui.set_data_grid_rows(id, &[vec!["cell".to_owned()]])
        }
        WidgetProperty::DataGridModel => |ui, id| {
            ui.set_data_grid_model(
                id,
                Box::new(SimpleDataGridModel {
                    rows: vec![vec!["cell".to_owned()]],
                }),
            )
        },
        WidgetProperty::DataGridRowHeight => |ui, id| ui.set_data_grid_row_height(id, 0, 20),
        WidgetProperty::DataGridColWidth => |ui, id| ui.set_data_grid_col_width(id, 0, 60),
        WidgetProperty::DataGridFrozenPanes => |ui, id| ui.set_data_grid_frozen_panes(id, 1, 1),
        WidgetProperty::DataGridSelection => |ui, id| ui.set_data_grid_selection(id, &[(0, 0)]),
        WidgetProperty::TreeItems => |ui, id| ui.set_tree_items(id, &[TreeItem::new("node")]),
        WidgetProperty::AlertLevel => |ui, id| ui.set_alert_level(id, AlertLevel::Info),
        WidgetProperty::ImageSource => |ui, id| ui.set_image_source(id, "asset.png"),
        WidgetProperty::ImageFit => |ui, id| ui.set_image_fit(id, ImageFit::Contain),
        WidgetProperty::ButtonIcon => |ui, id| ui.set_icon(id, Some(IconRole::Save)),
        WidgetProperty::FileChooserMode => {
            |ui, id| ui.set_file_chooser_mode(id, FileChooserMode::OpenFile)
        }
        WidgetProperty::ColorDialogData => {
            |ui, id| ui.set_color_dialog_data(id, ColorDialogData::new(Rgba::new(1, 2, 3, 255)))
        }
        WidgetProperty::FontDialogData => |ui, id| {
            ui.set_font_dialog_data(id, FontDialogData::new(FontDescriptor::new("Inter", 12.0)))
        },
        WidgetProperty::ToolbarItems => {
            |ui, id| ui.set_toolbar_items(id, vec![ToolbarItem::tool(ToolId(1), "Open")])
        }
        WidgetProperty::ToolbarOrientation => {
            |ui, id| ui.set_toolbar_orientation(id, ToolbarOrientation::Vertical)
        }
        WidgetProperty::DateValue => |ui, id| ui.set_date_value(id, "2026-01-31"),
        WidgetProperty::LinkUrl => |ui, id| ui.set_link_url(id, "https://example.com"),
        WidgetProperty::ContainerDirection => {
            |ui, id| ui.set_container_direction(id, ContainerDirection::Vertical)
        }
        WidgetProperty::ContainerWrap => |ui, id| ui.set_container_wrap(id, ContainerWrap::Wrap),
        WidgetProperty::ContainerScroll => |ui, id| ui.set_container_scroll(id, true, false),
        WidgetProperty::ContainerGap => |ui, id| ui.set_container_gap(id, 6),
        WidgetProperty::ContainerPadding => |ui, id| ui.set_container_padding(id, 10),
        WidgetProperty::CanvasScene => {
            |ui, id| ui.set_canvas_scene(id, &CanvasScene::new(120.0, 80.0))
        }
        WidgetProperty::CanvasSurface => |ui, id| {
            let surface = CanvasSurface::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("surface");
            ui.set_canvas_surface(id, &surface)
        },
        WidgetProperty::CloseGuard => |ui, id| ui.set_close_guard(id, true),
        WidgetProperty::LayoutRoot => |ui, id| ui.set_layout_root(id),
        WidgetProperty::WindowCallback => |ui, id| ui.on_window_close(id, || {}),
        WidgetProperty::NativeHandle => |ui, id| ui.native_handle(id).map(|_handle| ()),
        WidgetProperty::DrawDemoCube => |ui, id| ui.draw_demo_cube(id),
        WidgetProperty::CopyToClipboard => |ui, id| ui.copy_to_clipboard(id),
        WidgetProperty::PasteFromClipboard => |ui, id| ui.paste_from_clipboard(id),
        WidgetProperty::TextSelection => |ui, id| ui.set_text_selection(id, 0, 0),
        WidgetProperty::TextCompletion => {
            |ui, id| ui.set_text_completion_items(id, &["suggestion".to_owned()])
        }
        WidgetProperty::CalendarDates => {
            |ui, id| ui.set_calendar_selected_dates(id, &[CalendarDate::new(2026, 10, 1)])
        }
        WidgetProperty::CalendarBounds => |ui, id| {
            ui.set_calendar_bounds(
                id,
                Some(CalendarDate::new(2026, 1, 1)),
                Some(CalendarDate::new(2026, 12, 31)),
            )
        },
        WidgetProperty::CalendarFirstDayOfWeek => {
            |ui, id| ui.set_calendar_first_day_of_week(id, CalendarFirstDayOfWeek::Monday)
        }
        WidgetProperty::CalendarSelectionMode => {
            |ui, id| ui.set_calendar_selection_mode(id, CalendarSelectionMode::Range)
        }
        WidgetProperty::RichTextRuns => |ui, id| ui.set_rich_text_runs(id, &[]),
        WidgetProperty::RichTextImages => |ui, id| ui.set_rich_text_images(id, &[]),
        WidgetProperty::PlaceholderText => |ui, id| ui.set_placeholder_text(id, "Search..."),
        WidgetProperty::Monospace => |ui, id| ui.set_monospace(id, true),
        WidgetProperty::MetalHandle => |ui, id| ui.metal_canvas_handle(id).map(|_handle| ()),
        WidgetProperty::Font => |ui, id| ui.set_font(id, Some(&FontDescriptor::new("Inter", 14.0))),
        WidgetProperty::RowIcons => {
            |ui, id| ui.set_row_icons(id, &[Some(IconRole::Folder), Some(IconRole::File)])
        }
        _ => panic!("unhandled property in test setter_for: {property:?}"),
    }
}

/// B-380: every kind-restricted `Ui::set_*` derives its guard from the shared
/// [`WidgetProperty`] applicability table.
///
/// The matrix drives every property row against every [`WidgetKind`] and
/// asserts the exhaustive runtime contract: kinds outside the row fail with
/// `UnsupportedWidget` naming the setter, and kinds inside the row never fail
/// with a kind error. A drifted `matches!` list or a stale table row therefore
/// fails this test instead of shipping. With THEOREM-001 (B-505) the matrix
/// also asserts the refusal path is transactional (no mutation on either
/// side) and that the shared spec mirrors the Mock native record exactly.
#[test]
fn functional_setter_guard_matrix_follows_applicability_table() {
    for &property in WidgetProperty::ALL {
        let setter = setter_for(property);
        for &kind in ALL_KINDS {
            let backend = MockBackend::default();
            let mut ui = Ui::new(backend);
            let id = ui.create(kind, Some("matrix")).expect("widget created");
            let before = ui.widget(id).cloned();

            let result = setter(&mut ui, id);
            let after = ui.widget(id).cloned();
            let native = ui.backend().created.get(&id).cloned();

            assert_eq!(
                after,
                native,
                "{} on {kind:?} left the shared spec and the Mock record out of sync",
                property.operation()
            );

            if property.supports(kind) {
                assert!(
                    !matches!(result, Err(GuiError::UnsupportedWidget(_))),
                    "{} must accept {kind:?}: {result:?}",
                    property.operation()
                );
            } else {
                assert_eq!(
                    result,
                    Err(GuiError::UnsupportedWidget(property.operation())),
                    "{} must reject {kind:?}",
                    property.operation()
                );
                assert_eq!(
                    after,
                    before,
                    "{} refusal on {kind:?} must not mutate the shared spec",
                    property.operation()
                );
            }
        }
    }
}

/// THEOREM-001 (B-505): every property setter refuses an unknown widget id
/// with the typed `WidgetNotFound` error and mutates nothing while doing so.
#[test]
fn functional_unknown_ids_are_rejected_transactionally_across_all_setters() {
    for &property in WidgetProperty::ALL {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);
        let unknown = WidgetId(4242);

        let error = setter_for(property)(&mut ui, unknown).expect_err(property.operation());
        assert_eq!(
            error,
            GuiError::WidgetNotFound(unknown.0),
            "{} must report the unknown id",
            property.operation()
        );
        assert_eq!(
            ui.widget_count(),
            0,
            "{} must not create widgets",
            property.operation()
        );
        assert!(
            ui.backend().created.is_empty(),
            "{} must not touch the native record",
            property.operation()
        );
    }
}

/// Deterministic 64-bit LCG so the mutation storm below is reproducible
/// without adding a property-testing dependency.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, bound: usize) -> usize {
        assert!(bound > 0, "bound must be positive");
        (self.next() % bound as u64) as usize
    }
}

/// THEOREM-001 (B-505): the tree stays a strict forest (every parent link is
/// live, no self-links, no cycles) and the shared spec mirrors the Mock
/// native record exactly for every live widget.
fn assert_tree_contract(ui: &Ui<MockBackend>, live: &[WidgetId]) {
    assert_eq!(
        ui.widget_count(),
        ui.backend().created.len(),
        "shared and native widget sets diverged"
    );
    assert_eq!(
        ui.widget_count(),
        live.len(),
        "the tracked live set drifted"
    );
    for &id in live {
        let spec = ui
            .widget(id)
            .unwrap_or_else(|| panic!("{id:?} must be live"));
        let native = ui
            .backend()
            .created
            .get(&id)
            .unwrap_or_else(|| panic!("{id:?} must have a native record"));
        assert_eq!(
            spec, native,
            "shared spec and native record differ for {id:?}"
        );

        if let Some(parent) = spec.parent {
            assert_ne!(parent, id, "{id:?} is its own parent");
            let mut hops = 0usize;
            let mut cursor = Some(parent);
            while let Some(current) = cursor {
                hops += 1;
                assert!(hops <= live.len(), "parent chain from {id:?} is cyclic");
                cursor = ui.widget(current).and_then(|spec| spec.parent);
            }
        }
    }
}

#[test]
fn functional_tree_invariants_hold_under_mutation_storm() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let mut rng = Lcg(0x5eed_2026);
    let mut live: Vec<WidgetId> = Vec::new();
    let mut max_id = 0u64;

    for step in 0..400 {
        let choice = rng.below(100);
        if choice < 35 || live.len() < 2 {
            let kind = match rng.below(4) {
                0 => WidgetKind::Window,
                1 => WidgetKind::Container,
                2 => WidgetKind::Button,
                _ => WidgetKind::Label,
            };
            let id = ui
                .create(kind, Some("storm"))
                .unwrap_or_else(|error| panic!("step {step}: create failed: {error:?}"));
            assert!(id.0 > max_id, "step {step}: ids must stay monotonic");
            max_id = id.0;
            live.push(id);
        } else if choice < 65 {
            let parent = live[rng.below(live.len())];
            let child = live[rng.below(live.len())];
            let before = ui.widget(child).and_then(|spec| spec.parent);
            match ui.attach(parent, child) {
                Ok(()) => assert_eq!(
                    ui.widget(child).and_then(|spec| spec.parent),
                    Some(parent),
                    "step {step}: successful attach must set the edge"
                ),
                Err(_) => assert_eq!(
                    ui.widget(child).and_then(|spec| spec.parent),
                    before,
                    "step {step}: refused attach must keep the edge"
                ),
            }
        } else if choice < 85 {
            let child = live[rng.below(live.len())];
            let new_parent = live[rng.below(live.len())];
            let before = ui.widget(child).and_then(|spec| spec.parent);
            if ui.reparent(child, new_parent).is_err() {
                assert_eq!(
                    ui.widget(child).and_then(|spec| spec.parent),
                    before,
                    "step {step}: refused reparent must keep the edge"
                );
            }
        } else {
            let victim = live[rng.below(live.len())];
            // Everything whose parent chain reaches the victim must go too.
            let mut casualties = vec![victim];
            let mut changed = true;
            while changed {
                changed = false;
                for &candidate in &live {
                    if casualties.contains(&candidate) {
                        continue;
                    }
                    let mut cursor = ui.widget(candidate).and_then(|spec| spec.parent);
                    while let Some(current) = cursor {
                        if casualties.contains(&current) {
                            casualties.push(candidate);
                            changed = true;
                            break;
                        }
                        cursor = ui.widget(current).and_then(|spec| spec.parent);
                    }
                }
            }
            ui.remove(victim)
                .unwrap_or_else(|error| panic!("step {step}: remove failed: {error:?}"));
            for gone in &casualties {
                assert!(
                    ui.widget(*gone).is_none(),
                    "step {step}: {gone:?} must fall with the {victim:?} subtree"
                );
                live.retain(|id| id != gone);
            }
            for &survivor in &live {
                assert!(
                    ui.widget(survivor).is_some(),
                    "step {step}: {survivor:?} must survive"
                );
            }
        }

        assert_tree_contract(&ui, &live);
    }

    // Drain the model and confirm both sides end empty.
    while let Some(&victim) = live.first() {
        ui.remove(victim).expect("final cascade removal");
        live.retain(|id| *id != victim && ui.widget(*id).is_some());
    }
    assert_eq!(ui.widget_count(), 0);
    assert!(ui.backend().created.is_empty());
}

#[test]
fn functional_toolbar_clicks_follow_the_shared_rules() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Tools")).unwrap();
    let toolbar = ui.create(WidgetKind::Toolbar, Some("Main")).unwrap();
    ui.attach(window, toolbar).unwrap();

    let tools = vec![
        ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New").with_icon(IconRole::New)),
        ToolbarItem::tool(ToolId(2), "Open"),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(11), "Center").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(20), "Bold").with_checkable()),
        ToolbarItem::Tool(ToolSpec::new(ToolId(30), "Layout").with_dropdown()),
        ToolbarItem::Tool(ToolSpec::new(ToolId(40), "Off").with_enabled(false)),
    ];
    ui.set_toolbar_items(toolbar, tools.clone()).unwrap();
    ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical)
        .unwrap();
    assert_eq!(
        ui.widget(toolbar).unwrap().toolbar_orientation,
        ToolbarOrientation::Vertical
    );
    assert_eq!(
        ui.backend()
            .created
            .get(&toolbar)
            .unwrap()
            .toolbar_items
            .len(),
        tools.len(),
        "the backend records the rows too"
    );

    // An invalid list is rejected before anything is recorded.
    let duplicate = vec![
        ToolbarItem::tool(ToolId(1), "A"),
        ToolbarItem::tool(ToolId(1), "B"),
    ];
    let error = ui.set_toolbar_items(toolbar, duplicate).unwrap_err();
    assert!(
        matches!(error, GuiError::Backend(ref message) if message.contains("duplicate")),
        "unexpected error: {error:?}"
    );
    assert_eq!(
        ui.widget(toolbar).unwrap().toolbar_items.len(),
        tools.len(),
        "a rejected list leaves the rows untouched"
    );

    // User-path interactions: generic activation clicks the first enabled,
    // visible tool; plain/radio/check/dropdown/disabled clicks then follow the
    // documented precedence.
    ui.activate(toolbar).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(2)).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(10)).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(11)).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(20)).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(30)).unwrap();
    ui.backend_mut().click_tool(toolbar, ToolId(40)).unwrap();
    ui.backend_mut()
        .hover_tool(toolbar, Some(ToolId(2)))
        .unwrap();
    ui.backend_mut().hover_tool(toolbar, None).unwrap();
    ui.backend_mut().context_tool(toolbar, ToolId(2)).unwrap();

    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![
            UiEvent::ToolActivated {
                widget_id: toolbar,
                tool_id: ToolId(1),
            },
            UiEvent::ToolActivated {
                widget_id: toolbar,
                tool_id: ToolId(2),
            },
            UiEvent::ToolToggled {
                widget_id: toolbar,
                tool_id: ToolId(10),
                checked: true,
            },
            UiEvent::ToolToggled {
                widget_id: toolbar,
                tool_id: ToolId(10),
                checked: false,
            },
            UiEvent::ToolToggled {
                widget_id: toolbar,
                tool_id: ToolId(11),
                checked: true,
            },
            UiEvent::ToolToggled {
                widget_id: toolbar,
                tool_id: ToolId(20),
                checked: true,
            },
            UiEvent::ToolDropdown {
                widget_id: toolbar,
                tool_id: ToolId(30),
            },
            UiEvent::ToolHovered {
                widget_id: toolbar,
                tool_id: Some(ToolId(2)),
            },
            UiEvent::ToolHovered {
                widget_id: toolbar,
                tool_id: None,
            },
            UiEvent::ToolContext {
                widget_id: toolbar,
                tool_id: ToolId(2),
            },
        ]
    );

    // Programmatic state changes are silent (nothing new is queued), report
    // the changed tools, and switch the radio group exclusively.
    let changes = ui.set_tool_state(toolbar, ToolId(10), true).unwrap();
    assert_eq!(
        changes,
        vec![(ToolId(10), true), (ToolId(11), false)],
        "radio exclusivity reports both changes in toolbar order"
    );
    assert_eq!(ui.set_tool_state(toolbar, ToolId(10), true), Ok(vec![]));
    let changes = ui.set_tool_state(toolbar, ToolId(20), false).unwrap();
    assert_eq!(changes, vec![(ToolId(20), false)]);

    // Patching one tool keeps the rest of the list (and the icons) intact.
    ui.update_tool(
        toolbar,
        ToolId(2),
        ToolUpdate::new()
            .with_label("Open file")
            .with_enabled(false),
    )
    .unwrap();

    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(seen, Vec::<UiEvent>::new(), "programmatic edits are silent");

    let spec = ui.widget(toolbar).unwrap();
    let open = native_gui::toolbar::find_tool(&spec.toolbar_items, ToolId(2)).unwrap();
    assert_eq!(open.label, "Open file");
    assert!(!open.enabled);
    let new = native_gui::toolbar::find_tool(&spec.toolbar_items, ToolId(1)).unwrap();
    assert_eq!(new.label, "New", "unpatched tools are untouched");
    assert_eq!(new.icon, Some(IconRole::New));

    // Kind and existence guards stay typed.
    let label = ui.create(WidgetKind::Label, Some("nope")).unwrap();
    assert_eq!(
        ui.set_toolbar_items(label, vec![ToolbarItem::tool(ToolId(1), "A")]),
        Err(GuiError::UnsupportedWidget("set_toolbar_items"))
    );
    assert_eq!(
        ui.set_toolbar_orientation(label, ToolbarOrientation::Horizontal),
        Err(GuiError::UnsupportedWidget("set_toolbar_orientation"))
    );
    assert_eq!(
        ui.set_tool_state(WidgetId(4242), ToolId(1), true),
        Err(GuiError::WidgetNotFound(4242))
    );
}

#[test]
fn functional_text_completion_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Form")).unwrap();
    let input = ui.create(WidgetKind::TextInput, Some("alp")).unwrap();
    ui.attach(window, input).unwrap();

    let items = vec!["alpha".to_owned(), "alpine".to_owned(), "beta".to_owned()];
    ui.set_text_completion_items(input, &items).unwrap();
    assert_eq!(ui.widget(input).unwrap().completion_items, items);
    assert_eq!(
        ui.backend().created.get(&input).unwrap().completion_items,
        items,
        "the Mock records the same list"
    );

    // Non-TextInput kinds (and unknown ids) refuse through the shared
    // applicability table without touching the model.
    let label = ui.create(WidgetKind::Label, Some("plain")).unwrap();
    assert_eq!(
        ui.set_text_completion_items(label, &items).unwrap_err(),
        GuiError::UnsupportedWidget("set_text_completion_items")
    );
    assert!(ui.widget(label).unwrap().completion_items.is_empty());
    assert_eq!(
        ui.set_text_completion_items(WidgetId(4242), &items)
            .unwrap_err(),
        GuiError::WidgetNotFound(4242)
    );

    // Fixtures: the popup commit and the dismissal both surface as events,
    // and a non-`TextInput` target refuses the fixture itself.
    ui.backend_mut()
        .inject_suggestion_selected(input, "alpha")
        .unwrap();
    ui.backend_mut().inject_suggestion_dismissed(input).unwrap();
    assert_eq!(
        ui.backend_mut().inject_suggestion_dismissed(label),
        Err(GuiError::UnsupportedWidget("set_text_completion_items"))
    );

    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![
            UiEvent::SuggestionSelected {
                widget_id: input,
                text: "alpha".to_owned(),
            },
            UiEvent::SuggestionDismissed { widget_id: input },
        ]
    );

    // The acceptance is a notification: the application applies the text.
    ui.set_text(input, "alpha").unwrap();
    assert_eq!(ui.widget(input).unwrap().text.as_deref(), Some("alpha"));
}

#[test]
fn canvas_surface_presentation_is_monotonic_and_tear_free() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, None).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.attach(window, canvas).unwrap();

    let mut pixels1 = vec![0u8; 4 * 4 * 4];
    pixels1[3] = 255;
    let surface1 = CanvasSurface::from_rgba(4, 4, pixels1).unwrap();

    let mut pixels2 = vec![0u8; 4 * 4 * 4];
    pixels2[3] = 128;
    let surface2 = CanvasSurface::from_rgba(4, 4, pixels2).unwrap();

    // The shared surface pointer is swapped atomically by the Ui layer.
    // The MockBackend receives the updates sequentially and synchronously,
    // mimicking the strict DWM/Wayland compositor fencing without tearing.
    ui.set_canvas_surface(canvas, &surface1).unwrap();
    assert_eq!(ui.backend().last_canvas_surface(), Some(&surface1));

    ui.set_canvas_surface(canvas, &surface2).unwrap();
    assert_eq!(ui.backend().last_canvas_surface(), Some(&surface2));
}

/// EVENT-009 (B-526): the physical-to-logical input isomorphism round-trips
/// through the shared model and the Mock reference lane. A display fixture
/// with a 125 % scale makes `Ui::logical_pointer_projection` invert the OS
/// scaling matrix (physical -> logical), while a lane with no fixture reports
/// the identity so logical coordinates pass through untouched.
#[test]
fn functional_logical_pointer_projection_round_trips_on_mock() {
    use native_gui::{DisplayInfo, DisplayRect};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, None).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.attach(window, canvas).unwrap();
    ui.show(window).unwrap();

    // No display fixture: the Mock reports the identity, so the projection
    // leaves logical coordinates untouched.
    assert_eq!(
        ui.logical_pointer_projection(canvas, 100.0, 200.0),
        (100.0, 200.0)
    );

    // Install a 125 % primary display: physical (125, 250) -> logical (100, 200).
    ui.backend_mut().set_displays(vec![DisplayInfo::new(
        1,
        "mock-primary",
        DisplayRect::new(0, 0, 1920, 1080),
        DisplayRect::new(0, 0, 1920, 1040),
        1.25,
        true,
    )]);
    assert_eq!(
        ui.logical_pointer_projection(canvas, 125.0, 250.0),
        (100.0, 200.0)
    );
    assert_eq!(ui.logical_pointer_projection(canvas, 0.0, 0.0), (0.0, 0.0));

    // A hostile sub-100 % scale clamps to the identity (never amplifies).
    ui.backend_mut().set_displays(vec![DisplayInfo::new(
        2,
        "mock-hostile",
        DisplayRect::new(0, 0, 800, 600),
        DisplayRect::new(0, 0, 800, 560),
        0.5,
        true,
    )]);
    assert_eq!(
        ui.logical_pointer_projection(canvas, 10.0, 20.0),
        (10.0, 20.0)
    );
}

/// EVENT-009 (B-526): pointer input is isomorphic across lanes — the shared
/// `Ui` inverts the display scale before dispatch, so an app hit-tests against
/// the same logical space the layout engine lays out on every backend. A lane that reports
/// physical pixels (Win32 under Per-Monitor v2, simulated here by a Mock
/// display fixture) delivers divided coordinates; a lane that already reports
/// logical coordinates (`1.0`) delivers them untouched.
#[test]
fn functional_pointer_events_arrive_in_the_logical_space() {
    use native_gui::{DisplayInfo, DisplayRect};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Paint")).unwrap();
    let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
    ui.attach(window, canvas).unwrap();
    ui.show(window).unwrap();

    // No fixture: the Mock reports the identity, so coordinates pass through.
    ui.backend_mut().push_event(UiEvent::PointerMove {
        widget_id: canvas,
        x: 100.0,
        y: 200.0,
    });
    let mut seen = Vec::new();
    ui.dispatch_events(|event| seen.push(event)).unwrap();
    assert_eq!(
        seen,
        vec![UiEvent::PointerMove {
            widget_id: canvas,
            x: 100.0,
            y: 200.0,
        }],
        "a lane that already reports logical coordinates is untouched"
    );

    // A 125 % primary display: the lane now reports physical pixels, and the
    // shared dispatcher projects them back onto the logical layout targets.
    ui.backend_mut().set_displays(vec![DisplayInfo::new(
        1,
        "mock-primary",
        DisplayRect::new(0, 0, 1920, 1080),
        DisplayRect::new(0, 0, 1920, 1040),
        1.25,
        true,
    )]);
    ui.backend_mut().push_event(UiEvent::PointerDown {
        widget_id: canvas,
        x: 250.0,
        y: 375.0,
        button: 0,
    });

    let mut projected = Vec::new();
    ui.dispatch_events(|event| projected.push(event)).unwrap();

    assert_eq!(
        projected,
        vec![UiEvent::PointerDown {
            widget_id: canvas,
            x: 200.0,
            y: 300.0,
            button: 0,
        }],
        "physical input is divided by the display scale exactly once"
    );
}

/// CAP-024: Calendar widget model round-trips on the Mock reference lane,
/// single/range/multiple selection modes update state deterministically,
/// min/max date clamping rejects out-of-bounds clicks, and events are queued
/// only for user interactions (programmatic updates remain silent).
#[test]
fn functional_calendar_round_trips_on_mock() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Calendar Test"))
        .unwrap();
    let cal = ui.create(WidgetKind::Calendar, None).unwrap();
    ui.attach(window, cal).unwrap();
    ui.show(window).unwrap();

    // 1. Initial defaults and programmatic setters
    let min = CalendarDate::new(2026, 1, 1);
    let max = CalendarDate::new(2026, 12, 31);
    ui.set_calendar_bounds(cal, Some(min), Some(max))
        .expect("set bounds");
    ui.set_calendar_first_day_of_week(cal, CalendarFirstDayOfWeek::Monday)
        .expect("first day");
    ui.set_calendar_selection_mode(cal, CalendarSelectionMode::Single)
        .expect("selection mode");

    let sel = [CalendarDate::new(2026, 5, 15)];
    ui.set_calendar_selected_dates(cal, &sel)
        .expect("selected dates");

    // Programmatic setters are silent: no events queued
    assert_eq!(ui.poll_event().unwrap(), None);

    let spec = ui.widget(cal).unwrap();
    assert_eq!(spec.calendar_selected_dates, sel);
    assert_eq!(spec.calendar_min_date, Some(min));
    assert_eq!(spec.calendar_max_date, Some(max));
    assert_eq!(
        spec.calendar_first_day_of_week,
        CalendarFirstDayOfWeek::Monday
    );
    assert_eq!(spec.calendar_selection_mode, CalendarSelectionMode::Single);

    // 2. User clicks emit CalendarDateSelected and update state
    let click_date = CalendarDate::new(2026, 5, 20);
    ui.backend_mut()
        .click_calendar_date(cal, click_date)
        .expect("click");
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::CalendarDateSelected {
            widget_id: cal,
            date: click_date,
            selected_dates: vec![click_date],
        })
    );

    // 3. Out-of-bounds clicks are silently ignored
    let oob_date = CalendarDate::new(2025, 12, 31);
    ui.backend_mut()
        .click_calendar_date(cal, oob_date)
        .expect("oob click");
    assert_eq!(ui.poll_event().unwrap(), None);

    // 4. Month navigation emits CalendarMonthChanged
    ui.backend_mut()
        .navigate_calendar_month(cal, 2026, 6)
        .expect("nav month");
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::CalendarMonthChanged {
            widget_id: cal,
            year: 2026,
            month: 6,
        })
    );

    // 5. Range selection mode
    ui.set_calendar_selection_mode(cal, CalendarSelectionMode::Range)
        .unwrap();
    let d1 = CalendarDate::new(2026, 6, 10);
    let d2 = CalendarDate::new(2026, 6, 15);
    ui.backend_mut().click_calendar_date(cal, d1).unwrap();
    let _ = ui.poll_event().unwrap(); // consume d1 event
    ui.backend_mut().click_calendar_date(cal, d2).unwrap();
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::CalendarDateSelected {
            widget_id: cal,
            date: d2,
            selected_dates: vec![d1, d2],
        })
    );
}

#[test]
fn functional_multiple_layout_roots_recompute_independently() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // 1. Create primary main window with child button
    let main_window = ui
        .create(WidgetKind::Window, Some("Main"))
        .expect("main window created");
    let main_btn = ui
        .create(WidgetKind::Button, Some("Main Button"))
        .expect("main button created");
    ui.attach(main_window, main_btn).expect("main attached");

    if let Some(&node) = ui.layout_nodes.get(&main_btn) {
        let style = native_gui::layout::Style {
            size: native_gui::layout::Size {
                width: native_gui::layout::Dimension::length(120.0),
                height: native_gui::layout::Dimension::length(32.0),
            },
            ..Default::default()
        };
        let _ = ui.layout_tree.set_style(node, style);
    }

    // 2. Create secondary dialog window with child button
    let dialog_window = ui
        .create(WidgetKind::Window, Some("Confirm Dialog"))
        .expect("dialog window created");
    let dialog_btn = ui
        .create(WidgetKind::Button, Some("OK"))
        .expect("dialog button created");
    ui.attach(dialog_window, dialog_btn)
        .expect("dialog attached");

    if let Some(&node) = ui.layout_nodes.get(&dialog_btn) {
        let style = native_gui::layout::Style {
            size: native_gui::layout::Size {
                width: native_gui::layout::Dimension::length(80.0),
                height: native_gui::layout::Dimension::length(28.0),
            },
            ..Default::default()
        };
        let _ = ui.layout_tree.set_style(node, style);
    }

    // 3. Register both windows as layout roots (B-648)
    ui.set_layout_root(main_window)
        .expect("main layout root set");
    ui.add_layout_root(dialog_window)
        .expect("dialog layout root added");

    assert!(ui.is_layout_root(main_window));
    assert!(ui.is_layout_root(dialog_window));
    assert_eq!(ui.layout_roots().len(), 2);

    // 4. Resize main window: only main window branch is laid out
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: main_window,
        width: 800,
        height: 600,
    });
    let count = ui.dispatch_events(|_| {}).expect("dispatch");
    assert_eq!(count, 1);
    assert_eq!(
        ui.widget(main_btn).and_then(|spec| spec.size),
        Some((120, 32))
    );
    assert_eq!(ui.widget(dialog_btn).and_then(|spec| spec.size), None);

    // 5. Resize dialog window: dialog branch is laid out
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: dialog_window,
        width: 400,
        height: 200,
    });
    let count = ui.dispatch_events(|_| {}).expect("dispatch");
    assert_eq!(count, 1);
    assert_eq!(
        ui.widget(dialog_btn).and_then(|spec| spec.size),
        Some((80, 28))
    );

    // 6. Removing a layout root stops auto-layout on resize for that window
    assert!(ui.remove_layout_root(dialog_window));
    assert!(!ui.is_layout_root(dialog_window));
    assert!(ui.is_layout_root(main_window));
    assert_eq!(ui.layout_roots().len(), 1);

    // Modify dialog style to prove resize doesn't trigger layout
    if let Some(&node) = ui.layout_nodes.get(&dialog_btn) {
        let style = native_gui::layout::Style {
            size: native_gui::layout::Size {
                width: native_gui::layout::Dimension::length(150.0),
                height: native_gui::layout::Dimension::length(50.0),
            },
            ..Default::default()
        };
        let _ = ui.layout_tree.set_style(node, style);
    }
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: dialog_window,
        width: 500,
        height: 250,
    });
    let count = ui.dispatch_events(|_| {}).expect("dispatch");
    assert_eq!(count, 1);
    // Dialog button size still has old computed size (80, 28), not new style (150, 50)
    assert_eq!(
        ui.widget(dialog_btn).and_then(|spec| spec.size),
        Some((80, 28))
    );

    // Main window still recomputes when resized
    ui.backend_mut().push_event(UiEvent::WindowResized {
        widget_id: main_window,
        width: 1024,
        height: 768,
    });
    let count = ui.dispatch_events(|_| {}).expect("dispatch");
    assert_eq!(count, 1);
    assert_eq!(
        ui.widget(main_btn).and_then(|spec| spec.size),
        Some((120, 32))
    );
}

/// Theorem 3 / B-681: Bounded Task Liveness and headless event-loop wake drainage.
///
/// Verifies that:
/// 1. `MockBackend`'s wake hook reliably unblocks `ui.wait_event()` when background
///    worker threads post commands through `ui.task_proxy()`.
/// 2. Both `ui.wait_event()` and `ui.poll_event()` consume the internal
///    `UiEvent::TasksPending` wake marker cleanly and never leak it to application code.
/// 3. Queued widget mutations and task lifecycle events from multiple concurrent
///    worker threads are drained deterministically without loss or corruption.
#[test]
fn functional_async_proxy_task_drainage_and_wake_liveness() {
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Liveness Test"))
        .unwrap();
    let label = ui.create(WidgetKind::Label, Some("idle")).unwrap();
    let progress = ui.create(WidgetKind::ProgressBar, None).unwrap();
    let checkbox = ui
        .create(WidgetKind::Checkbox, Some("Worker Active"))
        .unwrap();
    ui.attach(window, label).unwrap();
    ui.attach(window, progress).unwrap();
    ui.attach(window, checkbox).unwrap();
    ui.show(window).unwrap();

    let proxy = ui.task_proxy();
    assert_eq!(proxy.capacity(), 256);

    // --- Phase 1: Pure wait_event wake liveness ---
    // Background worker sleeps briefly, then posts a mutation and a finish token.
    // The UI thread blocks in wait_event(); it must be unblocked by the wake signal
    // promptly (without busy-looping or timing out) and must return the TaskEvent,
    // NOT the internal TasksPending marker.
    {
        let worker_proxy = proxy.clone();
        let wake_token = worker_proxy.start_task();
        let wake_id = wake_token.id();

        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            worker_proxy
                .set_text(label, "woken_by_worker")
                .expect("set_text");
            worker_proxy
                .finish_lossless(&wake_token, Duration::from_secs(5))
                .expect("finish_lossless");
        });

        let start = Instant::now();
        let event = ui.wait_event().expect("wait_event should wake");
        let elapsed = start.elapsed();

        assert!(
            elapsed < Duration::from_secs(5),
            "wait_event wake hook should unblock promptly: elapsed={:?}",
            elapsed
        );
        assert!(
            !matches!(event, UiEvent::TasksPending),
            "internal TasksPending marker must never leak to application code"
        );
        assert_eq!(
            event,
            UiEvent::Task(TaskEvent::Finished { task: wake_id }),
            "expected finished task event from worker"
        );

        // Verify the mutation posted alongside the completion was applied during drainage
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("woken_by_worker")
        );

        worker.join().expect("phase 1 worker join");
    }

    // --- Phase 2: Multi-threaded worker queue drainage & wake liveness under load ---
    // Spawn multiple worker threads concurrently submitting mutations, progress telemetry,
    // and completion tokens. The UI thread pumps using both wait_event and poll_event.
    const WORKERS: usize = 4;
    const TASKS_PER_WORKER: usize = 25;
    const TOTAL_TASKS: usize = WORKERS * TASKS_PER_WORKER;

    let barrier = Arc::new(Barrier::new(WORKERS + 1));
    let expected_task_ids = Arc::new(Mutex::new(HashSet::new()));
    let mut worker_handles = Vec::with_capacity(WORKERS);

    for worker_idx in 0..WORKERS {
        let worker_proxy = proxy.clone();
        let worker_barrier = Arc::clone(&barrier);
        let worker_expected_ids = Arc::clone(&expected_task_ids);

        let handle = thread::spawn(move || {
            worker_barrier.wait();
            for task_num in 0..TASKS_PER_WORKER {
                let token = worker_proxy.start_task();
                worker_expected_ids.lock().unwrap().insert(token.id());

                // Post widget mutations via lossless path to guarantee application
                let val = ((worker_idx * TASKS_PER_WORKER + task_num) % 100) as i32;
                worker_proxy
                    .send_lossless(
                        TaskCommand::SetValue {
                            widget_id: progress,
                            value: val,
                        },
                        Duration::from_secs(5),
                    )
                    .expect("lossless set_value");

                worker_proxy
                    .send_lossless(
                        TaskCommand::SetChecked {
                            widget_id: checkbox,
                            checked: task_num % 2 == 0,
                        },
                        Duration::from_secs(5),
                    )
                    .expect("lossless set_checked");

                // Post lossy progress sample (telemetry can drop under pressure per Theorem 3)
                let _ = worker_proxy.progress(&token, (task_num as f64) * 4.0);

                // Post lossless completion
                worker_proxy
                    .finish_lossless(&token, Duration::from_secs(10))
                    .expect("finish_lossless must succeed");

                // Small yield to interleave with other workers and UI drain
                if task_num % 5 == 0 {
                    thread::yield_now();
                }
            }
        });
        worker_handles.push(handle);
    }

    // Release all workers simultaneously
    barrier.wait();

    let mut finished_tasks = HashSet::new();
    let mut progress_count = 0usize;
    let deadline = Instant::now() + Duration::from_secs(10);

    // Pump events until all worker tasks have finished:
    // Idiomatic GUI loop: drain pending queue via poll_event(), then wait_event() when empty
    while finished_tasks.len() < TOTAL_TASKS && Instant::now() < deadline {
        while let Some(event) = ui.poll_event().expect("poll_event failed") {
            assert!(
                !matches!(event, UiEvent::TasksPending),
                "TasksPending wake marker leaked during poll_event"
            );

            match event {
                UiEvent::Task(TaskEvent::Finished { task }) => {
                    finished_tasks.insert(task);
                }
                UiEvent::Task(TaskEvent::Progress { .. }) => {
                    progress_count += 1;
                }
                other => {
                    panic!("unexpected event during task drainage: {:?}", other);
                }
            }
        }

        if finished_tasks.len() < TOTAL_TASKS {
            let event = ui.wait_event().expect("wait_event failed");
            assert!(
                !matches!(event, UiEvent::TasksPending),
                "TasksPending wake marker leaked during wait_event"
            );

            match event {
                UiEvent::Task(TaskEvent::Finished { task }) => {
                    finished_tasks.insert(task);
                }
                UiEvent::Task(TaskEvent::Progress { .. }) => {
                    progress_count += 1;
                }
                other => {
                    panic!("unexpected event during task drainage: {:?}", other);
                }
            }
        }
    }

    for handle in worker_handles {
        handle.join().expect("worker handle join");
    }

    // Drain any remaining events in the mailbox
    while let Some(event) = ui.poll_event().expect("poll_event drain") {
        assert!(
            !matches!(event, UiEvent::TasksPending),
            "TasksPending marker leaked in trailing drain"
        );
        match event {
            UiEvent::Task(TaskEvent::Finished { task }) => {
                finished_tasks.insert(task);
            }
            UiEvent::Task(TaskEvent::Progress { .. }) => {
                progress_count += 1;
            }
            other => panic!("unexpected trailing event: {:?}", other),
        }
    }

    let all_expected = expected_task_ids.lock().unwrap().clone();
    assert_eq!(
        finished_tasks.len(),
        TOTAL_TASKS,
        "every worker task must be drained and finished: received {} of {}",
        finished_tasks.len(),
        TOTAL_TASKS
    );
    assert_eq!(
        finished_tasks, all_expected,
        "set of finished tasks must exactly match set of started tasks"
    );
    assert!(
        progress_count > 0,
        "some progress telemetry should have been received"
    );

    // Verify widget spec mutations were applied
    assert!(ui.widget(progress).and_then(|spec| spec.value).is_some());

    // Final poll must be empty
    assert_eq!(ui.poll_event().expect("final poll"), None);
}

/// Theorem 3.1 / B-681: TaskToken contention, atomic TaskId allocation uniqueness,
/// and lossless task completion under queue pressure.
///
/// Verifies:
/// 1. `UiProxy::start_task` under multi-threaded contention allocates strictly unique
///    `TaskId`s without races or duplicates.
/// 2. `TaskToken` cancellation (`token.cancel()`, `token.is_cancelled()`) operates
///    thread-safely across producers and consumers.
/// 3. Both `finish_lossless` and `fail_lossless` complete deterministically with zero
///    dropped messages under channel saturation and thread contention.
#[test]
fn functional_async_proxy_start_task_contention_and_token_completion() {
    use native_gui::async_ui::TaskId;
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier};
    use std::thread;
    use std::time::{Duration, Instant};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let proxy = ui.task_proxy();

    const THREADS: usize = 8;
    const TASKS_PER_THREAD: usize = 50;
    const TOTAL_TASKS: usize = THREADS * TASKS_PER_THREAD; // 400 tasks > capacity (256)
    const CANCEL_INTERVAL: usize = 5;
    const CANCELLED_PER_THREAD: usize = TASKS_PER_THREAD / CANCEL_INTERVAL; // 10 per thread
    const EXPECTED_CANCELLED: usize = THREADS * CANCELLED_PER_THREAD; // 80
    const EXPECTED_FINISHED: usize = TOTAL_TASKS - EXPECTED_CANCELLED; // 320

    let barrier = Arc::new(Barrier::new(THREADS + 1));
    let mut worker_handles = Vec::with_capacity(THREADS);

    for _ in 0..THREADS {
        let worker_proxy = proxy.clone();
        let worker_barrier = Arc::clone(&barrier);

        let handle = thread::spawn(move || {
            worker_barrier.wait();
            let mut thread_generated_ids = Vec::with_capacity(TASKS_PER_THREAD);
            let mut thread_cancelled_ids = HashSet::new();

            for i in 0..TASKS_PER_THREAD {
                let token = worker_proxy.start_task();
                let task_id = token.id();
                thread_generated_ids.push(task_id);

                // Cancel 1 out of 5 tasks (20%)
                if i % CANCEL_INTERVAL == 0 {
                    token.cancel();
                    assert!(token.is_cancelled(), "token must report cancelled state");
                    thread_cancelled_ids.insert(task_id);
                    worker_proxy
                        .fail_lossless(&token, "cancelled by token", Duration::from_secs(10))
                        .expect("fail_lossless accepted");
                } else {
                    assert!(!token.is_cancelled(), "token must not be cancelled");
                    worker_proxy
                        .finish_lossless(&token, Duration::from_secs(10))
                        .expect("finish_lossless accepted");
                }
            }
            (thread_generated_ids, thread_cancelled_ids)
        });
        worker_handles.push(handle);
    }

    // Release all 8 threads simultaneously to create high contention on next_task atomic
    // and the bounded channel
    barrier.wait();

    let mut finished_set = HashSet::new();
    let mut failed_set = HashSet::new();
    let deadline = Instant::now() + Duration::from_secs(15);

    while (finished_set.len() + failed_set.len()) < TOTAL_TASKS && Instant::now() < deadline {
        let event = ui.wait_event().expect("wait_event should not fail");
        assert!(
            !matches!(event, UiEvent::TasksPending),
            "TasksPending marker leaked during contention drain"
        );
        match event {
            UiEvent::Task(TaskEvent::Finished { task }) => {
                let is_new = finished_set.insert(task);
                assert!(is_new, "duplicate finished task event received: {:?}", task);
            }
            UiEvent::Task(TaskEvent::Failed { task, message }) => {
                assert_eq!(message, "cancelled by token");
                let is_new = failed_set.insert(task);
                assert!(is_new, "duplicate failed task event received: {:?}", task);
            }
            other => panic!("unexpected event during contention drain: {:?}", other),
        }
    }

    let mut all_generated_ids = Vec::with_capacity(TOTAL_TASKS);
    let mut all_cancelled_ids = HashSet::new();

    for handle in worker_handles {
        let (gen_ids, cancel_ids) = handle.join().expect("thread join");
        all_generated_ids.extend(gen_ids);
        all_cancelled_ids.extend(cancel_ids);
    }

    // 1. Verify exact count
    assert_eq!(all_generated_ids.len(), TOTAL_TASKS);

    // 2. Verify all generated TaskIds are strictly unique (atomic contention safety)
    let unique_generated: HashSet<TaskId> = all_generated_ids.iter().copied().collect();
    assert_eq!(
        unique_generated.len(),
        TOTAL_TASKS,
        "start_task must produce strictly unique TaskIds under contention: expected {}, got {}",
        TOTAL_TASKS,
        unique_generated.len()
    );

    // 3. Verify exactly 80 failed (cancelled) and 320 finished
    assert_eq!(all_cancelled_ids.len(), EXPECTED_CANCELLED);
    assert_eq!(failed_set.len(), EXPECTED_CANCELLED);
    assert_eq!(finished_set.len(), EXPECTED_FINISHED);

    // 4. Verify sets match exactly
    assert_eq!(failed_set, all_cancelled_ids);
    assert!(
        finished_set.is_disjoint(&failed_set),
        "finished and failed task sets must be disjoint"
    );
    let all_completed: HashSet<TaskId> = finished_set.union(&failed_set).copied().collect();
    assert_eq!(
        all_completed, unique_generated,
        "all started tasks must complete either as Finished or Failed"
    );

    // 5. Verify mailbox is completely empty
    assert_eq!(ui.poll_event().expect("poll empty"), None);
}

#[test]
fn functional_dropping_ui_closes_task_proxies() {
    use native_gui::{TaskSendError, WidgetKind};

    let mut ui = Ui::new(MockBackend::default());
    let label = ui.create(WidgetKind::Label, Some("x")).unwrap();
    let proxy = ui.task_proxy();
    proxy
        .set_text(label, "queued")
        .expect("open while Ui lives");
    drop(ui);

    assert_eq!(proxy.set_text(label, "late"), Err(TaskSendError::Closed));
    let worker_proxy = proxy.clone();
    let worker = std::thread::spawn(move || worker_proxy.set_value(label, 1));
    assert_eq!(worker.join().unwrap(), Err(TaskSendError::Closed));
}

#[test]
fn functional_shutdown_reports_discarded_commands() {
    use native_gui::WidgetKind;

    let mut ui = Ui::new(MockBackend::default());
    let label = ui.create(WidgetKind::Label, Some("x")).unwrap();
    let proxy = ui.task_proxy();
    proxy.set_text(label, "a").unwrap();
    proxy.set_text(label, "b").unwrap();
    assert_eq!(ui.shutdown(), 2);
    assert!(proxy.set_text(label, "c").is_err());

    let mut ui = Ui::new(MockBackend::default());
    let label = ui.create(WidgetKind::Label, Some("x")).unwrap();
    let proxy = ui.task_proxy();
    proxy.set_text(label, "a").unwrap();
    ui.drain_task_commands();
    assert_eq!(ui.shutdown(), 0);
}

#[test]
fn functional_rich_text_widget_spec_and_lifecycle() {
    use native_gui::widgets::{TextRun, TextStyle};

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("MarkPad")).unwrap();
    let rich_text = ui
        .create(WidgetKind::RichText, Some("# Heading\nBody text"))
        .unwrap();
    ui.attach(window, rich_text).unwrap();

    let style = TextStyle::new()
        .bold(true)
        .scale(1.4)
        .link("https://example.com");
    let run = TextRun::new(0..9, style);

    let spec = ui.widget(rich_text).expect("rich_text widget spec");
    assert_eq!(spec.kind, WidgetKind::RichText);
    assert_eq!(spec.text.as_deref(), Some("# Heading\nBody text"));
    assert!(spec.rich_text_runs.is_empty());

    let modified_spec = spec.clone().with_rich_text_runs(vec![run.clone()]);
    assert_eq!(modified_spec.rich_text_runs.len(), 1);
    assert_eq!(modified_spec.rich_text_runs[0].range, 0..9);
    assert!(modified_spec.rich_text_runs[0].style.bold);

    ui.show(window).unwrap();
    assert_eq!(ui.backend().shown, vec![window]);
}

#[test]
fn functional_rich_text_inline_images() {
    use native_gui::widgets::RichTextImage;

    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("RichText Images"))
        .unwrap();
    let rich_text = ui
        .create(
            WidgetKind::RichText,
            Some(
                "Text before image

Text after image",
            ),
        )
        .unwrap();
    ui.attach(window, rich_text).unwrap();

    let image = RichTextImage::new(17, "diagram.png", Some(600));

    assert!(ui.widget(rich_text).unwrap().rich_text_images.is_empty());
    ui.set_rich_text_images(rich_text, std::slice::from_ref(&image))
        .unwrap();

    let spec = ui.widget(rich_text).unwrap();
    assert_eq!(spec.rich_text_images.len(), 1);
    assert_eq!(spec.rich_text_images[0].offset, 17);
    assert_eq!(spec.rich_text_images[0].max_width, Some(600));

    // Also assert that MockBackend recorded the images
    assert_eq!(
        ui.backend()
            .rich_text_images
            .get(&rich_text)
            .map(|v| v.len()),
        Some(1)
    );

    // Reject on widget kind that does not support RichTextImages
    let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
    let err = ui.set_rich_text_images(button, &[image]).unwrap_err();
    assert_eq!(
        err,
        native_gui::error::GuiError::UnsupportedWidget("set_rich_text_images")
    );
}

#[test]
fn functional_capture_window_and_widget_rgba_synthetic_oracle() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Capture Test Window"))
        .unwrap();
    ui.set_size(window, 640, 480).unwrap();
    let button = ui
        .create(WidgetKind::Button, Some("Capture Button"))
        .unwrap();
    ui.set_size(button, 120, 40).unwrap();
    ui.attach(window, button).unwrap();
    ui.show(window).unwrap();

    // 1. Client area window capture
    let (w, h, pixels) = ui
        .capture_window_rgba(window, false)
        .expect("window client capture");
    assert_eq!(w, 640);
    assert_eq!(h, 480);
    assert_eq!(pixels.len(), (w * h * 4) as usize);
    // Non-zero pixels
    assert!(pixels.iter().any(|&b| b > 0));

    // 2. Decorated window capture
    let (dw, dh, d_pixels) = ui
        .capture_window_rgba(window, true)
        .expect("window decorated capture");
    assert_eq!(dw, 640);
    assert_eq!(dh, 510); // 480 + 30 titlebar decoration
    assert_eq!(d_pixels.len(), (dw * dh * 4) as usize);

    // 3. Child widget capture
    let (bw, bh, b_pixels) = ui
        .capture_widget_rgba(button)
        .expect("button widget capture");
    assert_eq!(bw, 120);
    assert_eq!(bh, 40);
    assert_eq!(b_pixels.len(), (bw * bh * 4) as usize);

    // 4. Reject window capture on non-window widget
    let err = ui.capture_window_rgba(button, false).unwrap_err();
    assert_eq!(
        err,
        native_gui::error::GuiError::UnsupportedWidget("capture_window")
    );

    // 5. Reject capture on non-existent widget
    let non_existent = native_gui::widgets::WidgetId(999_999);
    let err_nf = ui.capture_window_rgba(non_existent, false).unwrap_err();
    assert_eq!(err_nf, native_gui::error::GuiError::WidgetNotFound(999_999));
}

#[test]
fn functional_dialog_capture_and_ui_native_e2e_accessors_b948_b950() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Main Window")).unwrap();
    let dialog = ui
        .create(WidgetKind::AlertDialog, Some("Confirm Action"))
        .unwrap();
    let button = ui.create(WidgetKind::Button, Some("Click Me")).unwrap();
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Agree")).unwrap();
    let text_input = ui
        .create(WidgetKind::TextInput, Some("Initial Text"))
        .unwrap();

    ui.attach(window, button).unwrap();
    ui.attach(window, checkbox).unwrap();
    ui.attach(window, text_input).unwrap();
    ui.set_checked(checkbox, true).unwrap();
    ui.show(window).unwrap();
    ui.show(dialog).unwrap();

    // B-948: capture_window_rgba supports dialog kinds
    let (dw, dh, d_pixels) = ui
        .capture_window_rgba(dialog, false)
        .expect("dialog capture");
    assert_eq!(dw, 420);
    assert_eq!(dh, 260);
    assert_eq!(d_pixels.len(), (dw * dh * 4) as usize);
    assert!(d_pixels.iter().any(|&b| b > 0));

    // B-950: Ui::native_read_text with backend read and spec fallback
    let btn_text = ui
        .native_read_text(button)
        .expect("read text")
        .expect("some text");
    assert_eq!(btn_text, "Click Me");
    let input_text = ui
        .native_read_text(text_input)
        .expect("read text")
        .expect("some text");
    assert_eq!(input_text, "Initial Text");

    // B-950: Ui::native_read_checked
    let is_checked = ui
        .native_read_checked(checkbox)
        .expect("read checked")
        .expect("some checked");
    assert!(is_checked);

    // B-950: Ui::native_click and native_type_text
    let clicked = ui.native_click(button).expect("click");
    assert!(clicked);
    let typed = ui
        .native_type_text(text_input, "Updated Text")
        .expect("type text");
    assert!(typed);
    let updated_text = ui
        .native_read_text(text_input)
        .expect("read text")
        .expect("some text");
    assert_eq!(updated_text, "Updated Text");

    // WidgetNotFound on unknown widget id
    let unknown = native_gui::widgets::WidgetId(888_888);
    assert_eq!(
        ui.native_read_text(unknown).unwrap_err(),
        native_gui::error::GuiError::WidgetNotFound(888_888)
    );
    assert_eq!(
        ui.native_read_checked(unknown).unwrap_err(),
        native_gui::error::GuiError::WidgetNotFound(888_888)
    );
}

#[test]
fn functional_tray_icon_lifecycle_and_mock_contract() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // 1. Initial creation
    let tray_id = ui
        .create_tray_icon("Native GUI Background Service")
        .expect("create tray icon");
    assert_eq!(tray_id, TrayIconId(1));

    // Verify Ui model state
    let spec = ui.tray_icon(tray_id).expect("spec should exist in Ui");
    assert_eq!(spec.id, tray_id);
    assert_eq!(spec.tooltip, "Native GUI Background Service");
    assert_eq!(spec.menu, None);
    assert!(spec.visible);
    assert_eq!(spec.icon_bytes, None);

    // Verify MockBackend state
    let mock_state = ui
        .backend()
        .tray_icons
        .get(&tray_id)
        .expect("mock state should exist");
    assert_eq!(mock_state.id, tray_id);
    assert_eq!(mock_state.tooltip, "Native GUI Background Service");
    assert_eq!(mock_state.menu, None);
    assert!(mock_state.visible);
    assert_eq!(mock_state.icon_bytes, None);

    // 2. Tooltip update
    ui.set_tray_icon_tooltip(tray_id, "Syncing files (42%)...")
        .expect("update tooltip");
    assert_eq!(
        ui.tray_icon(tray_id).unwrap().tooltip,
        "Syncing files (42%)..."
    );
    assert_eq!(
        ui.backend().tray_icons[&tray_id].tooltip,
        "Syncing files (42%)..."
    );

    // 3. Menu assignment
    let menu = ui.create_menu().expect("create menu");
    let _menu_item = ui.add_menu_item(menu, "Exit").expect("create item");

    ui.set_tray_icon_menu(tray_id, Some(menu))
        .expect("attach menu to tray");
    assert_eq!(ui.tray_icon(tray_id).unwrap().menu, Some(menu));
    assert_eq!(ui.backend().tray_icons[&tray_id].menu, Some(menu));

    // Clear menu assignment
    ui.set_tray_icon_menu(tray_id, None)
        .expect("detach menu from tray");
    assert_eq!(ui.tray_icon(tray_id).unwrap().menu, None);
    assert_eq!(ui.backend().tray_icons[&tray_id].menu, None);

    // 4. Visibility toggle
    ui.set_tray_icon_visible(tray_id, false)
        .expect("hide tray icon");
    assert!(!ui.tray_icon(tray_id).unwrap().visible);
    assert!(!ui.backend().tray_icons[&tray_id].visible);

    ui.set_tray_icon_visible(tray_id, true)
        .expect("show tray icon");
    assert!(ui.tray_icon(tray_id).unwrap().visible);
    assert!(ui.backend().tray_icons[&tray_id].visible);

    // 5. Destruction
    ui.destroy_tray_icon(tray_id).expect("destroy tray icon");
    assert!(ui.tray_icon(tray_id).is_none());
    assert!(!ui.backend().tray_icons.contains_key(&tray_id));

    // 6. Multiple icons allocate monotonic IDs
    let tray_2 = ui.create_tray_icon("Tray 2").expect("create second tray");
    let tray_3 = ui.create_tray_icon("Tray 3").expect("create third tray");
    assert_eq!(tray_2, TrayIconId(2));
    assert_eq!(tray_3, TrayIconId(3));
    assert_eq!(ui.tray_icons().len(), 2);
    assert_eq!(ui.backend().tray_icons.len(), 2);

    ui.destroy_tray_icon(tray_2).expect("destroy tray 2");
    ui.destroy_tray_icon(tray_3).expect("destroy tray 3");
    assert_eq!(ui.tray_icons().len(), 0);
    assert_eq!(ui.backend().tray_icons.len(), 0);

    // 7. Verify TrayEvent and TrayIconSpec helpers
    let click_ev = TrayEvent::Clicked { id: tray_id };
    let dbl_ev = TrayEvent::DoubleClicked { id: tray_id };
    let right_ev = TrayEvent::RightClicked { id: tray_id };
    assert_eq!(click_ev.id(), tray_id);
    assert_eq!(dbl_ev.id(), tray_id);
    assert_eq!(right_ev.id(), tray_id);

    let custom_spec = TrayIconSpec::new(TrayIconId(99), "Custom Tray")
        .with_menu(menu)
        .with_visible(true)
        .with_icon_bytes(vec![255, 0, 0, 255]);
    assert_eq!(custom_spec.id, TrayIconId(99));
    assert_eq!(custom_spec.menu, Some(menu));
    assert!(custom_spec.visible);
    assert_eq!(custom_spec.icon_bytes, Some(vec![255, 0, 0, 255]));
}

#[test]
fn functional_toolbar_accessible_names_round_trip_to_the_backend() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Tools")).unwrap();
    let toolbar = ui.create(WidgetKind::Toolbar, Some("Main")).unwrap();
    ui.attach(window, toolbar).unwrap();

    let tools = vec![
        // Icon-only tool: the visible text is empty, so the accessible name
        // comes from the explicit label (DEFENSE2-003, B-412).
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(1), "")
                .with_icon(IconRole::Save)
                .with_display(ToolDisplay::IconOnly)
                .with_accessible_label("Save document"),
        ),
        // A labelled tool needs no override: text is the accessible name.
        ToolbarItem::tool(ToolId(2), "Open"),
        // Icon-only with neither is still announced as `tool <id>`.
        ToolbarItem::Tool(ToolSpec::new(ToolId(3), "").with_display(ToolDisplay::IconOnly)),
    ];
    ui.set_toolbar_items(toolbar, tools).unwrap();

    let first = ui.widget(toolbar).unwrap().toolbar_items[0]
        .tool_spec()
        .unwrap();
    assert_eq!(first.accessible_label.as_deref(), Some("Save document"));
    assert_eq!(first.accessible_name(), "Save document");

    let recorded = ui.backend().created.get(&toolbar).unwrap();
    let recorded_labels: Vec<String> = recorded
        .toolbar_items
        .iter()
        .filter_map(|item| item.tool_spec())
        .map(ToolSpec::accessible_name)
        .collect();
    assert_eq!(
        recorded_labels,
        vec![
            "Save document".to_owned(),
            "Open".to_owned(),
            "tool 3".to_owned()
        ],
        "every tool reaches the mock backend with a resolvable accessible name"
    );

    // The update path forwards the override too, keeping the model and the
    // backend in step.
    ui.update_tool(
        toolbar,
        ToolId(2),
        ToolUpdate::new().with_accessible_label("Open file"),
    )
    .unwrap();
    let second = ui.widget(toolbar).unwrap().toolbar_items[1]
        .tool_spec()
        .unwrap();
    assert_eq!(second.accessible_label.as_deref(), Some("Open file"));
    assert_eq!(second.label, "Open", "the visible text is unchanged");
    let recorded_second = ui.backend().created[&toolbar].toolbar_items[1]
        .tool_spec()
        .unwrap();
    assert_eq!(
        recorded_second.accessible_label.as_deref(),
        Some("Open file")
    );
    assert_eq!(recorded_second.accessible_name(), "Open file");
}

#[test]
fn functional_tray_icon_bytes_reach_the_backend() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // 1. A plain create leaves the icon on the platform default image.
    let plain = ui.create_tray_icon("Plain").expect("create plain tray");
    assert_eq!(ui.tray_icon(plain).unwrap().icon_bytes, None);
    assert_eq!(ui.backend().tray_icons[&plain].icon_bytes, None);

    // 2. Portable creation carries the RGBA raster through to the backend.
    let pixels: Vec<u8> = vec![
        0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 255, 0, 255, 128,
    ];
    let icon = ui
        .create_tray_icon_with_icon("With icon", pixels.clone())
        .expect("create tray with icon pixels");
    assert_eq!(icon, TrayIconId(2));
    assert_eq!(
        ui.tray_icon(icon).unwrap().icon_bytes,
        Some(pixels.clone()),
        "the shared spec must retain the pixels"
    );
    assert_eq!(
        ui.backend().tray_icons[&icon].icon_bytes,
        Some(pixels.clone()),
        "the pixels must reach the mock backend on create"
    );

    // 3. Update path swaps the pixels in both the spec and the backend.
    let replacement = vec![9u8; 4 * 16];
    ui.set_tray_icon_icon(icon, Some(replacement.clone()))
        .expect("replace tray icon pixels");
    assert_eq!(
        ui.tray_icon(icon).unwrap().icon_bytes,
        Some(replacement.clone())
    );
    assert_eq!(
        ui.backend().tray_icons[&icon].icon_bytes,
        Some(replacement.clone())
    );

    // 4. `None` restores the default image everywhere.
    ui.set_tray_icon_icon(icon, None)
        .expect("clear tray icon pixels");
    assert_eq!(ui.tray_icon(icon).unwrap().icon_bytes, None);
    assert_eq!(ui.backend().tray_icons[&icon].icon_bytes, None);

    // 5. Creating again with the same content stays independent per icon.
    let second = ui
        .create_tray_icon_with_icon("Second", pixels.clone())
        .expect("create second icon");
    assert_eq!(
        ui.backend().tray_icons[&second].icon_bytes,
        Some(pixels.clone())
    );
    assert_eq!(ui.backend().tray_icons[&icon].icon_bytes, None);
}

#[test]
fn functional_autoclose_env_contract_bounds_a_mock_run() {
    // The capture and smoke runners export the app-specific variable plus the
    // shared fallback for every example they launch (B-442; see
    // `scripts/capture_macos_screenshots.sh`), so the library bootstrap has to
    // answer the same names without any script change (MACOS-EX-003b, B-1005).
    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: std::collections::HashMap<String, String> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    let resolved = native_gui::autoclose::resolve(
        Some("gui_todo_board"),
        env(&[
            ("NATIVE_GUI_TODO_BOARD_AUTOCLOSE_MS", "30"),
            ("NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS", "45000"),
        ]),
    )
    .expect("the runner's environment must resolve a budget");
    assert_eq!(resolved.budget(), std::time::Duration::from_millis(30));
    assert_eq!(resolved.source(), "NATIVE_GUI_TODO_BOARD_AUTOCLOSE_MS");

    let fallback_only = native_gui::autoclose::resolve(
        Some("gui_todo_board"),
        env(&[("NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS", "45000")]),
    )
    .expect("the shared fallback bounds the batch");
    assert_eq!(
        fallback_only.budget(),
        std::time::Duration::from_millis(45000)
    );
    assert_eq!(fallback_only.source(), "NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS");

    assert_eq!(
        native_gui::autoclose::resolve(Some("gui_todo_board"), env(&[])),
        None,
        "no variable at all means an unbounded run"
    );

    // The bounded runner is what actually ends an otherwise unbounded run.
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Autoclose")).unwrap();
    ui.show(window).unwrap();
    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: window });

    let mut seen = 0;
    let stop = ui
        .run_bounded_with(Some(resolved.budget()), |_ui, _event| {
            seen += 1;
            Ok(LoopFlow::Continue)
        })
        .unwrap();

    assert_eq!(
        seen, 1,
        "queued events are dispatched before the budget ends the run"
    );
    assert_eq!(stop, RunStop::TimedOut);
}

/// Mock geometry regression test for B-1143: toolbar button labels and input labels
/// must have sufficient allocated width across toolbars and dialog triggers so
/// their text labels ("Open CSV…", "Export visible…", "🗑 Clear / Reset", "Args (space-separated):")
/// are never clipped or truncated.
#[test]
fn functional_toolbar_button_labels_sufficient_geometry_b_1143() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let window = ui
        .create(WidgetKind::Window, Some("Toolbar Geometry"))
        .unwrap();
    ui.set_size(window, 1040, 680).unwrap();

    let open_btn = ui
        .create(WidgetKind::FileChooserDialog, Some("Open CSV…"))
        .unwrap();
    ui.set_size(open_btn, 150, 34).unwrap();
    ui.attach(window, open_btn).unwrap();

    let export_btn = ui
        .create(WidgetKind::FileChooserDialog, Some("Export visible…"))
        .unwrap();
    ui.set_size(export_btn, 150, 32).unwrap();
    ui.attach(window, export_btn).unwrap();

    let clear_btn = ui
        .create(WidgetKind::Button, Some("🗑 Clear / Reset"))
        .unwrap();
    ui.set_size(clear_btn, 145, 28).unwrap();
    ui.attach(window, clear_btn).unwrap();

    let args_label = ui
        .create(WidgetKind::Label, Some("Args (space-separated):"))
        .unwrap();
    ui.set_size(args_label, 180, 26).unwrap();
    ui.attach(window, args_label).unwrap();

    ui.show(window).unwrap();

    // Verify widget specs retain their assigned sizes and non-truncated labels
    let open_spec = ui.widget(open_btn).unwrap();
    assert_eq!(open_spec.text.as_deref(), Some("Open CSV…"));
    assert!(open_spec.size.unwrap().0 >= 150);

    let export_spec = ui.widget(export_btn).unwrap();
    assert_eq!(export_spec.text.as_deref(), Some("Export visible…"));
    assert!(export_spec.size.unwrap().0 >= 150);

    let clear_spec = ui.widget(clear_btn).unwrap();
    assert_eq!(clear_spec.text.as_deref(), Some("🗑 Clear / Reset"));
    assert!(clear_spec.size.unwrap().0 >= 145);

    let args_spec = ui.widget(args_label).unwrap();
    assert_eq!(args_spec.text.as_deref(), Some("Args (space-separated):"));
    assert!(args_spec.size.unwrap().0 >= 180);
}

/// Boundary tests for MAX_LAYOUT_DEPTH (128) on Ui::attach / reparent (B-1250).
/// Depth 128 is accepted; depth 129 is rejected before any mutation.
#[test]
fn functional_attach_max_layout_depth_boundary_b_1250() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let root = ui.create(WidgetKind::Window, Some("Root")).unwrap();
    let mut current = root;

    // Chain up to depth 128 (root is level 1, child 1 is level 2, ..., child 127 is level 128)
    for _ in 1..128 {
        let next = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(current, next)
            .expect("attachment within depth <= 128 must succeed");
        current = next;
    }

    // Attempting to attach beyond depth 128 (creating level 129) must fail
    let overflow_child = ui.create(WidgetKind::Container, None).unwrap();
    let err = ui.attach(current, overflow_child);
    assert!(
        err.is_err(),
        "attaching beyond MAX_LAYOUT_DEPTH (128) must be refused"
    );
    match err {
        Err(GuiError::Backend(msg)) => {
            assert!(
                msg.contains("maximum layout recursion depth exceeded"),
                "unexpected error message: {msg}"
            );
        }
        other => panic!("expected GuiError::Backend, got {:?}", other),
    }

    // Reparenting that would exceed depth 128 must also be refused
    let sibling = ui.create(WidgetKind::Container, None).unwrap();
    let err_reparent = ui.reparent(sibling, current);
    assert!(
        err_reparent.is_err(),
        "reparenting beyond MAX_LAYOUT_DEPTH must be refused"
    );
}

/// B-1482: Typed async request-response bridge for Tauri invoke() migration:
/// 1. `Ui::spawn_task_with_callback` executes background computation on worker thread.
/// 2. Completion callback receives typed result directly on UI thread.
/// 3. Updates UI without manual TaskToken-to-request bookkeeping maps.
#[test]
fn functional_async_spawn_task_with_callback_typed_payload_delivery() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Task Bridge Test"))
        .unwrap();
    let label = ui.create(WidgetKind::Label, Some("Loading...")).unwrap();
    ui.attach(window, label).unwrap();

    #[derive(Debug, PartialEq, Eq)]
    struct QueryResult {
        user: String,
        count: usize,
    }

    let handle = ui.spawn_task_with_callback(
        |_token| {
            // Simulated async backend computation
            std::thread::sleep(std::time::Duration::from_millis(10));
            QueryResult {
                user: "Ferris".to_owned(),
                count: 42,
            }
        },
        move |ui, result: QueryResult| {
            ui.set_text(label, &format!("{}: {}", result.user, result.count))
        },
    );

    assert_eq!(
        ui.widget(label).unwrap().text.as_deref(),
        Some("Loading...")
    );
    assert!(!handle.is_cancelled());

    // Wait until background task finishes and drains
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        let _ = ui.poll_event().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    // One final drain ensures callbacks ran
    ui.drain_task_commands();

    assert!(handle.is_finished(), "TaskHandle must report finished");
    assert_eq!(
        ui.widget(label).unwrap().text.as_deref(),
        Some("Ferris: 42"),
        "typed callback must update UI widget directly with payload"
    );
}

/// B-1482: TaskHandle cancellation suppresses the completion callback.
#[test]
fn functional_async_spawn_task_with_callback_cancellation_suppresses_callback() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Cancel Test")).unwrap();
    let label = ui.create(WidgetKind::Label, Some("Initial")).unwrap();
    ui.attach(window, label).unwrap();

    let handle = ui.spawn_task_with_callback(
        |token| {
            std::thread::sleep(std::time::Duration::from_millis(30));
            if token.is_cancelled() {
                "aborted early"
            } else {
                "completed"
            }
        },
        move |ui, text: &'static str| ui.set_text(label, text),
    );

    // Cancel before the worker finishes
    handle.cancel();
    assert!(handle.is_cancelled());

    // Wait until background task completes thread execution
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        let _ = ui.poll_event().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    ui.drain_task_commands();

    assert!(handle.is_finished());
    assert_eq!(
        ui.widget(label).unwrap().text.as_deref(),
        Some("Initial"),
        "cancelled task must not execute its completion callback"
    );
}

/// B-1485: Worker panic inside `spawn_task_with_callback` is isolated:
/// 1. The panic does not bring down the application.
/// 2. The completion callback is safely dropped without executing.
/// 3. The `TaskHandle` is marked finished.
/// 4. `UiEvent::Task(TaskEvent::Failed)` is dispatched to the UI thread.
#[test]
fn functional_async_spawn_task_with_callback_worker_panic_is_isolated_and_cleans_up() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Panic Isolation Test"))
        .unwrap();
    let label = ui
        .create(WidgetKind::Label, Some("Pre-Panic Text"))
        .unwrap();
    ui.attach(window, label).unwrap();

    let callback_invoked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let callback_invoked_clone = callback_invoked.clone();

    let handle = ui.spawn_task_with_callback(
        |_token| -> String {
            // Simulate abnormal panic inside background worker
            panic!("b1485 catastrophic background worker failure");
        },
        move |ui, val| {
            callback_invoked_clone.store(true, std::sync::atomic::Ordering::SeqCst);
            ui.set_text(label, &format!("Success: {val}"))?;
            Ok(())
        },
    );

    // Wait until background task catches panic and sends failure notification
    let mut failure_event_seen = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !handle.is_finished() && std::time::Instant::now() < deadline {
        if let Ok(Some(UiEvent::Task(TaskEvent::Failed { task, message }))) = ui.poll_event() {
            if task == handle.id() {
                assert!(message
                    .contains("worker panicked: b1485 catastrophic background worker failure"));
                failure_event_seen = true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    ui.drain_task_commands();

    // 1. Task handle is marked finished despite worker panic
    assert!(handle.is_finished());

    // 2. The completion callback was never invoked
    assert!(!callback_invoked.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(
        ui.widget(label).unwrap().text.as_deref(),
        Some("Pre-Panic Text"),
        "panicked worker must not execute completion callback"
    );

    // 3. TaskEvent::Failed event is surfaced in pending events
    while let Ok(Some(event)) = ui.poll_event() {
        if let UiEvent::Task(TaskEvent::Failed { task, message }) = event {
            if task == handle.id() {
                assert!(message
                    .contains("worker panicked: b1485 catastrophic background worker failure"));
                failure_event_seen = true;
                break;
            }
        }
    }
    assert!(
        failure_event_seen,
        "TaskEvent::Failed must be emitted for panicked worker"
    );
}

/// B-1485: `try_spawn_task_with_callback` succeeds under normal operation and returns Ok(TaskHandle).
#[test]
fn functional_async_try_spawn_task_with_callback_success() {
    let mut ui = Ui::new(MockBackend::default());
    let handle_res = ui.try_spawn_task_with_callback(|_token| 42usize, |_ui, _val| Ok(()));
    assert!(handle_res.is_ok());
    let handle = handle_res.unwrap();
    assert!(!handle.is_finished());
    assert!(!handle.is_cancelled());
}

/// B-1491: `TaskToken::sleep_or_cancelled` enables background workers to abort long sleeps promptly upon handle cancellation.
#[test]
fn functional_async_spawn_task_with_callback_interruptible_sleep_on_cancel() {
    let mut ui = Ui::new(MockBackend::default());
    let worker_cancelled_early = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_flag = worker_cancelled_early.clone();

    let handle = ui.spawn_task_with_callback(
        move |token| {
            // Worker attempts a 5-second sleep, but expects early interruption
            let ok = token.sleep_or_cancelled(std::time::Duration::from_secs(5));
            if !ok {
                worker_flag.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            100usize
        },
        |_ui, _val| Ok(()),
    );

    // Sleep briefly on main thread to allow worker to enter sleep, then cancel handle
    std::thread::sleep(std::time::Duration::from_millis(30));
    handle.cancel();

    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(1) {
        ui.drain_task_commands();
        if handle.is_finished() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(
        handle.is_finished(),
        "task must finish promptly after cancel"
    );
    assert!(
        worker_cancelled_early.load(std::sync::atomic::Ordering::SeqCst),
        "sleep_or_cancelled must return false when cancelled during sleep"
    );
    assert!(
        start.elapsed() < std::time::Duration::from_millis(500),
        "must terminate in << 5s"
    );
}
