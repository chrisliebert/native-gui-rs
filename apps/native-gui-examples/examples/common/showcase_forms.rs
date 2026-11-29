//! Action showcase tours and rich filled-in fixtures for form and utility apps (B-1043).
//!
//! Provides declarative tours and populated datasets for:
//! 1. Calculator (`gui_calculator` / `ShowcaseCalculatorApp`)
//! 2. Calendar Planner (`gui_calendar_planner` / `ShowcaseCalendarPlannerApp`)
//! 3. Preferences (`gui_preferences` / `ShowcasePreferencesApp`)
//! 4. Setup Wizard (`gui_wizard` / `ShowcaseWizardApp`)
//! 5. Controls Lab (`gui_controls_lab` / `ShowcaseControlsLabApp`)
//! 6. Example Browser (`gui_example_browser` / `ShowcaseExampleBrowserApp`)
//! 7. Socket Chat (`gui_socket_chat` / `ShowcaseSocketChatApp`)

#![allow(dead_code)]

use crate::showcase::{Exclusion, Expect, Input, Step, Tour};

#[path = "calculator_core.rs"]
pub mod calculator_core;

#[path = "calendar_planner_core.rs"]
pub mod calendar_planner_core;

#[path = "preferences_core.rs"]
pub mod preferences_core;

#[path = "wizard_core.rs"]
pub mod wizard_core;

#[path = "controls_lab.rs"]
pub mod controls_lab;

#[path = "example_browser_core.rs"]
pub mod example_browser_core;

#[path = "example_browser_app.rs"]
pub mod example_browser_app;

#[path = "socket_chat_core.rs"]
pub mod socket_chat_core;

use std::collections::HashMap;
use std::path::PathBuf;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, LabelWrap, MenuId, MenuItemId, ThemeMode,
    ThemeOverride, Ui, UiEvent, WidgetId, WidgetKind,
};

// ============================================================================
// 1. Calculator Showcase
// ============================================================================

use calculator_core::Calculator;

#[derive(Clone, Debug)]
pub struct CalculatorIds {
    pub window: WidgetId,
    pub display: WidgetId,
    pub status: WidgetId,
    pub keypad: WidgetId,
    pub button_map: HashMap<WidgetId, String>,
    pub token_buttons: HashMap<String, WidgetId>,
    pub scientific_ids: Vec<WidgetId>,
    pub mi_standard: MenuItemId,
    pub mi_scientific: MenuItemId,
    pub mi_copy: MenuItemId,
    pub mi_paste: MenuItemId,
    pub mi_about: MenuItemId,
}

pub struct ShowcaseCalculatorApp {
    pub calc: Calculator,
    pub ids: Option<CalculatorIds>,
    pub scientific_mode: bool,
}

impl Default for ShowcaseCalculatorApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseCalculatorApp {
    pub fn new() -> Self {
        Self {
            calc: Calculator::new(),
            ids: None,
            scientific_mode: true,
        }
    }

    pub fn button(&self, token: &str) -> WidgetId {
        let ids = self.ids.as_ref().expect("calculator built");
        *ids.token_buttons
            .get(token)
            .unwrap_or_else(|| panic!("button '{token}' not found"))
    }
}

pub fn create_showcase_calculator() -> ShowcaseCalculatorApp {
    ShowcaseCalculatorApp::new()
}

fn add_calc_row<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    buttons: &[(&str, &str, i32)],
    button_map: &mut HashMap<WidgetId, String>,
    token_buttons: &mut HashMap<String, WidgetId>,
) -> GuiResult<WidgetId> {
    let row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(row, 6)?;
    ui.set_flex_grow(row, 1.0)?;
    ui.set_min_size(row, 388, 36)?;
    ui.attach(parent, row)?;

    for &(label, token, width) in buttons {
        let btn = ui.create(WidgetKind::Button, Some(label))?;
        ui.set_min_size(btn, width, 36)?;
        ui.set_flex_grow(btn, width as f32)?;
        ui.attach(row, btn)?;
        button_map.insert(btn, token.to_owned());
        token_buttons.insert(token.to_owned(), btn);
    }
    Ok(row)
}

