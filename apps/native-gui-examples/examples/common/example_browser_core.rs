//! Backend-agnostic model for the Example Browser pair.
//!
//! The catalog merges three sources so every runnable `gui_*` example gets a
//! card: the screenshot manifest (`docs/screenshots/manifest.json`: title,
//! category, description, per-platform captures), the example's own `//!`
//! header (the longer "About" text), and a scan of the source for the widget
//! kinds it exercises. Filtering, screenshot selection, and
//! launch planning all live here so the native (`gui_example_browser`) and
//! headless (`mock_example_browser`) entry points share one implementation.

#![allow(dead_code)]

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The browser's own example id; it never lists itself.
pub const SELF_ID: &str = "gui_example_browser";

/// Catalog grouping shown as the sidebar filter chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Application,
    Demo,
    Widget,
}

impl Category {
    pub const ALL: [Category; 3] = [Category::Application, Category::Demo, Category::Widget];

    fn from_manifest(value: &str, id: &str) -> Self {
        match value {
            "application" => Category::Application,
            "widget" => Category::Widget,
            "demo" => Category::Demo,
            _ => Self::from_id(id),
        }
    }

    fn from_id(id: &str) -> Self {
        if id.starts_with("gui_widget_") {
            Category::Widget
        } else {
            Category::Demo
        }
    }

    /// Plural chip label ("Apps", "Demos", "Widgets").
    pub fn plural(self) -> &'static str {
        match self {
            Category::Application => "Apps",
            Category::Demo => "Demos",
            Category::Widget => "Widgets",
        }
    }

    /// Singular label used in the list's "Kind" column.
    pub fn singular(self) -> &'static str {
        match self {
            Category::Application => "App",
            Category::Demo => "Demo",
            Category::Widget => "Widget",
        }
    }
}

/// Platforms with screenshot lanes, in manifest order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Windows, Platform::Macos, Platform::Linux];

    pub fn key(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Macos => "macos",
            Platform::Linux => "linux",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Platform::Windows => "Windows",
            Platform::Macos => "macOS",
            Platform::Linux => "Linux",
        }
    }

    /// Native toolkit name shown next to the platform.
    pub fn toolkit(self) -> &'static str {
        match self {
            Platform::Windows => "Win32",
            Platform::Macos => "Cocoa",
            Platform::Linux => "GTK4",
        }
    }

    /// The platform this binary was compiled for.
    pub fn host() -> Self {
        if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Linux
        }
    }
}

/// One platform's capture state for an example.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    pub platform: Platform,
    pub status: String,
    /// Absolute path when the capture exists on disk.
    pub path: Option<PathBuf>,
}

/// One browsable example.
#[derive(Clone, Debug)]
pub struct ExampleEntry {
    pub id: String,
    pub title: String,
    pub category: Category,
    /// One-paragraph summary (manifest description, else the first `//!` sentence).
    pub summary: String,
    /// Longer "About" text from the example's `//!` header (may be empty).
    pub about: String,
    pub shots: Vec<Shot>,
    /// `WidgetKind` names the source exercises, sorted.
    pub widgets: Vec<String>,
    pub source_lines: usize,
    /// Headless twin (`mock_*`) when one exists.
    pub mock_twin: Option<String>,
    /// Extra cargo features beyond the host backend (e.g. `vulkan-demo`).
    pub extra_features: Vec<String>,
    /// Repo-relative widget reference anchor from the manifest.
    pub widget_doc: Option<String>,
}

impl ExampleEntry {
    pub fn source_path(&self, root: &Path) -> PathBuf {
        root.join("examples").join(format!("{}.rs", self.id))
    }

    /// Best screenshot: the `preferred` platform first, then any other
    /// captured platform whose file exists.
    pub fn screenshot(&self, preferred: Platform) -> Option<(&Shot, &Path)> {
        let ordered = self
            .shots
            .iter()
            .filter(|shot| shot.platform == preferred)
            .chain(self.shots.iter().filter(|shot| shot.platform != preferred));
        for shot in ordered {
            if let Some(path) = shot.path.as_deref() {
                return Some((shot, path));
            }
        }
        None
    }

