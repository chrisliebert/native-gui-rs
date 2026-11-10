//! Composite `MultiSelectDropdown` implementation.
//!
//! Provides an enterprise "Search and Select" LOV (List of Values) composite
//! multi-select drop-down component following the Oracle Application Object
//! Framework (OA Framework / OAF) Multi-Select LOV pattern:
//! - Primary form input (`MessageLovInput`): A focusable `TextInput` in the form tab
//!   sequence that supports immediate typing for rapid keyboard entry.
//! - Flashlight / Torch launcher button (`Button` labeled `" 🔍 LOV "`) providing
//!   mouse toggle and visual discovery of the LOV region.
//! - Fast-entry keyboard mechanics: delimiter tokenization (`,` / `;`), Enter key
//!   submission (`TextSubmitted`), and native auto-completion (`SuggestionSelected`).
//! - Dedicated "Search and Select" LOV popover panel:
//!   - Title banner: `"Search and Select: Options"`.
//!   - Search Region: `"Find:"` input field + `"Reset"` clear filter button.
//!   - Results Table Actions: Quick actions (`"Select All"`, `"Select None"`, count label).
//!   - Results List: Checklist of options with live filtering.
//!   - Action Footer: `"Done"` and `"Cancel"` buttons.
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

impl MultiSelectDropdown {
    pub fn new<B: native_gui::Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        options: &[&str],
    ) -> Result<Self, GuiError> {
        let wrapper = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(wrapper, ContainerDirection::Vertical)?;
        ui.set_container_gap(wrapper, 6)?;
        ui.attach(parent, wrapper)?;

        // 1. Oracle OAF messageLovInput row: primary text field + flashlight launcher button
        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(input_row, 4)?;
        ui.attach(wrapper, input_row)?;

        let search_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(search_input, "Type options (e.g. Zig, Go) or click 🔍...");
        let _ = ui.set_flex_grow(search_input, 1.0);
        ui.attach(input_row, search_input)?;

        // Configure native text completion items for Tab/Enter auto-complete
        let completion_items: Vec<String> = options.iter().map(|s| (*s).to_string()).collect();
        let _ = ui.set_text_completion_items(search_input, &completion_items);

        let button = ui.create(WidgetKind::Button, Some(" 🔍 LOV (0 selected)  ▼ "))?;
        ui.attach(input_row, button)?;

        // 2. Oracle OAF Search and Select LOV popover panel
        let popup = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(popup, ContainerDirection::Vertical)?;
        ui.set_container_padding(popup, 8)?;
        ui.set_container_gap(popup, 6)?;
        ui.attach(wrapper, popup)?;

        // 2a. LOV Title Header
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
        ui.attach(search_row, filter_input)?;

        let clear_filter_btn = ui.create(WidgetKind::Button, Some("Reset"))?;
        ui.attach(search_row, clear_filter_btn)?;

        // 2c. Table Quick Actions Bar
        let actions_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(actions_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(actions_row, 6)?;
        ui.attach(popup, actions_row)?;

        let select_all_btn = ui.create(WidgetKind::Button, Some("Select All"))?;
        ui.attach(actions_row, select_all_btn)?;

        let clear_all_btn = ui.create(WidgetKind::Button, Some("Select None"))?;
        ui.attach(actions_row, clear_all_btn)?;

        let count_label = ui.create(WidgetKind::Label, Some("(0 of 0 selected)"))?;
        let _ = ui.set_flex_grow(count_label, 1.0);
        ui.attach(actions_row, count_label)?;

        // 2d. Results Checklist
        let options_box = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(options_box, ContainerDirection::Vertical)?;
        ui.set_container_gap(options_box, 3)?;
        ui.attach(popup, options_box)?;

        let mut items = Vec::new();
        for opt in options {
            let cb = ui.create(WidgetKind::Checkbox, Some(opt))?;
            ui.attach(options_box, cb)?;
            items.push((cb, opt.to_string()));
        }

        // 2e. Footer Action Row
        let footer_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(footer_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(footer_row, 6)?;
        ui.attach(popup, footer_row)?;

        let done_btn = ui.create(WidgetKind::Button, Some("Apply"))?;
        ui.attach(footer_row, done_btn)?;

        let cancel_btn = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(footer_row, cancel_btn)?;

        let is_open = std::env::var("NATIVE_GUI_DROPDOWN_OPEN")
            .map(|v| v == "1")
            .unwrap_or(false);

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
            UiEvent::Toggled {
                widget_id,
                checked,
            } => {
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
        let label = format!(" 🔍 LOV ({} selected)  {}", selected.len(), arrow);
        ui.set_text(self.button, &label)?;
        let count_str = format!("({} of {} selected)", selected.len(), self.items.len());
        let _ = ui.set_text(self.count_label, &count_str);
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
        if ui
            .widget(self.search_input)
            .and_then(|w| w.text.as_deref())
            != Some(query)
        {
            let _ = ui.set_text(self.search_input, query);
        }
        if ui
            .widget(self.filter_input)
            .and_then(|w| w.text.as_deref())
            != Some(query)
        {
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
    pub fn clear_filter<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
    ) -> Result<(), GuiError> {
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
