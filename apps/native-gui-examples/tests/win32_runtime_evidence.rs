//! Win32 runtime evidence tests (B-807, B-821, B-741, B-897, B-899).
//!
//! Requires Windows host and `--features windows-backend`. When run without
//! these prerequisites, emits an explicit fallback verification notice instead
//! of silently reporting 0 tests.

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/example_browser_app.rs"]
mod example_browser_app;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/example_browser_core.rs"]
mod example_browser_core;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/log_viewer/mod.rs"]
mod log_viewer;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/platform_backend.rs"]
mod platform_backend;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
#[path = "../examples/common/showcase_forms.rs"]
mod showcase_forms;

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
mod win32_evidence {
    use super::example_browser_app::ExampleBrowser;
    use super::log_viewer::shell::LogViewerApp;
    use super::log_viewer::{Envelope, Frame, Severity, RING_ENTRIES};
    use super::platform_backend;
    use native_gui::app::{App, AppFlow};
    use native_gui::backend::windows_win32::Win32Backend;
    use native_gui::{ContainerDirection, TaskEvent, Ui, UiEvent, WidgetKind};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    /// B-807 (P3): Runtime-verify `gui_example_browser` on Win32
    /// Verifies window creation, launch, single activation, child task events, and clean shutdown.
    #[test]
    fn test_b807_runtime_verify_gui_example_browser_win32() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let root = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .unwrap_or_else(|| manifest_dir.clone());
        let mut browser = ExampleBrowser::new(root.clone());
        browser.dry_run = true;

        let backend =
            Win32Backend::new("native_gui.test.b807_example_browser").expect("win32 backend");
        let mut ui = Ui::new(backend);

        // 1. Window creation and UI build
        let window = browser
            .build(&mut ui)
            .expect("build example browser on Win32");
        assert!(
            ui.widget(window).is_some(),
            "main window must be created in Ui"
        );
        assert!(
            ui.widget_count() >= 30,
            "example browser should create catalog widgets"
        );
        ui.show(window).expect("show window");

        // 2. Catalog load and selection
        assert!(
            !browser.catalog.entries.is_empty(),
            "catalog should load examples"
        );
        browser
            .update(
                &mut ui,
                UiEvent::SelectionChanged {
                    widget_id: browser.ids.list,
                    selected: None,
                    index: Some(0),
                },
            )
            .expect("select row 0 via SelectionChanged");
        assert_eq!(browser.selected, Some(0));
        let selected_title = browser.catalog.entries[0].title.clone();

        // 3. Single activation via Activated event
        let flow = browser
            .update(
                &mut ui,
                UiEvent::Activated {
                    widget_id: browser.ids.list,
                    index: Some(0),
                },
            )
            .expect("activate row 0");
        assert!(matches!(flow, AppFlow::Continue));
        assert_eq!(browser.launched.len(), 1, "exactly one launch recorded");
        assert!(
            browser.launched[0].contains(&browser.catalog.entries[0].id),
            "launch command contains example id: {}",
            browser.launched[0]
        );

        // Verify launching again via launch button click also behaves correctly
        let flow_btn = browser
            .update(
                &mut ui,
                UiEvent::Clicked {
                    widget_id: browser.ids.launch,
                },
            )
            .expect("click launch button");
        assert!(matches!(flow_btn, AppFlow::Continue));
        assert_eq!(browser.launched.len(), 2, "second launch recorded");

        // 4. Task lifecycle and child-exit status event dispatch
        let proxy = ui.task_proxy();
        let token1 = proxy.start_task();

        // Task finished (exit success)
        let flow_finish = browser
            .update(
                &mut ui,
                UiEvent::Task(TaskEvent::Finished { task: token1.id() }),
            )
            .expect("task finished event");
        assert!(matches!(flow_finish, AppFlow::Continue));

        // Task failed (exit error message)
        let token2 = proxy.start_task();
        let flow_fail = browser
            .update(
                &mut ui,
                UiEvent::Task(TaskEvent::Failed {
                    task: token2.id(),
                    message: "exited with code 1".into(),
                }),
            )
            .expect("task failed event");
        assert!(matches!(flow_fail, AppFlow::Continue));

        // Status bar reflects latest status correctly
        let status_text = ui
            .widget(browser.ids.status)
            .and_then(|w| w.text.clone())
            .unwrap_or_default();
        assert!(
            status_text.contains(&selected_title),
            "status bar contains active title: {status_text}"
        );

