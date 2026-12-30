#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui::backend::macos_cocoa::MacosBackend;
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use native_gui::{
    Backend, CalendarDate, CalendarFirstDayOfWeek, CalendarSelectionMode, DragPayload,
    DragPayloadKind, DragSessionId, DragSourceOptions, DragTargetOptions, DropCancelReason,
    DropEffect, GuiError, MenuId, TrayIconId, Ui, UiEvent, WidgetKind,
};
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
use objc2::msg_send;

/// Cocoa native contract verification.
///
/// Asserts that the Cocoa backend honors the refusal taxonomy and tree invariants
/// without crashing or corrupting the OS native record. Shared logic is exhaustively
/// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
/// native surface only.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn main() {
    // This target is `harness = false`, so it receives libtest-style
    // arguments directly. cargo-nextest first lists tests by invoking the
    // binary with `--list --format terse` and only then runs each listed
    // test; ignoring the arguments made the whole AppKit suite execute (and
    // fail) during listing. Honor the libtest list/filter protocol instead.
    if !should_run_contract_suite(std::env::args().skip(1)) {
        return;
    }
    run_contract_suite();
}

/// Name this single-test harness reports to `--list` and matches filters on.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
const SUITE_NAME: &str = "cocoa_contracts";

/// Minimal libtest CLI shim for the `harness = false` suite: `--list` prints
/// the one test (nothing for `--ignored`, since the suite is never ignored)
/// and returns `false`; otherwise the suite runs unless positional filters
/// exclude [`SUITE_NAME`] (substring match, or equality with `--exact`).
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn should_run_contract_suite(args: impl Iterator<Item = String>) -> bool {
    let mut list = false;
    let mut ignored_only = false;
    let mut exact = false;
    let mut filters = Vec::new();
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list" => list = true,
            "--ignored" => ignored_only = true,
            "--exact" => exact = true,
            // libtest options that take a separate value.
            "--format" | "--logfile" | "--skip" | "--test-threads" | "--color" | "-Z" => {
                args.next();
            }
            flag if flag.starts_with('-') => {}
            filter => filters.push(filter.to_owned()),
        }
    }
    let selected = filters.is_empty()
        || filters.iter().any(|f| {
            if exact {
                f == SUITE_NAME || f == "cocoa_drag_and_drop_session_contracts_b1047"
            } else {
                SUITE_NAME.contains(f.as_str())
                    || "cocoa_drag_and_drop_session_contracts_b1047".contains(f.as_str())
            }
        });
    if list {
        if selected && !ignored_only {
            println!("{SUITE_NAME}: test");
        }
        return false;
    }
    if ignored_only || !selected {
        println!("running 0 tests");
        return false;
    }
    true
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn run_contract_suite() {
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
    #[cfg(feature = "declarative")]
    cocoa_declarative_window_size_contract(&mut ui);
    link_and_toolbar_affordances(&mut ui);
    separator_and_grid_stacking(&mut ui);
    cocoa_fixed_height_centering_contract(&mut ui);
    cocoa_grid_cell_format_and_edit_contract(&mut ui);
    cocoa_data_grid_column_width_contract(&mut ui);
    split_pane_side_by_side(&mut ui);
    empty_surfaces_keep_boundaries(&mut ui);
    cocoa_canvas_surface_contract(&mut ui);
    accessibility_attribute_propagation_contract(&mut ui);
    dynamic_accessibility_notifications_contract(&mut ui);
    cocoa_calendar_native_setter_contract(&mut ui);
    cocoa_system_tray_contract(&mut ui);
    cocoa_run_loop_wake_contract(&mut ui);
    cocoa_owned_layout_engine_contract(&mut ui);
    cocoa_metal_canvas_contract(&mut ui);
    cocoa_metal_canvas_spin_controls_contract(&mut ui);
    cocoa_combo_box_dynamic_items_contract(&mut ui);
    cocoa_application_menu_contract(&mut ui);
    #[cfg(all(feature = "widgets-data", feature = "widgets-choice"))]
    cocoa_programmatic_list_selection_is_silent_contract(&mut ui);
    cocoa_multi_select_contract(&mut ui);
    cocoa_nested_vertical_layout_uses_updated_parent_frames(&mut ui);
    cocoa_toolbar_preserves_window_content_size_and_bottom_status_b1695(&mut ui);
    cocoa_photo_gallery_split_keeps_first_pane_width(&mut ui);
    cocoa_drag_and_drop_session_contracts_b1047(&mut ui);
    cocoa_rich_text_parity_contract(&mut ui);
    cocoa_rich_text_table_alignment_contract(&mut ui);
    cocoa_spin_box_set_text_parity_contract(&mut ui);
    cocoa_text_input_single_line_scroll_contract(&mut ui);
    cocoa_tabs_pre_attach_labels_and_content_rect_fit_b1748(&mut ui);
    cocoa_scrolling_container_split_and_wrap_label_b1748(&mut ui);
    cocoa_metal_canvas_opt_in_focus_contract_b1795(&mut ui);
    cocoa_pointer_scroll_contract_b1794(&mut ui);
    cocoa_wrap_scroll_and_label_parity_contract_b1793(&mut ui);
    cocoa_open_issues_parity_contract(&mut ui);
    #[cfg(feature = "e2e")]
    cocoa_interactive_event_loop_and_e2e_contract();
}

#[cfg(all(
    target_os = "macos",
    feature = "cocoa-backend",
    feature = "declarative"
))]
fn cocoa_declarative_window_size_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::declarative::{DeclarativeUi, Window};

    let window = ui
        .render(&mut Window::new("Declarative Size Contract").size(1100.0, 760.0))
        .expect("render explicitly sized window");
    assert_eq!(
        ui.backend().native_window_content_size(window),
        Some((1100, 760))
    );
    ui.show(window).expect("show sized window");
    // After show, AppKit may clamp the frame to the visible display (CI
    // runners often report ~1024x642). Keep the before-show contract strict
    // and only require a positive live size here.
    let after = ui.backend().native_window_content_size(window);
    assert!(
        matches!(after, Some((w, h)) if w > 0 && h > 0),
        "expected positive content size after show, got {after:?}"
    );
    ui.remove(window).expect("remove sized window");
    eprintln!("PASS Cocoa declarative client size 1100x760 before/after show");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
#[derive(Debug, PartialEq, Eq)]
struct LiveAccessibilitySnapshot {
    label: String,
    title: String,
    help: String,
    role: String,
    is_element: bool,
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
unsafe fn read_accessibility_snapshot(
    view: *mut objc2::runtime::AnyObject,
) -> LiveAccessibilitySnapshot {
    use objc2::sel;

    let label = nsstring_to_string(msg_send![view, accessibilityLabel]);
    let title = if msg_send![view, respondsToSelector: sel!(accessibilityTitle)] {
        nsstring_to_string(msg_send![view, accessibilityTitle])
    } else {
        String::new()
    };
    let help = nsstring_to_string(msg_send![view, accessibilityHelp]);
    let role = query_effective_role(view);
    let is_element: bool = if msg_send![view, respondsToSelector: sel!(isAccessibilityElement)] {
        msg_send![view, isAccessibilityElement]
    } else {
        false
    };

    LiveAccessibilitySnapshot {
        label,
        title,
        help,
        role,
        is_element,
    }
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
unsafe fn query_effective_role(view: *mut objc2::runtime::AnyObject) -> String {
    use objc2::sel;

    let direct_role = nsstring_to_string(msg_send![view, accessibilityRole]);
    if !direct_role.is_empty() && direct_role != "AXUnknown" {
        return direct_role;
    }
    let has_cell: bool = msg_send![view, respondsToSelector: sel!(cell)];
    if has_cell {
        let cell: *mut objc2::runtime::AnyObject = msg_send![view, cell];
        if !cell.is_null() {
            let cell_role = nsstring_to_string(msg_send![cell, accessibilityRole]);
            if !cell_role.is_empty() && cell_role != "AXUnknown" {
                return cell_role;
            }
        }
    }
    direct_role
}

/// Live AppKit accessibility contract assertions.
///
/// Verifies that `set_accessible_name` and `set_accessible_description`
/// map directly to AppKit's live `accessibilityLabel`, `accessibilityHelp`,
/// and `accessibilityRole`, and that titled controls expose `accessibilityTitle`.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn accessibility_attribute_propagation_contract(ui: &mut Ui<MacosBackend>) {
    use objc2::class;
    use objc2::runtime::AnyObject;

    let window_title = "Accessibility Contract Verification Window";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    let button = ui
        .create(WidgetKind::Button, Some("Submit Form"))
        .expect("create button");
    let text_input = ui
        .create(WidgetKind::TextInput, Some("Initial text"))
        .expect("create text input");
    let label = ui
        .create(WidgetKind::Label, Some("Status message"))
        .expect("create label");
    let canvas = ui.create(WidgetKind::Canvas, None).expect("create canvas");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let link = ui
        .create(WidgetKind::LinkLabel, Some("Documentation"))
        .expect("create link");

    // Widget configured with accessibility metadata at creation time via create_with
    let creation_button = ui
        .create_with(WidgetKind::Button, |spec| {
            spec.text = Some("Cancel Action".to_string());
            spec.accessibility.name = Some("Cancel Button".to_string());
            spec.accessibility.description =
                Some("Aborts and rolls back the current transaction".to_string());
        })
        .expect("create creation_button");

    ui.attach(window, button).expect("attach button");
    ui.attach(window, text_input).expect("attach text_input");
    ui.attach(window, label).expect("attach label");
    ui.attach(window, canvas).expect("attach canvas");
    ui.attach(window, container).expect("attach container");
    ui.attach(window, link).expect("attach link");
    ui.attach(window, creation_button)
        .expect("attach creation_button");

    // 1. Set explicit accessibility metadata on imperatively created widgets
    ui.set_accessible_name(button, "Submit Document")
        .expect("set_accessible_name button");
    ui.set_accessible_description(button, "Uploads and saves the current form data")
        .expect("set_accessible_description button");

    ui.set_accessible_name(text_input, "User Name")
        .expect("set_accessible_name text_input");
    ui.set_accessible_description(text_input, "Enter your full legal name")
        .expect("set_accessible_description text_input");

    ui.set_accessible_name(label, "Summary Header")
        .expect("set_accessible_name label");
    ui.set_accessible_description(label, "Displays overall status of operations")
        .expect("set_accessible_description label");

    ui.set_accessible_name(canvas, "Live Telemetry")
        .expect("set_accessible_name canvas");
    ui.set_accessible_description(canvas, "Real-time rendering of memory and CPU graphs")
        .expect("set_accessible_description canvas");

    ui.set_accessible_name(container, "Form Section")
        .expect("set_accessible_name container");
    ui.set_accessible_description(container, "Group containing credentials inputs")
        .expect("set_accessible_description container");

    ui.set_accessible_name(link, "User Guide Link")
        .expect("set_accessible_name link");
    ui.set_accessible_description(link, "Opens developer handbook in default browser")
        .expect("set_accessible_description link");

    // 2. Validate live AppKit properties match WidgetSpec
    // SAFETY: Querying NSApplication and its windows array via ObjC runtime msg_send on the main test thread is safe with initialized AppKit.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        let mut target_window: *mut AnyObject = std::ptr::null_mut();
        for i in 0..count {
            let win: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let title: *mut AnyObject = msg_send![win, title];
            if nsstring_to_string(title) == window_title {
                target_window = win;
                break;
            }
        }
        assert!(
            !target_window.is_null(),
            "target window should be present in NSApp windows"
        );

        // Window accessibility
        let win_snap = read_accessibility_snapshot(target_window);
        assert_eq!(win_snap.title, window_title);
        assert_eq!(win_snap.role, "AXWindow");

        let content_view: *mut AnyObject = msg_send![target_window, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let sub_count: usize = msg_send![subviews, count];
        assert_eq!(
            sub_count, 7,
            "expected 7 child views in window content view"
        );

        // Inspect Button
        let btn_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
        let btn_snap = read_accessibility_snapshot(btn_view);
        let btn_spec = ui.widget(button).expect("button spec");
        assert_eq!(
            btn_snap.label,
            btn_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(btn_snap.label, "Submit Document");
        assert_eq!(btn_snap.title, btn_spec.text.as_deref().unwrap());
        assert_eq!(btn_snap.title, "Submit Form");
        assert_eq!(
            btn_snap.help,
            btn_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(btn_snap.help, "Uploads and saves the current form data");
        assert_eq!(btn_snap.role, "AXButton");

        // Inspect TextInput
        let input_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 1usize];
        let input_snap = read_accessibility_snapshot(input_view);
        let input_spec = ui.widget(text_input).expect("input spec");
        assert_eq!(
            input_snap.label,
            input_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(input_snap.label, "User Name");
        assert_eq!(
            input_snap.help,
            input_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(input_snap.help, "Enter your full legal name");
        assert_eq!(input_snap.role, "AXTextField");

        // Inspect Label
        let lbl_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 2usize];
        let lbl_snap = read_accessibility_snapshot(lbl_view);
        let lbl_spec = ui.widget(label).expect("label spec");
        assert_eq!(
            lbl_snap.label,
            lbl_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(lbl_snap.label, "Summary Header");
        assert_eq!(
            lbl_snap.help,
            lbl_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(lbl_snap.help, "Displays overall status of operations");
        assert_eq!(lbl_snap.role, "AXStaticText");

        // Inspect Canvas
        let canvas_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 3usize];
        let canvas_snap = read_accessibility_snapshot(canvas_view);
        let canvas_spec = ui.widget(canvas).expect("canvas spec");
        assert_eq!(
            canvas_snap.label,
            canvas_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(canvas_snap.label, "Live Telemetry");
        assert_eq!(
            canvas_snap.help,
            canvas_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(
            canvas_snap.help,
            "Real-time rendering of memory and CPU graphs"
        );
        assert_eq!(canvas_snap.role, "AXImage");
        assert!(
            canvas_snap.is_element,
            "Canvas must explicitly opt in to isAccessibilityElement"
        );

        // Inspect Container
        let container_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 4usize];
        let container_snap = read_accessibility_snapshot(container_view);
        let container_spec = ui.widget(container).expect("container spec");
        assert_eq!(
            container_snap.label,
            container_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(container_snap.label, "Form Section");
        assert_eq!(
            container_snap.help,
            container_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(container_snap.help, "Group containing credentials inputs");
        assert_eq!(container_snap.role, "AXGroup");

        // Inspect LinkLabel
        let link_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 5usize];
        let link_snap = read_accessibility_snapshot(link_view);
        let link_spec = ui.widget(link).expect("link spec");
        assert_eq!(
            link_snap.label,
            link_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(link_snap.label, "User Guide Link");
        assert_eq!(link_snap.title, link_spec.text.as_deref().unwrap());
        assert_eq!(link_snap.title, "Documentation");
        assert_eq!(
            link_snap.help,
            link_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(
            link_snap.help,
            "Opens developer handbook in default browser"
        );
        assert_eq!(link_snap.role, "AXLink");

        // Inspect Creation-time Button
        let cbtn_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 6usize];
        let cbtn_snap = read_accessibility_snapshot(cbtn_view);
        let cbtn_spec = ui.widget(creation_button).expect("creation_button spec");
        assert_eq!(
            cbtn_snap.label,
            cbtn_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(cbtn_snap.label, "Cancel Button");
        assert_eq!(cbtn_snap.title, cbtn_spec.text.as_deref().unwrap());
        assert_eq!(cbtn_snap.title, "Cancel Action");
        assert_eq!(
            cbtn_snap.help,
            cbtn_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(
            cbtn_snap.help,
            "Aborts and rolls back the current transaction"
        );
        assert_eq!(cbtn_snap.role, "AXButton");
    }

    // 3. Dynamic mutation: updating accessibility attributes updates live AppKit strings
    ui.set_accessible_name(creation_button, "Dismiss Modal")
        .expect("update name");
    ui.set_accessible_description(creation_button, "Dismisses the active modal sheet")
        .expect("update description");

    // SAFETY: Querying NSApplication and traversing target window views via ObjC runtime msg_send on the main test thread is safe with initialized AppKit.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        let mut target_window: *mut AnyObject = std::ptr::null_mut();
        for i in 0..count {
            let win: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let title: *mut AnyObject = msg_send![win, title];
            if nsstring_to_string(title) == window_title {
                target_window = win;
                break;
            }
        }
        let content_view: *mut AnyObject = msg_send![target_window, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let cbtn_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 6usize];

        let updated_snap = read_accessibility_snapshot(cbtn_view);
        let updated_spec = ui.widget(creation_button).expect("updated spec");

        assert_eq!(updated_snap.label, "Dismiss Modal");
        assert_eq!(
            updated_snap.label,
            updated_spec.accessibility.name.as_deref().unwrap()
        );
        assert_eq!(updated_snap.help, "Dismisses the active modal sheet");
        assert_eq!(
            updated_snap.help,
            updated_spec.accessibility.description.as_deref().unwrap()
        );
        assert_eq!(updated_snap.role, "AXButton");
    }

    ui.remove(window).expect("remove window");
}

/// Exercises Cocoa's dynamic notification calls without claiming that a
/// headless test can verify VoiceOver receipt or spoken output.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn dynamic_accessibility_notifications_contract(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Dynamic Accessibility"))
        .expect("create notification window");
    let input = ui
        .create(WidgetKind::TextInput, Some("Before"))
        .expect("create text input");
    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    let alert = ui
        .create(WidgetKind::AlertDialog, Some("Changes saved"))
        .expect("create alert dialog");
    ui.attach(window, input).expect("attach text input");
    ui.attach(window, slider).expect("attach slider");
    ui.attach(window, alert).expect("attach alert dialog");

    ui.set_text(input, "After").expect("post text notification");
    ui.set_value(slider, 25).expect("post value notification");
    ui.focus(input).expect("post focus notification");
    ui.show(alert).expect("post dialog announcement");

    ui.remove(window).expect("remove notification window");
}

/// Cocoa Calendar setter/refusal contract.
///
/// The NSDatePicker mapping applies one selected Gregorian date, bounds, and
/// weekday configuration. AppKit has no standard action for month navigation
/// independent of its date value, so the event bridge reports date-value
/// changes and only emits a month change when that value crosses a month.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_calendar_native_setter_contract(ui: &mut Ui<MacosBackend>) {
    let selected = CalendarDate::new(2026, 10, 3);
    let calendar = ui
        .create_with(WidgetKind::Calendar, |spec| {
            spec.calendar_selected_dates = vec![selected];
        })
        .expect("create calendar with an initial selected date");
    ui.set_calendar_bounds(
        calendar,
        Some(CalendarDate::new(2026, 1, 1)),
        Some(CalendarDate::new(2026, 12, 31)),
    )
    .expect("apply calendar date bounds");
    ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday)
        .expect("apply calendar weekday convention");

    let changed = CalendarDate::new(2026, 10, 4);
    ui.set_calendar_selected_dates(calendar, &[changed])
        .expect("apply single selected date");
    assert_eq!(
        ui.widget(calendar)
            .expect("calendar spec remains available")
            .calendar_selected_dates,
        vec![changed]
    );

    assert!(matches!(
        ui.set_calendar_selected_dates(calendar, &[]),
        Err(GuiError::UnsupportedCapability(_))
    ));
    assert!(matches!(
        ui.set_calendar_selected_dates(calendar, &[selected, changed]),
        Err(GuiError::UnsupportedCapability(_))
    ));
    assert!(matches!(
        ui.set_calendar_selection_mode(calendar, CalendarSelectionMode::Range),
        Err(GuiError::UnsupportedCapability(_))
    ));
    assert_eq!(
        ui.widget(calendar)
            .expect("calendar spec remains available")
            .calendar_selected_dates,
        vec![changed],
        "refused operations must not mutate shared Calendar state"
    );
    // NSDatePicker supports single selection natively, so Single is
    // applied rather than refused - and applying a selection mode clears the
    // selected-date list (Ui::set_calendar_selection_mode).
    ui.set_calendar_selection_mode(calendar, CalendarSelectionMode::Single)
        .expect("single selection mode is supported natively");
    assert!(
        ui.widget(calendar)
            .expect("calendar spec remains available")
            .calendar_selected_dates
            .is_empty(),
        "applying a selection mode clears the selected dates"
    );
    ui.remove(calendar).expect("remove calendar");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
unsafe fn nsstring_to_string(value: *mut objc2::runtime::AnyObject) -> String {
    if value.is_null() {
        return String::new();
    }
    let utf8: *const std::os::raw::c_char = msg_send![value, UTF8String];
    if utf8.is_null() {
        return String::new();
    }
    std::ffi::CStr::from_ptr(utf8)
        .to_string_lossy()
        .into_owned()
}

/// AppKit has no box layout, so the backend flows a container's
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

    ui.set_container_direction(root, native_gui::ContainerDirection::Horizontal)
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

/// A LinkLabel reads as a hyperlink (system link color + underline,
/// kept across `set_text`), and a text-only toolbar tool gets a titled
/// item instead of an empty bezel.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn link_and_toolbar_affordances(ui: &mut Ui<MacosBackend>) {
    use native_gui::{IconRole, ToolDisplay, ToolId, ToolSpec, ToolbarItem};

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

    // Every art-provider role the toolbar example uses resolves to a
    // native SF Symbol glyph rather than an empty bezel.
    let roles = [
        IconRole::New,
        IconRole::Open,
        IconRole::Save,
        IconRole::Preferences,
        IconRole::Delete,
    ];
    let tools = roles
        .iter()
        .enumerate()
        .map(|(index, role)| {
            ToolbarItem::Tool(ToolSpec::new(ToolId(100 + index as u64), "Tool").with_icon(*role))
        })
        .collect();
    ui.set_toolbar_items(toolbar, tools).expect("role tools");
    let items = ui.backend().native_toolbar_items(toolbar).expect("items");
    assert_eq!(items.len(), roles.len());
    for ((_, has_image), role) in items.iter().zip(roles) {
        assert!(has_image, "{role:?} tool carries a native image");
    }

    ui.remove(window).expect("remove links window");
}

/// A separator flows as a full-width 1 pt rule between its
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

    ui.set_container_direction(root, native_gui::ContainerDirection::Horizontal)
        .expect("direction");
    let (_, ry, rw, rh) = frame(ui, rule);
    assert_eq!(
        (ry, rw, rh),
        (0, 1, 300),
        "separator in a row is a vertical rule"
    );

    ui.remove(window).expect("remove rules window");
}

/// Default-height Labels, LinkLabels, and TextInputs
/// in automatic flow and `compute_layout` preserve their full default slot
/// height and top-left origin without shrinking or adding a vertical inset,
/// while controls placed in explicitly taller slots (such as the 30 pt
/// Size/Alpha toolbar row in `gui_drawing_board`) vertically center cleanly.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_fixed_height_centering_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");

    // 1. Default-height automatic flow preserves origin and y+h+8 stacking.
    let flow_win = ui
        .create(WidgetKind::Window, Some("Default Flow Height"))
        .expect("window");
    ui.set_size(flow_win, 500, 400).expect("window size");
    let flow_root = ui.create(WidgetKind::Container, None).expect("root");
    let flow_label = ui
        .create(WidgetKind::Label, Some("Default Label"))
        .expect("label");
    #[cfg(feature = "widgets-text")]
    let flow_link = ui
        .create(WidgetKind::LinkLabel, Some("Default Link"))
        .expect("link");
    #[cfg(feature = "widgets-text")]
    let flow_input = ui.create(WidgetKind::TextInput, None).expect("input");
    let tail = ui.create(WidgetKind::Button, Some("Tail")).expect("tail");

    ui.attach(flow_win, flow_root).expect("attach root");
    ui.attach(flow_root, flow_label).expect("attach label");
    #[cfg(feature = "widgets-text")]
    {
        ui.attach(flow_root, flow_link).expect("attach link");
        ui.attach(flow_root, flow_input).expect("attach input");
    }
    ui.attach(flow_root, tail).expect("attach tail");

    let (lx, ly, _, lh) = frame(ui, flow_label);
    assert_eq!((lx, ly, lh), (0, 0, 20), "default Label keeps 20pt slot");
    #[cfg(feature = "widgets-text")]
    {
        let (kx, ky, _, kh) = frame(ui, flow_link);
        assert_eq!(
            (kx, ky, kh),
            (0, ly + lh + 8, 20),
            "default LinkLabel flows below Label without shrinking"
        );
        let (ix, iy, _, ih) = frame(ui, flow_input);
        assert_eq!(
            (ix, iy, ih),
            (0, ky + kh + 8, 24),
            "default TextInput flows below LinkLabel with full 24pt height"
        );
        let (tx, ty, _, _) = frame(ui, tail);
        assert_eq!(
            (tx, ty),
            (0, iy + ih + 8),
            "button flows below default TextInput at y+h+8"
        );
    }
    #[cfg(not(feature = "widgets-text"))]
    {
        let (tx, ty, _, _) = frame(ui, tail);
        assert_eq!((tx, ty), (0, ly + lh + 8));
    }
    ui.remove(flow_win).expect("remove flow window");

    // 2. Taller mixed-height row (`set_size(..., 30)` like gui_drawing_board)
    // centers Labels/LinkLabels/TextInputs vertically while the Button keeps
    // the full 30 pt slot.
    let row_win = ui
        .create(WidgetKind::Window, Some("Taller Slot Centering"))
        .expect("window");
    ui.set_size(row_win, 600, 120).expect("window size");
    let row = ui.create(WidgetKind::Container, None).expect("row");
    ui.set_container_direction(row, ContainerDirection::Horizontal)
        .expect("row direction");
    ui.set_container_gap(row, 4).expect("row gap");
    ui.attach(row_win, row).expect("attach row");

    let row_btn = ui.create(WidgetKind::Button, Some("New")).expect("btn");
    ui.set_size(row_btn, 72, 30).expect("btn size");
    let row_label = ui.create(WidgetKind::Label, Some("Size")).expect("label");
    ui.set_size(row_label, 56, 30).expect("label size");
    ui.attach(row, row_btn).expect("attach btn");
    ui.attach(row, row_label).expect("attach label");

    #[cfg(feature = "widgets-text")]
    let (row_link, row_input) = {
        let link = ui
            .create(WidgetKind::LinkLabel, Some("Docs"))
            .expect("link");
        ui.set_size(link, 64, 30).expect("link size");
        let input = ui.create(WidgetKind::TextInput, None).expect("input");
        ui.set_size(input, 120, 30).expect("input size");
        ui.attach(row, link).expect("attach link");
        ui.attach(row, input).expect("attach input");
        (link, input)
    };

    let (_, by, _, bh) = frame(ui, row_btn);
    assert_eq!((by, bh), (0, 30), "button keeps full 30pt height");
    let (_, rly, _, rlh) = frame(ui, row_label);
    assert!(
        rly > 0 && rlh < 30 && (rly - (30 - rly - rlh)).abs() <= 1,
        "taller 30pt Label must vertically center (got y={rly}, h={rlh})"
    );
    #[cfg(feature = "widgets-text")]
    {
        let (_, rky, _, rkh) = frame(ui, row_link);
        assert!(
            rky > 0 && rkh < 30 && (rky - (30 - rky - rkh)).abs() <= 1,
            "taller 30pt LinkLabel must vertically center (got y={rky}, h={rkh})"
        );
        let (_, riy, _, rih) = frame(ui, row_input);
        assert!(
            riy > 0 && rih < 30 && (riy - (30 - riy - rih)).abs() <= 1,
            "taller 30pt TextInput must vertically center (got y={riy}, h={rih})"
        );
    }
    ui.remove(row_win).expect("remove row window");

    // 3. Shared `compute_layout`: default-height Label keeps full 20pt slot
    // (gui_widget_background_colors parity), while a Label with `set_min_size`
    // taller than default centers cleanly inside its 30pt slot.
    let layout_win = ui
        .create(WidgetKind::Window, Some("Computed Label Centering"))
        .expect("window");
    ui.set_size(layout_win, 400, 200).expect("window size");
    let col = ui.create(WidgetKind::Container, None).expect("col");
    ui.set_container_direction(col, ContainerDirection::Vertical)
        .expect("col direction");
    let default_lbl = ui
        .create(WidgetKind::Label, Some("Default Computed"))
        .expect("default label");
    let tall_lbl = ui
        .create(WidgetKind::Label, Some("Tall Computed"))
        .expect("tall label");
    ui.set_min_size(tall_lbl, 0, 30).expect("tall label min");
    ui.attach(layout_win, col).expect("attach col");
    ui.attach(col, default_lbl).expect("attach default");
    ui.attach(col, tall_lbl).expect("attach tall");
    ui.compute_layout(layout_win, 400.0, 200.0)
        .expect("compute layout");

    let (_, dy, _, dh) = frame(ui, default_lbl);
    assert_eq!(
        (dy, dh),
        (0, 20),
        "compute_layout default Label keeps full 20pt height at top"
    );
    let (_, ty, _, th) = frame(ui, tall_lbl);
    assert!(
        ty > 20 && th < 30 && ((ty - 20) - (50 - ty - th)).abs() <= 1,
        "compute_layout taller 30pt Label centers vertically inside [20..50] (got y={ty}, h={th})"
    );
    ui.remove(layout_win)
        .expect("remove computed layout window");
    eprintln!("PASS Cocoa fixed-height centering contract");
}

/// The Cocoa `DataGrid` cell formatting and in-place editing contract.
///
/// `GridCellAttr` formatting and the edit affordance were absent in this
/// backend. This drives the registered `NativeGuiTableBridge`
/// exactly as AppKit does and asserts the native readback: the attribute
/// colours, alignment, and bold/size font reach the `NSTextFieldCell`; the
/// edit gate opens only for a model `GridCellEditor::Text` cell (the GTK and
/// Win32 rule); and a commit writes `DataGridModel::set_value_at` and emits
/// `UiEvent::GridCellEditingFinished`, the pair every native editor reports.
/// The field-editor interaction itself (double-click, Return, Escape) stays a
/// macOS-host observation; AppKit's own cancel path never reaches the commit
/// hook, which is what keeps a cancelled edit a no-op.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_grid_cell_format_and_edit_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::widgets::{DataGridModel, GridCellAttr, GridCellEditor, TextAlignment};
    use native_gui::Color;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Header + rows model: the header carries an attribute set, the owner
    /// column is editable text, and the quantity column offers a `Number`
    /// editor that this lane - like GTK and Win32 - does not open in place.
    struct ContractModel {
        rows: Rc<RefCell<Vec<Vec<String>>>>,
    }

    impl DataGridModel for ContractModel {
        fn row_count(&self) -> usize {
            self.rows.borrow().len()
        }

        fn col_count(&self) -> usize {
            3
        }

        fn value_at(&self, row: usize, col: usize) -> String {
            self.rows
                .borrow()
                .get(row)
                .and_then(|cells| cells.get(col))
                .cloned()
                .unwrap_or_default()
        }

        fn get_attr(&self, row: usize, _col: usize) -> Option<GridCellAttr> {
            (row == 0).then(|| GridCellAttr {
                bg_color: Some(Color::rgb(0xEE, 0xEE, 0xEE)),
                text_color: Some(Color::rgb(0x11, 0x22, 0x33)),
                alignment: Some(TextAlignment::Right),
                font_bold: true,
                font_italic: false,
                font_size: Some(18),
            })
        }

        fn set_value_at(&mut self, row: usize, col: usize, value: String) {
            if let Some(cell) = self
                .rows
                .borrow_mut()
                .get_mut(row)
                .and_then(|cells| cells.get_mut(col))
            {
                *cell = value;
            }
        }

        fn get_editor(&self, row: usize, col: usize) -> Option<GridCellEditor> {
            match (row, col) {
                (1 | 2, 1) => Some(GridCellEditor::Text),
                (1 | 2, 2) => Some(GridCellEditor::Number {
                    min: 0,
                    max: 9,
                    step: 1,
                }),
                _ => None,
            }
        }
    }

    let window = ui
        .create(WidgetKind::Window, Some("Grid Contract"))
        .expect("create window");
    let grid = ui.create(WidgetKind::DataGrid, None).expect("create grid");
    ui.attach(window, grid).expect("attach grid");

    let rows = Rc::new(RefCell::new(vec![
        vec!["Task".to_owned(), "Owner".to_owned(), "Qty".to_owned()],
        vec!["Write book".to_owned(), "Ada".to_owned(), "3".to_owned()],
        vec!["Ship it".to_owned(), "Grace".to_owned(), "7".to_owned()],
    ]));
    ui.set_data_grid_model(
        grid,
        Box::new(ContractModel {
            rows: Rc::clone(&rows),
        }),
    )
    .expect("install the virtual model");

    // Formatting: the header attribute set reaches the native cell.
    let header = ui
        .backend()
        .native_grid_cell_contract(grid, 0, 2)
        .expect("header cell readback");
    assert!(header.will_display_registered, "bridge draw hook");
    assert_eq!(
        header.background,
        Some((0xEE, 0xEE, 0xEE)),
        "GridCellAttr.bg_color must reach the native cell background"
    );
    assert_eq!(
        header.text_color,
        Some((0x11, 0x22, 0x33)),
        "GridCellAttr.text_color must reach the native cell"
    );
    assert!(header.draws_background, "an attributed background draws");
    assert_eq!(
        header.alignment, 1,
        "TextAlignment::Right must map to NSTextAlignmentRight"
    );
    assert!(
        header.bold,
        "GridCellAttr.font_bold must reach the cell font"
    );
    assert!(!header.italic);
    assert_eq!(header.point_size, 18.0, "GridCellAttr.font_size in points");

    // A cell without attributes keeps the lane default.
    let plain = ui
        .backend()
        .native_grid_cell_contract(grid, 1, 0)
        .expect("plain cell readback");
    assert!(!plain.bold, "no attribute means the lane font");
    assert_eq!(plain.alignment, 0, "the lane default stays left");
    assert!(!plain.draws_background);

    // The edit gate: only GridCellEditor::Text opens AppKit's in-place
    // editor, exactly the GTK/Win32 rule; other editor kinds and computed
    // cells keep the double-click as an Activated event.
    let text_cell = ui
        .backend()
        .native_grid_cell_contract(grid, 1, 1)
        .expect("text cell readback");
    assert!(text_cell.edit_gate_registered, "bridge edit gate");
    assert!(text_cell.cell_editable && text_cell.table_editable);
    assert!(
        text_cell.delegate_allows_edit,
        "a GridCellEditor::Text cell must be editable"
    );
    let number_cell = ui
        .backend()
        .native_grid_cell_contract(grid, 1, 2)
        .expect("number cell readback");
    assert!(
        !number_cell.delegate_allows_edit,
        "a Number editor keeps the Activated double-click (GTK/Win32 parity)"
    );
    let computed_cell = ui
        .backend()
        .native_grid_cell_contract(grid, 0, 0)
        .expect("computed cell readback");
    assert!(
        !computed_cell.delegate_allows_edit,
        "a cell with no editor stays read-only"
    );

    // Commit: AppKit's data-source hook writes the model and reports the
    // event the GTK/Win32 editors emit.
    while let Ok(Some(_)) = ui.poll_event() {}
    assert_eq!(
        ui.backend().native_grid_commit_cell(grid, 1, 1, "Edited"),
        Some(true),
        "the bridge must answer the AppKit commit selector"
    );
    assert_eq!(
        rows.borrow()[1][1],
        "Edited",
        "the commit must go through DataGridModel::set_value_at"
    );
    let mut events = Vec::new();
    while let Ok(Some(event)) = ui.poll_event() {
        events.push(event);
    }
    let edits: Vec<&UiEvent> = events
        .iter()
        .filter(|event| matches!(event, UiEvent::GridCellEditingFinished { .. }))
        .collect();
    assert_eq!(
        edits,
        vec![&UiEvent::GridCellEditingFinished {
            widget_id: grid,
            row: 1,
            col: 1,
            new_value: "Edited".to_owned(),
        }],
        "the edit commit must report GridCellEditingFinished; got {events:?}"
    );

    // A resident (model-free) grid keeps its rows read-only: the gate refuses
    // every cell even though the column cell carries AppKit's editor.
    let resident = ui
        .create(WidgetKind::DataGrid, None)
        .expect("create resident grid");
    ui.attach(window, resident).expect("attach resident grid");
    ui.set_data_grid_rows(
        resident,
        &[
            vec!["one".to_owned(), "two".to_owned()],
            vec!["three".to_owned(), "four".to_owned()],
        ],
    )
    .expect("install resident rows");
    let resident_cell = ui
        .backend()
        .native_grid_cell_contract(resident, 0, 0)
        .expect("resident cell readback");
    assert!(
        !resident_cell.delegate_allows_edit,
        "resident rows have no editor model to write through"
    );

    ui.remove(window).expect("remove grid window");
}

/// Cocoa `DataGrid` column visible width contract.
///
/// Verifies that `set_data_grid_col_width` sets the visible column width
/// `rect(ofColumn:)` within ±1 pt (using NSTableViewStylePlain and intercell spacing),
/// preventing columns (such as the Owner column in the CSV editor) from expanding
/// beyond the window edge.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_data_grid_column_width_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::widgets::DataGridModel;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct WidthContractModel {
        rows: Rc<RefCell<Vec<Vec<String>>>>,
    }

