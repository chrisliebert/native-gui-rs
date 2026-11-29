//! Backend-agnostic model for the accessibility example pair (CAP-001e).
//!
//! Both `gui_access` and `mock_access` drive this module: it builds a form of
//! real controls that each carry an accessible name and description, and it
//! renders the "accessibility inspector" readout — the portable role, the
//! announced name, the projected state, and the role's action vocabulary for
//! every control — from the same shared model that the native accessibility
//! bridges serve (Win32 UIA/MSAA via `WM_GETOBJECT`/`IAccessible`, GTK AT-SPI,
//! Cocoa NSAccessibility; the Mock backend is the CI oracle).
//!
//! The demo is deliberately interactive: toggling `disable_delete` disables
//! the Delete button, and the inspector's state row flips from
//! `enabled:true` to `enabled:false` with it, because both read the same
//! `AccessibilityState` projection.
//!
//! It only uses the shared `Ui` API, never backend or platform types.

#![allow(dead_code)]

use native_gui::{
    AccessibilityState, Backend, ContainerDirection, GuiError, GuiResult, IconRole, Ui, UiEvent,
    WidgetId, WidgetKind,
};

/// Widgets created by [`AccessDemo::build`].
#[derive(Debug, Clone, Copy)]
pub struct AccessDemoWidgets {
    pub window: WidgetId,
    pub root: WidgetId,
    pub heading: WidgetId,
    pub name_input: WidgetId,
    pub subscribe: WidgetId,
    pub volume: WidgetId,
    pub progress: WidgetId,
    pub favorites: WidgetId,
    pub save_button: WidgetId,
    pub delete_button: WidgetId,
    pub disable_delete: WidgetId,
    pub readout_heading: WidgetId,
    pub readout_list: WidgetId,
    pub status: WidgetId,
}

/// One inspector row: a control, its display label, and its expected portable
/// role identifier.
#[derive(Debug, Clone, Copy)]
pub struct AccessTarget {
    pub widget: WidgetId,
    pub label: &'static str,
    pub role: &'static str,
}

/// Number of interaction log lines kept in memory.
pub const MAX_LOG_LINES: usize = 6;

/// Initial logical window width shared by `gui_access` and `mock_access`.
pub const WINDOW_WIDTH: i32 = 900;
/// Initial logical window height sized so all 9 inspector rows fit on Cocoa without clipping (B-1760).
pub const WINDOW_HEIGHT: i32 = 650;
/// Vertical position of the live inspector `DataList`.
pub const READOUT_TOP: i32 = 372;
/// Minimum comfortable `readout_list` height for 9 AppKit `DataList` rows (~22 px/row + insets).
pub const READOUT_MIN_HEIGHT_FOR_ALL_ROWS: i32 = 220;
const READOUT_STATUS_GAP: i32 = 12;
const STATUS_BOTTOM_INSET: i32 = 36;
const STATUS_HEIGHT: i32 = 24;

/// Responsive geometry for `readout_list` and `status` inside a window of `(width, height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessLayout {
    pub content_width: i32,
    pub readout_height: i32,
    pub status_y: i32,
    pub status_height: i32,
}

/// Computes `readout_list` and `status` bounds for a window client size of `(width, height)`.
pub fn layout_for_window(width: i32, height: i32) -> AccessLayout {
    let content_width = (width - 40).max(360);
    let status_y = (height - STATUS_BOTTOM_INSET).max(READOUT_TOP + 100 + READOUT_STATUS_GAP);
    let readout_height = (status_y - READOUT_TOP - READOUT_STATUS_GAP).max(100);
    AccessLayout {
        content_width,
        readout_height,
        status_y,
        status_height: STATUS_HEIGHT,
    }
}

/// Accessibility walkthrough state shared by the native and headless entries.
pub struct AccessDemo {
    pub widgets: AccessDemoWidgets,
    /// The controls the inspector reports on, in display order.
    pub targets: Vec<AccessTarget>,
    /// Recent interaction log lines, oldest first.
    pub log: Vec<String>,
}

