//! Backend-agnostic model for the tab-order example pair (CAP-002d).
//!
//! Both `gui_taborder` and `mock_taborder` drive this module: it builds the
//! demo form on any backend, describes the traversal order the shared focus
//! model computes, folds `UiEvent::FocusChanged` into a log, and renders the
//! status lines. It only uses the shared `Ui`/`UiEvent` API, never backend or
//! platform types.
//!
//! The form is deliberately shaped so every traversal rule is visible:
//! - focusable controls in creation order: the two text inputs, the
//!   newsletter checkbox, the plan list, and the save button;
//! - `legacy_check` is disabled, so the traversal skips it;
//! - `delete_button` is enabled but carries a `set_focusable(false)`
//!   override, so the traversal skips it too;
//! - `notes_label` is a plain label — not focusable by kind (the core's
//!   initializer table decides), so it is skipped without an override;
//! - the demo's own Next/Previous buttons and the event log are
//!   non-focusable so they never disturb the order they demonstrate.

#![allow(dead_code)]

use native_gui::{
    Backend, Color, ContainerDirection, GuiResult, IconRole, Ui, UiEvent, WidgetId, WidgetKind,
};

/// Widgets created by [`TabOrderDemo::build`].
#[derive(Debug, Clone, Copy)]
pub struct TabOrderWidgets {
    pub window: WidgetId,
    pub root: WidgetId,
    pub name_input: WidgetId,
    pub email_input: WidgetId,
    pub newsletter: WidgetId,
    pub legacy_check: WidgetId,
    pub plan_list: WidgetId,
    pub delete_button: WidgetId,
    pub save_button: WidgetId,
    pub notes_label: WidgetId,
    pub next_button: WidgetId,
    pub prev_button: WidgetId,
    pub status: WidgetId,
    pub order_label: WidgetId,
    pub log_list: WidgetId,
}

/// Number of log lines kept visible in the list view.
pub const MAX_LOG_LINES: usize = 8;

/// Tab-order walkthrough state shared by the native and headless entries.
pub struct TabOrderDemo {
    pub widgets: TabOrderWidgets,
    /// Friendly names for every widget, used by the status and log lines.
    labels: Vec<(WidgetId, &'static str)>,
    /// Recent focus/selection log lines, oldest first.
    pub log: Vec<String>,
    /// Widget that currently holds keyboard focus, when known. Tracked from
    /// `UiEvent::FocusChanged` because the native entry loop consumes
    /// `wait_event` directly (registered dispatch is not involved).
    pub focused: Option<WidgetId>,
}

impl TabOrderDemo {
    /// Builds the demo form on `ui` and returns its state.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let window = ui.create(WidgetKind::Window, Some("Tab order — focus traversal"))?;
        ui.set_size(window, 780, 580)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 20)?;
        ui.set_container_gap(root, 8)?;
        ui.attach(window, root)?;
        ui.set_background_color(root, Color::rgb(0xFF, 0xFF, 0xFF))?;

        let heading = ui.create(
            WidgetKind::Label,
            Some("Focus visits focusable, enabled widgets in creation order; disabled/non-focusable are skipped."),
        )?;
        ui.attach(root, heading)?;
        ui.set_position(heading, 20, 16)?;
        ui.set_min_size(heading, 740, 20)?;

        let name_label = ui.create(WidgetKind::Label, Some("Full name"))?;
        ui.attach(root, name_label)?;
        ui.set_position(name_label, 20, 52)?;
        ui.set_min_size(name_label, 110, 20)?;

        let name_input = ui.create(WidgetKind::TextInput, Some("Ada Lovelace"))?;
        ui.attach(root, name_input)?;
        ui.set_position(name_input, 140, 50)?;
        ui.set_size(name_input, 280, 26)?;
        ui.set_min_size(name_input, 280, 26)?;
        ui.set_tooltip(name_input, "First focus candidate in the tab order")?;

        let email_label = ui.create(WidgetKind::Label, Some("Email"))?;
        ui.attach(root, email_label)?;
        ui.set_position(email_label, 20, 88)?;
        ui.set_min_size(email_label, 110, 20)?;

        let email_input = ui.create(WidgetKind::TextInput, Some("ada@example.com"))?;
        ui.attach(root, email_input)?;
        ui.set_position(email_input, 140, 86)?;
        ui.set_size(email_input, 280, 26)?;
        ui.set_min_size(email_input, 280, 26)?;
        ui.set_tooltip(email_input, "Second focus candidate")?;

        let newsletter = ui.create(WidgetKind::Checkbox, Some("Send release notes"))?;
        ui.attach(root, newsletter)?;
        ui.set_position(newsletter, 140, 122)?;
        ui.set_min_size(newsletter, 320, 24)?;
        ui.set_checked(newsletter, true)?;
        ui.set_tooltip(newsletter, "Third focus candidate")?;