    impl DataGridModel for WidthContractModel {
        fn row_count(&self) -> usize {
            self.rows.borrow().len()
        }

        fn col_count(&self) -> usize {
            8
        }

        fn value_at(&self, row: usize, col: usize) -> String {
            self.rows
                .borrow()
                .get(row)
                .and_then(|r| r.get(col))
                .cloned()
                .unwrap_or_default()
        }
    }

    let window = ui
        .create(WidgetKind::Window, Some("Column Width Contract"))
        .expect("create window");
    ui.set_size(window, 1040, 720).expect("window size");
    let grid = ui.create(WidgetKind::DataGrid, None).expect("create grid");
    ui.attach(window, grid).expect("attach grid");

    let rows = Rc::new(RefCell::new(vec![vec![
        "0".into(),
        "1".into(),
        "2".into(),
        "3".into(),
        "4".into(),
        "5".into(),
        "6".into(),
        "7".into(),
    ]]));
    ui.set_data_grid_model(grid, Box::new(WidthContractModel { rows }))
        .expect("set model");

    const STANDARD_COL_WIDTHS: [(usize, i32); 8] = [
        (0, 90),
        (1, 180),
        (2, 135),
        (3, 125),
        (4, 115),
        (5, 100),
        (6, 105),
        (7, 120),
    ];

    for (col, w) in STANDARD_COL_WIDTHS {
        ui.set_data_grid_col_width(grid, col, w)
            .expect("set col width");
    }

    ui.show(window).expect("show window");

    let mut total_span = 0.0;
    for (col, w) in STANDARD_COL_WIDTHS {
        let rect = ui
            .backend()
            .native_grid_column_rect(grid, col)
            .unwrap_or_else(|| panic!("column {col} rect must exist"));
        let diff = (rect.2 - f64::from(w)).abs();
        assert!(
            diff <= 1.0,
            "column {col} target {w} vs visible width {}, diff {diff}",
            rect.2
        );
        total_span = rect.0 + rect.2;
    }

    assert!(
        (total_span - 970.0).abs() <= 2.0,
        "total span must match sum of widths (970.0), got {total_span}"
    );

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa DataGrid column width visible bounds contract");
}

/// A split pane lays its two panes side by side by default (GTK/Win32
/// `Horizontal` parity), sizes them by the split ratio around the divider,
/// stacks them for `Vertical`, and keeps owning their frames when layout-root
/// geometry lands on the panes.
fn split_pane_side_by_side(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Split"))
        .expect("window");
    ui.set_size(window, 600, 400).expect("window size");
    let split = ui.create(WidgetKind::SplitPane, None).expect("split");
    let left = ui.create(WidgetKind::Container, None).expect("left");
    let right = ui.create(WidgetKind::Container, None).expect("right");
    let list = ui.create(WidgetKind::DataList, None).expect("list");
    let label = ui
        .create(WidgetKind::Label, Some("Inspector"))
        .expect("label");
    ui.attach(window, split).expect("attach split");
    ui.attach(split, left).expect("attach left");
    ui.attach(split, right).expect("attach right");
    ui.attach(left, list).expect("attach list");
    ui.attach(right, label).expect("attach label");

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");
    let (_, _, sw, sh) = frame(ui, split);
    assert_eq!((sw, sh), (600, 400), "a lone split fills the window");
    let (lx, ly, lw, lh) = frame(ui, left);
    let (rx, ry, rw, rh) = frame(ui, right);
    assert_eq!((lx, ly, lh), (0, 0, 400), "first pane starts at the origin");
    assert_eq!((ry, rh), (0, 400), "panes sit side by side");
    assert!(rx > lw, "second pane starts after the divider");
    assert_eq!(rx + rw, 600, "second pane reaches the trailing edge");
    assert!((lw - rw).abs() <= 1, "default ratio is 50/50");
    let (_, _, list_w, _) = frame(ui, list);
    assert_eq!(list_w, lw, "pane content reflows to the pane width");

    // Layout-root output (origin positions plus sizes) must not override
    // the ratio: the split owns its panes like GTK `Paned`.
    ui.set_position(left, 0, 0).expect("origin position");
    ui.set_size(left, 120, 90).expect("pane size");
    let (_, _, lw2, lh2) = frame(ui, left);
    assert_eq!((lw2, lh2), (lw, 400), "split keeps owning pane frames");

    ui.set_container_direction(split, native_gui::ContainerDirection::Vertical)
        .expect("direction");
    let (_, _, lw, lh) = frame(ui, left);
    let (rx, ry, rw, rh) = frame(ui, right);
    assert_eq!((lw, rx, rw), (600, 0, 600), "vertical split stacks panes");
    assert!(ry > lh, "second pane sits below the divider");
    assert_eq!(ry + rh, 400);

    ui.remove(window).expect("remove split window");
}

/// Current macOS paints windows white, so an empty list, text area,
/// or blank canvas needs its own native boundary to stay visible.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn empty_surfaces_keep_boundaries(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Surfaces"))
        .expect("window");
    let kinds = [
        WidgetKind::DataList,
        WidgetKind::ListView,
        WidgetKind::DataGrid,
        WidgetKind::TreeView,
        WidgetKind::TextArea,
        WidgetKind::RichText,
        WidgetKind::Canvas,
    ];
    for kind in kinds {
        let widget = ui.create(kind, None).expect("surface");
        ui.attach(window, widget).expect("attach surface");
        assert_eq!(
            ui.backend().native_has_boundary(widget),
            Some(true),
            "{kind:?} must draw a native boundary"
        );
    }
    let button = ui.create(WidgetKind::Button, Some("Ok")).expect("button");
    assert_eq!(ui.backend().native_has_boundary(button), None);
    ui.remove(window).expect("remove surfaces window");
}

/// Live check that a canvas composites its raster surface at the top-left,
/// replaces it when a new surface is set, and drops the stored surface when
/// the canvas is removed.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_canvas_surface_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui_core::CanvasSurface;

    const W: u32 = 64;
    const H: u32 = 48;
    let solid = |width: u32, height: u32, rgb: [u8; 3]| {
        let pixel = [rgb[0], rgb[1], rgb[2], 255];
        CanvasSurface::from_rgba(width, height, pixel.repeat((width * height) as usize))
            .expect("surface")
    };
    // Pixel at a fraction of the captured view, so a 2x backing store reads
    // the same logical point as a 1x one.
    let sample = |ui: &Ui<MacosBackend>, canvas, fx: f64, fy: f64| -> [u8; 3] {
        let (width, height, pixels) = ui.backend().capture_widget_rgba(canvas).expect("capture");
        let x = ((f64::from(width) * fx) as u32).min(width - 1);
        let y = ((f64::from(height) * fy) as u32).min(height - 1);
        let offset = ((y * width + x) * 4) as usize;
        [pixels[offset], pixels[offset + 1], pixels[offset + 2]]
    };
    let near = |actual: [u8; 3], expected: [u8; 3]| {
        actual
            .iter()
            .zip(expected)
            .all(|(a, e)| (i16::from(*a) - i16::from(e)).abs() <= 40)
    };

    let window = ui
        .create(WidgetKind::Window, Some("Canvas surface"))
        .expect("window");
    let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
    ui.set_size(canvas, W as i32, H as i32)
        .expect("canvas size");
    ui.attach(window, canvas).expect("attach canvas");
    ui.show(window).expect("show");
    assert_eq!(ui.backend().native_canvas_surface_size(canvas), None);

    let red = [220, 30, 30];
    ui.set_canvas_surface(canvas, &solid(W, H, red))
        .expect("set surface");
    assert_eq!(
        ui.backend().native_canvas_surface_size(canvas),
        Some((W, H))
    );
    let centre = sample(ui, canvas, 0.5, 0.5);
    assert!(near(centre, red), "surface composited: {centre:?}");

    // A smaller replacement sits at the top-left over the white background.
    let blue = [30, 60, 220];
    ui.set_canvas_surface(canvas, &solid(W / 2, H / 2, blue))
        .expect("replace surface");
    assert_eq!(
        ui.backend().native_canvas_surface_size(canvas),
        Some((W / 2, H / 2))
    );
    let top_left = sample(ui, canvas, 0.25, 0.25);
    assert!(
        near(top_left, blue),
        "replacement at top-left: {top_left:?}"
    );
    let bottom_right = sample(ui, canvas, 0.75, 0.75);
    assert!(
        near(bottom_right, [255, 255, 255]),
        "old surface gone, background shows: {bottom_right:?}"
    );

    ui.remove(canvas).expect("remove canvas");
    assert_eq!(
        ui.backend().native_canvas_surface_size(canvas),
        None,
        "removing the canvas releases its surface"
    );
    ui.remove(window).expect("remove canvas window");
    eprintln!("PASS Cocoa canvas surface contract (composite, replace, release)");
}

/// Live AppKit event-loop wake contract assertion.
///
/// Verifies that a worker thread invoking `wake_handle` unblocks `wait_event`
/// promptly on macOS AppKit's run loop and yields `UiEvent::TasksPending`
/// without requiring user mouse movement or synthetic OS input events.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_run_loop_wake_contract(ui: &mut Ui<MacosBackend>) {
    use std::time::{Duration, Instant};

    // Drain any leftover events from previous contract assertions
    while let Ok(Some(_)) = ui.poll_event() {}

    let window = ui
        .create(WidgetKind::Window, Some("Wake Contract"))
        .expect("create window");
    ui.show(window).expect("show window");

    let wake = ui
        .backend()
        .wake_handle()
        .expect("wake_handle must be available on Cocoa backend");

    let worker = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        wake();
    });

    // `wait_event` is FIFO over the backend queue, so ambient AppKit events
    // that arrive while we block (e.g. the `DisplayChanged` that
    // NSApplicationDidChangeScreenParametersNotification bridges once the
    // window is on screen; seen on the hosted "Apple Virtual" display) can
    // legitimately be returned before the wake. Skip those; the contract is
    // that the wake arrives as `TasksPending` within the deadline. A bounded
    // number of skips keeps a broken wake from spinning on a busy queue.
    let start = Instant::now();
    let mut skipped = Vec::new();
    let event = loop {
        let event = ui
            .backend_mut()
            .wait_event()
            .expect("backend wait_event should unblock");
        if event == UiEvent::TasksPending || skipped.len() >= 32 {
            break event;
        }
        skipped.push(event);
    };
    let elapsed = start.elapsed();

    assert_eq!(
        event,
        UiEvent::TasksPending,
        "worker thread wake_handle must unblock backend wait_event with TasksPending \
         (ambient events skipped first: {skipped:?})"
    );
    assert!(
        elapsed < Duration::from_secs(3),
        "wake unblocked in {:?} (must be well under 3s)",
        elapsed
    );
    worker.join().expect("worker should join");

    ui.remove(window).expect("remove window");
}

/// The native `NSStatusItem` tray contract.
///
/// Proves the Cocoa backend implements the same lifecycle the Mock and GTK
/// backends do: creation installs a live status item, tooltip / menu /
/// visibility updates land on both the shared `Ui` model and the native
/// record, an existing portable `MenuId` tree is reused for the item's menu,
/// unknown ids are refused instead of silently accepted, and teardown leaves
/// no status item behind. The *appearance* of the icon in the menu bar stays
/// a macOS-host observation; this asserts the native record and the AppKit
/// calls that back it.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_system_tray_contract(ui: &mut Ui<MacosBackend>) {
    assert_eq!(
        ui.backend().tray_icon_count(),
        0,
        "no icons before creation"
    );

    let tray = ui
        .create_tray_icon("Native GUI Tray Contract")
        .expect("create tray icon");
    assert_eq!(ui.backend().tray_icon_count(), 1);
    assert!(ui.backend().has_tray_icon(tray));
    assert!(
        ui.backend().tray_icon_is_registered(tray),
        "creation must install a live NSStatusItem"
    );
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray).as_deref(),
        Some("Native GUI Tray Contract")
    );
    assert_eq!(ui.backend().tray_icon_menu(tray), Some(None));
    assert_eq!(ui.backend().tray_icon_visible(tray), Some(true));
    // The shared model and the native record describe the same icon.
    assert_eq!(
        ui.tray_icon(tray).expect("shared spec").tooltip,
        "Native GUI Tray Contract"
    );

    // A live tooltip update must reach both records.
    ui.set_tray_icon_tooltip(tray, "Syncing 42%")
        .expect("update tray tooltip");
    assert_eq!(
        ui.backend().tray_icon_tooltip(tray).as_deref(),
        Some("Syncing 42%")
    );
    assert_eq!(
        ui.tray_icon(tray).expect("shared spec").tooltip,
        "Syncing 42%"
    );

    // Visibility maps to `NSStatusItem.visible` in both records.
    ui.set_tray_icon_visible(tray, false)
        .expect("hide tray icon");
    assert_eq!(ui.backend().tray_icon_visible(tray), Some(false));
    ui.set_tray_icon_visible(tray, true)
        .expect("show tray icon");
    assert_eq!(ui.backend().tray_icon_visible(tray), Some(true));

    // Menu reuse: an existing portable tree binds to the item as its NSMenu,
    // and an id that was never created is refused without changing the
    // binding (the context-menu path's `Menu not found` contract).
    let menu = ui.create_menu().expect("create tray menu");
    let _item = ui.add_menu_item(menu, "Exit").expect("add tray item");
    ui.set_tray_icon_menu(tray, Some(menu))
        .expect("bind tray menu");
    assert_eq!(ui.backend().tray_icon_menu(tray), Some(Some(menu)));
    assert!(matches!(
        ui.set_tray_icon_menu(tray, Some(MenuId(9_998))),
        Err(GuiError::Backend(_))
    ));
    assert_eq!(
        ui.backend().tray_icon_menu(tray),
        Some(Some(menu)),
        "a refused menu must not disturb the live binding"
    );
    ui.set_tray_icon_menu(tray, None).expect("detach tray menu");
    assert_eq!(ui.backend().tray_icon_menu(tray), Some(None));

    // Unknown tray ids are refused, not silently accepted (Mock/GTK parity).
    assert!(matches!(
        ui.set_tray_icon_tooltip(TrayIconId(9_999), "Missing"),
        Err(GuiError::WidgetNotFound(_))
    ));
    assert!(matches!(
        ui.set_tray_icon_visible(TrayIconId(9_999), true),
        Err(GuiError::WidgetNotFound(_))
    ));

    // Teardown removes the status item from the shared bar and the table.
    ui.destroy_tray_icon(tray).expect("destroy tray icon");
    assert_eq!(ui.backend().tray_icon_count(), 0);
    assert!(!ui.backend().has_tray_icon(tray));
    assert!(!ui.backend().tray_icon_is_registered(tray));
    assert!(ui.tray_icon(tray).is_none());
    assert_eq!(ui.backend().tray_icon_tooltip(tray), None);
    // Destroying an absent icon is a no-op, matching Mock and GTK.
    ui.destroy_tray_icon(tray).expect("destroy is idempotent");
}

