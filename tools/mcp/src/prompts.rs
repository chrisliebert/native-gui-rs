//! MCP prompts: the repository's skills and protocol workflows as invokable
//! prompts.
//!
//! Skills stay the prose source of truth in `.github/skills/*/SKILL.md`; this
//! module serves their **current** text through `prompts/get` (it is read from
//! disk on every call, so an edited skill is never stale) and adds two
//! server-authored protocol prompts that encode the repository's agent
//! workflow — verification routing and the claim-first backlog protocol.
//!
//! Hosts surface these as slash commands (for example
//! `/mcp.native-gui-rs.add-widget`), which turns "open the skill file and
//! read it" into one gesture.

use std::path::Path;

use serde_json::{json, Value};

use crate::resources::read_repo_text;
use crate::ToolError;

/// Fallback description used when a skill's frontmatter cannot be read.
const FALLBACK: &str = "Repository workflow skill.";

/// One invokable prompt.
struct PromptSpec {
    name: &'static str,
    /// Skill file backing the prompt, when the prompt mirrors a skill.
    skill_path: Option<&'static str>,
    description: &'static str,
    /// `(name, description, required)` argument rows.
    arguments: &'static [(&'static str, &'static str, bool)],
    /// Directive placed in front of the skill or workflow text.
    directive: &'static str,
}

/// The prompt registry, in listing order.
static PROMPTS: &[PromptSpec] = &[
    PromptSpec {
        name: "add-widget",
        skill_path: Some(".github/skills/add-widget/SKILL.md"),
        description: "Add a new shared widget end-to-end, or complete backend parity for one.",
        arguments: &[(
            "task",
            "Widget or porting task to apply the workflow to; defaults to the current task.",
            false,
        )],
        directive: "Apply the `add-widget` workflow below to the widget task in the task line.",
    },
    PromptSpec {
        name: "book-update",
        skill_path: Some(".github/skills/book-update/SKILL.md"),
        description: "Update The Native Contract after a user-visible change.",
        arguments: &[(
            "task",
            "Change that must be reflected in the book; defaults to the current task.",
            false,
        )],
        directive: "Apply the `book-update` workflow below to the change in the task line.",
    },
    PromptSpec {
        name: "cocoa-backend",
        skill_path: Some(".github/skills/cocoa-backend/SKILL.md"),
        description: "Develop, extend, or port the macOS (Cocoa/AppKit) backend.",
        arguments: &[(
            "task",
            "macOS backend task to apply the workflow to; defaults to the current task.",
            false,
        )],
        directive: "Apply the `cocoa-backend` workflow below to the task in the task line.",
    },
    PromptSpec {
        name: "gallery-review",
        skill_path: Some(".github/skills/gallery-review/SKILL.md"),
        description: "Review the screenshot gallery end to end and file evidence-backed rows.",
        arguments: &[(
            "task",
            "Gallery review scope; defaults to the current task.",
            false,
        )],
        directive: "Apply the `gallery-review` workflow below to the review in the task line.",
    },
    PromptSpec {
        name: "macos-verify",
        skill_path: Some(".github/skills/macos-verify/SKILL.md"),
        description: "Verify macOS/Cocoa changes from any host, including without a Mac.",
        arguments: &[(
            "task",
            "macOS change to verify; defaults to the current task.",
            false,
        )],
        directive: "Apply the `macos-verify` workflow below to the change in the task line.",
    },
    PromptSpec {
        name: "test-matrix",
        skill_path: Some(".github/skills/test-matrix/SKILL.md"),
        description: "Detect the host, run the applicable test lanes, and decide the next action.",
        arguments: &[(
            "task",
            "What to test; defaults to the current task.",
            false,
        )],
        directive: "Apply the `test-matrix` workflow below to the testing need in the task line.",
    },
    PromptSpec {
        name: "verify-changes",
        skill_path: None,
        description: "Route a change set through verification_plan, run the lanes, report evidence.",
        arguments: &[(
            "changed_paths",
            "Comma-separated repository-relative paths that changed (optional; infer from git status when omitted).",
            false,
        )],
        directive: "",
    },
    PromptSpec {
        name: "claim-backlog-item",
        skill_path: None,
        description: "Claim one backlog row with the serialized protocol, then land it and close it.",
        arguments: &[
            (
                "id",
                "Row id to claim, e.g. B-284 (optional; pick the highest-value open row when omitted).",
                false,
            ),
            (
                "task",
                "What the row should accomplish, if it needs restating.",
                false,
            ),
        ],
        directive: "",
    },
];

