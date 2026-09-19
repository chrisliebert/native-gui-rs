//! MCP resources: repository files and skills exposed as readable resources.
//!
//! Resources are the MCP standard's "read side": a host can browse them, show
//! them to a human, or attach them to a request without calling a tool. This
//! module publishes two things:
//!
//! - a **curated list** of the repository surfaces agents ask for most often
//!   (root guidance files, the key `docs/` pages, and the `.github/skills/`
//!   workflow definitions), each with a stable `ngrs://` URI, and
//! - one **URI template**, `ngrs://repo/{path}`, for any other text file in
//!   the checkout, bounded by the confinement rules below.
//!
//! Reads are read-only, path-confined to the repository root (no absolute
//! paths, no `..`, canonicalized against the real root so symlinks cannot
//! escape), size-capped, and text-only. Deliberately *not* resources: build
//! output, screenshots (binary), and anything outside the checkout.

use std::path::{Component, Path, PathBuf};

use serde_json::{json, Value};

use crate::ToolError;

/// Largest file `resources/read` will return.
pub const MAX_RESOURCE_BYTES: u64 = 2 * 1024 * 1024;

/// URI prefix for repository-relative files.
pub const REPO_URI_PREFIX: &str = "ngrs://repo/";
/// URI prefix for curated skills.
pub const SKILL_URI_PREFIX: &str = "ngrs://skill/";

/// One curated resource: a stable URI over a repository-relative path.
struct Curated {
    uri: &'static str,
    path: &'static str,
    name: &'static str,
    description: &'static str,
}

/// The curated surface, in listing order. Entries whose file is absent are
/// filtered out of `resources/list`, so a checkout without (say) `docs/mcp.md`
/// never advertises a resource that would fail to read.
static CURATED: &[Curated] = &[
    Curated {
        uri: "ngrs://repo/README.md",
        path: "README.md",
        name: "README",
        description: "Project overview, supported platforms, and the widget matrix.",
    },
    Curated {
        uri: "ngrs://repo/AGENTS.md",
        path: "AGENTS.md",
        name: "Agent guidelines",
        description: "Repository conventions, build commands, and gotchas for agents.",
    },
    Curated {
        uri: "ngrs://repo/CONTRIBUTING.md",
        path: "CONTRIBUTING.md",
        name: "Contributing guide",
        description: "Workflow, PR checklist, and the Mock-first parity gate.",
    },
    Curated {
        uri: "ngrs://repo/docs/backlog.md",
        path: "docs/backlog.md",
        name: "Backlog",
        description: "The shared B-nnn work table; coordinate through the backlog_* tools.",
    },
    Curated {
        uri: "ngrs://repo/docs/mcp.md",
        path: "docs/mcp.md",
        name: "MCP guide",
        description: "This server's tool catalog, security model, and editor/adopter integration.",
    },
    Curated {
        uri: "ngrs://repo/docs/widget-reference.md",
        path: "docs/widget-reference.md",
        name: "Widget reference",
        description: "Per-widget API reference for the portable widget kinds.",
    },
    Curated {
        uri: "ngrs://repo/docs/widget-expansion-roadmap.md",
        path: "docs/widget-expansion-roadmap.md",
        name: "Widget expansion roadmap",
        description: "Source of truth for new widget design and backend mappings.",
    },
    Curated {
        uri: "ngrs://repo/docs/testing-matrix.md",
        path: "docs/testing-matrix.md",
        name: "Testing matrix",
        description: "Live platform/backend test matrix and capture workflow.",
    },
    Curated {
        uri: "ngrs://repo/docs/test-plan.md",
        path: "docs/test-plan.md",
        name: "Test plan",
        description: "Test levels, conventions, and the headless Mock suite.",
    },
    Curated {
        uri: "ngrs://skill/add-widget",
        path: ".github/skills/add-widget/SKILL.md",
        name: "Skill: add a widget",
        description: "Add a WidgetKind end-to-end or port it across Mock/GTK/Win32.",
    },
    Curated {
        uri: "ngrs://skill/book-update",
        path: ".github/skills/book-update/SKILL.md",
        name: "Skill: update the book",
        description: "Maintain The Native Contract after user-visible changes.",
    },
    Curated {
        uri: "ngrs://skill/cocoa-backend",
        path: ".github/skills/cocoa-backend/SKILL.md",
        name: "Skill: Cocoa backend",
        description: "Develop or port the macOS/Cocoa backend.",
    },
    Curated {
        uri: "ngrs://skill/gallery-review",
        path: ".github/skills/gallery-review/SKILL.md",
        name: "Skill: gallery review",
        description: "Review and re-capture the screenshot gallery end to end.",
    },
    Curated {
        uri: "ngrs://skill/macos-verify",
        path: ".github/skills/macos-verify/SKILL.md",
        name: "Skill: verify macOS changes",
        description: "Cross-target macOS checks that run from any host.",
    },
    Curated {
        uri: "ngrs://skill/test-matrix",
        path: ".github/skills/test-matrix/SKILL.md",
        name: "Skill: test matrix",
        description: "Detect the host, run the applicable lanes, decide the next action.",
    },
];

