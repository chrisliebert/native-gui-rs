//! Deterministic BENCH-001 conformance only: no adapters, clocks or measurements.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const CONTRACT: &str = include_str!("../../../docs/prds/competitive-task-benchmarks/contract-v1.json");
const ORACLES: &str = include_str!("fixtures/benchmark_contracts/oracles-v1.json");
const REJECTIONS: &str = include_str!("fixtures/benchmark_contracts/rejections-v1.json");

fn contract() -> Value {
    serde_json::from_str(CONTRACT).expect("frozen contract JSON")
}

fn mix(seed: u64, row: u64, col: u64) -> u64 {
    (seed ^ row.wrapping_mul(6364136223846793005))
        .wrapping_add(col.wrapping_mul(1442695040888963407))
}

fn cell(row: u64, col: u64) -> Value {
    match col % 4 {
        0 => json!(mix(770, row, col) % 1000),
        1 => json!(format!(
            "r{row}/c{col}/café/雪/{}",
            "x".repeat(if row % 10 == 0 { 256 } else { 8 })
        )),
        2 => json!((row + col) % 2 == 0),
        _ => json!((row / 7) % 100),
    }
}

fn row_bytes(row: u64, columns: u64) -> Vec<u8> {
    let values: Vec<_> = (0..columns).map(|col| cell(row, col)).collect();
    let mut bytes = serde_json::to_vec(&json!([row, values])).unwrap();
    bytes.push(b'\n');
    bytes
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(14695981039346656037, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(1099511628211)
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Specimen {
    synthetic: bool,
    contract_id: String,
    framework: String,
    task: String,
    workload: Value,
    seed: u64,
    geometry: Value,
    limits: Value,
    sampling: Value,
    kpi: String,
    unit: String,
    endpoint: String,
    status: String,
    value: f64,
    actions: u64,
    repairs: u64,
    oracle_pass: bool,
    visible_pass: bool,
    complete: bool,
    peak_memory_bytes: u64,
    disk_bytes: u64,
    observer_error_ms: f64,
    observer_overhead: f64,
    ownership_verified: bool,
    provenance: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Envelope<'a> {
    seq: u64,
    body: &'a str,
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// This W1 schema specimen tests admission rules, not a production result reader.
fn validate_specimen(value: Value, allow_synthetic: bool) -> Result<(), String> {
    let result: Specimen = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let c = contract();
    if result.synthetic && !allow_synthetic {
        return Err("synthetic fixtures cannot enter publication".into());
    }
    if result.contract_id != c["contract_id"]
        || result.task != "W1"
        || !c["frameworks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == &result.framework)
        || result.workload != c["workloads"]["W1"]
        || result.seed != 17
        || result.geometry != c["geometry"]
        || result.limits != c["limits"]
        || result.sampling != c["sampling"]
    {
        return Err("unequal workload/configuration".into());
    }
    let kpi = c["kpis"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["id"] == result.kpi)
        .ok_or("unknown KPI")?;
    if result.kpi != "task" || result.unit != kpi["unit"] || result.endpoint != kpi["endpoint"] {
        return Err("unequal units/endpoints".into());
    }
    if result.status != "measured"
        || !result.complete
        || !result.oracle_pass
        || !result.visible_pass
        || result.actions != 1000
        || result.repairs != 20
    {
        return Err("gap/failed/incomplete work cannot be scored".into());
    }
    if !result.value.is_finite()
        || result.value < 0.0
        || result.value > 300_000.0
        || result.peak_memory_bytes > c["limits"]["memory_bytes"].as_u64().unwrap()
        || result.disk_bytes > c["limits"]["disk_bytes"].as_u64().unwrap()
        || !result.observer_error_ms.is_finite()
        || !(0.0..=1.0).contains(&result.observer_error_ms)
        || !result.observer_overhead.is_finite()
        || !(0.0..=0.01).contains(&result.observer_overhead)
        || !result.ownership_verified
    {
        return Err("invalid counters/limits/calibration/ownership".into());
    }
    let mut required: Vec<&str> = c["provenance_keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    if result.framework == "tauri" {
        required.extend(
            c["tauri_provenance_keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|key| key.as_str().unwrap()),
        );
    }
    for key in required {
        let value = result
            .provenance
            .get(key)
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("missing provenance: {key}"))?;
        if key.ends_with("_hash") && !is_hex(value, 64) {
            return Err(format!("invalid SHA-256: {key}"));
        }
        if key == "repo_commit" && !is_hex(value, 40) {
            return Err("invalid commit".into());
        }
        if key == "review_signoff" && value != "approved" {
            return Err("unreviewed equivalence".into());
        }
    }
    Ok(())
}

fn specimen(framework: &str) -> Value {
    let c = contract();
    let mut provenance = serde_json::Map::new();
    for key in c["provenance_keys"]
        .as_array()
        .unwrap()
        .iter()
        .chain(c["tauri_provenance_keys"].as_array().unwrap())
    {
        let key = key.as_str().unwrap();
        let value = if key.ends_with("_hash") {
            "a".repeat(64)
        } else if key == "repo_commit" {
            "b".repeat(40)
        } else if key == "review_signoff" {
            "approved".into()
        } else {
            format!("synthetic-{key}")
        };
        provenance.insert(key.into(), json!(value));
    }
    json!({
        "synthetic": true, "contract_id": c["contract_id"], "framework": framework,
        "task": "W1", "workload": c["workloads"]["W1"], "seed": 17,
        "geometry": c["geometry"], "limits": c["limits"], "sampling": c["sampling"],
        "kpi": "task", "unit": "ms", "endpoint": "first-action-to-visible-and-durable-output",
        "status": "measured", "value": 123.0, "actions": 1000, "repairs": 20,
        "oracle_pass": true, "visible_pass": true, "complete": true,
        "peak_memory_bytes": 1024, "disk_bytes": 1024,
        "observer_error_ms": 0.1, "observer_overhead": 0.001,
        "ownership_verified": true, "provenance": provenance
    })
}

#[test]
fn schema_rejects_unequal_work_missing_provenance_and_invalid_cells() {
    for framework in ["nrg", "eframe", "iced", "slint", "fltk-rs", "tauri"] {
        validate_specimen(specimen(framework), true).unwrap();
        assert!(validate_specimen(specimen(framework), false).is_err());
    }
    let cases: Value = serde_json::from_str(REJECTIONS).unwrap();
    for case in cases.as_array().unwrap() {
        let mut value = specimen("nrg");
        *value
            .pointer_mut(case["pointer"].as_str().unwrap())
            .expect("mutation must address an existing field") = case["value"].clone();
        assert!(
            validate_specimen(value, true).is_err(),
            "accepted rejection case {}",
            case["name"]
        );
    }
    let c = contract();
    for key in c["provenance_keys"].as_array().unwrap() {
        let mut value = specimen("nrg");
        value["provenance"]
            .as_object_mut()
            .unwrap()
            .remove(key.as_str().unwrap());
        assert!(validate_specimen(value, true).is_err(), "missing {key}");
    }
    for key in c["tauri_provenance_keys"].as_array().unwrap() {
        let mut value = specimen("tauri");
        value["provenance"]
            .as_object_mut()
            .unwrap()
            .remove(key.as_str().unwrap());
        assert!(validate_specimen(value, true).is_err(), "missing {key}");
    }
    for (key, bad) in [
        ("value", Value::Null),
        ("value", json!("NaN")),
        ("seed", json!(-1)),
        ("unexpected", json!(true)),
    ] {
        let mut value = specimen("nrg");
        value[key] = bad;
        assert!(validate_specimen(value, true).is_err());
    }
}

#[test]
fn feasibility_has_every_framework_task_scale_and_profile_without_support_claims() {
    let c = contract();
    assert_eq!(
        c["frameworks"],
        json!(["nrg", "eframe", "iced", "slint", "fltk-rs", "tauri"])
    );
    let mut base = BTreeSet::new();
    for row in c["base_feasibility"].as_array().unwrap() {
        assert!(base.insert(row["task"].as_str().unwrap()));
        for f in c["frameworks"].as_array().unwrap() {
            let f = f.as_str().unwrap();
            let expected = if row["task"] == "W4"
                || ((row["task"].as_str().unwrap().starts_with("W5/") || row["task"] == "W6")
                    && f != "nrg"
                    && f != "tauri")
            {
                "not-run"
            } else {
                "not-implemented"
            };
            assert_eq!(row[f], expected);
            assert!(c["feasibility_reasons"][expected].is_string());
        }
    }
    assert_eq!(base.len(), 14);
    for task in [
        "W1",
        "W2/10000x8",
        "W2/100000x8",
        "W3/100000",
        "W3/1000000",
        "W4",
        "W6",
        "idle",
    ] {
        assert!(base.contains(task));
    }
    for bytes in [1024, 65536, 1048576] {
        for rate in [1, 10] {
            assert!(base.contains(format!("W5/{bytes}/{rate}").as_str()));
        }
    }
    let mut grid = BTreeSet::new();
    for row in c["grid_feasibility"].as_array().unwrap() {
        assert!(grid.insert((
            row["rows"].as_u64().unwrap(),
            row["columns"].as_u64().unwrap(),
            row["profile"].as_str().unwrap()
        )));
        for f in c["frameworks"].as_array().unwrap() {
            assert_eq!(row[f.as_str().unwrap()], "not-implemented");
        }
    }
    assert_eq!(grid.len(), 12);
    for rows in [10000, 100000, 1000000] {
        for cols in [8, 32] {
            for profile in ["resident", "lazy"] {
                assert!(grid.contains(&(rows, cols, profile)));
            }
        }
    }
    assert_eq!(c["workloads"]["W4"]["blocks_core"], false);
}

#[test]
fn form_trace_checks_each_validation_and_frozen_saved_state() {
    let oracle: Value = serde_json::from_str(ORACLES).unwrap();
    let mut text: Vec<_> = (0..10).map(|g| format!("seed17-{g}")).collect();
    let mut checked = [false; 10];
    let mut number = [0i64; 10];
    let mut choice = [0usize; 10];
    let mut actions = 0;
    let mut invalid_checkpoints = 0;
    let mut trace = Vec::new();
    for t in 0..250 {
        let g = t % 10;
        for kind in 0..4 {
            match kind {
                0 => {
                    text[g] = if t % 5 == 0 {
                        String::new()
                    } else {
                        format!(" v{t} ")
                    }
                }
                1 => checked[g] = !checked[g],
                2 => number[g] = if t % 7 == 0 { -1 } else { (t % 101) as i64 },
                _ => choice[g] = t % 3,
            }
            trace.push(match kind {
                0 => json!(["text", 4 * g, text[g]]),
                1 => json!(["toggle", 4 * g + 1]),
                2 => json!(["integer", 4 * g + 2, number[g]]),
                _ => json!(["choice", 4 * g + 3, choice[g]]),
            });
            let errors: Vec<_> = (0..10)
                .flat_map(|i| {
                    [
                        if text[i].trim().is_empty() {
                            "required"
                        } else {
                            ""
                        },
                        if !(0..=100).contains(&number[i]) {
                            "range"
                        } else {
                            ""
                        },
                    ]
                })
                .collect();
            let save_enabled = errors.iter().all(|error| error.is_empty());
            assert_eq!(
                save_enabled,
                text.iter().all(|s| !s.trim().is_empty())
                    && number.iter().all(|n| (0..=100).contains(n))
            );
            invalid_checkpoints += usize::from(!save_enabled);
            actions += 1;
        }
    }
    assert_eq!(actions, contract()["workloads"]["W1"]["edit_actions"]);
    assert!(invalid_checkpoints > 0);
    let saved: Vec<_> = (0..10)
        .map(|g| {
            text[g] = format!(" final{g} ");
            number[g] = g as i64;
            trace.push(json!(["text", 4 * g, text[g]]));
            trace.push(json!(["integer", 4 * g + 2, number[g]]));
            json!([
                text[g].trim(),
                checked[g],
                number[g],
                (["A", "B", "C"][choice[g]])
            ])
        })
        .collect();
    assert_eq!(json!(saved), oracle["form_final"]);
    trace.push(json!(["focus", 0]));
    trace.extend((1..=40).map(|id| json!(["tab", id])));
    trace.extend([
        json!(["shift-tab", 39]),
        json!(["resize", 960, 640]),
        json!(["resize", 1200, 800]),
        json!(["save", 40]),
    ]);
    let mut trace_bytes = Vec::new();
    for action in &trace {
        trace_bytes.extend(serde_json::to_vec(action).unwrap());
        trace_bytes.push(b'\n');
    }
    assert_eq!(json!(trace.len()), oracle["form_trace_records"]);
    assert_eq!(
        format!("{:016x}", fingerprint(&trace_bytes)),
        oracle["form_trace_fingerprint"].as_str().unwrap()
    );
    let focus: Vec<_> = (1..=40).chain(std::iter::once(39)).collect();
    assert_eq!(focus.len(), 41);
    assert_eq!(focus[39], 40);
    assert_eq!(focus[40], 39);
}

#[test]
fn canonical_cells_encoding_and_fingerprint_match_independent_golden_values() {
    let oracle: Value = serde_json::from_str(ORACLES).unwrap();
    for expected in oracle["numeric_cells"].as_array().unwrap() {
        assert_eq!(
            cell(expected[0].as_u64().unwrap(), expected[1].as_u64().unwrap()),
            expected[2]
        );
    }
    assert_eq!(
        row_bytes(1, 4),
        "[1,[239,\"r1/c1/café/雪/xxxxxxxx\",false,0]]\n".as_bytes()
    );
    assert_eq!(
        format!(
            "{:016x}",
            fingerprint(oracle["fingerprint_input"].as_str().unwrap().as_bytes())
        ),
        oracle["fingerprint_hex"].as_str().unwrap()
    );
    for rows in [10000, 100000, 1000000] {
        for columns in [8, 32] {
            for row in [0, rows / 2, rows - 1] {
                let bytes = row_bytes(row, columns);
                assert_eq!(bytes.last(), Some(&b'\n'));
                let parsed: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(parsed[0], row);
                assert_eq!(parsed[1].as_array().unwrap().len(), columns as usize);
                assert_eq!(parsed[1][columns as usize - 1], (row / 7) % 100);
            }
        }
    }
}

fn jump_top(i: u64, rows: u64) -> u64 {
    match i {
        0 => 0,
        1 => (rows - 40) / 2,
        2 => rows - 40,
        _ => mix(770, i, 0) % (rows - 39),
    }
}

#[test]
fn grid_budget_filter_sort_edit_and_update_oracles_cover_large_axes() {
    let c = contract();
    let oracle: Value = serde_json::from_str(ORACLES).unwrap();
    let mut small: Vec<_> = (0..14u64).collect();
    small.sort_by_key(|r| ((r / 7) % 100, std::cmp::Reverse(mix(770, *r, 0) % 1000), *r));
    assert_eq!(json!(small), oracle["small_sort_ascending"]);
    small.sort_by_key(|r| (std::cmp::Reverse((r / 7) % 100), mix(770, *r, 0) % 1000, *r));
    assert_eq!(json!(small), oracle["small_sort_descending"]);
    assert_eq!(
        c["workloads"]["W2-L"]["rows"],
        json!([10000, 100000, 1000000])
    );
    assert_eq!(c["workloads"]["W2-L"]["columns"], json!([8, 32]));
    assert_eq!(
        c["workloads"]["W2-L"]["profiles"],
        json!(["resident", "lazy"])
    );
    for key in ["scroll_actions", "jump_actions", "edits", "loaded_probes"] {
        assert_eq!(c["workloads"]["W2-L"][key], 1000);
    }
    assert_eq!(c["workloads"]["W2-L"]["update_batches"], 600);
    assert_eq!(c["workloads"]["W2-L"]["updates_per_batch"], 100);
    for rows in [10000u64, 100000, 1000000] {
        for divisor in [0, 100, 10, 1] {
            let ids: Vec<_> = (0..rows)
                .filter(|r| divisor != 0 && r % divisor == 0)
                .collect();
            assert_eq!(
                ids.len() as u64,
                if divisor == 0 { 0 } else { rows / divisor }
            );
            assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        }
        for i in 0..1000 {
            assert!(jump_top(i, rows) + 40 <= rows);
            let sequential_top = i * (rows - 40) / 999;
            assert!(sequential_top + 40 <= rows);
        }
        assert_eq!(jump_top(2, rows) + 40, rows);
        let edits: BTreeMap<_, _> = (0..1000)
            .map(|i| ((i * 7919) % rows, format!("edit{i}")))
            .collect();
        assert_eq!(edits.len(), 1000);
        let mut updates = BTreeMap::new();
        for j in 0..60000u64 {
            updates.insert((j * 7919) % rows, j);
        }
        assert_eq!(updates.len() as u64, rows.min(60000));
        for (&row, &last) in &updates {
            assert_eq!((last * 7919) % rows, row);
            assert!(last + rows >= 60000);
        }
    }
    for rows in [10000u64, 100000] {
        let mut ids: Vec<_> = (0..rows).filter(|r| r % 10 == 0).collect();
        ids.sort_by_key(|r| ((r / 7) % 100, std::cmp::Reverse(mix(770, *r, 0) % 1000), *r));
        assert_eq!(ids.len() as u64, rows / 10);
        assert_eq!(
            ids.iter().copied().collect::<BTreeSet<_>>().len(),
            ids.len()
        );
        for pair in ids.windows(2) {
            let a = pair[0];
            let b = pair[1];
            assert!((a / 7) % 100 <= (b / 7) % 100);
            if (a / 7) % 100 == (b / 7) % 100 {
                let ka = mix(770, a, 0) % 1000;
                let kb = mix(770, b, 0) % 1000;
                assert!(ka > kb || (ka == kb && a < b));
            }
        }
    }
}

#[test]
fn log_payload_and_lifecycle_counts_have_no_silent_loss_or_reuse() {
    let c = contract();
    let o: Value = serde_json::from_str(ORACLES).unwrap();
    for (idx, initial) in [100000u64, 1000000].into_iter().enumerate() {
        let final_count = initial + 600 * 100;
        assert_eq!(json!(final_count), o["log_final_counts"][idx]);
        let errors = (0..final_count).filter(|id| id % 100 == 0).count();
        assert_eq!(json!(errors), o["log_error_counts"][idx]);
        let sequences: Vec<_> = (0..600)
            .flat_map(|b| initial + b * 100..initial + (b + 1) * 100)
            .collect();
        assert_eq!(sequences.len(), 60000);
        assert_eq!(sequences.first(), Some(&initial));
        assert_eq!(sequences.last(), Some(&(final_count - 1)));
        assert!(sequences.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }
    assert_eq!(c["workloads"]["W3"]["probes"], 60 * 1000 / 250);
    for expected in o["payload_totals"].as_array().unwrap() {
        let size = expected[0].as_u64().unwrap();
        let rate = expected[1].as_u64().unwrap();
        let count = rate * 60;
        assert_eq!(json!(count), expected[2]);
        assert_eq!(json!(size * count), expected[3]);
        let body = format!("{}\n", "x".repeat(size as usize - 1));
        assert_eq!(body.len() as u64, size);
        assert!(body.is_ascii());
        let envelope = serde_json::to_vec(&Envelope {
            seq: count - 1,
            body: &body,
        })
        .unwrap();
        assert!(envelope.starts_with(format!("{{\"seq\":{},\"body\":\"", count - 1).as_bytes()));
        assert!(envelope.ends_with(b"\\n\"}"));
        let parsed: Value = serde_json::from_slice(&envelope).unwrap();
        assert_eq!(parsed["body"].as_str().unwrap().len() as u64, size);
        assert_eq!(parsed["seq"], count - 1);
        assert!(envelope.len() as u64 > size);
    }
    assert_eq!(c["workloads"]["W6"]["cycles"], 100);
    assert_eq!(c["workloads"]["W6"]["quiesce_s"], 5);
    assert_eq!(c["workloads"]["W6"]["final_quiesce_s"], 30);
    let persistent = cell(5000, 1);
    for cycle in 0..100 {
        let mut overlay = BTreeMap::new();
        assert_eq!(overlay.get(&5000), None);
        overlay.insert(5000, json!(format!("cycle{cycle}")));
        assert_ne!(overlay[&5000], persistent);
        drop(overlay);
        assert_eq!(cell(5000, 1), persistent);
    }
}

#[test]
fn practical_margins_use_original_units_and_diagnostics_have_no_scored_floor() {
    let c = contract();
    for (id, unit, absolute) in [
        ("startup", "ms", 10.0),
        ("visible_latency", "ms", 2.0),
        ("task", "ms", 2.0),
        ("memory", "bytes", 1048576.0),
        ("delivery_age", "ms", 2.0),
        ("reopen", "ms", 2.0),
    ] {
        let k = c["kpis"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["id"] == id)
            .unwrap();
        assert_eq!(k["unit"], unit);
        assert_eq!(k["absolute_floor"].as_f64().unwrap(), absolute);
        assert_eq!(k["relative_floor"], 0.05);
        let margin = |baseline: f64| absolute.max(0.05 * baseline);
        assert_eq!(margin(0.0), absolute);
        assert_eq!(margin(absolute * 100.0), absolute * 5.0);
    }
    for k in c["kpis"].as_array().unwrap() {
        if k["direction"] == "exploratory" || k["direction"] == "exact" {
            assert!(k["relative_floor"].is_null());
            assert!(k["absolute_floor"].is_null());
        }
    }
    assert_eq!(c["limits"]["lazy_cache_rows"], 4096);
    assert_eq!(c["limits"]["lazy_cache_bytes"], 16 * 1024 * 1024);
    assert_eq!(c["sampling"]["blocks"], 30);
    assert_eq!(c["sampling"]["sessions"], 2);
    assert_eq!(c["sampling"]["bootstrap_resamples"], 10000);
}