fn spec(name: &str) -> Option<&'static PromptSpec> {
    PROMPTS.iter().find(|prompt| prompt.name == name)
}

/// Extracts the `description:` value from a skill's YAML frontmatter.
///
/// Handles the plain and single-quoted scalar forms the skills use (including
/// `''` escaping); anything more exotic falls back to [`FALLBACK`].
fn frontmatter_description(text: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        if line.trim() == "---" {
            return None;
        }
        let Some(rest) = line.trim_start().strip_prefix("description:") else {
            continue;
        };
        let value = rest.trim();
        let value = if let Some(inner) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\''))
        {
            inner.replace("''", "'")
        } else if let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
            inner.to_owned()
        } else {
            value.to_owned()
        };
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

/// Reads a skill file and its description.
fn read_skill(repo_root: &Path, path: &str) -> Result<(String, String), ToolError> {
    let text = read_repo_text(repo_root, path)?;
    let description = frontmatter_description(&text).unwrap_or_else(|| FALLBACK.to_owned());
    Ok((text, description))
}

/// The `prompts/list` result.
pub fn list(repo_root: &Path) -> Value {
    let prompts: Vec<Value> = PROMPTS
        .iter()
        .map(|prompt| {
            let description = prompt
                .skill_path
                .and_then(|path| read_skill(repo_root, path).ok())
                .map(|(_, description)| description)
                .unwrap_or_else(|| prompt.description.to_owned());
            let arguments: Vec<Value> = prompt
                .arguments
                .iter()
                .map(|(name, description, required)| {
                    json!({ "name": name, "description": description, "required": required })
                })
                .collect();
            json!({
                "name": prompt.name,
                "description": description,
                "arguments": arguments,
            })
        })
        .collect();
    json!({ "prompts": prompts })
}

