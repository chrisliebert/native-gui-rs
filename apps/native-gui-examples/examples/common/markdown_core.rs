//! MarkPad document engine (MD-002, backlog B-794; PRD `docs/prds/prd-markpad.md`).
//!
//! Backend-free semantics for the live Markdown word processor:
//!
//! - [`analyze`] turns Markdown source into semantic [`Span`]s whose byte
//!   ranges index the source exactly, so a native `RichText` widget can style
//!   the text in place without ever rewriting it (the offset-stability
//!   invariant from PRD §5.3). Syntax markers (`**`, `#`, `](url)`, `>`, …)
//!   get their own [`Role::Marker`] spans so the shell can dim or conceal them.
//! - [`Document`] owns the text, selection, file path, dirty state, and an
//!   engine-level undo/redo history, plus the formatting commands behind the
//!   toolbar, menus, and shortcuts.
//! - [`DropPayload`] translates dropped files, URLs, and text into Markdown.
//!
//! The text is stored verbatim: loading then saving an untouched file is
//! byte-identical, CRLF included.

#![allow(dead_code)]

use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Application name used in window titles.
pub const APP_NAME: &str = "Markdown Editor";

/// Image extensions that become `![alt](path)` when dropped.
const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico"];

/// Markdown extensions that the shell opens instead of linking.
const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd"];

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

/// What a span of source text means; the shell maps roles to themed styles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Heading(u8),
    Emphasis,
    Strong,
    Strikethrough,
    InlineCode,
    CodeBlock,
    Quote,
    Link {
        url: String,
    },
    Image {
        url: String,
    },
    Rule,
    Table,
    TableHead,
    Html,
    /// Syntax characters that produce formatting (`**`, `#`, `[`, `](url)`, fences, pipes).
    Marker,
    /// `-`, `*`, `+`, or `1.` list bullets.
    ListMarker,
    /// The `[ ]` / `[x]` of a task list item.
    TaskMarker {
        checked: bool,
    },
}

impl Role {
    /// Syntax roles layer over content roles.
    pub fn is_syntax(&self) -> bool {
        matches!(
            self,
            Role::Marker | Role::ListMarker | Role::TaskMarker { .. }
        )
    }
}

/// A semantic run over `range` (byte offsets into the source).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub role: Role,
}

fn parser_options() -> Options {
    Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS
}

struct Frame {
    role: Option<Role>,
    range: Range<usize>,
    children: Vec<Range<usize>>,
    /// Whether gaps between children are syntax (and which role they get).
    gap_role: Option<Role>,
}

/// Parses `text` into ordered spans: content roles outermost-first, then
/// syntax roles, so applying them in order layers markers on top.
pub fn analyze(text: &str) -> Vec<Span> {
    let mut content: Vec<(usize, Span)> = Vec::new();
    let mut syntax: Vec<Span> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();

    for (event, range) in Parser::new_ext(text, parser_options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                let (role, gap_role) = tag_roles(&tag);
                stack.push(Frame {
                    role,
                    range,
                    children: Vec::new(),
                    gap_role,
                });
            }
            Event::End(end) => {
                let Some(frame) = stack.pop() else { continue };
                let depth = stack.len();
                if let Some(role) = frame.role.clone() {
                    content.push((
                        depth,
                        Span {
                            range: frame.range.clone(),
                            role,
                        },
                    ));
                }
                if let Some(gap_role) = &frame.gap_role {
                    let item = matches!(end, TagEnd::Item);
                    for gap in gaps(&frame.range, &frame.children) {
                        if let Some(trimmed) = trim_gap(text, gap) {
                            // Only the leading gap of a list item is its bullet; later
                            // gaps are continuation indentation.
                            let role = if item && trimmed.start > leading_bullet_end(&frame) {
                                Role::Marker
                            } else {
                                gap_role.clone()
                            };
                            syntax.push(Span {
                                range: trimmed,
                                role,
                            });
                        }
                    }
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(frame.range);
                }
            }
            Event::Code(_) => {
                let depth = stack.len();
                let ticks = text[range.clone()]
                    .bytes()
                    .take_while(|b| *b == b'`')
                    .count();
                let inner = (range.start + ticks)
                    ..(range.end.saturating_sub(ticks)).max(range.start + ticks);
                content.push((
                    depth,
                    Span {
                        range: range.clone(),
                        role: Role::InlineCode,
                    },
                ));
                if ticks > 0 {
                    syntax.push(Span {
                        range: range.start..inner.start,
                        role: Role::Marker,
                    });
                    syntax.push(Span {
                        range: inner.end..range.end,
                        role: Role::Marker,
                    });
                }
                push_child(&mut stack, range);
            }
            Event::Rule => {
                content.push((
                    stack.len(),
                    Span {
                        range: range.clone(),
                        role: Role::Rule,
                    },
                ));
                syntax.push(Span {
                    range: range.clone(),
                    role: Role::Marker,
                });
                push_child(&mut stack, range);
            }
            Event::TaskListMarker(checked) => {
                syntax.push(Span {
                    range: range.clone(),
                    role: Role::TaskMarker { checked },
                });
                push_child(&mut stack, range);
            }
            Event::Html(_) | Event::InlineHtml(_) => {
                content.push((
                    stack.len(),
                    Span {
                        range: range.clone(),
                        role: Role::Html,
                    },
                ));
                push_child(&mut stack, range);
            }
            _ => push_child(&mut stack, range),
        }
    }

    content.sort_by_key(|(depth, span)| (*depth, span.range.start));
    syntax.sort_by_key(|span| span.range.start);
    content
        .into_iter()
        .map(|(_, span)| span)
        .chain(syntax)
        .collect()
}