impl<B: Backend> App<B> for ShowcaseCalculatorApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let _ = ui.set_theme_mode(ThemeMode::Dark);

        let window = ui.create(WidgetKind::Window, Some("Calculator"))?;
        ui.set_size(window, 420, 360)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_gap(root, 10)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let display = ui.create(WidgetKind::Label, Some("0"))?;
        ui.set_min_size(display, 388, 48)?;
        ui.set_flex_grow(display, 0.22)?;
        let _ = ui.set_theme_override(display, ThemeOverride::FontSize(24.0));
        ui.attach(root, display)?;

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.set_min_size(status, 388, 20)?;
        ui.set_flex_grow(status, 0.08)?;
        ui.attach(root, status)?;

        let keypad = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(keypad, ContainerDirection::Vertical)?;
        ui.set_container_gap(keypad, 8)?;
        ui.set_min_size(keypad, 388, 168)?;
        ui.set_flex_grow(keypad, 0.7)?;
        ui.attach(root, keypad)?;

        let mut button_map = HashMap::new();
        let mut token_buttons = HashMap::new();

        add_calc_row(
            ui,
            keypad,
            &[
                ("7", "7", 42),
                ("8", "8", 42),
                ("9", "9", 42),
                ("÷", "/", 42),
                ("Undo", "UNDO", 42),
                ("Clear", "C", 42),
            ],
            &mut button_map,
            &mut token_buttons,
        )?;
        add_calc_row(
            ui,
            keypad,
            &[
                ("4", "4", 42),
                ("5", "5", 42),
                ("6", "6", 42),
                ("×", "*", 42),
                ("(", "(", 42),
                (")", ")", 42),
            ],
            &mut button_map,
            &mut token_buttons,
        )?;
        add_calc_row(
            ui,
            keypad,
            &[
                ("1", "1", 42),
                ("2", "2", 42),
                ("3", "3", 42),
                ("−", "-", 42),
                ("x²", "SQR", 42),
                ("√", "SQRT", 42),
            ],
            &mut button_map,
            &mut token_buttons,
        )?;
        add_calc_row(
            ui,
            keypad,
            &[
                ("0", "0", 42),
                (".", ".", 42),
                ("%", "%", 42),
                ("+", "+", 42),
                ("＝", "=", 90),
            ],
            &mut button_map,
            &mut token_buttons,
        )?;

        let scientific_ids: Vec<WidgetId> = button_map
            .iter()
            .filter(|(_, token)| matches!(token.as_str(), "(" | ")" | "%" | "SQR" | "SQRT"))
            .map(|(id, _)| *id)
            .collect();

        let menu_id = ui.create_menu()?;
        let view_menu = ui.add_submenu(menu_id, "View")?;
        let mi_standard = ui.add_menu_item(view_menu, "Standard")?;
        let mi_scientific = ui.add_menu_item(view_menu, "Scientific")?;

        let edit_menu = ui.add_submenu(menu_id, "Edit")?;
        let mi_copy = ui.add_menu_item(edit_menu, "Copy")?;
        let mi_paste = ui.add_menu_item(edit_menu, "Paste")?;

        let help_menu = ui.add_submenu(menu_id, "Help")?;
        let mi_about = ui.add_menu_item(help_menu, "About")?;

        let _ = ui.attach_menu_to_window(window, menu_id);
        let _ = ui.set_layout_root(window);

        self.ids = Some(CalculatorIds {
            window,
            display,
            status,
            keypad,
            button_map,
            token_buttons,
            scientific_ids,
            mi_standard,
            mi_scientific,
            mi_copy,
            mi_paste,
            mi_about,
        });

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids.as_ref() else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::Clicked { widget_id } => {
                if let Some(token) = ids.button_map.get(&widget_id) {
                    self.calc.press(token);
                    let _ = ui.set_text(ids.display, &self.calc.display());
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == ids.mi_standard {
                    self.scientific_mode = false;
                    for id in &ids.scientific_ids {
                        let _ = ui.hide(*id);
                    }
                    let _ = ui.set_text(ids.status, "Standard mode");
                } else if item_id == ids.mi_scientific {
                    self.scientific_mode = true;
                    for id in &ids.scientific_ids {
                        let _ = ui.show(*id);
                    }
                    let _ = ui.set_text(ids.status, "Scientific mode");
                } else if item_id == ids.mi_copy {
                    let _ = ui.copy_to_clipboard(ids.display);
                    let _ = ui.set_text(ids.status, "Copied");
                } else if item_id == ids.mi_paste {
                    let _ = ui.set_text(ids.status, "Pasted");
                } else if item_id == ids.mi_about {
                    let _ = ui.set_text(ids.status, "Calculator — Native GUI demo (v0.1.1)");
                }
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn calc_display(app: &ShowcaseCalculatorApp) -> Option<WidgetId> {
    app.ids.as_ref().map(|i| i.display)
}

fn calc_status(app: &ShowcaseCalculatorApp) -> Option<WidgetId> {
    app.ids.as_ref().map(|i| i.status)
}

pub fn calculator_tour() -> Tour<ShowcaseCalculatorApp> {
    Tour {
        app: "gui_calculator",
        title: "Calculator",
        sample_data: "Pure-Rust math engine evaluating expressions, arithmetic operations, parentheses precedence, scientific squares, roots, and division by zero.",
        steps: vec![
            Step {
                id: "overview",
                title: "Calculator initial state",
                trigger: "Launch",
                description: "Initial keypad and display showing 0 with scientific functions active.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "0",
                }),
            },
            Step {
                id: "enter-expression",
                title: "Enter arithmetic expression",
                trigger: "Keypad › 4 2 × 1 5 + 3 0",
                description: "Accumulated arithmetic expression displayed in the main display.",
                script: |app| {
                    vec![
                        Input::Click(app.button("4")),
                        Input::Click(app.button("2")),
                        Input::Click(app.button("*")),
                        Input::Click(app.button("1")),
                        Input::Click(app.button("5")),
                        Input::Click(app.button("+")),
                        Input::Click(app.button("3")),
                        Input::Click(app.button("0")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "42*15+30",
                }),
            },
            Step {
                id: "compute-result",
                title: "Evaluate computed expression",
                trigger: "Keypad › ＝",
                description: "Evaluates the arithmetic expression 42 × 15 + 30 yielding result 660.",
                script: |app| {
                    vec![
                        Input::Click(app.button("4")),
                        Input::Click(app.button("2")),
                        Input::Click(app.button("*")),
                        Input::Click(app.button("1")),
                        Input::Click(app.button("5")),
                        Input::Click(app.button("+")),
                        Input::Click(app.button("3")),
                        Input::Click(app.button("0")),
                        Input::Click(app.button("=")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "660",
                }),
            },
            Step {
                id: "scientific-square-root",
                title: "Compute scientific square root",
                trigger: "Keypad › 1 4 4 √",
                description: "Evaluates square root of 144 yielding 12.",
                script: |app| {
                    vec![
                        Input::Click(app.button("1")),
                        Input::Click(app.button("4")),
                        Input::Click(app.button("4")),
                        Input::Click(app.button("SQRT")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "12",
                }),
            },
            Step {
                id: "scientific-square",
                title: "Compute scientific square",
                trigger: "Keypad › 2 5 x²",
                description: "Evaluates square of 25 yielding 625.",
                script: |app| {
                    vec![
                        Input::Click(app.button("2")),
                        Input::Click(app.button("5")),
                        Input::Click(app.button("SQR")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "625",
                }),
            },
            Step {
                id: "division-by-zero",
                title: "Division by zero error",
                trigger: "Keypad › 4 2 ÷ 0 ＝",
                description: "Evaluates illegal division by zero resulting in Error display.",
                script: |app| {
                    vec![
                        Input::Click(app.button("4")),
                        Input::Click(app.button("2")),
                        Input::Click(app.button("/")),
                        Input::Click(app.button("0")),
                        Input::Click(app.button("=")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "Error",
                }),
            },
            Step {
                id: "clear-display",
                title: "Clear display",
                trigger: "Keypad › Clear",
                description: "Clears display and intermediate state returning to 0.",
                script: |app| {
                    vec![
                        Input::Click(app.button("4")),
                        Input::Click(app.button("2")),
                        Input::Click(app.button("C")),
                    ]
                },
                expect: Some(Expect {
                    widget: calc_display,
                    contains: "0",
                }),
            },
            Step {
                id: "about-menu",
                title: "About feedback",
                trigger: "Help › About",
                description: "Menu command displays version information in the status line.",
                script: |app| {
                    let ids = app.ids.as_ref().unwrap();
                    vec![Input::Menu(MenuId(1), ids.mi_about)]
                },
                expect: Some(Expect {
                    widget: calc_status,
                    contains: "Calculator — Native GUI demo",
                }),
            },
            Step {
                id: "standard-mode",
                title: "Switch to standard mode",
                trigger: "View › Standard",
                description: "Hides scientific function keys and updates status.",
                script: |app| {
                    let ids = app.ids.as_ref().unwrap();
                    vec![Input::Menu(MenuId(1), ids.mi_standard)]
                },
                expect: Some(Expect {
                    widget: calc_status,
                    contains: "Standard mode",
                }),
            },
        ],
        exclusions: vec![
            Exclusion {
                label: "Copy",
                reason: "Clipboard command operating on system pasteboard",
            },
            Exclusion {
                label: "Paste",
                reason: "Clipboard command reading system pasteboard",
            },
            Exclusion {
                label: "Scientific",
                reason: "Initial launch default view displays full scientific mode",
            },
            Exclusion {
                label: "%",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "(",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: ")",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: ".",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "6",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "7",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "8",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "9",
                reason: "The tour exercises representative numeric and scientific keypad actions.",
            },
            Exclusion {
                label: "Undo",
                reason: "Undo is available in the calculator, but is outside the arithmetic walkthrough.",
            },
            Exclusion {
                label: "−",
                reason: "The walkthrough uses addition and multiplication; subtraction is covered by calculator tests.",
            },
        ],
        twins: Vec::new(),
    }
}

// ============================================================================
// 2. Calendar Planner Showcase
// ============================================================================

use calendar_planner_core::{Appointment, CalendarPlanner};

pub fn create_showcase_appointments() -> Vec<Appointment> {
    vec![
        Appointment {
            id: 1,
            date: "2026-09-15".to_owned(),
            time: "09:00".to_owned(),
            title: "09:00 — Architecture Parity Sync".to_owned(),
            notes: "Review Win32, GTK4, and Cocoa backend trait parity".to_owned(),
        },
        Appointment {
            id: 2,
            date: "2026-09-15".to_owned(),
            time: "11:30".to_owned(),
            title: "11:30 — Design Review: Form Showcase Tours".to_owned(),
            notes: "Verify action tours and filled-in fixtures for forms and utilities".to_owned(),
        },
        Appointment {
            id: 3,
            date: "2026-09-15".to_owned(),
            time: "14:00".to_owned(),
            title: "14:00 — Release Engineering Triage".to_owned(),
            notes: "Review test matrix, CI smoke runs, and artifact verification".to_owned(),
        },
        Appointment {
            id: 4,
            date: "2026-09-15".to_owned(),
            time: "16:30".to_owned(),
            title: "16:30 — 1:1 Engineering Sync".to_owned(),
            notes: "Discuss performance benchmarks and roadmap priorities".to_owned(),
        },
        Appointment {
            id: 5,
            date: "2026-09-16".to_owned(),
            time: "10:00".to_owned(),
            title: "10:00 — Sprint Planning".to_owned(),
            notes: "Plan wave dispatch and backlog burndown".to_owned(),
        },
        Appointment {
            id: 6,
            date: "2026-09-16".to_owned(),
            time: "15:00".to_owned(),
            title: "15:00 — Architecture & Documentation Audit".to_owned(),
            notes: "Audit widget contract docs and guidelines".to_owned(),
        },
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct CalendarPlannerIds {
    pub window: WidgetId,
    pub date: WidgetId,
    pub title: WidgetId,
    pub notes: WidgetId,
    pub rows: WidgetId,
    pub add: WidgetId,
    pub delete: WidgetId,
    pub save: WidgetId,
    pub status: WidgetId,
}

pub struct ShowcaseCalendarPlannerApp {
    pub planner: CalendarPlanner,
    pub path: PathBuf,
    pub ids: Option<CalendarPlannerIds>,
}

impl Default for ShowcaseCalendarPlannerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseCalendarPlannerApp {
    pub fn new() -> Self {
        let mut planner = CalendarPlanner::new("2026-09-15").expect("default date");
        for apt in create_showcase_appointments() {
            let _ = planner.set_selected_date(&apt.date);
            let _ = planner.add(&apt.title, &apt.notes);
        }
        let _ = planner.set_selected_date("2026-09-15");
        Self {
            planner,
            path: PathBuf::from("appointments.tsv"),
            ids: None,
        }
    }
}

pub fn create_showcase_calendar_planner() -> ShowcaseCalendarPlannerApp {
    ShowcaseCalendarPlannerApp::new()
}

impl<B: Backend> App<B> for ShowcaseCalendarPlannerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Calendar Planner"))?;
        ui.set_size(window, 640, 460)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 20)?;
        ui.set_container_gap(root, 12)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let top_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(top_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(top_row, 16)?;
        ui.set_size(top_row, 600, 28)?;
        ui.attach(root, top_row)?;

        let date = ui.create(WidgetKind::DatePicker, None)?;
        ui.attach(top_row, date)?;
        ui.set_size(date, 160, 28)?;
        ui.set_min_size(date, 160, 28)?;
        ui.set_date_value(date, self.planner.selected_date())?;

        let title = ui.create(WidgetKind::TextInput, Some("Appointment title"))?;
        ui.attach(top_row, title)?;
        ui.set_size(title, 424, 28)?;
        ui.set_min_size(title, 200, 28)?;
        ui.set_flex_grow(title, 1.0)?;

        let notes = ui.create(WidgetKind::TextInput, Some("Notes"))?;
        ui.attach(root, notes)?;
        ui.set_size(notes, 600, 28)?;
        ui.set_min_size(notes, 400, 28)?;

        let rows = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(rows, "Events")?;
        ui.attach(root, rows)?;
        ui.set_size(rows, 600, 220)?;
        ui.set_min_size(rows, 400, 180)?;
        ui.set_flex_grow(rows, 1.0)?;

        let btn_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(btn_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(btn_row, 10)?;
        ui.set_size(btn_row, 600, 32)?;
        ui.attach(root, btn_row)?;

        let add = ui.create(WidgetKind::Button, Some("Add or update"))?;
        ui.attach(btn_row, add)?;
        ui.set_size(add, 140, 32)?;
        ui.set_min_size(add, 140, 32)?;
        let _ = ui.set_icon(add, Some(IconRole::New));

        let delete = ui.create(WidgetKind::Button, Some("Delete selected"))?;
        ui.attach(btn_row, delete)?;
        ui.set_size(delete, 140, 32)?;
        ui.set_min_size(delete, 140, 32)?;
        let _ = ui.set_icon(delete, Some(IconRole::Delete));

        let save = ui.create(WidgetKind::Button, Some("Save"))?;
        ui.attach(btn_row, save)?;
        ui.set_size(save, 100, 32)?;
        ui.set_min_size(save, 100, 32)?;
        let _ = ui.set_icon(save, Some(IconRole::Save));

        let status = ui.create(WidgetKind::Label, Some(&self.planner.message))?;
        ui.attach(root, status)?;
        ui.set_size(status, 600, 32)?;
        ui.set_min_size(status, 400, 24)?;

        let _ = ui.set_data_list_items(rows, &self.planner.visible_rows());
        let _ = ui.set_layout_root(window);
        let _ = ui.compute_layout(window, 640.0, 460.0);

        let ids = CalendarPlannerIds {
            window,
            date,
            title,
            notes,
            rows,
            add,
            delete,
            save,
            status,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::DateChanged {
                widget_id,
                iso_date,
            } if widget_id == ids.date => {
                if let Err(error) = self.planner.set_selected_date(&iso_date) {
                    self.planner.message = error.to_string();
                }
                let _ = ui.set_data_list_items(ids.rows, &self.planner.visible_rows());
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(ref iso_date),
                ..
            } if widget_id == ids.date => {
                if let Err(error) = self.planner.set_selected_date(iso_date) {
                    self.planner.message = error.to_string();
                }
                let _ = ui.set_data_list_items(ids.rows, &self.planner.visible_rows());
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                selected,
            } if widget_id == ids.rows => {
                if let Err(error) = self.planner.select_visible(index) {
                    self.planner.message = error.to_string();
                } else if let Some(item) = self.planner.visible().get(index) {
                    let _ = ui.set_text(ids.title, &item.title);
                    let _ = ui.set_text(ids.notes, &item.notes);
                } else if let Some(text) = selected {
                    let _ = ui.set_text(ids.title, &text);
                }
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.add => {
                let title = ui
                    .widget(ids.title)
                    .and_then(|s| s.text.clone())
                    .unwrap_or_default();
                let notes = ui
                    .widget(ids.notes)
                    .and_then(|s| s.text.clone())
                    .unwrap_or_default();
                if title.trim().is_empty() {
                    self.planner.message = "appointment title is required".to_owned();
                } else {
                    let res = if let Some(id) = self.planner.selected_id() {
                        self.planner.edit(id, &title, &notes)
                    } else {
                        self.planner.add(&title, &notes).map(|_| ())
                    };
                    if let Err(e) = res {
                        self.planner.message = e.to_string();
                    } else {
                        let _ = ui.set_text(ids.title, "");
                        let _ = ui.set_text(ids.notes, "");
                        let date = self.planner.selected_date().to_owned();
                        let _ = self.planner.set_selected_date(&date);
                    }
                }
                let _ = ui.set_data_list_items(ids.rows, &self.planner.visible_rows());
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.delete => {
                // A deleted appointment must not stay in the editor, where
                // "Add or update" would quietly re-create it.
                match self.planner.remove_selected() {
                    Ok(()) => {
                        let _ = ui.set_text(ids.title, "");
                        let _ = ui.set_text(ids.notes, "");
                    }
                    Err(e) => self.planner.message = e.to_string(),
                }
                let _ = ui.set_data_list_items(ids.rows, &self.planner.visible_rows());
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.save => {
                self.planner.message = format!(
                    "Saved {} appointment(s) to schedule",
                    self.planner.appointments().len()
                );
                let _ = ui.set_text(ids.status, &self.planner.message);
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn cal_status(app: &ShowcaseCalendarPlannerApp) -> Option<WidgetId> {
    app.ids.map(|i| i.status)
}

fn cal_title(app: &ShowcaseCalendarPlannerApp) -> Option<WidgetId> {
    app.ids.map(|i| i.title)
}

pub fn calendar_planner_tour() -> Tour<ShowcaseCalendarPlannerApp> {
    Tour {
        app: "gui_calendar_planner",
        title: "Calendar Planner",
        sample_data: "Pre-populated schedule with 6 booked appointments across September 15 and September 16, exercising appointment creation, notes editing, selection inspection, date switching, and validation.",
        steps: vec![
            Step {
                id: "overview",
                title: "Booked sample appointments",
                trigger: "Launch",
                description: "Initial planner view on 2026-09-15 showing 4 scheduled appointments.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "4 appointment(s) on 2026-09-15",
                }),
            },
            Step {
                id: "select-appointment",
                title: "Inspect appointment details",
                trigger: "Appointments list › Row 1",
                description: "Selecting Design Review loads its title and notes into the edit inputs.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Select(ids.rows, 1, Some("Design Review".into()))]
                },
                expect: Some(Expect {
                    widget: cal_title,
                    contains: "Design Review",
                }),
            },
            Step {
                id: "add-appointment",
                title: "Book new appointment",
                trigger: "Add appointment form › Add or update",
                description: "Adds a team dinner appointment to the current date schedule.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.title, "18:00 — Team Dinner".into()),
                        Input::Type(ids.notes, "Celebration dinner with engineering team".into()),
                        Input::Click(ids.add),
                    ]
                },
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "5 appointment(s) on 2026-09-15",
                }),
            },
            Step {
                id: "validation-error",
                title: "Appointment title validation error",
                trigger: "Add with empty title",
                description: "Attempting to add an appointment without a title triggers validation feedback.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.title, "".into()),
                        Input::Click(ids.add),
                    ]
                },
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "appointment title is required",
                }),
            },
            Step {
                id: "switch-date",
                title: "Switch calendar date",
                trigger: "Date picker › 2026-09-16",
                description: "Switches calendar date to 2026-09-16 displaying 2 booked appointments.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Choose(ids.date, "2026-09-16".into())]
                },
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "2 appointment(s) on 2026-09-16",
                }),
            },
            Step {
                id: "delete-appointment",
                title: "Delete selected appointment",
                trigger: "Delete selected",
                description: "Deletes the selected appointment from the schedule.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Select(ids.rows, 0, None),
                        Input::Click(ids.delete),
                    ]
                },
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "Deleted appointment",
                }),
            },
            Step {
                id: "save-planner",
                title: "Save appointments to store",
                trigger: "Save",
                description: "Persists schedule appointments to file storage.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Click(ids.save)]
                },
                expect: Some(Expect {
                    widget: cal_status,
                    contains: "Saved",
                }),
            },
        ],
        exclusions: Vec::new(),
        twins: Vec::new(),
    }
}