/// The text of the two server-authored protocol prompts.
fn protocol_text(name: &str, arguments: &Value) -> Option<String> {
    let argument = |key: &str| {
        arguments
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    match name {
        "verify-changes" => {
            let paths = argument("changed_paths").unwrap_or_else(|| {
                "Run `git status --short` (or your diff) to list them".to_owned()
            });
            Some(format!(
                "Verify a change set in this repository.\n\n\
                 Changed paths: {paths}\n\n\
                 1. Call the `verification_plan` tool with the changed paths \
                 (repository-relative, forward slashes).\n\
                 2. Run each lane whose `available_on_this_host` is true with `run_lane`, \
                 reusing its lane id; for `example_run:*` lanes `example_run` is equivalent.\n\
                 3. Report per lane: status, duration, failing tests, the first error block, \
                 and the log path under `target/mcp-exec/`. A `timeout` status means the lane \
                 needs a longer `timeout` or a human look — never report it as a pass.\n\
                 4. If a lane cannot run on this host, say so with the plan's \
                 `unavailable_reason` instead of skipping it silently."
            ))
        }
        "claim-backlog-item" => {
            let id = argument("id").unwrap_or_else(|| "the highest-value open row".to_owned());
            let task = argument("task").unwrap_or_else(|| "the row's own item text".to_owned());
            Some(format!(
                "Land one backlog row (`docs/backlog.md` is the shared work table).\n\n\
                 Row: {id}\n\
                 Goal: {task}\n\n\
                 1. `backlog_query` for the row (status must be `open` before claiming).\n\
                 2. `backlog_claim` with id, an agent string (`name YYYY-MM-DD HH:MM UTC`), and \
                 a plan. A lost race is a typed `conflict` — pick another row, never retry blindly.\n\
                 3. Do the work; keep the row's Plan cell truthful. Record decisions and \
                 surprises with `backlog_update` (`append_notes`).\n\
                 4. Verify with the matching `verification_plan` lanes and `run_lane`.\n\
                 5. Close with `backlog_update` (status `done`) writing the evidence into Notes: \
                 commands run, artifacts, and any residual gap filed as a new row."
            ))
        }
        _ => None,
    }
}

/// The `prompts/get` result for one name.
pub fn get(repo_root: &Path, name: &str, arguments: &Value) -> Result<Value, ToolError> {
    let prompt = spec(name).ok_or_else(|| {
        ToolError::InvalidArguments(format!(
            "unknown prompt {name:?}; call prompts/list for the available prompts"
        ))
    })?;

    if prompt.skill_path.is_none() {
        let text = protocol_text(name, arguments)
            .expect("protocol prompts must have text; registry and text table disagree");
        return Ok(json!({
            "description": prompt.description,
            "messages": [
                { "role": "user", "content": { "type": "text", "text": text } }
            ],
        }));
    }

    let path = prompt.skill_path.expect("skill path");
    let (skill_text, description) = read_skill(repo_root, path)?;
    let task = arguments
        .get("task")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("the current task in this repository");
    let text = format!(
        "{directive}\n\nTask: {task}\n\n\
         The workflow below is served from `{path}` (the file is the source of truth; \
         re-read it there if you need to quote it).\n\n\
         ---\n\n{skill_text}",
        directive = prompt.directive,
    );
    Ok(json!({
        "description": description,
        "messages": [
            { "role": "user", "content": { "type": "text", "text": text } }
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        crate::Server::default_repo_root()
    }

    #[test]
    fn list_includes_skills_and_protocol_prompts() {
        let payload = list(&repo());
        let prompts = payload["prompts"].as_array().expect("prompts array");
        let names: Vec<&str> = prompts
            .iter()
            .filter_map(|prompt| prompt["name"].as_str())
            .collect();
        for expected in [
            "add-widget",
            "book-update",
            "cocoa-backend",
            "gallery-review",
            "macos-verify",
            "test-matrix",
            "verify-changes",
            "claim-backlog-item",
        ] {
            assert!(names.contains(&expected), "missing {expected}: {names:?}");
        }
        // Skill descriptions come from frontmatter, not the fallback.
        let add_widget = prompts
            .iter()
            .find(|prompt| prompt["name"] == "add-widget")
            .expect("add-widget prompt");
        let description = add_widget["description"].as_str().expect("description");
        assert!(description.contains("widget"), "{description}");
        assert_ne!(description, FALLBACK);
    }

    #[test]
    fn get_returns_the_live_skill_text() {
        let parsed = get(&repo(), "test-matrix", &json!({})).expect("prompt payload");
        let text = parsed["messages"][0]["content"]["text"]
            .as_str()
            .expect("text");
        assert!(text.contains("test matrix") || text.contains("test-matrix"));
        assert!(text.contains("MATRIX-"), "skill body expected in: {text}");
        assert!(text.contains("the current task in this repository"));
    }

    #[test]
    fn protocol_prompts_embed_their_arguments() {
        let parsed = get(
            &repo(),
            "verify-changes",
            &json!({ "changed_paths": "src/ui.rs, tools/mcp/src/lib.rs" }),
        )
        .expect("payload");
        let text = parsed["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("src/ui.rs"));
        assert!(text.contains("verification_plan"));
        assert!(text.contains("run_lane"));

        let parsed =
            get(&repo(), "claim-backlog-item", &json!({ "id": "B-284" })).expect("payload");
        let text = parsed["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("B-284"));
        assert!(text.contains("backlog_claim"));
        assert!(text.contains("conflict"));
    }

    #[test]
    fn unknown_prompts_are_typed_errors() {
        let err = get(&repo(), "no-such-prompt", &json!({})).expect_err("unknown");
        assert_eq!(err.kind(), "invalid_arguments");
    }

    #[test]
    fn frontmatter_parser_handles_the_real_skills() {
        // Every registered skill parses a description out of its frontmatter.
        for prompt in PROMPTS {
            let Some(path) = prompt.skill_path else {
                continue;
            };
            let text = read_repo_text(&repo(), path).expect("skill readable");
            let description = frontmatter_description(&text);
            assert!(description.is_some(), "{path} frontmatter not parsed");
            assert!(!description.unwrap().is_empty(), "{path}");
        }
        // Escaped single quotes round-trip.
        assert_eq!(
            frontmatter_description("---\ndescription: 'it''s here'\n---\n"),
            Some("it's here".to_owned())
        );
    }
}