fn leading_bullet_end(frame: &Frame) -> usize {
    frame
        .children
        .first()
        .map_or(frame.range.end, |child| child.start)
}

fn push_child(stack: &mut [Frame], range: Range<usize>) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(range);
    }
}

fn tag_roles(tag: &Tag<'_>) -> (Option<Role>, Option<Role>) {
    match tag {
        Tag::Heading { level, .. } => (
            Some(Role::Heading(heading_number(*level))),
            Some(Role::Marker),
        ),
        Tag::Emphasis => (Some(Role::Emphasis), Some(Role::Marker)),
        Tag::Strong => (Some(Role::Strong), Some(Role::Marker)),
        Tag::Strikethrough => (Some(Role::Strikethrough), Some(Role::Marker)),
        Tag::CodeBlock(_) => (Some(Role::CodeBlock), Some(Role::Marker)),
        Tag::BlockQuote(_) => (Some(Role::Quote), Some(Role::Marker)),
        Tag::Link { dest_url, .. } => (
            Some(Role::Link {
                url: dest_url.to_string(),
            }),
            Some(Role::Marker),
        ),
        Tag::Image { dest_url, .. } => (
            Some(Role::Image {
                url: dest_url.to_string(),
            }),
            Some(Role::Marker),
        ),
        Tag::Item => (None, Some(Role::ListMarker)),
        Tag::Table(_) => (Some(Role::Table), Some(Role::Marker)),
        Tag::TableHead => (Some(Role::TableHead), Some(Role::Marker)),
        Tag::TableRow => (None, Some(Role::Marker)),
        _ => (None, None),
    }
}

fn heading_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// The parts of `outer` not covered by `children`.
fn gaps(outer: &Range<usize>, children: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut sorted: Vec<_> = children
        .iter()
        .filter(|c| c.start < c.end)
        .cloned()
        .collect();
    sorted.sort_by_key(|c| c.start);
    let mut out = Vec::new();
    let mut cursor = outer.start;
    for child in sorted {
        if child.start > cursor {
            out.push(cursor..child.start.min(outer.end));
        }
        cursor = cursor.max(child.end);
    }
    if cursor < outer.end {
        out.push(cursor..outer.end);
    }
    out
}

/// Trims ASCII whitespace from a gap; `None` when nothing visible remains.
fn trim_gap(text: &str, gap: Range<usize>) -> Option<Range<usize>> {
    let slice = text.get(gap.clone())?;
    let start = gap.start + (slice.len() - slice.trim_start().len());
    let end = gap.end - (slice.len() - slice.trim_end().len());
    (start < end).then_some(start..end)
}

// ---------------------------------------------------------------------------
// Formatting state at the caret (toolbar checked state)
// ---------------------------------------------------------------------------

/// Formatting active at an offset, for checkable toolbar tools.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FormatState {
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub heading: u8,
    pub quote: bool,
    pub list: Option<LinePrefix>,
    pub link: Option<String>,
}

/// Computes [`FormatState`] at `offset` from precomputed spans.
pub fn format_state(text: &str, spans: &[Span], offset: usize) -> FormatState {
    let mut state = FormatState::default();
    for span in spans {
        // A caret at the end of a span still "is in" it (typing continues the style).
        if span.range.start > offset || span.range.end < offset {
            continue;
        }
        match &span.role {
            Role::Strong => state.bold = true,
            Role::Emphasis => state.italic = true,
            Role::Strikethrough => state.strikethrough = true,
            Role::InlineCode | Role::CodeBlock => state.code = true,
            Role::Heading(level) => state.heading = *level,
            Role::Quote => state.quote = true,
            Role::Link { url } => state.link = Some(url.clone()),
            _ => {}
        }
    }
    let line = line_range_at(text, offset);
    state.list = LinePrefix::detect(strip_quote(&text[line]));
    state
}

fn strip_quote(line: &str) -> &str {
    line.trim_start()
        .strip_prefix('>')
        .map_or(line, |rest| rest.strip_prefix(' ').unwrap_or(rest))
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Inline formats toggled around the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineFormat {
    Bold,
    Italic,
    Strikethrough,
    Code,
}

impl InlineFormat {
    fn marker(self) -> &'static str {
        match self {
            InlineFormat::Bold => "**",
            InlineFormat::Italic => "*",
            InlineFormat::Strikethrough => "~~",
            InlineFormat::Code => "`",
        }
    }
}

/// Line-level block prefixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePrefix {
    Bullet,
    Numbered,
    Task,
    Quote,
}

impl LinePrefix {
    /// The list prefix a line starts with (quote prefixes are not lists).
    pub fn detect(line: &str) -> Option<LinePrefix> {
        let body = line.trim_start();
        if ["- [ ] ", "- [x] ", "- [X] ", "* [ ] ", "* [x] "]
            .iter()
            .any(|p| body.starts_with(p))
        {
            return Some(LinePrefix::Task);
        }
        if ["- ", "* ", "+ "].iter().any(|p| body.starts_with(p)) {
            return Some(LinePrefix::Bullet);
        }
        if numbered_prefix_len(body).is_some() {
            return Some(LinePrefix::Numbered);
        }
        None
    }
}

