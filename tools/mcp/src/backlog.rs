//! Backlog coordination for the shared `docs/backlog.md` table (MCP-002).
//!
//! Markdown stays the source of truth: humans and agents keep reading and
//! diffing the same file, and every mutation here is serialized through an
//! advisory lock, re-read, schema-checked, written atomically (temporary
//! file plus rename), and verified by re-reading.
//!
//! Tools implemented here:
//!
//! - `query` — read side: rows filtered by id, status, priority, and limit.
//! - `validate` — CI-friendly structural checks (cell count, id shape,
//!   duplicate ids, vocabulary, claimant presence) with line-numbered issues.
//! - `claim` — open rows only; exactly one winner per row under the lock.
//! - `update` — status/plan/notes edits with the same serialization.
//! - `append` — next-free `B-nnn` allocation under the same lock.
//!
//! The advisory lock is a create-new lock file in the platform temporary
//! directory keyed by the canonical repository root, so independent local
//! processes (and threads) contend on the same file; locks abandoned by
//! crashed writers are taken over after [`LOCK_STALE_AFTER`]. Serialization
//! is best-effort across *machines* — the re-read/verify step after every
//! write catches a foreign writer that did not honor the lock.

use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::{optional_str, to_text, ToolError, ToolResult, DEFAULT_QUERY_LIMIT, MAX_QUERY_LIMIT};

/// Columns of the shared backlog table, in order:
/// `id | priority | item | source | status | claimed by | plan | notes`.
pub const EXPECTED_CELLS: usize = 8;
/// How long a writer waits for the advisory lock before failing.
pub const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
/// A lock file older than this is treated as abandoned and taken over.
pub const LOCK_STALE_AFTER: Duration = Duration::from_secs(30);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(25);
const STATUSES: [&str; 3] = ["open", "claimed", "done"];
const PRIORITIES: [&str; 4] = ["P0", "P1", "P2", "P3"];

/// Directory holding the planning docs (`backlog.md`, `backlog-archive.md`).
///
/// A `docs/backlog.md` inside `repo_root` always wins, and a root that is not
/// a Native GUI workspace checkout (no `tools/mcp`, such as a scratch fixture) never
/// uses the environment override, so tests cannot touch the real backlog. For
/// a checkout, `NATIVE_GUI_PLANNING_DIR` applies, then the sibling
/// `the-native-contract` checkout that holds the planning docs.
pub fn planning_dir(repo_root: &Path) -> PathBuf {
    planning_dir_with(repo_root, std::env::var_os("NATIVE_GUI_PLANNING_DIR"))
}

fn planning_dir_with(repo_root: &Path, override_dir: Option<std::ffi::OsString>) -> PathBuf {
    let local = repo_root.join("docs");
    if local.join("backlog.md").exists() || !repo_root.join("tools").join("mcp").exists() {
        return local;
    }
    if let Some(dir) = override_dir {
        return PathBuf::from(dir);
    }
    repo_root
        .parent()
        .map(|parent| parent.join("the-native-contract").join("native-gui-docs"))
        .unwrap_or(local)
}

/// Path of the shared backlog.
pub fn backlog_path(repo_root: &Path) -> PathBuf {
    planning_dir(repo_root).join("backlog.md")
}

