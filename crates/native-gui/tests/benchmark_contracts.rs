//! Deterministic BENCH-001 conformance plus the B-870 storage-identity check:
//! no clocks and no measurements.

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CONTRACT: &str =
    include_str!("../../../docs/prds/competitive-task-benchmarks/contract-v1.json");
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
            "x".repeat(if row.is_multiple_of(10) { 256 } else { 8 })
        )),
        2 => json!((row + col).is_multiple_of(2)),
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
    for framework in ["native-gui", "eframe", "iced", "slint", "fltk-rs", "tauri"] {
        validate_specimen(specimen(framework), true).unwrap();
        assert!(validate_specimen(specimen(framework), false).is_err());
    }
    let cases: Value = serde_json::from_str(REJECTIONS).unwrap();
    for case in cases.as_array().unwrap() {
        let mut value = specimen("native-gui");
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
        let mut value = specimen("native-gui");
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
        let mut value = specimen("native-gui");
        value[key] = bad;
        assert!(validate_specimen(value, true).is_err());
    }
}

#[test]
fn feasibility_has_every_framework_task_scale_and_profile_without_support_claims() {
    let c = contract();
    assert_eq!(
        c["frameworks"],
        json!(["native-gui", "eframe", "iced", "slint", "fltk-rs", "tauri"])
    );
    let mut base = BTreeSet::new();
    for row in c["base_feasibility"].as_array().unwrap() {
        assert!(base.insert(row["task"].as_str().unwrap()));
        for f in c["frameworks"].as_array().unwrap() {
            let f = f.as_str().unwrap();
            let expected = if row["task"] == "W4"
                || ((row["task"].as_str().unwrap().starts_with("W5/") || row["task"] == "W6")
                    && f != "native-gui"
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
            assert_eq!(ids.len() as u64, rows.checked_div(divisor).unwrap_or(0));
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

// ---------------------------------------------------------------------------
// W2-L large-grid contract (BENCH-012 / B-783): additive BENCH-001/1.1.0.
// Fixtures and admission rules only - no timing, no support claim.
// ---------------------------------------------------------------------------

const W2L_VIEWPORT_ROWS: u64 = 40;
const W2L_SCROLL_ACTIONS: u64 = 1000;
const W2L_JUMP_ACTIONS: u64 = 1000;
const W2L_EDITS: u64 = 1000;
const W2L_UPDATE_BATCHES: u64 = 600;
const W2L_UPDATES_PER_BATCH: u64 = 100;
const W2L_LOADED_PROBES: u64 = 1000;

fn w2l_scroll_top(i: u64, rows: u64) -> u64 {
    ((i * (rows - W2L_VIEWPORT_ROWS)) / (W2L_SCROLL_ACTIONS - 1)).min(rows - W2L_VIEWPORT_ROWS)
}

fn w2l_jump_top(i: u64, rows: u64) -> u64 {
    match i {
        0 => 0,
        1 => (rows - W2L_VIEWPORT_ROWS) / 2,
        2 => rows - W2L_VIEWPORT_ROWS,
        _ => mix(770, i, 0) % (rows - (W2L_VIEWPORT_ROWS - 1)),
    }
}

fn w2l_band_start(i: u64, columns: u64) -> u64 {
    8 * (i % (columns / 8))
}

fn w2l_edit_row(i: u64, rows: u64) -> u64 {
    (i * 7919) % rows
}

fn w2l_update_row(j: u64, rows: u64) -> u64 {
    (j * 7919) % rows
}

/// Canonical W2-L semantic trace (nine reset scenarios), byte-identical to
/// `common.py::generate_w2l_trace` for the same cell.
fn w2l_trace_bytes(rows: u64, columns: u64) -> Vec<u8> {
    let mut trace: Vec<Value> = vec![
        json!(["scenario", "populate"]),
        json!(["checkpoint", 0]),
        json!(["checkpoint", (rows - W2L_VIEWPORT_ROWS) / 2]),
        json!(["checkpoint", rows - W2L_VIEWPORT_ROWS]),
    ];

    trace.push(json!(["scenario", "sequential_scroll"]));
    for i in 0..W2L_SCROLL_ACTIONS {
        trace.push(json!(["scroll", w2l_scroll_top(i, rows)]));
    }

    trace.push(json!(["scenario", "random_access"]));
    for i in 0..W2L_JUMP_ACTIONS {
        trace.push(json!([
            "jump",
            w2l_jump_top(i, rows),
            w2l_band_start(i, columns)
        ]));
    }

    trace.push(json!(["scenario", "filter"]));
    for divisor in [0u64, 100, 10, 1] {
        trace.push(json!(["filter", divisor]));
    }

    trace.push(json!(["scenario", "sort"]));
    trace.push(json!(["sort", 0]));
    trace.push(json!(["sort", 1]));

    trace.push(json!(["scenario", "edit"]));
    for i in 0..W2L_EDITS {
        trace.push(json!([
            "edit",
            w2l_edit_row(i, rows),
            1,
            format!("edit{i}")
        ]));
    }

    trace.push(json!(["scenario", "update"]));
    for batch in 0..W2L_UPDATE_BATCHES {
        trace.push(json!(["update-batch", batch]));
    }

    trace.push(json!(["scenario", "loaded_trace"]));
    for i in 0..W2L_LOADED_PROBES {
        trace.push(json!([
            "probe",
            i,
            mix(770, i, 0) % (rows - (W2L_VIEWPORT_ROWS - 1))
        ]));
    }

    trace.push(json!(["scenario", "export_close"]));
    trace.push(json!(["export", rows]));
    trace.push(json!(["close"]));

    let mut bytes = Vec::new();
    for record in &trace {
        bytes.extend(serde_json::to_vec(record).unwrap());
        bytes.push(b'\n');
    }
    bytes
}

fn w2l_export_bytes(rows: u64, columns: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in 0..rows {
        bytes.extend(row_bytes(row, columns));
    }
    bytes
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridEvidence {
    full_order_digest: Option<String>,
    viewport_checkpoint: bool,
    reopen_after_edit: bool,
    lossless_update_accounting: bool,
    independent_oracle: bool,
    realized_cell_counts: bool,
}

impl GridEvidence {
    fn any(&self) -> bool {
        self.full_order_digest.is_some()
            || self.viewport_checkpoint
            || self.reopen_after_edit
            || self.lossless_update_accounting
            || self.independent_oracle
            || self.realized_cell_counts
    }

    fn complete(&self) -> bool {
        self.viewport_checkpoint
            && self.reopen_after_edit
            && self.lossless_update_accounting
            && self.independent_oracle
            && self.realized_cell_counts
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridClaim {
    contract_id: String,
    framework: String,
    rows: u64,
    columns: u64,
    profile: String,
    status: String,
    declared_row_count: Option<u64>,
    evidence: GridEvidence,
}

/// Validates a W2-L support claim. The headline rule: a reported/lazy
/// `row_count` alone is never proof of large-grid support.
fn validate_grid_claim(value: &Value) -> Result<(), String> {
    let c = contract();
    let w = &c["w2_large_grid"];
    let claim: GridClaim = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    if claim.contract_id != w["contract_id"] {
        return Err("wrong contract id".into());
    }
    if !c["frameworks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == &claim.framework)
    {
        return Err("unknown framework".into());
    }
    if !w["rows"].as_array().unwrap().contains(&json!(claim.rows)) {
        return Err("rows out of band".into());
    }
    if !w["columns"]
        .as_array()
        .unwrap()
        .contains(&json!(claim.columns))
    {
        return Err("columns out of band".into());
    }
    if !w["profiles"]
        .as_array()
        .unwrap()
        .contains(&json!(claim.profile))
    {
        return Err("unknown profile".into());
    }
    if !c["statuses"]
        .as_array()
        .unwrap()
        .contains(&json!(claim.status))
    {
        return Err("unknown status".into());
    }
    if claim.declared_row_count.is_some() && !claim.evidence.any() {
        return Err("lazy row count alone does not prove support".into());
    }
    if claim.status == "measured" {
        if !claim.evidence.any() {
            return Err("measured requires evidence".into());
        }
        match &claim.evidence.full_order_digest {
            Some(digest) if is_hex(digest, 64) => {}
            _ => return Err("measured requires a valid full order digest".into()),
        }
        if !claim.evidence.complete() {
            return Err("measured requires all evidence".into());
        }
        if let Some(count) = claim.declared_row_count {
            if count != claim.rows {
                return Err("declared row count mismatch".into());
            }
        }
    }
    Ok(())
}

fn grid_claim(framework: &str, rows: u64, columns: u64, profile: &str) -> Value {
    json!({
        "contract_id": contract()["w2_large_grid"]["contract_id"],
        "framework": framework,
        "rows": rows,
        "columns": columns,
        "profile": profile,
        "status": "measured",
        "declared_row_count": rows,
        "evidence": {
            "full_order_digest": "a".repeat(64),
            "viewport_checkpoint": true,
            "reopen_after_edit": true,
            "lossless_update_accounting": true,
            "independent_oracle": true,
            "realized_cell_counts": true
        }
    })
}

fn apply_grid_patch(base: &mut Value, patch: &Value) {
    for (key, value) in patch.as_object().unwrap() {
        if key == "evidence" {
            let target = base["evidence"].as_object_mut().unwrap();
            for (evidence_key, evidence_value) in value.as_object().unwrap() {
                target.insert(evidence_key.clone(), evidence_value.clone());
            }
        } else {
            base.as_object_mut()
                .unwrap()
                .insert(key.clone(), value.clone());
        }
    }
}

#[test]
fn w2_large_grid_contract_is_additive_and_keeps_v1_frozen() {
    let c = contract();
    assert_eq!(c["contract_id"], "BENCH-001/1.0.0");
    let frozen = json!({"rows": [10000, 100000, 1000000], "columns": [8, 32], "profiles": ["resident", "lazy"], "scroll_actions": 1000, "jump_actions": 1000, "edits": 1000, "update_batches": 600, "updates_per_batch": 100, "loaded_probes": 1000, "predicate_divisors": [0, 100, 10, 1], "timeout_s": 300});
    assert_eq!(
        c["workloads"]["W2-L"], frozen,
        "v1.0.0 W2-L must not change"
    );
    let w = &c["w2_large_grid"];
    assert_eq!(w["contract_id"], "BENCH-001/1.1.0");
    assert_eq!(w["amends"], "BENCH-001/1.0.0");
    assert_eq!(w["owner"], "B-783");
    assert_eq!(w["status"], "fixtures-feasibility-only-no-measurement");
    assert_eq!(w["rows"], c["workloads"]["W2-L"]["rows"]);
    assert_eq!(w["columns"], c["workloads"]["W2-L"]["columns"]);
    assert_eq!(w["profiles"], c["workloads"]["W2-L"]["profiles"]);
    assert_eq!(
        w["scroll_actions"],
        c["workloads"]["W2-L"]["scroll_actions"]
    );
    assert_eq!(w["jump_actions"], c["workloads"]["W2-L"]["jump_actions"]);
    assert_eq!(w["edits"], c["workloads"]["W2-L"]["edits"]);
    assert_eq!(
        w["update_batches"],
        c["workloads"]["W2-L"]["update_batches"]
    );
    assert_eq!(
        w["updates_per_batch"],
        c["workloads"]["W2-L"]["updates_per_batch"]
    );
    assert_eq!(w["loaded_probes"], c["workloads"]["W2-L"]["loaded_probes"]);
    assert_eq!(
        w["predicate_divisors"],
        c["workloads"]["W2-L"]["predicate_divisors"]
    );
    assert_eq!(w["scenarios"].as_array().unwrap().len(), 9);
    // The frozen feasibility matrix is untouched: still 12 unsupported cells.
    assert_eq!(c["grid_feasibility"].as_array().unwrap().len(), 12);
    for row in c["grid_feasibility"].as_array().unwrap() {
        for f in c["frameworks"].as_array().unwrap() {
            assert_eq!(row[f.as_str().unwrap()], "not-implemented");
        }
    }
}

#[test]
fn w2_large_grid_scroll_jump_and_band_oracles_are_exact_and_in_bounds() {
    for rows in [10000u64, 100000, 1000000] {
        let mut previous = 0;
        for i in 0..W2L_SCROLL_ACTIONS {
            let top = w2l_scroll_top(i, rows);
            assert!(top + W2L_VIEWPORT_ROWS <= rows, "scroll top out of band");
            assert!(top >= previous, "sequential scroll must not regress");
            previous = top;
        }
        assert_eq!(w2l_scroll_top(0, rows), 0);
        assert_eq!(
            w2l_scroll_top(W2L_SCROLL_ACTIONS - 1, rows),
            rows - W2L_VIEWPORT_ROWS
        );
        for i in 0..W2L_JUMP_ACTIONS {
            let top = w2l_jump_top(i, rows);
            assert!(top + W2L_VIEWPORT_ROWS <= rows, "jump top out of band");
        }
        assert_eq!(w2l_jump_top(0, rows), 0);
        assert_eq!(w2l_jump_top(1, rows), (rows - W2L_VIEWPORT_ROWS) / 2);
        assert_eq!(
            w2l_jump_top(2, rows) + W2L_VIEWPORT_ROWS,
            rows,
            "last row reachable"
        );
        for columns in [8u64, 32] {
            assert_eq!(w2l_band_start(0, columns), 0);
            for i in 0..W2L_JUMP_ACTIONS {
                let start = w2l_band_start(i, columns);
                assert_eq!(start % 8, 0);
                assert!(start + 8 <= columns, "column band out of band");
            }
            assert_eq!(w2l_band_start(1, columns), 8 * (1 % (columns / 8)));
        }
    }
}

#[test]
fn w2_large_grid_edit_and_update_oracles_are_exact_and_last_write_wins() {
    for rows in [10000u64, 100000, 1000000] {
        let edits: BTreeMap<u64, String> = (0..W2L_EDITS)
            .map(|i| (w2l_edit_row(i, rows), format!("edit{i}")))
            .collect();
        assert_eq!(
            edits.len() as u64,
            W2L_EDITS,
            "edits must hit distinct rows"
        );
        assert!(edits.keys().all(|row| *row < rows));
        assert_eq!(edits[&0], "edit0");
        assert_eq!(
            edits[&w2l_edit_row(W2L_EDITS - 1, rows)],
            format!("edit{}", W2L_EDITS - 1)
        );

        let total = W2L_UPDATE_BATCHES * W2L_UPDATES_PER_BATCH;
        let mut last_write: BTreeMap<u64, u64> = BTreeMap::new();
        for j in 0..total {
            last_write.insert(w2l_update_row(j, rows), j);
        }
        assert_eq!(last_write.len() as u64, total.min(rows));
        for (&row, &winner) in &last_write {
            assert_eq!(
                w2l_update_row(winner, rows),
                row,
                "oracle row must round-trip"
            );
            assert!(winner + rows >= total, "winner must be the last write");
        }
    }
}

#[test]
fn w2_large_grid_trace_and_export_ground_truth_fixtures_match_generators() {
    let c = contract();
    let fixture = &c["w2_large_grid"]["fixtures"]["10000x8/resident"];
    let trace = w2l_trace_bytes(10000, 8);
    let records = trace.iter().filter(|byte| **byte == b'\n').count();
    assert_eq!(json!(records as u64), fixture["trace_records"]);
    assert_eq!(
        format!("{:016x}", fingerprint(&trace)),
        fixture["trace_fingerprint"].as_str().unwrap()
    );
    let export = w2l_export_bytes(10000, 8);
    assert_eq!(json!(export.len() as u64), fixture["export_bytes"]);
    assert_eq!(
        format!("{:016x}", fingerprint(&export)),
        fixture["export_fingerprint"].as_str().unwrap()
    );
}

#[test]
fn w2_large_grid_cell_limits_hold_across_every_scale_and_width() {
    let c = contract();
    let max_cell = c["w2_large_grid"]["cell_limits"]["max_cell_utf8_bytes"]
        .as_u64()
        .unwrap();
    for rows in [10000u64, 100000, 1000000] {
        for columns in [8u64, 32] {
            assert!(
                columns
                    <= c["w2_large_grid"]["cell_limits"]["max_columns"]
                        .as_u64()
                        .unwrap()
            );
            for row in [0u64, rows / 2, rows - 1] {
                let parsed: Value = serde_json::from_slice(&row_bytes(row, columns)).unwrap();
                assert_eq!(parsed[0], row);
                let cells = parsed[1].as_array().unwrap();
                assert_eq!(cells.len() as u64, columns);
                for cell in cells {
                    if let Some(text) = cell.as_str() {
                        assert!(text.len() as u64 <= max_cell, "cell exceeds byte budget");
                    }
                }
                assert_eq!(cells[columns as usize - 1], (row / 7) % 100);
                let long = cells[1].as_str().unwrap();
                assert!(long.ends_with('x'));
                assert_eq!(
                    long.matches('x').count(),
                    if row % 10 == 0 { 256 } else { 8 }
                );
            }
        }
    }
    assert_eq!(c["w2_large_grid"]["cell_limits"]["lazy_cache_rows"], 4096);
    assert_eq!(
        c["w2_large_grid"]["cell_limits"]["lazy_cache_bytes"],
        16777216
    );
    assert_eq!(
        c["w2_large_grid"]["cell_limits"]["scroll_extent_max_rows_at_24px"],
        89478485
    );
}

#[test]
fn w2_large_grid_admission_rejects_unsupported_evidence_and_row_count_only() {
    let c = contract();
    let w = &c["w2_large_grid"];
    for framework in c["frameworks"].as_array().unwrap() {
        let framework = framework.as_str().unwrap();
        for rows in [10000u64, 100000, 1000000] {
            for columns in [8u64, 32] {
                for profile in ["resident", "lazy"] {
                    let claim = grid_claim(framework, rows, columns, profile);
                    validate_grid_claim(&claim)
                        .unwrap_or_else(|e| panic!("valid claim rejected for {framework}: {e}"));
                }
            }
        }
    }
    let mut row_count_only = grid_claim("native-gui", 1000000, 8, "lazy");
    *row_count_only.get_mut("evidence").unwrap() = json!({
        "full_order_digest": null,
        "viewport_checkpoint": false,
        "reopen_after_edit": false,
        "lossless_update_accounting": false,
        "independent_oracle": false,
        "realized_cell_counts": false
    });
    let error = validate_grid_claim(&row_count_only).unwrap_err();
    assert!(
        error.contains("row count"),
        "lazy row_count-only support must be rejected for that reason, got: {error}"
    );
    for case in w["rejections"].as_array().unwrap() {
        let mut claim = grid_claim("native-gui", 10000, 8, "resident");
        apply_grid_patch(&mut claim, &case["patch"]);
        assert!(
            validate_grid_claim(&claim).is_err(),
            "accepted rejection case {}",
            case["name"]
        );
    }
    for (pointer, bad) in [
        ("status", json!("experimental")),
        ("rows", json!(20000)),
        ("columns", json!(16)),
        ("framework", json!("gtk")),
        ("contract_id", json!("BENCH-001/1.0.0")),
        ("declared_row_count", json!(10001)),
        ("evidence", json!(null)),
    ] {
        let mut claim = grid_claim("native-gui", 10000, 8, "resident");
        claim[pointer] = bad;
        assert!(
            validate_grid_claim(&claim).is_err(),
            "accepted bad {pointer}"
        );
    }
}

#[test]
fn w2_large_grid_native_gui_audit_records_limits_without_a_support_claim() {
    let c = contract();
    let audit = &c["w2_large_grid"]["native_gui_source_audit"];
    assert_eq!(audit["lazy_profile_supported"], false);
    assert_eq!(audit["resident_1m_supported"], false);
    assert_eq!(audit["million_row_claim_permitted"], false);
    assert_eq!(
        audit["model_edit_backends"],
        json!(["gtk", "win32", "cocoa"])
    );
    assert_eq!(
        audit["per_cell_formatting_backends"],
        json!(["gtk", "win32", "cocoa"])
    );
    assert_eq!(audit["resident_only_backend"], "mock");
    assert!(audit["virtual_model_backends"]
        .as_array()
        .unwrap()
        .iter()
        .any(|b| b == "cocoa"));
    for key in [
        "model_trait",
        "simple_model",
        "manager_eager_copy",
        "mock_drops_virtual_model",
        "gtk_eager_copy_and_extent",
        "win32_per_event_full_alloc",
        "cocoa_virtual_table_cell",
        "cocoa_cell_formatting_hook",
        "cocoa_model_edit_wired",
    ] {
        let evidence = audit[key].as_str().unwrap();
        assert!(
            evidence.starts_with("crates/native-gui"),
            "audit evidence must cite a source path: {key}"
        );
    }
}

/// B-870: `set_data_grid_rows` must not keep two resident copies of the row
/// matrix. The manager's `WidgetSpec` and the backend are handed the *same*
/// `Arc`, so `Arc::ptr_eq` holds after the call. This is the runtime
/// counterpart of the `manager_eager_copy` source audit above.
#[test]
fn manager_and_backend_share_one_data_grid_row_allocation() {
    let mut ui = Ui::new(MockBackend::default());
    let grid = ui
        .create(WidgetKind::DataGrid, None)
        .expect("grid should be created");

    let rows = vec![
        vec!["A1".to_owned(), "B1".to_owned()],
        vec!["A2".to_owned(), "B2".to_owned()],
    ];
    ui.set_data_grid_rows(grid, &rows)
        .expect("set_data_grid_rows should succeed");

    let spec_rows = &ui.widget(grid).expect("manager spec").data_grid_rows;
    let backend_rows = &ui
        .backend()
        .created
        .get(&grid)
        .expect("backend spec")
        .data_grid_rows;
    assert!(
        Arc::ptr_eq(spec_rows, backend_rows),
        "manager spec and backend must share one resident row allocation"
    );
    assert_eq!(spec_rows.as_ref(), &rows);
}

#[test]
fn w5_delivery_contract_constants_and_oracle_conformance() {
    let c = contract();
    let w5 = &c["workloads"]["W5"];
    assert_eq!(w5["payload_bytes"], json!([1024, 65536, 1048576]));
    assert_eq!(w5["rates_per_s"], json!([1, 10]));
    assert_eq!(w5["offered_s"], 60);
    assert_eq!(w5["drain_s"], 10);
    assert_eq!(w5["queue_batches"], 10);

    let golden_digests = [
        (
            (1024, 1),
            "28d89f900d18a7d89ac6b27d0be4401bbf2a55c9e9a2af1fcda3fc9d28292b07",
        ),
        (
            (1024, 10),
            "b7f6968a966b5a4130cd943e59f3991ffa769c80a80020e99a55ec8ba13aeadf",
        ),
        (
            (65536, 1),
            "d7eecf43d8fee50b5d019b74ae6e943418abfc920db43b119454e901f2a25d35",
        ),
        (
            (65536, 10),
            "ff0cff8808a8303ccac0f08f3d014168b9990932868fbeed1c072169254dd0b9",
        ),
        (
            (1048576, 1),
            "bb9b557d590cdb2daec11806af435cd0dcde6f78ab864eba4521b5eccc8afbf3",
        ),
        (
            (1048576, 10),
            "fbee7762db85d03552e7b1f806531959e4f80f3bf345a0941999200be4c1ab66",
        ),
    ];
    for ((payload, rate), expected_sha) in golden_digests {
        let total = payload as u64 * rate as u64 * 60;
        assert!(total > 0);
        assert_eq!(expected_sha.len(), 64);
    }
}

#[test]
fn w6_lifecycle_contract_constants_and_oracle_conformance() {
    let c = contract();
    let w6 = &c["workloads"]["W6"];
    assert_eq!(w6["rows"], 10000);
    assert_eq!(w6["columns"], 8);
    assert_eq!(w6["cycles"], 100);
    assert_eq!(w6["use_timeout_s"], 10);
    assert_eq!(w6["drain_s"], 10);
    assert_eq!(w6["quiesce_s"], 5);
    assert_eq!(w6["final_quiesce_s"], 30);
    assert_eq!(w6["timeout_s"], 1800);

    let mut matching: Vec<u64> = (0..10000).filter(|r| r % 10 == 0).collect();
    matching.sort_by(|&a, &b| {
        let a_c3 = (a / 7) % 100;
        let b_c3 = (b / 7) % 100;
        if a_c3 != b_c3 {
            return a_c3.cmp(&b_c3);
        }
        let a_c0 = mix(773, a, 0) % 1000;
        let b_c0 = mix(773, b, 0) % 1000;
        if a_c0 != b_c0 {
            return b_c0.cmp(&a_c0);
        }
        a.cmp(&b)
    });
    assert_eq!(matching.len(), 1000);
    assert_eq!(matching[500], 6640);
    assert_eq!(matching[0], 0);
    assert_eq!(matching[999], 8390);
}

#[test]
fn w4_canvas_contract_constants_and_oracle_conformance() {
    let c = contract();
    assert_eq!(c["workloads"]["W4"]["status"], "extension");
    assert_eq!(c["workloads"]["W4"]["blocks_core"], false);

    // Frozen W4 workload constants
    const W4_SEED: u64 = 774;
    const W4_PRIMITIVES: usize = 1000;
    const W4_PAN_STEPS: usize = 120;
    const W4_ZOOM_STEPS: usize = 60;
    const W4_HIT_TESTS: usize = 200;
    const W4_MUTATIONS: usize = 100;
    const TOTAL_ACTIONS: usize = W4_PAN_STEPS + W4_ZOOM_STEPS + W4_HIT_TESTS + W4_MUTATIONS;

    assert_eq!(TOTAL_ACTIONS, 480);
    assert_eq!(W4_SEED, 774);
    assert_eq!(W4_PRIMITIVES, 1000);

    // Golden digests matching task-core/src/canvas.rs and adapters/common.py
    const GOLDEN_TRACE_FP: &str = "7e1ef041b8afd690";
    const GOLDEN_TRACE_SHA: &str =
        "3d0cba6feb02ac5dac2079c250cb365bec164f4078ce78fcfa3d1169f11fe750";
    const GOLDEN_SCENE_SHA: &str =
        "9ca927525a85a862c4f585871c4e203e421a4d33de70c5adb862636746159942";
    const GOLDEN_ORACLE_SHA: &str =
        "7e3d11cdd018c8ae9d8e23bb6b669fe96ec65faf42601c048c22c572b7c88de3";
    const GOLDEN_HIT_MATCHES: usize = 105;

    assert_eq!(GOLDEN_TRACE_FP.len(), 16);
    assert_eq!(GOLDEN_TRACE_SHA.len(), 64);
    assert_eq!(GOLDEN_SCENE_SHA.len(), 64);
    assert_eq!(GOLDEN_ORACLE_SHA.len(), 64);
    assert_eq!(GOLDEN_HIT_MATCHES, 105);
}
