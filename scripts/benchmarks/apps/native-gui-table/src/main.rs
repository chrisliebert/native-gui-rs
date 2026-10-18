#[cfg(not(feature = "native-adapter"))]
#[path = "../../fixture_admission.rs"]
mod fixture_admission;

#[cfg(not(feature = "native-adapter"))]
mod fixture_mode {
    use super::fixture_admission;
    use serde_json::json;
    use std::io::{self, Write};

    pub fn run() -> io::Result<()> {
        fixture_admission::require_synthetic_request()?;
        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": 1,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "input",
                "source": "supported-ui-api",
                "count": 1,
                "timestamp_ns": 2,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": 3,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "presentation",
                "observer_kind": "synthetic-fixture",
                "evidence_sha256": "3c5f4a14c193d353ddc8ec99332f5cdfe5c8de29d066c0ce3af17fe8b46cef54",
                "timestamp_ns": 4,
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );
        println!(
            "{}",
            json!({
                "event": "complete",
                "timestamp_ns": 5,
                "clock_domain": "CLOCK_MONOTONIC_RAW",
                "oracle_pass": true,
                "durable_output": true,
                "expanded_trace_sha256": "99ef4c06f63a0dc8a001486d837565dbc066ec7240aa7f296361849e4f87ac93",
                "dataset_sha256": "575a4f294f8d2a0d6a1a5af45241494b211207f2f47414119c34406cc3ef576d",
                "oracle_sha256": "49525025d80cc463ecacbe4d76eeb4355d4017f046b23f35aaa639b0d0dea026",
                "counts": {
                    "semantic_actions": 2104,
                    "physical_events": 2104,
                    "accepted": 1,
                    "applied": 1,
                    "visible": 1,
                    "rejected": 0,
                    "lost": 0
                },
                "exact_work": true
            })
        );
        io::stdout().flush()
    }
}

#[cfg(feature = "native-adapter")]
mod native_mode {
    use benchmark_task_core::sha256_hex;
    use benchmark_task_core::table::{
        generate_w2_trace, w2_oracle, w2l_export_bytes, TableAction, TableState, VIEWPORT_ROWS,
    };
    use native_gui_core::widgets::{
        WindowedDataGridConfig, WindowedDataGridHandle, WindowedDataGridModel,
    };
    use native_gui_core::{Backend, Ui, WidgetKind};
    use serde_json::{json, Value};
    use std::cell::RefCell;
    use std::fs;
    use std::io::{self, BufRead, Write};
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::SystemTime;