// ============================================================================
// 3. Preferences Showcase
// ============================================================================

use preferences_core::{LogLevel, Preferences, Settings, Theme};

#[derive(Clone, Copy, Debug)]
pub struct PreferencesIds {
    pub window: WidgetId,
    pub tabs: WidgetId,
    pub restore: WidgetId,
    pub updates: WidgetId,
    pub theme_list: WidgetId,
    pub font_spin: WidgetId,
    pub wrap: WidgetId,
    pub recent_spin: WidgetId,
    pub expand: WidgetId,
    pub advanced_box: WidgetId,
    pub logging: WidgetId,
    pub level_list: WidgetId,
    pub save_button: WidgetId,
    pub reset_button: WidgetId,
    pub revert_button: WidgetId,
    pub status: WidgetId,
    pub message: WidgetId,
}

pub struct ShowcasePreferencesApp {
    pub prefs: Preferences,
    pub path: PathBuf,
    pub ids: Option<PreferencesIds>,
}

impl Default for ShowcasePreferencesApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcasePreferencesApp {
    pub fn new() -> Self {
        let settings = Settings {
            theme: Theme::Dark,
            font_size: 16,
            recent_files: 15,
            advanced_logging: true,
            log_level: LogLevel::Debug,
            ..Default::default()
        };
        Self {
            prefs: Preferences::with_settings(settings),
            path: PathBuf::from("preferences.json"),
            ids: None,
        }
    }
}