impl AccessDemo {
    /// Builds the demo form on `ui` and returns its state.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let window = ui.create(
            WidgetKind::Window,
            Some("Accessibility inspector — accessible names, roles, state"),
        )?;
        ui.set_size(window, WINDOW_WIDTH, WINDOW_HEIGHT)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;
        ui.set_position(root, 0, 0)?;
        ui.set_size(root, WINDOW_WIDTH, WINDOW_HEIGHT)?;

        let heading = ui.create(
            WidgetKind::Label,
            Some("Every control below carries an accessible name; the inspector reads the shared role/state model."),
        )?;
        ui.attach(root, heading)?;
        ui.set_position(heading, 20, 14)?;
        ui.set_size(heading, 840, 20)?;
        ui.set_min_size(heading, 840, 20)?;

        let name_label = ui.create(WidgetKind::Label, Some("User name"))?;
        ui.attach(root, name_label)?;
        ui.set_position(name_label, 20, 48)?;
        ui.set_size(name_label, 120, 20)?;
        ui.set_min_size(name_label, 120, 20)?;

        let name_input = ui.create(WidgetKind::TextInput, Some("Ada Lovelace"))?;
        ui.attach(root, name_input)?;
        ui.set_position(name_input, 150, 46)?;
        ui.set_size(name_input, 320, 26)?;
        ui.set_min_size(name_input, 320, 26)?;
        apply_metadata(
            ui,
            name_input,
            "User name",
            "Name of the account owner; typed edits announce as text changes.",
        )?;

        let subscribe = ui.create(WidgetKind::Checkbox, Some("Send release notes"))?;
        ui.attach(root, subscribe)?;
        ui.set_position(subscribe, 150, 80)?;
        ui.set_size(subscribe, 320, 24)?;
        ui.set_min_size(subscribe, 320, 24)?;
        ui.set_checked(subscribe, true)?;
        apply_metadata(
            ui,
            subscribe,
            "Send release notes",
            "Checked while release notes should be emailed; the state row reports the toggle.",
        )?;

        let volume_label = ui.create(WidgetKind::Label, Some("Volume"))?;
        ui.attach(root, volume_label)?;
        ui.set_position(volume_label, 20, 116)?;
        ui.set_size(volume_label, 120, 20)?;
        ui.set_min_size(volume_label, 120, 20)?;

        let volume = ui.create(WidgetKind::Slider, None)?;
        ui.attach(root, volume)?;
        ui.set_position(volume, 150, 112)?;
        ui.set_size(volume, 320, 30)?;
        ui.set_min_size(volume, 320, 30)?;
        ui.set_range(volume, 0, 100)?;
        ui.set_value(volume, 40)?;
        apply_metadata(
            ui,
            volume,
            "Volume",
            "Preview volume; assistive technology steps it with the increment and decrement actions.",
        )?;

        let progress_label = ui.create(WidgetKind::Label, Some("Import progress"))?;
        ui.attach(root, progress_label)?;
        ui.set_position(progress_label, 20, 152)?;
        ui.set_size(progress_label, 120, 20)?;
        ui.set_min_size(progress_label, 120, 20)?;

        let progress = ui.create(WidgetKind::ProgressBar, None)?;
        ui.attach(root, progress)?;
        ui.set_position(progress, 150, 150)?;
        ui.set_size(progress, 320, 22)?;
        ui.set_min_size(progress, 320, 22)?;
        ui.set_value(progress, 65)?;
        apply_metadata(
            ui,
            progress,
            "Import progress",
            "Read-only progress of the running import.",
        )?;

        let plan_label = ui.create(WidgetKind::Label, Some("Plan"))?;
        ui.attach(root, plan_label)?;
        ui.set_position(plan_label, 20, 186)?;
        ui.set_size(plan_label, 120, 20)?;
        ui.set_min_size(plan_label, 120, 20)?;

        let favorites = ui.create(WidgetKind::DataList, None)?;
        ui.attach(root, favorites)?;
        ui.set_position(favorites, 150, 184)?;
        ui.set_size(favorites, 320, 78)?;
        ui.set_min_size(favorites, 320, 78)?;
        ui.set_data_list_items(
            favorites,
            &[
                "Starter".to_owned(),
                "Team".to_owned(),
                "Enterprise".to_owned(),
            ],
        )?;
        ui.set_selected_index(favorites, 1)?;
        apply_metadata(
            ui,
            favorites,
            "Plan",
            "Selects the account plan; the state row reports whether a row is selected.",
        )?;

        let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
        ui.attach(root, save_button)?;
        ui.set_position(save_button, 150, 274)?;
        ui.set_size(save_button, 150, 30)?;
        ui.set_min_size(save_button, 150, 30)?;
        // ARTPROV-UI-005 (B-586): the action buttons carry stock art beside
        // their labels.
        ui.set_icon(save_button, Some(IconRole::Save))?;
        apply_metadata(
            ui,
            save_button,
            "Save document",
            "Writes the document to disk (press action).",
        )?;

        let delete_button = ui.create(WidgetKind::Button, Some("Delete"))?;
        ui.attach(root, delete_button)?;
        ui.set_position(delete_button, 320, 274)?;
        ui.set_size(delete_button, 150, 30)?;
        ui.set_min_size(delete_button, 150, 30)?;
        ui.set_icon(delete_button, Some(IconRole::Delete))?;
        ui.set_enabled(delete_button, false)?;
        apply_metadata(
            ui,
            delete_button,
            "Delete document",
            "Disabled until the document has been saved; announces as unavailable.",
        )?;

        let disable_delete = ui.create(WidgetKind::Checkbox, Some("Disable Delete button"))?;
        ui.attach(root, disable_delete)?;
        ui.set_position(disable_delete, 150, 312)?;
        ui.set_size(disable_delete, 340, 24)?;
        ui.set_min_size(disable_delete, 340, 24)?;
        ui.set_checked(disable_delete, true)?;
        apply_metadata(
            ui,
            disable_delete,
            "Disable Delete button",
            "Toggles the Delete button so the state projection is visible live.",
        )?;

        let readout_heading =
            ui.create(WidgetKind::Label, Some("Accessibility inspector (live)"))?;
        ui.attach(root, readout_heading)?;
        ui.set_position(readout_heading, 20, 348)?;
        ui.set_size(readout_heading, 400, 20)?;
        ui.set_min_size(readout_heading, 400, 20)?;

        let initial = layout_for_window(WINDOW_WIDTH, WINDOW_HEIGHT);

        let readout_list = ui.create(WidgetKind::DataList, None)?;
        ui.attach(root, readout_list)?;
        ui.set_position(readout_list, 20, READOUT_TOP)?;
        ui.set_size(readout_list, initial.content_width, initial.readout_height)?;
        ui.set_min_size(readout_list, initial.content_width, initial.readout_height)?;
        ui.set_focusable(readout_list, false)?;
        ui.set_accessible_name(readout_list, "Inspector readout")?;

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, status)?;
        ui.set_position(status, 20, initial.status_y)?;
        ui.set_size(status, initial.content_width, initial.status_height)?;
        ui.set_min_size(status, initial.content_width, initial.status_height)?;

        let widgets = AccessDemoWidgets {
            window,
            root,
            heading,
            name_input,
            subscribe,
            volume,
            progress,
            favorites,
            save_button,
            delete_button,
            disable_delete,
            readout_heading,
            readout_list,
            status,
        };

        let targets = vec![
            AccessTarget {
                widget: window,
                label: "Window",
                role: "window",
            },
            AccessTarget {
                widget: root,
                label: "Form root",
                role: "container",
            },
            AccessTarget {
                widget: name_input,
                label: "User name field",
                role: "textinput",
            },
            AccessTarget {
                widget: subscribe,
                label: "Subscribe",
                role: "checkbox",
            },
            AccessTarget {
                widget: volume,
                label: "Volume slider",
                role: "slider",
            },
            AccessTarget {
                widget: progress,
                label: "Import progress",
                role: "progressbar",
            },
            AccessTarget {
                widget: favorites,
                label: "Plan list",
                role: "list",
            },
            AccessTarget {
                widget: save_button,
                label: "Save button",
                role: "button",
            },
            AccessTarget {
                widget: delete_button,
                label: "Delete button",
                role: "button",
            },
        ];

        Ok(AccessDemo {
            widgets,
            targets,
            log: Vec::new(),
        })
    }

    /// Friendly name for a widget, falling back to its id.
    pub fn label(&self, widget_id: WidgetId) -> String {
        self.targets
            .iter()
            .find(|target| target.widget == widget_id)
            .map(|target| target.label.to_owned())
            .unwrap_or_else(|| format!("widget #{}", widget_id.0))
    }

    /// Appends a log line, keeping only the most recent [`MAX_LOG_LINES`].
    pub fn push_log(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > MAX_LOG_LINES {
            let overflow = self.log.len() - MAX_LOG_LINES;
            self.log.drain(0..overflow);
        }
    }

    /// One inspector line per target: role, announced name, projected state,
    /// and the role's action vocabulary — exactly the facts a native bridge
    /// answers from.
    pub fn readout_lines<B: Backend>(&self, ui: &Ui<B>) -> Vec<String> {
        self.targets
            .iter()
            .map(|target| {
                let meta = ui.accessibility(target.widget);
                let role = meta.map(|meta| meta.role.as_str()).unwrap_or(target.role);
                let name = meta
                    .and_then(|meta| meta.name.clone())
                    .unwrap_or_else(|| "(control text)".to_owned());
                let actions = meta
                    .map(|meta| meta.role.default_actions())
                    .unwrap_or_default()
                    .iter()
                    .map(|action| action.as_str())
                    .collect::<Vec<_>>()
                    .join(",");
                let state = ui
                    .widget(target.widget)
                    .map(AccessibilityState::of)
                    .unwrap_or(AccessibilityState {
                        enabled: false,
                        checked: None,
                        selected: false,
                    });
                format!(
                    "{}: role={role} name=\"{name}\" state={{enabled:{}, checked:{}, selected:{}}} actions=[{actions}]",
                    target.label,
                    state.enabled,
                    checked_text(state.checked),
                    state.selected,
                )
            })
            .collect()
    }

    /// Summary line: how many controls are labelled, how many project actions,
    /// and how many currently announce as unavailable.
    pub fn status_line<B: Backend>(&self, ui: &Ui<B>) -> String {
        let mut actionable = 0;
        let mut unavailable = 0;
        for target in &self.targets {
            if let Some(meta) = ui.accessibility(target.widget) {
                if !meta.role.default_actions().is_empty() {
                    actionable += 1;
                }
                if let Some(spec) = ui.widget(target.widget) {
                    if !AccessibilityState::of(spec).enabled {
                        unavailable += 1;
                    }
                }
            }
        }
        format!(
            "{} controls labelled · {actionable} with actions · {unavailable} unavailable · state rows follow the live widgets",
            self.targets.len()
        )
    }

    /// Renders the inspector list and the status line.
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let lines = self.readout_lines(ui);
        ui.set_data_list_items(self.widgets.readout_list, &lines)?;
        let status = self.status_line(ui);
        ui.set_text(self.widgets.status, &status)
    }

    /// Folds an application event into the demo: the Disable-Delete checkbox
    /// drives `set_enabled`, and every toggle/selection is logged.
    pub fn on_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<()> {
        match event {
            UiEvent::Toggled { widget_id, checked }
                if *widget_id == self.widgets.disable_delete =>
            {
                let enabled = !*checked;
                ui.set_enabled(self.widgets.delete_button, enabled)?;
                self.push_log(format!(
                    "Disable Delete → Delete announces {}",
                    if enabled { "available" } else { "unavailable" }
                ));
            }
            UiEvent::Toggled { widget_id, .. } if *widget_id == self.widgets.subscribe => {
                let subscribe = self.widgets.subscribe;
                let checked = ui.widget(subscribe).and_then(|spec| spec.checked);
                self.push_log(format!(
                    "Subscribe toggled → checked:{}",
                    checked_text(checked)
                ));
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if *widget_id == self.widgets.favorites => {
                let position = index.map(|index| index + 1).unwrap_or(0);
                self.push_log(format!("Plan selection → row {position}"));
            }
            UiEvent::Clicked { widget_id } => {
                self.push_log(format!("Click: {}", self.label(*widget_id)));
            }
            _ => {}
        }
        Ok(())
    }
}

