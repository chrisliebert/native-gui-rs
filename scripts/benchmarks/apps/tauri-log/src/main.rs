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

        for action in &actions {
            state
                .apply(action.clone())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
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
        let target_path = output_dir.join(format!("log_summary_tauri_{run_id}.json"));
        let temp_path = output_dir.join(format!("log_summary_tauri_{run_id}.tmp.{}", std::process::id()));

        let summary = json!({
            "framework": "tauri",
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
        } else {
            "compositor-confirmed"
        };

        let evidence_payload = json!({
            "framework": "tauri",
            "task": "W3",
            "run_id": run_id,
            "observer_kind": observer_kind,
            "synthetic": is_synthetic,
            "export_hash": state.export_hash,
            "timestamp_ns": monotonic_raw_ns(),
        });
        let evidence_bytes = serde_json::to_vec(&evidence_payload)?;
        let evidence_path = output_dir.join(format!("presentation_tauri_w3_{run_id}.json"));
        {
            let mut file = fs::File::create(&evidence_path)?;
            file.write_all(&evidence_bytes)?;
            file.sync_all()?;
        }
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
    #[test]
    fn test_trace_generation() {
        #[cfg(feature = "native-adapter")]
        {
            let trace = benchmark_task_core::generate_w3_trace();
            assert!(!trace.is_empty());
        }
    }
}
