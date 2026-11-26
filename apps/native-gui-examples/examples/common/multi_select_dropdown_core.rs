//! Composite `MultiSelectDropdown` implementation.
//!
//! Provides an enterprise "Search and Select" composite multi-select drop-down
//! component modeled after rapid data-entry patterns:
//! - Primary form input: A focusable `TextInput` in the form tab sequence that
//!   supports immediate typing for rapid keyboard entry.
//! - Launcher button (`Button`) providing mouse toggle and visual discovery of the options panel.
//! - Fast-entry keyboard mechanics: delimiter tokenization (`,` / `;`), Enter key
//!   submission (`TextSubmitted`), and native auto-completion (`SuggestionSelected`).
//! - Dedicated "Search and Select" options popover panel:
//!   - Title banner: `"Search and Select: Options"`.
//!   - Search Region: `"Find:"` input field + `"Reset"` clear filter button.
//!   - Results Table Actions: Quick actions (`"Select All"`, `"Select None"`, count label).
//!   - Results List: Checklist of options with live filtering.
//!   - Action Footer: `"Apply"` and `"Cancel"` buttons.
//! - Full accessibility instrumentation: explicit accessible names and descriptions
//!   across all composite sub-controls for screen reader compatibility.
//! - Real-time two-way synchronization between text input, checkboxes, and status readout.

use native_gui::{ContainerDirection, GuiError, Ui, UiEvent, WidgetId, WidgetKind};

pub struct MultiSelectDropdown {
    #[allow(dead_code)]
    pub wrapper: WidgetId,
    #[allow(dead_code)]
    pub input_row: WidgetId,
    pub search_input: WidgetId,
    pub button: WidgetId,
    pub popup: WidgetId,
    #[allow(dead_code)]
    pub header_row: WidgetId,
    #[allow(dead_code)]
    pub search_row: WidgetId,
    pub filter_input: WidgetId,
    pub clear_filter_btn: WidgetId,
    #[allow(dead_code)]
    pub actions_row: WidgetId,
    pub select_all_btn: WidgetId,
    pub clear_all_btn: WidgetId,
    pub count_label: WidgetId,
    #[allow(dead_code)]
    pub options_box: WidgetId,
    #[allow(dead_code)]
    pub footer_row: WidgetId,
    pub done_btn: WidgetId,
    pub cancel_btn: WidgetId,
    pub query: String,
    pub items: Vec<(WidgetId, String)>,
    pub is_open: bool,
}