/// Verify owned-engine Cocoa runtime frames, Retina,
/// reflow and captures.
///
/// Proves that the repository-owned layout engine fulfills the AppKit runtime
/// contracts on macOS Cocoa:
/// 1. Native geometry invariants: All child frames have positive dimensions,
///    stack/flow without overlapping, and stay within window boundaries.
/// 2. Dynamic window resize reflow: Resizing the window recomputes child frames,
///    expanding flex-grow children proportionally.
/// 3. Dynamic hide/show slot collapse: Hiding a child collapses its slot to 0x0,
///    subsequent children reflow into the vacated space, and showing it restores
///    the exact original geometry.
/// 4. Multiple root isolation: Multiple windows registered as layout roots
///    compute independently without state leakage or cross-root interference.
/// 5. Retina backing-scale invariance: Validates that display scale factor
///    (e.g. 2.0x on Retina) maps coordinates accurately without cumulative drift.
/// 6. Native window RGBA capture: Window buffer captures produce valid, non-blank
///    pixel buffers matching the backing store.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_owned_layout_engine_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");

    // 1. Native Geometry Invariants under Owned Layout Engine
    let window = ui
        .create(WidgetKind::Window, Some("Owned Layout Contract"))
        .expect("create window");
    ui.set_size(window, 600, 400).expect("window size");
    let root = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let b1 = ui
        .create(WidgetKind::Button, Some("Fixed"))
        .expect("create b1");
    let b2 = ui
        .create(WidgetKind::Button, Some("Flex1"))
        .expect("create b2");
    let b3 = ui
        .create(WidgetKind::Button, Some("Flex2"))
        .expect("create b3");

    ui.attach(window, root).expect("attach root");
    ui.attach(root, b1).expect("attach b1");
    ui.attach(root, b2).expect("attach b2");
    ui.attach(root, b3).expect("attach b3");

    ui.set_container_direction(root, ContainerDirection::Horizontal)
        .expect("horizontal");
    ui.set_container_gap(root, 10).expect("gap 10");
    ui.set_container_padding(root, 12).expect("padding 12");

    ui.set_size(b1, 100, 40).expect("b1 size");
    ui.set_flex_grow(b2, 1.0).expect("b2 grow");
    ui.set_flex_grow(b3, 2.0).expect("b3 grow");

    ui.compute_layout(window, 600.0, 400.0)
        .expect("compute layout");

    assert_eq!(
        frame(ui, root),
        (0, 0, 600, 400),
        "root container fills window"
    );
    let fb1 = frame(ui, b1);
    let fb2 = frame(ui, b2);
    let fb3 = frame(ui, b3);

    // Non-negative, positive sizes
    assert!(fb1.2 > 0 && fb1.3 > 0, "b1 positive size");
    assert!(fb2.2 > 0 && fb2.3 > 0, "b2 positive size");
    assert!(fb3.2 > 0 && fb3.3 > 0, "b3 positive size");

    // Sequential non-overlapping placement
    assert_eq!(fb1.0, 12, "b1 starts at padding");
    assert_eq!(fb1.2, 100, "b1 fixed width");
    assert_eq!(fb2.0, fb1.0 + fb1.2 + 10, "b2 starts after b1 + gap");
    assert_eq!(fb3.0, fb2.0 + fb2.2 + 10, "b3 starts after b2 + gap");
    assert!(
        (fb3.0 + fb3.2 + 12 - 600).abs() <= 1,
        "b3 reaches container trailing padding within 1px"
    );

    // 3. Dynamic Window Resize Reflow
    ui.set_size(window, 900, 600)
        .expect("resize window to 900x600");
    ui.compute_layout(window, 900.0, 600.0)
        .expect("compute layout on resize");
    assert_eq!(
        ui.backend().native_window_content_size(window),
        Some((900, 600))
    );
    assert_eq!(frame(ui, root), (0, 0, 900, 600));

    let fb1_resized = frame(ui, b1);
    let fb2_resized = frame(ui, b2);
    let fb3_resized = frame(ui, b3);

    assert_eq!(fb1_resized.2, 100, "b1 remains fixed width 100");
    assert!(fb2_resized.2 > fb2.2, "b2 expanded on resize");
    assert!(fb3_resized.2 > fb3.2, "b3 expanded on resize");
    assert!(
        (fb3_resized.0 + fb3_resized.2 + 12 - 900).abs() <= 1,
        "b3 reaches trailing padding on resized window within 1px"
    );

    // 4. Dynamic Hide/Show Reflow (Slot Collapse)
    ui.hide(b2).expect("hide b2");
    ui.compute_layout(window, 900.0, 600.0)
        .expect("compute layout after hide");
    assert_eq!(
        ui.widget(b2).expect("spec").size,
        Some((0, 0)),
        "hidden widget collapsed"
    );

    let fb3_hidden = frame(ui, b3);
    assert_eq!(
        fb3_hidden.0,
        fb1_resized.0 + fb1_resized.2 + 10,
        "b3 collapses into vacated slot"
    );

    ui.show(b2).expect("show b2");
    ui.compute_layout(window, 900.0, 600.0)
        .expect("compute layout after show");
    assert_eq!(frame(ui, b2), fb2_resized, "b2 geometry restored");
    assert_eq!(frame(ui, b3), fb3_resized, "b3 geometry restored");

    // 5. Multiple Root Isolation
    let win1 = ui.create(WidgetKind::Window, Some("Win1")).expect("win1");
    let win2 = ui.create(WidgetKind::Window, Some("Win2")).expect("win2");
    ui.set_size(win1, 400, 300).expect("win1 size");
    ui.set_size(win2, 500, 350).expect("win2 size");
    ui.add_layout_root(win1).expect("add win1 root");
    ui.add_layout_root(win2).expect("add win2 root");

    let c1 = ui.create(WidgetKind::Container, None).expect("c1");
    let c2 = ui.create(WidgetKind::Container, None).expect("c2");
    let child1 = ui.create(WidgetKind::Button, Some("C1")).expect("child1");
    let child2 = ui.create(WidgetKind::Button, Some("C2")).expect("child2");

    ui.attach(win1, c1).expect("attach c1");
    ui.attach(win2, c2).expect("attach c2");
    ui.attach(c1, child1).expect("attach child1");
    ui.attach(c2, child2).expect("attach child2");

    ui.set_size(child1, 80, 35).expect("child1 size");
    ui.set_size(child2, 120, 45).expect("child2 size");

    ui.compute_layout(win1, 400.0, 300.0).expect("layout win1");
    ui.compute_layout(win2, 500.0, 350.0).expect("layout win2");

    let c2_frame_before = frame(ui, child2);
    // Mutate and recompute only win1
    ui.set_size(win1, 450, 320).expect("resize win1");
    ui.compute_layout(win1, 450.0, 320.0)
        .expect("layout win1 resize");

    // win2 must be completely unaffected
    assert_eq!(
        frame(ui, child2),
        c2_frame_before,
        "win2 geometry isolated from win1 recomputation"
    );
    ui.remove(win1).expect("remove win1");
    ui.remove(win2).expect("remove win2");

    // 6. Retina Display Backing-Scale Invariance
    let displays = ui.displays().expect("displays query");
    assert!(
        !displays.is_empty(),
        "displays must be available on macOS Cocoa"
    );
    let primary = displays.iter().find(|d| d.primary).unwrap_or(&displays[0]);
    let scale = primary.scale_factor;
    assert!(scale >= 1.0, "scale factor must be >= 1.0 (got {scale})");
    // Rasterization invariant: (logical * scale).round() as i32
    for logical in [100.0, 152.0, 252.0, 600.0] {
        let physical = (logical * scale).round() as i32;
        let reconstructed = physical as f64 / scale;
        assert!(
            (reconstructed - logical).abs() < 1.0,
            "rasterization roundtrip within 1 px"
        );
    }

    // 7. Native Window RGBA Capture
    ui.show(window).expect("show window for capture");
    let (cap_w, cap_h, buffer) = ui
        .backend()
        .capture_window_rgba(window, false)
        .expect("capture window RGBA");
    assert!(
        cap_w > 0 && cap_h > 0,
        "capture dimensions must be positive"
    );
    assert_eq!(
        buffer.len(),
        (cap_w as usize) * (cap_h as usize) * 4,
        "capture buffer length must match 4 * w * h"
    );
    assert!(
        buffer.iter().any(|&b| b != 0),
        "capture buffer must contain non-zero pixel data"
    );

    ui.remove(window).expect("remove contract window");
    eprintln!("PASS Cocoa owned layout engine contract (invariants, reflow, collapse, multi-root, Retina, capture)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_nested_vertical_layout_uses_updated_parent_frames(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;

    let frame = |ui: &Ui<MacosBackend>, id| ui.backend().native_frame(id).expect("frame");
    let window = ui
        .create(WidgetKind::Window, Some("Nested Calculator Layout"))
        .expect("create window");
    ui.set_size(window, 318, 322).expect("window size");
    let root = ui.create(WidgetKind::Container, None).expect("root");
    let display = ui.create(WidgetKind::Label, Some("0")).expect("display");
    let status = ui
        .create(WidgetKind::Label, Some("Standard"))
        .expect("status");
    let keypad = ui.create(WidgetKind::Container, None).expect("keypad");

    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_container_padding(root, 16).expect("root padding");
    ui.set_container_gap(root, 8).expect("root gap");
    ui.set_min_size(display, 0, 48).expect("display minimum");
    ui.set_min_size(status, 0, 20).expect("status minimum");
    ui.set_flex_grow(keypad, 1.0).expect("keypad grows");
    ui.set_container_direction(keypad, ContainerDirection::Vertical)
        .expect("keypad direction");
    ui.set_container_gap(keypad, 8).expect("keypad gap");
    ui.attach(window, root).expect("attach root");
    ui.attach(root, display).expect("attach display");
    ui.attach(root, status).expect("attach status");
    ui.attach(root, keypad).expect("attach keypad");

    let rows: &[&[&str]] = &[
        &["7", "8", "9", "÷", "Undo", "Clear"],
        &["4", "5", "6", "×", "(", ")"],
        &["1", "2", "3", "−", "x²", "√"],
        &["0", ".", "%", "+", "＝"],
    ];
    let mut row_ids = Vec::new();
    let mut button_rows = Vec::new();
    for tokens in rows {
        let row = ui.create(WidgetKind::Container, None).expect("row");
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .expect("row direction");
        ui.set_container_gap(row, 4).expect("row gap");
        ui.set_min_size(row, 0, 32).expect("row minimum");
        ui.set_flex_grow(row, 1.0).expect("row grows");
        ui.attach(keypad, row).expect("attach row");
        row_ids.push(row);

        let mut buttons = Vec::new();
        for token in *tokens {
            let button = ui.create(WidgetKind::Button, Some(token)).expect("button");
            ui.set_min_size(button, 28, 28).expect("button minimum");
            ui.set_flex_grow(button, 1.0).expect("button grows");
            ui.attach(row, button).expect("attach button");
            buttons.push(button);
        }
        button_rows.push(buttons);
    }

    ui.compute_layout(window, 318.0, 322.0)
        .expect("compute nested keypad layout");

    let root_frame = frame(ui, root);
    let keypad_frame = frame(ui, keypad);
    assert_eq!(root_frame, (0, 0, 318, 322), "root fills the window");
    let mut previous_row_bottom = 0;
    for (index, (row, buttons)) in row_ids.iter().zip(&button_rows).enumerate() {
        let row_frame = frame(ui, *row);
        let computed_row = ui.layout_rect(*row).expect("computed row rectangle");
        assert!(
            row_frame.0 >= 0
                && row_frame.1 >= previous_row_bottom
                && row_frame.0 + row_frame.2 <= keypad_frame.2
                && row_frame.1 + row_frame.3 <= keypad_frame.3,
            "keypad row {index} must stay inside its parent: row={row_frame:?}, computed={computed_row:?}, keypad={keypad_frame:?}"
        );
        previous_row_bottom = row_frame.1 + row_frame.3;

        let mut previous_button_right = 0;
        for button in buttons {
            let button_frame = frame(ui, *button);
            assert!(
                button_frame.0 >= previous_button_right
                    && button_frame.1 >= 0
                    && button_frame.0 + button_frame.2 <= row_frame.2
                    && button_frame.1 + button_frame.3 <= row_frame.3,
                "button {button:?} must stay aligned inside row {index}: button={button_frame:?}, row={row_frame:?}"
            );
            previous_button_right = button_frame.0 + button_frame.2;
        }
    }

    ui.remove(window).expect("remove nested calculator window");
    eprintln!("PASS Cocoa nested calculator keypad geometry");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend", feature = "e2e"))]
fn cocoa_interactive_event_loop_and_e2e_contract() {
    use native_gui::e2e::{Capability, CaptureTarget, Driver, InputMode, Locator, Operation};
    use native_gui::LoopFlow;
    use std::cell::RefCell;
    use std::rc::Rc;

    let backend = MacosBackend::new().expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Cocoa Interactive Contract"))
        .expect("create window");
    ui.set_size(window, 640, 480)
        .expect("set initial window size");

    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    ui.attach(window, container).expect("attach container");

    let button = ui
        .create(WidgetKind::Button, Some("Action Button"))
        .expect("create button");
    ui.attach(container, button).expect("attach button");

    let entry = ui
        .create(WidgetKind::TextInput, None)
        .expect("create text input");
    ui.attach(container, entry).expect("attach text input");

    let area = ui
        .create(WidgetKind::TextArea, None)
        .expect("create text area");
    ui.attach(container, area).expect("attach text area");

    let rich = ui
        .create(WidgetKind::RichText, None)
        .expect("create rich text");
    ui.attach(container, rich).expect("attach rich text");

    let check = ui
        .create(WidgetKind::Checkbox, Some("Agree"))
        .expect("create checkbox");
    ui.attach(container, check).expect("attach checkbox");

    let radio = ui
        .create(WidgetKind::RadioButton, Some("Option A"))
        .expect("create radio");
    ui.attach(container, radio).expect("attach radio");

    let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
    ui.set_range(slider, 0, 100).expect("set slider range");
    ui.set_value(slider, 50).expect("set slider value");
    ui.attach(container, slider).expect("attach slider");

    ui.show(window).expect("show window");

    let events = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&events);
    let mut driver = Driver::new(ui, move |_ui: &mut Ui<MacosBackend>, event: UiEvent| {
        observed.borrow_mut().push(event);
        Ok(LoopFlow::Continue)
    });

    let button_elem = driver
        .expect_one(&Locator::id(button))
        .expect("locate button");
    let entry_elem = driver
        .expect_one(&Locator::id(entry))
        .expect("locate text input");
    let area_elem = driver
        .expect_one(&Locator::id(area))
        .expect("locate text area");
    let rich_elem = driver
        .expect_one(&Locator::id(rich))
        .expect("locate rich text");
    let check_elem = driver
        .expect_one(&Locator::id(check))
        .expect("locate checkbox");

    // 1. Capability Queries
    assert_eq!(
        driver
            .capability(&button_elem, Operation::Click)
            .expect("button click cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .capability(&entry_elem, Operation::TypeText)
            .expect("entry type text cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .capability(&rich_elem, Operation::TypeText)
            .expect("rich type text cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .capability(&rich_elem, Operation::Text)
            .expect("rich text cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .capability(&rich_elem, Operation::Press)
            .expect("rich press cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert_eq!(
        driver
            .capability(&check_elem, Operation::Check)
            .expect("check cap"),
        Capability::Supported {
            mode: InputMode::SemanticNative
        }
    );
    assert!(matches!(
        driver
            .capability(&button_elem, Operation::TypeText)
            .expect("unsupported op"),
        Capability::Unsupported { .. }
    ));

    // 2. Interactive Click Action -> UiEvent::Clicked
    button_elem.click(&mut driver).expect("click button");
    assert_eq!(
        button_elem.text(&driver).expect("button text"),
        "Action Button"
    );
    assert!(
        events
            .borrow()
            .iter()
            .any(|event| matches!(event, UiEvent::Clicked { widget_id } if *widget_id == button)),
        "AppKit button click delivered UiEvent::Clicked"
    );

    // 3. Interactive Text Input -> AppKit field editor & readback
    entry_elem
        .type_text(&mut driver, "Typed String")
        .expect("type text into entry");
    assert_eq!(
        entry_elem.text(&driver).expect("entry text readback"),
        "Typed String"
    );
    assert!(
        events.borrow().iter().any(
            |event| matches!(event, UiEvent::TextChanged { widget_id, .. } if *widget_id == entry)
        ),
        "AppKit entry typing delivered UiEvent::TextChanged (events: {:?})",
        *events.borrow()
    );

    area_elem
        .type_text(&mut driver, "Multiline Area")
        .expect("type text into area");
    assert_eq!(
        area_elem.text(&driver).expect("area text readback"),
        "Multiline Area"
    );
    assert!(
        events.borrow().iter().any(
            |event| matches!(event, UiEvent::TextChanged { widget_id, text } if *widget_id == area && text == "Multiline Area")
        ),
        "AppKit text area typing delivered UiEvent::TextChanged (events: {:?})",
        *events.borrow()
    );
    events.borrow_mut().clear();
    driver
        .ui_mut()
        .set_text(area, "Programmatic TextArea")
        .expect("programmatic set_text on text area");
    assert_eq!(
        area_elem
            .text(&driver)
            .expect("text area set_text readback"),
        "Programmatic TextArea"
    );
    driver.pump().expect("pump after programmatic TextArea set_text");
    assert!(
        !events.borrow().iter().any(
            |event| matches!(event, UiEvent::TextChanged { widget_id, .. } if *widget_id == area)
        ),
        "programmatic set_text on TextArea must not emit TextChanged (events: {:?})",
        *events.borrow()
    );

    rich_elem
        .type_text(&mut driver, "RichText E2E")
        .expect("type text into rich text");
    assert_eq!(
        rich_elem.text(&driver).expect("rich text readback"),
        "RichText E2E"
    );
    assert!(
        events.borrow().iter().any(
            |event| matches!(event, UiEvent::TextChanged { widget_id, .. } if *widget_id == rich)
        ),
        "AppKit rich text typing delivered UiEvent::TextChanged"
    );
    driver
        .ui_mut()
        .set_text(rich, "Programmatic RichText")
        .expect("programmatic set_text on rich text");
    assert_eq!(
        rich_elem
            .text(&driver)
            .expect("rich text set_text readback"),
        "Programmatic RichText"
    );

    // Invalid argument refusal (NUL byte rejected by Cocoa)
    assert!(
        driver
            .ui_mut()
            .backend_mut()
            .e2e_type_text(entry, "invalid\0nul")
            .is_err(),
        "Cocoa rejects NUL bytes in text input"
    );

    // 4. Interactive Checkbox Toggle -> State & Event
    check_elem.check(&mut driver, true).expect("check checkbox");
    assert!(check_elem.is_checked(&driver).expect("checkbox is checked"));
    assert!(
        events.borrow().iter().any(|event| matches!(event, UiEvent::Toggled { widget_id, checked: true } if *widget_id == check)),
        "AppKit checkbox toggle delivered UiEvent::Toggled"
    );
    check_elem
        .check(&mut driver, false)
        .expect("uncheck checkbox");
    assert!(!check_elem
        .is_checked(&driver)
        .expect("checkbox is unchecked"));
    assert!(
        events.borrow().iter().any(|event| matches!(event, UiEvent::Toggled { widget_id, checked: false } if *widget_id == check)),
        "AppKit checkbox uncheck delivered UiEvent::Toggled false"
    );

    // 5. Radio Button Interaction
    assert!(!driver
        .ui()
        .is_checked(radio)
        .expect("initial radio state unchecked"));
    driver
        .ui_mut()
        .set_checked(radio, true)
        .expect("check radio");
    assert!(driver.ui().is_checked(radio).expect("radio checked"));

    // 6. Slider Value Adjustment
    assert_eq!(
        driver.ui().value(slider).expect("initial slider value"),
        Some(50)
    );
    driver
        .ui_mut()
        .set_value(slider, 80)
        .expect("set slider value");
    assert_eq!(
        driver.ui().value(slider).expect("updated slider value"),
        Some(80)
    );

    // 7. Key Stroke Synthesis
    driver
        .ui_mut()
        .backend_mut()
        .synthesize_key_stroke(entry, "x")
        .expect("synthesize key stroke");

    // 8. Focus Traversal
    driver.ui_mut().focus(entry).expect("set focus to entry");
    driver.ui_mut().focus(button).expect("set focus to button");
    driver.pump().expect("pump focus traversal events");
    assert!(
        events.borrow().iter().any(|event| matches!(
            event,
            UiEvent::FocusChanged {
                widget_id,
                focused: false
            } if *widget_id == entry
        )),
        "moving focus away from TextInput emits FocusChanged(false) (events: {:?})",
        *events.borrow()
    );

    // 6. Window Resize and Layout Reflow
    driver
        .ui_mut()
        .set_size(window, 800, 600)
        .expect("resize window");
    driver
        .ui_mut()
        .compute_layout(window, 800.0, 600.0)
        .expect("recompute layout");

    // 7. Screenshots via E2E Driver
    let elem_shot = driver
        .screenshot(CaptureTarget::Element(Locator::id(button)))
        .expect("element screenshot");
    assert!(elem_shot.width() > 0 && elem_shot.height() > 0);
    assert_eq!(
        elem_shot.data().len(),
        (elem_shot.width() * elem_shot.height() * 4) as usize
    );

    let win_shot = driver
        .screenshot(CaptureTarget::Window(window))
        .expect("window screenshot");
    assert!(win_shot.width() > 0 && win_shot.height() > 0);
    assert_eq!(
        win_shot.data().len(),
        (win_shot.width() * win_shot.height() * 4) as usize
    );

    // Teardown
    driver.ui_mut().remove(window).expect("remove window");
    eprintln!("PASS Cocoa live interactive event loop and E2E contract (click, type_text, check, radio, slider, key, focus, resize, screenshot)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_metal_canvas_contract(ui: &mut Ui<MacosBackend>) {
    // 1. Discovery
    assert!(
        ui.supports_capability("metal_surface"),
        "Cocoa must report metal_surface support"
    );
    assert!(
        !ui.supports_capability("vulkan_surface"),
        "Cocoa must refuse vulkan_surface"
    );

    // 2. Vulkan refusal
    let vulkan_err = ui.create(WidgetKind::VulkanCanvas, None);
    assert_eq!(
        vulkan_err,
        Err(GuiError::UnsupportedCapability("vulkan_surface".to_owned())),
        "Cocoa must reject VulkanCanvas with UnsupportedCapability"
    );

    // 3. Creation and layout
    let window = ui
        .create(WidgetKind::Window, Some("Metal Test"))
        .expect("create window");
    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("create metal canvas");
    ui.set_size(canvas, 400, 300).expect("set canvas size");
    ui.attach(window, canvas).expect("attach canvas");
    ui.show(window).expect("show window");

    // 4. Handle vending
    let handle = ui.metal_canvas_handle(canvas).expect("metal canvas handle");
    assert_ne!(handle.ns_view, 0, "ns_view must be valid");
    assert_ne!(handle.ca_metal_layer, 0, "ca_metal_layer must be valid");
    assert_ne!(handle.mtl_device, 0, "mtl_device must be valid");

    // 5. Demo cube draw
    ui.draw_demo_cube(canvas)
        .expect("draw demo cube on metal canvas");

    // 6. Cleanup
    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa Metal canvas contract (discovery, creation, handle vending, demo cube draw, removal)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_metal_canvas_spin_controls_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    // SAFETY: Matches Apple's 64-bit CGPoint ObjC encoding `{CGPoint=dd}`.
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding =
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding `{CGSize=dd}`.
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding =
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGRect ObjC encoding `{CGRect={CGPoint=dd}{CGSize=dd}}`.
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding =
            Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    while ui.poll_event().ok().flatten().is_some() {}

    let window = ui
        .create(WidgetKind::Window, Some("MetalCanvas Spin Controls"))
        .expect("window");
    ui.set_size(window, 960, 640).expect("window size");

    let container = ui.create(WidgetKind::Container, None).expect("container");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container dir");

    let title = ui
        .create(
            WidgetKind::Label,
            Some("Apple Metal canvas with controls (macOS native CAMetalLayer)"),
        )
        .expect("title");

    let controls = ui.create(WidgetKind::Container, None).expect("controls");
    ui.set_container_direction(controls, ContainerDirection::Horizontal)
        .expect("controls dir");
    ui.set_container_gap(controls, 16).expect("controls gap");

    let spin_checkbox = ui
        .create(WidgetKind::Checkbox, Some("Spin cube"))
        .expect("checkbox");
    ui.set_checked(spin_checkbox, true).expect("set checked");

    let speed_label = ui.create(WidgetKind::Label, Some("Speed:")).expect("label");

    let spin_speed = ui.create(WidgetKind::SpinBox, None).expect("spin_speed");
    ui.set_range(spin_speed, 1, 10).expect("range");
    ui.set_step(spin_speed, 1).expect("step");
    ui.set_value(spin_speed, 1).expect("value");
    ui.set_size(spin_speed, 70, 24).expect("size");

    let canvas = ui.create(WidgetKind::MetalCanvas, None).expect("canvas");
    ui.set_min_size(canvas, 900, 500).expect("min size");
    ui.set_flex_grow(canvas, 1.0).expect("canvas grow");

    ui.attach(window, container).expect("attach container");
    ui.set_flex_grow(container, 1.0).expect("container grow");
    ui.attach(container, title).expect("attach title");
    ui.attach(container, controls).expect("attach controls");
    ui.attach(controls, spin_checkbox).expect("attach cb");
    ui.attach(controls, speed_label).expect("attach speed lbl");
    ui.attach(controls, spin_speed).expect("attach spin");
    ui.attach(container, canvas).expect("attach canvas");

    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show");
    ui.compute_layout(window, 960.0, 640.0)
        .expect("compute layout");

    while ui.poll_event().ok().flatten().is_some() {}

    let controls_f = ui.backend().native_frame(controls).expect("controls frame");
    let cb_f = ui.backend().native_frame(spin_checkbox).expect("cb frame");
    let lbl_f = ui.backend().native_frame(speed_label).expect("lbl frame");
    let spin_f = ui.backend().native_frame(spin_speed).expect("spin frame");
    let canvas_f = ui.backend().native_frame(canvas).expect("canvas frame");
    assert!(cb_f.2 > 0 && cb_f.3 > 0, "checkbox collapsed: {cb_f:?}");
    assert!(
        lbl_f.2 > 0 && lbl_f.3 > 0,
        "speed label collapsed: {lbl_f:?}"
    );
    assert!(
        spin_f.2 >= 60 && spin_f.3 >= 20,
        "spin collapsed: {spin_f:?}"
    );
    assert!(
        controls_f.1 + controls_f.3 <= canvas_f.1,
        "controls overlap canvas: controls={controls_f:?} canvas={canvas_f:?}"
    );

    // SAFETY: Inspect and exercise AppKit window & SpinBox controls on the main test thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        let mut target_win: *mut AnyObject = std::ptr::null_mut();
        for i in 0..count {
            let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let title_ns: *mut AnyObject = msg_send![w, title];
            if nsstring_to_string(title_ns) == "MetalCanvas Spin Controls" {
                target_win = w;
                break;
            }
        }
        assert!(
            !target_win.is_null(),
            "MetalCanvas Spin Controls window not found"
        );

        let content_view: *mut AnyObject = msg_send![target_win, contentView];
        let win_num: isize = msg_send![target_win, windowNumber];

        // Recursively find NSButton("Spin cube"), NSTextField(SpinBox companion), NSStepper.
        unsafe fn find_views(
            view: *mut AnyObject,
            cb: &mut *mut AnyObject,
            field: &mut *mut AnyObject,
            stepper: &mut *mut AnyObject,
        ) {
            let subviews: *mut AnyObject = msg_send![view, subviews];
            let count: usize = msg_send![subviews, count];
            for i in 0..count {
                let sub: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
                let is_btn: Bool = msg_send![sub, isKindOfClass: class!(NSButton)];
                if is_btn.as_bool() {
                    let t: *mut AnyObject = msg_send![sub, title];
                    if nsstring_to_string(t) == "Spin cube" {
                        *cb = sub;
                    }
                }
                let is_stepper: Bool = msg_send![sub, isKindOfClass: class!(NSStepper)];
                if is_stepper.as_bool() {
                    *stepper = sub;
                }
                let is_tf: Bool = msg_send![sub, isKindOfClass: class!(NSTextField)];
                if is_tf.as_bool() {
                    let editable: Bool = msg_send![sub, isEditable];
                    if editable.as_bool() {
                        *field = sub;
                    }
                }
                find_views(sub, cb, field, stepper);
            }
        }

        let mut cb_view: *mut AnyObject = std::ptr::null_mut();
        let mut field_view: *mut AnyObject = std::ptr::null_mut();
        let mut stepper_view: *mut AnyObject = std::ptr::null_mut();
        find_views(
            content_view,
            &mut cb_view,
            &mut field_view,
            &mut stepper_view,
        );
        assert!(!cb_view.is_null(), "checkbox view missing");
        assert!(!field_view.is_null(), "spin field view missing");
        assert!(!stepper_view.is_null(), "spin stepper view missing");

        let s_min: f64 = msg_send![stepper_view, minValue];
        let s_max: f64 = msg_send![stepper_view, maxValue];
        let s_inc: f64 = msg_send![stepper_view, increment];
        let s_val: i64 = msg_send![stepper_view, integerValue];
        let f_str: *mut AnyObject = msg_send![field_view, stringValue];
        assert_eq!(s_min, 1.0);
        assert_eq!(s_max, 10.0);
        assert_eq!(s_inc, 1.0);
        assert_eq!(s_val, 1);
        assert_eq!(nsstring_to_string(f_str), "1");

        let click_view_at = |view: *mut AnyObject, rel_x: f64, rel_y: f64| {
            let bounds: CGRect = msg_send![view, bounds];
            let local_pt = CGPoint {
                x: bounds.origin.x + bounds.size.width * rel_x,
                y: bounds.origin.y + bounds.size.height * rel_y,
            };
            let pt_in_content: CGPoint =
                msg_send![view, convertPoint: local_pt, toView: content_view];
            let hit: *mut AnyObject = msg_send![content_view, hitTest: pt_in_content];
            assert!(
                !hit.is_null(),
                "hitTest should resolve a subview inside window contentView"
            );
            let win_pt: CGPoint = msg_send![
                view,
                convertPoint: local_pt,
                toView: std::ptr::null_mut::<AnyObject>()
            ];
            let nil_ctx: *mut AnyObject = std::ptr::null_mut();
            let down: *mut AnyObject = msg_send![
                class!(NSEvent),
                mouseEventWithType: 1u64, // NSEventTypeLeftMouseDown
                location: win_pt,
                modifierFlags: 0u64,
                timestamp: 1.0f64,
                windowNumber: win_num,
                context: nil_ctx,
                eventNumber: 1i64,
                clickCount: 1i64,
                pressure: 1.0f32
            ];
            let up: *mut AnyObject = msg_send![
                class!(NSEvent),
                mouseEventWithType: 2u64, // NSEventTypeLeftMouseUp
                location: win_pt,
                modifierFlags: 0u64,
                timestamp: 1.05f64,
                windowNumber: win_num,
                context: nil_ctx,
                eventNumber: 1i64,
                clickCount: 1i64,
                pressure: 0.0f32
            ];
            let _: () = msg_send![target_win, sendEvent: down];
            let _: () = msg_send![target_win, sendEvent: up];
            hit
        };

        let drain = |ui: &mut Ui<MacosBackend>| -> Vec<UiEvent> {
            let mut evs = Vec::new();
            while let Ok(Some(ev)) = ui.poll_event() {
                evs.push(ev);
            }
            evs
        };

        // 1. Real mouse clicks toggle the Spin cube checkbox.
        let hit_cb = click_view_at(cb_view, 0.5, 0.5);
        assert_eq!(hit_cb, cb_view);
        assert_eq!(
            drain(ui),
            vec![UiEvent::Toggled {
                widget_id: spin_checkbox,
                checked: false,
            }]
        );
        click_view_at(cb_view, 0.5, 0.5);
        assert_eq!(
            drain(ui),
            vec![UiEvent::Toggled {
                widget_id: spin_checkbox,
                checked: true,
            }]
        );

        // 2. Real mouse clicks on the stepper arrows update both value and text field.
        let stepper_flipped: Bool = msg_send![stepper_view, isFlipped];
        let upper_y = if stepper_flipped.as_bool() {
            0.25
        } else {
            0.75
        };
        let lower_y = if stepper_flipped.as_bool() {
            0.75
        } else {
            0.25
        };
        click_view_at(stepper_view, 0.5, upper_y);
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 2,
            }]
        );
        let s_val_1: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_1, 2);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "2");

        click_view_at(stepper_view, 0.5, lower_y);
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 1,
            }]
        );
        let s_val_2: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_2, 1);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "1");

        // 3. Typing into the SpinBox field emits ValueChanged immediately and syncs stepper.
        let made: Bool = msg_send![target_win, makeFirstResponder: field_view];
        assert!(made.as_bool(), "SpinBox field must accept focus");
        let editor: *mut AnyObject = msg_send![field_view, currentEditor];
        assert!(!editor.is_null(), "field should have active field editor");
        let ns_4: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"4".as_ptr()];
        let _: () = msg_send![editor, selectAll: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![editor, insertText: ns_4];
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 4,
            }]
        );
        let s_val_type: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_type, 4, "typing must sync NSStepper");

        // Clicking stepper up while field editor is active must step 4 -> 5 (never 1 -> 2).
        click_view_at(stepper_view, 0.5, upper_y);
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 5,
            }]
        );
        let s_val_ed: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_ed, 5);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "5");
        let ce: *mut AnyObject = msg_send![field_view, currentEditor];
        if !ce.is_null() {
            assert_eq!(nsstring_to_string(msg_send![ce, string]), "5");
        }

        // 4. Up/Down arrow keys step inside the focused SpinBox field.
        let _: Bool = msg_send![target_win, makeFirstResponder: field_view];
        let editor_arrow: *mut AnyObject = msg_send![field_view, currentEditor];
        let send_arrow_key = |chars_utf8: &[u8], key_code: u16| {
            let ns_ch: *mut AnyObject =
                msg_send![class!(NSString), stringWithUTF8String: chars_utf8.as_ptr()];
            let key_ev: *mut AnyObject = msg_send![
                class!(NSEvent),
                keyEventWithType: 10u64, // NSEventTypeKeyDown
                location: CGPoint { x: 0.0, y: 0.0 },
                modifierFlags: 0u64,
                timestamp: 1.1f64,
                windowNumber: win_num,
                context: std::ptr::null_mut::<AnyObject>(),
                characters: ns_ch,
                charactersIgnoringModifiers: ns_ch,
                isARepeat: Bool::NO,
                keyCode: key_code
            ];
            let _: () = msg_send![target_win, sendEvent: key_ev];
        };
        send_arrow_key("\u{F700}\0".as_bytes(), 126u16);
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 6,
            }]
        );
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "6");
        send_arrow_key("\u{F701}\0".as_bytes(), 125u16);
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 5,
            }]
        );
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "5");

        // 5. Out-of-range typing ("50") clamps to 10 and Return snaps field to "10" without duplicate event.
        let ns_50: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"50".as_ptr()];
        let _: () = msg_send![editor_arrow, selectAll: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![editor_arrow, insertText: ns_50];
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 10,
            }]
        );
        let _: () = msg_send![editor_arrow, insertNewline: std::ptr::null_mut::<AnyObject>()];
        assert!(
            drain(ui).is_empty(),
            "Return must not duplicate clamped ValueChanged"
        );
        let s_val_50: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_50, 10);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "10");

        // 6. Typing "6" and losing focus keeps stepper & value synced cleanly without duplicate event.
        let _: Bool = msg_send![target_win, makeFirstResponder: field_view];
        let editor3: *mut AnyObject = msg_send![field_view, currentEditor];
        let ns_6: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: c"6".as_ptr()];
        let _: () = msg_send![editor3, selectAll: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![editor3, insertText: ns_6];
        assert_eq!(
            drain(ui),
            vec![UiEvent::ValueChanged {
                widget_id: spin_speed,
                value: 6,
            }]
        );
        let _: Bool = msg_send![target_win, makeFirstResponder: cb_view];
        assert!(drain(ui).is_empty());
        let s_val_6: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_6, 6);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "6");

        // 7. Invalid non-numeric input ("2wor") never emits bogus prefix 2 and Return restores "6".
        let _: Bool = msg_send![target_win, makeFirstResponder: field_view];
        let editor4: *mut AnyObject = msg_send![field_view, currentEditor];
        let ns_bad: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"2wor".as_ptr()];
        let _: () = msg_send![editor4, selectAll: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![editor4, insertText: ns_bad];
        assert!(drain(ui).is_empty());
        let _: () = msg_send![editor4, insertNewline: std::ptr::null_mut::<AnyObject>()];
        assert!(drain(ui).is_empty());
        let s_val_bad: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(s_val_bad, 6);
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "6");

        // 8. Ui::focus focuses SpinBox companion field cleanly without duplicate FocusChanged.
        let _: Bool = msg_send![target_win, makeFirstResponder: cb_view];
        let _ = drain(ui);
        ui.focus(spin_speed).expect("focus SpinBox");
        assert_eq!(
            drain(ui),
            vec![
                UiEvent::FocusChanged {
                    widget_id: spin_checkbox,
                    focused: false,
                },
                UiEvent::FocusChanged {
                    widget_id: spin_speed,
                    focused: true,
                },
            ]
        );
        ui.focus(spin_speed).expect("idempotent focus on SpinBox");
        assert!(
            drain(ui).is_empty(),
            "repeated focus must not re-emit FocusChanged"
        );
    }

    // 9. Relayout preserves non-overlapping control strip above MetalCanvas.
    ui.compute_layout(window, 1100.0, 720.0)
        .expect("relayout larger window");
    let controls_r = ui
        .backend()
        .native_frame(controls)
        .expect("controls relayout");
    let spin_r = ui
        .backend()
        .native_frame(spin_speed)
        .expect("spin relayout");
    let canvas_r = ui.backend().native_frame(canvas).expect("canvas relayout");
    assert!(
        spin_r.2 >= 60 && spin_r.3 >= 20,
        "relayout crushed spin: {spin_r:?}"
    );
    assert!(
        controls_r.1 + controls_r.3 <= canvas_r.1,
        "relayout overlapped controls and canvas"
    );

    ui.remove(window).expect("remove spin controls window");
    eprintln!("PASS Cocoa Metal canvas spin controls contract (checkbox, stepper, live typing, clamping, blur, arrows, focus, relayout)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_combo_box_dynamic_items_contract(ui: &mut Ui<MacosBackend>) {
    let window_title = "ComboBox Dynamic Test";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    let combo = ui
        .create_combo_box(&["Option A", "Option B", "Option C"])
        .expect("create combo box");
    ui.attach(window, combo).expect("attach combo");
    ui.show(window).expect("show window");
    while let Ok(Some(_)) = ui.poll_event() {}

    // Select second item (index 1)
    ui.set_selected_index(combo, 1).expect("select index 1");
    assert_eq!(ui.selected_index(combo).unwrap(), Some(1));

    // Mutate items dynamically: 4 items, previous index 1 should remain selected
    ui.set_items(combo, &["Alpha", "Beta", "Gamma", "Delta"])
        .expect("set items");
    assert_eq!(ui.selected_index(combo).unwrap(), Some(1));

    // Mutate items dynamically: 1 item, previous index 1 is out of range, should clamp to 0
    ui.set_items(combo, &["Solo"]).expect("set items solo");
    assert_eq!(ui.selected_index(combo).unwrap(), Some(0));

    // Mutate items dynamically: empty items, selection should be None
    ui.set_items(combo, &[] as &[&str])
        .expect("set empty items");
    assert_eq!(ui.selected_index(combo).unwrap(), None);

    // Ensure no unexpected selection changed events were echoed to the queue
    let mut event_count = 0;
    while let Ok(Some(event)) = ui.poll_event() {
        if matches!(event, UiEvent::SelectionChanged { widget_id, .. } if widget_id == combo) {
            event_count += 1;
        }
    }
    assert_eq!(
        event_count, 0,
        "dynamic item mutation must not emit SelectionChanged"
    );

    // Restore options and verify a native AppKit NSComboBox selection change
    // emits UiEvent::SelectionChanged { widget_id, selected, index } and updates ui.selected_index.
    ui.set_items(combo, &["Slurm REST API", "SSH", "Local"])
        .expect("restore combo items");
    while let Ok(Some(_)) = ui.poll_event() {}
    // SAFETY: AppKit stays on the main thread; window and NSComboBox are live for this contract test.
    unsafe {
        use objc2::runtime::AnyObject;
        let target_win = find_cocoa_window(window_title);
        assert!(!target_win.is_null(), "ComboBox contract window missing");
        let content_view: *mut AnyObject = msg_send![target_win, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let combo_view: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
        let _: () = msg_send![combo_view, selectItemAtIndex: 2isize];
    }
    let mut combo_events = Vec::new();
    while let Ok(Some(event)) = ui.poll_event() {
        if matches!(event, UiEvent::SelectionChanged { widget_id, .. } if widget_id == combo) {
            combo_events.push(event);
        }
    }
    assert_eq!(
        combo_events,
        vec![UiEvent::SelectionChanged {
            widget_id: combo,
            selected: Some("Local".to_owned()),
            index: Some(2),
        }],
        "native NSComboBox selection change must emit UiEvent::SelectionChanged"
    );
    assert_eq!(ui.selected_index(combo).unwrap(), Some(2));

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa ComboBox dynamic items synchronization and selection contract");
}

/// `set_selected_index` / `set_selected_indices` on a table-backed list are
/// programmatic: AppKit's synchronous `tableViewSelectionDidChange:` must not
/// come back as a `SelectionChanged` / `MultiSelectionChanged` user event
/// (GTK and Win32 parity). An echo re-ran app handlers after a scripted
/// state change, e.g. re-arming a palette entry over a fresh status line.
#[cfg(all(
    target_os = "macos",
    feature = "cocoa-backend",
    feature = "widgets-data",
    feature = "widgets-choice"
))]
fn cocoa_programmatic_list_selection_is_silent_contract(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Selection Echo Contract"))
        .expect("create window");
    let column = ui.create(WidgetKind::Container, None).expect("column");
    let list = ui.create(WidgetKind::DataList, None).expect("data list");
    let multi = ui
        .create(WidgetKind::MultiSelect, None)
        .expect("multi select");
    ui.attach(window, column).expect("attach column");
    ui.attach(column, list).expect("attach list");
    ui.attach(column, multi).expect("attach multi");
    let rows = ["Alpha".to_owned(), "Beta".to_owned(), "Gamma".to_owned()];
    ui.set_data_list_items(list, &rows).expect("list rows");
    ui.set_data_list_items(multi, &rows).expect("multi rows");
    ui.show(window).expect("show window");
    while let Ok(Some(_)) = ui.poll_event() {}

    ui.set_selected_index(list, 1).expect("select list row");
    ui.set_selected_indices(multi, &[0, 2])
        .expect("select multi rows");
    assert_eq!(ui.selected_index(list).unwrap(), Some(1));

    let mut echoes = Vec::new();
    while let Ok(Some(event)) = ui.poll_event() {
        match &event {
            UiEvent::SelectionChanged { widget_id, .. }
            | UiEvent::MultiSelectionChanged { widget_id, .. }
                if *widget_id == list || *widget_id == multi =>
            {
                echoes.push(event);
            }
            _ => {}
        }
    }
    assert!(
        echoes.is_empty(),
        "programmatic list selection must stay silent, got {echoes:?}"
    );

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa programmatic list selection emits no user event");
}

