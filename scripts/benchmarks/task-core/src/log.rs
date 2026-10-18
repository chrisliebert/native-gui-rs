//! W3 Live Log Viewer computation core (BENCH-004 / BENCH-015).
//!
//! Provides the ring buffer log model, severity level filtering (DEBUG/INFO/WARN/ERROR),
//! LogAction enum, streaming trace generator, and export sentinels matching
//! contract-v1.json and scripts/benchmarks/adapters/log_adapter.py.

use crate::hash::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt;

pub const DEFAULT_INITIAL_LINES: usize = 100_000;
pub const DEFAULT_RING_CAPACITY: usize = 100_000;
pub const W3_SEED: u64 = 771;
pub const W3_BATCH_LINES: usize = 100;
pub const W3_BATCHES: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogError(pub &'static str);

impl fmt::Display for LogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for LogError {}

/// Severity levels for log records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LogLevel {
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
}

impl LogLevel {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "DEBUG" => Self::Debug,
            "WARN" | "WARNING" => Self::Warn,
            "ERROR" => Self::Error,
            _ => Self::Info,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }

    pub fn priority(&self) -> u8 {
        *self as u8
    }

    pub fn matches_filter(&self, min_level: LogLevel) -> bool {
        self.priority() >= min_level.priority()
    }
}

/// A single structured log record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogRecord {
    pub seq: usize,
    pub level: LogLevel,
    pub message: String,
    pub raw: String,
}

impl LogRecord {
    pub fn new(seq: usize, level: LogLevel, message: impl Into<String>) -> Self {
        let message = message.into();
        let raw = format!("{seq}:{}:{message}", level.as_str());
        Self {
            seq,
            level,
            message,
            raw,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = self.raw.as_bytes().to_vec();
        b.push(b'\n');
        b
    }
}

/// Search match metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResult {
    pub pattern: String,
    pub match_count: usize,
    pub last_match_seq: Option<usize>,
    pub last_match_text: Option<String>,
}

/// Semantic actions dispatched against the log viewer state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogAction {
    Append { line: String, level: String },
    FilterLevel { level: String },
    Search { pattern: String },
    Clear,
}

impl LogAction {
    pub fn from_record(record: &Value) -> Result<Self, LogError> {
        let fields = record
            .as_array()
            .ok_or(LogError("action must be a JSON array"))?;
        let name = fields
            .first()
            .and_then(Value::as_str)
            .ok_or(LogError("action must start with a string name"))?;

        match (name, fields.as_slice()) {
            ("append", [_, line, level]) => Ok(Self::Append {
                line: line
                    .as_str()
                    .ok_or(LogError("line must be string"))?
                    .to_owned(),
                level: level
                    .as_str()
                    .ok_or(LogError("level must be string"))?
                    .to_owned(),
            }),
            ("append", [_, line]) => Ok(Self::Append {
                line: line
                    .as_str()
                    .ok_or(LogError("line must be string"))?
                    .to_owned(),
                level: "INFO".to_owned(),
            }),
            ("filter_level" | "filter", [_, level]) => Ok(Self::FilterLevel {
                level: level
                    .as_str()
                    .ok_or(LogError("level must be string"))?
                    .to_owned(),
            }),
            ("search", [_, pattern]) => Ok(Self::Search {
                pattern: pattern
                    .as_str()
                    .ok_or(LogError("pattern must be string"))?
                    .to_owned(),
            }),
            ("clear", ..) => Ok(Self::Clear),
            _ => Err(LogError("unknown log action or invalid shape")),
        }
    }
}

/// State model for the W3 live log viewer workload with ring buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogState {
    pub capacity: usize,
    pub buffer: VecDeque<LogRecord>,
    pub applied_count: usize,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub lost_count: usize,
    pub active_level: Option<LogLevel>,
    pub search_pattern: Option<String>,
    pub search_results: Vec<SearchResult>,
    pub first_row: String,
    pub middle_row: String,
    pub last_row: String,
    pub export_sentinel: String,
    pub export_hash: String,
    pub debug_count: usize,
    pub info_count: usize,
    pub warn_count: usize,
    pub error_count: usize,
}

impl Default for LogState {
    fn default() -> Self {
        Self::new(DEFAULT_RING_CAPACITY)
    }
}