fn checked_text(checked: Option<bool>) -> &'static str {
    match checked {
        Some(true) => "yes",
        Some(false) => "no",
        None => "n/a",
    }
}

/// Applies an accessible name/description pair.
///
/// A lane whose native accessibility bridge has not landed yet reports the
/// typed `UnsupportedCapability`; the demo then keeps running with the shared
/// model populated (the inspector still renders the name) instead of failing
/// the whole build, so the same example pair runs on every backend lane.
fn apply_metadata<B: Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    name: &str,
    description: &str,
) -> GuiResult<()> {
    for result in [
        ui.set_accessible_name(widget, name),
        ui.set_accessible_description(widget, description),
    ] {
        if let Err(err) = result {
            if !matches!(err, GuiError::UnsupportedCapability(_)) {
                return Err(err);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    fn demo() -> (Ui<MockBackend>, AccessDemo) {
        let mut ui = Ui::new(MockBackend::default());
        let demo = AccessDemo::build(&mut ui).expect("demo should build");
        (ui, demo)
    }

    #[test]
    fn every_target_projects_the_documented_role() {
        let (ui, demo) = demo();
        for target in &demo.targets {
            let role = ui
                .accessibility(target.widget)
                .map(|meta| meta.role.as_str());
            assert_eq!(role, Some(target.role), "role for {}", target.label);
        }
    }

    #[test]
    fn names_and_descriptions_round_trip_through_the_shared_spec() {
        let (ui, demo) = demo();
        let name_input = demo.widgets.name_input;
        let delete_button = demo.widgets.delete_button;
        assert_eq!(
            ui.accessibility(name_input)
                .and_then(|meta| meta.name.as_deref()),
            Some("User name")
        );
        let description = ui
            .accessibility(delete_button)
            .and_then(|meta| meta.description.clone())
            .unwrap_or_default();
        assert!(
            description.contains("unavailable"),
            "description: {description}"
        );
    }

    #[test]
    fn state_projection_reflects_widget_state() {
        let (ui, demo) = demo();
        let state_of = |widget: WidgetId| {
            ui.widget(widget)
                .map(AccessibilityState::of)
                .expect("widget should exist")
        };
        assert!(!state_of(demo.widgets.delete_button).enabled);
        assert_eq!(state_of(demo.widgets.subscribe).checked, Some(true));
        assert!(state_of(demo.widgets.favorites).selected);
        assert!(state_of(demo.widgets.progress).enabled);
    }

    #[test]
    fn disabling_delete_flips_the_inspector_row() {
        let (mut ui, mut demo) = demo();
        let _delete_button = demo.widgets.delete_button;
        let readout = |ui: &mut Ui<MockBackend>, demo: &mut AccessDemo| {
            demo.render(ui).expect("render");
            ui.widget(demo.widgets.readout_list)
                .map(|spec| spec.data_list_items.clone())
                .unwrap_or_default()
        };
        let before = readout(&mut ui, &mut demo);
        let delete_line = |lines: &[String]| {
            lines
                .iter()
                .find(|line| line.starts_with("Delete button:"))
                .cloned()
                .unwrap_or_default()
        };
        assert!(
            delete_line(&before).contains("enabled:false"),
            "line: {}",
            delete_line(&before)
        );

        let event = UiEvent::Toggled {
            widget_id: demo.widgets.disable_delete,
            checked: false,
        };
        demo.on_event(&mut ui, &event).expect("toggle applies");
        let after = readout(&mut ui, &mut demo);
        assert!(
            delete_line(&after).contains("enabled:true"),
            "line: {}",
            delete_line(&after)
        );
    }

    #[test]
    fn readout_carries_actions_and_the_status_counts() {
        let (ui, demo) = demo();
        let lines = demo.readout_lines(&ui);
        assert_eq!(lines.len(), demo.targets.len());
        let slider = lines
            .iter()
            .find(|line| line.starts_with("Volume slider:"))
            .expect("slider row");
        assert!(
            slider.contains("actions=[increment,decrement]"),
            "slider: {slider}"
        );
        let status = demo.status_line(&ui);
        assert!(
            status.starts_with("9 controls labelled · 5 with actions · 1 unavailable"),
            "status: {status}"
        );
    }

    // B-1760 regression: 9 Cocoa DataList rows (~20-22 px/row) require >= 200 px height
    // so Save/Delete rows fit unclipped above the status line inside the window height.
    #[test]
    fn readout_list_fits_all_rows_without_clipping_b1760() {
        let (ui, demo) = demo();
        assert_eq!(demo.targets.len(), 9);

        let window_size = ui
            .widget(demo.widgets.window)
            .and_then(|spec| spec.size)
            .expect("window size");
        let readout_pos = ui
            .widget(demo.widgets.readout_list)
            .and_then(|spec| spec.position)
            .expect("readout_list position");
        let readout_size = ui
            .widget(demo.widgets.readout_list)
            .and_then(|spec| spec.size)
            .expect("readout_list size");
        let status_pos = ui
            .widget(demo.widgets.status)
            .and_then(|spec| spec.position)
            .expect("status position");
        let status_size = ui
            .widget(demo.widgets.status)
            .and_then(|spec| spec.size)
            .expect("status size");

        assert!(
            readout_size.1 >= 200 && readout_size.1 >= READOUT_MIN_HEIGHT_FOR_ALL_ROWS,
            "readout_list height {} must be >= 200 ({READOUT_MIN_HEIGHT_FOR_ALL_ROWS}) for 9 rows",
            readout_size.1
        );
        assert!(
            readout_pos.1 + readout_size.1 < status_pos.1,
            "readout_list bottom {} must sit above status y {}",
            readout_pos.1 + readout_size.1,
            status_pos.1
        );
        assert!(
            status_pos.1 + status_size.1 <= window_size.1,
            "status bottom {} must fit inside window height {}",
            status_pos.1 + status_size.1,
            window_size.1
        );

        let expected = layout_for_window(window_size.0, window_size.1);
        assert_eq!(
            readout_size,
            (expected.content_width, expected.readout_height)
        );
        assert_eq!(status_pos.1, expected.status_y);
        assert_eq!(status_size.1, expected.status_height);

        let resized = layout_for_window(1000, 800);
        assert!(resized.readout_height > readout_size.1);
        assert!(READOUT_TOP + resized.readout_height < resized.status_y);
        assert!(resized.status_y + resized.status_height <= 800);
    }
}