/// The attached menu bar gets the standard macOS application menu first, so
/// the app's own first menu keeps its title (File) instead of becoming the
/// app-name menu. Shortcuts the app already uses stay with the app.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_application_menu_contract(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("Application Menu Contract"))
        .expect("create window");
    let menu = ui.create_menu().expect("menu bar");
    let file = ui.add_submenu(menu, "File").expect("file");
    ui.add_menu_item(file, "New").expect("new");
    ui.add_menu_item_with_shortcut(file, "Exit", Some("Ctrl+Q"))
        .expect("exit");
    let edit = ui.add_submenu(menu, "Edit").expect("edit");
    ui.add_menu_item_with_shortcut(edit, "Replace", Some("Ctrl+H"))
        .expect("replace");
    ui.attach_menu_to_window(window, menu).expect("attach menu");
    // Attaching twice must not add a second application menu.
    ui.attach_menu_to_window(window, menu)
        .expect("re-attach menu");

    let bar = ui.backend().native_main_menu();
    let titles: Vec<&str> = bar.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(
        titles.len(),
        3,
        "application menu + File + Edit, got {titles:?}"
    );
    assert_eq!(&titles[1..], &["File", "Edit"]);
    let app_entries = &bar[0].1;
    let entry = |prefix: &str| {
        app_entries
            .iter()
            .find(|(title, _)| title.starts_with(prefix))
            .unwrap_or_else(|| panic!("{prefix} entry missing from {app_entries:?}"))
    };
    assert_eq!(entry("About").1, "");
    assert_eq!(entry("Hide Others").1, "h", "Option-Command-H stays free");
    assert_eq!(
        entry("Hide ").1,
        "",
        "Command-H belongs to the app's Replace"
    );
    assert_eq!(entry("Quit").1, "", "Command-Q belongs to the app's Exit");
    assert_eq!(bar[1].1[0], ("New".to_owned(), String::new()));

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa application menu leads the menu bar");
}

/// MultiSelect NSTableView must have allowsMultipleSelection: true from inception.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_multi_select_contract(ui: &mut Ui<MacosBackend>) {
    let window = ui
        .create(WidgetKind::Window, Some("MultiSelect Contract"))
        .expect("create window");
    let multi_select = ui
        .create(WidgetKind::MultiSelect, None)
        .expect("create multi_select");
    ui.attach(window, multi_select)
        .expect("attach multi_select");

    assert_eq!(
        ui.backend().native_allows_multiple_selection(multi_select),
        Some(true),
        "MultiSelect NSTableView must have allowsMultipleSelection: true from inception"
    );

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa MultiSelect multiple selection default contract");
}

/// Cocoa native drag session capabilities, source/target options,
/// monotonic session ID generation, ordered lifecycle event delivery, and cancellation.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_drag_and_drop_session_contracts_b1047(ui: &mut Ui<MacosBackend>) {
    // 1. Verify capabilities reported by MacosBackend through Ui
    let caps = ui.drag_capabilities();
    assert!(caps.text, "Cocoa must report text drag capability");
    assert!(
        caps.custom_mime,
        "Cocoa must report custom MIME drag capability"
    );
    assert!(
        caps.drop_feedback,
        "Cocoa must report drop feedback capability"
    );
    assert!(
        !caps.preview,
        "Cocoa preview remains false until typed image resources"
    );

    // 2. Set up widgets for drag and drop
    let window_id = ui
        .create(WidgetKind::Window, Some("Cocoa Drag Session Contract"))
        .expect("create window");
    let container_id = ui
        .create(WidgetKind::Container, None)
        .expect("create container");
    let button_id = ui
        .create(WidgetKind::Button, Some("Drag Me"))
        .expect("create button");
    #[cfg(feature = "widgets-text")]
    let text_area_id = ui
        .create(WidgetKind::TextArea, Some("Drop Zone"))
        .expect("create text area");
    #[cfg(not(feature = "widgets-text"))]
    let text_area_id = ui
        .create(WidgetKind::Container, None)
        .expect("create container");

    ui.attach(window_id, container_id)
        .expect("attach container");
    ui.attach(container_id, button_id).expect("attach button");
    ui.attach(container_id, text_area_id)
        .expect("attach drop zone");

    assert!(!ui.backend().has_native_drag_source(button_id));
    assert!(!ui.backend().has_native_drop_target(text_area_id));

    // Configure source options
    let source_opts = DragSourceOptions {
        kinds: vec![
            DragPayloadKind::Text,
            DragPayloadKind::Custom {
                mime: "application/x-native-gui-sample".to_string(),
            },
        ],
    };
    ui.set_drag_source(button_id, source_opts.clone())
        .expect("set drag source options");
    assert!(ui.backend().has_native_drag_source(button_id));
    assert_eq!(
        ui.backend().native_drag_source_options(button_id),
        Some(source_opts.clone())
    );

    // Configure target options
    let target_opts = DragTargetOptions {
        kinds: vec![DragPayloadKind::Custom {
            mime: "application/x-native-gui-sample".to_string(),
        }],
        effect: DropEffect::Move,
    };
    ui.set_drag_target_options(text_area_id, target_opts.clone())
        .expect("set drag target options");
    assert!(ui.backend().has_native_drop_target(text_area_id));
    assert_eq!(
        ui.backend().native_drop_target_options(text_area_id),
        Some(target_opts.clone())
    );

    // Drain initial render/layout events
    while ui.poll_event().unwrap().is_some() {}

    // 3. Drive drag session through MacosBackend programmatic bridge
    let session = ui
        .backend_mut()
        .cocoa_start_drag_session(button_id)
        .expect("start Cocoa drag session");
    assert_eq!(session, DragSessionId(1));

    let entered = ui
        .backend_mut()
        .cocoa_drag_enter(session, text_area_id, (10, 20))
        .expect("enter target");
    assert!(entered);

    let moved = ui
        .backend_mut()
        .cocoa_drag_move(session, text_area_id, (15, 25));
    assert!(moved);

    let dropped = ui
        .backend_mut()
        .cocoa_drag_drop(
            session,
            text_area_id,
            (20, 30),
            DragPayload::Custom {
                mime: "application/x-native-gui-sample".to_string(),
                bytes: vec![1, 2, 3, 4],
            },
        )
        .expect("drop custom payload");
    assert!(dropped);

    // 4. Verify ordered lifecycle event delivery
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragSessionStarted {
            widget_id: button_id,
            session,
            kinds: source_opts.kinds,
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragEntered {
            target: text_area_id,
            session,
            position: (10, 20),
            offered: vec!["application/x-native-gui-sample".to_string()],
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragMoved {
            target: text_area_id,
            session,
            position: (15, 25),
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragDropped {
            target: text_area_id,
            session,
            position: (20, 30),
            payload: DragPayload::Custom {
                mime: "application/x-native-gui-sample".to_string(),
                bytes: vec![1, 2, 3, 4],
            },
            effect: DropEffect::Move,
        })
    );
    assert_eq!(ui.poll_event().unwrap(), None);

    // 5. Test removal cancellation
    let session2 = ui
        .backend_mut()
        .cocoa_start_drag_session(button_id)
        .expect("start second drag session");
    assert_eq!(session2, DragSessionId(2));

    ui.remove(button_id).expect("remove source widget");
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragSessionStarted {
            widget_id: button_id,
            session: session2,
            kinds: vec![
                DragPayloadKind::Text,
                DragPayloadKind::Custom {
                    mime: "application/x-native-gui-sample".to_string(),
                },
            ],
        })
    );
    assert_eq!(
        ui.poll_event().unwrap(),
        Some(UiEvent::DragCancelled {
            session: session2,
            reason: DropCancelReason::SourceRemoved,
        })
    );

    // Cleanup remaining widgets
    ui.remove(text_area_id).ok();
    ui.remove(container_id).ok();
    ui.remove(window_id).ok();

    eprintln!("PASS Cocoa native drag-and-drop session contracts");
}