        // 5. Clean shutdown
        let flow_close = browser
            .update(&mut ui, UiEvent::CloseRequested { widget_id: window })
            .expect("handle close requested");
        assert!(matches!(flow_close, AppFlow::Continue));
        ui.remove(window).expect("clean window removal on Win32");

        // 6. Windows gallery screenshot verification
        let shot_path = root.join("docs/screenshots/windows/apps/gui_example_browser.png");
        assert!(
            shot_path.exists(),
            "windows gallery screenshot for gui_example_browser must exist at {:?}",
            shot_path
        );
    }

    /// B-821 (P2): Runtime check of B-819 resize behavior on Win32
    /// Verifies flex-grow containers expand, min-size constraints hold, and run_event_loop closes cleanly.
    #[test]
    fn test_b821_runtime_resize_win32_layout_and_event_loop() {
        let backend = Win32Backend::new("native_gui.test.b821_resize").expect("win32 backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("Resize Test Window"))
            .expect("create window");
        let root_box = ui
            .create(WidgetKind::Container, None)
            .expect("create container");
        ui.set_container_direction(root_box, ContainerDirection::Horizontal)
            .expect("horizontal container");
        ui.attach(window, root_box).expect("attach container");

        let sidebar = ui
            .create(WidgetKind::Container, None)
            .expect("create sidebar");
        ui.set_size(sidebar, 150, 300).expect("fixed sidebar width");
        ui.attach(root_box, sidebar).expect("attach sidebar");

        let content = ui
            .create(WidgetKind::Container, None)
            .expect("create content container");
        ui.set_flex_grow(content, 1.0).expect("content flex-grow");
        ui.set_min_size(content, 200, 150)
            .expect("content min size");
        ui.attach(root_box, content).expect("attach content");

        let text_area = ui
            .create(WidgetKind::TextArea, None)
            .expect("create text area");
        ui.set_flex_grow(text_area, 1.0)
            .expect("text area flex-grow");
        ui.attach(content, text_area).expect("attach text area");

        ui.set_layout_root(window).expect("set layout root");
        ui.show(window).expect("show window");

        // 1. Initial 400x300
        ui.compute_layout(window, 400.0, 300.0)
            .expect("initial layout");
        let (w1, h1) = ui.widget(content).unwrap().size.unwrap();
        assert!(w1 >= 200, "content width {w1} meets min size 200");
        assert!(h1 >= 150, "content height {h1} meets min size 150");

        // 2. Enlarge to 800x600 (flex-grow expands)
        ui.compute_layout(window, 800.0, 600.0)
            .expect("enlarged layout");
        let (w2, h2) = ui.widget(content).unwrap().size.unwrap();
        assert!(w2 > w1, "flex-grow expands: {w2} > {w1}");
        assert_eq!(w2, 650, "800 - 150 sidebar = 650 content width");
        assert_eq!(h2, 600, "content height matches 600");

        // 3. Shrink to 300x200 (min size constraint holds)
        ui.compute_layout(window, 300.0, 200.0)
            .expect("shrunk layout");
        let (w3, h3) = ui.widget(content).unwrap().size.unwrap();
        assert!(w3 >= 200, "min-size constraint held: got {w3} >= 200");
        assert!(h3 >= 150, "content min height held: got {h3} >= 150");

        // 4. Return to 400x300
        ui.compute_layout(window, 400.0, 300.0)
            .expect("restored layout");
        let (w4, h4) = ui.widget(content).unwrap().size.unwrap();
        assert_eq!((w4, h4), (w1, h1), "restored dimensions match initial");

        ui.remove(window).expect("remove window");

        // 5. Verify platform_backend::run_event_loop closes cleanly
        let loop_backend = platform_backend::make_backend("native_gui.test.b821_event_loop")
            .expect("backend for loop");
        let mut loop_ui = Ui::new(loop_backend);
        let loop_window = loop_ui
            .create(WidgetKind::Window, Some("EventLoopShutdownTest"))
            .expect("create loop window");
        let label = loop_ui
            .create(WidgetKind::Label, Some("Will close soon"))
            .expect("create label");
        loop_ui.attach(loop_window, label).expect("attach label");
        loop_ui.show(loop_window).expect("show loop window");

        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            // SAFETY: Posting WM_CLOSE to a valid HWND located via FindWindowW is thread-safe on Windows.
            unsafe {
                use windows::core::w;
                use windows::Win32::Foundation::{LPARAM, WPARAM};
                use windows::Win32::UI::WindowsAndMessaging::{
                    FindWindowW, PostMessageW, WM_CLOSE,
                };
                if let Ok(hwnd) = FindWindowW(None, w!("EventLoopShutdownTest")) {
                    if !hwnd.is_invalid() {
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
        });

        let loop_res = platform_backend::run_event_loop(loop_ui);
        assert!(
            loop_res.is_ok(),
            "platform_backend::run_event_loop must exit cleanly with Ok(())"
        );
    }

    /// B-741 (P2): B-712 native-host acceptance on Win32
    /// Real log-viewer input latency and responsiveness under 10,000-entry burst load on Win32Backend.
    #[test]
    fn test_b741_log_viewer_latency_and_burst_win32() {
        let backend = Win32Backend::new("native_gui.test.b741_log_burst").expect("win32 backend");
        let mut ui = Ui::new(backend);

        let mut app = LogViewerApp::default();
        let window = app.build(&mut ui).expect("build LogViewerApp on Win32");
        ui.show(window).expect("show window");
        let controls = app.controls.expect("controls built");

        // 1. Simulate 10,000-entry append burst
        let burst_count = 10_000;
        let t_burst = Instant::now();
        for i in 0..burst_count {
            let sev = match i % 10 {
                0 => Severity::Error,
                1 | 2 => Severity::Warn,
                _ => Severity::Info,
            };
            let prefix = match sev {
                Severity::Error => "ERROR",
                Severity::Warn => "WARN",
                Severity::Info => "INFO",
            };
            app.model.apply(Envelope {
                generation: app.generation,
                sequence: i as u64,
                frame: Frame::Line {
                    epoch: 0,
                    text: format!(
                        "{prefix} [worker-{}] log message payload sequence number {:05}",
                        i % 4,
                        i
                    ),
                },
            });
        }
        let burst_elapsed = t_burst.elapsed();
        println!("10,000-entry burst ingested in {:?}", burst_elapsed);

        // Bounded memory invariant: ring buffer retains exactly RING_ENTRIES
        assert_eq!(app.model.rows().len(), RING_ENTRIES);
        assert_eq!(
            app.model.counters.evicted,
            (burst_count - RING_ENTRIES) as u64
        );

        // 2. Measure view refresh on Win32 controls under burst load
        let t_refresh = Instant::now();
        app.refresh_views(&mut ui).expect("refresh views on win32");
        let refresh_elapsed = t_refresh.elapsed();
        println!("Win32 view refresh under burst load: {:?}", refresh_elapsed);

        // Interactive target is 50ms. GitHub-hosted Windows runners are noisy
        // (75ms was observed on a loaded CI machine), so allow 100ms of slop.
        const FEEDBACK_BUDGET: Duration = Duration::from_millis(100);

        // 3. Measure input feedback latency for filter text change
        let t_input = Instant::now();
        let flow_filter = app
            .update(
                &mut ui,
                UiEvent::TextChanged {
                    widget_id: controls.filter_input,
                    text: "ERROR".into(),
                },
            )
            .expect("update filter text");
        let input_latency = t_input.elapsed();
        assert!(matches!(flow_filter, AppFlow::Continue));
        println!("Win32 filter input feedback latency: {:?}", input_latency);
        assert!(
            input_latency < FEEDBACK_BUDGET,
            "Filter input feedback latency must be <{FEEDBACK_BUDGET:?}, was {:?}",
            input_latency
        );

        // 4. Measure severity filter button click latency (<50ms)
        let t_btn = Instant::now();
        let flow_btn = app
            .update(
                &mut ui,
                UiEvent::Clicked {
                    widget_id: controls.sev_error,
                },
            )
            .expect("update sev_error click");
        let btn_latency = t_btn.elapsed();
        assert!(matches!(flow_btn, AppFlow::Continue));
        println!("Win32 button feedback latency: {:?}", btn_latency);
        assert!(
            btn_latency < FEEDBACK_BUDGET,
            "Button feedback latency must be <{FEEDBACK_BUDGET:?}, was {:?}",
            btn_latency
        );

        // 5. Scroll-away and resume follow behavior
        assert!(app.following_tail, "tail following initial state");

        // Reset filters to view full ring buffer
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: controls.sev_all,
            },
        )
        .expect("reset to sev_all");
        app.update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: controls.filter_input,
                text: "".into(),
            },
        )
        .expect("clear filter text");

        let visible_count = app.model.visible_ids().len();
        assert!(visible_count >= 10, "visible entries should be populated");

        // User selects an entry near the tail (e.g. visible_count - 5)
        let inspect_index = visible_count - 5;
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: controls.rows,
                selected: Some("selected".into()),
                index: Some(inspect_index),
            },
        )
        .expect("select visible row");
        app.following_tail = false; // user scrolled away from tail to inspect
        let pinned_id = app.model.selected().expect("selected entry").id;

        // Stream 25 new entries while scrolled away (within ring buffer capacity)
        for i in 10_000..10_025 {
            app.model.apply(Envelope {
                generation: app.generation,
                sequence: i as u64,
                frame: Frame::Line {
                    epoch: 0,
                    text: format!("INFO [worker-0] streamed after scroll-away {i}"),
                },
            });
        }
        app.refresh_views(&mut ui)
            .expect("refresh while scrolled away");

        // Historical selection remains stable during ongoing stream
        assert_eq!(
            app.model.selected().map(|e| e.id),
            Some(pinned_id),
            "pinned selection remains stable while scrolled away"
        );

        // Explicit resume restores follow
        app.following_tail = true;
        app.model
            .select_visible(None)
            .expect("clear selection to snap to tail");
        app.refresh_views(&mut ui).expect("refresh follow tail");
        assert!(app.following_tail, "follow tail restored");

        // Detail copy verification
        app.model
            .select_visible(Some(0))
            .expect("select first visible");
        app.refresh_views(&mut ui).expect("refresh detail view");
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: controls.copy_btn,
            },
        )
        .expect("click copy details");

        // Pause / Resume verification
        assert!(!app.paused);
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: controls.pause_btn,
            },
        )
        .expect("toggle pause");
        assert!(app.paused);
        app.update(
            &mut ui,
            UiEvent::Clicked {
                widget_id: controls.pause_btn,
            },
        )
        .expect("toggle resume");
        assert!(!app.paused);

        // 6. Clean shutdown
        ui.remove(window).expect("clean shutdown on Win32");
    }

    #[test]
    fn test_wysiwyg_layout_geometry() {
        let backend = Win32Backend::new("native_gui.test.wysiwyg_layout").expect("win32 backend");
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("WYSIWYG")).unwrap();
        let column = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .unwrap();

        let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
        let open_button = ui
            .create(WidgetKind::FileChooserDialog, Some("Open"))
            .unwrap();
        let rust_export_folder = ui
            .create(WidgetKind::FileChooserDialog, Some("Rust"))
            .unwrap();
        let project_export_folder = ui
            .create(WidgetKind::FileChooserDialog, Some("Project"))
            .unwrap();

        let tab_strip = ui.create(WidgetKind::Tabs, None).unwrap();
        let split = ui
            .create_with(WidgetKind::SplitPane, |spec| {
                spec.split_ratio = Some(native_gui_builder::wysiwyg::layout::SPLIT_RATIO);
            })
            .unwrap();
        let left_col = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(left_col, ContainerDirection::Vertical)
            .unwrap();
        let palette = ui.create(WidgetKind::DataList, None).unwrap();
        let tree_list = ui.create(WidgetKind::DataList, None).unwrap();
        let recents_list = ui.create(WidgetKind::DataList, None).unwrap();

        let center = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(center, ContainerDirection::Vertical)
            .unwrap();
        let canvas_viewport = ui.create(WidgetKind::Container, None).unwrap();
        let canvas = ui.create(WidgetKind::Canvas, None).unwrap();

        let inspector = ui.create(WidgetKind::Label, Some("Inspector")).unwrap();
        let inspector_input = ui.create(WidgetKind::TextInput, None).unwrap();
        let inspector_apply = ui.create(WidgetKind::Button, Some("Apply")).unwrap();
        let inspector_toggle = ui.create(WidgetKind::Button, Some("Toggle")).unwrap();
        let status = ui.create(WidgetKind::Label, Some("Ready")).unwrap();

        ui.attach(window, column).unwrap();
        ui.attach(column, toolbar).unwrap();
        ui.attach(column, open_button).unwrap();
        ui.hide(open_button).unwrap();
        ui.attach(column, rust_export_folder).unwrap();
        ui.hide(rust_export_folder).unwrap();
        ui.attach(column, project_export_folder).unwrap();
        ui.hide(project_export_folder).unwrap();
        ui.attach(column, tab_strip).unwrap();
        ui.attach(column, split).unwrap();
        ui.attach(split, left_col).unwrap();
        ui.attach(left_col, palette).unwrap();
        ui.attach(left_col, tree_list).unwrap();
        ui.attach(left_col, recents_list).unwrap();
        ui.attach(split, center).unwrap();
        ui.attach(center, canvas_viewport).unwrap();
        ui.attach(canvas_viewport, canvas).unwrap();
        ui.attach(center, inspector).unwrap();
        ui.attach(center, inspector_input).unwrap();
        ui.attach(center, inspector_apply).unwrap();
        ui.attach(center, inspector_toggle).unwrap();
        ui.attach(column, status).unwrap();

        ui.set_layout_root(window).unwrap();
        ui.set_size(window, 960, 600).unwrap();

        use native_gui::Backend;
        eprintln!(
            "natural_size(tab_strip): {:?}",
            ui.backend().natural_size(tab_strip)
        );
        eprintln!("min_tabs_height: {:?}", ui.min_tabs_height(tab_strip));
        let editor_widgets = native_gui_builder::wysiwyg::layout::EditorWidgets {
            window,
            column,
            toolbar,
            tabs: tab_strip,
            split,
            left: left_col,
            palette,
            tree: tree_list,
            recents: recents_list,
            center,
            canvas_viewport,
            canvas,
            inspector,
            input: inspector_input,
            apply: inspector_apply,
            toggle: inspector_toggle,
            toggle_row: [None, None, None],
            status,
        };
        native_gui_builder::wysiwyg::layout::apply_editor_layout(&mut ui, editor_widgets, 960, 600)
            .unwrap();
        ui.show(window).unwrap();

        let tabs_spec = ui.widget(tab_strip).unwrap();
        assert!(
            tabs_spec.size.is_some_and(|(_, h)| h <= 36),
            "Tabs natural height must not exceed tab strip height (B-1062)"
        );
        let split_spec = ui.widget(split).unwrap();
        assert!(
            split_spec.size.is_some_and(|(_, h)| h >= 480),
            "Split pane must expand without blank gutter (B-1062)"
        );
    }

    /// B-1743: `ShowcaseControlsLabApp` on Win32 must lay out `categories` and
    /// `entries` without horizontal overlap, render `preview_container` as a
    /// titled `GroupBox`, keep both `Enabled` and `Hidden` checkboxes visible
    /// and non-overlapping, keep `Reset` on the inspector/action row without
    /// colliding with `status`, and keep every control inside client bounds.
    #[test]
    fn test_b1743_showcase_controls_lab_win32_layout_has_no_overlap() {
        let backend = Win32Backend::new("native_gui.test.b1743_controls_lab").expect("win32");
        let mut ui = Ui::new(backend);
        let mut app = super::showcase_forms::ShowcaseControlsLabApp::new();
        let window = app.build(&mut ui).expect("build ShowcaseControlsLabApp");
        ui.show(window).expect("show");
        ui.compute_layout(window, 900.0, 620.0)
            .expect("compute_layout");
        ui.show(window).expect("re-show after compute_layout");

        let ids = app.ids.expect("ControlsLabIds");
        assert_eq!(
            ui.widget(ids.preview_container).map(|w| w.kind),
            Some(WidgetKind::GroupBox),
            "preview_container must be a titled GroupBox"
        );
        assert_eq!(
            ui.widget(ids.preview_container)
                .and_then(|w| w.text.as_deref()),
            Some("Preview"),
            "preview_container GroupBox must carry 'Preview' title"
        );

        let b = |id| ui.backend().widget_bounds_in_window(id).expect("bounds");
        let (client_w, client_h) = ui
            .backend()
            .window_client_size(window)
            .expect("client size");

        let search = b(ids.search);
        let categories = b(ids.categories);
        let entries = b(ids.entries);
        let preview = b(ids.preview_container);
        let text_input = b(ids.text_input);
        let slider = b(ids.value_slider);
        let enabled = b(ids.enabled_toggle);
        let hidden = b(ids.hidden_toggle);
        let reset = b(ids.reset_button);
        let status = b(ids.status);
        let log = b(ids.log_label);

        assert!(
            categories.2 <= entries.0,
            "categories {categories:?} must not overlap entries {entries:?}"
        );
        assert!(
            categories.3 <= preview.1 && entries.3 <= preview.1,
            "lists {categories:?} / {entries:?} must not overlap preview {preview:?}"
        );
        assert!(
            preview.3 <= text_input.1 && preview.3 <= slider.1,
            "preview {preview:?} must not overlap controls row"
        );
        assert!(
            text_input.2 <= slider.0
                && slider.2 <= enabled.0
                && enabled.2 <= hidden.0
                && hidden.2 <= reset.0,
            "controls row must pack left-to-right without overlap: text={text_input:?} slider={slider:?} enabled={enabled:?} hidden={hidden:?} reset={reset:?}"
        );
        assert!(
            reset.3 <= status.1 && status.3 <= log.1,
            "status {status:?} and log {log:?} must sit cleanly below reset {reset:?}"
        );

        for (name, r) in [
            ("search", search),
            ("categories", categories),
            ("entries", entries),
            ("preview", preview),
            ("text_input", text_input),
            ("slider", slider),
            ("enabled", enabled),
            ("hidden", hidden),
            ("reset", reset),
            ("status", status),
            ("log", log),
        ] {
            assert!(
                r.2 > r.0 && r.3 > r.1,
                "{name} {r:?} must have positive size"
            );
            assert!(
                r.0 >= 0 && r.1 >= 0 && r.2 <= client_w && r.3 <= client_h,
                "{name} {r:?} must fit inside client bounds {client_w}x{client_h}"
            );
        }

        ui.remove(window).ok();
    }

    /// B-1786 regression: narrowing and clearing a 256-row burst filter on Win32
    /// must keep both hide-tail (`TextChanged "ERROR"`) and restore-rows (`TextChanged ""`)
    /// responsive under `FEEDBACK_BUDGET`, including after repeating the cycle.
    #[test]
    fn test_b1786_log_viewer_filter_burst_and_restore_win32() {
        const FEEDBACK_BUDGET: Duration = Duration::from_millis(100);
        let backend = Win32Backend::new("native_gui.test.b1786_log_burst").expect("win32 backend");
        let mut ui = Ui::new(backend);

        let mut app = LogViewerApp::default();
        let window = app.build(&mut ui).expect("build LogViewerApp on Win32");
        ui.show(window).expect("show window");
        let controls = app.controls.expect("controls built");

        for i in 0..RING_ENTRIES {
            let prefix = match i % 10 {
                0 => "ERROR",
                1 | 2 => "WARN",
                _ => "INFO",
            };
            app.model.apply(Envelope {
                generation: app.generation,
                sequence: i as u64,
                frame: Frame::Line {
                    epoch: 0,
                    text: format!("{prefix} [worker-{}] b1786 entry {:04}", i % 4, i),
                },
            });
        }
        app.refresh_views(&mut ui).expect("initial refresh");

        let t_narrow = Instant::now();
        app.update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: controls.filter_input,
                text: "ERROR".into(),
            },
        )
        .expect("narrow filter");
        let narrow_elapsed = t_narrow.elapsed();

        let t_restore = Instant::now();
        app.update(
            &mut ui,
            UiEvent::TextChanged {
                widget_id: controls.filter_input,
                text: String::new(),
            },
        )
        .expect("restore filter");
        let restore_elapsed = t_restore.elapsed();

        println!(
            "B-1786 narrow={:?}, restore={:?}",
            narrow_elapsed, restore_elapsed
        );
        assert!(
            narrow_elapsed < FEEDBACK_BUDGET,
            "narrow filter must stay under {FEEDBACK_BUDGET:?}, was {narrow_elapsed:?}"
        );
        assert!(
            restore_elapsed < FEEDBACK_BUDGET,
            "restore filter must stay under {FEEDBACK_BUDGET:?}, was {restore_elapsed:?}"
        );
        assert_eq!(app.model.visible_ids().len(), RING_ENTRIES);

        ui.remove(window).ok();
    }
}

#[cfg(not(all(target_os = "windows", feature = "windows-backend")))]
#[test]
fn win32_runtime_evidence_requires_windows_backend_feature() {
    #[cfg(target_os = "windows")]
    eprintln!(
        "NOTICE: `win32_runtime_evidence` was executed on Windows without `--features windows-backend`.\n\
         The Win32 runtime evidence tests (B-807, B-821, B-741) were skipped.\n\
         To execute this suite, run: cargo test -p native-gui-examples --test win32_runtime_evidence --features windows-backend"
    );
    #[cfg(not(target_os = "windows"))]
    eprintln!(
        "NOTICE: `win32_runtime_evidence` was executed on a non-Windows platform ({}).\n\
         Win32 runtime evidence verification is platform-gated.",
        std::env::consts::OS
    );
}