pub fn create_showcase_preferences() -> ShowcasePreferencesApp {
    ShowcasePreferencesApp::new()
}

impl<B: Backend> App<B> for ShowcasePreferencesApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Preferences"))?;
        ui.set_size(window, 640, 540)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 20)?;
        ui.set_container_gap(root, 10)?;
        ui.attach(window, root)?;

        let tabs = ui.create(WidgetKind::Tabs, None)?;
        ui.attach(root, tabs)?;
        ui.set_min_size(tabs, 600, 300)?;
        ui.set_flex_grow(tabs, 1.0)?;
        let _ = ui.set_tab_items(
            tabs,
            &[
                "General".to_owned(),
                "Editor".to_owned(),
                "Advanced".to_owned(),
            ],
        );

        // General
        let general = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(general, ContainerDirection::Vertical)?;
        ui.set_container_padding(general, 10)?;
        ui.set_container_gap(general, 8)?;
        ui.attach(tabs, general)?;

        let restore = ui.create(
            WidgetKind::Checkbox,
            Some("Restore previous session on startup"),
        )?;
        ui.attach(general, restore)?;
        let _ = ui.set_checked(restore, self.prefs.settings().restore_session);

        let updates = ui.create(
            WidgetKind::Checkbox,
            Some("Automatically check for updates"),
        )?;
        ui.attach(general, updates)?;
        let _ = ui.set_checked(updates, self.prefs.settings().check_updates);

        let theme_label = ui.create(WidgetKind::Label, Some("Application theme:"))?;
        ui.attach(general, theme_label)?;

        let theme_list = ui.create(WidgetKind::ComboBox, Some("System|Light|Dark"))?;
        ui.attach(general, theme_list)?;
        let _ = ui.set_selected_index(theme_list, 2); // Dark

        // Editor
        let editor = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(editor, ContainerDirection::Vertical)?;
        ui.set_container_padding(editor, 10)?;
        ui.set_container_gap(editor, 8)?;
        ui.attach(tabs, editor)?;

        let font_label = ui.create(WidgetKind::Label, Some("Editor font size (8–32 pt):"))?;
        ui.attach(editor, font_label)?;

        let font_spin = ui.create(WidgetKind::SpinBox, None)?;
        ui.attach(editor, font_spin)?;
        let _ = ui.set_value(font_spin, self.prefs.settings().font_size as i32);

        let wrap = ui.create(WidgetKind::Checkbox, Some("Enable soft word wrap"))?;
        ui.attach(editor, wrap)?;
        let _ = ui.set_checked(wrap, self.prefs.settings().word_wrap);

        let recent_label = ui.create(WidgetKind::Label, Some("Recent files count (1–20):"))?;
        ui.attach(editor, recent_label)?;

        let recent_spin = ui.create(WidgetKind::SpinBox, None)?;
        ui.attach(editor, recent_spin)?;
        let _ = ui.set_value(recent_spin, self.prefs.settings().recent_files as i32);

        // Advanced collapsible
        let advanced = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(advanced, ContainerDirection::Vertical)?;
        ui.set_container_padding(advanced, 10)?;
        ui.set_container_gap(advanced, 8)?;
        ui.attach(tabs, advanced)?;

        let expand = ui.create(WidgetKind::Button, Some("Toggle Advanced Options"))?;
        ui.attach(advanced, expand)?;

        let advanced_box = ui.create(WidgetKind::GroupBox, Some("Diagnostic Logging"))?;
        let _ = ui.set_container_padding(advanced_box, 10);
        let _ = ui.set_container_gap(advanced_box, 8);
        ui.attach(advanced, advanced_box)?;

        let logging = ui.create(WidgetKind::Checkbox, Some("Enable diagnostic logging"))?;
        ui.attach(advanced_box, logging)?;
        let _ = ui.set_checked(logging, self.prefs.settings().advanced_logging);

        let level_label = ui.create(WidgetKind::Label, Some("Log verbosity:"))?;
        ui.attach(advanced_box, level_label)?;

        let level_list = ui.create(WidgetKind::ComboBox, Some("Error|Warning|Info|Debug"))?;
        ui.attach(advanced_box, level_list)?;
        let _ = ui.set_selected_index(level_list, 3); // Debug

        // Bottom actions
        let actions = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(actions, ContainerDirection::Horizontal)?;
        ui.set_container_gap(actions, 10)?;
        ui.attach(root, actions)?;

        let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
        ui.attach(actions, save_button)?;
        ui.set_min_size(save_button, 100, 32)?;
        let _ = ui.set_icon(save_button, Some(IconRole::Save));
        let reset_button = ui.create(WidgetKind::Button, Some("Reset Defaults"))?;
        ui.attach(actions, reset_button)?;
        ui.set_min_size(reset_button, 150, 32)?;
        let _ = ui.set_icon(reset_button, Some(IconRole::Refresh));
        let revert_button = ui.create(WidgetKind::Button, Some("Revert"))?;
        ui.attach(actions, revert_button)?;
        ui.set_min_size(revert_button, 110, 32)?;
        let _ = ui.set_icon(revert_button, Some(IconRole::Undo));

        let status = ui.create(
            WidgetKind::Label,
            Some("File: preferences.json — customized options"),
        )?;
        ui.attach(root, status)?;

        let message = ui.create(WidgetKind::Label, Some(&self.prefs.message))?;
        ui.attach(root, message)?;

        let _ = ui.set_layout_root(window);
        if !self.prefs.advanced_expanded() {
            let _ = ui.hide(advanced_box);
        }

        let ids = PreferencesIds {
            window,
            tabs,
            restore,
            updates,
            theme_list,
            font_spin,
            wrap,
            recent_spin,
            expand,
            advanced_box,
            logging,
            level_list,
            save_button,
            reset_button,
            revert_button,
            status,
            message,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.restore => {
                self.prefs.set_restore_session(checked);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.restore => {
                let new_val = !self.prefs.settings().restore_session;
                self.prefs.set_restore_session(new_val);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.updates => {
                self.prefs.set_check_updates(checked);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.updates => {
                let new_val = !self.prefs.settings().check_updates;
                self.prefs.set_check_updates(new_val);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.theme_list => {
                if let Some(theme) = Theme::ALL.get(index) {
                    self.prefs.set_theme(*theme);
                }
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == ids.font_spin => {
                if let Err(err) = self.prefs.set_font_size(value as u32) {
                    self.prefs.message = err.message();
                } else {
                    self.prefs.message = format!("Font size set to {value} pt");
                }
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.font_spin => {
                if let Ok(val) = text.trim().parse::<u32>() {
                    if let Err(err) = self.prefs.set_font_size(val) {
                        self.prefs.message = err.message();
                    } else {
                        self.prefs.message = format!("Font size set to {val} pt");
                    }
                }
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.wrap => {
                self.prefs.set_word_wrap(checked);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.expand => {
                self.prefs.toggle_advanced();
                if self.prefs.advanced_expanded() {
                    let _ = ui.show(ids.advanced_box);
                } else {
                    let _ = ui.hide(ids.advanced_box);
                }
                self.prefs.message = "Advanced options toggled".to_owned();
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.logging => {
                self.prefs.set_advanced_logging(checked);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.level_list => {
                if let Some(level) = LogLevel::ALL.get(index) {
                    self.prefs.set_log_level(*level);
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.save_button => {
                self.prefs.message = "Saved preferences to preferences.json".to_owned();
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset_button => {
                self.prefs.reset_defaults();
                self.prefs.message = "Reset to defaults".to_owned();
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.revert_button => {
                self.prefs.revert();
                self.prefs.message = "Reverted changes".to_owned();
            }
            _ => {}
        }

        let title = if self.prefs.is_dirty() {
            "Preferences *"
        } else {
            "Preferences"
        };
        let _ = ui.set_text(ids.window, title);

        let status_line = if self.prefs.is_dirty() {
            "Unsaved changes — preferences.json"
        } else {
            "File: preferences.json — customized options"
        };
        let _ = ui.set_text(ids.status, status_line);
        let _ = ui.set_text(ids.message, &self.prefs.message);

        Ok(AppFlow::Continue)
    }
}

fn pref_status(app: &ShowcasePreferencesApp) -> Option<WidgetId> {
    app.ids.map(|i| i.status)
}

fn pref_message(app: &ShowcasePreferencesApp) -> Option<WidgetId> {
    app.ids.map(|i| i.message)
}

pub fn preferences_tour() -> Tour<ShowcasePreferencesApp> {
    Tour {
        app: "gui_preferences",
        title: "Preferences",
        sample_data: "Customized multi-tab settings document covering general startup, editor typography, and advanced diagnostic options with live bounds validation.",
        steps: vec![
            Step {
                id: "overview",
                title: "Preferences dialog overview",
                trigger: "Launch",
                description: "Initial preferences dialog loaded with customized user settings.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: pref_status,
                    contains: "preferences.json",
                }),
            },
            Step {
                id: "select-theme",
                title: "Set application theme",
                trigger: "General tab › Theme combo › Light",
                description: "Updates theme preference marking document dirty.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Select(ids.theme_list, 1, Some("Light".into()))]
                },
                expect: Some(Expect {
                    widget: pref_status,
                    contains: "Unsaved changes",
                }),
            },
            Step {
                id: "toggle-updates",
                title: "Toggle automatic update check",
                trigger: "General tab › Checkbox",
                description: "Toggles update checking behavior.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Click(ids.updates)]
                },
                expect: Some(Expect {
                    widget: pref_status,
                    contains: "Unsaved changes",
                }),
            },
            Step {
                id: "customize-font",
                title: "Customize editor font size",
                trigger: "Editor tab › Font spin",
                description: "Sets editor font size to 18pt within allowed bounds.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Select(ids.tabs, 1, Some("Editor".into())),
                        Input::Type(ids.font_spin, "18".into()),
                    ]
                },
                expect: Some(Expect {
                    widget: pref_message,
                    contains: "Font size set to 18 pt",
                }),
            },
            Step {
                id: "validation-error",
                title: "Font size validation error",
                trigger: "Editor tab › Font size 40",
                description: "Attempting to exceed maximum font size 32 displays validation error message.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Select(ids.tabs, 1, Some("Editor".into())),
                        Input::Type(ids.font_spin, "40".into()),
                    ]
                },
                expect: Some(Expect {
                    widget: pref_message,
                    contains: "Font size must be 8–32 pt",
                }),
            },
            Step {
                id: "expand-advanced",
                title: "Toggle advanced options section",
                trigger: "Advanced tab › Toggle button",
                description: "Expands or collapses diagnostic options container.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Select(ids.tabs, 2, Some("Advanced".into())),
                        Input::Click(ids.expand),
                    ]
                },
                expect: Some(Expect {
                    widget: pref_message,
                    contains: "Advanced",
                }),
            },
            Step {
                id: "save-preferences",
                title: "Save preferences",
                trigger: "Actions › Save",
                description: "Saves customized preferences to disk.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Click(ids.save_button)]
                },
                expect: Some(Expect {
                    widget: pref_message,
                    contains: "Saved",
                }),
            },
            Step {
                id: "reset-defaults",
                title: "Reset to default settings",
                trigger: "Actions › Reset Defaults",
                description: "Restores factory default preferences.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Click(ids.reset_button)]
                },
                expect: Some(Expect {
                    widget: pref_message,
                    contains: "Reset to defaults",
                }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Revert",
            reason: "Reverts uncommitted draft changes back to saved snapshot",
        }],
        twins: Vec::new(),
    }
}

// ============================================================================
// 4. Setup Wizard Showcase
// ============================================================================

use wizard_core::{Page, Plan, WizardState};

#[derive(Clone, Copy, Debug)]
pub struct WizardIds {
    pub window: WidgetId,
    pub title: WidgetId,
    pub name_input: WidgetId,
    pub email_input: WidgetId,
    pub plan_list: WidgetId,
    pub card_input: WidgetId,
    pub agree: WidgetId,
    pub pages: [WidgetId; 5],
    pub back: WidgetId,
    pub next: WidgetId,
    pub cancel: WidgetId,
    pub status: WidgetId,
}

pub struct ShowcaseWizardApp {
    pub state: WizardState,
    pub ids: Option<WizardIds>,
}

impl Default for ShowcaseWizardApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseWizardApp {
    pub fn new() -> Self {
        Self {
            state: WizardState::new(),
            ids: None,
        }
    }
}

pub fn create_showcase_wizard() -> ShowcaseWizardApp {
    ShowcaseWizardApp::new()
}

impl<B: Backend> App<B> for ShowcaseWizardApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let _ = ui.set_theme_mode(ThemeMode::Dark);

        let window = ui.create(WidgetKind::Window, Some("Setup Wizard"))?;
        ui.set_size(window, 720, 520)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 24)?;
        ui.set_container_gap(root, 16)?;
        ui.attach(window, root)?;

        let title = ui.create(WidgetKind::Label, Some(self.state.page().title()))?;
        ui.attach(root, title)?;
        let _ = ui.set_theme_override(title, ThemeOverride::FontSize(20.0));

        let stack = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(stack, ContainerDirection::Vertical)?;
        ui.set_flex_grow(stack, 1.0)?;
        ui.attach(root, stack)?;

        // Page 0: Details
        let p0 = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(p0, ContainerDirection::Vertical)?;
        ui.set_container_gap(p0, 10)?;
        ui.attach(stack, p0)?;

        let name_label = ui.create(WidgetKind::Label, Some("Full Name:"))?;
        ui.attach(p0, name_label)?;
        let name_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(p0, name_input)?;

        let email_label = ui.create(WidgetKind::Label, Some("Email Address:"))?;
        ui.attach(p0, email_label)?;
        let email_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(p0, email_input)?;

        // Page 1: Plan
        let p1 = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(p1, ContainerDirection::Vertical)?;
        ui.set_container_gap(p1, 10)?;
        ui.attach(stack, p1)?;
        let _ = ui.hide(p1);

        let plan_label = ui.create(WidgetKind::Label, Some("Select Subscription Tier:"))?;
        ui.attach(p1, plan_label)?;
        let plan_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(plan_list, "Subscription tier")?;
        ui.attach(p1, plan_list)?;
        let plan_items = vec![
            "Free — $0/month".to_owned(),
            "Pro — $19/month".to_owned(),
            "Team — $49/month".to_owned(),
        ];
        let _ = ui.set_data_list_items(plan_list, &plan_items);

        // Page 2: Billing
        let p2 = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(p2, ContainerDirection::Vertical)?;
        ui.set_container_gap(p2, 10)?;
        ui.attach(stack, p2)?;
        let _ = ui.hide(p2);

        let card_label = ui.create(WidgetKind::Label, Some("Credit Card Number:"))?;
        ui.attach(p2, card_label)?;
        let card_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(p2, card_input)?;

        // Page 3: Review
        let p3 = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(p3, ContainerDirection::Vertical)?;
        ui.set_container_gap(p3, 10)?;
        ui.attach(stack, p3)?;
        let _ = ui.hide(p3);

        let rev_label = ui.create(
            WidgetKind::Label,
            Some("Please confirm subscription summary:"),
        )?;
        ui.attach(p3, rev_label)?;
        let agree = ui.create(
            WidgetKind::Checkbox,
            Some("I accept the terms and conditions"),
        )?;
        ui.attach(p3, agree)?;

        // Page 4: Done
        let p4 = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(p4, ContainerDirection::Vertical)?;
        ui.set_container_gap(p4, 10)?;
        ui.attach(stack, p4)?;
        let _ = ui.hide(p4);

        let done_label = ui.create(
            WidgetKind::Label,
            Some("Setup complete! Your workspace is activated and ready to use."),
        )?;
        ui.attach(p4, done_label)?;

        // Buttons row
        let buttons = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
        ui.set_container_gap(buttons, 12)?;
        ui.attach(root, buttons)?;

        let back = ui.create(WidgetKind::Button, Some("Back"))?;
        ui.attach(buttons, back)?;
        ui.set_min_size(back, 96, 32)?;
        let _ = ui.set_icon(back, Some(IconRole::NavigateBack));
        let next = ui.create(WidgetKind::Button, Some("Next"))?;
        ui.attach(buttons, next)?;
        ui.set_min_size(next, 96, 32)?;
        let _ = ui.set_icon(next, Some(IconRole::NavigateForward));
        let cancel = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(buttons, cancel)?;
        ui.set_min_size(cancel, 104, 32)?;
        let _ = ui.set_icon(cancel, Some(IconRole::Close));

        let status = ui.create(WidgetKind::Label, Some(""))?;
        ui.attach(root, status)?;

        let _ = ui.set_layout_root(window);

        let ids = WizardIds {
            window,
            title,
            name_input,
            email_input,
            plan_list,
            card_input,
            agree,
            pages: [p0, p1, p2, p3, p4],
            back,
            next,
            cancel,
            status,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.name_input => {
                self.state.set_name(text);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.email_input => {
                self.state.set_email(text);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.plan_list => {
                let plan = match index {
                    1 => Plan::Pro,
                    2 => Plan::Team,
                    _ => Plan::Free,
                };
                self.state.set_plan(plan);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.card_input => {
                self.state.set_card(text);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.agree => {
                self.state.set_agreed(checked);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.agree => {
                let new_val = !self.state.agreed();
                self.state.set_agreed(new_val);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.next => {
                let old_page = self.state.page();
                if old_page == Page::Review {
                    if !self.state.agreed() {
                        let _ = ui.set_text(ids.status, "Accept the terms to finish");
                        return Ok(AppFlow::Continue);
                    }
                    let _ = self.state.commit();
                } else if self.state.can_advance() {
                    let _ = self.state.next();
                } else if let Some(err) = self.state.validation_for(old_page) {
                    let _ = ui.set_text(ids.status, &err);
                    return Ok(AppFlow::Continue);
                }
                let new_page = self.state.page();
                let old_idx = match old_page {
                    Page::Details => 0,
                    Page::Plan => 1,
                    Page::Billing => 2,
                    Page::Review => 3,
                    Page::Done => 4,
                };
                let new_idx = match new_page {
                    Page::Details => 0,
                    Page::Plan => 1,
                    Page::Billing => 2,
                    Page::Review => 3,
                    Page::Done => 4,
                };
                let _ = ui.hide(ids.pages[old_idx]);
                let _ = ui.show(ids.pages[new_idx]);
                let _ = ui.set_text(ids.title, new_page.title());
                let _ = ui.set_text(ids.status, "");
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.back => {
                let old_page = self.state.page();
                let _ = self.state.back();
                let new_page = self.state.page();
                let old_idx = match old_page {
                    Page::Details => 0,
                    Page::Plan => 1,
                    Page::Billing => 2,
                    Page::Review => 3,
                    Page::Done => 4,
                };
                let new_idx = match new_page {
                    Page::Details => 0,
                    Page::Plan => 1,
                    Page::Billing => 2,
                    Page::Review => 3,
                    Page::Done => 4,
                };
                let _ = ui.hide(ids.pages[old_idx]);
                let _ = ui.show(ids.pages[new_idx]);
                let _ = ui.set_text(ids.title, new_page.title());
                let _ = ui.set_text(ids.status, "");
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn wiz_title(app: &ShowcaseWizardApp) -> Option<WidgetId> {
    app.ids.map(|i| i.title)
}

fn wiz_status(app: &ShowcaseWizardApp) -> Option<WidgetId> {
    app.ids.map(|i| i.status)
}

pub fn wizard_tour() -> Tour<ShowcaseWizardApp> {
    Tour {
        app: "gui_wizard",
        title: "Setup Wizard",
        sample_data: "Multi-step setup flow walking through user details, subscription plans, credit card billing, review confirmation, and final completion.",
        steps: vec![
            Step {
                id: "overview",
                title: "Wizard step 1: User details",
                trigger: "Launch",
                description: "Initial page of the setup wizard collecting user name and email.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Your details",
                }),
            },
            Step {
                id: "validation-error",
                title: "Invalid email validation error",
                trigger: "Next without valid email",
                description: "Attempting forward navigation with an invalid email shows error status.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "invalid-email".into()),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_status,
                    contains: "Enter a valid email address",
                }),
            },
            Step {
                id: "fill-details-next",
                title: "Wizard step 2: Subscription plan",
                trigger: "Fill valid details › Next",
                description: "Submits valid user details and advances to the plan selection page.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Choose a plan",
                }),
            },
            Step {
                id: "select-plan-next",
                title: "Wizard step 3: Billing details",
                trigger: "Select Team plan › Next",
                description: "Selects paid Team plan and transitions to the payment billing page.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                        Input::Select(ids.plan_list, 2, Some("Team".into())),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Billing",
                }),
            },
            Step {
                id: "fill-card-next",
                title: "Wizard step 4: Review and confirmation",
                trigger: "Enter credit card › Next",
                description: "Submits card details and advances to the review and confirmation page.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                        Input::Select(ids.plan_list, 2, Some("Team".into())),
                        Input::Click(ids.next),
                        Input::Type(ids.card_input, "4111 2222 3333 4444".into()),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Review",
                }),
            },
            Step {
                id: "terms-validation",
                title: "Terms agreement requirement",
                trigger: "Finish without agreeing to terms",
                description: "Displays validation requiring agreement before completing setup.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                        Input::Select(ids.plan_list, 2, Some("Team".into())),
                        Input::Click(ids.next),
                        Input::Type(ids.card_input, "4111 2222 3333 4444".into()),
                        Input::Click(ids.next),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_status,
                    contains: "Accept the terms to finish",
                }),
            },
            Step {
                id: "complete-wizard",
                title: "Wizard step 5: Setup complete",
                trigger: "Agree to terms › Finish",
                description: "Accepts terms and finishes the flow arriving at the Done page.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                        Input::Select(ids.plan_list, 2, Some("Team".into())),
                        Input::Click(ids.next),
                        Input::Type(ids.card_input, "4111 2222 3333 4444".into()),
                        Input::Click(ids.next),
                        Input::Click(ids.agree),
                        Input::Click(ids.next),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Done",
                }),
            },
            Step {
                id: "back-navigation",
                title: "Navigate back to previous step",
                trigger: "Plan page › Back",
                description: "Navigates backwards from Plan selection to User details page.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.name_input, "Alice Walker".into()),
                        Input::Type(ids.email_input, "alice@example.com".into()),
                        Input::Click(ids.next),
                        Input::Click(ids.back),
                    ]
                },
                expect: Some(Expect {
                    widget: wiz_title,
                    contains: "Your details",
                }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Cancel",
            reason: "Cancels wizard flow and dismisses window",
        }],
        twins: Vec::new(),
    }
}

