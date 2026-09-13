//! Cross-process concurrency proof for the serialized backlog tools
//! (MCP-002): otherwise-identical agents racing through separate `ngrs-mcp`
//! processes must produce exactly one winner per claim and distinct ids per
//! append.
//!
//! These tests drive the real binary (`CARGO_BIN_EXE_ngrs-mcp`) against a
//! temporary repository, so they exercise the advisory lock, the atomic
//! write, and the verify-after-write path exactly as concurrent sessions do.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_ngrs-mcp")
}

fn temp_repo(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("ngrs-mcp-proc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("docs")).expect("docs dir");
    std::fs::write(
        root.join("docs").join("backlog.md"),
        "# Backlog\n\n\
         | ID | Priority | Item | Source | Status | Claimed by | Plan | Notes |\n\
         | --- | --- | --- | --- | --- | --- | --- | --- |\n\
         | B-001 | P1 | alpha | src | open | | | |\n\
         | B-002 | P1 | beta | src | open | | | |\n",
    )
    .expect("fixture");
    root
}

fn spawn_tool(root: &Path, tool: &str, arguments: &str) -> std::process::Child {
    Command::new(binary())
        .arg("--repo-root")
        .arg(root)
        .arg("--tool")
        .arg(tool)
        .arg(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn ngrs-mcp")
}

fn run_tool(root: &Path, tool: &str, arguments: &str) -> Output {
    Command::new(binary())
        .arg("--repo-root")
        .arg(root)
        .arg("--tool")
        .arg(tool)
        .arg(arguments)
        .stdin(Stdio::null())
        .output()
        .expect("run ngrs-mcp")
}

fn parse_stdout(output: &Output) -> serde_json::Value {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&text)
        .unwrap_or_else(|err| panic!("tool stdout must be JSON ({err}): {text}"))
}

#[test]
fn concurrent_process_claims_have_exactly_one_winner() {
    let root = temp_repo("claim-race");
    let children: Vec<_> = (0..6)
        .map(|worker| {
            let arguments = format!(
                r#"{{"id":"B-001","agent":"agent-{worker} 2026-09-13 04:0{worker} UTC"}}"#
            );
            spawn_tool(&root, "backlog_claim", &arguments)
        })
        .collect();

    let mut winners = Vec::new();
    for child in children {
        let output = child.wait_with_output().expect("wait");
        if output.status.success() {
            winners.push(parse_stdout(&output));
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr.contains("conflict"),
                "loser must report a typed conflict: {stderr}"
            );
            assert_eq!(output.status.code(), Some(2));
        }
    }
    assert_eq!(winners.len(), 1, "winners: {winners:?}");
    assert_eq!(winners[0]["claimed"], true);
    assert_eq!(winners[0]["id"], "B-001");

    // The table holds the winner and validates cleanly.
    let validate = run_tool(&root, "backlog_validate", "{}");
    assert!(validate.status.success(), "validate must succeed");
    let report = parse_stdout(&validate);
    assert_eq!(report["issue_count"], 0, "after race: {report}");
    assert_eq!(report["rows"], 2);

    let query = run_tool(&root, "backlog_query", r#"{"id":"B-001"}"#);
    let row = parse_stdout(&query);
    let claimed_by = row["rows"][0]["claimed_by"].as_str().expect("claimant");
    assert!(claimed_by.starts_with("agent-"), "claimant: {claimed_by}");
    assert!(
        claimed_by.contains("2026-09-13"),
        "claimant keeps the UTC stamp: {claimed_by}"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn concurrent_process_appends_allocate_distinct_ids() {
    let root = temp_repo("append-race");
    let children: Vec<_> = (0..5)
        .map(|worker| {
            let arguments = format!(
                r#"{{"priority":"P2","item":"worker {worker}","source":"process-race"}}"#
            );
            spawn_tool(&root, "backlog_append", &arguments)
        })
        .collect();

    let mut ids = Vec::new();
    for child in children {
        let output = child.wait_with_output().expect("wait");
        assert!(
            output.status.success(),
            "append must succeed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let payload = parse_stdout(&output);
        assert_eq!(payload["appended"], true);
        ids.push(payload["id"].as_str().expect("id").to_owned());
    }
    let total = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), total, "duplicate ids allocated across processes");
    assert_eq!(ids.first().map(String::as_str), Some("B-003"));

    let validate = run_tool(&root, "backlog_validate", "{}");
    let report = parse_stdout(&validate);
    assert_eq!(report["issue_count"], 0, "{report}");
    assert_eq!(report["rows"], 7);

    let text = std::fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
    let last = text
        .lines()
        .filter(|line| line.trim_start().starts_with("| B-"))
        .next_back()
        .unwrap();
    assert!(last.starts_with("| B-007 | P2 |"), "last row: {last}");

    let _ = std::fs::remove_dir_all(&root);
}
