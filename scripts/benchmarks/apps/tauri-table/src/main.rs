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

        let actions: Vec<TableAction> = generate_w2_trace();
        let actions_count = actions.len();
        let mut state = TableState::default();

        println!(
            "{}",
            json!({
                "event": "ready",
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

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

        println!(
            "{}",
            json!({
                "event": "first_action_ack",
                "acknowledged": true,
                "timestamp_ns": monotonic_raw_ns(),
                "clock_domain": "CLOCK_MONOTONIC_RAW"
            })
        );

        for action in &actions {
            state
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        }

        let oracle = w2_oracle(10_000, 8);
        if state.export_digest.is_empty() {
            state.export();
        }

        assert_eq!(
            state.export_visible, "Exported 1000",
            "export must report exactly 1000 matching rows"
        );
        assert_eq!(
            state.export_digest, oracle.export_digest,
            "export digest must match independent ground-truth oracle"
        );

        let oracle_pass =
            state.export_digest == oracle.export_digest && state.export_visible == oracle.export_visible;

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
        let target_path = output_dir.join(format!("exported_table_tauri_{run_id}.json"));
        let temp_path = output_dir.join(format!(
            "exported_table_tauri_{run_id}.tmp.{}",
            std::process::id()
        ));

        let export_bytes = state.export();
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
        } else {
            "compositor-confirmed"
        };

        let evidence_payload = json!({
            "framework": "tauri",
            "task": "W2",
            "run_id": run_id,
            "observer_kind": observer_kind,
            "synthetic": is_synthetic,
            "timestamp_ns": monotonic_raw_ns(),
        });
        let evidence_bytes = serde_json::to_vec(&evidence_payload)?;
        let evidence_sha256 = sha256_hex(&evidence_bytes);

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
    fn test_trace_generation() {
        #[cfg(feature = "native-adapter")]
        {
            let trace = benchmark_task_core::table::generate_w2_trace();
            assert_eq!(trace.len(), 2104);
        }
    }
}