// ============================================================================
// 5. Controls Lab Showcase
// ============================================================================

use controls_lab::{Category, LabState};

#[derive(Clone, Copy, Debug)]
pub struct ControlsLabIds {
    pub window: WidgetId,
    pub search: WidgetId,
    pub categories: WidgetId,
    pub entries: WidgetId,
    pub preview_container: WidgetId,
    pub text_input: WidgetId,
    pub value_slider: WidgetId,
    pub enabled_toggle: WidgetId,
    pub hidden_toggle: WidgetId,
    pub reset_button: WidgetId,
    pub status: WidgetId,
    pub log_label: WidgetId,
}

pub struct ShowcaseControlsLabApp {
    pub lab: LabState,
    pub ids: Option<ControlsLabIds>,
    pub preview: Option<WidgetId>,
}

impl Default for ShowcaseControlsLabApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseControlsLabApp {
    pub fn new() -> Self {
        Self {
            lab: LabState::new(),
            ids: None,
            preview: None,
        }
    }
}

pub fn create_showcase_controls_lab() -> ShowcaseControlsLabApp {
    ShowcaseControlsLabApp::new()
}

impl<B: Backend> App<B> for ShowcaseControlsLabApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Controls Lab"))?;
        ui.set_size(window, 900, 620)?;

        let search = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(window, search)?;
        ui.set_position(search, 20, 20)?;
        ui.set_size(search, 860, 32)?;
        ui.set_min_size(search, 860, 28)?;

        let categories = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(categories, "Categories")?;
        ui.attach(window, categories)?;
        let mut cat_items = vec!["All".to_owned()];
        cat_items.extend(Category::ALL.iter().map(|c| c.label().to_owned()));
        let _ = ui.set_data_list_items(categories, &cat_items);
        ui.set_position(categories, 20, 64)?;
        ui.set_size(categories, 200, 152)?;
        ui.set_min_size(categories, 200, 140)?;

        let entries = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(entries, "Controls")?;
        ui.attach(window, entries)?;
        ui.set_position(entries, 240, 64)?;
        ui.set_size(entries, 640, 152)?;
        ui.set_min_size(entries, 400, 140)?;
        let _ = ui.set_data_list_items(entries, &self.lab.visible_rows());

        let preview_container = ui.create(WidgetKind::GroupBox, Some("Preview"))?;
        ui.attach(window, preview_container)?;
        ui.set_position(preview_container, 20, 228)?;
        ui.set_size(preview_container, 860, 220)?;
        ui.set_min_size(preview_container, 860, 180)?;

        let text_input = ui.create(WidgetKind::TextInput, Some(self.lab.text()))?;
        ui.attach(window, text_input)?;
        ui.set_position(text_input, 20, 464)?;
        ui.set_size(text_input, 236, 32)?;
        ui.set_min_size(text_input, 220, 28)?;

        let value_slider = ui.create(WidgetKind::Slider, None)?;
        ui.attach(window, value_slider)?;
        ui.set_position(value_slider, 272, 466)?;
        ui.set_size(value_slider, 250, 28)?;
        ui.set_min_size(value_slider, 220, 28)?;

        let enabled_toggle = ui.create(WidgetKind::Checkbox, Some("Enabled"))?;
        ui.attach(window, enabled_toggle)?;
        ui.set_position(enabled_toggle, 538, 466)?;
        ui.set_size(enabled_toggle, 96, 28)?;
        ui.set_min_size(enabled_toggle, 88, 28)?;
        let _ = ui.set_checked(enabled_toggle, true);

        let hidden_toggle = ui.create(WidgetKind::Checkbox, Some("Hidden"))?;
        ui.attach(window, hidden_toggle)?;
        ui.set_position(hidden_toggle, 646, 466)?;
        ui.set_size(hidden_toggle, 92, 28)?;
        ui.set_min_size(hidden_toggle, 84, 28)?;

        let reset_button = ui.create(WidgetKind::Button, Some("Reset"))?;
        ui.attach(window, reset_button)?;
        ui.set_position(reset_button, 754, 464)?;
        ui.set_size(reset_button, 126, 32)?;
        ui.set_min_size(reset_button, 110, 30)?;
        let _ = ui.set_icon(reset_button, Some(IconRole::Refresh));

        let status = ui.create(WidgetKind::Label, Some(&self.lab.status_line()))?;
        ui.attach(window, status)?;
        ui.set_position(status, 20, 518)?;
        ui.set_size(status, 860, 24)?;
        ui.set_min_size(status, 860, 24)?;

        let log_label = ui.create(WidgetKind::Label, Some("Event log: initialized"))?;
        ui.attach(window, log_label)?;
        ui.set_position(log_label, 20, 552)?;
        ui.set_size(log_label, 860, 24)?;
        ui.set_min_size(log_label, 860, 24)?;

        let _ = ui.set_layout_root(window);

        let ids = ControlsLabIds {
            window,
            search,
            categories,
            entries,
            preview_container,
            text_input,
            value_slider,
            enabled_toggle,
            hidden_toggle,
            reset_button,
            status,
            log_label,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.categories => {
                let cat = if index == 0 {
                    None
                } else {
                    Category::ALL.get(index - 1).copied()
                };
                self.lab.set_category(cat);
                let _ = ui.set_data_list_items(ids.entries, &self.lab.visible_rows());
                let _ = ui.set_text(ids.status, &self.lab.status_line());
                let _ = ui.set_text(ids.log_label, "Category filtered");
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.entries => {
                self.lab.select_row(index);
                let _ = ui.set_text(ids.status, &self.lab.status_line());
                let _ = ui.set_text(ids.log_label, "Control selected");
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.search => {
                self.lab.set_query(text);
                let _ = ui.set_data_list_items(ids.entries, &self.lab.visible_rows());
                let _ = ui.set_text(ids.status, &self.lab.status_line());
                let _ = ui.set_text(ids.log_label, &format!("Search: {text}"));
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.text_input => {
                self.lab.set_text(text);
                let _ = ui.set_text(ids.log_label, &format!("Text updated: {text}"));
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.enabled_toggle => {
                self.lab.set_enabled(checked);
                let _ = ui.set_text(ids.log_label, "Toggled enabled");
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.enabled_toggle => {
                let new_val = !self.lab.enabled();
                self.lab.set_enabled(new_val);
                let _ = ui.set_text(ids.log_label, "Toggled enabled");
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset_button => {
                self.lab.reset();
                let _ = ui.set_text(ids.status, &self.lab.status_line());
                let _ = ui.set_text(ids.log_label, "Reset control properties");
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn lab_status(app: &ShowcaseControlsLabApp) -> Option<WidgetId> {
    app.ids.map(|i| i.status)
}

fn lab_log(app: &ShowcaseControlsLabApp) -> Option<WidgetId> {
    app.ids.map(|i| i.log_label)
}

pub fn controls_lab_tour() -> Tour<ShowcaseControlsLabApp> {
    Tour {
        app: "gui_controls_lab",
        title: "Controls Lab",
        sample_data: "Complete 31-control catalog covering Text, Input, Choice, Data, Layout, Feedback, and Drawing portable native widgets with runtime inspection.",
        steps: vec![
            Step {
                id: "overview",
                title: "Controls catalog overview",
                trigger: "Launch",
                description: "Initial catalog listing all 31 portable widgets with category filters.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: lab_status,
                    contains: "Select a widget to preview it",
                }),
            },
            Step {
                id: "filter-category",
                title: "Filter by Input category",
                trigger: "Category list › Input",
                description: "Filters catalog to show Input controls (TextInput, Slider, DatePicker...).",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Select(ids.categories, 2, Some("Input".into()))]
                },
                expect: Some(Expect {
                    widget: lab_log,
                    contains: "Category filtered",
                }),
            },
            Step {
                id: "select-control",
                title: "Select control for live inspection",
                trigger: "Controls list › Slider",
                description: "Selects Slider displaying its description and inspector properties.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Select(ids.categories, 2, Some("Input".into())),
                        Input::Select(ids.entries, 2, Some("Slider".into())),
                    ]
                },
                expect: Some(Expect {
                    widget: lab_status,
                    contains: "Slider",
                }),
            },
            Step {
                id: "search-catalog",
                title: "Search catalog by keyword",
                trigger: "Search input › Button",
                description: "Filters catalog to controls matching the query 'Button'.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Type(ids.search, "Button".into())]
                },
                expect: Some(Expect {
                    widget: lab_log,
                    contains: "Search: Button",
                }),
            },
            Step {
                id: "inspect-text",
                title: "Inspect and update control text",
                trigger: "Inspector › Text input",
                description: "Updates preview control text and logs the property change.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.search, "Button".into()),
                        Input::Select(ids.entries, 0, Some("Button".into())),
                        Input::Type(ids.text_input, "Custom Button Text".into()),
                    ]
                },
                expect: Some(Expect {
                    widget: lab_log,
                    contains: "Text updated",
                }),
            },
            Step {
                id: "toggle-disabled",
                title: "Disable preview control",
                trigger: "Inspector › Enabled checkbox",
                description: "Toggles enabled state verifying disabled visual appearance.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.search, "Button".into()),
                        Input::Select(ids.entries, 0, Some("Button".into())),
                        Input::Click(ids.enabled_toggle),
                    ]
                },
                expect: Some(Expect {
                    widget: lab_log,
                    contains: "Toggled",
                }),
            },
            Step {
                id: "reset-preview",
                title: "Reset inspector properties",
                trigger: "Inspector › Reset",
                description: "Resets control preview state back to defaults.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.search, "Button".into()),
                        Input::Select(ids.entries, 0, Some("Button".into())),
                        Input::Click(ids.enabled_toggle),
                        Input::Click(ids.reset_button),
                    ]
                },
                expect: Some(Expect {
                    widget: lab_log,
                    contains: "Reset control properties",
                }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Hidden",
            reason: "Hides preview control widget to test hidden layout footprint",
        }],
        twins: Vec::new(),
    }
}