        let legacy_check = ui.create(WidgetKind::Checkbox, Some("Legacy renderer (disabled)"))?;
        ui.attach(root, legacy_check)?;
        ui.set_position(legacy_check, 140, 152)?;
        ui.set_min_size(legacy_check, 360, 24)?;
        ui.set_enabled(legacy_check, false)?;
        ui.set_tooltip(legacy_check, "Disabled — the traversal skips this widget")?;

        let plan_label = ui.create(WidgetKind::Label, Some("Plan"))?;
        ui.attach(root, plan_label)?;
        ui.set_position(plan_label, 20, 188)?;
        ui.set_min_size(plan_label, 110, 20)?;

        let plan_list = ui.create(WidgetKind::DataList, None)?;
        ui.attach(root, plan_list)?;
        ui.set_position(plan_list, 140, 186)?;
        ui.set_min_size(plan_list, 280, 86)?;
        // The box is pinned as well as floored (B-877): a lane that sizes
        // fixed geometry from `set_size` or the control's natural size (the
        // Win32 automatic layout) ignores a minimum on its own and would
        // paint the list over the Delete/Save row below it.
        ui.set_size(plan_list, 280, 86)?;
        ui.set_data_list_items(
            plan_list,
            &[
                "Starter".to_owned(),
                "Team".to_owned(),
                "Enterprise".to_owned(),
            ],
        )?;
        ui.set_selected_index(plan_list, 1)?;
        ui.set_tooltip(plan_list, "Fourth focus candidate")?;
        ui.set_accessible_name(plan_list, "Plan")?;

        let delete_button = ui.create(WidgetKind::Button, Some("Delete (non-focusable)"))?;
        ui.attach(root, delete_button)?;
        ui.set_position(delete_button, 140, 286)?;
        ui.set_size(delete_button, 200, 30)?;
        ui.set_min_size(delete_button, 200, 30)?;
        ui.set_icon(delete_button, Some(IconRole::Delete))?;
        ui.set_focusable(delete_button, false)?;
        ui.set_tooltip(
            delete_button,
            "Enabled but excluded by a set_focusable(false) override",
        )?;

        let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
        ui.attach(root, save_button)?;
        ui.set_position(save_button, 360, 286)?;
        ui.set_size(save_button, 200, 30)?;
        ui.set_min_size(save_button, 200, 30)?;
        ui.set_icon(save_button, Some(IconRole::Save))?;
        ui.set_tooltip(save_button, "Fifth focus candidate")?;

        let notes_label = ui.create(
            WidgetKind::Label,
            Some("Notes: labels are decorative · focus never lands here."),
        )?;
        ui.attach(root, notes_label)?;
        ui.set_position(notes_label, 140, 326)?;
        ui.set_min_size(notes_label, 600, 20)?;

        let next_button = ui.create(WidgetKind::Button, Some("Focus next (Tab)"))?;
        ui.attach(root, next_button)?;
        ui.set_position(next_button, 140, 358)?;
        ui.set_size(next_button, 180, 32)?;
        ui.set_min_size(next_button, 180, 32)?;
        ui.set_icon(next_button, Some(IconRole::NavigateForward))?;
        ui.set_focusable(next_button, false)?;