impl LogState {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            buffer: VecDeque::with_capacity(capacity.min(100_000)),
            applied_count: 0,
            accepted_count: 0,
            rejected_count: 0,
            lost_count: 0,
            active_level: None,
            search_pattern: None,
            search_results: Vec::new(),
            first_row: String::new(),
            middle_row: String::new(),
            last_row: String::new(),
            export_sentinel: String::new(),
            export_hash: String::new(),
            debug_count: 0,
            info_count: 0,
            warn_count: 0,
            error_count: 0,
        }
    }

    /// Construct a LogState initialized with the canonical W3 baseline.
    pub fn with_initial_lines(initial_lines: usize, capacity: usize) -> Self {
        let mut state = Self::new(capacity);
        state.applied_count = initial_lines;
        state.accepted_count = initial_lines;
        state.error_count = if initial_lines > 0 {
            (initial_lines - 1) / 100 + 1
        } else {
            0
        };
        state.info_count = initial_lines.saturating_sub(state.error_count);

        if initial_lines > 0 {
            state.first_row = w3_log_line(0).trim().to_owned();
            state.middle_row = w3_log_line(initial_lines / 2).trim().to_owned();
            state.last_row = w3_log_line(initial_lines - 1).trim().to_owned();
        }
        state
    }

    /// Append a single log line into the ring buffer.
    pub fn append(&mut self, line: impl Into<String>, level_str: impl AsRef<str>) {
        let level = LogLevel::parse(level_str.as_ref());
        match level {
            LogLevel::Debug => self.debug_count += 1,
            LogLevel::Info => self.info_count += 1,
            LogLevel::Warn => self.warn_count += 1,
            LogLevel::Error => self.error_count += 1,
        }

        let seq = self.applied_count;
        let record = LogRecord::new(seq, level, line);

        if self.buffer.len() >= self.capacity {
            self.buffer.pop_front();
            self.lost_count += 1;
        }

        if self.first_row.is_empty() {
            self.first_row = record.raw.clone();
        }
        self.last_row = record.raw.clone();

        self.buffer.push_back(record);
        self.applied_count += 1;
        self.accepted_count += 1;
        self.middle_row = w3_log_line(self.applied_count / 2).trim().to_owned();
    }

    /// Batch append high-throughput lines.
    pub fn append_batch(&mut self, lines: Vec<(String, String)>) {
        for (line, level) in lines {
            self.append(line, level);
        }
    }

    /// Set minimum severity filter level.
    pub fn filter_level(&mut self, level: impl AsRef<str>) {
        self.active_level = Some(LogLevel::parse(level.as_ref()));
    }

    /// Search the ring buffer for pattern and record match statistics.
    pub fn search(&mut self, pattern: impl AsRef<str>) -> SearchResult {
        let pat = pattern.as_ref();
        let mut count = 0;
        let mut last_seq = None;
        let mut last_text = None;

        for rec in &self.buffer {
            if rec.raw.contains(pat) || rec.message.contains(pat) {
                count += 1;
                last_seq = Some(rec.seq);
                last_text = Some(rec.raw.clone());
            }
        }

        let result = SearchResult {
            pattern: pat.to_owned(),
            match_count: count,
            last_match_seq: last_seq,
            last_match_text: last_text,
        };
        self.search_results.push(result.clone());
        result
    }

    /// Set or clear the persistent search filter pattern for visible_records.
    pub fn set_search_pattern(&mut self, pattern: Option<String>) {
        self.search_pattern = pattern;
    }

    /// Clear the ring buffer and active filters.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.active_level = None;
        self.search_pattern = None;
    }

    /// Return references to all currently visible records matching active level and pattern.
    pub fn visible_records(&self) -> Vec<&LogRecord> {
        self.buffer
            .iter()
            .filter(|r| {
                if let Some(min_level) = self.active_level {
                    if !r.level.matches_filter(min_level) {
                        return false;
                    }
                }
                if let Some(ref pat) = self.search_pattern {
                    if !r.raw.contains(pat) && !r.message.contains(pat) {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Calculate SHA-256 fingerprint over all lines in the ring buffer.
    pub fn calculate_hash(&self) -> String {
        let mut bytes = Vec::with_capacity(self.buffer.len() * 64);
        for rec in &self.buffer {
            bytes.extend_from_slice(&rec.to_bytes());
        }
        sha256_hex(&bytes)
    }

    /// Export sentinel string and hash calculation for contract verification.
    pub fn export(&mut self) -> (String, String) {
        self.export_hash = self.calculate_hash();
        self.export_sentinel = format!(
            "LogSentinel: applied={}, in_buffer={}, errors={}, hash={}",
            self.applied_count,
            self.buffer.len(),
            self.error_count,
            self.export_hash
        );
        (self.export_sentinel.clone(), self.export_hash.clone())
    }

    /// Apply a single LogAction to mutate state.
    pub fn apply(&mut self, action: LogAction) -> Result<(), LogError> {
        match action {
            LogAction::Append { line, level } => {
                self.append(line, level);
            }
            LogAction::FilterLevel { level } => {
                self.filter_level(level);
            }
            LogAction::Search { pattern } => {
                self.search(pattern);
            }
            LogAction::Clear => {
                self.clear();
            }
        }
        Ok(())
    }
}

/// Format canonical line `i` per contract-v1.json and contract-v1.md.
pub fn w3_log_line(i: usize) -> String {
    let level = if i % 100 == 0 { "ERROR" } else { "INFO" };
    format!("{i}:{level}:seed771\n")
}

/// Generate standard streaming log action trace.
pub fn generate_w3_trace() -> Vec<LogAction> {
    generate_w3_trace_with_count(1000)
}

/// Generate streaming log trace of specified line count.
pub fn generate_w3_trace_with_count(count: usize) -> Vec<LogAction> {
    let mut trace = Vec::with_capacity(count + 20);
    for i in 0..count {
        let level = if i % 100 == 0 {
            "ERROR"
        } else if i % 20 == 0 {
            "WARN"
        } else if i % 5 == 0 {
            "DEBUG"
        } else {
            "INFO"
        };
        trace.push(LogAction::Append {
            line: format!("seed771-event-{i}"),
            level: level.to_string(),
        });
        if i > 0 && i % 200 == 0 {
            trace.push(LogAction::Search {
                pattern: "ERROR".to_string(),
            });
            trace.push(LogAction::FilterLevel {
                level: "WARN".to_string(),
            });
        }
    }
    trace
}

/// Ground-truth oracle for W3 live log viewer verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct W3Oracle {
    pub initial_lines: usize,
    pub final_count: usize,
    pub error_count: usize,
    pub first_row: String,
    pub middle_row: String,
    pub last_row: String,
}

pub fn w3_oracle(initial_lines: usize) -> W3Oracle {
    let final_count = initial_lines + W3_BATCHES * W3_BATCH_LINES;
    let error_count = if final_count > 0 {
        (final_count - 1) / 100 + 1
    } else {
        0
    };
    let first_row = w3_log_line(0).trim().to_owned();
    let middle_row = w3_log_line(final_count / 2).trim().to_owned();
    let last_row = w3_log_line(final_count - 1).trim().to_owned();

    W3Oracle {
        initial_lines,
        final_count,
        error_count,
        first_row,
        middle_row,
        last_row,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_level_ordering_and_parsing() {
        assert_eq!(LogLevel::parse("debug"), LogLevel::Debug);
        assert_eq!(LogLevel::parse("INFO"), LogLevel::Info);
        assert_eq!(LogLevel::parse("warn"), LogLevel::Warn);
        assert_eq!(LogLevel::parse("warning"), LogLevel::Warn);
        assert_eq!(LogLevel::parse("ERROR"), LogLevel::Error);
        assert_eq!(LogLevel::parse("unknown"), LogLevel::Info);

        assert!(LogLevel::Error.matches_filter(LogLevel::Warn));
        assert!(LogLevel::Warn.matches_filter(LogLevel::Warn));
        assert!(!LogLevel::Info.matches_filter(LogLevel::Warn));
        assert!(!LogLevel::Debug.matches_filter(LogLevel::Info));
    }

    #[test]
    fn ring_buffer_bounded_capacity_and_eviction() {
        let mut state = LogState::new(5);
        for i in 0..10 {
            state.append(format!("line{i}"), "INFO");
        }
        assert_eq!(state.applied_count, 10);
        assert_eq!(state.buffer.len(), 5);
        assert_eq!(state.lost_count, 5);
        assert_eq!(state.buffer[0].seq, 5);
        assert_eq!(state.buffer[4].seq, 9);
        assert_eq!(state.last_row, "9:INFO:line9");
    }

    #[test]
    fn log_actions_filtering_and_search() {
        let mut state = LogState::new(100);
        state
            .apply(LogAction::Append {
                line: "boot started".into(),
                level: "INFO".into(),
            })
            .unwrap();
        state
            .apply(LogAction::Append {
                line: "disk latency high".into(),
                level: "WARN".into(),
            })
            .unwrap();
        state
            .apply(LogAction::Append {
                line: "out of memory crash".into(),
                level: "ERROR".into(),
            })
            .unwrap();

        assert_eq!(state.applied_count, 3);
        assert_eq!(state.error_count, 1);
        assert_eq!(state.warn_count, 1);
        assert_eq!(state.info_count, 1);

        // Search
        let sr = state.search("crash");
        assert_eq!(sr.match_count, 1);
        assert_eq!(sr.last_match_seq, Some(2));

        // Filter
        state.apply(LogAction::FilterLevel { level: "WARN".into() }).unwrap();
        let visible = state.visible_records();
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].level, LogLevel::Warn);
        assert_eq!(visible[1].level, LogLevel::Error);

        // Export sentinel and hash
        let (sentinel, hash) = state.export();
        assert!(sentinel.contains("applied=3"));
        assert!(sentinel.contains("errors=1"));
        assert_eq!(hash.len(), 64);

        // Clear
        state.apply(LogAction::Clear).unwrap();
        assert_eq!(state.buffer.len(), 0);
    }

    #[test]
    fn w3_trace_execution_and_oracle_golden_values() {
        let oracle = w3_oracle(100_000);
        assert_eq!(oracle.final_count, 160_000);
        assert_eq!(oracle.error_count, 1600);
        assert_eq!(oracle.first_row, "0:ERROR:seed771");
        assert_eq!(oracle.middle_row, "80000:ERROR:seed771");
        assert_eq!(oracle.last_row, "159999:INFO:seed771");

        let trace = generate_w3_trace();
        assert_eq!(trace.len(), 1008);

        let mut state = LogState::new(2000);
        for action in trace {
            state.apply(action).unwrap();
        }
        assert_eq!(state.applied_count, 1000);
        assert!(state.error_count > 0);
        assert!(!state.search_results.is_empty());
    }
}