/// Applies accessible name and description to a widget, tolerating backends where
/// the native accessibility bridge is not yet active.
fn apply_a11y<B: native_gui::Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    name: &str,
    description: &str,
) -> Result<(), GuiError> {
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

impl MultiSelectDropdown {
    /// Resolves whether the dropdown popover starts open for `backend_name`.
    ///
    /// `NATIVE_GUI_DROPDOWN_OPEN=1` forces it open (used by desktop/Web
    /// screenshot captures); any other set value forces it closed. When unset,
    /// only the 80x24 `"tui"` backend starts expanded (B-1414).
    pub fn default_open_state(backend_name: &str, open_override: Option<&str>) -> bool {
        open_override
            .map(|v| v == "1")
            .unwrap_or(backend_name == "tui")
    }

    pub fn new<B: native_gui::Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        options: &[&str],
    ) -> Result<Self, GuiError> {
        let open_override = std::env::var("NATIVE_GUI_DROPDOWN_OPEN").ok();
        Self::new_with_open_override(ui, parent, options, open_override.as_deref())
    }

    /// Creates a composite multi-select dropdown using an explicit override
    /// in place of reading `NATIVE_GUI_DROPDOWN_OPEN`.
    pub fn new_with_open_override<B: native_gui::Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        options: &[&str],
        open_override: Option<&str>,
    ) -> Result<Self, GuiError> {
        let backend_name = ui.backend().backend_name();
        let is_tui = backend_name == "tui";

        let wrapper = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(wrapper, ContainerDirection::Vertical)?;
        ui.set_container_gap(wrapper, 6)?;
        ui.attach(parent, wrapper)?;

        // 1. Primary quick entry row: text field + launcher button
        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(input_row, 4)?;
        ui.attach(wrapper, input_row)?;

        let search_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(search_input, "Type options (e.g. Zig, Go)...");
        let _ = ui.set_flex_grow(search_input, 1.0);
        let _ = apply_a11y(
            ui,
            search_input,
            "Options quick entry",
            "Type comma or semicolon separated options or press Down to open options panel",
        );
        ui.attach(input_row, search_input)?;

        // Configure native text completion items for Tab/Enter auto-complete
        let completion_items: Vec<String> = options.iter().map(|s| (*s).to_string()).collect();
        let _ = ui.set_text_completion_items(search_input, &completion_items);

        let button = ui.create(WidgetKind::Button, Some(" (0 selected)  ▼ "))?;
        let _ = apply_a11y(
            ui,
            button,
            "Toggle options panel",
            "Opens or closes the search and select options panel",
        );
        ui.attach(input_row, button)?;

        // 2. Search and Select options popover panel
        let popup = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(popup, ContainerDirection::Vertical)?;
        let (popup_padding, popup_gap) = if is_tui { (0, 0) } else { (6, 4) };
        ui.set_container_padding(popup, popup_padding)?;
        ui.set_container_gap(popup, popup_gap)?;
        ui.attach(wrapper, popup)?;

        // 2a. Options Title Header
        let header_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(header_row, ContainerDirection::Horizontal)?;
        ui.attach(popup, header_row)?;
        let header_lbl = ui.create(WidgetKind::Label, Some("Search and Select: Options"))?;
        ui.attach(header_row, header_lbl)?;

        // 2b. Search / Find Bar
        let search_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(search_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(search_row, 4)?;
        ui.attach(popup, search_row)?;

        let find_lbl = ui.create(WidgetKind::Label, Some("Find:"))?;
        ui.attach(search_row, find_lbl)?;

        let filter_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(filter_input, "Type to filter list...");
        let _ = ui.set_flex_grow(filter_input, 1.0);
        let _ = apply_a11y(
            ui,
            filter_input,
            "Filter options",
            "Filters the checklist options below",
        );
        ui.attach(search_row, filter_input)?;

        let clear_filter_btn = ui.create(WidgetKind::Button, Some("Reset"))?;
        let _ = apply_a11y(
            ui,
            clear_filter_btn,
            "Reset filter",
            "Clears the active filter text and displays all options",
        );
        ui.attach(search_row, clear_filter_btn)?;

        // 2c. Table Quick Actions Bar
        let actions_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(actions_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(actions_row, 6)?;
        ui.attach(popup, actions_row)?;

        let select_all_btn = ui.create(WidgetKind::Button, Some("Select All"))?;
        let _ = apply_a11y(
            ui,
            select_all_btn,
            "Select all",
            "Selects all currently visible options",
        );
        ui.attach(actions_row, select_all_btn)?;

        let clear_all_btn = ui.create(WidgetKind::Button, Some("Select None"))?;
        let _ = apply_a11y(
            ui,
            clear_all_btn,
            "Select none",
            "Deselects all currently visible options",
        );
        ui.attach(actions_row, clear_all_btn)?;

        let count_label = ui.create(WidgetKind::Label, Some("(0 of 0 selected)"))?;
        let _ = ui.set_flex_grow(count_label, 1.0);
        ui.attach(actions_row, count_label)?;

        // 2d. Results Checklist
        let options_box = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(options_box, ContainerDirection::Vertical)?;
        ui.set_container_gap(options_box, 0)?;
        ui.attach(popup, options_box)?;

        let mut items = Vec::new();
        for opt in options {
            let cb = ui.create(WidgetKind::Checkbox, Some(opt))?;
            let _ = apply_a11y(ui, cb, opt, &format!("Toggle option {}", opt));
            ui.attach(options_box, cb)?;
            items.push((cb, opt.to_string()));
        }

        // 2e. Footer Action Row
        let footer_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(footer_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(footer_row, 6)?;
        ui.attach(popup, footer_row)?;

        let done_btn = ui.create(WidgetKind::Button, Some("Apply"))?;
        let _ = apply_a11y(
            ui,
            done_btn,
            "Apply selection",
            "Applies selected options and closes the panel",
        );
        ui.attach(footer_row, done_btn)?;

        let cancel_btn = ui.create(WidgetKind::Button, Some("Cancel"))?;
        let _ = apply_a11y(
            ui,
            cancel_btn,
            "Cancel changes",
            "Reverts selection changes and closes the panel",
        );
        ui.attach(footer_row, cancel_btn)?;

        let is_open = Self::default_open_state(backend_name, open_override);

        if !is_open {
            ui.hide(popup)?;
        }

        let dropdown = Self {
            wrapper,
            input_row,
            search_input,
            button,
            popup,
            header_row,
            search_row,
            filter_input,
            clear_filter_btn,
            actions_row,
            select_all_btn,
            clear_all_btn,
            count_label,
            options_box,
            footer_row,
            done_btn,
            cancel_btn,
            query: String::new(),
            items,
            is_open,
        };

        dropdown.sync_button_summary(ui, &[])?;
        Ok(dropdown)
    }

    /// Handles events for the composite multi-select dropdown.
    pub fn handle_event<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Result<Option<Vec<String>>, GuiError> {
        match event {
            // Flashlight / LOV button click toggles LOV panel
            UiEvent::Clicked { widget_id } if *widget_id == self.button => {
                self.is_open = !self.is_open;
                let selected = self.selected_items(ui);
                self.sync_button_summary(ui, &selected)?;
                if self.is_open {
                    ui.show(self.popup)?;
                    let _ = ui.focus(self.filter_input);
                } else {
                    ui.hide(self.popup)?;
                }
                Ok(None)
            }
            // Done / Apply button commits and closes LOV panel
            UiEvent::Clicked { widget_id } if *widget_id == self.done_btn => {
                self.is_open = false;
                ui.hide(self.popup)?;
                let _ = ui.focus(self.search_input);
                let selected = self.selected_items(ui);
                self.sync_button_summary(ui, &selected)?;
                Ok(Some(selected))
            }
            // Cancel button closes LOV panel without changing selection
            UiEvent::Clicked { widget_id } if *widget_id == self.cancel_btn => {
                self.is_open = false;
                ui.hide(self.popup)?;
                let _ = ui.focus(self.search_input);
                let selected = self.selected_items(ui);
                self.sync_button_summary(ui, &selected)?;
                Ok(None)
            }
            // Select All button checks all visible matching options
            UiEvent::Clicked { widget_id } if *widget_id == self.select_all_btn => {
                for (id, _) in &self.items {
                    if ui.is_visible(*id) {
                        ui.set_checked(*id, true)?;
                    }
                }
                let selected = self.selected_items(ui);
                self.sync_button_summary(ui, &selected)?;
                Ok(Some(selected))
            }
            // Clear All / Select None button unchecks all options
            UiEvent::Clicked { widget_id } if *widget_id == self.clear_all_btn => {
                for (id, _) in &self.items {
                    ui.set_checked(*id, false)?;
                }
                let selected = self.selected_items(ui);
                self.sync_button_summary(ui, &selected)?;
                Ok(Some(selected))
            }
            // Reset filter button
            UiEvent::Clicked { widget_id } if *widget_id == self.clear_filter_btn => {
                self.clear_filter(ui)?;
                Ok(None)
            }
            // Typing in the primary search input
            UiEvent::TextChanged { widget_id, text } if *widget_id == self.search_input => {
                // Delimiter completion (comma or semicolon): commits preceding token into selection
                if text.ends_with(',') || text.ends_with(';') {
                    let token = text[..text.len() - 1].trim();
                    if !token.is_empty() {
                        let toggled = self.toggle_option_by_name(ui, token, true)?;
                        if toggled {
                            let _ = ui.set_text(self.search_input, "");
                            self.filter(ui, "")?;
                            let selected = self.selected_items(ui);
                            self.sync_button_summary(ui, &selected)?;
                            return Ok(Some(selected));
                        }
                    }
                }
                // Auto-open LOV on typing if closed so user sees real-time matching list
                if !self.is_open && !text.is_empty() {
                    self.is_open = true;
                    ui.show(self.popup)?;
                    let selected = self.selected_items(ui);
                    self.sync_button_summary(ui, &selected)?;
                }
                self.filter(ui, text)?;
                Ok(None)
            }
            // Typing in the LOV panel Find/Filter input
            UiEvent::TextChanged { widget_id, text } if *widget_id == self.filter_input => {
                self.filter(ui, text)?;
                Ok(None)
            }
            // Enter committed in primary search field
            UiEvent::TextSubmitted { widget_id, text } if *widget_id == self.search_input => {
                let token = text.trim();
                if !token.is_empty() {
                    let toggled = self.toggle_option_by_name(ui, token, true)?;
                    if toggled {
                        let _ = ui.set_text(self.search_input, "");
                        self.filter(ui, "")?;
                        let selected = self.selected_items(ui);
                        self.sync_button_summary(ui, &selected)?;
                        return Ok(Some(selected));
                    }
                }
                Ok(None)
            }
            // Tab/Enter completion suggestion accepted from native completion
            UiEvent::SuggestionSelected { widget_id, text } if *widget_id == self.search_input => {
                let toggled = self.toggle_option_by_name(ui, text.trim(), true)?;
                if toggled {
                    let _ = ui.set_text(self.search_input, "");
                    self.filter(ui, "")?;
                    let selected = self.selected_items(ui);
                    self.sync_button_summary(ui, &selected)?;
                    return Ok(Some(selected));
                }
                Ok(None)
            }
            // Checkbox toggled in the options list
            UiEvent::Toggled { widget_id, checked } => {
                if self.items.iter().any(|(id, _)| id == widget_id) {
                    ui.set_checked(*widget_id, *checked)?;
                    let selected = self.selected_items(ui);
                    self.sync_button_summary(ui, &selected)?;
                    return Ok(Some(selected));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Synchronizes the button label summary and count label with the current selection count and arrow.
    pub fn sync_button_summary<B: native_gui::Backend>(
        &self,
        ui: &mut Ui<B>,
        selected: &[String],
    ) -> Result<(), GuiError> {
        let arrow = if self.is_open { "▲" } else { "▼" };
        let label = format!(" ({} selected)  {}", selected.len(), arrow);
        ui.set_text(self.button, &label)?;
        let count_str = format!("({} of {} selected)", selected.len(), self.items.len());
        let _ = ui.set_text(self.count_label, &count_str);
        let _ = apply_a11y(
            ui,
            self.button,
            "Toggle options panel",
            &format!(
                "Opens or closes options panel. Currently {} of {} selected.",
                selected.len(),
                self.items.len()
            ),
        );
        Ok(())
    }

    /// Programmatically sets an item's checked state and synchronizes display readouts.
    #[allow(dead_code)]
    pub fn set_item_checked<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        widget_id: WidgetId,
        checked: bool,
    ) -> Result<(), GuiError> {
        ui.set_checked(widget_id, checked)?;
        let selected = self.selected_items(ui);
        self.sync_button_summary(ui, &selected)
    }

    /// Selects or deselects an option by its label (case-insensitive exact, prefix, or substring match).
    /// Returns `true` if an item was found and updated.
    pub fn toggle_option_by_name<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        name: &str,
        checked: bool,
    ) -> Result<bool, GuiError> {
        let needle = name.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(false);
        }
        // First try exact match
        for (id, label) in &self.items {
            if label.to_lowercase() == needle {
                ui.set_checked(*id, checked)?;
                return Ok(true);
            }
        }
        // Then try prefix match
        for (id, label) in &self.items {
            if label.to_lowercase().starts_with(&needle) {
                ui.set_checked(*id, checked)?;
                return Ok(true);
            }
        }
        // Finally substring match
        for (id, label) in &self.items {
            if label.to_lowercase().contains(&needle) {
                ui.set_checked(*id, checked)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Filters the dropdown items by a query string across search_input and filter_input.
    ///
    /// Items whose label contains `query` (case-insensitive) are shown;
    /// non-matching items are hidden. An empty query shows all items.
    pub fn filter<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        query: &str,
    ) -> Result<(), GuiError> {
        self.query = query.to_string();
        let needle = query.trim().to_lowercase();
        if ui.widget(self.search_input).and_then(|w| w.text.as_deref()) != Some(query) {
            let _ = ui.set_text(self.search_input, query);
        }
        if ui.widget(self.filter_input).and_then(|w| w.text.as_deref()) != Some(query) {
            let _ = ui.set_text(self.filter_input, query);
        }
        for (id, label) in &self.items {
            if needle.is_empty() || label.to_lowercase().contains(&needle) {
                ui.show(*id)?;
            } else {
                ui.hide(*id)?;
            }
        }
        Ok(())
    }

    /// Clears the filter query, shows all items, and clears search input texts.
    #[allow(dead_code)]
    pub fn clear_filter<B: native_gui::Backend>(&mut self, ui: &mut Ui<B>) -> Result<(), GuiError> {
        let _ = ui.set_text(self.search_input, "");
        let _ = ui.set_text(self.filter_input, "");
        self.filter(ui, "")
    }

    /// Returns the labels of all currently visible options.
    #[allow(dead_code)]
    pub fn visible_items<B: native_gui::Backend>(&self, ui: &Ui<B>) -> Vec<String> {
        let mut visible = Vec::new();
        for (id, text) in &self.items {
            if ui.is_visible(*id) {
                visible.push(text.clone());
            }
        }
        visible
    }

    /// Returns the labels of all currently checked options.
    pub fn selected_items<B: native_gui::Backend>(&self, ui: &Ui<B>) -> Vec<String> {
        let mut selected = Vec::new();
        for (id, text) in &self.items {
            if let Some(spec) = ui.widget(*id) {
                if spec.checked.unwrap_or(false) {
                    selected.push(text.clone());
                }
            }
        }
        selected
    }
}