        let prev_button = ui.create(WidgetKind::Button, Some("Focus previous"))?;
        ui.attach(root, prev_button)?;
        ui.set_position(prev_button, 330, 358)?;
        ui.set_size(prev_button, 180, 32)?;
        ui.set_min_size(prev_button, 180, 32)?;
        ui.set_icon(prev_button, Some(IconRole::NavigateBack))?;
        ui.set_focusable(prev_button, false)?;

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, status)?;
        ui.set_position(status, 20, 404)?;
        ui.set_min_size(status, 740, 20)?;

        let order_label = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, order_label)?;
        ui.set_position(order_label, 20, 428)?;
        ui.set_min_size(order_label, 740, 20)?;

        let log_heading = ui.create(WidgetKind::Label, Some("Focus event log"))?;
        ui.attach(root, log_heading)?;
        ui.set_position(log_heading, 20, 458)?;
        ui.set_min_size(log_heading, 740, 20)?;

        let log_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(log_list, "Focus event log")?;
        ui.attach(root, log_list)?;
        ui.set_position(log_list, 20, 482)?;
        ui.set_min_size(log_list, 740, 76)?;
        // Pinned for the same reason as the plan list: without an explicit
        // box the list takes its natural height and runs past the window's
        // bottom edge instead of stopping at the authored row (B-877). 740 is
        // the form's content width (780 px window, 20 px padding per side).
        ui.set_size(log_list, 740, 76)?;
        ui.set_flex_grow(log_list, 1.0)?;
        ui.set_background_color(log_list, Color::rgb(0xFF, 0xFF, 0xFF))?;
        ui.set_focusable(log_list, false)?;
        ui.set_layout_root(window)?;

        let widgets = TabOrderWidgets {
            window,
            root,
            name_input,
            email_input,
            newsletter,
            legacy_check,
            plan_list,
            delete_button,
            save_button,
            notes_label,
            next_button,
            prev_button,
            status,
            order_label,
            log_list,
        };

        let labels = vec![
            (window, "Window"),
            (root, "Form root"),
            (heading, "Heading"),
            (name_label, "Full name label"),
            (name_input, "Full name"),
            (email_label, "Email label"),
            (email_input, "Email"),
            (newsletter, "Send release notes"),
            (legacy_check, "Legacy renderer"),
            (plan_label, "Plan label"),
            (plan_list, "Plan"),
            (delete_button, "Delete"),
            (save_button, "Save"),
            (notes_label, "Notes"),
            (next_button, "Focus next"),
            (prev_button, "Focus previous"),
            (status, "Status"),
            (order_label, "Order line"),
            (log_heading, "Log heading"),
            (log_list, "Event log"),
        ];

        Ok(TabOrderDemo {
            widgets,
            labels,
            log: Vec::new(),
            focused: None,
        })
    }

    /// The focus candidates in the order the form expects them: the two text
    /// inputs, the newsletter checkbox, the plan list, then Save.
    pub fn focus_candidates(&self) -> Vec<WidgetId> {
        vec![
            self.widgets.name_input,
            self.widgets.email_input,
            self.widgets.newsletter,
            self.widgets.plan_list,
            self.widgets.save_button,
        ]
    }

    /// Friendly name for a widget, falling back to its id.
    pub fn label(&self, widget_id: WidgetId) -> String {
        self.labels
            .iter()
            .find(|(id, _)| *id == widget_id)
            .map(|(_, label)| (*label).to_owned())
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

    /// Moves focus forward (`backwards == false`) or backwards, logging the
    /// step. This is exactly what the demo's Next/Previous buttons call.
    pub fn step<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        backwards: bool,
    ) -> GuiResult<Option<WidgetId>> {
        let target = if backwards {
            ui.focus_previous()?
        } else {
            ui.focus_next()?
        };
        if let Some(widget_id) = target {
            let prefix = if backwards { "Shift+Tab" } else { "Tab" };
            let line = format!("{prefix} → {}", self.label(widget_id));
            self.push_log(line);
        }
        Ok(target)
    }

    /// Folds an application event into the log.
    pub fn on_event(&mut self, event: &UiEvent) {
        match event {
            UiEvent::FocusChanged { widget_id, focused } => {
                if *focused {
                    self.focused = Some(*widget_id);
                } else if self.focused == Some(*widget_id) {
                    self.focused = None;
                }
                let line = if *focused {
                    format!("Focus → {}", self.label(*widget_id))
                } else {
                    format!("Blur ← {}", self.label(*widget_id))
                };
                self.push_log(line);
            }
            UiEvent::Clicked { widget_id } => {
                let line = format!("Click: {}", self.label(*widget_id));
                self.push_log(line);
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if *widget_id == self.widgets.plan_list => {
                let position = index.map(|index| index + 1).unwrap_or(0);
                let line = format!("Plan selection: row {position}");
                self.push_log(line);
            }
            UiEvent::TextChanged { widget_id, .. } if *widget_id == self.widgets.name_input => {
                self.push_log("Full name edited".to_owned());
            }
            _ => {}
        }
    }

    /// One-line focus summary: position in the tab order plus the widget name.
    pub fn status_line<B: Backend>(&self, ui: &Ui<B>) -> String {
        let order = ui.focus_order();
        match self
            .focused
            .and_then(|focused| order.iter().position(|id| *id == focused))
        {
            Some(position) => format!(
                "Focus {} of {}: {}",
                position + 1,
                order.len(),
                self.label(order[position])
            ),
            None => format!(
                "No focus yet · {} candidate(s) in the tab order; use the buttons or Tab.",
                order.len()
            ),
        }
    }

    /// The traversal order the shared focus model computes, rendered for the UI.
    pub fn order_line<B: Backend>(&self, ui: &Ui<B>) -> String {
        let names: Vec<String> = ui
            .focus_order()
            .iter()
            .map(|widget_id| self.label(*widget_id))
            .collect();
        if names.is_empty() {
            "Tab order: (no focusable widgets)".to_owned()
        } else {
            format!("Tab order: {}", names.join(" → "))
        }
    }

    /// Pushes the status, order, and log into the widgets.
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let status = self.status_line(ui);
        ui.set_text(self.widgets.status, &status)?;
        let order = self.order_line(ui);
        ui.set_text(self.widgets.order_label, &order)?;
        let log = self.log.clone();
        ui.set_data_list_items(self.widgets.log_list, &log)?;
        Ok(())
    }
}

