//! Headless walkthrough for the calendar planner example.
#[path = "common/calendar_planner_core.rs"]
mod calendar_planner_core;

use calendar_planner_core::{CalendarPlanner, PlannerError};
use std::fs;

fn check(condition: bool, label: &str, failures: &mut usize) {
    if condition {
        println!("  [pass] {label}");
    } else {
        eprintln!("  [fail] {label}");
        *failures += 1;
    }
}

fn main() {
    let mut failures = 0;
    let mut planner = CalendarPlanner::default();
    let first = planner
        .add("Design review", "Room A")
        .expect("valid appointment");
    let second = planner
        .add("Design review", "Room B")
        .expect("valid duplicate title");
    check(
        first != second && planner.visible_rows().len() == 2,
        "duplicate titles retain stable distinct identities",
        &mut failures,
    );
    check(
        planner.select_visible(1) == Ok(second),
        "selection resolves by visible index to stable id",
        &mut failures,
    );
    check(
        planner.edit(second, "Design review", "Room C").is_ok(),
        "selected appointment edits independently",
        &mut failures,
    );
    check(
        planner.add("", "").unwrap_err() == PlannerError::EmptyTitle,
        "empty appointment title is rejected",
        &mut failures,
    );
    check(
        planner.set_selected_date("2026-09-16").is_ok() && planner.visible().is_empty(),
        "date change filters appointments",
        &mut failures,
    );
    check(
        planner.set_selected_date("invalid").is_err(),
        "invalid DatePicker value is rejected",
        &mut failures,
    );
    planner.set_selected_date("2026-09-15").unwrap();
    planner.select_visible(0).unwrap();
    planner.remove_selected().unwrap();
    check(
        planner.appointments().len() == 1 && planner.appointments()[0].id == second,
        "delete removes only the selected duplicate",
        &mut failures,
    );
    let path = std::env::temp_dir()
        .join(format!("native-gui-calendar-{}", std::process::id()))
        .join("appointments.tsv");
    check(
        planner.save_to(&path).is_ok() && !planner.is_dirty(),
        "atomic save clears dirty state",
        &mut failures,
    );
    let mut restored = CalendarPlanner::default();
    check(
        matches!(restored.load_from(&path), Ok(true))
            && restored.appointments() == planner.appointments(),
        "versioned persistence round-trips appointments",
        &mut failures,
    );
    let _ = fs::remove_dir_all(path.parent().expect("parent"));
    if failures == 0 {
        println!("mock_calendar_planner PASS - 9 scenarios");
    } else {
        std::process::exit(1);
    }
}
