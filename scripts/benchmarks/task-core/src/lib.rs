pub mod canvas;
pub mod delivery;
pub mod hash;
pub mod lifecycle;
pub mod log;
pub mod table;

pub use canvas::{
    generate_initial_scene, generate_w4_trace, w4_oracle, CanvasPrimitive, CanvasState, W4Action,
    W4Oracle, W4_HIT_TESTS, W4_MUTATIONS, W4_PAN_STEPS, W4_PRIMITIVES_COUNT, W4_SEED,
    W4_ZOOM_STEPS,
};

pub use delivery::{
    generate_w5_batch_body, w5_oracle, DeliveryError, W5Batch, W5Counts, W5Oracle, W5Result,
    W5State, W5ViewportSummary, W5_DRAIN_TIMEOUT_S, W5_LATE_THRESHOLD_NS, W5_OFFERED_DURATION_S,
    W5_PAYLOAD_SIZES, W5_QUEUE_CAPACITY, W5_RATES_PER_S,
};
pub use hash::{fnv1a_64, sha256_hex, Sha256};
pub use lifecycle::{
    w6_cell, w6_initial_dataset, w6_oracle, w6_row_bytes, w6_sorted_matching_row_ids,
    LifecycleError, W6CycleSummary, W6CycleView, W6LifecycleManager, W6Oracle,
    W6_BASELINE_QUIESCE_S, W6_COLUMNS, W6_CYCLES, W6_CYCLE_QUIESCE_S, W6_DRAIN_TIMEOUT_S,
    W6_EXPORT_ROWS, W6_FINAL_QUIESCE_S, W6_MIDDLE_ROW_ID, W6_MIDDLE_ROW_INDEX, W6_SEED,
    W6_TOTAL_ROWS,
};
pub use log::{
    generate_w3_trace, generate_w3_trace_with_count, w3_log_line, w3_oracle, LogAction, LogError,
    LogLevel, LogRecord, LogState, SearchResult, W3Oracle, DEFAULT_INITIAL_LINES,
    DEFAULT_RING_CAPACITY, W3_BATCHES, W3_BATCH_LINES, W3_SEED,
};
pub use table::{
    generate_w2_trace, generate_w2_trace_for, mix_64, w2_cell, w2_jump_top, w2_oracle,
    w2_row_bytes, w2_scroll_top, w2l_band_start, w2l_edit_row, w2l_export_bytes, w2l_update_row,
    TableAction, TableError, TableRow, TableState, W2Oracle, DEFAULT_COLUMNS, DEFAULT_ROWS,
    VIEWPORT_ROWS, W2_EDIT_ACTIONS, W2_JUMP_ACTIONS, W2_SCROLL_ACTIONS, W2_SEED,
};

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