    /// "Captured on ● Windows · ● macOS · ○ Linux" style status line.
    pub fn capture_line(&self) -> String {
        if self.shots.is_empty() {
            return "No screenshots yet — launch it to see it live".to_owned();
        }
        let parts: Vec<String> = Platform::ALL
            .iter()
            .filter_map(|platform| {
                self.shots
                    .iter()
                    .find(|shot| shot.platform == *platform)
                    .map(|shot| {
                        let mark = if shot.path.is_some() { "●" } else { "○" };
                        format!("{mark} {} ({})", platform.label(), platform.toolkit())
                    })
            })
            .collect();
        format!("Screenshots   {}", parts.join("    "))
    }

    /// Lowercased haystack for search.
    fn haystack(&self) -> String {
        format!(
            "{} {} {} {} {}",
            self.id,
            self.title,
            self.summary,
            self.category.plural(),
            self.widgets.join(" ")
        )
        .to_lowercase()
    }
}

/// Sidebar filter state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub category: Option<Category>,
    pub query: String,
}

/// The loaded catalog.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub entries: Vec<ExampleEntry>,
}

fn resolve_paths(root: &Path) -> (PathBuf, PathBuf) {
    let repo = if root.join("docs/screenshots/manifest.json").is_file() {
        root.to_path_buf()
    } else if root.join("../../docs/screenshots/manifest.json").is_file() {
        root.join("../..")
    } else if root.join("../docs/screenshots/manifest.json").is_file() {
        root.join("..")
    } else {
        root.to_path_buf()
    };
    let examples_dir = if repo.join("apps/native-gui-examples/examples").is_dir() {
        repo.join("apps/native-gui-examples/examples")
    } else if root.join("examples").is_dir() {
        root.join("examples")
    } else {
        repo.join("examples")
    };
    (repo, examples_dir)
}

impl Catalog {
    /// Loads the catalog from a repository checkout rooted at `root`.
    pub fn load(root: &Path) -> Self {
        let (repo, examples_dir) = resolve_paths(root);
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let available = list_examples(&examples_dir);

        if let Ok(text) = fs::read_to_string(repo.join("docs/screenshots/manifest.json")) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                for item in json["entries"].as_array().into_iter().flatten() {
                    let Some(id) = item["id"].as_str() else {
                        continue;
                    };
                    if id == SELF_ID || !available.contains(id) || !seen.insert(id.to_owned()) {
                        continue;
                    }
                    let mut entry = entry_from_source(&examples_dir, id, &available);
                    if let Some(title) = item["title"].as_str() {
                        entry.title = title.to_owned();
                    }
                    if let Some(category) = item["category"].as_str() {
                        entry.category = Category::from_manifest(category, id);
                    }
                    if let Some(description) = item["description"].as_str() {
                        entry.summary = strip_tracker_refs(description);
                    }
                    entry.widget_doc = item["widget_doc"].as_str().map(str::to_owned);
                    entry.shots = shots_from_manifest(&repo, &item["platforms"]);
                    entries.push(entry);
                }
            }
        }

        // Examples the manifest does not know yet still get a card.
        for id in &available {
            if id.starts_with("gui_") && id != SELF_ID && !seen.contains(id) {
                entries.push(entry_from_source(&examples_dir, id, &available));
            }
        }

        entries.sort_by(|a, b| {
            a.category
                .cmp(&b.category)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        Self { entries }
    }

    pub fn count(&self, category: Option<Category>) -> usize {
        self.entries
            .iter()
            .filter(|entry| category.is_none_or(|c| entry.category == c))
            .count()
    }

    /// Indices into `entries` that match `filter`, in catalog order. Every
    /// whitespace-separated query term must match (case-insensitive).
    pub fn filtered(&self, filter: &Filter) -> Vec<usize> {
        let terms: Vec<String> = filter
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| filter.category.is_none_or(|c| entry.category == c))
            .filter(|(_, entry)| {
                if terms.is_empty() {
                    return true;
                }
                let haystack = entry.haystack();
                terms.iter().all(|term| haystack.contains(term.as_str()))
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn find(&self, id: &str) -> Option<&ExampleEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }
}

fn list_examples(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".rs").map(str::to_owned)
        })
        .collect()
}