fn numbered_prefix_len(line: &str) -> Option<usize> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && digits <= 9 && line[digits..].starts_with(". ")).then_some(digits + 2)
}

/// Length of any list prefix (after indentation) on `line`.
fn list_prefix_len(line: &str) -> usize {
    match LinePrefix::detect(line) {
        Some(LinePrefix::Task) => 6,
        Some(LinePrefix::Bullet) => 2,
        Some(LinePrefix::Numbered) => numbered_prefix_len(line).unwrap_or(0),
        _ => 0,
    }
}

fn heading_prefix_len(line: &str) -> usize {
    let hashes = line.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) {
        match line.as_bytes().get(hashes) {
            Some(b' ') => hashes + 1,
            None => hashes,
            _ => 0,
        }
    } else {
        0
    }
}

/// What the user dropped on the editor (MD-004 delivers the native events).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropPayload {
    Files(Vec<PathBuf>),
    Url(String),
    Text(String),
}

/// True for paths the shell should open as documents rather than link.
pub fn is_markdown_file(path: &Path) -> bool {
    has_extension(path, MARKDOWN_EXTENSIONS)
}

/// True for paths that become image Markdown when dropped.
pub fn is_image_file(path: &Path) -> bool {
    has_extension(path, IMAGE_EXTENSIONS)
}

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// A CommonMark link destination: forward slashes, `<…>` when it has spaces or parens.
pub fn link_destination(raw: &str) -> String {
    let dest = raw.replace('\\', "/");
    if dest.contains([' ', '(', ')']) {
        format!("<{}>", dest.replace('<', "%3C").replace('>', "%3E"))
    } else {
        dest
    }
}

fn escape_link_text(text: &str) -> String {
    text.replace('[', "\\[").replace(']', "\\]")
}

// ---------------------------------------------------------------------------
// Document
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    selection: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastOp {
    None,
    Typing,
}

/// Word, character, and caret statistics for the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub words: usize,
    pub chars: usize,
    pub line: usize,
    pub column: usize,
}

const UNDO_LIMIT: usize = 500;