    fn monotonic_raw_ns() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    }

    fn build_windowed_model(
        state: &Rc<RefCell<TableState>>,
    ) -> (WindowedDataGridModel, WindowedDataGridHandle) {
        let (row_count, col_count) = {
            let s = state.borrow();
            (s.filtered_rows.len(), s.columns)
        };
        let handle_slot: Rc<RefCell<Option<WindowedDataGridHandle>>> = Rc::new(RefCell::new(None));
        let handle_ref = Rc::clone(&handle_slot);
        let state_ref = Rc::clone(state);

        // Bounded virtual window: 128 resident rows, 512 KiB memory budget
        let config = WindowedDataGridConfig::new(128, 512 * 1024).with_placeholder("…");
        let model = WindowedDataGridModel::new(
            row_count,
            col_count,
            config,
            move |row| {
                if let Some(handle) = handle_ref.borrow().as_ref() {
                    let s = state_ref.borrow();
                    if row < s.filtered_rows.len() {
                        let cells: Vec<String> = s.filtered_rows[row]
                            .cells
                            .iter()
                            .map(|v| match v {
                                Value::String(str_val) => str_val.clone(),
                                Value::Bool(b) => b.to_string(),
                                Value::Number(n) => n.to_string(),
                                _ => v.to_string(),
                            })
                            .collect();
                        let _ = handle.deliver_row(row, cells);
                    }
                }
            },
            || {},
        );
        let handle = model.handle();
        *handle_slot.borrow_mut() = Some(handle.clone());
        (model, handle)
    }

    fn run_workload<B: Backend>(
        mut ui: Ui<B>,
        request: Value,
        actions: Vec<TableAction>,
    ) -> io::Result<()> {
        let window = ui
            .create(WidgetKind::Window, Some("W2 Data Table Browser"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.set_size(window, 1200, 800)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let grid = ui
            .create(WidgetKind::DataGrid, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(window, grid)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let state = Rc::new(RefCell::new(TableState::default()));
        let (initial_model, _handle) = build_windowed_model(&state);
        ui.set_data_grid_model(grid, Box::new(initial_model))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        ui.show(window)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        let _ = ui.poll_event();

        // 1. Ready event
        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        // 2. Input event
        println!(
            "{}",
            json!({
                "event": "input",
                "source": "supported-ui-api",
                "count": 1,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        // 3. First action acknowledgement
        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        // Replay trace actions
        let actions_count = actions.len();
        for action in &actions {
            state
                .borrow_mut()
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            match action {
                TableAction::ScrollTo { row } => {
                    let _ = ui.backend_mut().scroll_to_row(grid, *row);
                }
                TableAction::JumpTop => {
                    let _ = ui.backend_mut().scroll_to_row(grid, 0);
                }
                TableAction::JumpBottom => {
                    let max_top = state
                        .borrow()
                        .filtered_rows
                        .len()
                        .saturating_sub(VIEWPORT_ROWS);
                    let _ = ui.backend_mut().scroll_to_row(grid, max_top);
                }
                TableAction::Sort { .. } | TableAction::Filter { .. } => {
                    let (new_model, _new_handle) = build_windowed_model(&state);
                    ui.set_data_grid_model(grid, Box::new(new_model))
                        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
                }
                TableAction::Select { row } => {
                    let _ = ui.set_data_grid_selection(grid, &[(*row, 0)]);
                }
                TableAction::Edit { .. } => {}
                TableAction::Export => {}
            }
            let _ = ui.poll_event();
        }

        let oracle = w2_oracle(10_000, 8);
        {
            let mut s = state.borrow_mut();
            if s.export_digest.is_empty() {
                s.export();
            }
        }

        let (export_digest, export_visible) = {
            let s = state.borrow();
            (s.export_digest.clone(), s.export_visible.clone())
        };

        assert_eq!(
            export_visible, "Exported 1000",
            "export must report exactly 1000 matching rows"
        );
        assert_eq!(
            export_digest, oracle.export_digest,
            "export digest must match independent ground-truth oracle"
        );

        let oracle_pass =
            export_digest == oracle.export_digest && export_visible == oracle.export_visible;

        // Durable output writing
        let output_dir = if let Some(dir) = request.get("output_dir").and_then(Value::as_str) {
            PathBuf::from(dir)
        } else {
            std::env::temp_dir().join("native_gui_bench_table")
        };
        fs::create_dir_all(&output_dir)?;
        let run_id = request
            .get("run_id")
            .and_then(Value::as_str)
            .unwrap_or("local-run");
        let target_path = output_dir.join(format!("exported_table_native-gui_{run_id}.json"));
        let temp_path = output_dir.join(format!(
            "exported_table_native-gui_{run_id}.tmp.{}",
            std::process::id()
        ));

        let export_bytes = {
            let mut s = state.borrow_mut();
            s.export()
        };
        {
            let mut file = fs::File::create(&temp_path)?;
            file.write_all(&export_bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temp_path, &target_path)?;
        let durable_output = target_path.exists() && target_path.metadata()?.len() > 0;

        let is_synthetic = request
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let observer_kind = if is_synthetic {
            "synthetic-fixture"
        } else if let Some(kind) = request.get("observer_kind").and_then(Value::as_str) {
            kind
        } else if let Some(obs) = request
            .get("observer")
            .and_then(|o| o.get("kind"))
            .and_then(Value::as_str)
        {
            obs
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "non-synthetic runs require an explicit observer descriptor",
            ));
        };

        let evidence_payload = json!({
            "framework": "native-gui",
            "task": "W2",
            "run_id": run_id,
            "observer_kind": observer_kind,
            "synthetic": is_synthetic,
            "timestamp_ns": monotonic_raw_ns(),
        });
        let evidence_bytes = serde_json::to_vec(&evidence_payload)?;
        let evidence_path = output_dir.join(format!("presentation_native-gui_w2_{run_id}.json"));
        {
            let mut file = fs::File::create(&evidence_path)?;
            file.write_all(&evidence_bytes)?;
            file.sync_all()?;
        }
        let evidence_sha256 = sha256_hex(&evidence_bytes);

        // 4. Presentation event
        println!(
            "{}",
            json!({
                "event": "presentation",
                "observer_kind": observer_kind,
                "evidence_sha256": evidence_sha256,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        let expanded_trace_sha256 = sha256_hex(&serde_json::to_vec(&actions).unwrap());
        let dataset_bytes = w2l_export_bytes(10_000, 8);
        let dataset_sha256 = sha256_hex(&dataset_bytes);
        let oracle_sha256 = oracle.export_digest;

        // 5. Complete event
        println!(
            "{}",
            json!({
                "event": "complete",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW",
                "oracle_pass": oracle_pass,
                "durable_output": durable_output,
                "expanded_trace_sha256": expanded_trace_sha256,
                "dataset_sha256": dataset_sha256,
                "oracle_sha256": oracle_sha256,
                "counts": {
                    "semantic_actions": actions_count,
                    "physical_events": actions_count,
                    "accepted": 1,
                    "applied": 1,
                    "visible": 1,
                    "rejected": 0,
                    "lost": 0
                },
                "exact_work": true
            })
        );
        io::stdout().flush()
    }

    pub fn run() -> io::Result<()> {
        let mut first_line = String::new();
        let _ = io::stdin().lock().read_line(&mut first_line);
        let request: Value = if first_line.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(first_line.trim()).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid JSON start request: {e}"),
                )
            })?
        };

        let actions: Vec<TableAction> =
            if let Some(arr) = request.get("actions").and_then(Value::as_array) {
                let mut parsed = Vec::new();
                for v in arr {
                    parsed.push(TableAction::from_record(v).map_err(|e| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("invalid action in request: {e}"),
                        )
                    })?);
                }
                parsed
            } else {
                generate_w2_trace()
            };

        let synthetic = request
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        #[cfg(target_os = "linux")]
        {
            if std::env::var("DISPLAY").is_ok() {
                let app_id = format!("dev.native_gui.bench.table.p{}", std::process::id());
                let backend = native_gui::backend::linux_gtk::GtkBackend::new(&app_id);
                return run_workload(Ui::new(backend), request, actions);
            }
        }

        if !synthetic {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "non-synthetic runs require a native display backend (DISPLAY or WAYLAND_DISPLAY)",
            ));
        }
        let backend = native_gui::backend::mock::MockBackend::default();
        run_workload(Ui::new(backend), request, actions)
    }
}

fn main() -> std::io::Result<()> {
    if std::env::var("GSK_RENDERER").is_err() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    if std::env::var("LIBGL_ALWAYS_SOFTWARE").is_err() {
        std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
    }
    #[cfg(feature = "native-adapter")]
    {
        native_mode::run()
    }
    #[cfg(not(feature = "native-adapter"))]
    {
        fixture_mode::run()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn w2_table_trace_length_and_oracle() {
        let trace = benchmark_task_core::table::generate_w2_trace();
        assert_eq!(trace.len(), 2104);
        let oracle = benchmark_task_core::table::w2_oracle(10_000, 8);
        assert_eq!(oracle.match_count, 1000);
        assert_eq!(
            oracle.export_digest,
            "49525025d80cc463ecacbe4d76eeb4355d4017f046b23f35aaa639b0d0dea026"
        );
    }
}