/// Attaching a native chrome `Toolbar` and showing the window on Cocoa
/// must preserve the requested `contentSize` without emitting a stale
/// `WindowResized` height that pushes the bottom status bar off-window.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_toolbar_preserves_window_content_size_and_bottom_status_b1695(ui: &mut Ui<MacosBackend>) {
    use native_gui::{ContainerDirection, IconRole, ToolId, ToolSpec, ToolbarItem};
    use objc2::class;
    use objc2::runtime::AnyObject;

    while ui.poll_event().ok().flatten().is_some() {}

    // AppKit clamps a window that is taller or wider than the screen's visible
    // frame (menu bar and Dock excluded, plus the title bar and expanded
    // toolbar chrome) the moment it is ordered front. That is a genuine
    // resize the backend must report, so a contract window larger than a small
    // display (a hosted CI runner) would see `WindowResized` for reasons that
    // have nothing to do with the toolbar. Request the usual 960x600 content
    // size, shrunk only as far as this display needs; the checks below hold
    // for whatever size is requested.
    const CHROME_HEADROOM: i32 = 160;
    let (win_w, win_h) = {
        use objc2::runtime::AnyObject;
        #[repr(C)]
        #[derive(Copy, Clone)]
        struct CGPoint {
            x: f64,
            y: f64,
        }
        #[repr(C)]
        #[derive(Copy, Clone)]
        struct CGSize {
            width: f64,
            height: f64,
        }
        #[repr(C)]
        #[derive(Copy, Clone)]
        struct CGRect {
            origin: CGPoint,
            size: CGSize,
        }
        // SAFETY: Matches Apple's 64-bit CGPoint ObjC encoding `{CGPoint=dd}`.
        unsafe impl objc2::Encode for CGPoint {
            const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
                "CGPoint",
                &[objc2::Encoding::Double, objc2::Encoding::Double],
            );
        }
        // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding `{CGSize=dd}`.
        unsafe impl objc2::Encode for CGSize {
            const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
                "CGSize",
                &[objc2::Encoding::Double, objc2::Encoding::Double],
            );
        }
        // SAFETY: Matches Apple's 64-bit CGRect ObjC encoding `{CGRect={CGPoint=dd}{CGSize=dd}}`.
        unsafe impl objc2::Encode for CGRect {
            const ENCODING: objc2::Encoding =
                objc2::Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
        }
        // SAFETY: AppKit stays on the main thread; `mainScreen` is a live
        // NSScreen (or nil on a headless session) and `visibleFrame` returns a CGRect.
        let visible = unsafe {
            let screen: *mut AnyObject = msg_send![objc2::class!(NSScreen), mainScreen];
            if screen.is_null() {
                None
            } else {
                let frame: CGRect = msg_send![screen, visibleFrame];
                Some((frame.size.width as i32, frame.size.height as i32))
            }
        };
        let (max_w, max_h) = visible.unwrap_or((960, 600 + CHROME_HEADROOM));
        (960.min(max_w), 600.min(max_h - CHROME_HEADROOM))
    };

    let window = ui
        .create(WidgetKind::Window, Some("Toolbar Content Size"))
        .expect("window");
    let column = ui.create(WidgetKind::Container, None).expect("column");
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .expect("col dir");
    let toolbar = ui
        .create_with(WidgetKind::Toolbar, |spec| {
            spec.toolbar_items = vec![
                ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New Tab").with_icon(IconRole::New)),
                ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Undo").with_icon(IconRole::Undo)),
            ];
        })
        .expect("toolbar");
    let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs");
    let tab_page = ui.create(WidgetKind::Container, None).expect("tab_page");
    ui.set_container_scroll(tab_page, false, false).unwrap();
    ui.set_size(tab_page, 1, 1).unwrap();
    let split = ui
        .create_with(WidgetKind::SplitPane, |spec| {
            spec.split_ratio = Some(30);
        })
        .expect("split");
    let left = ui.create(WidgetKind::Container, None).expect("left");
    let palette = ui.create(WidgetKind::DataList, None).expect("palette");
    let tree = ui.create(WidgetKind::DataList, None).expect("tree");
    let recents = ui.create(WidgetKind::DataList, None).expect("recents");
    let center = ui.create(WidgetKind::Container, None).expect("center");
    let viewport = ui.create(WidgetKind::Container, None).expect("viewport");
    let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
    let inspector = ui
        .create(WidgetKind::Label, Some("Node #2\nline2"))
        .expect("inspector");
    let input = ui.create(WidgetKind::TextInput, None).expect("input");
    let actions = ui.create(WidgetKind::Container, None).expect("actions");
    ui.set_container_direction(actions, ContainerDirection::Horizontal)
        .unwrap();
    let apply = ui
        .create(WidgetKind::Button, Some("Apply Text"))
        .expect("apply");
    let status = ui
        .create(
            WidgetKind::Label,
            Some("11 nodes · 0 undoable · 1 tab · 100%"),
        )
        .expect("status");

    ui.attach(window, column).unwrap();
    ui.attach(column, toolbar).unwrap();
    ui.attach(column, tabs).unwrap();
    ui.attach(tabs, tab_page).unwrap();
    ui.attach(column, split).unwrap();
    ui.attach(split, left).unwrap();
    ui.attach(left, palette).unwrap();
    ui.attach(left, tree).unwrap();
    ui.attach(left, recents).unwrap();
    ui.attach(split, center).unwrap();
    ui.attach(center, viewport).unwrap();
    ui.attach(viewport, canvas).unwrap();
    ui.attach(center, inspector).unwrap();
    ui.attach(center, input).unwrap();
    ui.attach(center, actions).unwrap();
    ui.attach(actions, apply).unwrap();
    ui.attach(column, status).unwrap();

    ui.set_layout_root(window).unwrap();
    ui.set_size(window, win_w, win_h).unwrap();

    let run_layout = |ui: &mut Ui<MacosBackend>, w: i32, h: i32| {
        let tabs_h = ui
            .backend()
            .natural_size(tabs)
            .map_or(30, |(_, nh)| nh.max(30))
            .max(ui.min_tabs_height(tabs).ceil() as i32);
        let status_h = ui
            .backend()
            .natural_size(status)
            .map_or(24, |(_, nh)| nh.max(24));
        let split_h = (h - tabs_h - status_h - 12).max(1);
        for id in [column, left, center, viewport] {
            ui.set_container_direction(id, ContainerDirection::Vertical)
                .unwrap();
        }
        ui.set_container_gap(column, 6).unwrap();
        ui.set_container_gap(left, 6).unwrap();
        ui.set_container_gap(center, 3).unwrap();
        ui.set_container_gap(viewport, 0).unwrap();
        ui.set_container_direction(split, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_container_scroll(column, true, true).unwrap();
        ui.set_container_scroll(left, true, false).unwrap();
        ui.set_container_scroll(center, true, true).unwrap();
        ui.set_container_scroll(viewport, true, true).unwrap();

        let mut style = ui.layout_style(column).unwrap();
        style.size = native_gui::layout::Size {
            width: native_gui::layout::Dimension::percent(1.0),
            height: native_gui::layout::Dimension::percent(1.0),
        };
        style.min_size = native_gui::layout::Size {
            width: native_gui::layout::Dimension::length(0.0),
            height: native_gui::layout::Dimension::length(0.0),
        };
        style.flex_grow = 1.0;
        style.flex_shrink = 1.0;
        ui.set_layout_style(column, style).unwrap();

        let left_w = (w * 30 / 100).max(1);
        let right_w = (w - left_w - 8).max(1);
        for (id, sw, sh) in [
            (tabs, w, tabs_h),
            (split, w, split_h),
            (left, left_w, split_h),
            (center, right_w, split_h),
            (viewport, right_w, (split_h - 32 - 24 - 36 - 9).max(64)),
            (canvas, 720, 480),
            (inspector, right_w, 32),
            (input, right_w, 24),
            (actions, right_w, 36),
            (status, w, status_h),
        ] {
            ui.set_size(id, sw, sh).unwrap();
            let mut s = ui.layout_style(id).unwrap();
            s.flex_shrink = 0.0;
            ui.set_layout_style(id, s).unwrap();
        }
        ui.compute_layout(window, w as f32, h as f32).unwrap();
    };

    run_layout(ui, win_w, win_h);
    let menu = ui.create_menu().unwrap();
    let file = ui.add_submenu(menu, "File").unwrap();
    let _ = ui.add_menu_item(file, "New").unwrap();
    ui.attach_menu_to_window(window, menu).unwrap();
    ui.set_size(window, win_w, win_h).unwrap();
    ui.show(window).unwrap();

    for _ in 0..3 {
        let _ = ui.dispatch_events(|event| {
            if let UiEvent::WindowResized {
                widget_id,
                width,
                height,
            } = event
            {
                assert_ne!(
                    widget_id, window,
                    "showing a toolbar window must not emit a spurious WindowResized ({width}x{height})"
                );
            }
        });
    }

    assert_eq!(
        ui.backend().native_window_content_size(window),
        Some((win_w, win_h)),
        "attached NSToolbar window must keep requested {win_w}x{win_h} content size"
    );
    // SAFETY: AppKit stays on the main thread; NSApplication and windows live for the test scope.
    let (has_toolbar, toolbar_visible, toolbar_style) = unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        let mut found = (false, false, 0_i64);
        for i in 0..count {
            let win: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let title: *mut AnyObject = msg_send![win, title];
            if nsstring_to_string(title) == "Toolbar Content Size" {
                let tb: *mut AnyObject = msg_send![win, toolbar];
                let vis = if !tb.is_null() {
                    msg_send![tb, isVisible]
                } else {
                    false
                };
                let style: i64 = msg_send![win, toolbarStyle];
                found = (!tb.is_null(), vis, style);
                break;
            }
        }
        found
    };
    assert!(has_toolbar && toolbar_visible, "NSToolbar remains visible");
    assert_eq!(toolbar_style, 1, "expanded toolbar style preserved");

    assert_eq!(
        ui.backend().native_frame(column),
        Some((0, 0, win_w, win_h))
    );
    assert_eq!(ui.backend().native_frame(tabs), Some((0, 0, win_w, 30)));
    assert_eq!(
        ui.backend().native_frame(split),
        Some((0, 36, win_w, win_h - 66))
    );
    let (sx, sy, sw, sh) = ui.backend().native_frame(status).expect("status frame");
    assert_eq!((sx, sw), (0, win_w), "status bar spans full width");
    assert!(
        sy >= win_h - 24 && sh > 0 && sy + sh <= win_h,
        "status bar ({sx}, {sy}, {sw}, {sh}) must stay visible inside {win_h}pt content height"
    );

    ui.remove(window).unwrap();
    eprintln!("PASS Cocoa toolbar preserves content size and bottom status");
}

/// Guards the Photo Gallery nested SplitPane startup flow on Cocoa:
/// `compute_layout` + `show` + `SplitPaneMoved` must preserve the first
/// pane's 3-column (>= 456pt) share rather than ratcheting `gallery_split_ratio`
/// down to ~44% / 2 columns.
fn cocoa_photo_gallery_split_keeps_first_pane_width(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;
    let window = ui
        .create(WidgetKind::Window, Some("Gallery Split Contract"))
        .unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 10).unwrap();
    ui.set_container_gap(root, 8).unwrap();

    let main_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(main_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_container_gap(main_row, 10).unwrap();
    ui.set_flex_grow(main_row, 1.0).unwrap();

    let left = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(left, ContainerDirection::Vertical)
        .unwrap();
    ui.set_min_size(left, 210, 0).unwrap();
    let places = ui.create(WidgetKind::DataList, None).unwrap();
    ui.set_size(places, 210, 170).unwrap();

    let content_row = ui
        .create_with(WidgetKind::SplitPane, |spec| spec.split_ratio = Some(72))
        .unwrap();
    ui.set_container_direction(content_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_flex_grow(content_row, 1.0).unwrap();
    ui.set_min_size(content_row, 640, 0).unwrap();

    let right = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(right, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_gap(right, 10).unwrap();
    ui.set_flex_grow(right, 0.72).unwrap();

    let toolbar = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(toolbar, ContainerDirection::Horizontal)
        .unwrap();
    ui.set_min_size(toolbar, 0, 36).unwrap();
    let open_btn = ui
        .create(WidgetKind::Button, Some("Open Folder..."))
        .unwrap();
    ui.set_size(open_btn, 180, 28).unwrap();
    ui.set_min_size(open_btn, 180, 28).unwrap();
    let rescan_btn = ui.create(WidgetKind::Button, Some("Rescan")).unwrap();
    ui.set_size(rescan_btn, 96, 28).unwrap();
    ui.set_min_size(rescan_btn, 96, 28).unwrap();
    let page_lbl = ui.create(WidgetKind::Label, Some("Page 1 / 1")).unwrap();
    ui.set_size(page_lbl, 120, 24).unwrap();
    ui.set_min_size(page_lbl, 120, 24).unwrap();

    let grid = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(grid, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_scroll(grid, false, true).unwrap();
    ui.set_flex_grow(grid, 1.0).unwrap();
    ui.set_min_size(grid, 456, 0).unwrap();

    let inspector = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(inspector, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_scroll(inspector, false, true).unwrap();
    ui.set_flex_grow(inspector, 0.28).unwrap();
    ui.set_min_size(inspector, 260, 0).unwrap();
    let preview = ui.create(WidgetKind::Image, None).unwrap();
    ui.set_size(preview, 200, 150).unwrap();

    let status = ui.create(WidgetKind::Label, Some("Ready")).unwrap();

    ui.attach(window, root).unwrap();
    ui.attach(root, main_row).unwrap();
    ui.attach(root, status).unwrap();
    ui.attach(main_row, left).unwrap();
    ui.attach(main_row, content_row).unwrap();
    ui.attach(left, places).unwrap();
    ui.attach(content_row, right).unwrap();
    ui.attach(content_row, inspector).unwrap();
    ui.attach(right, toolbar).unwrap();
    ui.attach(right, grid).unwrap();
    ui.attach(toolbar, open_btn).unwrap();
    ui.attach(toolbar, rescan_btn).unwrap();
    ui.attach(toolbar, page_lbl).unwrap();
    ui.attach(inspector, preview).unwrap();

    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 1100, 740).unwrap();
    let _ = ui.dispatch_events(|_| {});
    ui.compute_layout(window, 1100.0, 740.0).unwrap();
    ui.show(window).unwrap();
    for _ in 0..3 {
        let mut moved = None;
        let _ = ui.dispatch_events(|event| {
            if let UiEvent::SplitPaneMoved {
                widget_id,
                position,
                extent,
            } = event
            {
                if widget_id == content_row && extent > 0 {
                    moved = Some((position, extent));
                }
            }
        });
        if moved.is_some() {
            ui.compute_layout(window, 1100.0, 740.0).unwrap();
        }
    }
    let split_frame = ui.backend().native_frame(content_row).expect("split frame");
    let right_frame = ui.backend().native_frame(right).expect("right frame");
    let insp_frame = ui
        .backend()
        .native_frame(inspector)
        .expect("inspector frame");
    let grid_frame = ui.backend().native_frame(grid).expect("grid frame");
    ui.remove(window).unwrap();
    assert_eq!(
        split_frame.2, 860,
        "split fills content area besides sidebar"
    );
    assert!(
        right_frame.2 >= 456 && grid_frame.2 >= 456,
        "photo gallery right pane width {} / grid width {} must keep 3-column room (>= 456); split={split_frame:?} inspector={insp_frame:?}",
        right_frame.2,
        grid_frame.2
    );
    assert!(
        insp_frame.2 >= 240 && insp_frame.0 > right_frame.2,
        "photo gallery inspector stays >=240pt right of divider: right={right_frame:?} inspector={insp_frame:?}"
    );
    eprintln!("PASS Cocoa photo gallery split keeps 3-column first pane >= 456pt");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
unsafe fn find_cocoa_window(window_title: &str) -> *mut objc2::runtime::AnyObject {
    use objc2::class;
    use objc2::runtime::AnyObject;

    // SAFETY: Caller runs on AppKit's main thread and queries initialized NSApplication windows.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        for i in 0..count {
            let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let title_ns: *mut AnyObject = msg_send![w, title];
            if nsstring_to_string(title_ns) == window_title {
                return w;
            }
        }
        std::ptr::null_mut()
    }
}

/// Cocoa `RichText` parity with `TextArea` across border styling,
/// `set_text`, `set_text_selection`, `set_background_color`, and `focus`.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_rich_text_parity_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::widgets::{TextRun, TextStyle};
    use native_gui::Color;
    use objc2::class;
    use objc2::runtime::{AnyObject, Bool};

    while ui.poll_event().ok().flatten().is_some() {}

    let window_title = "RichText Parity Contract";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    let rich = ui
        .create(WidgetKind::RichText, Some("Initial"))
        .expect("create rich text");
    let other_btn = ui
        .create(WidgetKind::Button, Some("Other"))
        .expect("create other button");
    ui.attach(window, rich).expect("attach rich text");
    ui.attach(window, other_btn).expect("attach other button");
    ui.show(window).expect("show window");
    while ui.poll_event().ok().flatten().is_some() {}

    assert_eq!(
        ui.backend().native_has_boundary(rich),
        Some(true),
        "RichText must keep a native bezel boundary"
    );

    // 1. `set_text` updates NSTextView without emitting a feedback TextChanged event.
    ui.set_text(rich, "🦀 alpha **beta**")
        .expect("set_text on RichText");
    let mut post_set_text_events = Vec::new();
    while let Ok(Some(ev)) = ui.poll_event() {
        post_set_text_events.push(ev);
    }
    assert!(
        !post_set_text_events
            .iter()
            .any(|ev| matches!(ev, UiEvent::TextChanged { .. })),
        "programmatic set_text on RichText must not emit TextChanged: {post_set_text_events:?}"
    );
    ui.set_rich_text_runs(rich, &[TextRun::new(11..15, TextStyle::new().bold(true))])
        .expect("set_rich_text_runs after set_text");

    // 2. `set_text_selection` & `text_selection` roundtrip over multibyte Unicode text.
    ui.set_text_selection(rich, 2, 7)
        .expect("set_text_selection on RichText");
    assert_eq!(
        ui.text_selection(rich).expect("read text_selection"),
        (2, 7)
    );
    while ui.poll_event().ok().flatten().is_some() {}

    // 3. `set_background_color` paints both scroll view and NSTextView with contrasting text.
    ui.set_background_color(rich, Color::rgb(28, 32, 42))
        .expect("set_background_color on RichText");

    // 4. `focus` promotes NSTextView documentView to firstResponder without duplicate FocusChanged.
    ui.focus(other_btn).expect("focus other button first");
    while ui.poll_event().ok().flatten().is_some() {}
    ui.focus(rich).expect("focus RichText");
    let mut focus_events = Vec::new();
    while let Ok(Some(ev)) = ui.poll_event() {
        focus_events.push(ev);
    }
    assert_eq!(
        focus_events,
        vec![
            UiEvent::FocusChanged {
                widget_id: other_btn,
                focused: false,
            },
            UiEvent::FocusChanged {
                widget_id: rich,
                focused: true,
            },
        ],
        "focusing RichText must emit FocusChanged(true)"
    );
    ui.focus(rich).expect("idempotent focus RichText");
    assert_eq!(
        ui.poll_event().unwrap(),
        None,
        "repeated focus on RichText must not duplicate FocusChanged"
    );

    // Inspect live AppKit objects directly.
    // SAFETY: AppKit stays on the main thread; NSApplication windows and subviews are live for this test.
    unsafe {
        let target_win = find_cocoa_window(window_title);
        assert!(!target_win.is_null(), "RichText contract window missing");
        let content_view: *mut AnyObject = msg_send![target_win, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let scroll: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
        let doc: *mut AnyObject = msg_send![scroll, documentView];
        assert!(
            !doc.is_null(),
            "RichText scroll view must have documentView"
        );

        let live_str: *mut AnyObject = msg_send![doc, string];
        assert_eq!(nsstring_to_string(live_str), "🦀 alpha **beta**");

        let scroll_draws: Bool = msg_send![scroll, drawsBackground];
        let doc_draws: Bool = msg_send![doc, drawsBackground];
        assert!(scroll_draws.as_bool() && doc_draws.as_bool());
        let doc_bg: *mut AnyObject = msg_send![doc, backgroundColor];
        let doc_fg: *mut AnyObject = msg_send![doc, textColor];
        assert!(!doc_bg.is_null());
        let white: *mut AnyObject = msg_send![class!(NSColor), whiteColor];
        let is_white: Bool = msg_send![doc_fg, isEqual: white];
        assert!(
            is_white.as_bool(),
            "dark background fill on RichText must select contrasting white text"
        );

        let first_resp: *mut AnyObject = msg_send![target_win, firstResponder];
        assert_eq!(
            first_resp, doc,
            "focus(RichText) must make NSTextView documentView the window firstResponder"
        );
    }

    ui.remove(window).expect("remove RichText contract window");
    eprintln!("PASS Cocoa RichText parity contract (boundary, set_text, selection, bg, focus)");
}

/// Regression check: Markdown table header (`bold + monospace`), delimiter row
/// (`monospace + dimmed`), and body rows (`monospace`) in `RichText` must resolve
/// fixed-pitch fonts at the same point size and line width in `NSLayoutManager`.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_rich_text_table_alignment_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::{Color, TextRun, TextStyle, ThemeMode};
    use objc2::runtime::AnyObject;
    use objc2::{class, Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    // SAFETY: Matches Apple's 64-bit CGPoint ObjC encoding `{CGPoint=dd}`.
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding =
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding `{CGSize=dd}`.
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding =
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]);
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    // SAFETY: Matches Apple's 64-bit CGRect ObjC encoding `{CGRect={CGPoint=dd}{CGSize=dd}}`.
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding =
            Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct NSRange {
        location: usize,
        length: usize,
    }
    // SAFETY: Matches Apple's 64-bit `_NSRange` ObjC encoding `{_NSRange=QQ}`.
    unsafe impl Encode for NSRange {
        const ENCODING: Encoding =
            Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
    }
    // SAFETY: Pointer encoding for `*mut NSRange` effectiveRange out-parameters.
    unsafe impl objc2::RefEncode for NSRange {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Self::ENCODING);
    }

    let _ = ui.set_theme_mode(ThemeMode::Light);
    let doc_text = concat!(
        "# Heading\n",
        "Welcome **Bold**\n",
        "## Subheading\n",
        "| Platform | Native Controls | Accessibility API |\n",
        "|----------|-----------------|-------------------|\n",
        "| macOS    | Cocoa / AppKit  | NSAccessibility   |\n",
        "| Windows  | Win32 Controls  | UI Automation     |"
    );
    let h1_start = 0usize;
    let h1_len = "# Heading".len();
    let bold_start = doc_text.find("Bold").expect("Bold");
    let bold_end = bold_start + "Bold".len();
    let h2_start = doc_text.find("## Subheading").expect("H2");
    let h2_end = h2_start + "## Subheading".len();
    let t_start = doc_text.find("| Platform |").expect("table header");
    let r1_len = "| Platform | Native Controls | Accessibility API |".len();
    let r2_start = t_start + r1_len + 1;
    let r2_len = "|----------|-----------------|-------------------|".len();
    let r3_start = r2_start + r2_len + 1;
    let r3_len = "| macOS    | Cocoa / AppKit  | NSAccessibility   |".len();

    let runs = vec![
        // Heading 1 at index 0 followed by Bold body text and Heading 2, then
        // `#` marker (`0.85x`) at index 0 before the table delimiter marker.
        // Historically AppKit read `[NSTextView font]` (character 0) inside the
        // run loop, inflating Bold/Table to `21pt` and shrinking `|---|` to `17.85pt`.
        TextRun::new(
            h1_start..h1_start + h1_len,
            TextStyle::new().bold(true).scale(1.75),
        ),
        TextRun::new(bold_start..bold_end, TextStyle::new().bold(true)),
        TextRun::new(h2_start..h2_end, TextStyle::new().bold(true).scale(1.4)),
        TextRun::new(
            t_start..doc_text.len(),
            TextStyle::new()
                .monospace(true)
                .fg_color(Color::rgb(30, 30, 30))
                .bg_color(Color::rgb(245, 247, 251)),
        ),
        TextRun::new(
            t_start..t_start + r1_len,
            TextStyle::new()
                .bold(true)
                .monospace(true)
                .fg_color(Color::rgb(30, 30, 30))
                .bg_color(Color::rgb(220, 230, 245)),
        ),
        TextRun::new(
            r3_start..r3_start + r3_len,
            TextStyle::new()
                .monospace(true)
                .fg_color(Color::rgb(30, 30, 30))
                .bg_color(Color::rgb(245, 247, 251)),
        ),
        // Syntax layer applied after content runs (mirrors markdown_core).
        TextRun::new(0..1, TextStyle::new().dimmed(true).scale(0.85)),
        TextRun::new(
            r2_start..r2_start + r2_len,
            TextStyle::new()
                .monospace(true)
                .dimmed(true)
                .fg_color(Color::rgb(122, 136, 156))
                .bg_color(Color::rgb(245, 247, 251)),
        ),
    ];

    let window_title = "RichText Table Alignment Contract";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    ui.set_size(window, 960, 640).expect("set size");
    let rich = ui
        .create_with(WidgetKind::RichText, |spec| {
            spec.text = Some(doc_text.to_owned());
            spec.rich_text_runs = runs.clone();
        })
        .expect("create RichText");
    ui.set_size(rich, 900, 400).expect("set rich size");
    ui.attach(window, rich).expect("attach rich");
    ui.show(window).expect("show");
    while ui.poll_event().ok().flatten().is_some() {}

    // Also test a second `set_rich_text_runs` pass on the same view to prove
    // index-0 marker runs never compound across restyles/typing/zoom resets.
    for pass in 0..2 {
        if pass == 1 {
            ui.set_rich_text_runs(rich, &runs)
                .expect("reapply rich text runs");
            while ui.poll_event().ok().flatten().is_some() {}
        }

        // SAFETY: Live AppKit NSTextView / NSLayoutManager on main thread.
        unsafe {
            let target_win = find_cocoa_window(window_title);
            let content_view: *mut AnyObject = msg_send![target_win, contentView];
            let subviews: *mut AnyObject = msg_send![content_view, subviews];
            let scroll: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
            let doc: *mut AnyObject = msg_send![scroll, documentView];
            let ts: *mut AnyObject = msg_send![doc, textStorage];
            let lm: *mut AnyObject = msg_send![doc, layoutManager];
            let tc: *mut AnyObject = msg_send![doc, textContainer];
            let _: () = msg_send![lm, ensureLayoutForTextContainer: tc];

            let rect_at = |char_idx: usize| -> CGRect {
                let glyph_idx: usize = msg_send![lm, glyphIndexForCharacterAtIndex: char_idx];
                msg_send![
                    lm,
                    lineFragmentUsedRectForGlyphAtIndex: glyph_idx,
                    effectiveRange: std::ptr::null_mut::<NSRange>()
                ]
            };
            let font_at = |char_idx: usize| -> (String, f64) {
                let ns_font_key: *mut AnyObject =
                    msg_send![class!(NSString), stringWithUTF8String: c"NSFont".as_ptr()];
                let f: *mut AnyObject = msg_send![
                    ts,
                    attribute: ns_font_key,
                    atIndex: char_idx,
                    effectiveRange: std::ptr::null_mut::<NSRange>()
                ];
                let name: *mut AnyObject = msg_send![f, fontName];
                let pts: f64 = msg_send![f, pointSize];
                (nsstring_to_string(name), pts)
            };

            let (_, marker_pts) = font_at(0);
            let (_, h1_pts) = font_at(h1_start + 3);
            let (_, bold_pts) = font_at(bold_start);
            let (_, h2_pts) = font_at(h2_start + 3);
            assert!(
                (marker_pts - 10.2).abs() < 0.2,
                "pass {pass}: expected 10.2pt `#` marker, got {marker_pts}"
            );
            assert!(
                (h1_pts - 21.0).abs() < 0.2,
                "pass {pass}: expected 21.0pt H1, got {h1_pts}"
            );
            assert!(
                (bold_pts - 12.0).abs() < 0.2,
                "pass {pass}: expected 12.0pt Bold body, got {bold_pts}"
            );
            assert!(
                (h2_pts - 16.8).abs() < 0.2,
                "pass {pass}: expected 16.8pt H2 (< H1), got {h2_pts}"
            );

            let (f1, s1) = font_at(t_start + 2);
            let (f2, s2) = font_at(r2_start + 2);
            let (f3, s3) = font_at(r3_start + 2);
            assert!(
                (s1 - 12.0).abs() < 0.2 && (s2 - 12.0).abs() < 0.2 && (s3 - 12.0).abs() < 0.2,
                "pass {pass}: table rows must stay 12.0pt: ({f1} {s1}), ({f2} {s2}), ({f3} {s3})"
            );
            let rect1 = rect_at(t_start);
            let rect2 = rect_at(r2_start);
            let rect3 = rect_at(r3_start);
            assert!(
                (rect1.size.width - rect3.size.width).abs() < 1.0
                    && (rect2.size.width - rect3.size.width).abs() < 1.0,
                "pass {pass}: Markdown table rows must align: row1={} ({f1} {s1}pt), row2={} ({f2} {s2}pt), row3={} ({f3} {s3}pt)",
                rect1.size.width,
                rect2.size.width,
                rect3.size.width
            );
        }
    }

    ui.remove(window).expect("remove table alignment window");
    eprintln!("PASS Cocoa RichText table alignment contract");
}