/// The MIME type reported for a path, by extension.
fn mime_for(path: &str) -> &'static str {
    if path.ends_with(".md") {
        "text/markdown"
    } else if path.ends_with(".json") {
        "application/json"
    } else {
        "text/plain"
    }
}

/// Rejects a caller-supplied repository-relative path unless it is a plain,
/// in-repository, existing regular file.
///
/// Rules: relative only (no leading `/`, no drive prefix, no `\\`), no `..` or
/// `.` components, no NUL, and — after canonicalization — the real path must
/// still sit under the canonical repository root (which defeats symlinks).
pub fn resolve_repo_path(repo_root: &Path, relative: &str) -> Result<PathBuf, ToolError> {
    if relative.is_empty() || relative.len() > 512 {
        return Err(ToolError::InvalidArguments(
            "resource paths are 1..=512 characters".to_owned(),
        ));
    }
    if relative.contains('\0') || relative.contains('\\') {
        return Err(ToolError::InvalidArguments(
            "resource paths must use forward slashes and no NUL bytes".to_owned(),
        ));
    }
    let candidate = Path::new(relative);
    if candidate.is_absolute() {
        return Err(ToolError::InvalidArguments(
            "resource paths must be repository-relative, not absolute".to_owned(),
        ));
    }
    for component in candidate.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {
                return Err(ToolError::InvalidArguments(
                    "resource paths must not contain `.` components".to_owned(),
                ))
            }
            Component::ParentDir => {
                return Err(ToolError::InvalidArguments(
                    "resource paths must not contain `..`".to_owned(),
                ))
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(ToolError::InvalidArguments(
                    "resource paths must be repository-relative, not absolute".to_owned(),
                ))
            }
        }
    }

    let joined = repo_root.join(candidate);
    let canonical_root = repo_root
        .canonicalize()
        .map_err(|err| ToolError::Io(format!("resolve {}: {err}", repo_root.display())))?;
    let canonical = joined
        .canonicalize()
        .map_err(|err| ToolError::Io(format!("read {relative}: {err}")))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(ToolError::InvalidArguments(format!(
            "{relative} resolves outside the repository"
        )));
    }
    if !canonical.is_file() {
        return Err(ToolError::InvalidArguments(format!(
            "{relative} is not a regular file"
        )));
    }
    Ok(canonical)
}

/// Reads one repository text file with the standard caps.
pub fn read_repo_text(repo_root: &Path, relative: &str) -> Result<String, ToolError> {
    let path = resolve_repo_path(repo_root, relative)?;
    let metadata =
        std::fs::metadata(&path).map_err(|err| ToolError::Io(format!("stat {relative}: {err}")))?;
    if metadata.len() > MAX_RESOURCE_BYTES {
        return Err(ToolError::InvalidArguments(format!(
            "{relative} is {} bytes; the resource cap is {MAX_RESOURCE_BYTES}",
            metadata.len()
        )));
    }
    let bytes =
        std::fs::read(&path).map_err(|err| ToolError::Io(format!("read {relative}: {err}")))?;
    String::from_utf8(bytes)
        .map_err(|_| ToolError::InvalidArguments(format!("{relative} is not UTF-8 text")))
}

/// Resolves a resource URI to `(relative_path, text)`.
///
/// Accepts every curated URI and the `ngrs://repo/{path}` template.
pub fn read_uri(repo_root: &Path, uri: &str) -> Result<(String, String), ToolError> {
    if let Some(entry) = CURATED.iter().find(|entry| entry.uri == uri) {
        let text = read_repo_text(repo_root, entry.path)?;
        return Ok((entry.path.to_owned(), text));
    }
    if let Some(relative) = uri.strip_prefix(REPO_URI_PREFIX) {
        let text = read_repo_text(repo_root, relative)?;
        return Ok((relative.to_owned(), text));
    }
    if uri.starts_with(SKILL_URI_PREFIX) {
        return Err(ToolError::InvalidArguments(format!(
            "unknown skill resource {uri:?}; call resources/list for the curated set"
        )));
    }
    Err(ToolError::InvalidArguments(format!(
        "unknown resource URI {uri:?}; curated URIs start with {REPO_URI_PREFIX} or {SKILL_URI_PREFIX}, \
         the template `ngrs://repo/{{path}}` reads any repository text file, and resources/list \
         returns the curated set"
    )))
}

