//! BENCH-003 fixture-only protocol scaffold; no native Slint form is implemented.

use serde_json::json;
use std::io::{self, Write};

#[path = "../../fixture_admission.rs"]
mod fixture_admission;

fn main() -> io::Result<()> {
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
            "expanded_trace_sha256": "70c98dab16bca473016fe0f1fdb91785c5c9b5610708a59c1cdb97b9ce1531d9",
            "dataset_sha256": "6c972a5625663ef4e863ecbca40859b6ed12d78aeba76dea0a9497b2d003eeda",
            "oracle_sha256": "838fd798b3f35d5a0c2c45356d6009052ff01afc90e410177cc99e367aed9640",
            "counts": {
                "semantic_actions": 1065,
                "physical_events": 1100,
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
