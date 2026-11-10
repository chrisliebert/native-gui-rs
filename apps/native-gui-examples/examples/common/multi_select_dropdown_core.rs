//! Composite `MultiSelectDropdown` implementation.
//!
//! Provides an enterprise LOV (List of Values) composite multi-select drop-down
//! component following the Oracle OA Framework (OAF) LOV pattern:
//! - Primary focusable search input (`TextInput`) directly in the form tab sequence,
//!   enabling immediate typing on Tab navigation without requiring a preliminary click.
//! - Companion browse button (`Button`) providing mouse toggle and visual dropdown affordance.
//! - Auto-complete and tab-completion integration via `Ui::set_text_completion_items`,
//!   `UiEvent::SuggestionSelected`, and `UiEvent::TextSubmitted`.
//! - Fast-entry delimiter tokenization: typing a comma (`,`) or semicolon (`;`)
//!   commits the current prefix match to the selection and resets the input for the next item.
//! - Expandable popover container of checkboxes with live query filtering and bidirectional sync.

use native_gui::{ContainerDirection, GuiError, Ui, UiEvent, WidgetId, WidgetKind};

pub struct MultiSelectDropdown {
    #[allow(dead_code)]
    pub wrapper: WidgetId,
    #[allow(dead_code)]
    pub input_row: WidgetId,
    pub button: WidgetId,
    pub popup: WidgetId,
    pub search_input: WidgetId,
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
        ui.attach(parent, wrapper)?;

        // Oracle OAF LOV pattern: search_input is created first, so it is the
        // primary focusable widget in the tab sequence. The field and the
        // toggle stack vertically: on one row the field's flex growth and
        // the toggle's label could not both fit the 400 px example window,
        // and the shared layout pass squeezed the toggle to
        // "lect options... (2 selected)" with no arrow (r6b review, Windows).
        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Vertical)?;
        ui.set_container_gap(input_row, 4)?;
        ui.attach(wrapper, input_row)?;

        let search_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let _ = ui.set_placeholder_text(search_input, "Search options...");
        ui.attach(input_row, search_input)?;

        // Configure native text completion items for Tab/Enter auto-complete
        let completion_items: Vec<String> = options.iter().map(|s| (*s).to_string()).collect();
        let _ = ui.set_text_completion_items(search_input, &completion_items);

        let button = ui.create(
            WidgetKind::Button,
            Some("Select options... (0 selected)  ▼"),
        )?;
        ui.attach(input_row, button)?;

        let popup = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(popup, ContainerDirection::Vertical)?;
        ui.set_container_padding(popup, 6)?;
        ui.set_container_gap(popup, 4)?;
        ui.attach(wrapper, popup)?;

        let mut items = Vec::new();
        for opt in options {
            let cb = ui.create(WidgetKind::Checkbox, Some(opt))?;
            ui.attach(popup, cb)?;
            items.push((cb, opt.to_string()));
        }

        let is_open = std::env::var("NATIVE_GUI_DROPDOWN_OPEN")
            .map(|v| v == "1")
            .unwrap_or(false);

        if !is_open {
            ui.hide(popup)?;
        }

        Ok(Self {
            wrapper,
            input_row,
            button,
            popup,
            search_input,
            query: String::new(),
            items,
            is_open,
        })
    }

    /// Handles events for the composite multi-select dropdown.
    ///
    /// - `Clicked` on the button toggles the dropdown open/closed state, updates the arrow
    ///   (`▲` when open, `▼` when closed), shows or hides the popup container, and focuses
    ///   the search input when opened.
    /// - `TextChanged` on the search input filters the options by case-insensitive substring match.
    ///   If the user types a delimiter (`,` or `;`), the preceding token is committed into the
    ///   selection and the search field is cleared for the next entry.
    /// - `TextSubmitted` commits the typed query (exact, prefix, or substring match) into the
    ///   selection and clears the search input.
    /// - `SuggestionSelected` commits an accepted auto-complete suggestion into the selection.
    /// - `Toggled` on a checkbox syncs the checked state, updates the button summary text,
    ///   and returns `Some(selected)` with the newly selected option labels.
    pub fn handle_event<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
    ) -> Result<Option<Vec<String>>, GuiError> {
        match event {
            UiEvent::Clicked { widget_id } if *widget_id == self.button => {
                self.is_open = !self.is_open;
                let arrow = if self.is_open { "▲" } else { "▼" };
                let selected = self.selected_items(ui);
                let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
                ui.set_text(self.button, &label)?;
                if self.is_open {
                    ui.show(self.popup)?;
                    let _ = ui.focus(self.search_input);
                } else {
                    ui.hide(self.popup)?;
                }
                Ok(None)
            }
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
                // Auto-open popup on typing if closed so user sees real-time matching list
                if !self.is_open && !text.is_empty() {
                    self.is_open = true;
                    ui.show(self.popup)?;
                    let arrow = if self.is_open { "▲" } else { "▼" };
                    let selected = self.selected_items(ui);
                    let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
                    let _ = ui.set_text(self.button, &label);
                }
                self.filter(ui, text)?;
                Ok(None)
            }
            UiEvent::TextSubmitted { widget_id, text } if *widget_id == self.search_input => {
                // Enter committed in search field: commit the best match (exact or prefix)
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
            UiEvent::SuggestionSelected { widget_id, text } if *widget_id == self.search_input => {
                // Tab/Enter completion suggestion accepted from native completion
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
            UiEvent::Toggled {
                widget_id,
                checked,
            } => {
                if self.items.iter().any(|(id, _)| id == widget_id) {
                    ui.set_checked(*widget_id, *checked)?;
                    let selected = self.selected_items(ui);
                    let arrow = if self.is_open { "▲" } else { "▼" };
                    let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
                    ui.set_text(self.button, &label)?;
                    self.sync_button_summary(ui, &selected)?;
                    return Ok(Some(selected));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Synchronizes the button label summary with the current selection count and arrow.
    pub fn sync_button_summary<B: native_gui::Backend>(
        &self,
        ui: &mut Ui<B>,
        selected: &[String],
    ) -> Result<(), GuiError> {
        let arrow = if self.is_open { "▲" } else { "▼" };
        let label = format!("Select options... ({} selected)  {}", selected.len(), arrow);
        ui.set_text(self.button, &label)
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

    /// Filters the dropdown items by a query string.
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
        for (id, label) in &self.items {
            if needle.is_empty() || label.to_lowercase().contains(&needle) {
                ui.show(*id)?;
            } else {
                ui.hide(*id)?;
            }
        }
        Ok(())
    }

    /// Clears the filter query, shows all items, and clears the search input text.
    #[allow(dead_code)]
    pub fn clear_filter<B: native_gui::Backend>(
        &mut self,
        ui: &mut Ui<B>,
    ) -> Result<(), GuiError> {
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
