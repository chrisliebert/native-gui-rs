//! MarkPad document engine (PRD `docs/prds/prd-markdown-editor.md`).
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

use std::cell::RefCell;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    TableRow,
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
    Rc::unwrap_or_clone(parse_analysis(text).spans)
}

#[derive(Debug, Clone, Default)]
struct Analysis {
    spans: Rc<Vec<Span>>,
    depths: Vec<usize>,
    paragraphs: Vec<Range<usize>>,
    parsed_bytes: usize,
}

fn parse_analysis(text: &str) -> Analysis {
    let mut content: Vec<(usize, Span)> = Vec::new();
    let mut syntax: Vec<Span> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut paragraphs = Vec::new();

    for (event, range) in Parser::new_ext(text, parser_options()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if stack.is_empty() && matches!(tag, Tag::Paragraph) {
                    paragraphs.push(range.clone());
                }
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
    let (depths, spans) = content
        .into_iter()
        .chain(syntax.into_iter().map(|span| (usize::MAX, span)))
        .unzip();
    Analysis {
        spans: Rc::new(spans),
        depths,
        paragraphs,
        parsed_bytes: text.len(),
    }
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
        Tag::TableRow => (Some(Role::TableRow), Some(Role::Marker)),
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

/// What the user dropped on the editor (the backend drop bridges deliver the native events).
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

/// Undo retains only changed bytes, not a copy of the document per step.
#[derive(Debug, Clone)]
struct Patch {
    start: usize,
    deleted: String,
    inserted: String,
}

#[derive(Debug, Clone)]
struct EditGroup {
    patches: Vec<Patch>,
    before: Range<usize>,
    after: Range<usize>,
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
    /// Words inside the selection (0 for a caret).
    pub selected_words: usize,
    /// Estimated minutes to read the document at [`READING_WPM`].
    pub reading_minutes: usize,
}

/// Reading speed for the status-bar estimate.
pub const READING_WPM: usize = 200;

/// Whole minutes to read `words` at [`READING_WPM`], rounded up.
pub fn reading_minutes(words: usize) -> usize {
    words.div_ceil(READING_WPM)
}

/// What a native edit changed, in post-edit byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetEdit {
    pub start: usize,
    pub deleted_len: usize,
    pub inserted_len: usize,
}

const UNDO_LIMIT: usize = 500;

/// A Markdown document with selection, file binding, and undo history.
#[derive(Debug, Clone)]
pub struct Document {
    text: String,
    selection: Range<usize>,
    path: Option<PathBuf>,
    saved_fingerprint: (usize, u64),
    fingerprint: u64,
    words: usize,
    chars: usize,
    newlines: Vec<usize>,
    analysis: RefCell<Option<Analysis>>,
    structure_revision: u64,
    undo: Vec<EditGroup>,
    redo: Vec<EditGroup>,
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
        let fingerprint = fingerprint(text);
        Self {
            text: text.to_owned(),
            selection: 0..0,
            path: None,
            saved_fingerprint: (text.len(), fingerprint),
            fingerprint,
            words: count_words(text),
            chars: text.chars().count(),
            newlines: text.match_indices('\n').map(|(i, _)| i).collect(),
            analysis: RefCell::new(None),
            structure_revision: 0,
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
        self.saved_fingerprint = (self.text.len(), self.fingerprint);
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
        (self.text.len(), self.fingerprint) != self.saved_fingerprint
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

    /// Shared immutable semantic spans, parsed at most once per revision.
    /// A caller may retain an old snapshot without copying all its runs.
    pub fn spans(&self) -> Rc<Vec<Span>> {
        let mut cache = self.analysis.borrow_mut();
        if cache.is_none() {
            *cache = Some(parse_analysis(&self.text));
        }
        Rc::clone(&cache.as_ref().unwrap().spans)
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
        let line = self.newlines.partition_point(|&i| i < caret) + 1;
        let line_start = if line == 1 {
            0
        } else {
            self.newlines[line - 2] + 1
        };
        let column = before[line_start..].chars().count() + 1;

        let sel = self.selection();
        // A select-all reuses the cached count instead of rescanning.
        let selected_words = if sel.is_empty() {
            0
        } else if sel.len() == self.text.len() {
            self.words
        } else {
            count_words(&self.text[sel])
        };
        Stats {
            words: self.words,
            chars: self.chars,
            line,
            column,
            selected_words,
            reading_minutes: reading_minutes(self.words),
        }
    }

    /// Moves the selection (clamped to char boundaries); breaks the typing group.
    pub fn set_selection(&mut self, range: Range<usize>) {
        self.selection = self.clamp(range);
        self.last_op = LastOp::None;
    }

    /// Syncs a native edit (`TextChanged`) into the model. Consecutive typing at
    /// the caret coalesces into one undo step.
    pub fn apply_widget_edit(
        &mut self,
        new_text: &str,
        new_selection: Range<usize>,
    ) -> Option<WidgetEdit> {
        if new_text == self.text {
            self.set_selection(new_selection);
            return None;
        }
        let prefix = common_prefix(&self.text, new_text);
        let continues = self.last_op == LastOp::Typing
            && (prefix == self.selection.end
                || prefix + 1 >= self.selection.end && prefix <= self.selection.end);
        let suffix = common_suffix(&self.text[prefix..], &new_text[prefix..]);
        let range = prefix..self.text.len() - suffix;
        let inserted = &new_text[prefix..new_text.len() - suffix];
        let edit = WidgetEdit {
            start: prefix,
            deleted_len: range.len(),
            inserted_len: inserted.len(),
        };
        self.record_edit(range, inserted, new_selection, continues);
        self.last_op = LastOp::Typing;
        Some(edit)
    }

    /// Syncs a native edit whose caret the widget did not report: the caret
    /// lands after the changed slice, which is where typing, paste, and
    /// deletion leave it.
    pub fn apply_widget_typing(&mut self, new_text: &str) -> Option<WidgetEdit> {
        let prefix = common_prefix(&self.text, new_text);
        let suffix = common_suffix(&self.text[prefix..], &new_text[prefix..]);
        let caret = new_text.len() - suffix;
        self.apply_widget_edit(new_text, caret..caret)
    }

    /// Replaces `range` with `with`, selecting `new_selection` (absolute, post-edit).
    pub fn replace(&mut self, range: Range<usize>, with: &str, new_selection: Range<usize>) {
        let range = self.clamp(range);
        self.record_edit(range, with, new_selection, false);
        self.last_op = LastOp::None;
    }

    /// Inserts at the caret (replacing the selection), leaving the caret after it.
    pub fn insert(&mut self, text: &str) {
        let sel = self.selection();
        let caret = sel.start + text.len();
        self.replace(sel, text, caret..caret);
    }

    pub fn undo(&mut self) -> bool {
        let Some(group) = self.undo.pop() else {
            return false;
        };
        for patch in group.patches.iter().rev() {
            self.edit_text(
                patch.start..patch.start + patch.inserted.len(),
                &patch.deleted,
            );
        }
        self.selection = group.before.clone();
        self.redo.push(group);
        self.last_op = LastOp::None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(group) = self.redo.pop() else {
            return false;
        };
        for patch in &group.patches {
            self.edit_text(
                patch.start..patch.start + patch.deleted.len(),
                &patch.inserted,
            );
        }
        self.selection = group.after.clone();
        self.undo.push(group);
        self.last_op = LastOp::None;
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
        let dashes: Vec<String> = header
            .iter()
            .map(|cell| format!(" {} ", "-".repeat(cell.len().max(3))))
            .collect();
        let blanks: Vec<String> = header
            .iter()
            .map(|cell| " ".repeat(cell.len() + 2))
            .collect();
        let mut table = format!("| {} |\n|{}|\n", header.join(" | "), dashes.join("|"));
        let blank_row = format!("|{}|\n", blanks.join("|"));
        for _ in 0..rows {
            table.push_str(&blank_row);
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

    fn record_edit(
        &mut self,
        range: Range<usize>,
        with: &str,
        new_selection: Range<usize>,
        continues: bool,
    ) {
        let before = self.selection();
        let patch = Patch {
            start: range.start,
            deleted: self.text[range.clone()].to_owned(),
            inserted: with.to_owned(),
        };
        self.edit_text(range, with);
        self.selection = self.clamp(new_selection);
        if continues && !self.undo.is_empty() {
            let group = self.undo.last_mut().unwrap();
            group.patches.push(patch);
            group.after = self.selection.clone();
        } else {
            self.undo.push(EditGroup {
                patches: vec![patch],
                before,
                after: self.selection(),
            });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    /// The one mutation path, shared by typing, commands, undo and redo.
    fn edit_text(&mut self, range: Range<usize>, with: &str) {
        let delta = with.len() as isize - range.len() as isize;
        // Include adjacent whitespace-delimited tokens: insertion/deletion can
        // join or split words, including punctuation-only and Unicode tokens.
        let word_start = self.text[..range.start]
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8());
        let word_end = self.text[range.end..]
            .char_indices()
            .find(|(_, c)| c.is_whitespace())
            .map_or(self.text.len(), |(i, _)| range.end + i);
        self.words -= count_words(&self.text[word_start..word_end]);
        self.chars = self.chars - self.text[range.clone()].chars().count() + with.chars().count();

        // Polynomial fingerprint supports removal/insertion without hashing the
        // unchanged suffix. Same-length edits do not even need the prefix hash.
        let prefix = if delta == 0 {
            0
        } else {
            fingerprint(&self.text[..range.start])
        };
        let change = prefix
            .wrapping_mul(power(with.len()).wrapping_sub(power(range.len())))
            .wrapping_add(fingerprint(with))
            .wrapping_sub(fingerprint(&self.text[range.clone()]));
        self.fingerprint = self
            .fingerprint
            .wrapping_add(change.wrapping_mul(power(self.text.len() - range.end)));

        let incremental = self
            .analysis
            .get_mut()
            .as_ref()
            .and_then(|a| a.incremental_region(&self.text, &range, with));
        let old_lines = self.newlines.partition_point(|&i| i < range.start)
            ..self.newlines.partition_point(|&i| i < range.end);
        for i in &mut self.newlines[old_lines.end..] {
            *i = i.wrapping_add_signed(delta);
        }
        self.newlines.splice(
            old_lines,
            with.match_indices('\n').map(|(i, _)| range.start + i),
        );
        self.text.replace_range(range.clone(), with);
        self.words += count_words(&self.text[word_start..word_end.wrapping_add_signed(delta)]);
        if let Some(region) = incremental {
            self.analysis
                .get_mut()
                .as_mut()
                .unwrap()
                .splice_region(&self.text, region, delta);
        } else {
            *self.analysis.get_mut() = None;
            self.structure_revision += 1;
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

// ---------------------------------------------------------------------------
// Word-processor commands: find/replace, navigation, lists, tables, HTML
// ---------------------------------------------------------------------------

/// One heading in the document outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineEntry {
    pub level: u8,
    pub title: String,
    /// Byte offset of the heading's first character.
    pub offset: usize,
}

/// Where the caret sits inside a GFM table.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TableCtx {
    /// Line ranges (no newline) of every table row; row 1 is the delimiter.
    lines: Vec<Range<usize>>,
    row: usize,
    col: usize,
    cols: usize,
}

/// Upper bound on lines scanned for list/table context around the caret, so
/// a command never walks a multi-megabyte document.
const CONTEXT_SCAN_LINES: usize = 2_000;

fn find_from(hay: &str, needle: &str, from: usize, match_case: bool) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    if n.is_empty() || n.len() > h.len() || from > h.len() {
        return None;
    }
    if match_case {
        return hay.get(from..)?.find(needle).map(|i| i + from);
    }
    (from..=h.len() - n.len())
        .find(|&i| hay.is_char_boundary(i) && h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn rfind_before(hay: &str, needle: &str, before: usize, match_case: bool) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    let before = before.min(h.len());
    if n.is_empty() || n.len() > before {
        return None;
    }
    if match_case {
        return hay.get(..before)?.rfind(needle);
    }
    (0..=before - n.len())
        .rev()
        .find(|&i| hay.is_char_boundary(i) && h[i..i + n.len()].eq_ignore_ascii_case(n))
}

fn matches_needle(candidate: &str, needle: &str, match_case: bool) -> bool {
    if match_case {
        candidate == needle
    } else {
        candidate.as_bytes().eq_ignore_ascii_case(needle.as_bytes())
    }
}

/// Visible heading text: no `#` markers, closing hashes, or setext underline.
fn heading_title(source: &str) -> String {
    let first = source.lines().next().unwrap_or("").trim();
    let body = first.trim_start_matches('#').trim();
    let body = match body.trim_end_matches('#') {
        stripped if stripped.ends_with(' ') || stripped.is_empty() => stripped.trim_end(),
        _ => body,
    };
    if body.is_empty() {
        "(untitled)".to_owned()
    } else {
        body.to_owned()
    }
}

/// A list item line split into its parts.
struct ListLine<'a> {
    /// Indentation, any `>` quote prefix, and inner indentation.
    lead: &'a str,
    prefix: LinePrefix,
    marker: &'a str,
    body: &'a str,
}

fn parse_list_line(line: &str) -> Option<ListLine<'_>> {
    let mut at = line.len() - line.trim_start().len();
    if line[at..].starts_with('>') {
        at += 1;
        if line[at..].starts_with(' ') {
            at += 1;
        }
        at += line[at..].len() - line[at..].trim_start().len();
    }
    let rest = &line[at..];
    let prefix = LinePrefix::detect(rest)?;
    let len = list_prefix_len(rest);
    Some(ListLine {
        lead: &line[..at],
        prefix,
        marker: &rest[..len],
        body: &rest[len..],
    })
}

fn indent_width(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

fn is_delimiter_row(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells.iter().all(|c| {
            let c = c.trim();
            let inner = c.trim_start_matches(':').trim_end_matches(':');
            !inner.is_empty() && inner.bytes().all(|b| b == b'-')
        })
}

/// Cells of a pipe-table row, trimmed, honouring `\|` escapes.
fn split_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = if inner.ends_with('|') && !inner.ends_with("\\|") {
        &inner[..inner.len() - 1]
    } else {
        inner
    };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut escaped = false;
    for c in inner.chars() {
        if c == '|' && !escaped {
            cells.push(cell.trim().to_owned());
            cell.clear();
        } else {
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    cells.push(cell.trim().to_owned());
    cells
}

/// `| a | b |`, plus the byte offset of each cell's content.
fn format_row(cells: &[String]) -> (String, Vec<usize>) {
    let mut out = String::from("|");
    let mut starts = Vec::with_capacity(cells.len());
    for cell in cells {
        out.push(' ');
        starts.push(out.len());
        out.push_str(cell);
        out.push_str(" |");
    }
    (out, starts)
}

/// Number of unescaped pipes in `line` before `upto`.
fn pipes_before(line: &str, upto: usize) -> usize {
    let mut escaped = false;
    let mut count = 0;
    for (i, c) in line.char_indices() {
        if i >= upto {
            break;
        }
        if c == '|' && !escaped {
            count += 1;
        }
        escaped = c == '\\' && !escaped;
    }
    count
}

impl Document {
    /// Bumped whenever an edit may have changed block structure (headings,
    /// lists, fences), i.e. whenever the paragraph fast path is not taken.
    pub fn structure_revision(&self) -> u64 {
        self.structure_revision
    }

    /// Character (Unicode scalar) offset of byte `offset`, for native APIs.
    pub fn char_offset(&self, offset: usize) -> usize {
        let offset = self.clamp(offset..offset).start;
        self.text[..offset].chars().count()
    }

    /// Byte offset of character offset `chars` (clamped to the end).
    pub fn byte_offset(&self, chars: usize) -> usize {
        self.text
            .char_indices()
            .nth(chars)
            .map_or(self.text.len(), |(i, _)| i)
    }

    /// Selects the next (or previous) match after (before) the selection,
    /// wrapping around. Case-insensitive matching folds ASCII letters only.
    pub fn find(&mut self, needle: &str, forward: bool, match_case: bool) -> Option<Range<usize>> {
        let sel = self.selection();
        let at = if forward {
            find_from(&self.text, needle, sel.end, match_case)
                .or_else(|| find_from(&self.text, needle, 0, match_case))
        } else {
            rfind_before(&self.text, needle, sel.start, match_case)
                .or_else(|| rfind_before(&self.text, needle, self.text.len(), match_case))
        }?;
        let range = at..at + needle.len();
        self.set_selection(range.clone());
        Some(range)
    }

    /// Number of non-overlapping matches.
    pub fn match_count(&self, needle: &str, match_case: bool) -> usize {
        let mut count = 0;
        let mut from = 0;
        while let Some(at) = find_from(&self.text, needle, from, match_case) {
            count += 1;
            from = at + needle.len();
        }
        count
    }

    /// Replaces the selected match (if the selection is one) and selects the
    /// next match. Returns whether a replacement happened.
    pub fn replace_next(&mut self, needle: &str, replacement: &str, match_case: bool) -> bool {
        let sel = self.selection();
        let replaced =
            !needle.is_empty() && matches_needle(&self.text[sel.clone()], needle, match_case);
        if replaced {
            let end = sel.start + replacement.len();
            self.replace(sel, replacement, end..end);
        }
        self.find(needle, true, match_case);
        replaced
    }

    /// Replaces every match as one undo step; returns the count.
    pub fn replace_all(&mut self, needle: &str, replacement: &str, match_case: bool) -> usize {
        let mut matches = Vec::new();
        let mut from = 0;
        while let Some(at) = find_from(&self.text, needle, from, match_case) {
            matches.push(at);
            from = at + needle.len();
        }
        let (Some(&first), Some(&last)) = (matches.first(), matches.last()) else {
            return 0;
        };
        // One patch spanning first..last match keeps the history small.
        let span = first..last + needle.len();
        let mut middle = String::with_capacity(span.len());
        let mut cursor = first;
        for &at in &matches {
            middle.push_str(&self.text[cursor..at]);
            middle.push_str(replacement);
            cursor = at + needle.len();
        }
        let caret = first + middle.len();
        self.replace(span, &middle, caret..caret);
        matches.len()
    }

    /// Moves the caret to the start of 1-based `line` (clamped).
    pub fn go_to_line(&mut self, line: usize) -> Range<usize> {
        let line = line.clamp(1, self.newlines.len() + 1);
        let start = if line == 1 {
            0
        } else {
            self.newlines[line - 2] + 1
        };
        self.set_selection(start..start);
        start..start
    }

    /// Number of lines (a trailing newline starts an empty last line).
    pub fn line_count(&self) -> usize {
        self.newlines.len() + 1
    }

    /// Headings in document order, read from the cached analysis.
    pub fn outline(&self) -> Vec<OutlineEntry> {
        let spans = self.spans();
        let mut out: Vec<OutlineEntry> = spans
            .iter()
            .filter_map(|span| match span.role {
                Role::Heading(level) => Some(OutlineEntry {
                    level,
                    title: heading_title(&self.text[span.range.clone()]),
                    offset: span.range.start,
                }),
                _ => None,
            })
            .collect();
        out.sort_by_key(|entry| entry.offset);
        out
    }

    /// Selects heading `index` of [`Document::outline`] (caret at its text).
    pub fn jump_to_heading(&mut self, index: usize) -> Option<Range<usize>> {
        let entry = self.outline().into_iter().nth(index)?;
        let line_end = line_range_at(&self.text, entry.offset).end;
        let at = entry.offset + heading_prefix_len(&self.text[entry.offset..line_end]);
        self.set_selection(at..at);
        Some(at..at)
    }

    /// After a newline was typed at `newline_at`: continue the list item on
    /// the previous line, or end the list when that item was empty.
    pub fn continue_list(&mut self, newline_at: usize) -> bool {
        let nl_len = if self.text[newline_at..].starts_with("\r\n") {
            2
        } else if self.text[newline_at..].starts_with('\n') {
            1
        } else {
            return false;
        };
        let line = line_range_at(&self.text, newline_at);
        if line.end != newline_at {
            return false;
        }
        let after = newline_at + nl_len;
        let rest_of_line = line_range_at(&self.text, after);
        let Some(item) = parse_list_line(&self.text[line.clone()]) else {
            return false;
        };
        let continues = self.last_op == LastOp::Typing;
        if item.body.trim().is_empty() && rest_of_line.is_empty() {
            // Empty item: remove the bullet; the blank line ends the list.
            let nl = self.text[newline_at..after].to_owned();
            let caret = line.start + nl.len();
            self.record_edit(line.start..after, &nl, caret..caret, continues);
        } else {
            let marker = match item.prefix {
                LinePrefix::Numbered => {
                    let digits = &item.marker[..item.marker.len() - 2];
                    format!("{}. ", digits.parse::<u64>().unwrap_or(0) + 1)
                }
                LinePrefix::Task => format!("{} [ ] ", &item.marker[..1]),
                _ => item.marker.to_owned(),
            };
            let insert = format!("{}{marker}", item.lead);
            let caret = after + insert.len();
            self.record_edit(after..after, &insert, caret..caret, continues);
        }
        self.last_op = LastOp::Typing;
        true
    }

    /// True when the caret line is a list item.
    pub fn caret_in_list(&self) -> bool {
        let line = line_range_at(&self.text, self.selection.end);
        parse_list_line(&self.text[line]).is_some()
    }

    /// Indents (or outdents) the selected list items one nesting level:
    /// under the previous sibling's content column, or back to the parent's
    /// indentation. Returns false when no selected line is a list item.
    pub fn indent_list_items(&mut self, outdent: bool) -> bool {
        let range = self.selected_line_range();
        let block = self.text[range.clone()].to_owned();
        let ending = if block.contains("\r\n") { "\r\n" } else { "\n" };
        let lines: Vec<&str> = block.split(ending).collect();
        if !lines.iter().any(|l| parse_list_line(l).is_some()) {
            return false;
        }
        let mut previous = self.previous_list_lines(range.start);
        let mut rewritten = Vec::with_capacity(lines.len());
        let mut caret_shift: isize = 0;
        for (i, line) in lines.iter().enumerate() {
            let Some(item) = parse_list_line(line) else {
                rewritten.push((*line).to_owned());
                continue;
            };
            if !item.lead.trim().is_empty() {
                // Quoted lists keep their structure untouched.
                rewritten.push((*line).to_owned());
                continue;
            }
            let indent = indent_width(line);
            let target = if outdent {
                previous
                    .iter()
                    .rev()
                    .map(|(ind, _)| *ind)
                    .find(|ind| *ind < indent)
                    .unwrap_or(0)
            } else {
                previous
                    .iter()
                    .rev()
                    .find(|(ind, _)| *ind <= indent)
                    .filter(|(ind, _)| *ind == indent)
                    .map_or(indent + item.marker.len(), |(ind, width)| ind + width)
            };
            let new_line = format!("{}{}", " ".repeat(target), &line[indent..]);
            if i == 0 {
                caret_shift = new_line.len() as isize - line.len() as isize;
            }
            previous.push((target, item.marker.len()));
            rewritten.push(new_line);
        }
        let new_block = rewritten.join(ending);
        if new_block == block {
            return true;
        }
        let selection = if self.selection.is_empty() && lines.len() == 1 {
            let at = self
                .selection
                .end
                .wrapping_add_signed(caret_shift)
                .max(range.start);
            at..at
        } else {
            range.start..range.start + new_block.len()
        };
        self.replace(range, &new_block, selection);
        true
    }

    /// (indent, marker width) of list items in the lines above `before`,
    /// nearest last, stopping at an unindented non-list line.
    fn previous_list_lines(&self, before: usize) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut end = before;
        for _ in 0..CONTEXT_SCAN_LINES {
            if end == 0 {
                break;
            }
            let line = line_range_at(&self.text, end - 1);
            let text = &self.text[line.clone()];
            match parse_list_line(text) {
                Some(item) if item.lead.trim().is_empty() => {
                    found.push((indent_width(text), item.marker.len()))
                }
                None if !text.trim().is_empty() && indent_width(text) == 0 => break,
                _ => {}
            }
            end = line.start;
        }
        found.reverse();
        found
    }

    /// Typed Tab inside a list item: replace the tab with a nesting change.
    pub fn tab_in_list(&mut self, tab_at: usize, outdent: bool) -> bool {
        if !self.text[tab_at..].starts_with('\t') {
            return false;
        }
        let line = line_range_at(&self.text, tab_at);
        let mut stripped = self.text[line.clone()].to_owned();
        stripped.remove(tab_at - line.start);
        if parse_list_line(&stripped).is_none() {
            return false;
        }
        let continues = self.last_op == LastOp::Typing;
        self.record_edit(tab_at..tab_at + 1, "", tab_at..tab_at, continues);
        self.last_op = LastOp::None;
        self.indent_list_items(outdent)
    }

    fn table_at_caret(&self) -> Option<TableCtx> {
        let caret = self.selection.end;
        let is_row = |r: &Range<usize>| {
            let t = &self.text[r.clone()];
            !t.trim().is_empty() && t.contains('|')
        };
        let here = line_range_at(&self.text, caret);
        if !is_row(&here) {
            return None;
        }
        let mut lines = vec![here.clone()];
        let mut start = here.start;
        while start > 0 && lines.len() < CONTEXT_SCAN_LINES {
            let prev = line_range_at(&self.text, start - 1);
            if !is_row(&prev) {
                break;
            }
            start = prev.start;
            lines.insert(0, prev);
        }
        let row = lines.len() - 1;
        let mut end = here.end;
        while lines.len() < 2 * CONTEXT_SCAN_LINES {
            let next_start = match self.text[end..].find('\n') {
                Some(i) => end + i + 1,
                None => break,
            };
            let next = line_range_at(&self.text, next_start);
            if next_start >= self.text.len() || !is_row(&next) {
                break;
            }
            end = next.end;
            lines.push(next);
        }
        if lines.len() < 2 || !is_delimiter_row(&split_row(&self.text[lines[1].clone()])) {
            return None;
        }
        let cols = split_row(&self.text[lines[0].clone()]).len();
        let line = &self.text[here.clone()];
        let pipes = pipes_before(line, caret - here.start);
        let leading = usize::from(line.trim_start().starts_with('|'));
        let col = pipes.saturating_sub(leading).min(cols.saturating_sub(1));
        Some(TableCtx {
            lines,
            row,
            col,
            cols,
        })
    }

    /// True when the caret is inside a GFM pipe table.
    pub fn caret_in_table(&self) -> bool {
        self.table_at_caret().is_some()
    }

    fn line_ending_after(&self, line: &Range<usize>) -> &'static str {
        if self.text[line.end..].starts_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    /// Inserts an empty row above or below the caret row (header and
    /// delimiter rows always get the new row below the delimiter).
    pub fn table_insert_row(&mut self, below: bool) -> bool {
        let Some(table) = self.table_at_caret() else {
            return false;
        };
        let (row, _) = format_row(&vec![String::new(); table.cols]);
        let ending = self.line_ending_after(&table.lines[0]);
        let caret_col = 2;
        if table.row <= 1 || below {
            let anchor = if table.row <= 1 { 1 } else { table.row };
            let at = table.lines[anchor].end;
            let insert = format!("{ending}{row}");
            let caret = at + ending.len() + caret_col;
            self.replace(at..at, &insert, caret..caret);
        } else {
            let at = table.lines[table.row].start;
            let insert = format!("{row}{ending}");
            self.replace(at..at, &insert, at + caret_col..at + caret_col);
        }
        true
    }

    /// Deletes the caret's body row (header and delimiter rows stay).
    pub fn table_delete_row(&mut self) -> bool {
        let Some(table) = self.table_at_caret() else {
            return false;
        };
        if table.row < 2 {
            return false;
        }
        let line = table.lines[table.row].clone();
        let ending = self.line_ending_after(&line);
        let range = if self.text[line.end..].is_empty() || table.row + 1 == table.lines.len() {
            let prev = &table.lines[table.row - 1];
            prev.end..line.end
        } else {
            line.start..line.end + ending.len()
        };
        let caret = table.lines[table.row - 1].start.min(range.start);
        let caret = if range.start == line.start {
            line.start
        } else {
            caret
        };
        self.replace(range, "", caret..caret);
        true
    }

    /// Inserts an empty column left or right of the caret column.
    pub fn table_insert_column(&mut self, right: bool) -> bool {
        let Some(table) = self.table_at_caret() else {
            return false;
        };
        let at = if right { table.col + 1 } else { table.col };
        let cols = table.cols + 1;
        self.rewrite_table(&table, at, |row, cells| {
            let cell = match row {
                0 => format!("Column {cols}"),
                1 => "---".to_owned(),
                _ => String::new(),
            };
            let at = at.min(cells.len());
            cells.insert(at, cell);
        })
    }

    /// Deletes the caret column (a table keeps at least one column).
    pub fn table_delete_column(&mut self) -> bool {
        let Some(table) = self.table_at_caret() else {
            return false;
        };
        if table.cols < 2 {
            return false;
        }
        let col = table.col;
        self.rewrite_table(&table, col.min(table.cols - 2), |_, cells| {
            if col < cells.len() {
                cells.remove(col);
            }
        })
    }

    fn rewrite_table(
        &mut self,
        table: &TableCtx,
        caret_col: usize,
        mut edit: impl FnMut(usize, &mut Vec<String>),
    ) -> bool {
        let ending = self.line_ending_after(&table.lines[0]);
        let span = table.lines[0].start..table.lines[table.lines.len() - 1].end;
        let mut block = String::with_capacity(span.len() + 16 * table.lines.len());
        let mut caret = span.start;
        for (i, line) in table.lines.iter().enumerate() {
            let mut cells = split_row(&self.text[line.clone()]);
            edit(i, &mut cells);
            let (row, starts) = format_row(&cells);
            if i > 0 {
                block.push_str(ending);
            }
            if i == table.row {
                caret = span.start + block.len() + starts.get(caret_col).copied().unwrap_or(2);
            }
            block.push_str(&row);
        }
        self.replace(span, &block, caret..caret);
        true
    }

    /// HTML for the selection, or the whole document when nothing is selected.
    pub fn selection_html(&self) -> String {
        let sel = self.selection();
        if sel.is_empty() {
            to_html(&self.text)
        } else {
            to_html(&self.text[sel])
        }
    }
}

fn escape_html(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// Renders Markdown to an HTML fragment with the editor's own parser options
/// (no extra crates). Raw HTML in the source passes through, as CommonMark
/// specifies; the output is not sanitised.
pub fn to_html(markdown: &str) -> String {
    use pulldown_cmark::{Alignment, CodeBlockKind, LinkType};

    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    // Inside an image: (src, title, alt text so far, nesting depth).
    let mut image: Option<(String, String, String, usize)> = None;
    let mut alignments: Vec<Alignment> = Vec::new();
    let mut cell = 0;
    let mut in_head = false;

    for event in Parser::new_ext(markdown, parser_options()) {
        if let Some((_, _, alt, depth)) = image.as_mut() {
            match event {
                Event::Text(t) | Event::Code(t) => alt.push_str(&t),
                Event::Start(_) => *depth += 1,
                Event::End(TagEnd::Image) if *depth == 0 => {
                    let (src, title, alt, _) = image.take().unwrap_or_default();
                    out.push_str("<img src=\"");
                    escape_html(&src, &mut out);
                    out.push_str("\" alt=\"");
                    escape_html(&alt, &mut out);
                    if !title.is_empty() {
                        out.push_str("\" title=\"");
                        escape_html(&title, &mut out);
                    }
                    out.push_str("\" />");
                }
                Event::End(_) => *depth = depth.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { level, .. } => {
                    out.push_str(&format!("<h{}>", heading_number(level)));
                }
                Tag::BlockQuote(_) => out.push_str("<blockquote>\n"),
                Tag::CodeBlock(kind) => match kind {
                    CodeBlockKind::Fenced(info) if !info.trim().is_empty() => {
                        let lang = info.split_whitespace().next().unwrap_or("");
                        out.push_str("<pre><code class=\"language-");
                        escape_html(lang, &mut out);
                        out.push_str("\">");
                    }
                    _ => out.push_str("<pre><code>"),
                },
                Tag::HtmlBlock => {}
                Tag::List(Some(1)) => out.push_str("<ol>\n"),
                Tag::List(Some(start)) => out.push_str(&format!("<ol start=\"{start}\">\n")),
                Tag::List(None) => out.push_str("<ul>\n"),
                Tag::Item => out.push_str("<li>"),
                Tag::Table(aligns) => {
                    alignments = aligns;
                    out.push_str("<table>\n");
                }
                Tag::TableHead => {
                    in_head = true;
                    cell = 0;
                    out.push_str("<thead>\n<tr>");
                }
                Tag::TableRow => {
                    cell = 0;
                    out.push_str("<tr>");
                }
                Tag::TableCell => {
                    out.push_str(if in_head { "<th" } else { "<td" });
                    match alignments.get(cell) {
                        Some(Alignment::Left) => out.push_str(" style=\"text-align:left\""),
                        Some(Alignment::Center) => out.push_str(" style=\"text-align:center\""),
                        Some(Alignment::Right) => out.push_str(" style=\"text-align:right\""),
                        _ => {}
                    }
                    out.push('>');
                }
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<del>"),
                Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                } => {
                    out.push_str("<a href=\"");
                    if link_type == LinkType::Email && !dest_url.starts_with("mailto:") {
                        out.push_str("mailto:");
                    }
                    escape_html(&dest_url, &mut out);
                    if !title.is_empty() {
                        out.push_str("\" title=\"");
                        escape_html(&title, &mut out);
                    }
                    out.push_str("\">");
                }
                Tag::Image {
                    dest_url, title, ..
                } => image = Some((dest_url.to_string(), title.to_string(), String::new(), 0)),
                _ => {}
            },
            Event::End(end) => match end {
                TagEnd::Paragraph => out.push_str("</p>\n"),
                TagEnd::Heading(level) => {
                    out.push_str(&format!("</h{}>\n", heading_number(level)));
                }
                TagEnd::BlockQuote(_) => out.push_str("</blockquote>\n"),
                TagEnd::CodeBlock => out.push_str("</code></pre>\n"),
                TagEnd::List(true) => out.push_str("</ol>\n"),
                TagEnd::List(false) => out.push_str("</ul>\n"),
                TagEnd::Item => out.push_str("</li>\n"),
                TagEnd::Table => out.push_str("</tbody>\n</table>\n"),
                TagEnd::TableHead => {
                    in_head = false;
                    out.push_str("</tr>\n</thead>\n<tbody>\n");
                }
                TagEnd::TableRow => out.push_str("</tr>\n"),
                TagEnd::TableCell => {
                    out.push_str(if in_head { "</th>" } else { "</td>" });
                    cell += 1;
                }
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</del>"),
                TagEnd::Link => out.push_str("</a>"),
                _ => {}
            },
            Event::Text(text) => escape_html(&text, &mut out),
            Event::Code(code) => {
                out.push_str("<code>");
                escape_html(&code, &mut out);
                out.push_str("</code>");
            }
            Event::Html(html) | Event::InlineHtml(html) => out.push_str(&html),
            Event::SoftBreak => out.push('\n'),
            Event::HardBreak => out.push_str("<br />\n"),
            Event::Rule => out.push_str("<hr />\n"),
            Event::TaskListMarker(checked) => out.push_str(if checked {
                "<input type=\"checkbox\" disabled checked /> "
            } else {
                "<input type=\"checkbox\" disabled /> "
            }),
            _ => {}
        }
    }
    out
}

/// A standalone HTML page around [`to_html`]; `base` resolves relative
/// image links when the page is written away from the document, and
/// `print` asks the browser to open its print dialog once loaded.
pub fn html_document(title: &str, markdown: &str, base: Option<&Path>, print: bool) -> String {
    let mut page =
        String::from("<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<title>");
    escape_html(title, &mut page);
    page.push_str("</title>\n");
    if let Some(dir) = base {
        let absolute = if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(dir)
        };
        let path = absolute.to_string_lossy().into_owned();
        #[cfg(windows)]
        let path = path.replace('\\', "/");
        let mut url = if path.starts_with("//") {
            // A Windows UNC share already supplies the authority separator.
            String::from("file:")
        } else if path.starts_with('/') {
            String::from("file://")
        } else {
            String::from("file:///")
        };
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
                url.push(char::from(byte));
            } else {
                use std::fmt::Write;
                let _ = write!(url, "%{byte:02X}");
            }
        }
        if !url.ends_with('/') {
            url.push('/');
        }
        page.push_str("<base href=\"");
        escape_html(&url, &mut page);
        page.push_str("\">\n");
    }
    page.push_str(
        "<style>body{font-family:system-ui,sans-serif;max-width:46em;margin:2em auto;\
         padding:0 1em;line-height:1.55}pre,code{font-family:ui-monospace,monospace}\
         pre{background:#f4f4f4;padding:.8em;overflow:auto}blockquote{border-left:4px solid #ccc;\
         margin-left:0;padding-left:1em;color:#555}table{border-collapse:collapse}\
         th,td{border:1px solid #ccc;padding:.3em .6em}img{max-width:100%}</style>\n",
    );
    if print {
        page.push_str(
            "<script>window.addEventListener('load',function(){window.print();});</script>\n",
        );
    }
    page.push_str("</head>\n<body>\n");
    page.push_str(&to_html(markdown));
    page.push_str("</body>\n</html>\n");
    page
}

/// A free `name-N.png` path in `dir` for a pasted image.
pub fn pasted_image_path(dir: &Path, stem: &str) -> PathBuf {
    (1..)
        .map(|n| dir.join(format!("{stem}-image-{n}.png")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{stem}-image.png")))
}

fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

fn fingerprint(text: &str) -> u64 {
    text.bytes()
        .fold(0u64, |h, b| h.wrapping_mul(257).wrapping_add(b as u64 + 1))
}

fn power(mut n: usize) -> u64 {
    let (mut result, mut base) = (1u64, 257u64);
    while n > 0 {
        if n & 1 != 0 {
            result = result.wrapping_mul(base);
        }
        base = base.wrapping_mul(base);
        n >>= 1;
    }
    result
}

fn common_suffix(a: &str, b: &str) -> usize {
    let mut n = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take_while(|(x, y)| x == y)
        .count();
    while !a.is_char_boundary(a.len() - n) || !b.is_char_boundary(b.len() - n) {
        n -= 1;
    }
    n
}

impl Analysis {
    /// Deliberately conservative fast path: only inline edits strictly
    /// inside an existing top-level paragraph. Block syntax, newlines, link
    /// definitions/references, fences, lists and containers fall back to a full
    /// parse. Blank lines bounding a paragraph remain untouched, so inline
    /// parsing cannot change the interpretation of any subsequent block.
    fn incremental_region(
        &self,
        text: &str,
        edit: &Range<usize>,
        with: &str,
    ) -> Option<Range<usize>> {
        let plain = |s: &str| !s.contains(['\n', '\r', '[', ']', '<', '>']);
        if !plain(with) || !plain(&text[edit.clone()]) {
            return None;
        }
        let i = self.paragraphs.partition_point(|p| p.start < edit.start);
        let region = self.paragraphs.get(i.checked_sub(1)?)?;
        if edit.end >= region.end {
            return None;
        }
        let block = &text[region.clone()];
        if block.contains(['[', ']', '<', '>']) {
            return None;
        }
        // Do not allow a changed line prefix to become a block opener, a lazy
        // container continuation, a reference definition, or setext underline.
        if !block
            .lines()
            .all(|line| line.chars().next().is_some_and(char::is_alphanumeric))
        {
            return None;
        }
        let line_start = line_range_at(text, edit.start).start;
        if edit.start <= line_start {
            return None;
        }
        Some(region.clone())
    }

    fn splice_region(&mut self, text: &str, region: Range<usize>, delta: isize) {
        let new_end = region.end.wrapping_add_signed(delta);
        let local = parse_analysis(&text[region.start..new_end]);
        let mut entries = Vec::with_capacity(self.spans.len() + local.spans.len());
        for (mut span, depth) in Rc::make_mut(&mut self.spans)
            .drain(..)
            .zip(self.depths.drain(..))
        {
            if span.range.end <= region.start {
                entries.push((depth, span));
            } else if span.range.start >= region.end {
                span.range.start = span.range.start.wrapping_add_signed(delta);
                span.range.end = span.range.end.wrapping_add_signed(delta);
                entries.push((depth, span));
            }
        }
        let retained = entries.len();
        for (mut span, depth) in Rc::unwrap_or_clone(local.spans)
            .into_iter()
            .zip(local.depths)
        {
            span.range.start += region.start;
            span.range.end += region.start;
            entries.push((depth, span));
        }
        // Both old and replacement runs already have the parser's layering
        // order. Merge in linear time rather than sorting the entire scene.
        let local_entries = entries.split_off(retained);
        let mut old = entries.into_iter().peekable();
        let mut new = local_entries.into_iter().peekable();
        let mut merged = Vec::with_capacity(old.len() + new.len());
        while let (Some(a), Some(b)) = (old.peek(), new.peek()) {
            if (a.0, a.1.range.start) <= (b.0, b.1.range.start) {
                merged.push(old.next().unwrap());
            } else {
                merged.push(new.next().unwrap());
            }
        }
        merged.extend(old);
        merged.extend(new);
        let (depths, spans) = merged.into_iter().unzip();
        self.depths = depths;
        self.spans = Rc::new(spans);
        for p in &mut self.paragraphs {
            if p.start == region.start {
                p.end = new_end;
            } else if p.start >= region.end {
                p.start = p.start.wrapping_add_signed(delta);
                p.end = p.end.wrapping_add_signed(delta);
            }
        }
        self.parsed_bytes = new_end - region.start;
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

    fn assert_cached_document(doc: &Document) {
        assert_eq!(doc.spans().as_ref(), &analyze(doc.text()));
        assert_eq!(doc.words, count_words(doc.text()));
        assert_eq!(doc.chars, doc.text().chars().count());
        assert_eq!(doc.fingerprint, fingerprint(doc.text()));
        assert_eq!(
            doc.newlines,
            doc.text()
                .match_indices('\n')
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn unchanged_analysis_is_shared_including_caret_and_stats_refreshes() {
        let mut doc = Document::from_text("# Heading\n\nSome **bold** text\n");
        let first = doc.spans();
        doc.set_selection(22..22);
        let _ = doc.format_at_caret();
        let _ = doc.stats();
        assert!(Rc::ptr_eq(&first, &doc.spans()));
        assert_eq!(first.as_ref(), &analyze(doc.text()));
    }

    #[test]
    fn large_paragraph_edit_parses_only_the_dirty_block_and_undo_uses_patches() {
        // 100k lines, >1 MB; headings, paragraphs, lists and fenced code.
        let section = "# Section\n\nOrdinary **bold** paragraph with café text.\nSecond paragraph line.\n\n- one\n- two\n\n```rust\nlet x = 1;\n```\n\n";
        let original = section.repeat(9_100);
        assert!(original.len() > 1_000_000);
        assert!(original.lines().count() >= 100_000);
        let mut doc = Document::from_text(&original);
        let _ = doc.spans();
        let at = section.len() * 4_167 + section.find("paragraph").unwrap() + 3;
        doc.set_selection(at..at);
        let mut changed = original.clone();
        changed.insert(at, 'é');
        doc.apply_widget_edit(&changed, at + 2..at + 2);
        assert_eq!(doc.text(), changed);
        assert_eq!(doc.selection(), at + 2..at + 2);
        assert!(doc.analysis.borrow().as_ref().unwrap().parsed_bytes < 200);
        assert_cached_document(&doc);
        changed.insert(at + 2, 'x');
        doc.apply_widget_edit(&changed, at + 3..at + 3);
        assert_eq!(doc.undo.len(), 1, "typing coalesces");
        assert_eq!(
            doc.undo[0]
                .patches
                .iter()
                .map(|p| p.deleted.len() + p.inserted.len())
                .sum::<usize>(),
            3
        );
        doc.set_selection(at..at + 3);
        doc.toggle_inline(InlineFormat::Bold);
        let formatted = doc.text().to_owned();
        assert_cached_document(&doc);
        assert!(doc.undo());
        assert_eq!(doc.text(), changed);
        assert!(doc.undo());
        assert_eq!(doc.text(), original);
        assert!(!doc.is_dirty());
        assert!(doc.redo());
        assert!(doc.redo());
        assert_eq!(doc.text(), formatted);
        assert_cached_document(&doc);
    }

    #[test]
    fn inline_syntax_edits_splice_with_identical_layering() {
        let original = "# Earlier\n\nAlpha ***bold italic*** and `code` café.\nSecond plain line.\n\n# Later\n\nOther *text*.\n";
        for (needle, replacement) in [
            ("bold", "~~new~~"),
            ("code", "x`y"),
            ("café", "☕!"),
            ("plain", "**strong**"),
        ] {
            let mut doc = Document::from_text(original);
            let _ = doc.spans();
            let at = original.find(needle).unwrap();
            doc.replace(at..at + needle.len(), replacement, at..at);
            assert!(doc.analysis.borrow().as_ref().unwrap().parsed_bytes < original.len());
            assert_cached_document(&doc);
        }
    }

    #[test]
    fn ambiguous_blocks_and_reference_definitions_fall_back_correctly() {
        for original in [
            "# Head\n\nA [ref] link.\n\n[ref]: /one\n",
            "# Head\n\n```rust\ncode\n```\n\nAfter **bold**.\n",
            "# Head\n\n- first\n\n  continuation\n\n- second\n",
            "# Head\n\n<div>\nhello\n\n</div>\n",
            "# Head\n\nParagraph\n=========\n",
        ] {
            let mut doc = Document::from_text(original);
            let _ = doc.spans();
            let at = original.len() / 2;
            doc.replace(at..at, "\n```\n", at..at);
            assert!(doc.analysis.borrow().is_none());
            assert_cached_document(&doc);
            assert!(doc.undo());
            assert_cached_document(&doc);
        }
    }

    #[test]
    fn diff_edits_keep_capacity_and_preserve_unicode_selection() {
        let mut doc = Document::from_text("Alpha café omega\r\n\r\nNext paragraph.");
        doc.text.reserve(256);
        let ptr = doc.text.as_ptr();
        let capacity = doc.text.capacity();
        doc.apply_widget_edit("Alpha 日本 omega\r\n\r\nNext paragraph.", 12..12);
        assert_eq!(doc.selection(), 12..12);
        assert_eq!(
            doc.text.as_ptr(),
            ptr,
            "replace_range reuses available storage"
        );
        assert_eq!(doc.text.capacity(), capacity);
        assert_cached_document(&doc);
        assert!(doc.undo());
        assert_eq!(doc.text(), "Alpha café omega\r\n\r\nNext paragraph.");
        assert!(!doc.is_dirty());
    }

    #[test]
    fn history_cap_and_retyped_saved_content_keep_dirty_state_correct() {
        let mut doc = Document::from_text("Saved café\r\n");
        doc.replace(0..5, "Other", 0..0);
        assert!(doc.is_dirty());
        doc.replace(0..5, "Saved", 0..0);
        assert!(
            !doc.is_dirty(),
            "matching saved bytes is clean without undo"
        );
        for _ in 0..UNDO_LIMIT + 20 {
            doc.insert("x");
        }
        assert_eq!(doc.undo.len(), UNDO_LIMIT);
        assert!(doc.undo());
        doc.insert("y");
        assert!(!doc.can_redo(), "editing after undo discards redo");
        assert_cached_document(&doc);
    }

    #[test]
    fn varied_edits_match_full_analysis_stats_and_fingerprint() {
        let mut doc = Document::from_text(
            "# Title\r\n\r\nAlpha **beta** gamma.\r\nNext plain line.\r\n\r\n- item\r\n",
        );
        let replacements = ["x", " ", "é", "日本", "", "\n", "**", "[r]: /url\n", "☕"];
        for step in 0..180 {
            let _ = doc.spans();
            let boundaries: Vec<_> = doc
                .text()
                .char_indices()
                .map(|(i, _)| i)
                .chain(std::iter::once(doc.text().len()))
                .collect();
            let index = (step * 13 + 7) % boundaries.len();
            let start = boundaries[index];
            let end = boundaries[(index + step % 3).min(boundaries.len() - 1)];
            let with = replacements[step % replacements.len()];
            doc.replace(start..end, with, start + with.len()..start + with.len());
            assert_cached_document(&doc);
            if step % 7 == 0 {
                doc.undo();
                assert_cached_document(&doc);
                doc.redo();
                assert_cached_document(&doc);
            }
        }
    }

    #[test]
    fn hundred_kb_restyle_complexity_budget_is_block_local() {
        // Deterministic complexity check instead of a noisy CI wall-clock cap.
        let original = "# Heading\n\nOrdinary paragraph with **bold** text.\n\n".repeat(2_000);
        assert!(original.len() >= 100_000);
        let mut doc = Document::from_text(&original);
        let _ = doc.spans();
        let at = original.len() / 2 + "# Heading\n\nOrdinary par".len();
        doc.replace(at..at, "x", at + 1..at + 1);
        let _ = doc.spans();
        assert!(doc.analysis.borrow().as_ref().unwrap().parsed_bytes < 100);
        assert_cached_document(&doc);
    }

    #[test]
    fn find_next_previous_wraps_and_folds_ascii_case() {
        let mut doc = Document::from_text("Alpha beta ALPHA café alpha");
        assert_eq!(doc.find("alpha", true, false), Some(0..5));
        assert_eq!(doc.find("alpha", true, false), Some(11..16));
        assert_eq!(doc.find("alpha", true, true), Some(23..28));
        assert_eq!(
            doc.find("alpha", true, true),
            Some(23..28),
            "wraps to the only exact match"
        );
        doc.set_selection(11..16);
        assert_eq!(doc.find("alpha", false, false), Some(0..5));
        assert_eq!(
            doc.find("alpha", false, false),
            Some(23..28),
            "previous wraps to the end"
        );
        assert_eq!(doc.find("café", true, false), Some(17..22));
        assert_eq!(doc.find("missing", true, false), None);
        assert_eq!(doc.find("", true, false), None);
        assert_eq!(doc.match_count("alpha", false), 3);
    }

    #[test]
    fn replace_next_and_replace_all_are_undoable() {
        let mut doc = Document::from_text("cat Cat cat\r\ndog");
        assert!(
            !doc.replace_next("cat", "dog", true),
            "first call only selects"
        );
        assert_eq!(doc.selection(), 0..3);
        assert!(doc.replace_next("cat", "dog", true));
        assert_eq!(doc.text(), "dog Cat cat\r\ndog");
        assert_eq!(&doc.text()[doc.selection()], "cat");
        assert!(doc.undo());
        assert_eq!(doc.text(), "cat Cat cat\r\ndog");
        assert_eq!(doc.replace_all("cat", "bird", false), 3);
        assert_eq!(doc.text(), "bird bird bird\r\ndog");
        assert_eq!(doc.undo.len(), 1, "replace all is one undo step");
        assert!(doc.undo());
        assert_eq!(doc.text(), "cat Cat cat\r\ndog");
        assert!(!doc.is_dirty());
        assert_eq!(doc.replace_all("zebra", "x", false), 0);
        assert_cached_document(&doc);
    }

    #[test]
    fn go_to_line_clamps_and_uses_the_newline_index() {
        let mut doc = Document::from_text("one\r\ntwo\nthree");
        assert_eq!(doc.line_count(), 3);
        assert_eq!(doc.go_to_line(2), 5..5);
        assert_eq!(doc.stats().line, 2);
        assert_eq!(doc.go_to_line(99), 9..9);
        assert_eq!(doc.go_to_line(0), 0..0);
    }

    #[test]
    fn outline_reads_cached_headings_and_jumps() {
        let text = "# Intro\n\npara\n\n## Details ##\n\n> ### Quoted\n\nSetext\n======\n";
        let mut doc = Document::from_text(text);
        let spans = doc.spans();
        let outline = doc.outline();
        assert!(Rc::ptr_eq(&spans, &doc.spans()), "outline does not reparse");
        let titles: Vec<_> = outline
            .iter()
            .map(|e| (e.level, e.title.as_str()))
            .collect();
        assert_eq!(
            titles,
            vec![(1, "Intro"), (2, "Details"), (3, "Quoted"), (1, "Setext")]
        );
        let at = doc.jump_to_heading(1).unwrap();
        assert_eq!(&doc.text()[at.start..at.start + 7], "Details");
        let at = doc.jump_to_heading(2).unwrap();
        assert_eq!(&doc.text()[at.start..at.start + 6], "Quoted");
        assert!(doc.jump_to_heading(9).is_none());
        // Paragraph typing keeps structure_revision; a new heading bumps it.
        let revision = doc.structure_revision();
        doc.set_selection(11..11);
        doc.insert("x");
        let _ = doc.spans();
        assert_eq!(doc.structure_revision(), revision);
        doc.insert("\n# New\n");
        let _ = doc.spans();
        assert!(doc.structure_revision() > revision);
    }

    fn type_enter(doc: &mut Document) {
        let caret = doc.selection().end;
        let mut next = doc.text().to_owned();
        next.insert(caret, '\n');
        let edit = doc.apply_widget_typing(&next).unwrap();
        assert_eq!(doc.selection(), caret + 1..caret + 1);
        doc.continue_list(edit.start);
    }

    #[test]
    fn enter_continues_bullets_numbers_tasks_and_quotes() {
        for (text, expected) in [
            ("- one", "- one\n- "),
            ("  * one", "  * one\n  * "),
            ("9. nine", "9. nine\n10. "),
            ("- [x] done", "- [x] done\n- [ ] "),
            ("> - quoted", "> - quoted\n> - "),
            ("plain", "plain\n"),
        ] {
            let mut doc = Document::from_text(text);
            doc.set_selection(text.len()..text.len());
            type_enter(&mut doc);
            assert_eq!(doc.text(), expected);
            assert_eq!(doc.selection().end, expected.len());
        }
        // Enter on an empty item leaves the list.
        let mut doc = Document::from_text("- one");
        doc.set_selection(5..5);
        type_enter(&mut doc);
        type_enter(&mut doc);
        assert_eq!(doc.text(), "- one\n\n");
        assert_eq!(doc.selection(), 7..7);
        // Splitting an item mid-line moves the tail into a new item.
        let mut doc = Document::from_text("- abcd");
        doc.set_selection(4..4);
        type_enter(&mut doc);
        assert_eq!(doc.text(), "- ab\n- cd");
        // Enter plus continuation undo together.
        assert!(doc.undo());
        assert_eq!(doc.text(), "- abcd");
    }

    #[test]
    fn tab_and_shift_tab_nest_list_items() {
        let mut doc = Document::from_text("- one\n- two\n1. first\n2. second");
        doc.set_selection(8..8);
        assert!(doc.indent_list_items(false));
        assert_eq!(doc.text(), "- one\n  - two\n1. first\n2. second");
        assert_eq!(doc.selection(), 10..10, "caret follows its text");
        assert!(doc.indent_list_items(true));
        assert_eq!(doc.text(), "- one\n- two\n1. first\n2. second");
        let at = doc.text().find("2.").unwrap();
        doc.set_selection(at..at);
        assert!(doc.indent_list_items(false));
        assert!(doc.text().ends_with("1. first\n   2. second"));
        // A typed tab inside an item becomes indentation.
        let mut doc = Document::from_text("- a\n- b");
        doc.set_selection(7..7);
        doc.apply_widget_typing("- a\n- b\t").unwrap();
        assert!(doc.tab_in_list(7, false));
        assert_eq!(doc.text(), "- a\n  - b");
        let mut doc = Document::from_text("not a list");
        assert!(!doc.indent_list_items(false));
        assert!(!doc.caret_in_list());
    }

    #[test]
    fn table_rows_and_columns_edit_the_source() {
        let table = "intro\n\n| A | B |\n|:--|--:|\n| 1 | 2 |\n| 3 | 4 |\n\nafter";
        let mut doc = Document::from_text(table);
        let at = doc.text().find("1 |").unwrap();
        doc.set_selection(at..at);
        assert!(doc.caret_in_table());
        assert!(doc.table_insert_row(true));
        assert_eq!(
            doc.text(),
            "intro\n\n| A | B |\n|:--|--:|\n| 1 | 2 |\n|  |  |\n| 3 | 4 |\n\nafter"
        );
        assert!(doc.table_delete_row());
        assert_eq!(doc.text(), table);
        doc.set_selection(at..at);
        assert!(doc.table_insert_row(false));
        assert!(doc.text().contains("|--:|\n|  |  |\n| 1 | 2 |"));
        assert!(doc.undo());
        // Header rows insert below the delimiter.
        doc.set_selection(9..9);
        assert!(doc.table_insert_row(false));
        assert!(doc.text().contains("|:--|--:|\n|  |  |\n| 1 |"));
        assert!(doc.undo());
        let b = doc.text().find("2 |").unwrap();
        doc.set_selection(b..b);
        assert!(doc.table_insert_column(true));
        assert_eq!(
            doc.text(),
            "intro\n\n| A | B | Column 3 |\n| :-- | --: | --- |\n| 1 | 2 |  |\n| 3 | 4 |  |\n\nafter"
        );
        assert!(analyze(doc.text()).iter().any(|s| s.role == Role::Table));
        assert!(doc.table_delete_column());
        assert_eq!(
            doc.text(),
            "intro\n\n| A | B |\n| :-- | --: |\n| 1 | 2 |\n| 3 | 4 |\n\nafter"
        );
        doc.set_selection(0..0);
        assert!(!doc.caret_in_table());
        assert!(!doc.table_insert_row(true));
        // Last-row deletion and CRLF.
        let mut doc = Document::from_text("| a |\r\n|---|\r\n| x |");
        doc.set_selection(16..16);
        assert!(doc.table_delete_row());
        assert_eq!(doc.text(), "| a |\r\n|---|");
        assert!(!doc.table_delete_column(), "a single column stays");
    }

    #[test]
    fn reading_time_and_selected_words_use_cached_counts() {
        let text = "word ".repeat(450);
        let mut doc = Document::from_text(&text);
        assert_eq!(doc.stats().reading_minutes, 3);
        assert_eq!(doc.stats().selected_words, 0);
        doc.set_selection(0..10);
        assert_eq!(doc.stats().selected_words, 2);
        doc.set_selection(0..text.len());
        assert_eq!(doc.stats().selected_words, 450);
        assert_eq!(reading_minutes(0), 0);
        assert_eq!(reading_minutes(1), 1);
    }

    #[test]
    fn html_export_covers_blocks_inlines_tables_and_escaping() {
        let md = "# Title & 1 < 2\n\nSome **bold**, *it*, ~~old~~, `a<b`, [link](https://e.com \"T\") ![alt *x*](i.png)\n\n- [x] done\n- open\n\n3. three\n\n> quote\n\n```rust\nlet x = 1 < 2;\n```\n\n| L | R |\n|:-|-:|\n| 1 | 2 |\n\n---\n";
        let html = to_html(md);
        for needle in [
            "<h1>Title &amp; 1 &lt; 2</h1>",
            "<strong>bold</strong>",
            "<em>it</em>",
            "<del>old</del>",
            "<code>a&lt;b</code>",
            "<a href=\"https://e.com\" title=\"T\">link</a>",
            "<img src=\"i.png\" alt=\"alt x\" />",
            "<input type=\"checkbox\" disabled checked /> done",
            "<ol start=\"3\">",
            "<blockquote>",
            "<pre><code class=\"language-rust\">let x = 1 &lt; 2;\n</code></pre>",
            "<th style=\"text-align:left\">L</th>",
            "<td style=\"text-align:right\">2</td>",
            "<hr />",
        ] {
            assert!(html.contains(needle), "missing {needle} in {html}");
        }
        let page = html_document("Doc", "hi", Some(Path::new("/tmp/my docs")), true);
        assert!(page.starts_with("<!DOCTYPE html>"));
        assert!(page.contains("/tmp/my%20docs/\">"));
        assert!(page.contains("window.print()"));
        let mut doc = Document::from_text("a **b** c");
        assert_eq!(doc.selection_html(), "<p>a <strong>b</strong> c</p>\n");
        doc.set_selection(2..7);
        assert_eq!(doc.selection_html(), "<p><strong>b</strong></p>\n");
    }

    #[test]
    fn html_base_url_encodes_reserved_and_unicode_path_characters() {
        let page = html_document(
            "test",
            "![img](photo.png)",
            Some(Path::new("notes #1%/é")),
            true,
        );
        assert!(page.contains("notes%20%231%25/%C3%A9/"), "{page}");
        assert!(
            !page.contains("file://notes"),
            "relative document directories become absolute"
        );
    }

    #[test]
    fn pasted_image_paths_do_not_overwrite() {
        let dir = std::env::temp_dir().join(format!("markdown-paste-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let first = pasted_image_path(&dir, "notes");
        assert_eq!(first.file_name().unwrap(), "notes-image-1.png");
        fs::write(&first, b"x").unwrap();
        assert_eq!(
            pasted_image_path(&dir, "notes").file_name().unwrap(),
            "notes-image-2.png"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn char_offsets_round_trip_for_native_selection() {
        let doc = Document::from_text("é日x");
        assert_eq!(doc.char_offset(5), 2);
        assert_eq!(doc.byte_offset(2), 5);
        assert_eq!(doc.byte_offset(99), 6);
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
            "intro\n\n| Column 1 | Column 2 |\n| -------- | -------- |\n|          |          |\n\n"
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