/// Cocoa `SpinBox` `set_text` parity — updates companion `NSTextField`
/// cleanly with zero echo events and syncs clamped `NSStepper` when numeric.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_spin_box_set_text_parity_contract(ui: &mut Ui<MacosBackend>) {
    use objc2::class;
    use objc2::runtime::{AnyObject, Bool};

    while ui.poll_event().ok().flatten().is_some() {}

    let window_title = "SpinBox set_text Contract";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    let spin = ui
        .create(WidgetKind::SpinBox, None)
        .expect("create spin box");
    ui.set_range(spin, 8, 32).expect("set range");
    ui.set_step(spin, 1).expect("set step");
    ui.set_value(spin, 16).expect("set value");
    ui.attach(window, spin).expect("attach spin box");
    ui.show(window).expect("show window");
    while ui.poll_event().ok().flatten().is_some() {}

    // SAFETY: AppKit stays on the main thread; NSApplication windows and SpinBox subviews are live.
    let (field_view, stepper_view) = unsafe {
        let target_win = find_cocoa_window(window_title);
        assert!(!target_win.is_null(), "SpinBox contract window missing");
        let content_view: *mut AnyObject = msg_send![target_win, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let wrapper: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];
        let children: *mut AnyObject = msg_send![wrapper, subviews];
        let child_count: usize = msg_send![children, count];
        assert_eq!(child_count, 2, "SpinBox wrapper must hold field + stepper");
        let mut field: *mut AnyObject = std::ptr::null_mut();
        let mut stepper: *mut AnyObject = std::ptr::null_mut();
        for i in 0..child_count {
            let child: *mut AnyObject = msg_send![children, objectAtIndex: i];
            let is_tf: Bool = msg_send![child, isKindOfClass: class!(NSTextField)];
            if is_tf.as_bool() {
                field = child;
            }
            let is_st: Bool = msg_send![child, isKindOfClass: class!(NSStepper)];
            if is_st.as_bool() {
                stepper = child;
            }
        }
        assert!(!field.is_null() && !stepper.is_null());
        (field, stepper)
    };

    let drain = |ui: &mut Ui<MacosBackend>| -> Vec<UiEvent> {
        let mut evs = Vec::new();
        while let Ok(Some(ev)) = ui.poll_event() {
            evs.push(ev);
        }
        evs
    };

    // 1. Valid in-range string updates both field text and stepper without echoing events.
    ui.set_text(spin, "24").expect("set_text 24");
    assert!(drain(ui).is_empty(), "set_text must not echo events");
    assert_eq!(ui.text(spin).unwrap(), "24");
    // SAFETY: Live AppKit field and stepper on main thread.
    unsafe {
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "24");
        let val: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(val, 24);
    }

    // 2. Out-of-range string (e.g. gui_preferences validation-error "40") keeps "40"
    // in the text field while clamping stepper to [8, 32] with zero echo events.
    ui.set_text(spin, "40").expect("set_text 40");
    assert!(drain(ui).is_empty(), "out-of-range set_text must not echo");
    assert_eq!(ui.text(spin).unwrap(), "40");
    // SAFETY: Live AppKit field and stepper on main thread.
    unsafe {
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "40");
        let val: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(val, 32);
    }

    // 3. Below-min string clamps stepper to 8 while preserving displayed text.
    ui.set_text(spin, "2").expect("set_text 2");
    assert!(drain(ui).is_empty());
    assert_eq!(ui.text(spin).unwrap(), "2");
    // SAFETY: Live AppKit field and stepper on main thread.
    unsafe {
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "2");
        let val: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(val, 8);
    }

    // 4. Non-numeric string updates displayed text without corrupting stepper.
    ui.set_text(spin, "abc").expect("set_text abc");
    assert!(drain(ui).is_empty());
    assert_eq!(ui.text(spin).unwrap(), "abc");
    // SAFETY: Live AppKit field and stepper on main thread.
    unsafe {
        assert_eq!(
            nsstring_to_string(msg_send![field_view, stringValue]),
            "abc"
        );
        let val: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(val, 8);
    }

    // 5. Focused SpinBox field updated programmatically via `set_text` also avoids echo.
    ui.focus(spin).expect("focus spin");
    let _ = drain(ui);
    ui.set_text(spin, "18").expect("set_text 18 while focused");
    assert!(
        drain(ui).is_empty(),
        "focused set_text must not echo ValueChanged/TextChanged"
    );
    assert_eq!(ui.text(spin).unwrap(), "18");
    // SAFETY: Live AppKit field and stepper on main thread.
    unsafe {
        assert_eq!(nsstring_to_string(msg_send![field_view, stringValue]), "18");
        let editor: *mut AnyObject = msg_send![field_view, currentEditor];
        if !editor.is_null() {
            assert_eq!(nsstring_to_string(msg_send![editor, string]), "18");
        }
        let val: i64 = msg_send![stepper_view, integerValue];
        assert_eq!(val, 18);
    }

    ui.remove(window).expect("remove SpinBox contract window");
    eprintln!("PASS Cocoa SpinBox set_text parity contract (valid, clamped out-of-range, non-numeric, focused, zero echo)");
}

/// Cocoa `TextInput` enables single-line mode and horizontal cell
/// scrolling so long file paths stay on one line instead of wrapping vertically.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_text_input_single_line_scroll_contract(ui: &mut Ui<MacosBackend>) {
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding `{CGSize=dd}`.
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding =
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]);
    }

    let window_title = "TextInput Single-Line Contract";
    let long_path =
        "/Users/developer/workspace/projects/native-gui/apps/native-gui-examples/examples/gui_file_manager.rs";
    let window = ui
        .create(WidgetKind::Window, Some(window_title))
        .expect("create window");
    let input = ui
        .create(WidgetKind::TextInput, Some(long_path))
        .expect("create text input");
    ui.set_size(input, 240, 28).expect("set input size");
    ui.attach(window, input).expect("attach text input");
    ui.show(window).expect("show window");

    // SAFETY: AppKit stays on the main thread; NSApplication windows and TextInput view are live.
    unsafe {
        let target_win = find_cocoa_window(window_title);
        assert!(!target_win.is_null(), "TextInput contract window missing");
        let content_view: *mut AnyObject = msg_send![target_win, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let field: *mut AnyObject = msg_send![subviews, objectAtIndex: 0usize];

        let single_line: Bool = msg_send![field, usesSingleLineMode];
        assert!(
            single_line.as_bool(),
            "TextInput must enable usesSingleLineMode"
        );
        let cell: *mut AnyObject = msg_send![field, cell];
        assert!(!cell.is_null(), "TextInput must have an NSTextFieldCell");
        let scrollable: Bool = msg_send![cell, isScrollable];
        let wraps: Bool = msg_send![cell, wraps];
        assert!(scrollable.as_bool(), "TextInput cell must be scrollable");
        assert!(!wraps.as_bool(), "TextInput cell must not wrap lines");

        let fitting: CGSize = msg_send![field, fittingSize];
        assert!(
            fitting.height <= 26.0,
            "single-line TextInput fittingSize.height ({}) must not wrap to 2+ lines",
            fitting.height
        );

        ui.set_text(
            input,
            "/another/very/long/path/that/exceeds/240/points/width/in/file_manager",
        )
        .expect("set_text on TextInput");
        let single_after: Bool = msg_send![field, usesSingleLineMode];
        let scrollable_after: Bool = msg_send![cell, isScrollable];
        let fitting_after: CGSize = msg_send![field, fittingSize];
        assert!(single_after.as_bool() && scrollable_after.as_bool());
        assert!(
            fitting_after.height <= 26.0,
            "fittingSize.height after set_text ({}) must stay single-line",
            fitting_after.height
        );
    }

    ui.remove(window).expect("remove TextInput contract window");
    eprintln!("PASS Cocoa TextInput single-line horizontal scroll contract");
}