fn shots_from_manifest(root: &Path, platforms: &serde_json::Value) -> Vec<Shot> {
    Platform::ALL
        .iter()
        .filter_map(|platform| {
            let item = &platforms[platform.key()];
            let status = item["status"].as_str()?.to_owned();
            let path = item["path"]
                .as_str()
                .map(|relative| root.join("docs").join(relative))
                .filter(|path| status == "captured" && path.is_file());
            Some(Shot {
                platform: *platform,
                status,
                path,
            })
        })
        .collect()
}

fn entry_from_source(examples_dir: &Path, id: &str, available: &BTreeSet<String>) -> ExampleEntry {
    let source = fs::read_to_string(examples_dir.join(format!("{id}.rs"))).unwrap_or_default();
    let about = strip_tracker_refs(&doc_header(&source));
    let summary = first_sentence(&about)
        .unwrap_or_else(|| format!("Native `{id}` example built on the shared native-gui API."));
    let mock = id.replacen("gui_", "mock_", 1);
    let mut extra_features = Vec::new();
    if source.contains("feature = \"vulkan-demo\"") {
        extra_features.push("vulkan-demo".to_owned());
    }
    ExampleEntry {
        id: id.to_owned(),
        title: humanize(id),
        category: Category::from_id(id),
        summary,
        about,
        shots: Vec::new(),
        widgets: widget_kinds(&source),
        source_lines: source.lines().count(),
        mock_twin: available.contains(&mock).then_some(mock),
        extra_features,
        widget_doc: None,
    }
}

/// Whether `token` is a tracker id such as `B-712`, `MD-006`, or `NPC-008d`.
fn is_tracker_id(token: &str) -> bool {
    let token = token.trim().trim_start_matches("backlog").trim();
    let Some((prefix, number)) = token.split_once('-') else {
        return false;
    };
    let digits = number.trim_end_matches(|ch: char| ch.is_ascii_lowercase());
    (1..=5).contains(&prefix.len())
        && prefix.chars().all(|ch| ch.is_ascii_uppercase())
        && !digits.is_empty()
        && digits.chars().all(|ch| ch.is_ascii_digit())
}