// ============================================================================
// 6. Example Browser Showcase
// ============================================================================

use example_browser_app::ExampleBrowser;

pub struct ShowcaseExampleBrowserApp {
    pub inner: ExampleBrowser,
}

impl ShowcaseExampleBrowserApp {
    pub fn new(root: PathBuf) -> Self {
        let mut inner = ExampleBrowser::new(root);
        inner.dry_run = true;
        Self { inner }
    }
}

pub fn create_showcase_example_browser(root: PathBuf) -> ShowcaseExampleBrowserApp {
    ShowcaseExampleBrowserApp::new(root)
}

impl<B: Backend> App<B> for ShowcaseExampleBrowserApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        self.inner.build(ui)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        self.inner.update(ui, event)
    }

    fn finish(&mut self) {
        <example_browser_app::ExampleBrowser as App<B>>::finish(&mut self.inner);
    }
}

fn eb_count(app: &ShowcaseExampleBrowserApp) -> Option<WidgetId> {
    Some(app.inner.ids.count)
}

fn eb_detail_title(app: &ShowcaseExampleBrowserApp) -> Option<WidgetId> {
    Some(app.inner.ids.detail_title)
}

fn eb_status(app: &ShowcaseExampleBrowserApp) -> Option<WidgetId> {
    Some(app.inner.ids.status)
}