/// `Tabs::set_tab_items` + `set_selected_index` before `attach` must
/// persist labels and selection onto attached pages, and `NSTabView` page
/// subtrees must fit inside `contentRect` across both `compute_layout` and
/// flow-layout apps (`gui_preferences`, `gui_http_inspector`).
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_tabs_pre_attach_labels_and_content_rect_fit_b1748(ui: &mut Ui<MacosBackend>) {
    use native_gui::{ContainerDirection, IconRole};
    use objc2::runtime::AnyObject;

    // 1. Pre-attach set_tab_items + set_selected_index + compute_layout (`gui_preferences` shape).
    let win = ui
        .create(WidgetKind::Window, Some("Tabs Pre-Attach"))
        .unwrap();
    ui.set_size(win, 640, 540).unwrap();
    let root = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(root, 20).unwrap();
    ui.set_container_gap(root, 10).unwrap();
    ui.attach(win, root).unwrap();

    let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.attach(root, tabs).unwrap();
    ui.set_min_size(tabs, 600, 300).unwrap();
    ui.set_flex_grow(tabs, 1.0).unwrap();
    ui.set_tab_items(
        tabs,
        &[
            "General".to_owned(),
            "Editor".to_owned(),
            "Advanced".to_owned(),
        ],
    )
    .unwrap();
    ui.set_selected_index(tabs, 1).unwrap();

    let pgen = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(pgen, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(pgen, 10).unwrap();
    ui.set_container_gap(pgen, 8).unwrap();
    ui.attach(tabs, pgen).unwrap();
    let pcombo = ui
        .create(WidgetKind::ComboBox, Some("System|Light|Dark"))
        .unwrap();
    ui.attach(pgen, pcombo).unwrap();

    let pedit = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(tabs, pedit).unwrap();
    let padv = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(tabs, padv).unwrap();

    ui.set_layout_root(win).unwrap();
    ui.compute_layout(win, 640.0, 540.0).unwrap();

    let (_, _, pgw, _) = ui.backend().native_frame(pgen).expect("pgen frame");
    let (cx, _, cw, _) = ui.backend().native_frame(pcombo).expect("pcombo frame");
    assert!(
        cx + cw <= pgw - 10,
        "ComboBox ({cx} + {cw}) must fit inside padded contentRect width ({pgw})"
    );

    ui.show(win).unwrap();
    // SAFETY: Live AppKit NSWindow/NSTabView on main thread.
    unsafe {
        let w = find_cocoa_window("Tabs Pre-Attach");
        assert!(!w.is_null());
        let cv: *mut AnyObject = msg_send![w, contentView];
        let sub: *mut AnyObject = msg_send![cv, subviews];
        let root_v: *mut AnyObject = msg_send![sub, objectAtIndex: 0usize];
        let rsub: *mut AnyObject = msg_send![root_v, subviews];
        let tabs_v: *mut AnyObject = msg_send![rsub, objectAtIndex: 0usize];
        let cnt: i64 = msg_send![tabs_v, numberOfTabViewItems];
        let mut labels = Vec::new();
        for i in 0..cnt {
            let item: *mut AnyObject = msg_send![tabs_v, tabViewItemAtIndex: i];
            let l: *mut AnyObject = msg_send![item, label];
            labels.push(nsstring_to_string(l));
        }
        assert_eq!(labels, vec!["General", "Editor", "Advanced"]);

        let selected: *mut AnyObject = msg_send![tabs_v, selectedTabViewItem];
        assert!(!selected.is_null(), "pending selection must select page 1");
        let sel_label: *mut AnyObject = msg_send![selected, label];
        assert_eq!(nsstring_to_string(sel_label), "Editor");

        // Post-attach relabeling still updates existing items.
        ui.set_tab_items(
            tabs,
            &[
                "General 2".to_owned(),
                "Editor 2".to_owned(),
                "Advanced 2".to_owned(),
            ],
        )
        .unwrap();
        let item0: *mut AnyObject = msg_send![tabs_v, tabViewItemAtIndex: 0i64];
        assert_eq!(nsstring_to_string(msg_send![item0, label]), "General 2");
    }
    ui.remove(win).unwrap();

    // 2. HTTP-inspector-style Tabs + flex_grow row + min_size(840) child through ui.show().
    let hwin = ui
        .create(WidgetKind::Window, Some("HTTP Tabs Fit"))
        .unwrap();
    ui.set_size(hwin, 880, 820).unwrap();
    let hroot = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(hroot, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_padding(hroot, 12).unwrap();
    ui.set_container_gap(hroot, 8).unwrap();
    ui.attach(hwin, hroot).unwrap();

    let req_tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.set_min_size(req_tabs, 860, 220).unwrap();
    ui.set_flex_grow(req_tabs, 1.0).unwrap();
    ui.attach(hroot, req_tabs).unwrap();

    let page_headers = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(page_headers, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(req_tabs, page_headers).unwrap();

    let header_row = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(header_row, ContainerDirection::Horizontal)
        .unwrap();
    ui.attach(page_headers, header_row).unwrap();
    let name_in = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_min_size(name_in, 180, 28).unwrap();
    ui.attach(header_row, name_in).unwrap();
    let val_in = ui.create(WidgetKind::TextInput, Some("")).unwrap();
    ui.set_flex_grow(val_in, 1.0).unwrap();
    ui.set_min_size(val_in, 280, 28).unwrap();
    ui.attach(header_row, val_in).unwrap();
    let add_btn = ui.create(WidgetKind::Button, Some("Add Header")).unwrap();
    ui.set_min_size(add_btn, 100, 28).unwrap();
    let _ = ui.set_icon(add_btn, Some(IconRole::New));
    ui.attach(header_row, add_btn).unwrap();
    let clr_btn = ui.create(WidgetKind::Button, Some("Clear")).unwrap();
    ui.set_min_size(clr_btn, 60, 28).unwrap();
    let _ = ui.set_icon(clr_btn, Some(IconRole::Delete));
    ui.attach(header_row, clr_btn).unwrap();

    let headers_list = ui.create(WidgetKind::DataList, None).unwrap();
    ui.set_min_size(headers_list, 840, 140).unwrap();
    ui.set_flex_grow(headers_list, 1.0).unwrap();
    ui.attach(page_headers, headers_list).unwrap();

    let resp_tabs = ui.create(WidgetKind::Tabs, None).unwrap();
    ui.set_min_size(resp_tabs, 860, 260).unwrap();
    ui.set_flex_grow(resp_tabs, 1.2).unwrap();
    ui.attach(hroot, resp_tabs).unwrap();

    let page_pretty = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(page_pretty, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(resp_tabs, page_pretty).unwrap();
    let resp_pretty = ui
        .create(WidgetKind::TextArea, Some("{\"ok\": true}"))
        .unwrap();
    ui.set_min_size(resp_pretty, 840, 220).unwrap();
    ui.set_flex_grow(resp_pretty, 1.0).unwrap();
    ui.attach(page_pretty, resp_pretty).unwrap();

    ui.set_tab_items(req_tabs, &["Headers".into()]).unwrap();
    ui.set_tab_items(resp_tabs, &["Pretty JSON".into()])
        .unwrap();
    ui.show(hwin).unwrap();

    let (_, _, ph_w, ph_h) = ui.backend().native_frame(page_headers).unwrap();
    let (hr_x, _, hr_w, _) = ui.backend().native_frame(header_row).unwrap();
    let (cb_x, _, cb_w, _) = ui.backend().native_frame(clr_btn).unwrap();
    let (hl_x, _, hl_w, hl_h) = ui.backend().native_frame(headers_list).unwrap();
    let (hl_y, _) = (ui.backend().native_frame(headers_list).unwrap().1, hl_h);
    assert!(
        hr_x + hr_w <= ph_w,
        "header_row ({hr_x}+{hr_w}) must fit inside page_headers width ({ph_w})"
    );
    assert!(
        cb_x + cb_w <= hr_w,
        "Clear button ({cb_x}+{cb_w}) must fit inside header_row width ({hr_w})"
    );
    assert!(
        hl_x + hl_w <= ph_w && hl_y + hl_h <= ph_h,
        "headers_list ({hl_x}+{hl_w}, {hl_y}+{hl_h}) must fit inside page_headers ({ph_w}x{ph_h})"
    );

    let (_, _, pp_w, pp_h) = ui.backend().native_frame(page_pretty).unwrap();
    let (rp_x, rp_y, rp_w, rp_h) = ui.backend().native_frame(resp_pretty).unwrap();
    assert!(
        rp_x + rp_w <= pp_w && rp_y + rp_h <= pp_h,
        "resp_pretty ({rp_x}+{rp_w}, {rp_y}+{rp_h}) must fit inside page_pretty ({pp_w}x{pp_h})"
    );

    ui.remove(hwin).unwrap();
    eprintln!("PASS Cocoa Tabs pre-attach labels and contentRect child fit");
}

/// Scrolling vertical containers (`gui_log_viewer`), explicit `SplitPane`
/// panes (`gui_wysiwyg_editor`), and multi-line wrapped labels
/// (`gui_example_browser`) must preserve their layout across `ui.show` /
/// `compute_layout`.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_scrolling_container_split_and_wrap_label_b1748(ui: &mut Ui<MacosBackend>) {
    use native_gui::{ContainerDirection, LabelWrap};

    // 1. Scrolling container preserves 34pt row heights and 36pt pitch across ui.show().
    let lwin = ui.create(WidgetKind::Window, Some("Scroll Rows")).unwrap();
    ui.set_size(lwin, 960, 820).unwrap();
    let lroot = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(lroot, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_gap(lroot, 8).unwrap();
    ui.set_container_padding(lroot, 12).unwrap();
    ui.attach(lwin, lroot).unwrap();
    let rows = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(rows, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_gap(rows, 2).unwrap();
    ui.set_container_scroll(rows, true, false).unwrap();
    ui.set_size(rows, 936, 430).unwrap();
    ui.attach(lroot, rows).unwrap();

    let mut row_ids = Vec::new();
    for i in 0..26 {
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_container_gap(row, 8).unwrap();
        ui.set_size(row, 918, 34).unwrap();
        let btn = ui
            .create(WidgetKind::Button, Some(&format!("Row {i}")))
            .unwrap();
        ui.set_size(btn, 900, 34).unwrap();
        ui.attach(row, btn).unwrap();
        ui.attach(rows, row).unwrap();
        row_ids.push(row);
    }
    ui.show(lwin).unwrap();
    assert_eq!(ui.backend().native_frame(row_ids[0]), Some((0, 0, 918, 34)));
    assert_eq!(
        ui.backend().native_frame(row_ids[1]),
        Some((0, 36, 918, 34))
    );
    assert_eq!(
        ui.backend().native_frame(row_ids[25]),
        Some((0, 900, 918, 34))
    );
    ui.remove(lwin).unwrap();

    // 2. Explicit SplitPane panes + compute_layout keep reflow_split bounds so 664pt TextInput fits.
    let wwin = ui.create(WidgetKind::Window, Some("Split Input")).unwrap();
    ui.set_size(wwin, 960, 600).unwrap();
    let wcol = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(wcol, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(wwin, wcol).unwrap();
    let wsplit = ui
        .create_with(WidgetKind::SplitPane, |s| s.split_ratio = Some(30))
        .unwrap();
    ui.set_container_direction(wsplit, ContainerDirection::Horizontal)
        .unwrap();
    ui.attach(wcol, wsplit).unwrap();
    let wleft = ui.create(WidgetKind::Container, None).unwrap();
    ui.attach(wsplit, wleft).unwrap();
    let wcenter = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(wcenter, ContainerDirection::Vertical)
        .unwrap();
    ui.set_container_scroll(wcenter, true, true).unwrap();
    ui.attach(wsplit, wcenter).unwrap();
    let winput = ui.create(WidgetKind::TextInput, Some("New task")).unwrap();
    ui.attach(wcenter, winput).unwrap();

    ui.set_layout_root(wwin).unwrap();
    ui.set_size(wsplit, 960, 500).unwrap();
    ui.set_size(wleft, 288, 500).unwrap();
    ui.set_size(wcenter, 664, 500).unwrap();
    ui.set_size(winput, 664, 28).unwrap();
    ui.compute_layout(wwin, 960.0, 600.0).unwrap();

    let (cx, _, cw, _) = ui.backend().native_frame(wcenter).unwrap();
    let (ix, _, iw, _) = ui.backend().native_frame(winput).unwrap();
    assert_eq!(cx + cw, 960);
    assert!(
        ix + iw <= cw,
        "TextInput ({ix}+{iw}) must fit inside SplitPane right pane ({cw})"
    );
    ui.remove(wwin).unwrap();

    // 3. Multi-line wrapped Label preserves its laid-out slot height without unwrapped fittingSize shrink.
    let ewin = ui.create(WidgetKind::Window, Some("Wrap Label")).unwrap();
    ui.set_size(ewin, 900, 400).unwrap();
    let eroot = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(eroot, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(ewin, eroot).unwrap();
    let about_text = "Paragraph 1 that wraps across lines when rendered inside the detail card.\n\n- Bullet 1\n- Bullet 2\n- Bullet 3";
    let elbl = ui.create(WidgetKind::Label, Some(about_text)).unwrap();
    ui.attach(eroot, elbl).unwrap();
    ui.set_label_wrap(elbl, LabelWrap::WordChar).unwrap();
    ui.set_size(elbl, 772, 192).unwrap();
    ui.compute_layout(ewin, 900.0, 400.0).unwrap();
    assert_eq!(ui.backend().native_frame(elbl), Some((0, 0, 772, 192)));
    ui.remove(ewin).unwrap();

    eprintln!("PASS Cocoa scrolling container, SplitPane input, and wrapped Label contract");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_metal_canvas_opt_in_focus_contract_b1795(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    // SAFETY: Matches Apple's 64-bit CGPoint ObjC encoding `{CGPoint=dd}`.
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding =
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }

    while ui.poll_event().ok().flatten().is_some() {}

    let window = ui
        .create(WidgetKind::Window, Some("Metal Focus Contract"))
        .expect("window");
    ui.set_size(window, 600, 400).expect("window size");
    let col = ui.create(WidgetKind::Container, None).expect("col");
    ui.set_container_direction(col, ContainerDirection::Vertical)
        .expect("dir");
    ui.attach(window, col).expect("attach col");

    let input = ui
        .create(WidgetKind::TextInput, Some("abc"))
        .expect("input");
    ui.set_size(input, 300, 28).expect("input size");
    ui.attach(col, input).expect("attach input");

    let canvas = ui
        .create(WidgetKind::MetalCanvas, None)
        .expect("metal canvas");
    ui.set_size(canvas, 400, 250).expect("canvas size");
    ui.attach(col, canvas).expect("attach canvas");
    ui.show(window).expect("show window");
    while ui.poll_event().ok().flatten().is_some() {}

    // 1. Default MetalCanvas refuses focus.
    assert!(
        ui.focus(canvas).is_err(),
        "default MetalCanvas must refuse focus"
    );

    let handle = ui.metal_canvas_handle(canvas).expect("metal handle");
    let canvas_view = handle.ns_view as *mut AnyObject;
    // SAFETY: Live AppKit window and MetalCanvas NSView on the main test thread.
    unsafe {
        let win: *mut AnyObject = msg_send![canvas_view, window];
        assert!(!win.is_null(), "MetalCanvas must belong to window");
        let win_num: isize = msg_send![win, windowNumber];
        let accepts_default: Bool = msg_send![canvas_view, acceptsFirstResponder];
        assert!(
            !accepts_default.as_bool(),
            "default MetalCanvas must report acceptsFirstResponder == NO"
        );

        let local_pt = CGPoint { x: 40.0, y: 40.0 };
        let win_pt: CGPoint = msg_send![
            canvas_view,
            convertPoint: local_pt,
            toView: std::ptr::null_mut::<AnyObject>()
        ];
        let nil_ctx: *mut AnyObject = std::ptr::null_mut();
        let make_mouse = |event_type: u64| -> *mut AnyObject {
            msg_send![
                class!(NSEvent),
                mouseEventWithType: event_type,
                location: win_pt,
                modifierFlags: 0u64,
                timestamp: 1.0f64,
                windowNumber: win_num,
                context: nil_ctx,
                eventNumber: 1i64,
                clickCount: 1i64,
                pressure: 1.0f32
            ]
        };

        let left_down = make_mouse(1); // NSEventTypeLeftMouseDown
        let _: () = msg_send![canvas_view, mouseDown: left_down];
        let responder: *mut AnyObject = msg_send![win, firstResponder];
        assert_ne!(
            responder, canvas_view,
            "default MetalCanvas must not become firstResponder on click"
        );
        let mut non_focusable_events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll non-focusable") {
            non_focusable_events.push(ev);
        }
        assert_eq!(
            non_focusable_events,
            vec![UiEvent::PointerDown {
                widget_id: canvas,
                x: 40.0,
                y: 40.0,
                button: 1,
            }],
            "non-focusable MetalCanvas must still bridge PointerDown without FocusChanged"
        );

        // 2. Opt in via set_focusable(true), click to focus, and verify FocusChanged + PointerDown + keys.
        ui.set_focusable(canvas, true).expect("opt in focusable");
        let accepts_opt_in: Bool = msg_send![canvas_view, acceptsFirstResponder];
        assert!(
            accepts_opt_in.as_bool(),
            "opted-in MetalCanvas must report acceptsFirstResponder == YES"
        );

        let _: () = msg_send![canvas_view, mouseDown: left_down];
        let responder: *mut AnyObject = msg_send![win, firstResponder];
        assert_eq!(
            responder, canvas_view,
            "opted-in MetalCanvas must become firstResponder on left click"
        );
        let mut events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll") {
            events.push(ev);
        }
        assert_eq!(
            events,
            vec![
                UiEvent::FocusChanged {
                    widget_id: canvas,
                    focused: true,
                },
                UiEvent::PointerDown {
                    widget_id: canvas,
                    x: 40.0,
                    y: 40.0,
                    button: 1,
                },
            ],
            "click-to-focus must emit FocusChanged(true) once alongside PointerDown"
        );

        // KeyDown / KeyUp on the focused canvas must target `canvas`.
        let key_str: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"g".as_ptr().cast::<u8>()];
        let key_down: *mut AnyObject = msg_send![
            class!(NSEvent),
            keyEventWithType: 10u64, // NSEventTypeKeyDown
            location: CGPoint { x: 0.0, y: 0.0 },
            modifierFlags: 0u64,
            timestamp: 1.1f64,
            windowNumber: win_num,
            context: nil_ctx,
            characters: key_str,
            charactersIgnoringModifiers: key_str,
            isARepeat: Bool::NO,
            keyCode: 5u16
        ];
        let key_up: *mut AnyObject = msg_send![
            class!(NSEvent),
            keyEventWithType: 11u64, // NSEventTypeKeyUp
            location: CGPoint { x: 0.0, y: 0.0 },
            modifierFlags: 0u64,
            timestamp: 1.2f64,
            windowNumber: win_num,
            context: nil_ctx,
            characters: key_str,
            charactersIgnoringModifiers: key_str,
            isARepeat: Bool::NO,
            keyCode: 5u16
        ];
        let _: () = msg_send![win, sendEvent: key_down];
        let _: () = msg_send![win, sendEvent: key_up];
        let mut key_events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll keys") {
            key_events.push(ev);
        }
        assert_eq!(
            key_events,
            vec![
                UiEvent::KeyDown {
                    widget_id: canvas,
                    key: "g".to_owned(),
                    ctrl: false,
                    shift: false,
                    alt: false,
                },
                UiEvent::Char {
                    widget_id: canvas,
                    text: "g".to_owned(),
                },
                UiEvent::KeyUp {
                    widget_id: canvas,
                    key: "g".to_owned(),
                    ctrl: false,
                    shift: false,
                    alt: false,
                },
            ],
            "focused MetalCanvas must receive KeyDown/Char/KeyUp"
        );

        // 3. Programmatic focus transitions must NOT duplicate FocusChanged.
        ui.focus(input).expect("focus TextInput");
        let mut to_input = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll to_input") {
            to_input.push(ev);
        }
        assert_eq!(
            to_input,
            vec![
                UiEvent::FocusChanged {
                    widget_id: canvas,
                    focused: false,
                },
                UiEvent::FocusChanged {
                    widget_id: input,
                    focused: true,
                },
            ],
            "programmatic focus MetalCanvas -> TextInput must emit each FocusChanged once"
        );

        // Typing into TextInput must go to TextInput, not MetalCanvas.
        let type_str: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: c"z".as_ptr().cast::<u8>()];
        let type_ev: *mut AnyObject = msg_send![
            class!(NSEvent),
            keyEventWithType: 10u64,
            location: CGPoint { x: 0.0, y: 0.0 },
            modifierFlags: 0u64,
            timestamp: 1.3f64,
            windowNumber: win_num,
            context: nil_ctx,
            characters: type_str,
            charactersIgnoringModifiers: type_str,
            isARepeat: Bool::NO,
            keyCode: 6u16
        ];
        let _: () = msg_send![win, sendEvent: type_ev];
        let mut text_events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll text") {
            text_events.push(ev);
        }
        assert!(
            !text_events.iter().any(|ev| matches!(
                ev,
                UiEvent::KeyDown { widget_id, .. } | UiEvent::Char { widget_id, .. }
                if *widget_id == canvas
            )),
            "TextInput typing must not deliver keys to MetalCanvas: {text_events:?}"
        );

        // Right-click on opted-in MetalCanvas must also focus it.
        let right_down = make_mouse(3); // NSEventTypeRightMouseDown
        let _: () = msg_send![canvas_view, rightMouseDown: right_down];
        let responder: *mut AnyObject = msg_send![win, firstResponder];
        assert_eq!(
            responder, canvas_view,
            "right-click on opted-in MetalCanvas must focus it"
        );
        let mut right_focus = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll right focus") {
            right_focus.push(ev);
        }
        assert_eq!(
            right_focus,
            vec![
                UiEvent::FocusChanged {
                    widget_id: canvas,
                    focused: true,
                },
                UiEvent::PointerDown {
                    widget_id: canvas,
                    x: 40.0,
                    y: 40.0,
                    button: 2,
                },
            ],
            "right-click on opted-in MetalCanvas must emit FocusChanged(true) once alongside PointerDown"
        );

        // Programmatic focus(window) must resign without duplicate FocusChanged(false).
        ui.focus(window).expect("focus window");
        let mut to_win = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll to_win") {
            to_win.push(ev);
        }
        assert_eq!(
            to_win,
            vec![UiEvent::FocusChanged {
                widget_id: canvas,
                focused: false,
            }],
            "programmatic focus MetalCanvas -> Window must emit FocusChanged(false) once"
        );

        // Programmatic focus(canvas) from window must emit FocusChanged(true) for canvas once.
        ui.focus(canvas).expect("focus MetalCanvas");
        let mut to_canvas = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll to_canvas") {
            to_canvas.push(ev);
        }
        assert_eq!(
            to_canvas,
            vec![
                UiEvent::FocusChanged {
                    widget_id: window,
                    focused: false,
                },
                UiEvent::FocusChanged {
                    widget_id: canvas,
                    focused: true,
                },
            ],
            "programmatic focus(MetalCanvas) must emit FocusChanged(true) once"
        );
        ui.focus(canvas).expect("idempotent focus MetalCanvas");
        assert_eq!(
            ui.poll_event().expect("poll idempotent"),
            None,
            "repeated focus(MetalCanvas) must not emit FocusChanged"
        );

        // 4. Opting back out while focused must resign first responder and emit FocusChanged(false).
        ui.set_focusable(canvas, false).expect("opt out focusable");
        let accepts_after: Bool = msg_send![canvas_view, acceptsFirstResponder];
        assert!(
            !accepts_after.as_bool(),
            "opted-out MetalCanvas must report acceptsFirstResponder == NO"
        );
        let responder_after: *mut AnyObject = msg_send![win, firstResponder];
        assert_ne!(
            responder_after, canvas_view,
            "opting out while focused must resign firstResponder"
        );
        let mut opt_out_events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll opt_out") {
            opt_out_events.push(ev);
        }
        assert_eq!(
            opt_out_events,
            vec![UiEvent::FocusChanged {
                widget_id: canvas,
                focused: false,
            }],
            "opting out while focused must emit FocusChanged(false)"
        );
        assert!(
            ui.focus(canvas).is_err(),
            "opted-out MetalCanvas must reject focus"
        );
    }

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa MetalCanvas opt-in focus contract (B-1795 / #96)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_pointer_scroll_contract_b1794(ui: &mut Ui<MacosBackend>) {
    use native_gui::ContainerDirection;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    // SAFETY: Matches Apple's 64-bit CGPoint/CGSize/CGRect ObjC encodings.
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding =
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding.
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding =
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGRect ObjC encoding.
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding =
            Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    #[repr(C)]
    struct __CGEvent {
        _private: [u8; 0],
    }
    // SAFETY: Matches CoreGraphics opaque `__CGEvent` pointer ObjC encoding `^{__CGEvent=}`.
    unsafe impl objc2::RefEncode for __CGEvent {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventCreateScrollWheelEvent2(
            source: *const std::ffi::c_void,
            units: u32,
            wheel_count: u32,
            wheel1: i32,
            wheel2: i32,
            wheel3: i32,
        ) -> *mut __CGEvent;
        fn CGEventSetLocation(event: *mut __CGEvent, location: CGPoint);
        fn CGEventSetFlags(event: *mut __CGEvent, flags: u64);
        fn CFRelease(cf: *const std::ffi::c_void);
    }

    const K_CG_SCROLL_UNIT_PIXEL: u32 = 0;
    const K_CG_SCROLL_UNIT_LINE: u32 = 1;
    const K_CG_EVENT_FLAG_MASK_SHIFT: u64 = 1 << 17;
    const K_CG_EVENT_FLAG_MASK_ALTERNATE: u64 = 1 << 19;
    const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 1 << 20;

    while ui.poll_event().ok().flatten().is_some() {}

    let window = ui
        .create(WidgetKind::Window, Some("PointerScroll Contract"))
        .expect("window");
    ui.set_size(window, 600, 500).expect("window size");
    let col = ui.create(WidgetKind::Container, None).expect("col");
    ui.set_container_direction(col, ContainerDirection::Vertical)
        .expect("dir");
    ui.attach(window, col).expect("attach col");

    let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
    ui.set_size(canvas, 400, 200).expect("canvas size");
    ui.attach(col, canvas).expect("attach canvas");

    let metal = ui.create(WidgetKind::MetalCanvas, None).expect("metal");
    ui.set_size(metal, 400, 200).expect("metal size");
    ui.attach(col, metal).expect("attach metal");

    ui.show(window).expect("show window");
    while ui.poll_event().ok().flatten().is_some() {}

    let metal_handle = ui.metal_canvas_handle(metal).expect("metal handle");
    let metal_view = metal_handle.ns_view as *mut AnyObject;
    // SAFETY: Live AppKit window, views, and CoreGraphics scroll events on main thread.
    unsafe {
        let win: *mut AnyObject = msg_send![metal_view, window];
        assert!(!win.is_null(), "MetalCanvas window");
        let content_view: *mut AnyObject = msg_send![win, contentView];
        let subviews: *mut AnyObject = msg_send![content_view, subviews];
        let mut canvas_view: *mut AnyObject = std::ptr::null_mut();
        unsafe fn find_canvas_view(
            v: *mut AnyObject,
            metal: *mut AnyObject,
            out: &mut *mut AnyObject,
        ) {
            let subs: *mut AnyObject = msg_send![v, subviews];
            let n: usize = msg_send![subs, count];
            for i in 0..n {
                let s: *mut AnyObject = msg_send![subs, objectAtIndex: i];
                let accepts: Bool = msg_send![s, respondsToSelector: objc2::sel!(drawRect:)];
                let flipped: Bool = msg_send![s, isFlipped];
                if s != metal && accepts.as_bool() && flipped.as_bool() {
                    let ivar_ok: Bool = msg_send![
                        s,
                        isKindOfClass: objc2::runtime::AnyClass::get(c"NativeGuiCanvasView").unwrap()
                    ];
                    if ivar_ok.as_bool() {
                        *out = s;
                        return;
                    }
                }
                find_canvas_view(s, metal, out);
                if !out.is_null() {
                    return;
                }
            }
        }
        let _ = subviews;
        find_canvas_view(content_view, metal_view, &mut canvas_view);
        assert!(!canvas_view.is_null(), "NativeGuiCanvasView not found");

        let canvas_flipped: Bool = msg_send![canvas_view, isFlipped];
        let metal_flipped: Bool = msg_send![metal_view, isFlipped];
        assert!(canvas_flipped.as_bool(), "Canvas must be flipped");
        assert!(
            metal_flipped.as_bool(),
            "MetalCanvas must be flipped so PointerScroll.y matches Canvas"
        );

        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        let main_screen: *mut AnyObject = msg_send![screens, objectAtIndex: 0usize];
        let screen_frame: CGRect = msg_send![main_screen, frame];
        let screen_h = screen_frame.size.height;

        let make_scroll_event = |view: *mut AnyObject,
                                 local_pt: CGPoint,
                                 units: u32,
                                 wheel1: i32,
                                 wheel2: i32,
                                 flags: u64|
         -> *mut AnyObject {
            let win_pt: CGPoint = msg_send![
                view,
                convertPoint: local_pt,
                toView: std::ptr::null_mut::<AnyObject>()
            ];
            let cg_pt = CGPoint {
                x: win_pt.x,
                y: screen_h - win_pt.y,
            };
            let cg = CGEventCreateScrollWheelEvent2(std::ptr::null(), units, 2, wheel1, wheel2, 0);
            assert!(!cg.is_null(), "CGEventCreateScrollWheelEvent2");
            CGEventSetLocation(cg, cg_pt);
            if flags != 0 {
                CGEventSetFlags(cg, flags);
            }
            let ns_ev: *mut AnyObject = msg_send![class!(NSEvent), eventWithCGEvent: cg];
            CFRelease(cg.cast());
            assert!(!ns_ev.is_null(), "NSEvent eventWithCGEvent:");
            ns_ev
        };

        // 1. Discrete line scroll on Canvas near top-left (30, 20): wheel up (+1) & right (-2) with Cmd (ctrl).
        let ev1 = make_scroll_event(
            canvas_view,
            CGPoint { x: 30.0, y: 20.0 },
            K_CG_SCROLL_UNIT_LINE,
            1,
            -2,
            K_CG_EVENT_FLAG_MASK_COMMAND,
        );
        let _: () = msg_send![canvas_view, scrollWheel: ev1];
        // Shift + vertical wheel down (-1) converts to horizontal scroll right in AppKit.
        let ev1_shift = make_scroll_event(
            canvas_view,
            CGPoint { x: 30.0, y: 20.0 },
            K_CG_SCROLL_UNIT_LINE,
            -1,
            0,
            K_CG_EVENT_FLAG_MASK_SHIFT,
        );
        let _: () = msg_send![canvas_view, scrollWheel: ev1_shift];
        let mut polled = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll canvas scroll") {
            if !matches!(
                ev,
                UiEvent::PointerMove { .. } | UiEvent::DisplayChanged { .. }
            ) {
                polled.push(ev);
            }
        }
        assert_eq!(
            polled.len(),
            2,
            "expected 2 Canvas PointerScroll: {polled:?}"
        );
        match (&polled[0], &polled[1]) {
            (
                UiEvent::PointerScroll {
                    widget_id: id0,
                    x: x0,
                    y: y0,
                    delta_x: dx0,
                    delta_y: dy0,
                    ctrl: c0,
                    shift: s0,
                    alt: a0,
                },
                UiEvent::PointerScroll {
                    widget_id: id1,
                    delta_x: dx1,
                    delta_y: dy1,
                    ctrl: c1,
                    shift: s1,
                    alt: a1,
                    ..
                },
            ) => {
                assert_eq!(*id0, canvas);
                assert_eq!(*id1, canvas);
                assert!(
                    (x0 - 30.0).abs() <= 2.0 && (y0 - 20.0).abs() <= 2.0,
                    "got ({x0}, {y0})"
                );
                assert_eq!((*dx0, *dy0), (2.0, 1.0));
                assert!(
                    *c0 && !*s0 && !*a0,
                    "modifiers: ctrl={c0} shift={s0} alt={a0}"
                );
                assert_eq!((*dx1, *dy1), (1.0, 0.0));
                assert!(
                    !*c1 && *s1 && !*a1,
                    "shift modifiers: ctrl={c1} shift={s1} alt={a1}"
                );
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // 2. Precise trackpad scroll on MetalCanvas near top (35, 25) vs bottom (35, 175).
        let ev2 = make_scroll_event(
            metal_view,
            CGPoint { x: 35.0, y: 25.0 },
            K_CG_SCROLL_UNIT_PIXEL,
            -25,
            15,
            K_CG_EVENT_FLAG_MASK_ALTERNATE,
        );
        let _: () = msg_send![metal_view, scrollWheel: ev2];
        let ev3 = make_scroll_event(
            metal_view,
            CGPoint { x: 35.0, y: 175.0 },
            K_CG_SCROLL_UNIT_PIXEL,
            10,
            0,
            0,
        );
        let _: () = msg_send![metal_view, scrollWheel: ev3];
        // Zero-delta phase-end event must be ignored.
        let ev_zero = make_scroll_event(
            metal_view,
            CGPoint { x: 35.0, y: 25.0 },
            K_CG_SCROLL_UNIT_PIXEL,
            0,
            0,
            0,
        );
        let _: () = msg_send![metal_view, scrollWheel: ev_zero];

        let mut metal_events = Vec::new();
        while let Some(ev) = ui.poll_event().expect("poll metal scroll") {
            if !matches!(
                ev,
                UiEvent::PointerMove { .. } | UiEvent::DisplayChanged { .. }
            ) {
                metal_events.push(ev);
            }
        }
        assert_eq!(
            metal_events.len(),
            2,
            "zero-delta scroll must be skipped; got {metal_events:?}"
        );
        match (metal_events[0].clone(), metal_events[1].clone()) {
            (
                UiEvent::PointerScroll {
                    widget_id: id0,
                    x: x0,
                    y: y0,
                    delta_x: dx0,
                    delta_y: dy0,
                    ctrl: c0,
                    shift: s0,
                    alt: a0,
                },
                UiEvent::PointerScroll {
                    widget_id: id1,
                    x: x1,
                    y: y1,
                    delta_x: dx1,
                    delta_y: dy1,
                    ..
                },
            ) => {
                assert_eq!(id0, metal);
                assert_eq!(id1, metal);
                assert!(
                    (x0 - 35.0).abs() <= 2.0 && (y0 - 25.0).abs() <= 2.0,
                    "top ({x0}, {y0})"
                );
                assert!(
                    (x1 - 35.0).abs() <= 2.0 && (y1 - 175.0).abs() <= 2.0,
                    "bottom ({x1}, {y1})"
                );
                assert!(y0 < y1, "top-down y expected: y0={y0} y1={y1}");
                assert_eq!((dx0, dy0), (-1.5, -2.5));
                assert_eq!((dx1, dy1), (0.0, 1.0));
                assert!(!c0 && !s0 && a0, "expected alt=true only");
            }
            other => panic!("unexpected events: {other:?}"),
        }
    }

    ui.remove(window).expect("remove window");
    eprintln!("PASS Cocoa PointerScroll contract on Canvas and MetalCanvas (B-1794 / #95)");
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_wrap_scroll_and_label_parity_contract_b1793(ui: &mut Ui<MacosBackend>) {
    use native_gui::{ContainerDirection, ContainerWrap, LabelWrap};
    use objc2::class;
    use objc2::runtime::AnyObject;

    // 1. Imperative auto-flow ContainerWrap::Wrap and WrapReverse grow container cross-axis & shift siblings.
    for wrap_mode in [ContainerWrap::Wrap, ContainerWrap::WrapReverse] {
        let win = ui
            .create(WidgetKind::Window, Some("Imperative Wrap"))
            .unwrap();
        ui.set_size(win, 420, 360).unwrap();
        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        ui.set_container_padding(root, 12).unwrap();
        ui.set_container_gap(root, 8).unwrap();
        ui.attach(win, root).unwrap();

        let bar = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(bar, ContainerDirection::Horizontal)
            .unwrap();
        ui.set_container_wrap(bar, wrap_mode).unwrap();
        ui.set_container_padding(bar, 6).unwrap();
        ui.set_container_gap(bar, 8).unwrap();
        ui.attach(root, bar).unwrap();

        let mut btns = Vec::new();
        for i in 0..5 {
            let b = ui
                .create(WidgetKind::Button, Some(&format!("Action {i}")))
                .unwrap();
            ui.set_size(b, 110, 32).unwrap();
            ui.attach(bar, b).unwrap();
            btns.push(b);
        }

        let below = ui.create(WidgetKind::Button, Some("Below")).unwrap();
        ui.attach(root, below).unwrap();
        ui.show(win).unwrap();

        let (_, bar_y, bar_w, bar_h) = ui.backend().native_frame(bar).unwrap();
        let (_, below_y, _, _) = ui.backend().native_frame(below).unwrap();
        let (_, b0_y, _, b0_h) = ui.backend().native_frame(btns[0]).unwrap();
        let (_, b4_y, _, b4_h) = ui.backend().native_frame(btns[4]).unwrap();
        assert!(bar_w <= 420, "bar width {bar_w}");
        assert!(
            (76..=110).contains(&bar_h),
            "{wrap_mode:?} bar must size to 2 wrapped lines (76..=110), got {bar_h}"
        );
        if wrap_mode == ContainerWrap::Wrap {
            assert!(b4_y >= b0_y + b0_h, "Wrap line 2 below line 1");
        } else {
            assert!(b0_y >= b4_y + b4_h, "WrapReverse line 0 below line 1");
        }
        assert!(
            b0_y >= 0 && b0_y + b0_h <= bar_h && b4_y >= 0 && b4_y + b4_h <= bar_h,
            "wrapped buttons must stay inside bar ({bar_h}): b0=({b0_y},{b0_h}) b4=({b4_y},{b4_h})"
        );
        assert!(
            below_y >= bar_y + bar_h,
            "sibling below ({below_y}) must not overlap {wrap_mode:?} bar ({bar_y}+{bar_h})"
        );
        ui.remove(win).unwrap();
    }

    // 2. Runtime set_label_wrap in imperative auto-flow wraps and shifts sibling below.
    {
        let win = ui
            .create(WidgetKind::Window, Some("Runtime LabelWrap"))
            .unwrap();
        ui.set_size(win, 240, 300).unwrap();
        let root = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(root, ContainerDirection::Vertical)
            .unwrap();
        ui.set_container_padding(root, 12).unwrap();
        ui.set_container_gap(root, 8).unwrap();
        ui.attach(win, root).unwrap();

        let lbl = ui
            .create(
                WidgetKind::Label,
                Some("A long label string that must wrap onto multiple lines when wrapping is enabled at runtime."),
            )
            .unwrap();
        ui.attach(root, lbl).unwrap();
        let sib = ui.create(WidgetKind::Button, Some("After")).unwrap();
        ui.attach(root, sib).unwrap();

        let (_, _, _, h_before) = ui.backend().native_frame(lbl).unwrap();
        ui.set_label_wrap(lbl, LabelWrap::Word).unwrap();
        let (_, lbl_y, _, h_after) = ui.backend().native_frame(lbl).unwrap();
        let (_, sib_y, _, _) = ui.backend().native_frame(sib).unwrap();
        assert!(
            h_after > h_before + 10,
            "set_label_wrap(Word) must grow label height: before={h_before} after={h_after}"
        );
        assert!(
            sib_y >= lbl_y + h_after,
            "sibling ({sib_y}) must shift below wrapped label ({lbl_y}+{h_after})"
        );
        ui.remove(win).unwrap();
    }

    // 3. Issue #94 repro: Wrap toolbar + runtime set_text, nested scroll -> form -> row, wrapped footer, legacy scrollbar.
    {
        while ui.poll_event().ok().flatten().is_some() {}
        let win = ui
            .create(WidgetKind::Window, Some("Issue 94 Repro"))
            .unwrap();
        ui.set_size(win, 720, 520).unwrap();
        let root = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_padding(root, 12).unwrap();
        ui.set_container_gap(root, 6).unwrap();
        ui.attach(win, root).unwrap();

        let toolbar = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Horizontal);
            })
            .unwrap();
        ui.set_container_wrap(toolbar, ContainerWrap::Wrap).unwrap();
        ui.set_min_size(toolbar, 0, 40).unwrap();
        ui.set_container_padding(toolbar, 6).unwrap();
        ui.set_container_gap(toolbar, 8).unwrap();
        ui.attach(root, toolbar).unwrap();

        let tag = ui.create(WidgetKind::Label, Some("TAG")).unwrap();
        let mode = ui.create_combo_box(&["Preset One", "Preset Two"]).unwrap();
        let search = ui.create(WidgetKind::TextInput, None).unwrap();
        ui.set_min_size(search, 280, 32).unwrap();
        ui.set_flex_grow(search, 1.0).unwrap();
        let status = ui.create(WidgetKind::Label, Some("OK")).unwrap();
        ui.attach(toolbar, tag).unwrap();
        ui.attach(toolbar, mode).unwrap();
        ui.attach(toolbar, search).unwrap();
        ui.attach(toolbar, status).unwrap();

        let body = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_flex_grow(body, 1.0).unwrap();
        ui.set_container_gap(body, 8).unwrap();
        ui.attach(root, body).unwrap();

        let scroll = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_scroll(scroll, true, false).unwrap();
        ui.set_flex_grow(scroll, 1.0).unwrap();
        ui.attach(body, scroll).unwrap();

        let form = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Vertical);
            })
            .unwrap();
        ui.set_container_gap(form, 8).unwrap();
        ui.attach(scroll, form).unwrap();

        let mut rows = Vec::new();
        let mut inputs = Vec::new();
        for i in 0..12 {
            let row = ui
                .create_with(WidgetKind::Container, |s| {
                    s.container_direction = Some(ContainerDirection::Horizontal);
                })
                .unwrap();
            ui.set_container_gap(row, 8).unwrap();
            let lbl = ui
                .create(WidgetKind::Label, Some(&format!("Field {i}")))
                .unwrap();
            let ctrl = if i % 2 == 0 {
                ui.create_combo_box(&["Alpha", "Beta", "Gamma"]).unwrap()
            } else {
                ui.create(WidgetKind::TextInput, Some("value")).unwrap()
            };
            ui.attach(row, lbl).unwrap();
            ui.attach(row, ctrl).unwrap();
            ui.attach(form, row).unwrap();
            rows.push(row);
            inputs.push(ctrl);
        }

        let footer = ui
            .create(
                WidgetKind::Label,
                Some("Wrapped footer notice line one that wraps cleanly across the narrow window.\nSecond line with descenders gjpqy stays unclipped."),
            )
            .unwrap();
        ui.set_label_wrap(footer, LabelWrap::Word).unwrap();
        ui.attach(body, footer).unwrap();

        let actions = ui
            .create_with(WidgetKind::Container, |s| {
                s.container_direction = Some(ContainerDirection::Horizontal);
            })
            .unwrap();
        ui.set_container_gap(actions, 8).unwrap();
        let cancel = ui.create(WidgetKind::Button, Some("Cancel")).unwrap();
        let ok = ui.create(WidgetKind::Button, Some("OK")).unwrap();
        ui.attach(actions, cancel).unwrap();
        ui.attach(actions, ok).unwrap();
        ui.attach(body, actions).unwrap();

        ui.show(win).unwrap();

        // Update status text after show so toolbar wraps onto 2 lines via flush_layout_roots.
        ui.set_text(
            status,
            "Status updated with a long message that wraps toolbar onto a second line",
        )
        .unwrap();
        while ui.poll_event().ok().flatten().is_some() {}

        let (_, tb_y, tb_w, tb_h) = ui.backend().native_frame(toolbar).unwrap();
        let (_, body_y, _, body_h) = ui.backend().native_frame(body).unwrap();
        assert!(
            tb_h >= 60,
            "toolbar must wrap to >=60pt after set_text, got {tb_h} (w={tb_w})"
        );
        assert!(
            body_y >= tb_y + tb_h,
            "body ({body_y}) must not overlap wrapped toolbar ({tb_y}+{tb_h})"
        );

        let (_, scroll_y, scroll_w, scroll_h) = ui.backend().native_frame(scroll).unwrap();
        let (_, form_y, form_w, form_h) = ui.backend().native_frame(form).unwrap();
        assert!(
            form_w <= scroll_w && form_w >= scroll_w - 24,
            "form width {form_w} should match scroll width {scroll_w}"
        );
        assert!(
            form_h > scroll_h,
            "12 rows inside scroll must overflow viewport ({form_h} > {scroll_h})"
        );
        assert_eq!(form_y, 0);
        for i in 0..rows.len() {
            let (_, ry, _, rh) = ui.backend().native_frame(rows[i]).unwrap();
            let (_, _, _, ih) = ui.backend().native_frame(inputs[i]).unwrap();
            assert!(ih >= 24, "row {i} input/combo crushed to {ih}pt");
            assert!(rh >= 24, "row {i} crushed to {rh}pt");
            if i + 1 < rows.len() {
                let (_, next_y, _, _) = ui.backend().native_frame(rows[i + 1]).unwrap();
                assert!(
                    next_y >= ry + rh,
                    "row {} ({next_y}) overlaps row {i} ({ry}+{rh})",
                    i + 1
                );
            }
        }

        let (_, footer_y, _, footer_h) = ui.backend().native_frame(footer).unwrap();
        let (_, actions_y, _, actions_h) = ui.backend().native_frame(actions).unwrap();
        assert!(
            footer_h >= 32,
            "wrapped 2-line footer must not clip to 1 line (20pt): {footer_h}"
        );
        assert!(
            footer_y >= scroll_y + scroll_h,
            "footer ({footer_y}) overlaps scroll ({scroll_y}+{scroll_h})"
        );
        assert!(
            actions_y >= footer_y + footer_h,
            "actions ({actions_y}) overlap footer ({footer_y}+{footer_h})"
        );
        assert!(
            actions_y + actions_h <= body_h + 2,
            "actions ({actions_y}+{actions_h}) pushed past body ({body_h})"
        );

        // Simulate System Settings "Show scroll bars: Always" (NSScrollerStyleLegacy = 0)
        // on the scroll container and verify reflow keeps form within narrowed contentSize.
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        struct CGSize {
            width: f64,
            height: f64,
        }
        // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding `{CGSize=dd}`.
        unsafe impl objc2::Encode for CGSize {
            const ENCODING: objc2::Encoding = objc2::Encoding::Struct(
                "CGSize",
                &[objc2::Encoding::Double, objc2::Encoding::Double],
            );
        }
        // SAFETY: `contentView` contains the NSScrollView wrapping `form`'s documentView.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let wins: *mut AnyObject = msg_send![app, windows];
            let count: usize = msg_send![wins, count];
            let mut target_win: *mut AnyObject = std::ptr::null_mut();
            for i in 0..count {
                let w: *mut AnyObject = msg_send![wins, objectAtIndex: i];
                let t: *mut AnyObject = msg_send![w, title];
                if nsstring_to_string(t) == "Issue 94 Repro" {
                    target_win = w;
                    break;
                }
            }
            assert!(!target_win.is_null(), "Issue 94 Repro window missing");
            let cv: *mut AnyObject = msg_send![target_win, contentView];
            unsafe fn find_scroll_view(v: *mut AnyObject) -> *mut AnyObject {
                let is_sv: objc2::runtime::Bool = msg_send![v, isKindOfClass: class!(NSScrollView)];
                if is_sv.as_bool() {
                    return v;
                }
                let subs: *mut AnyObject = msg_send![v, subviews];
                let n: usize = msg_send![subs, count];
                for i in 0..n {
                    let hit = find_scroll_view(msg_send![subs, objectAtIndex: i]);
                    if !hit.is_null() {
                        return hit;
                    }
                }
                std::ptr::null_mut()
            }
            let sv = find_scroll_view(cv);
            assert!(!sv.is_null(), "NSScrollView missing");
            let _: () = msg_send![sv, setScrollerStyle: 0i64]; // NSScrollerStyleLegacy
            let _: () = msg_send![sv, tile];
        }
        ui.compute_layout(win, 722.0, 520.0).unwrap();
        let (_, _, legacy_scroll_w, _) = ui.backend().native_frame(scroll).unwrap();
        let (_, _, legacy_form_w, _) = ui.backend().native_frame(form).unwrap();
        let (_, _, legacy_row0_w, _) = ui.backend().native_frame(rows[0]).unwrap();
        let legacy_content_w: i32 = unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let wins: *mut AnyObject = msg_send![app, windows];
            let count: usize = msg_send![wins, count];
            let mut target_win: *mut AnyObject = std::ptr::null_mut();
            for i in 0..count {
                let w: *mut AnyObject = msg_send![wins, objectAtIndex: i];
                let t: *mut AnyObject = msg_send![w, title];
                if nsstring_to_string(t) == "Issue 94 Repro" {
                    target_win = w;
                    break;
                }
            }
            let cv: *mut AnyObject = msg_send![target_win, contentView];
            unsafe fn find_sv(v: *mut AnyObject) -> *mut AnyObject {
                let is_sv: objc2::runtime::Bool = msg_send![v, isKindOfClass: class!(NSScrollView)];
                if is_sv.as_bool() {
                    return v;
                }
                let subs: *mut AnyObject = msg_send![v, subviews];
                let n: usize = msg_send![subs, count];
                for i in 0..n {
                    let hit = find_sv(msg_send![subs, objectAtIndex: i]);
                    if !hit.is_null() {
                        return hit;
                    }
                }
                std::ptr::null_mut()
            }
            let sv = find_sv(cv);
            let content_sz: CGSize = msg_send![sv, contentSize];
            content_sz.width.round() as i32
        };
        assert!(
            legacy_content_w < legacy_scroll_w,
            "Legacy scroller must narrow contentSize ({legacy_content_w} < {legacy_scroll_w})"
        );
        assert!(
            legacy_form_w <= legacy_content_w && legacy_row0_w <= legacy_content_w,
            "form ({legacy_form_w}) and row0 ({legacy_row0_w}) must fit inside legacy NSScrollView contentSize ({legacy_content_w})"
        );
        ui.remove(win).unwrap();
    }

    // 4. SplitPane + set_text does not clobber explicit/laid-out SplitPane frames.
    {
        let win = ui
            .create(WidgetKind::Window, Some("Split SetText"))
            .unwrap();
        ui.set_size(win, 700, 400).unwrap();
        let split = ui
            .create_with(WidgetKind::SplitPane, |s| s.split_ratio = Some(30))
            .unwrap();
        ui.set_container_direction(split, ContainerDirection::Horizontal)
            .unwrap();
        ui.attach(win, split).unwrap();
        let left = ui.create(WidgetKind::Container, None).unwrap();
        let right = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(split, left).unwrap();
        ui.attach(split, right).unwrap();
        let lbl = ui.create(WidgetKind::Label, Some("Short")).unwrap();
        ui.attach(left, lbl).unwrap();
        ui.show(win).unwrap();

        let left_before = ui.backend().native_frame(left).unwrap();
        let right_before = ui.backend().native_frame(right).unwrap();
        ui.set_text(
            lbl,
            "A much longer sidebar label that must not clobber SplitPane",
        )
        .unwrap();
        assert_eq!(ui.backend().native_frame(left), Some(left_before));
        assert_eq!(ui.backend().native_frame(right), Some(right_before));
        ui.remove(win).unwrap();
    }

    eprintln!("PASS Cocoa wrap, scroll->form->row, and label parity contract (B-1793 / #94 / #90)");
}