/// Drops tracker references such as ` (B-712)`, ` (PLAN-004 / B-295)` or
/// the `B-483` in `(IconRole, B-483)` from doc text: they are notes for maintainers, and
/// the browser's About pane showed them to users.
pub fn strip_tracker_refs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')').map(|offset| open + offset) else {
            break;
        };
        let inner = &rest[open + 1..close];
        let tokens: Vec<&str> = inner.split([',', '/', ';']).collect();
        let kept: Vec<&str> = tokens
            .iter()
            .map(|token| token.trim())
            .filter(|token| !is_tracker_id(token))
            .collect();
        if kept.len() == tokens.len() || inner.trim().is_empty() {
            out.push_str(&rest[..=close]);
        } else if kept.is_empty() {
            out.push_str(rest[..open].trim_end_matches(' '));
        } else {
            let separator = if inner.contains(';') { "; " } else { ", " };
            out.push_str(&rest[..=open]);
            out.push_str(&kept.join(separator));
            out.push(')');
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Joins the leading `//!` block into paragraphs (blank `//!` lines split
/// paragraphs; tool-inserted `filepath:` lines are dropped). Markdown list
/// items (`- `, `* `, or `1. `) stay on their own lines so the About pane
/// does not run bullets together (X9).
pub fn doc_header(source: &str) -> String {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_is_list = false;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("// filepath:") {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("//!") else {
            if trimmed.is_empty() && paragraphs.is_empty() && current.is_empty() {
                continue;
            }
            break;
        };
        let text = rest.trim();
        if text.is_empty() || text.starts_with("```") {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
            current_is_list = false;
            continue;
        }
        let is_list = is_markdown_list_item(text);
        if is_list != current_is_list && !current.is_empty() {
            paragraphs.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(if is_list { '\n' } else { ' ' });
        }
        current.push_str(text);
        current_is_list = is_list;
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    paragraphs.join("\n\n")
}

fn is_markdown_list_item(text: &str) -> bool {
    let text = text.trim_start();
    if text.starts_with("- ") || text.starts_with("* ") || text.starts_with("+ ") {
        return true;
    }
    let mut chars = text.chars();
    let mut saw_digit = false;
    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            saw_digit = true;
            continue;
        }
        return saw_digit && ch == '.' && chars.next() == Some(' ');
    }
    false
}

fn first_sentence(text: &str) -> Option<String> {
    let paragraph = text.split("\n\n").next()?.trim();
    if paragraph.is_empty() {
        return None;
    }
    let end = paragraph
        .find(". ")
        .map(|index| index + 1)
        .unwrap_or(paragraph.len());
    Some(paragraph[..end].to_owned())
}

/// `gui_widget_text_input` → "Text Input"; `gui_todo_board` → "Todo Board".
pub fn humanize(id: &str) -> String {
    let stem = id
        .strip_prefix("gui_widget_")
        .or_else(|| id.strip_prefix("gui_"))
        .unwrap_or(id);
    stem.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Distinct `WidgetKind::X` names referenced by `source`, sorted.
pub fn widget_kinds(source: &str) -> Vec<String> {
    let mut kinds = BTreeSet::new();
    for (index, _) in source.match_indices("WidgetKind::") {
        let name: String = source[index + "WidgetKind::".len()..]
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric())
            .collect();
        if name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
        {
            kinds.insert(name);
        }
    }
    kinds.into_iter().collect()
}

/// How the browser starts an example.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

impl LaunchPlan {
    /// `cargo run` for `entry` with the host backend feature plus any extra
    /// features the example needs, matching the browser's own build profile.
    pub fn cargo(
        root: &Path,
        entry: &ExampleEntry,
        backend_feature: Option<&str>,
        release: bool,
    ) -> Self {
        let mut args = vec!["run".to_owned(), "--quiet".to_owned()];
        if release {
            args.push("--release".to_owned());
        }
        let features: Vec<&str> = backend_feature
            .into_iter()
            .chain(entry.extra_features.iter().map(String::as_str))
            .collect();
        if !features.is_empty() {
            args.push("--features".to_owned());
            args.push(features.join(","));
        }
        args.push("--example".to_owned());
        args.push(entry.id.clone());
        Self {
            program: "cargo".to_owned(),
            args,
            cwd: root.to_path_buf(),
        }
    }

    /// Shell-ready command line for display and copying.
    pub fn command_line(&self) -> String {
        std::iter::once(self.program.as_str())
            .chain(self.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args).current_dir(&self.cwd);
        command
    }
}

/// The cargo feature that selects this build's native backend, if any.
pub fn host_backend_feature() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", feature = "gtk-backend")) {
        Some("gtk-backend")
    } else if cfg!(all(target_os = "windows", feature = "windows-backend")) {
        Some("windows-backend")
    } else if cfg!(all(target_os = "macos", feature = "cocoa-backend")) {
        Some("cocoa-backend")
    } else if cfg!(all(target_arch = "wasm32", feature = "web-backend")) {
        // B-1186: non-desktop lanes report their own selector so the browser's
        // launch plan names the backend it is actually running on.
        Some("web-backend")
    } else if cfg!(all(not(target_arch = "wasm32"), feature = "tui-backend")) {
        Some("tui-backend")
    } else {
        None
    }
}

/// Whether a child's stderr line is worth surfacing in the status bar when it
/// exits unsuccessfully. Driver chatter (EGL/Mesa/GLib warnings) is skipped in
/// favor of panics and compiler errors.
pub fn is_meaningful_diagnostic(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() {
        return false;
    }
    let lower = line.to_ascii_lowercase();
    lower.contains("error") || lower.contains("panicked")
}

/// The "About" text minus any leading paragraph that merely restates
/// `summary` (manifest descriptions are often a rewording of the doc
/// header's opening sentence).
pub fn about_without_summary(summary: &str, about: &str) -> String {
    fn words(text: &str) -> HashSet<String> {
        text.split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| word.len() > 3)
            .map(str::to_lowercase)
            .collect()
    }
    let summary_words = words(summary);
    let mut paragraphs: Vec<&str> = about.split("\n\n").collect();
    if let Some(first) = paragraphs.first() {
        let first_words = words(first);
        let shared = summary_words.intersection(&first_words).count();
        if !summary_words.is_empty() && shared * 10 >= summary_words.len() * 6 {
            paragraphs.remove(0);
        }
    }
    paragraphs.join("\n\n").trim().to_owned()
}