pub const GROUP_COUNT: usize = 10;
pub const SAVE_FIELD_ID: usize = GROUP_COUNT * 4;
pub const CHOICES: [&str; 3] = ["A", "B", "C"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormError(&'static str);

impl fmt::Display for FormError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for FormError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Text { field_id: usize, value: String },
    Toggle { field_id: usize },
    Integer { field_id: usize, value: i64 },
    Choice { field_id: usize, index: usize },
    Focus { field_id: usize },
    Resize { width: u32, height: u32 },
    Save,
}

impl Action {
    pub fn from_record(record: &Value) -> Result<Self, FormError> {
        let fields = record
            .as_array()
            .ok_or(FormError("action must be a JSON array"))?;
        let name = fields
            .first()
            .and_then(Value::as_str)
            .ok_or(FormError("action must start with a string name"))?;
        let id = |value: &Value| {
            value
                .as_u64()
                .and_then(|id| usize::try_from(id).ok())
                .ok_or(FormError("field id must be a nonnegative integer"))
        };
        match (name, fields.as_slice()) {
            ("text", [_, field, value]) => Ok(Self::Text {
                field_id: id(field)?,
                value: value
                    .as_str()
                    .ok_or(FormError("text value must be a string"))?
                    .to_owned(),
            }),
            ("toggle", [_, field]) => Ok(Self::Toggle {
                field_id: id(field)?,
            }),
            ("integer", [_, field, value]) => Ok(Self::Integer {
                field_id: id(field)?,
                value: value
                    .as_i64()
                    .ok_or(FormError("integer value must fit a signed 64-bit integer"))?,
            }),
            ("choice", [_, field, value]) => Ok(Self::Choice {
                field_id: id(field)?,
                index: id(value)?,
            }),
            ("focus" | "tab" | "shift-tab", [_, field]) => Ok(Self::Focus {
                field_id: id(field)?,
            }),
            ("resize", [_, width, height]) => {
                let dimension = |value: &Value| {
                    value
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|n| *n > 0)
                        .ok_or(FormError("window dimension must be a positive u32 integer"))
                };
                Ok(Self::Resize {
                    width: dimension(width)?,
                    height: dimension(height)?,
                })
            }
            ("save", [_, field]) if id(field)? == SAVE_FIELD_ID => Ok(Self::Save),
            _ => Err(FormError("unknown action or incorrect action shape")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub text: String,
    pub checked: bool,
    pub number: i64,
    pub choice: usize,
}

pub type SavedState = Vec<(String, bool, i64, &'static str)>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub groups: Vec<Group>,
    pub errors: BTreeMap<usize, &'static str>,
    pub focus_id: usize,
    pub window_size: (u32, u32),
    pub saved_state: Option<SavedState>,
    pub save_visible: &'static str,
    pub save_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormState {
    groups: [Group; GROUP_COUNT],
    focus_id: usize,
    window_size: (u32, u32),
    saved_state: Option<SavedState>,
}

impl Default for FormState {
    fn default() -> Self {
        Self {
            groups: std::array::from_fn(|group| Group {
                text: format!("seed17-{group}"),
                checked: false,
                number: 0,
                choice: 0,
            }),
            focus_id: 0,
            window_size: (1200, 800),
            saved_state: None,
        }
    }
}

impl FormState {
    pub fn groups(&self) -> &[Group; GROUP_COUNT] {
        &self.groups
    }

    pub fn errors(&self) -> BTreeMap<usize, &'static str> {
        let mut errors = BTreeMap::new();
        for (index, group) in self.groups.iter().enumerate() {
            if group.text.trim().is_empty() {
                errors.insert(index * 4, "required");
            }
            if !(0..=100).contains(&group.number) {
                errors.insert(index * 4 + 2, "range");
            }
        }
        errors
    }

    pub fn is_save_enabled(&self) -> bool {
        self.errors().is_empty()
    }

    fn group_mut(&mut self, field_id: usize, kind: usize) -> Result<&mut Group, FormError> {
        if field_id >= SAVE_FIELD_ID || field_id % 4 != kind {
            return Err(FormError("field id does not match the action's field kind"));
        }
        Ok(&mut self.groups[field_id / 4])
    }

    pub fn apply(&mut self, action: Action) -> Result<(), FormError> {
        match action {
            Action::Text { field_id, value } => self.group_mut(field_id, 0)?.text = value,
            Action::Toggle { field_id } => {
                let group = self.group_mut(field_id, 1)?;
                group.checked = !group.checked;
            }
            Action::Integer { field_id, value } => self.group_mut(field_id, 2)?.number = value,
            Action::Choice { field_id, index } => {
                if index >= CHOICES.len() {
                    return Err(FormError("choice index must be 0, 1 or 2"));
                }
                self.group_mut(field_id, 3)?.choice = index;
            }
            Action::Focus { field_id } => {
                if field_id > SAVE_FIELD_ID {
                    return Err(FormError("focus id must name a field or the Save control"));
                }
                self.focus_id = field_id;
            }
            Action::Resize { width, height } => {
                if width == 0 || height == 0 {
                    return Err(FormError("window dimensions must be positive"));
                }
                self.window_size = (width, height);
            }
            Action::Save => {
                if !self.is_save_enabled() {
                    return Err(FormError("cannot save when form has validation errors"));
                }
                self.saved_state = Some(
                    self.groups
                        .iter()
                        .map(|group| {
                            (
                                group.text.trim().to_owned(),
                                group.checked,
                                group.number,
                                CHOICES[group.choice],
                            )
                        })
                        .collect(),
                );
            }
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            groups: self.groups.to_vec(),
            errors: self.errors(),
            focus_id: self.focus_id,
            window_size: self.window_size,
            saved_state: self.saved_state.clone(),
            save_visible: if self.saved_state.is_some() {
                "Saved"
            } else {
                ""
            },
            save_enabled: self.is_save_enabled(),
        }
    }
}

pub fn generate_w1_trace() -> Vec<Action> {
    let mut trace = Vec::with_capacity(1065);
    let mut text = (0..10).map(|g| format!("seed17-{g}")).collect::<Vec<_>>();
    let mut checked = vec![false; 10];
    let mut number = vec![0i64; 10];
    let mut choice = vec![0usize; 10];

    for t in 0..250 {
        let g = t % 10;
        for kind in 0..4 {
            if kind == 0 {
                text[g] = if t % 5 == 0 {
                    String::new()
                } else {
                    format!(" v{t} ")
                };
                trace.push(Action::Text {
                    field_id: 4 * g,
                    value: text[g].clone(),
                });
            } else if kind == 1 {
                checked[g] = !checked[g];
                trace.push(Action::Toggle {
                    field_id: 4 * g + 1,
                });
            } else if kind == 2 {
                number[g] = if t % 7 == 0 { -1 } else { (t % 101) as i64 };
                trace.push(Action::Integer {
                    field_id: 4 * g + 2,
                    value: number[g],
                });
            } else {
                choice[g] = t % 3;
                trace.push(Action::Choice {
                    field_id: 4 * g + 3,
                    index: choice[g],
                });
            }
        }
    }

    for g in 0..10 {
        text[g] = format!(" final{g} ");
        number[g] = g as i64;
        trace.push(Action::Text {
            field_id: 4 * g,
            value: text[g].clone(),
        });
        trace.push(Action::Integer {
            field_id: 4 * g + 2,
            value: number[g],
        });
    }

    trace.push(Action::Focus { field_id: 0 });
    for field_id in 1..=40 {
        trace.push(Action::Focus { field_id });
    }
    trace.push(Action::Focus { field_id: 39 });
    trace.push(Action::Resize {
        width: 960,
        height: 640,
    });
    trace.push(Action::Resize {
        width: 1200,
        height: 800,
    });
    trace.push(Action::Save);

    assert_eq!(trace.len(), 1065);
    trace
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn invalid_actions_do_not_mutate_state() {
        let mut state = FormState::default();
        for action in [
            Action::Text {
                field_id: 1,
                value: "wrong kind".into(),
            },
            Action::Toggle { field_id: 41 },
            Action::Integer {
                field_id: 3,
                value: 100,
            },
            Action::Choice {
                field_id: 3,
                index: 3,
            },
            Action::Focus { field_id: 41 },
            Action::Resize {
                width: 0,
                height: 800,
            },
        ] {
            let before = state.clone();
            assert!(state.apply(action).is_err());
            assert_eq!(state, before);
        }
    }

    #[test]
    fn decoder_rejects_wrong_shapes_types_and_unknown_actions() {
        for record in [
            json!([]),
            json!(null),
            json!(["text", 0, false]),
            json!(["toggle", -1]),
            json!(["toggle", true]),
            json!(["integer", 2, 1.5]),
            json!(["save", 39]),
            json!(["resize", 0, 800]),
            json!(["resize", u64::MAX, 800]),
            json!(["focus", 0, "extra"]),
            json!(["unknown", 0]),
        ] {
            assert!(Action::from_record(&record).is_err(), "{record}");
        }
    }

    #[test]
    fn visible_invalid_values_are_preserved_and_save_is_transactional() {
        let mut state = FormState::default();
        state
            .apply(Action::Text {
                field_id: 0,
                value: " ".into(),
            })
            .unwrap();
        state
            .apply(Action::Integer {
                field_id: 2,
                value: -1,
            })
            .unwrap();
        assert_eq!(
            state.errors(),
            BTreeMap::from([(0, "required"), (2, "range")])
        );
        assert_eq!(state.groups()[0].number, -1);
        let before = state.clone();
        assert!(state.apply(Action::Save).is_err());
        assert_eq!(state, before);
        state
            .apply(Action::Text {
                field_id: 0,
                value: " saved ".into(),
            })
            .unwrap();
        state
            .apply(Action::Integer {
                field_id: 2,
                value: 100,
            })
            .unwrap();
        state.apply(Action::Save).unwrap();
        assert_eq!(
            state.snapshot().saved_state.unwrap()[0],
            ("saved".into(), false, 100, "A")
        );
        assert_eq!(state.snapshot().save_visible, "Saved");
    }

    #[test]
    fn w1_trace_full_execution_reaches_valid_saved_state() {
        let trace = generate_w1_trace();
        assert_eq!(trace.len(), 1065);
        let mut state = FormState::default();
        let mut invalid_count = 0;
        for (i, action) in trace.into_iter().enumerate() {
            state.apply(action).expect("valid action execution");
            if i < 1000 && !state.is_save_enabled() {
                invalid_count += 1;
            }
        }
        assert!(invalid_count > 0, "validation rules must produce invalid states");
        assert!(state.is_save_enabled());
        let snap = state.snapshot();
        assert_eq!(snap.save_visible, "Saved");
        assert!(snap.saved_state.is_some());
        let saved = snap.saved_state.unwrap();
        assert_eq!(saved.len(), 10);
        for (g, (text, checked, number, choice)) in saved.into_iter().enumerate() {
            assert_eq!(text, format!("final{g}"));
            assert_eq!(number, g as i64);
            assert!(checked);
            assert_eq!(choice, CHOICES[(240 + g) % 3]);
        }
    }

    #[test]
    fn table_state_mutation_trace_execution_and_sentinel() {
        let mut state = TableState::default();
        assert_eq!(state.total_rows, 10_000);
        assert_eq!(state.columns, 8);

        // Apply trace
        let trace = generate_w2_trace();
        assert_eq!(trace.len(), 2104);
        for action in trace {
            state.apply(action).expect("valid table action");
        }

        assert_eq!(state.export_visible, "Exported 1000");
        assert_eq!(
            state.export_digest,
            "49525025d80cc463ecacbe4d76eeb4355d4017f046b23f35aaa639b0d0dea026"
        );
    }

    #[test]
    fn log_state_mutation_streaming_trace_and_sentinel() {
        let mut state = LogState::new(500);
        let trace = generate_w3_trace();
        for action in trace {
            state.apply(action).expect("valid log action");
        }

        assert_eq!(state.applied_count, 1000);
        assert_eq!(state.buffer.len(), 500);
        assert_eq!(state.lost_count, 500);
        assert!(state.error_count > 0);

        let (sentinel, hash) = state.export();
        assert!(sentinel.starts_with("LogSentinel: applied=1000, in_buffer=500"));
        assert_eq!(hash.len(), 64);
    }
}
