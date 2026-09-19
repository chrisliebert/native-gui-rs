//! Headless walkthrough for the showcase core (default features, CI-runnable).
//!
//! Drives `examples/common/showcase/` through the shell, page, dialog, log,
//! persistence, and determinism-contract scenarios that `gui_showcase` serves
//! interactively: the native entry point runs the same `build` / `handle`
//! functions over this exact tree.

#[path = "common/showcase/mod.rs"]
mod showcase;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{FontDescriptor, FontEffects, MenuId, Rgba, Ui, UiEvent, WidgetId};

use showcase::log::LOG_CAPACITY;
use showcase::{
    LoadOutcome, PageId, ShellFlow, ShowcaseConfig, ShowcasePrefs, ShowcaseState, ThemeChoice,
};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

/// Reads back a widget's text from the shared tree.
fn widget_text(ui: &Ui<MockBackend>, id: WidgetId) -> Option<String> {
    ui.widget(id).and_then(|spec| spec.text.clone())
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    // 1. Page registry and the environment contract.
    harness.check(PageId::ALL.len() == 13, "thirteen pages are registered");
    for page in PageId::ALL {
        harness.check(
            PageId::from_slug(page.slug()) == Some(page) && !page.label().is_empty(),
            &format!("slug round-trips for {}", page.label()),
        );
    }
    let config = ShowcaseConfig::from_sources(
        Some("controls"),
        Some("dark"),
        Some("1500"),
        Some("controls"),
        Some("0"),
    );
    harness.check(
        config.page == Some(PageId::Controls)
            && config.theme == Some(ThemeChoice::Dark)
            && config.autoclose_ms == Some(1500)
            && config.self_demo.as_deref() == Some("controls"),
        "environment contract parses page/theme/autoclose/self-demo",
    );
    let bad = ShowcaseConfig::from_sources(Some("nope"), Some("neon"), Some("soon"), None, None);
    harness.check(
        bad.page.is_none() && bad.theme.is_none() && bad.autoclose_ms.is_none(),
        "unknown or malformed values are ignored, never fatal",
    );

    // 2. State seeding and summary lines.
    let mut state = ShowcaseState::new(config);
    harness.check(
        state.slider == 80 && state.spin == 80 && !state.checked,
        "self-demo seed applies deterministic control values",
    );
    harness.check(
        state.status_line().contains("page: Controls")
            && state.status_line().contains("backend: mock"),
        "status line reports the page and the mock backend",
    );

    // 3. Preferences round trip.
    let prefs_dir =
        std::env::temp_dir().join(format!("showcase-walkthrough-{}", std::process::id()));
    let prefs_path = prefs_dir.join("showcase.json");
    state.page = PageId::Dialogs;
    state.log_visible = false;
    state.density_compact = true;
    harness.check(
        state.prefs().save_to(&prefs_path).is_ok(),
        "preferences save atomically",
    );
    let loaded = ShowcasePrefs::load_from(&prefs_path).expect("load");
    harness.check(
        loaded == LoadOutcome::Loaded(state.prefs()),
        "preferences round trip preserves page/theme/density/log",
    );
    let _ = std::fs::remove_dir_all(&prefs_dir);

    // 4. Build the composed shell on the Mock backend.
    let mut ui = Ui::new(MockBackend::default());
    let shell = match showcase::build(&mut ui, &mut state) {
        Ok(shell) => {
            harness.check(true, "shell builds on the mock backend");
            shell
        }
        Err(error) => {
            harness.check(
                false,
                &format!("shell builds on the mock backend ({error})"),
            );
            report(harness);
            return;
        }
    };
    harness.check(
        ui.backend().shown.contains(&shell.ids.window),
        "window is shown",
    );
    harness.check(ui.widget_count() > 40, "composed tree carries all pages");
    harness.check(
        ui.widget(shell.ids.pages.dialogs.open_chooser).is_some()
            && ui.widget(shell.ids.pages.controls.slider).is_some(),
        "controls and dialogs page widgets exist",
    );
    let color_dialog = shell
        .ids
        .pages
        .dialogs
        .color_dialog
        .expect("mock creates the colour dialog");
    let font_dialog = shell
        .ids
        .pages
        .dialogs
        .font_dialog
        .expect("mock creates the font dialog");
    harness.check(true, "mock lanes create the colour and font dialogs");

    // 5. Navigation via a backend-queued event (queue -> poll -> handle).
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: shell.ids.nav,
        selected: Some("Controls".to_owned()),
        index: Some(1),
    });
    let event = ui
        .poll_event()
        .expect("poll succeeds")
        .expect("queued event");
    let flow = showcase::handle(&mut ui, &shell, &mut state, event).expect("handle");
    harness.check(
        flow == ShellFlow::Continue && state.page == PageId::Controls,
        "nav selection switches the page",
    );

    // 6. Menu routing through the Routes table.
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::MenuItemSelected {
            menu_id: MenuId(0),
            item_id: shell.ids.menus.next,
        },
    )
    .expect("handle");
    harness.check(state.page == PageId::Data, "View > Next page routes");
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::MenuItemSelected {
            menu_id: MenuId(0),
            item_id: shell.ids.menus.go[0],
        },
    )
    .expect("handle");
    harness.check(
        state.page == PageId::Overview,
        "Go > Overview selects the page",
    );

    // 7. Toolbar navigation, density radios, and the follow-events pause.
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ToolActivated {
            widget_id: shell.ids.toolbar,
            tool_id: shell.ids.tools.forward,
        },
    )
    .expect("handle");
    harness.check(
        state.page == PageId::Controls,
        "forward tool advances the page",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ToolToggled {
            widget_id: shell.ids.toolbar,
            tool_id: shell.ids.tools.compact,
            checked: true,
        },
    )
    .expect("handle");
    harness.check(state.density_compact, "compact density records the state");
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ToolToggled {
            widget_id: shell.ids.toolbar,
            tool_id: shell.ids.tools.follow,
            checked: false,
        },
    )
    .expect("handle");
    let before_pause = state.log.total();
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.controls.counter_button,
        },
    )
    .expect("handle");
    harness.check(
        state.log.total() == before_pause,
        "follow-events off pauses the log",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ToolToggled {
            widget_id: shell.ids.toolbar,
            tool_id: shell.ids.tools.follow,
            checked: true,
        },
    )
    .expect("handle");
    harness.check(!state.log.is_paused(), "follow-events on resumes the log");

    // 8. Controls page flow.
    let counter_base = state.counter;
    for _ in 0..2 {
        let _ = showcase::handle(
            &mut ui,
            &shell,
            &mut state,
            UiEvent::Clicked {
                widget_id: shell.ids.pages.controls.counter_button,
            },
        )
        .expect("handle");
    }
    harness.check(
        state.counter == counter_base + 2
            && widget_text(&ui, shell.ids.pages.controls.counter_button)
                .is_some_and(|text| text.contains(&format!("Clicked {} times", counter_base + 2))),
        "counter clicks update state and the button label",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Toggled {
            widget_id: shell.ids.pages.controls.checkbox,
            checked: true,
        },
    )
    .expect("handle");
    harness.check(state.checked, "checkbox toggle reaches the state");
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Toggled {
            widget_id: shell.ids.pages.controls.radio_b,
            checked: true,
        },
    )
    .expect("handle");
    let radio_b_state = state.radio_b;
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Toggled {
            widget_id: shell.ids.pages.controls.radio_a,
            checked: true,
        },
    )
    .expect("handle");
    harness.check(
        radio_b_state && !state.radio_b,
        "radio group tracks the selected option",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.controls.combo,
            selected: Some("Option C".to_owned()),
            index: Some(2),
        },
    )
    .expect("handle");
    harness.check(
        state.combo_index == 2
            && widget_text(&ui, shell.ids.pages.controls.summary)
                .is_some_and(|text| text.contains("Option C")),
        "combo selection updates the summary label",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ValueChanged {
            widget_id: shell.ids.pages.controls.slider,
            value: 95,
        },
    )
    .expect("handle");
    harness.check(
        state.slider == 95
            && state.spin == 95
            && widget_text(&ui, shell.ids.pages.controls.values)
                .is_some_and(|text| text.contains("slider: 95")),
        "slider drives the shared value and the progress bar",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ValueChanged {
            widget_id: shell.ids.pages.controls.spin,
            value: 15,
        },
    )
    .expect("handle");
    harness.check(
        state.slider == 15 && state.spin == 15,
        "spin box mirrors the slider",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::DateChanged {
            widget_id: shell.ids.pages.controls.date,
            iso_date: "2026-12-24".to_owned(),
        },
    )
    .expect("handle");
    harness.check(
        state.date_iso == "2026-12-24"
            && widget_text(&ui, shell.ids.pages.controls.values)
                .is_some_and(|text| text.contains("2026-12-24")),
        "date picker updates the value summary",
    );

    // 9. Dialogs page flow.
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.dialogs.open_chooser,
            selected: Some("/tmp/showcase-demo.txt".to_owned()),
            index: None,
        },
    )
    .expect("handle");
    harness.check(
        state.last_selection.as_deref() == Some("/tmp/showcase-demo.txt")
            && widget_text(&ui, shell.ids.pages.dialogs.open_label)
                .is_some_and(|text| text.contains("Selected:")),
        "file chooser selection reaches the state and the label",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.dialogs.folder_chooser,
            selected: None,
            index: None,
        },
    )
    .expect("handle");
    harness.check(
        widget_text(&ui, shell.ids.pages.dialogs.folder_label).as_deref()
            == Some("Folder cancelled"),
        "folder chooser cancel is reported",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.dialogs.alert_level,
            selected: Some("Error".to_owned()),
            index: Some(2),
        },
    )
    .expect("handle");
    harness.check(
        state.alert_level == 2,
        "alert severity follows the combo box",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ColorChanged {
            widget_id: color_dialog,
            color: Rgba::rgb(0x01, 0x02, 0x03),
        },
    )
    .expect("handle");
    harness.check(
        state.color == Rgba::rgb(0x01, 0x02, 0x03)
            && widget_text(&ui, shell.ids.pages.dialogs.color_label)
                .is_some_and(|text| text.contains("#010203")),
        "colour preview updates the swatch label",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::ColorSelected {
            widget_id: color_dialog,
            color: None,
        },
    )
    .expect("handle");
    harness.check(
        state.last_event.contains("cancelled"),
        "colour cancel is reported",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::FontSelected {
            widget_id: font_dialog,
            selection: Some((
                FontDescriptor {
                    family: "Ahem".to_owned(),
                    size_pt: 18.0,
                    weight: Default::default(),
                    italic: false,
                },
                FontEffects::default(),
            )),
        },
    )
    .expect("handle");
    harness.check(
        state.font.family == "Ahem"
            && widget_text(&ui, shell.ids.pages.dialogs.font_label)
                .is_some_and(|text| text.contains("Ahem")),
        "font selection updates the font label",
    );

    // 10. Wave-2 pages: data, layout, canvas, async.
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::TextChanged {
            widget_id: shell.ids.pages.data.filter,
            text: "doc".to_owned(),
        },
    )
    .expect("handle");
    harness.check(
        ui.widget(shell.ids.pages.data.entries)
            .is_some_and(|spec| spec.data_list_items.len() == 2),
        "data filter narrows the list to the two doc rows",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.data.entries,
            selected: Some("Design doc · chris · doc".to_owned()),
            index: Some(0),
        },
    )
    .expect("handle");
    harness.check(
        state.data_note.contains("selected: Design doc"),
        "list selection is reported on the Data page",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::GridCellEditingFinished {
            widget_id: shell.ids.pages.data.grid,
            row: 0,
            col: 1,
            new_value: "Design doc v2".to_owned(),
        },
    )
    .expect("handle");
    harness.check(
        state.grid_edits == 1 && state.data_note.contains("Design doc v2"),
        "grid edits are counted and reported",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.data.copy_button,
        },
    )
    .expect("handle");
    let copy_note = state.data_note.clone();
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::TextChanged {
            widget_id: shell.ids.pages.data.filter,
            text: String::new(),
        },
    )
    .expect("handle");
    let full_rows = ui
        .widget(shell.ids.pages.data.entries)
        .map(|spec| spec.data_list_items.len())
        .unwrap_or(0);
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.data.paste_button,
        },
    )
    .expect("handle");
    harness.check(
        copy_note.contains("copied 2 rows") && full_rows == 6 && state.data_note.contains("pasted"),
        "copy/paste round-trips the filtered rows through the clipboard",
    );

    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.layout.toggle_button,
        },
    )
    .expect("handle");
    harness.check(
        !state.split_horizontal
            && widget_text(&ui, shell.ids.pages.layout.split_status).as_deref()
                == Some("split: vertical"),
        "split direction toggles and is reported",
    );

    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.canvas.blue_button,
        },
    )
    .expect("handle");
    harness.check(
        state.pen_color == Rgba::rgb(0x25, 0x63, 0xeb),
        "palette buttons switch the pen colour",
    );
    for event in [
        UiEvent::PointerDown {
            widget_id: shell.ids.pages.canvas.canvas,
            x: 20.0,
            y: 20.0,
            button: 1,
        },
        UiEvent::PointerMove {
            widget_id: shell.ids.pages.canvas.canvas,
            x: 120.0,
            y: 80.0,
        },
        UiEvent::PointerUp {
            widget_id: shell.ids.pages.canvas.canvas,
            x: 200.0,
            y: 80.0,
            button: 1,
        },
    ] {
        let _ = showcase::handle(&mut ui, &shell, &mut state, event).expect("handle");
    }
    let inked = state.sketch.inked_pixels();
    harness.check(
        inked > 0 && state.canvas_summary().contains("undo: yes"),
        "pointer strokes ink the retained surface",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.canvas.undo_button,
        },
    )
    .expect("handle");
    let after_first_undo = state.sketch.inked_pixels();
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.canvas.undo_button,
        },
    )
    .expect("handle");
    harness.check(
        after_first_undo < inked && state.sketch.inked_pixels() == 0,
        "undo steps back through the stroke frames",
    );
    for _ in 0..2 {
        let _ = showcase::handle(
            &mut ui,
            &shell,
            &mut state,
            UiEvent::Clicked {
                widget_id: shell.ids.pages.canvas.redo_button,
            },
        )
        .expect("handle");
    }
    harness.check(
        state.sketch.inked_pixels() == inked,
        "redo re-applies both frames",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.canvas.clear_button,
        },
    )
    .expect("handle");
    harness.check(
        state.sketch.inked_pixels() == 0,
        "clear empties the surface",
    );

    let proxy = ui.task_proxy();
    let token = proxy.start_task();
    let targets = showcase::background_jobs::JobTargets {
        status: shell.ids.pages.async_page.status,
        progress: shell.ids.pages.async_page.progress,
    };
    showcase::background_jobs::run_job(
        &proxy,
        &token,
        targets,
        &showcase::background_jobs::JobSpec::new("Walkthrough job", 3, 0),
    );
    let drain_report = ui.drain_task_commands();
    harness.check(
        drain_report.total() >= 2,
        "worker commands drain into the page widgets",
    );
    harness.check(
        widget_text(&ui, shell.ids.pages.async_page.status)
            .as_deref()
            .is_some_and(|text| text.ends_with("done")),
        "deterministic job reports done",
    );
    harness.check(
        ui.widget(shell.ids.pages.async_page.progress)
            .and_then(|spec| spec.value)
            == Some(100),
        "job progress reaches the bar",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.async_page.start_button,
        },
    )
    .expect("handle");
    harness.check(state.jobs.active, "start button launches the worker");
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.async_page.cancel_button,
        },
    )
    .expect("handle");
    let mut finished = false;
    for _ in 0..500 {
        while let Ok(Some(event)) = ui.poll_event() {
            let _ = showcase::handle(&mut ui, &shell, &mut state, event).expect("handle");
        }
        let _ = ui.drain_task_commands();
        if !state.jobs.active {
            finished = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    harness.check(finished, "threaded job finishes after cancel");
    harness.check(
        state.jobs.log.iter().any(|line| line.contains("cancelled")),
        "cancel is recorded in the job log",
    );

    // 12. Wave-3 pages: input, look, a11y, declarative, GPU, evidence.
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::FocusChanged {
            widget_id: shell.ids.pages.input.email,
            focused: true,
        },
    )
    .expect("handle");
    harness.check(
        state.input_focus.contains("gained")
            && widget_text(&ui, shell.ids.pages.input.focus_label)
                .is_some_and(|text| text.contains("gained")),
        "focus changes are reported on the Input page",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::CompositionChanged {
            widget_id: shell.ids.pages.input.email,
            text: Some("ni hao".to_owned()),
        },
    )
    .expect("handle");
    harness.check(
        state.input_preedit.contains("ni hao"),
        "IME preedit is reported",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::CompositionChanged {
            widget_id: shell.ids.pages.input.email,
            text: None,
        },
    )
    .expect("handle");
    harness.check(
        state.input_preedit.contains("cleared"),
        "IME composition clear is reported",
    );

    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.look.dark_button,
        },
    )
    .expect("handle");
    harness.check(
        state.theme == ThemeChoice::Dark && state.look_note.contains("dark"),
        "dark theme request records the lane's answer",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.look.amber_button,
        },
    )
    .expect("handle");
    harness.check(
        state.look_note == "swatch: amber",
        "background swatches update the sample",
    );

    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::SelectionChanged {
            widget_id: shell.ids.pages.a11y.locales,
            selected: Some("Arabic (ar, RTL)".to_owned()),
            index: Some(2),
        },
    )
    .expect("handle");
    harness.check(
        state.locale_index == 2
            && widget_text(&ui, shell.ids.pages.a11y.samples[3])
                .is_some_and(|text| text.contains("RTL: yes")),
        "locale switch flips the RTL answer",
    );
    harness.check(
        widget_text(&ui, shell.ids.pages.gpu.handle)
            .is_some_and(|text| text.starts_with("handle:")),
        "GPU page reports the native handle answer at build time",
    );

    for _ in 0..2 {
        let _ = showcase::handle(
            &mut ui,
            &shell,
            &mut state,
            UiEvent::Clicked {
                widget_id: shell.ids.pages.declarative.plus_button,
            },
        )
        .expect("handle");
    }
    harness.check(
        state.signal.get() == 2
            && widget_text(&ui, shell.ids.pages.declarative.value_label)
                .is_some_and(|text| text.contains("signal value: 2")),
        "Signal updates drive the declarative label",
    );
    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.declarative.reset_button,
        },
    )
    .expect("handle");
    harness.check(state.signal.get() == 0, "reset restores the signal");

    let _ = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::Clicked {
            widget_id: shell.ids.pages.gpu.draw_button,
        },
    )
    .expect("handle");
    harness.check(
        state.gpu_note.contains("draw_demo_cube:")
            && widget_text(&ui, shell.ids.pages.gpu.status).as_deref()
                == Some(state.gpu_note.as_str()),
        "draw_demo_cube reports the lane's real capability",
    );
    harness.check(
        ui.widget(shell.ids.pages.evidence.container).is_some(),
        "evidence page is part of the tree",
    );

    // 13. Event log stays bounded under sustained traffic.
    for _ in 0..(LOG_CAPACITY + 10) {
        let _ = showcase::handle(
            &mut ui,
            &shell,
            &mut state,
            UiEvent::Clicked {
                widget_id: shell.ids.pages.overview.ping_button,
            },
        )
        .expect("handle");
    }
    harness.check(
        state.log.len() == LOG_CAPACITY,
        "event log keeps the newest 200 entries",
    );
    harness.check(
        state.log.rows().len() <= showcase::log::LOG_ROWS,
        "log rows handed to the list stay bounded",
    );

    // 14. Exit paths.
    let quit = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::MenuItemSelected {
            menu_id: MenuId(0),
            item_id: shell.ids.menus.quit,
        },
    )
    .expect("handle");
    harness.check(quit == ShellFlow::Exit, "File > Quit exits the loop");
    let closed = showcase::handle(
        &mut ui,
        &shell,
        &mut state,
        UiEvent::WindowClosed {
            widget_id: shell.ids.window,
        },
    )
    .expect("handle");
    harness.check(closed == ShellFlow::Exit, "window close exits the loop");

    // 15. Saved preferences reflect the final state.
    harness.check(
        state.prefs().page == state.page.slug(),
        "preferences snapshot the current page",
    );

    report(harness);
}

fn report(harness: Harness) {
    if harness.failures == 0 {
        println!(
            "mock_showcase PASS — {} scenarios, thirteen pages",
            harness.scenarios
        );
    } else {
        eprintln!(
            "mock_showcase FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
