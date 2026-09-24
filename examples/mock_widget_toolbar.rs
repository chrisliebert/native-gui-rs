//! Headless walkthrough for `WidgetKind::Toolbar` (NPC-008d, backlog B-393).
//!
//! Exercises the shared model and the deterministic Mock reference behaviour
//! end to end: stable ids across rebuilds, separators/display/tooltip rows,
//! radio exclusivity, dropdown and context requests, disabled tools, the
//! all-or-nothing validation of replacement lists, the silent programmatic
//! state path, in-place patches, and removal.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{
    GuiError, IconRole, ToolDisplay, ToolId, ToolSpec, ToolUpdate, ToolbarItem, ToolbarOrientation,
    Ui, UiEvent, WidgetKind,
};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Toolbar widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let toolbar = ui
        .create(WidgetKind::Toolbar, Some("Main"))
        .expect("toolbar should be created");
    ui.attach(window, container)
        .expect("container should be attached");
    ui.attach(container, toolbar)
        .expect("toolbar should be attached");

    let items = vec![
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(1), "New")
                .with_icon(IconRole::New)
                .with_display(ToolDisplay::IconAndText)
                .with_tooltip("Start a new document"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(2), "Open")
                .with_icon(IconRole::Open)
                .with_display(ToolDisplay::IconOnly),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(3), "Save")
                .with_icon(IconRole::Save)
                .with_display(ToolDisplay::TextOnly),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(ToolSpec::new(ToolId(10), "Left").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(11), "Center").with_radio_group(ToolId(10))),
        ToolbarItem::Tool(ToolSpec::new(ToolId(12), "Right").with_radio_group(ToolId(10))),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(20), "Bold")
                .with_checkable()
                .with_display(ToolDisplay::TextOnly),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(30), "Layout")
                .with_dropdown()
                .with_icon(IconRole::Preferences),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(ToolId(40), "Off")
                .with_enabled(false)
                .with_icon(IconRole::Delete),
        ),
    ];
    ui.set_toolbar_items(toolbar, items.clone())
        .expect("items should be applied");
    ui.set_toolbar_orientation(toolbar, ToolbarOrientation::Vertical)
        .expect("Mock applies the orientation");
    assert_eq!(
        ui.widget(toolbar)
            .map(|spec| spec.toolbar_orientation)
            .expect("toolbar spec"),
        ToolbarOrientation::Vertical
    );

    // Rebuilding with the same ids keeps them stable: ids are application
    // owned, so a `ToolActivated` round-trips to the same command.
    ui.set_toolbar_items(toolbar, items.clone())
        .expect("a rebuild with stable ids");
    assert_eq!(
        ui.widget(toolbar).expect("toolbar spec").toolbar_items,
        items
    );

    // Replacement lists are validated all-or-nothing.
    let duplicate = vec![
        ToolbarItem::tool(ToolId(1), "A"),
        ToolbarItem::tool(ToolId(1), "B"),
    ];
    assert!(
        matches!(
            ui.set_toolbar_items(toolbar, duplicate),
            Err(GuiError::Backend(ref message)) if message.contains("duplicate")
        ),
        "duplicate ids are rejected"
    );
    let dangling = vec![ToolbarItem::Tool(
        ToolSpec::new(ToolId(2), "Center").with_radio_group(ToolId(9)),
    )];
    assert!(
        matches!(
            ui.set_toolbar_items(toolbar, dangling),
            Err(GuiError::Backend(ref message)) if message.contains("radio group")
        ),
        "a dangling radio group is rejected"
    );
    assert_eq!(
        ui.widget(toolbar).expect("toolbar spec").toolbar_items,
        items,
        "a rejected list leaves the previous rows untouched"
    );

    // User interactions through the Mock injectors (the same rules every
    // native lane follows): activation, a radio switch, an independent
    // checkable toggle, a dropdown request, a silent disabled click, hover
    // and a context request.
    ui.backend_mut()
        .click_tool(toolbar, ToolId(1))
        .expect("activate New");
    ui.backend_mut()
        .click_tool(toolbar, ToolId(10))
        .expect("check Left");
    ui.backend_mut()
        .click_tool(toolbar, ToolId(11))
        .expect("switch to Center");
    ui.backend_mut()
        .click_tool(toolbar, ToolId(20))
        .expect("toggle Bold");
    ui.backend_mut()
        .click_tool(toolbar, ToolId(30))
        .expect("request Layout menu");
    ui.backend_mut()
        .click_tool(toolbar, ToolId(40))
        .expect("a disabled click is consumed");
    ui.backend_mut()
        .hover_tool(toolbar, Some(ToolId(1)))
        .expect("hover enter");
    ui.backend_mut()
        .hover_tool(toolbar, None)
        .expect("hover leave");
    ui.backend_mut()
        .context_tool(toolbar, ToolId(20))
        .expect("context request");

    let mut events = Vec::new();
    ui.dispatch_events(|event| events.push(event))
        .expect("events should dispatch");
    assert_eq!(
        events,
        vec![
            UiEvent::ToolActivated {
                widget_id: toolbar,
                tool_id: ToolId(1),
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
                tool_id: Some(ToolId(1)),
            },
            UiEvent::ToolHovered {
                widget_id: toolbar,
                tool_id: None,
            },
            UiEvent::ToolContext {
                widget_id: toolbar,
                tool_id: ToolId(20),
            },
        ]
    );

    // The programmatic path is silent and radio-exclusive: the returned list
    // names every tool whose state changed, and nothing is queued.
    let changes = ui
        .set_tool_state(toolbar, ToolId(10), true)
        .expect("programmatic check");
    assert_eq!(
        changes,
        vec![(ToolId(10), true), (ToolId(11), false)],
        "checking a radio member unchecks its peer"
    );
    assert_eq!(
        ui.set_tool_state(toolbar, ToolId(10), true)
            .expect("a no-op stays a no-op"),
        Vec::new()
    );
    assert!(
        ui.poll_event().expect("no event is queued").is_none(),
        "programmatic state never emits events"
    );

    // Patching one tool leaves its neighbours alone; the patch path also
    // carries the art-provider icon and the display mode (B-483).
    ui.update_tool(
        toolbar,
        ToolId(1),
        ToolUpdate::new()
            .with_label("New file")
            .with_tooltip("Create a document")
            .with_icon(IconRole::Refresh)
            .with_display(ToolDisplay::IconOnly),
    )
    .expect("patch New");
    let patched = ui.widget(toolbar).expect("toolbar spec");
    let new_tool = native_gui_rs::toolbar::find_tool(&patched.toolbar_items, ToolId(1))
        .expect("New is still present");
    assert_eq!(new_tool.label, "New file");
    assert_eq!(new_tool.tooltip.as_deref(), Some("Create a document"));
    assert_eq!(new_tool.icon, Some(IconRole::Refresh));
    assert_eq!(new_tool.display, ToolDisplay::IconOnly);
    assert_eq!(
        native_gui_rs::toolbar::find_tool(&patched.toolbar_items, ToolId(20))
            .expect("Bold is still present")
            .label,
        "Bold",
        "unpatched tools are untouched"
    );

    // Kind guards stay typed, and removal drops the recorded rows.
    let label = ui
        .create(WidgetKind::Label, Some("not a toolbar"))
        .expect("label should be created");
    assert_eq!(
        ui.set_toolbar_items(label, items.clone()),
        Err(GuiError::UnsupportedWidget("set_toolbar_items"))
    );

    ui.show(window).expect("window should be shown");
    let summary = format!(
        "{} widgets, {} toolbar events, {} changed tools on the programmatic switch",
        ui.widget_count(),
        events.len(),
        changes.len()
    );

    ui.remove(toolbar).expect("toolbar should be removed");
    assert!(ui.widget(toolbar).is_none(), "removal drops the widget");
    assert_eq!(
        ui.set_toolbar_items(toolbar, items),
        Err(GuiError::WidgetNotFound(toolbar.0)),
        "a removed toolbar reports the typed lookup error"
    );

    println!("mock_widget_toolbar PASS — {summary}");
}