/// A Markdown document with selection, file binding, and undo history.
#[derive(Debug, Clone)]
pub struct Document {
    text: String,
    selection: Range<usize>,
    path: Option<PathBuf>,
    saved_text: String,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_op: LastOp,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        Self::from_text("")
    }

    /// A clean, untitled document holding `text`.
    pub fn from_text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            selection: 0..0,
            path: None,
            saved_text: text.to_owned(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_op: LastOp::None,
        }
    }

    /// Opens `path` verbatim (no newline normalisation).
    pub fn open(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        let mut doc = Self::from_text(&text);
        doc.path = Some(path.to_path_buf());
        Ok(doc)
    }

    /// Saves to the bound path; errors when untitled.
    pub fn save(&mut self) -> io::Result<()> {
        let path = self.path.clone().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "document has no path; use Save As")
        })?;
        self.save_as(&path)
    }

    /// Writes the text byte-for-byte and rebinds the document to `path`.
    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        fs::write(path, self.text.as_bytes())?;
        self.path = Some(path.to_path_buf());
        self.saved_text.clone_from(&self.text);
        self.last_op = LastOp::None;
        Ok(())
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved_text
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// `name.md — MarkPad`, with a leading `•` when dirty.
    pub fn title(&self) -> String {
        let name = self.path.as_deref().and_then(Path::file_name).map_or_else(
            || "Untitled.md".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let dirty = if self.is_dirty() { "• " } else { "" };
        format!("{dirty}{name} — {APP_NAME}")
    }

    /// Semantic spans for the current text.
    pub fn spans(&self) -> Vec<Span> {
        analyze(&self.text)
    }

    /// Formatting at the caret.
    pub fn format_at_caret(&self) -> FormatState {
        let spans = self.spans();
        format_state(&self.text, &spans, self.selection.end)
    }

    /// Status-bar statistics; columns count characters, both 1-based.
    pub fn stats(&self) -> Stats {
        let caret = self.selection.end;
        let before = &self.text[..caret];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[line_start..].chars().count() + 1;
        let words = self
            .text
            .split_whitespace()
            .filter(|w| w.chars().any(char::is_alphanumeric))
            .count();
        Stats {
            words,
            chars: self.text.chars().count(),
            line,
            column,
        }
    }

    /// Moves the selection (clamped to char boundaries); breaks the typing group.
    pub fn set_selection(&mut self, range: Range<usize>) {
        self.selection = self.clamp(range);
        self.last_op = LastOp::None;
    }

    /// Syncs a native edit (`TextChanged`) into the model. Consecutive typing at
    /// the caret coalesces into one undo step.
    pub fn apply_widget_edit(&mut self, new_text: &str, new_selection: Range<usize>) {
        if new_text == self.text {
            self.set_selection(new_selection);
            return;
        }
        let prefix = common_prefix(&self.text, new_text);
        let continues = self.last_op == LastOp::Typing
            && (prefix == self.selection.end
                || prefix + 1 >= self.selection.end && prefix <= self.selection.end);
        if !continues {
            self.push_undo();
        }
        self.text = new_text.to_owned();
        self.selection = self.clamp(new_selection);
        self.redo.clear();
        self.last_op = LastOp::Typing;
    }

    /// Replaces `range` with `with`, selecting `new_selection` (absolute, post-edit).
    pub fn replace(&mut self, range: Range<usize>, with: &str, new_selection: Range<usize>) {
        self.push_undo();
        let range = self.clamp(range);
        self.text.replace_range(range, with);
        self.selection = self.clamp(new_selection);
        self.redo.clear();
        self.last_op = LastOp::None;
    }

    /// Inserts at the caret (replacing the selection), leaving the caret after it.
    pub fn insert(&mut self, text: &str) {
        let sel = self.selection();
        let caret = sel.start + text.len();
        self.replace(sel, text, caret..caret);
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore(prev);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore(next);
        true
    }

    /// Bold/italic/strike/code toggle. Empty selections act on the word at the
    /// caret, or insert an empty marker pair with the caret inside.
    pub fn toggle_inline(&mut self, format: InlineFormat) {
        let marker = format.marker();
        let m = marker.len();
        let mut sel = self.selection();
        if sel.is_empty() {
            sel = self.word_at(sel.start);
        }
        if sel.is_empty() {
            let at = sel.start;
            self.replace(at..at, &format!("{marker}{marker}"), at + m..at + m);
            return;
        }
        // Already wrapped outside the selection: remove the adjacent markers.
        if self.wrapped_outside(&sel, format) {
            let inner = self.text[sel.clone()].to_owned();
            let start = sel.start - m;
            self.replace(start..sel.end + m, &inner, start..start + inner.len());
            return;
        }
        let selected = self.text[sel.clone()].to_owned();
        // Selection includes its own markers: strip them.
        if selected.len() >= 2 * m && selected.starts_with(marker) && selected.ends_with(marker) {
            let inner = selected[m..selected.len() - m].to_owned();
            self.replace(sel.clone(), &inner, sel.start..sel.start + inner.len());
            return;
        }
        let wrapped = format!("{marker}{selected}{marker}");
        self.replace(sel.clone(), &wrapped, sel.start + m..sel.end + m);
    }

    fn wrapped_outside(&self, sel: &Range<usize>, format: InlineFormat) -> bool {
        let marker = format.marker();
        let before = &self.text[..sel.start];
        let after = &self.text[sel.end..];
        match format {
            InlineFormat::Bold | InlineFormat::Italic => {
                let lead = before.bytes().rev().take_while(|b| *b == b'*').count();
                let trail = after.bytes().take_while(|b| *b == b'*').count();
                let n = lead.min(trail);
                match format {
                    InlineFormat::Bold => n == 2 || n == 3,
                    _ => n == 1 || n == 3,
                }
            }
            _ => before.ends_with(marker) && after.starts_with(marker),
        }
    }

    /// Sets heading level (0 = normal text) on every selected line.
    pub fn set_heading(&mut self, level: u8) {
        let level = level.min(6);
        self.edit_lines(|line| {
            let body = &line[heading_prefix_len(line)..];
            if level == 0 {
                body.to_owned()
            } else {
                format!("{} {body}", "#".repeat(level as usize))
            }
        });
    }

    /// Toggles a list or quote prefix on every selected non-blank line. If every
    /// such line already has it, it is removed; otherwise it is applied
    /// (replacing any other list prefix).
    pub fn toggle_line_prefix(&mut self, prefix: LinePrefix) {
        let lines = self.selected_line_range();
        let block = self.text[lines].to_owned();
        let has = |line: &str| match prefix {
            LinePrefix::Quote => line.trim_start().starts_with('>'),
            other => LinePrefix::detect(line) == Some(other),
        };
        let all = block.split('\n').filter(|l| !l.trim().is_empty()).all(has);
        let mut number = 0;
        self.edit_lines(|line| {
            if line.trim().is_empty() {
                return line.to_owned();
            }
            if prefix == LinePrefix::Quote {
                return if all {
                    let rest = line.trim_start().strip_prefix('>').unwrap_or(line);
                    rest.strip_prefix(' ').unwrap_or(rest).to_owned()
                } else {
                    format!("> {line}")
                };
            }
            let indent_len = line.len() - line.trim_start().len();
            let (indent, body) = line.split_at(indent_len);
            let body = &body[list_prefix_len(body)..];
            if all {
                return format!("{indent}{body}");
            }
            number += 1;
            let marker = match prefix {
                LinePrefix::Bullet => "- ".to_owned(),
                LinePrefix::Numbered => format!("{number}. "),
                LinePrefix::Task => "- [ ] ".to_owned(),
                LinePrefix::Quote => unreachable!(),
            };
            format!("{indent}{marker}{body}")
        });
    }

    /// Flips `[ ]` ↔ `[x]` on the caret line's task item.
    pub fn toggle_task_checked(&mut self) -> bool {
        let line = line_range_at(&self.text, self.selection.end);
        let text = &self.text[line.clone()];
        let indent = text.len() - text.trim_start().len();
        let body = &text[indent..];
        let replacement = if body.starts_with("- [ ] ") || body.starts_with("* [ ] ") {
            "[x]"
        } else if LinePrefix::detect(body) == Some(LinePrefix::Task) {
            "[ ]"
        } else {
            return false;
        };
        let at = line.start + indent + 2;
        let sel = self.selection();
        self.replace(at..at + 3, replacement, sel);
        true
    }

    /// Wraps the selection as `[text](url)`, or inserts `<url>` / `[url](url)`.
    pub fn insert_link(&mut self, url: &str) {
        let sel = self.selection();
        let dest = link_destination(url);
        let selected = self.text[sel.clone()].to_owned();
        let md = if selected.is_empty() {
            if url.contains("://") && !url.contains([' ', '<', '>']) {
                format!("<{url}>")
            } else {
                format!("[{}]({dest})", escape_link_text(url))
            }
        } else {
            format!("[{}]({dest})", escape_link_text(&selected))
        };
        let end = sel.start + md.len();
        self.replace(sel, &md, end..end);
    }

    /// Inserts `![alt](path)` at the caret.
    pub fn insert_image(&mut self, alt: &str, path: &str) {
        self.insert(&format!(
            "![{}]({})",
            escape_link_text(alt),
            link_destination(path)
        ));
    }

    /// Inserts a GFM table skeleton as its own block; selects the first header cell.
    pub fn insert_table(&mut self, columns: usize, rows: usize) {
        let columns = columns.max(1);
        let header: Vec<String> = (1..=columns).map(|c| format!("Column {c}")).collect();
        let mut table = format!(
            "| {} |\n|{}|\n",
            header.join(" | "),
            vec![" --- "; columns].join("|")
        );
        for _ in 0..rows {
            table.push_str(&format!("|{}|\n", vec!["   "; columns].join("|")));
        }
        let (block, offset) = self.as_block(table.trim_end_matches('\n'));
        let at = self.selection.start;
        let first = at + offset + 2;
        self.replace(self.selection(), &block, first..first + header[0].len());
    }

    /// Inserts a thematic break as its own block.
    pub fn insert_rule(&mut self) {
        let (block, _) = self.as_block("---");
        let at = self.selection.start;
        let end = at + block.len();
        self.replace(self.selection(), &block, end..end);
    }

    /// Inserts the Markdown for `payload` at `offset` as one undo step and
    /// returns the inserted text. Markdown files are not handled here — the
    /// shell opens them (see [`is_markdown_file`]).
    pub fn apply_drop(&mut self, offset: usize, payload: &DropPayload) -> String {
        let offset = self.clamp(offset..offset).start;
        // Only a URL dropped onto the selection wraps it; everything else inserts.
        let on_selection = self.selection.contains(&offset) || self.selection.end == offset;
        let selected = if on_selection && matches!(payload, DropPayload::Url(_)) {
            self.text[self.selection()].to_owned()
        } else {
            String::new()
        };
        let md = match payload {
            DropPayload::Url(url) if !selected.is_empty() => {
                format!(
                    "[{}]({})",
                    escape_link_text(&selected),
                    link_destination(url)
                )
            }
            other => self.drop_markdown(other),
        };
        let range = if selected.is_empty() {
            offset..offset
        } else {
            self.selection()
        };
        let end = range.start + md.len();
        self.replace(range, &md, end..end);
        md
    }

    /// Markdown for a drop payload, with paths relative to the document directory.
    pub fn drop_markdown(&self, payload: &DropPayload) -> String {
        match payload {
            DropPayload::Files(paths) => paths
                .iter()
                .map(|path| {
                    let name = path
                        .file_stem()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                    let dest = link_destination(&self.relative_path(path));
                    if is_image_file(path) {
                        format!("![{}]({dest})", escape_link_text(&name))
                    } else {
                        let file = path
                            .file_name()
                            .map_or(name, |s| s.to_string_lossy().into_owned());
                        format!("[{}]({dest})", escape_link_text(&file))
                    }
                })
                .collect::<Vec<_>>()
                .join(if paths.iter().all(|p| is_image_file(p)) {
                    "\n\n"
                } else {
                    " "
                }),
            DropPayload::Url(url) => {
                let url = url.trim();
                let lower = url.to_ascii_lowercase();
                let is_image = IMAGE_EXTENSIONS.iter().any(|ext| {
                    lower
                        .split(['?', '#'])
                        .next()
                        .unwrap_or("")
                        .ends_with(&format!(".{ext}"))
                });
                if is_image {
                    format!("![]({})", link_destination(url))
                } else if url.contains([' ', '<', '>']) {
                    format!("[{}]({})", escape_link_text(url), link_destination(url))
                } else {
                    format!("<{url}>")
                }
            }
            DropPayload::Text(text) => text.clone(),
        }
    }

    /// `path` relative to the document's directory when possible (forward slashes).
    pub fn relative_path(&self, path: &Path) -> String {
        let rel = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .and_then(|dir| path.strip_prefix(dir).ok())
            .unwrap_or(path);
        rel.to_string_lossy().replace('\\', "/")
    }

    // -- helpers ------------------------------------------------------------

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            selection: self.selection(),
        }
    }

    fn restore(&mut self, snap: Snapshot) {
        self.text = snap.text;
        self.selection = self.clamp(snap.selection);
        self.last_op = LastOp::None;
    }

    fn push_undo(&mut self) {
        self.undo.push(self.snapshot());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    fn clamp(&self, range: Range<usize>) -> Range<usize> {
        let fix = |mut i: usize| {
            i = i.min(self.text.len());
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let (a, b) = (fix(range.start), fix(range.end));
        a.min(b)..a.max(b)
    }

    fn word_at(&self, offset: usize) -> Range<usize> {
        let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '-';
        let start = self.text[..offset]
            .char_indices()
            .rev()
            .take_while(|(_, c)| is_word(*c))
            .last()
            .map_or(offset, |(i, _)| i);
        let end = self.text[offset..]
            .char_indices()
            .find(|(_, c)| !is_word(*c))
            .map_or(self.text.len(), |(i, _)| offset + i);
        start..end
    }

    /// Start of the first selected line to end of the last (without its newline).
    fn selected_line_range(&self) -> Range<usize> {
        let sel = self.selection();
        let start = line_range_at(&self.text, sel.start).start;
        // A selection ending at column 0 of a later line does not include that line.
        let last = if sel.end > sel.start && self.text[..sel.end].ends_with('\n') {
            sel.end - 1
        } else {
            sel.end
        };
        start..line_range_at(&self.text, last).end
    }

    /// Rewrites each selected line, keeping the selection on the same lines.
    fn edit_lines(&mut self, mut f: impl FnMut(&str) -> String) {
        let range = self.selected_line_range();
        let block = self.text[range.clone()].to_owned();
        let (ending, lines): (&str, Vec<&str>) = if block.contains("\r\n") {
            ("\r\n", block.split("\r\n").collect())
        } else {
            ("\n", block.split('\n').collect())
        };
        let rewritten: Vec<String> = lines.iter().map(|l| f(l)).collect();
        let new_block = rewritten.join(ending);
        let was_caret = self.selection.is_empty();
        let new_end = range.start + new_block.len();
        let caret_line_end = range.start + rewritten.first().map_or(0, String::len);
        let selection = if was_caret && lines.len() == 1 {
            caret_line_end..caret_line_end
        } else {
            range.start..new_end
        };
        self.replace(range, &new_block, selection);
    }

    /// Pads `block` with blank lines so it stands alone at the caret; returns
    /// the padded text and the block's offset within it.
    fn as_block(&self, block: &str) -> (String, usize) {
        let before = &self.text[..self.selection.start];
        let after = &self.text[self.selection.end..];
        let lead = if before.is_empty() || before.ends_with("\n\n") {
            ""
        } else if before.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let trail = if after.starts_with("\n\n") {
            ""
        } else if after.starts_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        (format!("{lead}{block}{trail}"), lead.len())
    }
}

fn common_prefix(a: &str, b: &str) -> usize {
    let mut n = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    while !a.is_char_boundary(n) {
        n -= 1;
    }
    n
}

/// Byte range of the line containing `offset`, excluding the newline (and a trailing `\r`).
pub fn line_range_at(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let mut end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    if end > start && text.as_bytes()[end - 1] == b'\r' && end < text.len() {
        end -= 1;
    }
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles_at<'a>(spans: &'a [Span], text: &str, needle: &str) -> Vec<&'a Role> {
        let at = text.find(needle).expect("needle");
        spans
            .iter()
            .filter(|s| s.range.contains(&at))
            .map(|s| &s.role)
            .collect()
    }

    fn slices(spans: &[Span], text: &str, role: &Role) -> Vec<String> {
        spans
            .iter()
            .filter(|s| &s.role == role)
            .map(|s| text[s.range.clone()].to_owned())
            .collect()
    }

    #[test]
    fn analyze_strong_and_emphasis_ranges_match_source() {
        let text = "Some **bold** and *it* text";
        let spans = analyze(text);
        assert_eq!(slices(&spans, text, &Role::Strong), vec!["**bold**"]);
        assert_eq!(slices(&spans, text, &Role::Emphasis), vec!["*it*"]);
        assert_eq!(
            slices(&spans, text, &Role::Marker),
            vec!["**", "**", "*", "*"]
        );
    }

    #[test]
    fn analyze_heading_marks_hashes() {
        let text = "## Title\n\nbody";
        let spans = analyze(text);
        let heading: Vec<_> = spans
            .iter()
            .filter(|s| s.role == Role::Heading(2))
            .collect();
        assert_eq!(heading.len(), 1);
        assert!(text[heading[0].range.clone()].starts_with("## Title"));
        assert_eq!(slices(&spans, text, &Role::Marker), vec!["##"]);
    }

    #[test]
    fn analyze_link_image_code_and_strike() {
        let text = "See [docs](https://x.dev) ![logo](a b.png) `code` ~~old~~";
        let spans = analyze(text);
        assert_eq!(
            slices(
                &spans,
                text,
                &Role::Link {
                    url: "https://x.dev".into()
                }
            ),
            vec!["[docs](https://x.dev)"]
        );
        let markers = slices(&spans, text, &Role::Marker);
        assert!(markers.contains(&"[".to_owned()));
        assert!(markers.contains(&"](https://x.dev)".to_owned()));
        assert_eq!(slices(&spans, text, &Role::InlineCode), vec!["`code`"]);
        assert_eq!(slices(&spans, text, &Role::Strikethrough), vec!["~~old~~"]);
        // `a b.png` is not a valid destination without angle brackets: no image.
        assert!(spans.iter().all(|s| !matches!(s.role, Role::Image { .. })));
        let text = "![logo](<a b.png>)";
        let spans = analyze(text);
        assert!(spans.iter().any(|s| s.role
            == Role::Image {
                url: "a b.png".into()
            }));
    }

    #[test]
    fn analyze_lists_tasks_quotes_and_code_blocks() {
        let text = "- one\n- [x] done\n1. first\n\n> quoted\n\n```rust\nfn x() {}\n```\n\n---\n";
        let spans = analyze(text);
        let bullets = slices(&spans, text, &Role::ListMarker);
        assert_eq!(bullets, vec!["-", "-", "1."]);
        assert_eq!(
            slices(&spans, text, &Role::TaskMarker { checked: true }),
            vec!["[x]"]
        );
        assert!(roles_at(&spans, text, "quoted").contains(&&Role::Quote));
        let markers = slices(&spans, text, &Role::Marker);
        assert!(markers.contains(&">".to_owned()));
        assert!(markers.contains(&"```rust".to_owned()));
        assert!(markers.contains(&"```".to_owned()));
        assert!(roles_at(&spans, text, "fn x").contains(&&Role::CodeBlock));
        assert_eq!(slices(&spans, text, &Role::Rule), vec!["---\n"]);
    }

    #[test]
    fn analyze_tables_mark_pipes() {
        let text = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let spans = analyze(text);
        assert!(spans.iter().any(|s| s.role == Role::Table));
        assert!(roles_at(&spans, text, "a |").contains(&&Role::TableHead));
        let markers = slices(&spans, text, &Role::Marker);
        assert!(markers.iter().any(|m| m.contains("---")));
        assert!(markers.iter().all(|m| !m.contains('1') && !m.contains('a')));
    }

    #[test]
    fn analyze_orders_syntax_after_content_and_handles_unicode() {
        let text = "# Café ☕\n\n**naïve** 日本";
        let spans = analyze(text);
        let first_syntax = spans.iter().position(|s| s.role.is_syntax()).unwrap();
        assert!(spans[first_syntax..].iter().all(|s| s.role.is_syntax()));
        for span in &spans {
            assert!(
                text.is_char_boundary(span.range.start) && text.is_char_boundary(span.range.end)
            );
        }
        assert_eq!(slices(&spans, text, &Role::Strong), vec!["**naïve**"]);
    }

    #[test]
    fn toggle_bold_wraps_and_unwraps_selection() {
        let mut doc = Document::from_text("make this bold");
        doc.set_selection(10..14);
        doc.toggle_inline(InlineFormat::Bold);
        assert_eq!(doc.text(), "make this **bold**");
        assert_eq!(&doc.text()[doc.selection()], "bold");
        assert!(doc.format_at_caret().bold);
        doc.toggle_inline(InlineFormat::Bold);
        assert_eq!(doc.text(), "make this bold");
        assert_eq!(&doc.text()[doc.selection()], "bold");
    }

    #[test]
    fn toggle_italic_inside_bold_and_word_at_caret() {
        let mut doc = Document::from_text("a **word** b");
        doc.set_selection(5..5);
        doc.toggle_inline(InlineFormat::Italic);
        assert_eq!(doc.text(), "a ***word*** b");
        doc.toggle_inline(InlineFormat::Italic);
        assert_eq!(doc.text(), "a **word** b");
        doc.toggle_inline(InlineFormat::Bold);
        assert_eq!(doc.text(), "a word b");
    }

    #[test]
    fn toggle_on_empty_inserts_marker_pair_with_caret_inside() {
        let mut doc = Document::from_text("x ");
        doc.set_selection(2..2);
        doc.toggle_inline(InlineFormat::Code);
        assert_eq!(doc.text(), "x ``");
        assert_eq!(doc.selection(), 3..3);
    }

    #[test]
    fn toggle_strips_markers_included_in_selection() {
        let mut doc = Document::from_text("~~gone~~");
        doc.set_selection(0..8);
        doc.toggle_inline(InlineFormat::Strikethrough);
        assert_eq!(doc.text(), "gone");
    }

    #[test]
    fn headings_apply_replace_and_clear() {
        let mut doc = Document::from_text("Title\nbody");
        doc.set_selection(2..2);
        doc.set_heading(1);
        assert_eq!(doc.text(), "# Title\nbody");
        doc.set_heading(3);
        assert_eq!(doc.text(), "### Title\nbody");
        assert_eq!(doc.format_at_caret().heading, 3);
        doc.set_heading(0);
        assert_eq!(doc.text(), "Title\nbody");
    }

    #[test]
    fn line_prefixes_toggle_over_multiple_lines() {
        let mut doc = Document::from_text("a\nb\n\nc");
        doc.set_selection(0..6);
        doc.toggle_line_prefix(LinePrefix::Numbered);
        assert_eq!(doc.text(), "1. a\n2. b\n\n3. c");
        doc.toggle_line_prefix(LinePrefix::Bullet);
        assert_eq!(doc.text(), "- a\n- b\n\n- c");
        doc.toggle_line_prefix(LinePrefix::Bullet);
        assert_eq!(doc.text(), "a\nb\n\nc");
        doc.toggle_line_prefix(LinePrefix::Task);
        assert_eq!(doc.text(), "- [ ] a\n- [ ] b\n\n- [ ] c");
        doc.set_selection(2..2);
        assert!(doc.toggle_task_checked());
        assert!(doc.text().starts_with("- [x] a"));
        assert_eq!(doc.format_at_caret().list, Some(LinePrefix::Task));
        doc.set_selection(0..1);
        doc.toggle_line_prefix(LinePrefix::Quote);
        assert!(doc.text().starts_with("> - [x] a\n- [ ] b"));
        doc.toggle_line_prefix(LinePrefix::Quote);
        assert!(doc.text().starts_with("- [x] a\n"));
    }

    #[test]
    fn crlf_lines_keep_their_endings() {
        let mut doc = Document::from_text("a\r\nb\r\n");
        doc.set_selection(0..4);
        doc.toggle_line_prefix(LinePrefix::Bullet);
        assert_eq!(doc.text(), "- a\r\n- b\r\n");
    }

    #[test]
    fn links_images_tables_and_rules() {
        let mut doc = Document::from_text("read docs now");
        doc.set_selection(5..9);
        doc.insert_link("https://native-gui.dev/docs");
        assert_eq!(doc.text(), "read [docs](https://native-gui.dev/docs) now");
        let mut doc = Document::from_text("");
        doc.insert_link("https://native-gui.dev");
        assert_eq!(doc.text(), "<https://native-gui.dev>");
        doc.insert_image("shot", "C:\\pics\\my shot.png");
        assert!(doc.text().ends_with("![shot](<C:/pics/my shot.png>)"));
        let mut doc = Document::from_text("intro");
        doc.set_selection(5..5);
        doc.insert_table(2, 1);
        assert_eq!(
            doc.text(),
            "intro\n\n| Column 1 | Column 2 |\n| --- | --- |\n|   |   |\n\n"
        );
        assert_eq!(&doc.text()[doc.selection()], "Column 1");
        assert!(analyze(doc.text()).iter().any(|s| s.role == Role::Table));
        let mut doc = Document::from_text("a\n");
        doc.set_selection(2..2);
        doc.insert_rule();
        assert_eq!(doc.text(), "a\n\n---\n\n");
    }

    #[test]
    fn drops_translate_files_urls_and_text() {
        let mut doc = Document::from_text("start ");
        doc.path = Some(PathBuf::from("/notes/doc.md"));
        let md = doc.drop_markdown(&DropPayload::Files(vec![PathBuf::from(
            "/notes/img/Diagram.PNG",
        )]));
        assert_eq!(md, "![Diagram](img/Diagram.PNG)");
        let md = doc.drop_markdown(&DropPayload::Files(vec![PathBuf::from(
            "/tmp/report final.pdf",
        )]));
        assert_eq!(md, "[report final.pdf](</tmp/report final.pdf>)");
        assert_eq!(
            doc.drop_markdown(&DropPayload::Url("https://e.com/a".into())),
            "<https://e.com/a>"
        );
        assert_eq!(
            doc.drop_markdown(&DropPayload::Url("https://e.com/c.jpg?s=2".into())),
            "![](https://e.com/c.jpg?s=2)"
        );
        let inserted = doc.apply_drop(6, &DropPayload::Text("plain".into()));
        assert_eq!(inserted, "plain");
        assert_eq!(doc.text(), "start plain");
        doc.set_selection(6..11);
        doc.apply_drop(8, &DropPayload::Url("https://e.com".into()));
        assert_eq!(doc.text(), "start [plain](https://e.com)");
        assert!(doc.undo());
        assert_eq!(doc.text(), "start plain");
        // A file dropped at the end of a selection inserts; it never replaces it.
        doc.set_selection(6..11);
        doc.apply_drop(11, &DropPayload::Files(vec![PathBuf::from("/notes/a.png")]));
        assert_eq!(doc.text(), "start plain![a](a.png)");
        assert!(is_markdown_file(Path::new("README.MD")));
        assert!(!is_image_file(Path::new("notes.txt")));
    }

    #[test]
    fn typing_coalesces_and_commands_break_groups() {
        let mut doc = Document::from_text("");
        doc.apply_widget_edit("h", 1..1);
        doc.apply_widget_edit("he", 2..2);
        doc.apply_widget_edit("hey", 3..3);
        doc.set_selection(0..3);
        doc.toggle_inline(InlineFormat::Bold);
        assert_eq!(doc.text(), "**hey**");
        assert!(doc.undo());
        assert_eq!(doc.text(), "hey");
        assert!(doc.undo());
        assert_eq!(doc.text(), "");
        assert!(!doc.undo());
        assert!(doc.redo());
        assert!(doc.redo());
        assert_eq!(doc.text(), "**hey**");
        assert!(!doc.redo());
        // Backspace continues the group at the caret.
        doc.set_selection(7..7);
        doc.apply_widget_edit("**hey*", 6..6);
        doc.apply_widget_edit("**hey", 5..5);
        assert!(doc.undo());
        assert_eq!(doc.text(), "**hey**");
    }

    #[test]
    fn stats_count_words_lines_and_columns() {
        let mut doc = Document::from_text("# Hi there\n\n- ok ☕ — done");
        doc.set_selection(doc.text().len()..doc.text().len());
        let stats = doc.stats();
        assert_eq!(stats.words, 4);
        assert_eq!(stats.line, 3);
        assert_eq!(stats.column, "- ok ☕ — done".chars().count() + 1);
        assert_eq!(stats.chars, doc.text().chars().count());
    }

    #[test]
    fn open_save_round_trip_is_byte_identical_and_tracks_dirty() {
        let dir = std::env::temp_dir().join(format!("markdown-editor-core-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.md");
        let original = "# T\r\n\r\n*x*  \r\ntrailing\r\n";
        fs::write(&path, original).unwrap();
        let mut doc = Document::open(&path).unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(doc.title(), "doc.md — Markdown Editor");
        doc.save().unwrap();
        assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
        doc.set_selection(0..0);
        doc.insert("x");
        assert!(doc.is_dirty());
        assert!(doc.title().starts_with("• "));
        doc.undo();
        assert!(!doc.is_dirty(), "undo back to the saved text is clean");
        assert!(Document::new().save().is_err());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn selection_is_clamped_to_char_boundaries() {
        let mut doc = Document::from_text("é");
        doc.set_selection(1..5);
        assert_eq!(doc.selection(), 0..2);
    }
}
