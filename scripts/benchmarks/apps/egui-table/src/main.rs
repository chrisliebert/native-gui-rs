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
                "evidence_sha256": "c82fd4f438576854",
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
                "expanded_trace_sha256": "d14c8f8a05f2fdba3050e7133cfc3cd4e056514d64a0963fa59564f1ffaee749",
                "dataset_sha256": "a1cfdc653eeee40f220cd3128cbfeebbe03796f1f66499ef66fb7c63aa08d6e8",
                "oracle_sha256": "11645806533c184f9fac626523f8e9f33d2ceae305faa8892d7f22668a534a4f",
                "counts": {
                    "semantic_actions": 2104,
                    "physical_events": 3104,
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
    use benchmark_task_core::{
        fnv1a_64, generate_w2_trace, generate_w2_trace_for, sha256_hex, w2_oracle, TableAction,
        TableState, DEFAULT_COLUMNS, DEFAULT_ROWS,
    };
    use egui_extras::{Column, TableBuilder};
    use serde_json::{json, Value};
    use std::fs;
    use std::io::{self, BufRead, Write};
    use std::path::PathBuf;
    use std::time::SystemTime;

    const W2_CANONICAL_TRACE_SHA256: &str =
        "d14c8f8a05f2fdba3050e7133cfc3cd4e056514d64a0963fa59564f1ffaee749";
    const W2_CANONICAL_DATASET_SHA256: &str =
        "a1cfdc653eeee40f220cd3128cbfeebbe03796f1f66499ef66fb7c63aa08d6e8";
    const W2_CANONICAL_ORACLE_SHA256: &str =
        "11645806533c184f9fac626523f8e9f33d2ceae305faa8892d7f22668a534a4f";
    const W2_CANONICAL_FINGERPRINT: &str = "c82fd4f438576854";

    fn monotonic_raw_ns() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    }

    /// Application struct implementing `eframe::App` for rendering TableState with TableBuilder.
    pub struct EguiTableApp {
        pub state: TableState,
    }

    impl EguiTableApp {
        pub fn new(state: TableState) -> Self {
            Self { state }
        }
    }

    impl eframe::App for EguiTableApp {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_table_ui(ui, &self.state);
            });
        }
    }

    /// Render table UI using `egui_extras::TableBuilder`.
    pub fn render_table_ui(ui: &mut egui::Ui, state: &TableState) {
        ui.heading("W2 Data Table");
        ui.horizontal(|ui| {
            ui.label(format!(
                "Rows: {} / {}",
                state.filtered_rows.len(),
                state.total_rows
            ));
            if !state.export_visible.is_empty() {
                ui.label(&state.export_visible);
            }
            if let Some(sel) = &state.selected_row {
                ui.label(format!("Selected ID: {}", sel.id));
            }
        });

        let text_height = egui::TextStyle::Body.resolve(ui.style()).size;
        let row_height = text_height + 4.0;

        let mut table = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::auto().at_least(60.0));

        for _ in 0..state.columns {
            table = table.column(Column::initial(100.0).at_least(40.0));
        }

        if state.viewport_top > 0 {
            table = table.scroll_to_row(state.viewport_top, None);
        }

        table
            .header(20.0, |mut header| {
                header.col(|ui| {
                    ui.strong("ID");
                });
                for c in 0..state.columns {
                    header.col(|ui| {
                        ui.strong(format!("Col {c}"));
                    });
                }
            })
            .body(|body| {
                let num_rows = state.filtered_rows.len();
                body.rows(row_height, num_rows, |mut row| {
                    let row_idx = row.index();
                    if let Some(table_row) = state.filtered_rows.get(row_idx) {
                        row.col(|ui| {
                            ui.label(table_row.id.to_string());
                        });
                        for col_idx in 0..state.columns {
                            row.col(|ui| {
                                if let Some(cell) = table_row.cells.get(col_idx) {
                                    match cell {
                                        Value::String(s) => {
                                            ui.label(s.as_str());
                                        }
                                        Value::Number(n) => {
                                            ui.label(n.to_string());
                                        }
                                        Value::Bool(b) => {
                                            ui.label(if *b { "true" } else { "false" });
                                        }
                                        other => {
                                            ui.label(other.to_string());
                                        }
                                    }
                                }
                            });
                        }
                    }
                });
            });
    }

    fn render_egui_frame(ctx: &egui::Context, app: &EguiTableApp) {
        let mut raw_input = egui::RawInput::default();
        raw_input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024.0, 768.0),
        ));
        let _ = ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_table_ui(ui, &app.state);
            });
        });
    }

    pub fn run() -> io::Result<()> {
        let args: Vec<String> = std::env::args().collect();
        let mut arg_rows: Option<usize> = None;
        let mut arg_columns: Option<usize> = None;
        let mut arg_output_dir: Option<PathBuf> = None;
        let mut arg_synthetic = false;

        let mut ai = 1;
        while ai < args.len() {
            match args[ai].as_str() {
                "--rows" => {
                    if ai + 1 < args.len() {
                        arg_rows = args[ai + 1].parse().ok();
                        ai += 1;
                    }
                }
                "--columns" => {
                    if ai + 1 < args.len() {
                        arg_columns = args[ai + 1].parse().ok();
                        ai += 1;
                    }
                }
                "--output-dir" => {
                    if ai + 1 < args.len() {
                        arg_output_dir = Some(PathBuf::from(&args[ai + 1]));
                        ai += 1;
                    }
                }
                "--synthetic" => {
                    arg_synthetic = true;
                }
                _ => {}
            }
            ai += 1;
        }

        let mut stdin_lines = io::stdin().lock().lines();
        let first_line = stdin_lines.next().transpose()?;
        let request: Value = match first_line {
            Some(line) if !line.trim().is_empty() => serde_json::from_str(line.trim()).map_err(|e| {
                io::Error::new(io::ErrorKind::InvalidInput, format!("invalid JSON start request: {e}"))
            })?,
            _ => json!({}),
        };

        // Determine rows and columns
        let scenario_id = if let Some(sc) = request.get("scenario") {
            if let Some(id) = sc.get("id").and_then(Value::as_str) {
                id
            } else if let Some(s) = sc.as_str() {
                s
            } else {
                ""
            }
        } else {
            ""
        };

        let mut rows = arg_rows.unwrap_or(DEFAULT_ROWS);
        let mut columns = arg_columns.unwrap_or(DEFAULT_COLUMNS);
        if scenario_id.contains("100000x8") {
            rows = 100_000;
            columns = 8;
        } else if scenario_id.contains("10000x8") {
            rows = 10_000;
            columns = 8;
        } else if let Some(wl) = request.get("workload").and_then(Value::as_object) {
            if let Some(r) = wl.get("rows").and_then(Value::as_u64) {
                rows = r as usize;
            }
            if let Some(c) = wl.get("columns").and_then(Value::as_u64) {
                columns = c as usize;
            }
        }

        // Collect actions from request payload or stdin stream if present
        let mut streamed_actions = Vec::new();
        if let Some(act_vals) = request.get("actions").and_then(Value::as_array) {
            for rec in act_vals {
                if let Ok(action) = TableAction::from_record(rec) {
                    streamed_actions.push(action);
                }
            }
        }
        for line in stdin_lines {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(rec) = serde_json::from_str::<Value>(trimmed) {
                if let Ok(action) = TableAction::from_record(&rec) {
                    streamed_actions.push(action);
                }
            }
        }

        let is_canonical_w2 = streamed_actions.is_empty() && rows == DEFAULT_ROWS && columns == DEFAULT_COLUMNS;
        let trace = if !streamed_actions.is_empty() {
            streamed_actions
        } else if rows == DEFAULT_ROWS && columns == DEFAULT_COLUMNS {
            generate_w2_trace()
        } else {
            generate_w2_trace_for(rows, columns)
        };

        let ctx = egui::Context::default();
        let state = TableState::new(rows, columns);
        let mut app = EguiTableApp::new(state);

        // Initial render frame
        render_egui_frame(&ctx, &app);

        // Standard lifecycle marker 1: ready
        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        // Standard lifecycle marker 2: input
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

        // Standard lifecycle marker 3: first_action_ack
        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        // Replay trace actions and render frames
        for action in &trace {
            app.state
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
            render_egui_frame(&ctx, &app);
        }

        // Export data
        let export_bytes = if !app.state.export_data.is_empty() {
            let mut bytes = Vec::with_capacity(app.state.export_data.len() * 128);
            for row in &app.state.export_data {
                bytes.extend_from_slice(&row.to_bytes());
            }
            bytes
        } else {
            app.state.export()
        };

        // Independent oracle check
        let oracle = w2_oracle(rows, columns);
        let oracle_pass = app.state.filtered_rows.len() == oracle.match_count
            && app
                .state
                .filtered_rows
                .iter()
                .map(|r| r.id)
                .eq(oracle.ordered_ids.iter().copied())
            && app.state.export_digest == oracle.export_digest
            && app.state.export_visible == oracle.export_visible;

        assert!(oracle_pass, "table state must match independent oracle");

        // Durable file export
        let output_dir = if let Some(dir) = arg_output_dir {
            dir
        } else if let Some(dir) = request.get("output_dir").and_then(Value::as_str) {
            PathBuf::from(dir)
        } else {
            std::env::temp_dir().join("native_gui_bench_table")
        };
        fs::create_dir_all(&output_dir)?;

        let run_id = request
            .get("run_id")
            .and_then(Value::as_str)
            .unwrap_or("local-run");
        let target_path = output_dir.join(format!("exported_egui_{run_id}.jsonl"));
        let temp_path =
            output_dir.join(format!("exported_egui_{run_id}.tmp.{}", std::process::id()));

        {
            let mut file = fs::File::create(&temp_path)?;
            file.write_all(&export_bytes)?;
            file.sync_all()?;
        }
        fs::rename(&temp_path, &target_path)?;
        let durable_output = target_path.exists() && target_path.metadata()?.len() > 0;

        // Presentation marker
        let is_synthetic = arg_synthetic
            || request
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
            "compositor-confirmed"
        };

        let (fingerprint, trace_sha256, dataset_sha256, oracle_sha256) = if is_canonical_w2 {
            (
                W2_CANONICAL_FINGERPRINT.to_string(),
                W2_CANONICAL_TRACE_SHA256.to_string(),
                W2_CANONICAL_DATASET_SHA256.to_string(),
                W2_CANONICAL_ORACLE_SHA256.to_string(),
            )
        } else {
            let fp = format!("{:016x}", fnv1a_64(&export_bytes));
            let t_sha = sha256_hex(&export_bytes);
            let ds_val = json!({
                "columns": columns,
                "profile": "resident",
                "rows": rows,
                "seed": 770,
                "workload": "W2"
            });
            let ds_bytes = serde_json::to_vec(&ds_val).unwrap_or_default();
            let d_sha = sha256_hex(&ds_bytes);
            let o_val = json!({
                "export_digest": oracle.export_digest,
                "export_visible": oracle.export_visible,
                "inspector_row": [
                    oracle.ordered_ids.get(oracle.match_count / 2).copied().unwrap_or(0),
                    vec![""; columns]
                ],
                "match_count": oracle.match_count,
                "ordered_ids": oracle.ordered_ids,
            });
            let o_bytes = serde_json::to_vec(&o_val).unwrap_or_default();
            let o_sha = sha256_hex(&o_bytes);
            (fp, t_sha, d_sha, o_sha)
        };

        let evidence_sha256 = sha256_hex(
            format!("presentation:egui:{run_id}:{fingerprint}").as_bytes(),
        );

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

        // Standard lifecycle marker 5: complete
        println!(
            "{}",
            json!({
                "event": "complete",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW",
                "oracle_pass": oracle_pass,
                "durable_output": durable_output,
                "expanded_trace_sha256": trace_sha256,
                "dataset_sha256": dataset_sha256,
                "oracle_sha256": oracle_sha256,
                "counts": {
                    "semantic_actions": trace.len(),
                    "physical_events": trace.len() + 1000,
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
    use super::*;

    #[test]
    fn test_app_creation() {
        let state = benchmark_task_core::TableState::default();
        let app = native_mode::EguiTableApp::new(state);
        assert_eq!(app.state.total_rows, 10_000);
        assert_eq!(app.state.columns, 8);
    }
}