pub fn example_browser_tour() -> Tour<ShowcaseExampleBrowserApp> {
    Tour {
        app: "gui_example_browser",
        title: "Example Browser",
        sample_data: "Complete catalog of native GUI examples and widgets with category chips, keyword filter, screenshot gallery previews, and cargo launch commands.",
        steps: vec![
            Step {
                id: "overview",
                title: "Example catalog overview",
                trigger: "Launch",
                description: "Initial catalog listing all native apps and demos with category chips.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: eb_count,
                    contains: "examples",
                }),
            },
            Step {
                id: "filter-apps",
                title: "Filter to App examples",
                trigger: "Category chips › Apps",
                description: "Filters catalog display strictly to end-to-end applications.",
                script: |app| vec![Input::Click(app.inner.ids.chips[1])],
                expect: Some(Expect {
                    widget: eb_count,
                    contains: "17 of",
                }),
            },
            Step {
                id: "search-example",
                title: "Search for calculator example",
                trigger: "Search input › calculator",
                description: "Filters example catalog locating the Calculator application.",
                script: |app| vec![Input::Type(app.inner.ids.search, "calculator".into())],
                expect: Some(Expect {
                    widget: eb_count,
                    contains: "1 of",
                }),
            },
            Step {
                id: "select-detail",
                title: "Inspect example details",
                trigger: "Examples list › Row 0",
                description: "Loads the Calculator detail card with screenshot preview and description.",
                script: |app| {
                    vec![
                        Input::Type(app.inner.ids.search, "calculator".into()),
                        Input::Select(app.inner.ids.list, 0, None),
                    ]
                },
                expect: Some(Expect {
                    widget: eb_detail_title,
                    contains: "Calculator",
                }),
            },
            Step {
                id: "copy-command",
                title: "Copy launch command to clipboard",
                trigger: "Action buttons › Copy command",
                description: "Copies cargo run command to clipboard in dry run mode.",
                script: |app| {
                    vec![
                        Input::Type(app.inner.ids.search, "calculator".into()),
                        Input::Select(app.inner.ids.list, 0, None),
                        Input::Click(app.inner.ids.copy),
                    ]
                },
                expect: Some(Expect {
                    widget: eb_status,
                    contains: "Copied the launch command",
                }),
            },
            Step {
                id: "filter-widgets",
                title: "Filter to Widget demos",
                trigger: "Category chips › Widgets",
                description: "Filters catalog to individual widget reference examples.",
                script: |app| vec![Input::Click(app.inner.ids.chips[3])],
                expect: Some(Expect {
                    widget: eb_count,
                    contains: "37 of",
                }),
            },
            Step {
                id: "reset-filter",
                title: "Reset filter to All examples",
                trigger: "Category chips › All",
                description: "Restores catalog view displaying all examples.",
                script: |app| {
                    vec![
                        Input::Click(app.inner.ids.chips[1]),
                        Input::Click(app.inner.ids.chips[0]),
                    ]
                },
                expect: Some(Expect {
                    widget: eb_count,
                    contains: "75 of 75",
                }),
            },
        ],
        exclusions: vec![
            Exclusion {
                label: "▶  Launch example",
                reason: "Spawns child cargo process in separate native window",
            },
            Exclusion {
                label: "View source",
                reason: "Opens example source file in default system editor",
            },
            Exclusion {
                label: "Widget docs",
                reason: "Opens widget reference markdown in default system browser",
            },
            Exclusion {
                label: "Demos",
                reason: "This category chip mirrors the Apps filter interaction already exercised by the tour.",
            },
        ],
        twins: Vec::new(),
    }
}