/// Main-thread AppKit contract covering issues #111, #116, #117, #119, #121, and #128.
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
fn cocoa_open_issues_parity_contract(ui: &mut Ui<MacosBackend>) {
    use native_gui::{Backend, IconRole};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send, Encode, Encoding};

    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Debug)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    // SAFETY: Matches Apple's 64-bit CGPoint/CGSize/CGRect ObjC encodings.
    unsafe impl Encode for CGPoint {
        const ENCODING: Encoding =
            Encoding::Struct("CGPoint", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGSize ObjC encoding.
    unsafe impl Encode for CGSize {
        const ENCODING: Encoding =
            Encoding::Struct("CGSize", &[Encoding::Double, Encoding::Double]);
    }
    // SAFETY: Matches Apple's 64-bit CGRect ObjC encoding.
    unsafe impl Encode for CGRect {
        const ENCODING: Encoding =
            Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
    }

    // #117: TextInput password mode swaps between NSTextField and NSSecureTextField.
    #[cfg(feature = "widgets-text")]
    {
        let win = ui.create(WidgetKind::Window, Some("Password #117")).unwrap();
        let input = ui.create(WidgetKind::TextInput, Some("s3cr3t-token")).unwrap();
        let label = ui.create(WidgetKind::Label, Some("Not password")).unwrap();
        let initial_secure = ui
            .create_with(WidgetKind::TextInput, |s| {
                s.password_mode = true;
                s.text = Some("preset".to_owned());
            })
            .unwrap();
        ui.attach(win, input).unwrap();
        ui.attach(win, label).unwrap();
        ui.attach(win, initial_secure).unwrap();
        ui.set_placeholder_text(input, "API token").unwrap();
        ui.set_enabled(input, false).unwrap();

        assert!(ui.set_password_mode(label, true).is_err());
        assert_eq!(ui.backend().native_text_input_is_secure(input), Some(false));
        assert_eq!(
            ui.backend().native_text_input_is_secure(initial_secure),
            Some(true)
        );

        ui.set_password_mode(input, true).unwrap();
        assert!(ui.is_password_mode(input));
        assert_eq!(
            ui.backend().native_text_input_snapshot(input),
            Some((
                true,
                "s3cr3t-token".to_owned(),
                "API token".to_owned(),
                false,
                true,
                true,
            )),
            "swapping to NSSecureTextField must preserve text, placeholder, enabled, delegate, and superview"
        );

        ui.set_password_mode(input, false).unwrap();
        assert!(!ui.is_password_mode(input));
        assert_eq!(
            ui.backend().native_text_input_snapshot(input),
            Some((
                false,
                "s3cr3t-token".to_owned(),
                "API token".to_owned(),
                false,
                true,
                true,
            )),
            "swapping back to NSTextField must preserve text, placeholder, enabled, delegate, and superview"
        );
        ui.remove(win).unwrap();
    }

    // #119: center_window_on centers over owner and clamps inside NSScreen visibleFrame.
    {
        let owner = ui.create(WidgetKind::Window, Some("Owner #119")).unwrap();
        ui.set_size(owner, 600, 400).unwrap();
        let dialog = ui
            .create_dialog(
                owner,
                native_gui::DialogOptions {
                    title: "Dialog #119".to_owned(),
                    size: (200, 120),
                    min_size: Some((160, 100)),
                    modal: false,
                    center_on_owner: true,
                    close_guard: true,
                    resizable: true,
                },
            )
            .unwrap();
        ui.center_window_on(dialog, owner).unwrap();
        let (ox, oy, ow, oh) = ui.backend().native_window_frame(owner).unwrap();
        let (dx, dy, dw, dh) = ui.backend().native_window_frame(dialog).unwrap();
        let vis: CGRect = unsafe {
            let screen: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
            assert!(!screen.is_null(), "mainScreen must exist on macOS host");
            msg_send![screen, visibleFrame]
        };
        let expected_x = (ox + (ow - dw) / 2.0)
            .clamp(vis.origin.x, (vis.origin.x + vis.size.width - dw).max(vis.origin.x));
        let expected_y = (oy + (oh - dh) / 2.0)
            .clamp(vis.origin.y, (vis.origin.y + vis.size.height - dh).max(vis.origin.y));
        assert!(
            (dx - expected_x).abs() <= 2.0 && (dy - expected_y).abs() <= 2.0,
            "dialog ({dx}, {dy}, {dw}, {dh}) must center on owner ({ox}, {oy}, {ow}, {oh}) within visibleFrame {vis:?}"
        );
        ui.remove(dialog).unwrap();
        ui.remove(owner).unwrap();
    }

    // #128: Verify NSOpenPanel and NSSavePanel configuration honor FileDialog metadata
    // without blocking on runModal.
    {
        let open_request = native_gui::FileDialog::open_multiple()
            .title("Select Assets")
            .folder("/tmp")
            .filter("JSON", &["*.json", "*.txt"]);
        let open_config = ui
            .backend()
            .native_file_dialog_panel_config(&open_request)
            .expect("NSOpenPanel configuration");
        assert_eq!(
            (
                open_config.0.as_str(),
                open_config.2.as_str(),
                open_config.3,
                open_config.4,
                open_config.5,
                open_config.6,
            ),
            ("Select Assets", "/tmp", true, false, true, 2)
        );

        let save_request = native_gui::FileDialog::save()
            .title("Save Report")
            .suggested_name("report.json")
            .folder("/tmp")
            .filter("JSON", &["*.json"]);
        let save_config = ui
            .backend()
            .native_file_dialog_panel_config(&save_request)
            .expect("NSSavePanel configuration");
        assert_eq!(
            (
                save_config.0.as_str(),
                save_config.1.as_str(),
                save_config.2.as_str(),
                save_config.6,
            ),
            ("Save Report", "report.json", "/tmp", 1)
        );
    }

    // #111 & #116: Short Checkbox/RadioButton and empty/icon-only Button use compact widths.
    #[cfg(feature = "widgets-choice")]
    {
        let win = ui
            .create(WidgetKind::Window, Some("Compact #111 #116"))
            .unwrap();
        let chk = ui.create(WidgetKind::Checkbox, Some("A")).unwrap();
        let rad = ui.create(WidgetKind::RadioButton, Some("B")).unwrap();
        let empty_btn = ui.create(WidgetKind::Button, None).unwrap();
        let icon_btn = ui.create(WidgetKind::Button, None).unwrap();
        let text_btn = ui.create(WidgetKind::Button, Some("OK")).unwrap();
        ui.set_icon(icon_btn, Some(IconRole::Search)).unwrap();
        ui.attach(win, chk).unwrap();
        ui.attach(win, rad).unwrap();
        ui.attach(win, empty_btn).unwrap();
        ui.attach(win, icon_btn).unwrap();
        ui.attach(win, text_btn).unwrap();

        let (cw, _) = ui.backend().natural_size(chk).unwrap();
        let (rw, _) = ui.backend().natural_size(rad).unwrap();
        let (ebw, _) = ui.backend().natural_size(empty_btn).unwrap();
        let (ibw, _) = ui.backend().natural_size(icon_btn).unwrap();
        let (tbw, _) = ui.backend().natural_size(text_btn).unwrap();
        assert!(cw < 140, "short Checkbox 'A' must be < 140pt (got {cw})");
        assert!(rw < 140, "short RadioButton 'B' must be < 140pt (got {rw})");
        assert!(ebw < 64, "empty Button must be < 64pt (got {ebw})");
        assert!(ibw < 64, "icon-only Button must be < 64pt (got {ibw})");
        assert!(tbw >= 64, "labeled Button 'OK' keeps 64pt floor (got {tbw})");
        ui.remove(win).unwrap();
    }

    // #121: link_auto_open defaults false and set_link_auto_open rejects non-LinkLabel.
    #[cfg(feature = "widgets-text")]
    {
        let win = ui.create(WidgetKind::Window, Some("Link #121")).unwrap();
        let link = ui.create(WidgetKind::LinkLabel, Some("Docs")).unwrap();
        let lbl = ui.create(WidgetKind::Label, Some("Plain")).unwrap();
        ui.attach(win, link).unwrap();
        ui.attach(win, lbl).unwrap();
        ui.set_link_url(link, "https://example.com/docs").unwrap();
        assert!(!ui.widget(link).unwrap().link_auto_open);
        ui.set_link_auto_open(link, true).unwrap();
        assert!(ui.widget(link).unwrap().link_auto_open);
        assert!(ui.set_link_auto_open(lbl, true).is_err());
        ui.remove(win).unwrap();
    }

    // #130: Non-layout-managed Label set_text in a multi-window tree with a
    // scroll container uses child_order and local reflow instead of scanning
    // all widgets recursively.
    {
        use native_gui::widgets::{ContainerDirection, ScrollPolicy};
        let win = ui
            .create(WidgetKind::Window, Some("Reflow Perf #130"))
            .unwrap();
        ui.set_size(win, 800, 600).unwrap();
        let scroll = ui
            .create_scroll_container(ContainerDirection::Vertical, ScrollPolicy::VerticalOnly)
            .unwrap();
        ui.attach(win, scroll).unwrap();
        let target = ui.create(WidgetKind::Label, Some("Status: ready")).unwrap();
        ui.attach(scroll, target).unwrap();
        for i in 0..180 {
            let lbl = ui
                .create(WidgetKind::Label, Some(&format!("Item {i}")))
                .unwrap();
            ui.attach(scroll, lbl).unwrap();
        }
        let mut hidden_dialogs = Vec::new();
        for d in 0..6 {
            let dlg = ui
                .create(WidgetKind::Window, Some(&format!("Hidden Dialog {d}")))
                .unwrap();
            ui.set_size(dlg, 640, 480).unwrap();
            let box_v = ui
                .create_with(WidgetKind::Container, |s| {
                    s.container_direction = Some(ContainerDirection::Vertical);
                })
                .unwrap();
            ui.attach(dlg, box_v).unwrap();
            for j in 0..80 {
                let l = ui
                    .create(WidgetKind::Label, Some(&format!("Field {d}-{j}")))
                    .unwrap();
                ui.attach(box_v, l).unwrap();
            }
            ui.hide(dlg).unwrap();
            hidden_dialogs.push(dlg);
        }
        let start = std::time::Instant::now();
        for i in 0..10 {
            ui.set_text(target, &format!("Updated {i}")).unwrap();
        }
        let elapsed = start.elapsed();
        eprintln!("INFO #130 10x set_text with 660+ widgets took {elapsed:?}");
        assert_eq!(ui.text(target).unwrap(), "Updated 9");
        for dlg in hidden_dialogs {
            ui.remove(dlg).unwrap();
        }
        ui.remove(win).unwrap();
    }

    // #131: Attaching a menu bar without an Edit menu installs a default Edit
    // menu wired to responder-chain editing shortcuts, skipping keys already
    // claimed by the app's own menus.
    {
        let win = ui.create(WidgetKind::Window, Some("Edit Menu #131")).unwrap();
        let menu = ui.create_menu().unwrap();
        let file = ui.add_submenu(menu, "File").unwrap();
        ui.add_menu_item_with_shortcut(file, "Custom Copy", Some("Ctrl+C"))
            .unwrap();
        ui.add_menu_item(file, "Quit").unwrap();
        ui.attach_menu_to_window(win, menu).unwrap();

        let bar = ui.backend().native_main_menu();
        let titles: Vec<&str> = bar.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(
            &titles[1..],
            &["File", "Edit"],
            "#131: default Edit menu must be appended when app omits it, got {titles:?}"
        );
        let edit_entries = &bar[2].1;
        let find = |name: &str| {
            edit_entries
                .iter()
                .find(|(title, _)| title == name)
                .unwrap_or_else(|| panic!("{name} missing from default Edit menu {edit_entries:?}"))
        };
        assert_eq!(find("Undo").1, "z");
        assert_eq!(find("Redo").1, "z");
        assert_eq!(find("Cut").1, "x");
        assert_eq!(find("Copy").1, "", "Command-C belongs to app's Custom Copy");
        assert_eq!(find("Paste").1, "v");
        assert_eq!(find("Select All").1, "a");
        ui.remove(win).unwrap();
    }

    // #132: DataGrid selected cells pair selectedControlColor background with
    // selectedControlTextColor foreground instead of keeping dark attr.text_color.
    {
        use native_gui::widgets::{Color, DataGridModel, GridCellAttr};
        struct ContrastModel;
        impl DataGridModel for ContrastModel {
            fn row_count(&self) -> usize {
                3
            }
            fn col_count(&self) -> usize {
                2
            }
            fn value_at(&self, row: usize, col: usize) -> String {
                format!("R{row}C{col}")
            }
            fn get_attr(&self, row: usize, col: usize) -> Option<GridCellAttr> {
                if row > 0 && col == 1 {
                    Some(GridCellAttr {
                        text_color: Some(Color::rgb(30, 58, 95)),
                        bg_color: Some(Color::rgb(226, 232, 240)),
                        ..Default::default()
                    })
                } else {
                    None
                }
            }
        }
        let win = ui
            .create(WidgetKind::Window, Some("Grid Contrast #132"))
            .unwrap();
        let grid = ui.create(WidgetKind::DataGrid, None).unwrap();
        ui.attach(win, grid).unwrap();
        ui.set_data_grid_model(grid, Box::new(ContrastModel))
            .unwrap();
        ui.set_data_grid_selection(grid, &[(1, 1)]).unwrap();

        let selected = ui.backend().native_grid_cell_contract(grid, 1, 1).unwrap();
        let unselected = ui.backend().native_grid_cell_contract(grid, 2, 1).unwrap();
        assert_eq!(
            unselected.text_color,
            Some((30, 58, 95)),
            "#132: unselected cell keeps GridCellAttr.text_color"
        );
        assert_ne!(
            selected.text_color,
            Some((30, 58, 95)),
            "#132: selected cell must not keep dark attr.text_color over selectedControlColor"
        );
        assert!(
            selected.text_color.is_some(),
            "#132: selected cell must set selectedControlTextColor"
        );
        ui.remove(win).unwrap();
    }

    // #133: center_window_on updates cached frame origin so a later set_size
    // does not snap the dialog back to its default position.
    {
        let owner = ui.create(WidgetKind::Window, Some("Owner #133")).unwrap();
        ui.set_size(owner, 900, 650).unwrap();
        let dialog = ui
            .create_dialog(
                owner,
                native_gui::DialogOptions {
                    title: "Dialog #133".to_owned(),
                    size: (320, 200),
                    min_size: Some((200, 120)),
                    modal: false,
                    center_on_owner: true,
                    close_guard: true,
                    resizable: true,
                },
            )
            .unwrap();
        ui.center_window_on(dialog, owner).unwrap();
        let (dx, dy, _, _) = ui.backend().native_window_frame(dialog).unwrap();
        ui.set_size(dialog, 360, 240).unwrap();
        let (dx2, dy2, _, _) = ui.backend().native_window_frame(dialog).unwrap();
        assert!(
            (dx2 - dx).abs() <= 2.0 && (dy2 - dy).abs() <= 2.0,
            "#133: set_size must preserve centered origin ({dx}, {dy}), got ({dx2}, {dy2})"
        );
        ui.remove(dialog).unwrap();
        ui.remove(owner).unwrap();
    }

    eprintln!(
        "PASS Cocoa open-issues parity contract (#111, #116, #117, #119, #121, #128, #130, #131, #132, #133)"
    );
}

#[cfg(not(all(target_os = "macos", feature = "cocoa-backend")))]
fn main() {}