/// Path of the archived backlog.
pub fn archive_backlog_path(repo_root: &Path) -> PathBuf {
    planning_dir(repo_root).join("backlog-archive.md")
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

/// Splits one markdown table row into cells with the same semantics as
/// `scripts/check_backlog.py::split_row_cells`:
///
/// - every unescaped `|` is a separator; `\|` is cell content and is kept
///   verbatim (escapes are not resolved, matching the hygiene checker's
///   reporting);
/// - cells are trimmed and the empty table boundaries are stripped, so a
///   well-formed row yields exactly [`EXPECTED_CELLS`] cells.
pub fn split_row_cells(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in line.trim().chars() {
        if escaped {
            current.push(ch);
            escaped = false;
        } else if ch == '\\' {
            current.push(ch);
            escaped = true;
        } else if ch == '|' {
            cells.push(std::mem::take(&mut current).trim().to_owned());
        } else {
            current.push(ch);
        }
    }
    cells.push(current.trim().to_owned());
    if cells.first().is_some_and(String::is_empty) {
        cells.remove(0);
    }
    if cells.last().is_some_and(String::is_empty) {
        cells.pop();
    }
    cells
}

/// True when the line is a backlog row candidate (`| B-...` after the
/// leading pipe), mirroring the query scan.
fn is_row_candidate(line: &str) -> bool {
    line.trim_start().starts_with("| B-")
}

fn is_table_divider(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('|') && (trimmed.contains("---") || trimmed.contains("-|-"))
}

/// Reads the `B-nnn` id off a row line, matching the checker's row regex
/// (`^\|\s*(B-\d{3,})\s*\|`). The digit run is at least three wide so the table
/// keeps working past `B-999`.
fn id_of(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix('|')?.trim_start();
    let digits = rest.strip_prefix("B-")?;
    let width = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if width < 3 {
        return None;
    }
    if !rest.get(2 + width..)?.trim_start().starts_with('|') {
        return None;
    }
    Some(rest[..2 + width].to_owned())
}

/// Validates a caller-supplied cell text: no line breaks, no raw pipes.
fn validate_cell_text(field: &str, value: &str) -> Result<(), ToolError> {
    if value.contains('\n') || value.contains('\r') {
        return Err(ToolError::InvalidArguments(format!(
            "{field} must not contain line breaks"
        )));
    }
    let mut escaped = false;
    for ch in value.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '|' => {
                return Err(ToolError::InvalidArguments(format!(
                    "{field} contains a raw pipe; escape it as \\| so the row keeps eight columns"
                )))
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_id(id: &str) -> Result<(), ToolError> {
    let shape_ok = id
        .strip_prefix("B-")
        .is_some_and(|digits| digits.len() >= 3 && digits.bytes().all(|b| b.is_ascii_digit()));
    if shape_ok {
        Ok(())
    } else {
        Err(ToolError::InvalidArguments(format!(
            "id must look like B-001 (got {id:?})"
        )))
    }
}

fn required_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str, ToolError> {
    match optional_str(arguments, key)? {
        Some(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(ToolError::InvalidArguments(format!(
            "{key} is required and must be a non-empty string"
        ))),
    }
}

fn format_row(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}

// ---------------------------------------------------------------------------
// Reading and validating
// ---------------------------------------------------------------------------

fn read_backlog(repo_root: &Path) -> Result<String, ToolError> {
    let path = backlog_path(repo_root);
    fs::read_to_string(&path)
        .map_err(|err| ToolError::Io(format!("read {}: {err}", path.display())))
}

/// Structural validation with line-numbered issues, mirroring the
/// `scripts/check_backlog.py` rule set (cell count, unique ids, vocabulary,
/// claimants on claimed rows) plus a soft warning for done rows without a
/// result note.
fn validate_table(text: &str) -> (usize, Vec<String>, Vec<String>) {
    let mut issues = Vec::new();
    let mut warnings = Vec::new();
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut rows = 0usize;

    for (index, line) in text.lines().enumerate() {
        if !is_row_candidate(line) {
            continue;
        }
        rows += 1;
        let number = index + 1;
        let cells = split_row_cells(line);
        let id = cells.first().cloned().unwrap_or_default();
        let label = if id.is_empty() {
            String::new()
        } else {
            format!(" ({id})")
        };
        if cells.len() != EXPECTED_CELLS {
            issues.push(format!(
                "line {number}{label}: expected {EXPECTED_CELLS} cells, found {}",
                cells.len()
            ));
            continue;
        }
        if validate_id(&id).is_err() {
            issues.push(format!("line {number}: invalid row id {id:?}"));
            continue;
        }
        let (_, priority, item, source, status, claimed, _plan, notes) = (
            &cells[0], &cells[1], &cells[2], &cells[3], &cells[4], &cells[5], &cells[6], &cells[7],
        );
        if item.is_empty() {
            issues.push(format!("line {number}{label}: empty item cell"));
        }
        if source.is_empty() {
            issues.push(format!("line {number}{label}: empty source cell"));
        }
        if !PRIORITIES.contains(&priority.as_str()) {
            issues.push(format!(
                "line {number}{label}: invalid priority {priority:?}"
            ));
        }
        if !STATUSES.contains(&status.as_str()) {
            issues.push(format!("line {number}{label}: invalid status {status:?}"));
        }
        if status == "claimed" && claimed.is_empty() {
            issues.push(format!(
                "line {number}{label}: claimed row without a claimant"
            ));
        }
        if status == "done" && notes.is_empty() {
            warnings.push(format!(
                "line {number}{label}: done row without a result note"
            ));
        }
        if let Some(first) = seen.get(&id) {
            issues.push(format!(
                "line {number}{label}: duplicate id (first seen on line {first})"
            ));
        } else {
            seen.insert(id, number);
        }
    }
    (rows, issues, warnings)
}

// ---------------------------------------------------------------------------
// Advisory lock
// ---------------------------------------------------------------------------

/// FNV-1a over the canonical backlog path identifies the lock file, so every
/// checkout that shares one planning backlog also shares its lock.
fn lock_path(repo_root: &Path) -> PathBuf {
    lock_path_for(&backlog_path(repo_root))
}

fn lock_path_for(backlog: &Path) -> PathBuf {
    let canonical = fs::canonicalize(backlog).unwrap_or_else(|_| {
        match (backlog.parent().map(fs::canonicalize), backlog.file_name()) {
            (Some(Ok(parent)), Some(name)) => parent.join(name),
            _ => backlog.to_path_buf(),
        }
    });
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in canonical.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    std::env::temp_dir().join(format!("native-gui-mcp-backlog-{hash:016x}.lock"))
}

struct LockGuard {
    path: PathBuf,
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn lock_is_stale(path: &Path) -> bool {
    match fs::metadata(path).and_then(|meta| meta.modified()) {
        Ok(modified) => SystemTime::now()
            .duration_since(modified)
            .map(|age| age > LOCK_STALE_AFTER)
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn acquire_lock(repo_root: &Path) -> Result<LockGuard, ToolError> {
    let path = lock_path(repo_root);
    let deadline = Instant::now() + LOCK_TIMEOUT;
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let _ = writeln!(file, "pid {}", std::process::id());
                return Ok(LockGuard { path });
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::AlreadyExists
                    || err.kind() == std::io::ErrorKind::PermissionDenied =>
            {
                if lock_is_stale(&path) {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                if Instant::now() >= deadline {
                    return Err(ToolError::Locked(format!(
                        "timed out after {}s waiting for {} (another writer holds the lock: {err})",
                        LOCK_TIMEOUT.as_secs(),
                        path.display()
                    )));
                }
                std::thread::sleep(LOCK_POLL_INTERVAL);
            }
            Err(err) => {
                return Err(ToolError::Io(format!(
                    "create lock {}: {err}",
                    path.display()
                )))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Atomic writes
// ---------------------------------------------------------------------------

fn atomic_write(path: &Path, text: &str) -> Result<(), ToolError> {
    let dir = path
        .parent()
        .ok_or_else(|| ToolError::Io("backlog path has no parent directory".to_owned()))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.subsec_nanos())
        .unwrap_or(0);
    let tmp = dir.join(format!(".backlog.md.tmp-{}-{nanos}", std::process::id()));
    let written = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })();
    if let Err(err) = written {
        let _ = fs::remove_file(&tmp);
        return Err(ToolError::Io(format!("write {}: {err}", tmp.display())));
    }
    // `fs::rename` replaces an existing destination on both Unix and
    // Windows, which is the atomicity this write protocol relies on.
    fs::rename(&tmp, path).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        ToolError::Io(format!(
            "rename {} -> {}: {err}",
            tmp.display(),
            path.display()
        ))
    })
}

/// Line-oriented edit session over the backlog text.
///
/// Splits with `split_inclusive('\n')` so every line keeps its exact
/// terminator (CRLF-safe) and untouched lines stay byte-identical.
struct EditSession {
    chunks: Vec<String>,
}

impl EditSession {
    fn new(text: &str) -> Self {
        Self {
            chunks: text.split_inclusive('\n').map(str::to_owned).collect(),
        }
    }

    /// Index of the chunk holding the row for `id`.
    fn find_row(&self, id: &str) -> Option<usize> {
        self.chunks
            .iter()
            .position(|chunk| id_of(chunk).as_deref() == Some(id))
    }

    /// Index of the last row chunk (the table's end), or the table header divider if empty.
    fn last_row(&self) -> Option<usize> {
        self.chunks
            .iter()
            .rposition(|chunk| is_row_candidate(chunk))
            .or_else(|| {
                self.chunks
                    .iter()
                    .rposition(|chunk| is_table_divider(chunk))
            })
    }

    fn cells(&self, index: usize) -> Vec<String> {
        split_row_cells(&self.chunks[index])
    }

    /// Replaces a row chunk, preserving its original line terminator.
    fn replace_row(&mut self, index: usize, cells: &[String]) {
        let terminator = terminator_of(&self.chunks[index]);
        self.chunks[index] = format!("{}{terminator}", format_row(cells));
    }

    /// Inserts a new row directly after `index`, matching its terminator
    /// style (or a bare `\n` when the anchor line has none).
    fn insert_row_after(&mut self, index: usize, cells: &[String]) {
        let terminator = match terminator_of(&self.chunks[index]) {
            "" => "\n".to_owned(),
            other => other.to_owned(),
        };
        self.chunks
            .insert(index + 1, format!("{}{terminator}", format_row(cells)));
    }

    fn into_text(self) -> String {
        self.chunks.concat()
    }
}

fn terminator_of(chunk: &str) -> &str {
    if chunk.ends_with("\r\n") {
        "\r\n"
    } else if chunk.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

fn max_row_number(text: &str) -> u32 {
    text.lines()
        .filter_map(id_of)
        .filter_map(|id| id[2..].parse::<u32>().ok())
        .max()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Tool: backlog_query (read side)
// ---------------------------------------------------------------------------

pub fn query(repo_root: &Path, arguments: &Value) -> ToolResult {
    let id_filter = optional_str(arguments, "id")?;
    let status_filter = optional_str(arguments, "status")?;
    let priority_filter = optional_str(arguments, "priority")?;

    if let Some(status) = status_filter {
        if !STATUSES.contains(&status) {
            return Err(ToolError::InvalidArguments(format!(
                "status must be one of open, claimed, done (got {status})"
            )));
        }
    }
    if let Some(priority) = priority_filter {
        if !PRIORITIES.contains(&priority) {
            return Err(ToolError::InvalidArguments(format!(
                "priority must be one of P0, P1, P2, P3 (got {priority})"
            )));
        }
    }

    let limit = match arguments.get("limit") {
        None => DEFAULT_QUERY_LIMIT,
        Some(value) => {
            let Some(limit) = value.as_u64() else {
                return Err(ToolError::InvalidArguments(
                    "limit must be an integer between 1 and 200".to_owned(),
                ));
            };
            if limit < 1 || limit as usize > MAX_QUERY_LIMIT {
                return Err(ToolError::InvalidArguments(format!(
                    "limit must be between 1 and {MAX_QUERY_LIMIT} (got {limit})"
                )));
            }
            limit as usize
        }
    };

    let text = read_backlog(repo_root)?;
    let mut rows = Vec::new();
    let mut malformed = 0usize;
    for line in text.lines() {
        if !is_row_candidate(line) {
            continue;
        }
        let cells = split_row_cells(line);
        // A well-formed row is exactly the eight table columns; anything
        // else means a separator shifted columns, so count it instead of
        // reading it wrong.
        if cells.len() != EXPECTED_CELLS {
            malformed += 1;
            continue;
        }
        let row = json!({
            "id": cells[0].as_str(),
            "priority": cells[1].as_str(),
            "status": cells[4].as_str(),
            "claimed_by": cells[5].as_str(),
            "item": cells[2].as_str(),
        });
        if id_filter.is_some_and(|want| want != row["id"].as_str().unwrap_or_default()) {
            continue;
        }
        if status_filter.is_some_and(|want| want != row["status"].as_str().unwrap_or_default()) {
            continue;
        }
        if priority_filter.is_some_and(|want| want != row["priority"].as_str().unwrap_or_default())
        {
            continue;
        }
        rows.push(row);
    }

    let matched = rows.len();
    rows.truncate(limit);
    to_text(&json!({
        "matched": matched,
        "returned": rows.len(),
        "limit": limit,
        "malformed_rows": malformed,
        "rows": rows,
    }))
}

// ---------------------------------------------------------------------------
// Tool: backlog_validate
// ---------------------------------------------------------------------------

pub fn validate(repo_root: &Path) -> ToolResult {
    let text = read_backlog(repo_root)?;
    let (rows, issues, warnings) = validate_table(&text);
    to_text(&json!({
        "rows": rows,
        "issue_count": issues.len(),
        "issues": issues,
        "warning_count": warnings.len(),
        "warnings": warnings,
    }))
}

// ---------------------------------------------------------------------------
// Tool: backlog_claim
// ---------------------------------------------------------------------------

pub fn claim(repo_root: &Path, arguments: &Value) -> ToolResult {
    let id = required_str(arguments, "id")?;
    validate_id(id)?;
    let agent = required_str(arguments, "agent")?;
    validate_cell_text("agent", agent)?;
    let plan = optional_str(arguments, "plan")?;
    if let Some(plan) = plan {
        validate_cell_text("plan", plan)?;
    }
    let expected_status = optional_str(arguments, "expected_status")?.unwrap_or("open");
    if !STATUSES.contains(&expected_status) {
        return Err(ToolError::InvalidArguments(format!(
            "expected_status must be one of open, claimed, done (got {expected_status})"
        )));
    }

    let _guard = acquire_lock(repo_root)?;
    let before = read_backlog(repo_root)?;
    let mut session = EditSession::new(&before);
    let Some(index) = session.find_row(id) else {
        return Err(ToolError::Conflict(format!(
            "no row {id} in docs/backlog.md"
        )));
    };
    let mut cells = session.cells(index);
    if cells.len() != EXPECTED_CELLS {
        return Err(ToolError::Conflict(format!(
            "row {id} is malformed ({} cells); run backlog_validate and repair it first",
            cells.len()
        )));
    }
    if cells[4] != expected_status {
        let holder = if cells[5].is_empty() {
            "-".to_owned()
        } else {
            cells[5].clone()
        };
        return Err(ToolError::Conflict(format!(
            "row {id} is {} (claimed by {holder}); expected {expected_status}",
            cells[4]
        )));
    }
    cells[4] = "claimed".to_owned();
    cells[5] = agent.trim().to_owned();
    if let Some(plan) = plan {
        cells[6] = plan.trim().to_owned();
    }
    session.replace_row(index, &cells);
    atomic_write(&backlog_path(repo_root), &session.into_text())?;

    // Verify-after-write while still holding the lock: if a writer that
    // ignored the lock raced us, the re-read shows it and the caller gets a
    // clean conflict instead of believing a claim it does not own.
    let after = read_backlog(repo_root)?;
    let Some(after_cells) = row_cells_of(&after, id) else {
        return Err(ToolError::Conflict(format!(
            "row {id} disappeared after our write; re-read and retry"
        )));
    };
    if after_cells.len() != EXPECTED_CELLS
        || after_cells[4] != "claimed"
        || after_cells[5] != agent.trim()
    {
        return Err(ToolError::Conflict(format!(
            "row {id} changed after our write; another writer won — re-read and retry"
        )));
    }
    to_text(&json!({
        "claimed": true,
        "id": id,
        "status": "claimed",
        "claimed_by": agent.trim(),
        "line": after
            .split_inclusive('\n')
            .position(|chunk| id_of(chunk).as_deref() == Some(id))
            .map(|index| index + 1),
    }))
}

fn row_cells_of(text: &str, id: &str) -> Option<Vec<String>> {
    text.split_inclusive('\n')
        .find(|chunk| id_of(chunk).as_deref() == Some(id))
        .map(split_row_cells)
}

// ---------------------------------------------------------------------------
// Tool: backlog_update
// ---------------------------------------------------------------------------

pub fn update(repo_root: &Path, arguments: &Value) -> ToolResult {
    let id = required_str(arguments, "id")?;
    validate_id(id)?;
    let status = optional_str(arguments, "status")?;
    let claimed_by = optional_str(arguments, "claimed_by")?;
    let plan = optional_str(arguments, "plan")?;
    let notes = optional_str(arguments, "notes")?;
    let append_notes = optional_str(arguments, "append_notes")?;

    if status.is_none()
        && claimed_by.is_none()
        && plan.is_none()
        && notes.is_none()
        && append_notes.is_none()
    {
        return Err(ToolError::InvalidArguments(
            "provide at least one of status, claimed_by, plan, notes, append_notes".to_owned(),
        ));
    }
    if let Some(status) = status {
        if !STATUSES.contains(&status) {
            return Err(ToolError::InvalidArguments(format!(
                "status must be one of open, claimed, done (got {status})"
            )));
        }
    }
    for (field, value) in [
        ("claimed_by", claimed_by),
        ("plan", plan),
        ("notes", notes),
        ("append_notes", append_notes),
    ] {
        if let Some(value) = value {
            validate_cell_text(field, value)?;
        }
    }

    let _guard = acquire_lock(repo_root)?;
    let before = read_backlog(repo_root)?;
    let mut session = EditSession::new(&before);
    let Some(index) = session.find_row(id) else {
        return Err(ToolError::Conflict(format!(
            "no row {id} in docs/backlog.md"
        )));
    };
    let mut cells = session.cells(index);
    if cells.len() != EXPECTED_CELLS {
        return Err(ToolError::Conflict(format!(
            "row {id} is malformed ({} cells); run backlog_validate and repair it first",
            cells.len()
        )));
    }

    let mut changes: Vec<&str> = Vec::new();
    if let Some(status) = status {
        if cells[4] != status {
            cells[4] = status.to_owned();
            changes.push("status");
        }
    }
    if let Some(claimed_by) = claimed_by {
        if cells[5] != claimed_by.trim() {
            cells[5] = claimed_by.trim().to_owned();
            changes.push("claimed_by");
        }
    }
    if let Some(plan) = plan {
        if cells[6] != plan.trim() {
            cells[6] = plan.trim().to_owned();
            changes.push("plan");
        }
    }
    if let Some(notes) = notes {
        if cells[7] != notes.trim() {
            cells[7] = notes.trim().to_owned();
            changes.push("notes");
        }
    }
    if let Some(append_notes) = append_notes {
        let appended = append_notes.trim();
        if !appended.is_empty() {
            if cells[7].is_empty() {
                cells[7] = appended.to_owned();
            } else {
                cells[7] = format!("{} {}", cells[7], appended);
            }
            changes.push("notes");
        }
    }
    if cells[4] == "claimed" && cells[5].is_empty() {
        return Err(ToolError::InvalidArguments(
            "claimed rows must carry a claimant; set claimed_by as well".to_owned(),
        ));
    }
    if changes.is_empty() {
        return to_text(&json!({
            "updated": false,
            "id": id,
            "changes": [],
            "note": "all requested values already match the row",
        }));
    }
    session.replace_row(index, &cells);
    atomic_write(&backlog_path(repo_root), &session.into_text())?;

    let after = read_backlog(repo_root)?;
    let Some(after_cells) = row_cells_of(&after, id) else {
        return Err(ToolError::Conflict(format!(
            "row {id} disappeared after our write; re-read and retry"
        )));
    };
    if after_cells != cells {
        return Err(ToolError::Conflict(format!(
            "row {id} changed after our write; another writer won — re-read and retry"
        )));
    }
    to_text(&json!({
        "updated": true,
        "id": id,
        "changes": changes,
        "status": after_cells[4].as_str(),
        "claimed_by": after_cells[5].as_str(),
    }))
}

// ---------------------------------------------------------------------------
// Tool: backlog_append
// ---------------------------------------------------------------------------

pub fn append(repo_root: &Path, arguments: &Value) -> ToolResult {
    let priority = required_str(arguments, "priority")?;
    if !PRIORITIES.contains(&priority) {
        return Err(ToolError::InvalidArguments(format!(
            "priority must be one of P0, P1, P2, P3 (got {priority})"
        )));
    }
    let item = required_str(arguments, "item")?;
    let source = required_str(arguments, "source")?;
    let plan = optional_str(arguments, "plan")?.unwrap_or("");
    let notes = optional_str(arguments, "notes")?.unwrap_or("");
    let status = optional_str(arguments, "status")?.unwrap_or("open");
    let claimed_by = optional_str(arguments, "claimed_by")?.unwrap_or("");
    if !STATUSES.contains(&status) {
        return Err(ToolError::InvalidArguments(format!(
            "status must be one of open, claimed, done (got {status})"
        )));
    }
    if status == "claimed" && claimed_by.trim().is_empty() {
        return Err(ToolError::InvalidArguments(
            "claimed rows must carry a claimant; provide claimed_by".to_owned(),
        ));
    }
    if status != "claimed" && !claimed_by.trim().is_empty() {
        return Err(ToolError::InvalidArguments(
            "claimed_by is only valid when status is claimed".to_owned(),
        ));
    }
    for (field, value) in [
        ("item", item),
        ("source", source),
        ("plan", plan),
        ("notes", notes),
        ("claimed_by", claimed_by),
    ] {
        validate_cell_text(field, value)?;
    }

    let _guard = acquire_lock(repo_root)?;
    let before = read_backlog(repo_root)?;
    let mut session = EditSession::new(&before);
    let Some(anchor) = session.last_row() else {
        return Err(ToolError::Conflict(
            "docs/backlog.md contains no rows to append after".to_owned(),
        ));
    };
    // Next-free allocation happens under the same lock as the write, so
    // concurrent appends cannot pick the same id.
    let archive_text = fs::read_to_string(archive_backlog_path(repo_root)).unwrap_or_default();
    let max_id = max_row_number(&before).max(max_row_number(&archive_text));
    let id = format!("B-{:03}", max_id + 1);
    let cells: Vec<String> = vec![
        id.clone(),
        priority.to_owned(),
        item.trim().to_owned(),
        source.trim().to_owned(),
        status.to_owned(),
        claimed_by.trim().to_owned(),
        plan.trim().to_owned(),
        notes.trim().to_owned(),
    ];
    session.insert_row_after(anchor, &cells);
    atomic_write(&backlog_path(repo_root), &session.into_text())?;

    let after = read_backlog(repo_root)?;
    let Some(after_cells) = row_cells_of(&after, &id) else {
        return Err(ToolError::Conflict(format!(
            "row {id} missing after our append; another writer may have allocated it — re-read and retry"
        )));
    };
    if after_cells != cells {
        return Err(ToolError::Conflict(format!(
            "row {id} changed after our append; another writer won — re-read and retry"
        )));
    }
    to_text(&json!({
        "appended": true,
        "id": id,
        "line": after
            .split_inclusive('\n')
            .position(|chunk| id_of(chunk).as_deref() == Some(id.as_str()))
            .map(|index| index + 1),
        "row": {
            "id": cells[0],
            "priority": cells[1],
            "status": cells[4],
            "claimed_by": cells[5],
            "item": cells[2],
        },
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn planning_override_never_applies_to_fixture_roots() {
        let base = std::env::temp_dir().join(format!("native-gui-mcp-plan-{}", std::process::id()));
        let fixture = base.join("fixture");
        let checkout = base.join("checkout");
        fs::create_dir_all(fixture.join("docs")).unwrap();
        fs::create_dir_all(checkout.join("tools").join("mcp")).unwrap();
        let over = Some(std::ffi::OsString::from("/planning"));
        assert_eq!(
            planning_dir_with(&fixture, over.clone()),
            fixture.join("docs")
        );
        assert_eq!(
            planning_dir_with(&checkout, over),
            PathBuf::from("/planning")
        );
        fs::write(fixture.join("docs").join("backlog.md"), "").unwrap();
        fs::create_dir_all(fixture.join("tools").join("mcp")).unwrap();
        let over = Some(std::ffi::OsString::from("/planning"));
        assert_eq!(planning_dir_with(&fixture, over), fixture.join("docs"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn lock_identity_follows_the_backlog_not_the_checkout() {
        let base = std::env::temp_dir().join(format!("native-gui-mcp-lock-{}", std::process::id()));
        let plan = base.join("plan");
        fs::create_dir_all(plan.join("sub")).unwrap();
        let direct = plan.join("backlog.md");
        let indirect = plan.join("sub").join("..").join("backlog.md");
        assert_eq!(lock_path_for(&direct), lock_path_for(&indirect));
        let _ = fs::remove_dir_all(&base);
    }

    use super::*;

    fn fixture(tag: &str, body: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "native-gui-mcp-backlog-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("docs")).expect("docs dir");
        fs::write(
            root.join("docs").join("backlog.md"),
            format!(
                "# Backlog\n\n| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n{body}"
            ),
        )
        .expect("fixture");
        root
    }

    fn payload(result: ToolResult) -> Value {
        let text = result.expect("tool call must succeed");
        serde_json::from_str(&text).expect("payload must be JSON")
    }

    fn err(result: ToolResult) -> ToolError {
        result.expect_err("tool call must fail")
    }

    #[test]
    fn escaped_pipes_stay_inside_cells() {
        let cells = split_row_cells("| B-1 | P1 | a \\| b | src | open | | | |");
        assert_eq!(cells.len(), 8);
        assert_eq!(cells[2], "a \\| b");
    }

    #[test]
    fn validate_reports_clean_tables_and_counts_rows() {
        let root = fixture(
            "validate-clean",
            "| B-001 | P1 | alpha | src | open | | | |\n| B-002 | P2 | beta | src | done | | | evidence |\n",
        );
        let report = payload(validate(&root));
        assert_eq!(report["rows"], 2);
        assert_eq!(report["issue_count"], 0, "issues: {report}");
        assert_eq!(report["warning_count"], 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_flags_malformed_duplicate_and_vocabulary_rows() {
        let root = fixture(
            "validate-bad",
            "| B-001 | P1 | shifted | src | open |\n\
             | B-002 | P9 | weird | src | open | | | |\n\
             | B-003 | P1 | claimed but anonymous | src | claimed | | | |\n\
             | B-004 | P1 | fine | src | done | | | |\n\
             | B-004 | P1 | duplicate | src | open | | | |\n",
        );
        let report = payload(validate(&root));
        assert_eq!(report["rows"], 5);
        let issues: Vec<&str> = report["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(report["issue_count"], issues.len());
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("expected 8 cells, found 5")),
            "{issues:?}"
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("invalid priority")),
            "{issues:?}"
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("claimed row without a claimant")),
            "{issues:?}"
        );
        assert!(
            issues.iter().any(|issue| issue.contains("duplicate id")),
            "{issues:?}"
        );
        let warnings: Vec<&str> = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("without a result note")),
            "{warnings:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn claim_flips_open_rows_and_verifies_the_winner() {
        let root = fixture("claim-basic", "| B-001 | P1 | alpha | src | open | | | |\n");
        let report = payload(claim(
            &root,
            &json!({
                "id": "B-001",
                "agent": "backlog-dev 2026-09-13 04:00 UTC",
                "plan": "do the thing",
            }),
        ));
        assert_eq!(report["claimed"], true);
        assert_eq!(report["claimed_by"], "backlog-dev 2026-09-13 04:00 UTC");

        let text = fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
        assert!(text.contains("| claimed | backlog-dev 2026-09-13 04:00 UTC | do the thing |"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn claim_rejects_rows_that_are_not_open() {
        let root = fixture(
            "claim-reject",
            "| B-001 | P1 | held | src | claimed | someone 2026-09-13 00:00 UTC | | |\n\
             | B-002 | P1 | finished | src | done | | | evidence |\n",
        );
        let held = err(claim(
            &root,
            &json!({ "id": "B-001", "agent": "agent 2026-09-13 04:00 UTC" }),
        ));
        assert!(matches!(held, ToolError::Conflict(_)), "{held:?}");
        assert!(held.message().contains("claimed by someone"));

        let done = err(claim(
            &root,
            &json!({ "id": "B-002", "agent": "agent 2026-09-13 04:00 UTC" }),
        ));
        assert!(matches!(done, ToolError::Conflict(_)), "{done:?}");

        let missing = err(claim(
            &root,
            &json!({ "id": "B-099", "agent": "agent 2026-09-13 04:00 UTC" }),
        ));
        assert!(matches!(missing, ToolError::Conflict(_)), "{missing:?}");

        let bad_shape = err(claim(&root, &json!({ "id": "B-01", "agent": "x" })));
        assert!(
            matches!(bad_shape, ToolError::InvalidArguments(_)),
            "{bad_shape:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn claim_race_has_exactly_one_winner_per_row() {
        let root = fixture(
            "claim-race",
            "| B-001 | P1 | alpha | src | open | | | |\n| B-002 | P1 | beta | src | open | | | |\n",
        );
        let results: Vec<(String, ToolResult)> = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for worker in 0..8 {
                let root = root.clone();
                handles.push(scope.spawn(move || {
                    let id = if worker % 2 == 0 { "B-001" } else { "B-002" };
                    let result = claim(
                        &root,
                        &json!({
                            "id": id,
                            "agent": format!("agent-{worker} 2026-09-13 04:0{worker} UTC"),
                        }),
                    );
                    (id.to_owned(), result)
                }));
            }
            handles
                .into_iter()
                .map(|handle| handle.join().expect("worker"))
                .collect()
        });

        for id in ["B-001", "B-002"] {
            let winners = results
                .iter()
                .filter(|(claimed, result)| claimed == id && result.is_ok())
                .count();
            let conflicts = results
                .iter()
                .filter(|(claimed, result)| {
                    claimed == id && matches!(result, Err(ToolError::Conflict(_)))
                })
                .count();
            assert_eq!(winners, 1, "row {id}: {results:?}");
            assert_eq!(conflicts, 3, "row {id}: {results:?}");
        }

        let text = fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
        let report = payload(validate(&root));
        assert_eq!(report["issue_count"], 0, "after race: {report}");
        for line in text.lines().filter(|line| is_row_candidate(line)) {
            let cells = split_row_cells(line);
            assert_eq!(cells[4], "claimed");
            assert!(cells[5].starts_with("agent-"), "{line}");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_edits_cells_and_appends_notes() {
        let root = fixture("update", "| B-001 | P1 | alpha | src | open | | | |\n");
        let first = payload(update(
            &root,
            &json!({
                "id": "B-001",
                "status": "done",
                "notes": "DONE 2026-09-13 04:00 UTC: shipped.",
                "plan": "plan text",
            }),
        ));
        assert_eq!(first["updated"], true);
        let changes: Vec<&str> = first["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(changes, vec!["status", "plan", "notes"]);

        let second = payload(update(
            &root,
            &json!({ "id": "B-001", "append_notes": "Verification: cargo test." }),
        ));
        assert_eq!(second["updated"], true);
        let text = fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
        assert!(
            text.contains("DONE 2026-09-13 04:00 UTC: shipped. Verification: cargo test."),
            "{text}"
        );

        let noop = payload(update(&root, &json!({ "id": "B-001", "status": "done" })));
        assert_eq!(noop["updated"], false);

        let empty = err(update(&root, &json!({ "id": "B-001" })));
        assert!(matches!(empty, ToolError::InvalidArguments(_)), "{empty:?}");

        let anonymous_claim = err(update(
            &root,
            &json!({ "id": "B-001", "status": "claimed" }),
        ));
        assert!(
            matches!(anonymous_claim, ToolError::InvalidArguments(_)),
            "{anonymous_claim:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_allocates_next_free_id_and_keeps_the_table_contiguous() {
        let root = fixture(
            "append",
            "| B-006 | P1 | six | src | open | | | |\n| B-007 | P2 | seven | src | open | | | |\n",
        );
        let report = payload(append(
            &root,
            &json!({
                "priority": "P1",
                "item": "new work",
                "source": "test",
                "plan": "plan",
            }),
        ));
        assert_eq!(report["appended"], true);
        assert_eq!(report["id"], "B-008");
        assert_eq!(report["row"]["status"], "open");

        let text = fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
        let last = text.lines().rfind(|line| is_row_candidate(line)).unwrap();
        assert!(
            last.starts_with("| B-008 | P1 | new work | test | open |"),
            "{last}"
        );
        let validate_report = payload(validate(&root));
        assert_eq!(validate_report["issue_count"], 0, "{validate_report}");
        assert_eq!(validate_report["rows"], 3);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_allocates_into_empty_table_with_archive() {
        let root = fixture(
            "append-empty",
            "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes |\n|---|---|---|---|---|---|---|---|\n",
        );
        let archive_dir = root.join("docs");
        fs::write(
            archive_dir.join("backlog-archive.md"),
            "| B-628 | P2 | item | src | done | | | note |\n",
        )
        .unwrap();

        let report = payload(append(
            &root,
            &json!({
                "priority": "P2",
                "item": "new after archive",
                "source": "test",
            }),
        ));
        assert_eq!(report["appended"], true);
        assert_eq!(report["id"], "B-629");

        let text = fs::read_to_string(root.join("docs").join("backlog.md")).unwrap();
        assert!(text.contains("| B-629 | P2 | new after archive | test | open |"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn append_race_allocates_distinct_ids() {
        let root = fixture("append-race", "| B-001 | P1 | seed | src | open | | | |\n");
        let results: Vec<ToolResult> = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for worker in 0..6 {
                let root = root.clone();
                handles.push(scope.spawn(move || {
                    append(
                        &root,
                        &json!({
                            "priority": "P2",
                            "item": format!("worker {worker}"),
                            "source": "race-test",
                        }),
                    )
                }));
            }
            handles
                .into_iter()
                .map(|handle| handle.join().expect("worker"))
                .collect()
        });
        let mut ids: Vec<String> = results
            .iter()
            .map(|result| {
                let payload = payload(result.clone());
                payload["id"].as_str().expect("id").to_owned()
            })
            .collect();
        let total = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), total, "duplicate ids allocated");
        assert_eq!(ids.first().map(String::as_str), Some("B-002"));

        let report = payload(validate(&root));
        assert_eq!(report["issue_count"], 0, "{report}");
        assert_eq!(report["rows"], 7);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn writes_reject_raw_pipes_and_line_breaks() {
        let root = fixture("cell-guard", "| B-001 | P1 | alpha | src | open | | | |\n");
        for arguments in [
            json!({ "priority": "P1", "item": "a | b", "source": "test" }),
            json!({ "priority": "P1", "item": "a\nb", "source": "test" }),
        ] {
            let failure = err(append(&root, &arguments));
            assert!(
                matches!(failure, ToolError::InvalidArguments(_)),
                "{arguments}: {failure:?}"
            );
            assert!(
                failure.message().contains("raw pipe") || failure.message().contains("line breaks"),
                "{failure:?}"
            );
        }
        // Escaped pipes stay legal.
        let escaped = payload(append(
            &root,
            &json!({
                "priority": "P1",
                "item": "use a \\| b carefully",
                "source": "test",
            }),
        ));
        assert_eq!(escaped["appended"], true);

        let bad_claim = err(update(&root, &json!({ "id": "B-001", "plan": "x | y" })));
        assert!(
            matches!(bad_claim, ToolError::InvalidArguments(_)),
            "{bad_claim:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn crlf_files_keep_their_line_endings_and_untouched_lines() {
        let root = fixture("crlf", "| B-001 | P1 | alpha | src | open | | | |\r\n");
        let path = root.join("docs").join("backlog.md");
        let original = fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
        fs::write(&path, &original).unwrap();

        claim(
            &root,
            &json!({ "id": "B-001", "agent": "agent 2026-09-13 04:00 UTC" }),
        )
        .expect("claim must succeed");

        let updated = fs::read_to_string(&path).unwrap();
        assert_eq!(
            updated.matches('\n').count(),
            updated.matches("\r\n").count(),
            "every newline must remain part of a CRLF pair"
        );
        assert_eq!(
            updated.matches("\r\n").count(),
            original.matches("\r\n").count()
        );
        let row = updated
            .lines()
            .find(|line| is_row_candidate(line))
            .expect("row");
        assert!(row.contains("claimed"), "{row}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn malformed_rows_are_refused_until_repaired() {
        let root = fixture("malformed", "| B-001 | P1 | short row | src | open |\n");
        let report = payload(validate(&root));
        assert_eq!(report["issue_count"], 1);
        let failure = err(claim(
            &root,
            &json!({ "id": "B-001", "agent": "agent 2026-09-13 04:00 UTC" }),
        ));
        // The row is found by id but its 5 cells cannot be edited safely, so
        // the claim is refused instead of being misread.
        assert!(matches!(failure, ToolError::Conflict(_)), "{failure:?}");
        let _ = fs::remove_dir_all(&root);
    }
}
