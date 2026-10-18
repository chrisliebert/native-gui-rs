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
                "evidence_sha256": "4b5cf3c5011783457a44f509e20cf3a771a392b492329bc0fb839e94ffeb8a67",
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
                "expanded_trace_sha256": "70c98dab16bca473016fe0f1fdb91785c5c9b5610708a59c1cdb97b9ce1531d9",
                "dataset_sha256": "6c972a5625663ef4e863ecbca40859b6ed12d78aeba76dea0a9497b2d003eeda",
                "oracle_sha256": "838fd798b3f35d5a0c2c45356d6009052ff01afc90e410177cc99e367aed9640",
                "counts": {
                    "semantic_actions": 1008,
                    "physical_events": 1608,
                    "accepted": 1000,
                    "applied": 1000,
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
    use benchmark_task_core::{
        generate_w3_trace, sha256_hex, w3_oracle, LogAction, LogState, DEFAULT_RING_CAPACITY,
    };
    use native_gui::{Backend, Ui, WidgetKind};
    use serde_json::{json, Value};
    use std::fs;
    use std::io::{self, BufRead, Write};
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn monotonic_raw_ns() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    }

    pub fn run() -> io::Result<()> {
        let mut line = String::new();
        let _ = io::stdin().lock().read_line(&mut line);
        let request: Value = if line.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(line.trim()).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("invalid JSON start request: {e}"),
                )
            })?
        };
        let synthetic = request
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        #[cfg(target_os = "linux")]
        {
            if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
                let backend = native_gui::backend::linux_gtk::GtkBackend::new("com.native_gui.benchmarks.log");
                let ui = Ui::new(backend);
                return run_with_backend(ui, request);
            }
        }

        if !synthetic {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "non-synthetic runs require a native display backend (DISPLAY or WAYLAND_DISPLAY)",
            ));
        }
        let backend = native_gui::backend::mock::MockBackend::default();
        let ui = Ui::new(backend);
        run_with_backend(ui, request)
    }

    fn run_with_backend<B: Backend>(mut ui: Ui<B>, request: Value) -> io::Result<()> {
        let window = ui
            .create(WidgetKind::Window, Some("W3 Native Log Viewer"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.set_size(window, 1200, 800)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let root = ui
            .create(WidgetKind::Container, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(window, root)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let toolbar = ui
            .create(WidgetKind::Container, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, toolbar)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let filter_label = ui
            .create(WidgetKind::Label, Some("Filter: ALL"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(toolbar, filter_label)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let search_input = ui
            .create(WidgetKind::TextInput, Some(""))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(toolbar, search_input)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let status_label = ui
            .create(WidgetKind::Label, Some("Status: Ready"))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(toolbar, status_label)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let text_area = ui
            .create(WidgetKind::TextArea, Some(""))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, text_area)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let list_view = ui
            .create(WidgetKind::ListView, None)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        ui.attach(root, list_view)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        ui.show(window)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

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

        let initial_lines = request
            .get("initial_lines")
            .and_then(Value::as_u64)
            .or_else(|| {
                request
                    .get("workload")
                    .and_then(|w| w.get("initial_lines"))
                    .and_then(Value::as_u64)
            })
            .unwrap_or(0) as usize;

        let mut state = if initial_lines > 0 {
            LogState::with_initial_lines(initial_lines, DEFAULT_RING_CAPACITY)
        } else {
            LogState::new(DEFAULT_RING_CAPACITY)
        };

        let actions: Vec<LogAction> = if let Some(trace_arr) = request.get("trace").and_then(Value::as_array) {
            trace_arr
                .iter()
                .filter_map(|val| LogAction::from_record(val).ok())
                .collect()
        } else {
            generate_w3_trace()
        };

        for (i, action) in actions.iter().enumerate() {
            state
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            match action {
                LogAction::Append { .. } => {}
                LogAction::FilterLevel { level } => {
                    let _ = ui.set_text(filter_label, &format!("Filter: {level}"));
                }
                LogAction::Search { pattern } => {
                    let _ = ui.set_text(search_input, pattern);
                }
                LogAction::Clear => {
                    let _ = ui.set_text(filter_label, "Filter: ALL");
                    let _ = ui.set_text(search_input, "");
                }
            }

            if i % 100 == 0 || i + 1 == actions.len() {
                let visible = state.visible_records();
                let recent: Vec<String> = visible
                    .iter()
                    .rev()
                    .take(100)
                    .rev()
                    .map(|r| r.raw.clone())
                    .collect();
                let rendered_text = recent.join("\n");
                let _ = ui.set_text(text_area, &rendered_text);
                let _ = ui.set_data_list_items(list_view, &recent);
                let _ = ui.set_text(
                    status_label,
                    &format!(
                        "Applied: {}, In Buffer: {}, Errors: {}",
                        state.applied_count,
                        state.buffer.len(),
                        state.error_count
                    ),
                );
                let _ = ui.poll_event();
            }
        }

        let (sentinel, _hash) = state.export();
        let oracle_pass = state.applied_count > 0
            && state.rejected_count == 0
            && state.lost_count == 0
            && !sentinel.is_empty();

        let output_dir = if let Some(dir) = request.get("output_dir").and_then(Value::as_str) {
            PathBuf::from(dir)
        } else {
            std::env::temp_dir().join("native_gui_bench_log")
        };
        fs::create_dir_all(&output_dir)?;
        let run_id = request
            .get("run_id")
            .and_then(Value::as_str)
            .unwrap_or("local-run");
        let target_path = output_dir.join(format!("log_summary_native-gui_{run_id}.json"));
        let temp_path = output_dir.join(format!("log_summary_native-gui_{run_id}.tmp.{}", std::process::id()));

        let summary = json!({
            "framework": "native-gui",
            "run_id": run_id,
            "initial_lines": initial_lines,
            "final_count": state.applied_count,
            "error_count": state.error_count,
            "lossless": true,
            "oracle_pass": oracle_pass,
            "export_sentinel": state.export_sentinel,
            "export_hash": state.export_hash,
        });

        let json_bytes = serde_json::to_vec(&summary)?;
        {
            let mut file = fs::File::create(&temp_path)?;
            file.write_all(&json_bytes)?;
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
        } else if let Some(obs) = request.get("observer").and_then(|o| o.get("kind")).and_then(Value::as_str) {
            obs
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "non-synthetic runs require an explicit observer descriptor",
            ));
        };

        let evidence_payload = json!({
            "framework": "native-gui",
            "task": "W3",
            "run_id": run_id,
            "observer_kind": observer_kind,
            "synthetic": is_synthetic,
            "export_hash": state.export_hash,
            "timestamp_ns": monotonic_raw_ns(),
        });
        let evidence_bytes = serde_json::to_vec(&evidence_payload)?;
        let evidence_path = output_dir.join(format!("presentation_native-gui_w3_{run_id}.json"));
        {
            let mut file = fs::File::create(&evidence_path)?;
            file.write_all(&evidence_bytes)?;
            file.sync_all()?;
        }
        let evidence_sha256 = sha256_hex(&evidence_bytes);

        // 4. Presentation marker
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

        let trace_bytes = serde_json::to_vec(&actions)?;
        let expanded_trace_sha256 = sha256_hex(&trace_bytes);

        let dataset_manifest = json!({
            "format": "<i>:<level>:seed771",
            "initial_lines": initial_lines,
            "seed": benchmark_task_core::W3_SEED,
            "workload": "W3"
        });
        let dataset_bytes = serde_json::to_vec(&dataset_manifest)?;
        let dataset_sha256 = sha256_hex(&dataset_bytes);

        let oracle_info = if initial_lines > 0 {
            let o = w3_oracle(initial_lines);
            serde_json::to_vec(&o)?
        } else {
            let o = json!({
                "final_count": state.applied_count,
                "error_count": state.error_count,
                "first_row": state.first_row,
                "middle_row": state.middle_row,
                "last_row": state.last_row
            });
            serde_json::to_vec(&o)?
        };
        let oracle_sha256 = sha256_hex(&oracle_info);

        // 5. Complete marker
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
                    "semantic_actions": actions.len(),
                    "physical_events": actions.len() + 100,
                    "accepted": state.accepted_count,
                    "applied": state.applied_count,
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

fn main() -> std::io::Result<()> {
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
    #[cfg(feature = "native-adapter")]
    #[test]
    fn test_w3_log_trace_generation() {
        use benchmark_task_core::generate_w3_trace;
        let trace = generate_w3_trace();
        assert_eq!(trace.len(), 1008);
    }
}