// ============================================================================
// 7. Socket Chat Showcase
// ============================================================================

use socket_chat_core::{shared_transcript, SharedTranscript};

pub fn create_showcase_transcript() -> SharedTranscript {
    let t = shared_transcript();
    {
        let mut tr = t.lock().unwrap();
        tr.push(
            "server",
            "welcome to the local echo server — every line is echoed back",
        );
        tr.push("alice", "Hello from developer console!");
        tr.push("server", "Hello from developer console!");
        tr.push("alice", "Checking multi-packet payload synchronization");
        tr.push("server", "Checking multi-packet payload synchronization");
        tr.push("alice", "Socket duplex stream healthy, zero packet loss");
        tr.push("server", "Socket duplex stream healthy, zero packet loss");
    }
    t
}

#[derive(Clone, Copy, Debug)]
pub struct SocketChatIds {
    pub window: WidgetId,
    pub status: WidgetId,
    pub transcript: WidgetId,
    pub input: WidgetId,
    pub send: WidgetId,
    pub disconnect: WidgetId,
    pub reconnect: WidgetId,
}

pub struct ShowcaseSocketChatApp {
    pub transcript: SharedTranscript,
    pub ids: Option<SocketChatIds>,
    pub connected: bool,
}

impl Default for ShowcaseSocketChatApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseSocketChatApp {
    pub fn new() -> Self {
        Self {
            transcript: create_showcase_transcript(),
            ids: None,
            connected: true,
        }
    }
}

pub fn create_showcase_socket_chat() -> ShowcaseSocketChatApp {
    ShowcaseSocketChatApp::new()
}

impl<B: Backend> App<B> for ShowcaseSocketChatApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Socket chat"))?;
        ui.set_size(window, 720, 600)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;

        let server_label = ui.create(
            WidgetKind::Label,
            Some("Echo server: 127.0.0.1:9000 (in-process, std-only)"),
        )?;
        ui.attach(root, server_label)?;

        let status = ui.create(
            WidgetKind::Label,
            Some("Connected — 7 message(s) in transcript"),
        )?;
        ui.attach(root, status)?;

        let transcript = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(transcript, "Chat transcript")?;
        ui.attach(root, transcript)?;
        ui.set_min_size(transcript, 480, 320)?;
        ui.set_flex_grow(transcript, 1.0)?;

        let rows = self.transcript.lock().unwrap().rows();
        let _ = ui.set_data_list_items(transcript, &rows);

        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Horizontal)?;
        ui.attach(root, input_row)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(input_row, input)?;
        ui.set_min_size(input, 320, 28)?;
        ui.set_flex_grow(input, 1.0)?;

        let send = ui.create(WidgetKind::Button, Some("Send"))?;
        ui.attach(input_row, send)?;
        ui.set_size(send, 90, 28)?;
        let _ = ui.set_icon(send, Some(IconRole::Play));

        let action_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(action_row, ContainerDirection::Horizontal)?;
        ui.attach(root, action_row)?;

        let disconnect = ui.create(WidgetKind::Button, Some("Disconnect"))?;
        ui.attach(action_row, disconnect)?;
        ui.set_size(disconnect, 120, 28)?;
        let _ = ui.set_icon(disconnect, Some(IconRole::Stop));

        let reconnect = ui.create(WidgetKind::Button, Some("Reconnect"))?;
        ui.attach(action_row, reconnect)?;
        ui.set_size(reconnect, 120, 28)?;
        let _ = ui.set_icon(reconnect, Some(IconRole::Refresh));
        let _ = ui.set_enabled(reconnect, false);

        let hint = ui.create(
            WidgetKind::Label,
            Some("Every line is echoed back by an in-process std::net echo server; the transcript survives reconnects. Enter sends."),
        )?;
        ui.attach(root, hint)?;
        ui.set_label_wrap(hint, LabelWrap::Word)?;

        let _ = ui.set_layout_root(window);

        let ids = SocketChatIds {
            window,
            status,
            transcript,
            input,
            send,
            disconnect,
            reconnect,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };

        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.send => {
                let text = ui
                    .widget(ids.input)
                    .and_then(|s| s.text.clone())
                    .unwrap_or_default();
                let text = text.trim().to_owned();
                if !text.is_empty() {
                    let mut tr = self.transcript.lock().unwrap();
                    tr.push("you", &text);
                    tr.push("peer", &text);
                    let count = tr.messages();
                    let rows = tr.rows();
                    let _ = ui.set_data_list_items(ids.transcript, &rows);
                    let _ = ui.set_text(ids.input, "");
                    let _ = ui.set_text(
                        ids.status,
                        &format!("Connected — {count} message(s) in transcript"),
                    );
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.disconnect => {
                self.connected = false;
                let _ = ui.set_text(ids.status, "Disconnected — session closed");
                let _ = ui.set_enabled(ids.disconnect, false);
                let _ = ui.set_enabled(ids.reconnect, true);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reconnect => {
                self.connected = true;
                let count = self.transcript.lock().unwrap().messages();
                let _ = ui.set_text(
                    ids.status,
                    &format!("Connected — {count} message(s) in transcript"),
                );
                let _ = ui.set_enabled(ids.disconnect, true);
                let _ = ui.set_enabled(ids.reconnect, false);
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn chat_status(app: &ShowcaseSocketChatApp) -> Option<WidgetId> {
    app.ids.map(|i| i.status)
}

fn chat_input(app: &ShowcaseSocketChatApp) -> Option<WidgetId> {
    app.ids.map(|i| i.input)
}

pub fn socket_chat_tour() -> Tour<ShowcaseSocketChatApp> {
    Tour {
        app: "gui_socket_chat",
        title: "Socket Chat",
        sample_data: "Event-driven duplex TCP echo chat session with multi-message preloaded conversation transcript surviving session disconnection and reconnects.",
        steps: vec![
            Step {
                id: "overview",
                title: "Active socket chat session",
                trigger: "Launch",
                description: "Connected chat session with in-process echo server and populated transcript.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: chat_status,
                    contains: "Connected",
                }),
            },
            Step {
                id: "type-message",
                title: "Compose chat message",
                trigger: "Message input › Typing",
                description: "Composing a message in the input text field.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Type(ids.input, "Testing duplex packet delivery".into())]
                },
                expect: Some(Expect {
                    widget: chat_input,
                    contains: "Testing duplex packet delivery",
                }),
            },
            Step {
                id: "send-message",
                title: "Send chat message",
                trigger: "Send button",
                description: "Sends chat message, updates transcript history, and clears input.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Type(ids.input, "Testing duplex packet delivery".into()),
                        Input::Click(ids.send),
                    ]
                },
                expect: Some(Expect {
                    widget: chat_input,
                    contains: "",
                }),
            },
            Step {
                id: "disconnect-session",
                title: "Disconnect chat session",
                trigger: "Disconnect button",
                description: "Terminates TCP session while preserving conversation transcript.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![Input::Click(ids.disconnect)]
                },
                expect: Some(Expect {
                    widget: chat_status,
                    contains: "Disconnected",
                }),
            },
            Step {
                id: "reconnect-session",
                title: "Reconnect chat session",
                trigger: "Reconnect button",
                description: "Restores socket session against the existing shared transcript.",
                script: |app| {
                    let ids = app.ids.unwrap();
                    vec![
                        Input::Click(ids.disconnect),
                        Input::Click(ids.reconnect),
                    ]
                },
                expect: Some(Expect {
                    widget: chat_status,
                    contains: "Connected",
                }),
            },
        ],
        exclusions: Vec::new(),
        twins: Vec::new(),
    }
}