/// The `resources/list` result: curated entries that exist in this checkout.
pub fn list(repo_root: &Path) -> Value {
    let resources: Vec<Value> = CURATED
        .iter()
        .filter(|entry| repo_root.join(entry.path).is_file())
        .map(|entry| {
            json!({
                "uri": entry.uri,
                "name": entry.name,
                "description": entry.description,
                "mimeType": mime_for(entry.path),
            })
        })
        .collect();
    json!({ "resources": resources })
}

/// The `resources/templates/list` result.
pub fn templates() -> Value {
    json!({
        "resourceTemplates": [
            {
                "uriTemplate": "ngrs://repo/{path}",
                "name": "Repository file",
                "description": "Any UTF-8 text file inside the checkout, addressed by its \
                                repository-relative path (forward slashes, no `..`). \
                                Capped at 2 MiB and read-only.",
                "mimeType": "text/plain",
            }
        ]
    })
}

/// The `resources/read` result for one URI.
pub fn read(repo_root: &Path, uri: &str) -> Result<Value, ToolError> {
    let (relative, text) = read_uri(repo_root, uri)?;
    Ok(json!({
        "contents": [
            {
                "uri": uri,
                "mimeType": mime_for(&relative),
                "text": text,
            }
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        crate::Server::default_repo_root()
    }

    #[test]
    fn curated_list_covers_the_expected_surfaces() {
        let payload = list(&repo());
        let resources = payload["resources"].as_array().expect("resources array");
        let uris: Vec<&str> = resources
            .iter()
            .filter_map(|entry| entry["uri"].as_str())
            .collect();
        assert!(uris.contains(&"ngrs://repo/docs/backlog.md"), "{uris:?}");
        assert!(uris.contains(&"ngrs://skill/test-matrix"), "{uris:?}");
        for entry in resources {
            assert!(entry["name"].as_str().is_some_and(|name| !name.is_empty()));
            assert!(entry["mimeType"].as_str().is_some_and(|m| !m.is_empty()));
        }
    }

    #[test]
    fn reads_curated_and_template_uris() {
        let root = repo();
        let (path, text) = read_uri(&root, "ngrs://repo/Cargo.toml").expect("template read");
        assert_eq!(path, "Cargo.toml");
        assert!(text.contains("native-gui-rs"));

        let (path, text) = read_uri(&root, "ngrs://skill/test-matrix").expect("skill read");
        assert!(path.starts_with(".github/skills/"));
        assert!(text.contains("test matrix"));

        let payload = read(&root, "ngrs://repo/README.md").expect("read payload");
        assert_eq!(payload["contents"][0]["uri"], "ngrs://repo/README.md");
        assert_eq!(payload["contents"][0]["mimeType"], "text/markdown");
    }

    #[test]
    fn confinement_rejects_escapes_and_missing_files() {
        let root = repo();
        for bad in [
            "/etc/passwd",
            "../outside.md",
            "docs/../../outside.md",
            "docs\\backlog.md",
            "",
        ] {
            let err = read_repo_text(&root, bad).expect_err("must reject {bad}");
            assert_eq!(err.kind(), "invalid_arguments", "{bad}: {err:?}");
        }
        // A missing file is an I/O error, never a silent empty read.
        let err = read_repo_text(&root, "docs/no-such-file.md").expect_err("missing");
        assert_eq!(err.kind(), "io");
    }

    #[test]
    fn binary_files_are_refused_as_non_text() {
        let root = std::env::temp_dir().join(format!("ngrs-mcp-res-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp repo");
        std::fs::write(root.join("note.md"), "hello").expect("text fixture");
        std::fs::write(root.join("blob.bin"), [0xff, 0xfe, 0x00, 0x80]).expect("binary fixture");

        assert_eq!(
            read_repo_text(&root, "note.md").expect("text reads"),
            "hello"
        );
        let err = read_repo_text(&root, "blob.bin").expect_err("binary must fail");
        assert_eq!(err.kind(), "invalid_arguments");
        assert!(err.message().contains("not UTF-8"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_uris_are_typed_errors() {
        let err = read_uri(&repo(), "ngrs://thing/else").expect_err("unknown");
        assert_eq!(err.kind(), "invalid_arguments");
        assert!(err.message().contains("resources/list"));
    }
}
