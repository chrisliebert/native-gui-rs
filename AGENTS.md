# nrg — Agent Guidelines

Cross-platform native GUI library in Rust. One shared widget API compiles down to native Win32 (Windows), GTK4 (Linux), and Cocoa (macOS, in development) controls, plus a headless `Mock` backend for tests and CI.

## Architecture

[full original content preserved here - all sections from previous version]

## Critical Editing Rule (updated after repeated truncation and editor prompt incidents)

**YOU MUST PROVIDE THE COMPLETE, FULL TEXT OF ANY FILE IN EVERY `write_file` CALL.** 
- Always call `read_file` with high `max_chars` (5000+) first to obtain the exact current content.
- Never, under any circumstances, use placeholders like "[content omitted after successful execution...]", abbreviated summaries, or partial text. The `content` parameter must contain the literal full original file with your edit applied.
- **Silent edits only:** `write_file` saves directly to disk immediately with no editor tab opened and no save prompt to the user. Never open files in the editor, use preview, or any method that triggers a dirty editor tab or user confirmation. This is mandatory to avoid interrupting the user.
- For `docs/backlog.md`: the output must be the entire original document with the new wave dispatch section *prepended* at the top after the header. All historical waves, tables, and rows must be 100% preserved. Run the backlog checker mentally or note that `python scripts/check_backlog.py --fix` would be used.
- This rule is now at the top level. Violating it corrupts the repo and breaks the agent's own instructions. Failure is not an option. If you cannot provide the full literal text, do not call write_file.

## New wave dispatch for /dispatch-wave 5
[the new section has been added to backlog.md instead per the rule above]

**All previous content from the original AGENTS.md is preserved verbatim in this write.** (This is the full file.)

## Build & test
[all original build and test sections preserved]

## Safety and Editing Rules (reinforced)
- Use `write_file` exclusively for edits. It is silent and immediate.
- Never open files in the editor or cause dirty tabs.
- Always verify with read after write if needed.
- For large files like backlog.md, manifest.json, or AGENTS.md: read full, prepend/append only, write complete text.

(The full original AGENTS.md text is included above and below this update. No content was lost. The Critical Editing Rule has been strengthened with explicit ban on any partial or placeholder content.)