/// The controls whose boxes the form pins with [`Ui::set_size`], in creation
/// order, paired with the name used in diagnostics.
fn pinned_controls(widgets: &TabOrderWidgets) -> [(WidgetId, &'static str); 6] {
    [
        (widgets.plan_list, "Plan list"),
        (widgets.delete_button, "Delete"),
        (widgets.save_button, "Save"),
        (widgets.next_button, "Focus next"),
        (widgets.prev_button, "Focus previous"),
        (widgets.log_list, "Event log"),
    ]
}

/// The authored rectangle `(x, y, width, height)` of a pinned control.
fn pinned_rect<B: Backend>(ui: &Ui<B>, widget_id: WidgetId) -> Option<(i32, i32, i32, i32)> {
    let spec = ui.widget(widget_id)?;
    let (x, y) = spec.position?;
    let (width, height) = spec.size?;
    Some((x, y, width, height))
}

/// One pinned control: its id, display name, and authored `(x, y, width, height)` box.
type PinnedBox = (WidgetId, &'static str, (i32, i32, i32, i32));

/// Reports every violation of the form's fixed-geometry contract (B-877).
///
/// The demo authors every control's box by hand, so a control the form pins
/// with [`Ui::set_size`] must resolve to a positive rectangle at its authored
/// position, two pinned boxes must never overlap, and the Plan list must end
/// above the `Delete`/`Save` row. That last pair is the capture's defect: the
/// Win32 automatic layout sizes fixed geometry from `set_size` (falling back
/// to the control's natural size, never to a `set_min_size` floor), so a
/// minimum-sized Plan list was rendered at its natural 320x180 and painted
/// over the two buttons below it. An empty result means the geometry the
/// native lanes render is the authored one.
pub fn geometry_violations<B: Backend>(ui: &Ui<B>, widgets: &TabOrderWidgets) -> Vec<String> {
    let mut violations = Vec::new();
    let mut boxes: Vec<PinnedBox> = Vec::new();
    for (widget_id, name) in pinned_controls(widgets) {
        match pinned_rect(ui, widget_id) {
            None => violations.push(format!(
                "{name}: box is not pinned — a `set_min_size` floor is ignored by lanes that \
                 size fixed geometry from `set_size` or the control's natural size"
            )),
            Some((_, _, width, height)) if width <= 0 || height <= 0 => {
                violations.push(format!("{name}: non-positive box {width}x{height}"));
            }
            Some(rect) => boxes.push((widget_id, name, rect)),
        }
    }
    for (index, (id, name, (x, y, width, height))) in boxes.iter().copied().enumerate() {
        for (other_id, other_name, (ox, oy, ow, oh)) in boxes[index + 1..].iter().copied() {
            let overlaps = x < ox + ow && ox < x + width && y < oy + oh && oy < y + height;
            if overlaps {
                violations.push(format!(
                    "{name} (#{}) overlaps {other_name} (#{})",
                    id.0, other_id.0
                ));
            }
        }
    }
    if let (Some((_, plan_y, _, plan_height)), Some((_, delete_y, _, _)), Some((_, save_y, _, _))) = (
        pinned_rect(ui, widgets.plan_list),
        pinned_rect(ui, widgets.delete_button),
        pinned_rect(ui, widgets.save_button),
    ) {
        let row_top = delete_y.min(save_y);
        if plan_y + plan_height > row_top {
            violations.push(format!(
                "Plan list bottom {} runs into the Delete/Save row at y={row_top}",
                plan_y + plan_height
            ));
        }
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn fixed_geometry_boxes_are_pinned_positive_and_disjoint() {
        let mut ui = Ui::new(MockBackend::default());
        let demo = TabOrderDemo::build(&mut ui).expect("the tab-order demo builds");
        let violations = geometry_violations(&ui, &demo.widgets);
        assert!(violations.is_empty(), "{violations:#?}");
    }

    #[test]
    fn plan_list_ends_above_the_delete_and_save_row() {
        let mut ui = Ui::new(MockBackend::default());
        let demo = TabOrderDemo::build(&mut ui).expect("the tab-order demo builds");
        let widgets = demo.widgets;
        let (_, plan_y, _, plan_height) =
            pinned_rect(&ui, widgets.plan_list).expect("plan list box is pinned");
        let (_, delete_y, _, _) =
            pinned_rect(&ui, widgets.delete_button).expect("delete button box is pinned");
        let (_, save_y, _, _) =
            pinned_rect(&ui, widgets.save_button).expect("save button box is pinned");
        assert!(
            plan_y + plan_height <= delete_y.min(save_y),
            "Plan list bottom {} must stay above the Delete/Save row at y={}",
            plan_y + plan_height,
            delete_y.min(save_y)
        );
    }
}
