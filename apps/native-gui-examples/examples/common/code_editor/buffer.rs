//! Piece table piecewise text and line buffer (backlog B-610, ST-002).
//!
//! Normative contract: <https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/st-002-styledtext-document-core.md>.
//!
//! This module implements a high-performance, memory-safe, pure-Rust Piece Table
//! with piecewise line indexing, UTF-8 boundary validation, caret and selection tracking,
//! transactional undo/redo history, save points, and search/replace.

use std::fmt;

/// A 0-based byte position within the UTF-8 document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TextPosition(pub usize);

impl TextPosition {
    pub const ZERO: TextPosition = TextPosition(0);

    #[inline]
    pub const fn new(pos: usize) -> Self {
        Self(pos)
    }

    #[inline]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl From<usize> for TextPosition {
    #[inline]
    fn from(val: usize) -> Self {
        Self(val)
    }
}

impl From<TextPosition> for usize {
    #[inline]
    fn from(pos: TextPosition) -> Self {
        pos.0
    }
}

impl fmt::Display for TextPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A contiguous half-open span of text `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TextRange {
    pub start: TextPosition,
    pub end: TextPosition,
}

impl TextRange {
    #[inline]
    pub fn new(start: TextPosition, end: TextPosition) -> Self {
        debug_assert!(start <= end, "TextRange start must be <= end");
        Self { start, end }
    }

    #[inline]
    pub fn from_bounds(start_byte: usize, end_byte: usize) -> Self {
        Self::new(TextPosition(start_byte), TextPosition(end_byte))
    }

    #[inline]
    pub fn len(self) -> usize {
        self.end.0.saturating_sub(self.start.0)
    }

    #[inline]
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    #[inline]
    pub fn contains(self, pos: TextPosition) -> bool {
        pos >= self.start && pos < self.end
    }

    #[inline]
    pub fn contains_inclusive(self, pos: TextPosition) -> bool {
        pos >= self.start && pos <= self.end
    }
}

/// Position representation in 0-based line and character column coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LineColumn {
    /// 0-based logical line index.
    pub line: usize,
    /// 0-based character (Unicode scalar value) column index.
    pub column: usize,
    /// 0-based byte offset from the start of the line.
    pub byte_offset_in_line: usize,
}

/// Primary document selection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Selection {
    /// Stationary anchor point of the selection.
    pub anchor: TextPosition,
    /// Active moving end (caret position) of the selection.
    pub caret: TextPosition,
}

impl Selection {
    #[inline]
    pub fn collapsed(pos: TextPosition) -> Self {
        Self {
            anchor: pos,
            caret: pos,
        }
    }

    #[inline]
    pub fn is_collapsed(self) -> bool {
        self.anchor == self.caret
    }

    #[inline]
    pub fn range(self) -> TextRange {
        if self.anchor <= self.caret {
            TextRange::new(self.anchor, self.caret)
        } else {
            TextRange::new(self.caret, self.anchor)
        }
    }

    #[inline]
    pub fn is_forward(self) -> bool {
        self.caret >= self.anchor
    }
}

/// Details of a modification applied to the document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextModification {
    pub range: TextRange,
    pub text: String,
    pub lines_added: isize,
    pub undo: bool,
}

/// Token representing an active grouped undo transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UndoTransactionToken(pub u64);

/// Typed errors returned by StyledText and PieceTable operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferError {
    ReadOnly,
    InvalidUtf8Boundary(usize),
    OutOfBounds {
        start: usize,
        end: usize,
        length: usize,
    },
    InvalidRange {
        start: usize,
        end: usize,
    },
    UndoTransactionError(usize),
}

impl fmt::Display for BufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly => write!(f, "Document is in read-only mode"),
            Self::InvalidUtf8Boundary(pos) => {
                write!(
                    f,
                    "Position {} falls within a multi-byte UTF-8 sequence boundary",
                    pos
                )
            }
            Self::OutOfBounds { start, end, length } => {
                write!(
                    f,
                    "Range [{}, {}) is out of bounds for document of length {}",
                    start, end, length
                )
            }
            Self::InvalidRange { start, end } => {
                write!(
                    f,
                    "Start offset {} must not exceed end offset {}",
                    start, end
                )
            }
            Self::UndoTransactionError(depth) => {
                write!(f, "Mismatched undo transaction boundary (depth={})", depth)
            }
        }
    }
}

impl std::error::Error for BufferError {}

/// The buffer source of a piece in the piece table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferKind {
    /// Read-only original text buffer loaded upon creation.
    Original,
    /// Append-only buffer for newly inserted text.
    Add,
}

/// Descriptor of a contiguous piece of text in either the Original or Add buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub buffer: BufferKind,
    pub start: usize,
    pub length: usize,
    pub line_breaks: usize,
}

/// Atomic delta representing an edit step for undo and redo.
#[derive(Debug, Clone)]
pub struct Delta {
    pub position: usize,
    pub deleted_text: String,
    pub inserted_text: String,
    pub piece_index: usize,
    pub old_pieces: Vec<Piece>,
    pub new_pieces: Vec<Piece>,
    pub previous_caret: TextPosition,
    pub previous_anchor: TextPosition,
}

/// An entry in the undo/redo stack.
#[derive(Debug, Clone)]
pub enum HistoryEntry {
    Single {
        id: u64,
        delta: Delta,
    },
    Group {
        id: u64,
        token: UndoTransactionToken,
        deltas: Vec<Delta>,
    },
}

impl HistoryEntry {
    pub fn id(&self) -> u64 {
        match self {
            Self::Single { id, .. } => *id,
            Self::Group { id, .. } => *id,
        }
    }
}

/// A high-performance piece table text buffer with piecewise line indexing.
#[derive(Debug, Clone)]
pub struct PieceTableBuffer {
    /// Initial immutable buffer.
    original: String,
    /// Append-only buffer for user edits.
    add: String,
    /// Ordered list of pieces composing the document.
    pieces: Vec<Piece>,
    /// Read-only flag.
    read_only: bool,
    /// Active selection (anchor and caret).
    selection: Selection,
    /// History of undos.
    undo_stack: Vec<HistoryEntry>,
    /// History of redos.
    redo_stack: Vec<HistoryEntry>,
    /// Transaction nesting depth.
    transaction_depth: usize,
    /// Next unique history entry ID.
    next_entry_id: u64,
    /// Next transaction token ID.
    next_token_id: u64,
    /// Saved history entry ID representing the durable save point.
    saved_entry_id: Option<u64>,
    /// Last applied modification event.
    last_mod: Option<TextModification>,
}

impl Default for PieceTableBuffer {
    fn default() -> Self {
        Self::new("")
    }
}

impl PieceTableBuffer {
    /// Creates a new buffer initialized with `initial_text`.
    pub fn new(initial_text: &str) -> Self {
        Self::with_capacity(initial_text, 0)
    }

    /// Creates a new buffer initialized with `initial_text` and reserved `add` capacity.
    pub fn with_capacity(initial_text: &str, add_capacity: usize) -> Self {
        let original = initial_text.to_string();
        let mut pieces = Vec::new();
        if !original.is_empty() {
            let line_breaks = count_line_breaks(&original);
            pieces.push(Piece {
                buffer: BufferKind::Original,
                start: 0,
                length: original.len(),
                line_breaks,
            });
        }

        Self {
            original,
            add: String::with_capacity(add_capacity),
            pieces,
            read_only: false,
            selection: Selection::collapsed(TextPosition::ZERO),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            transaction_depth: 0,
            next_entry_id: 1,
            next_token_id: 1,
            saved_entry_id: None,
            last_mod: None,
        }
    }

    /// Returns the total document length in UTF-8 bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.pieces.iter().map(|p| p.length).sum()
    }

    /// Returns `true` if the document is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the number of pieces currently in the piece table.
    #[inline]
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    /// Returns a slice of the internal pieces.
    #[inline]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Returns the read-only status of the buffer.
    #[inline]
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Sets the read-only flag.
    #[inline]
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Returns the active selection.
    #[inline]
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Sets the selection, validating boundaries.
    pub fn set_selection(&mut self, selection: Selection) -> Result<(), BufferError> {
        self.validate_position(selection.anchor.0)?;
        self.validate_position(selection.caret.0)?;
        self.selection = selection;
        Ok(())
    }

    /// Returns the current caret position.
    #[inline]
    pub fn caret_position(&self) -> TextPosition {
        self.selection.caret
    }

    /// Sets the caret position and collapses the selection.
    pub fn set_caret_position(&mut self, pos: TextPosition) -> Result<(), BufferError> {
        self.validate_position(pos.0)?;
        self.selection = Selection::collapsed(pos);
        Ok(())
    }

    /// Returns the last emitted text modification, if any.
    #[inline]
    pub fn last_modification(&self) -> Option<&TextModification> {
        self.last_mod.as_ref()
    }

    /// Returns a reference to the substring represented by `piece`.
    #[inline]
    fn piece_str(&self, piece: &Piece) -> &str {
        match piece.buffer {
            BufferKind::Original => &self.original[piece.start..piece.start + piece.length],
            BufferKind::Add => &self.add[piece.start..piece.start + piece.length],
        }
    }

    /// Returns whether `pos` falls on a valid UTF-8 character boundary.
    pub fn is_char_boundary(&self, pos: usize) -> bool {
        let total_len = self.len();
        if pos == 0 || pos == total_len {
            return true;
        }
        if pos > total_len {
            return false;
        }
        let mut accum = 0;
        for piece in &self.pieces {
            let next_accum = accum + piece.length;
            if pos < next_accum {
                let rel = pos - accum;
                let slice = self.piece_str(piece);
                return slice.is_char_boundary(rel);
            } else if pos == next_accum {
                return true;
            }
            accum = next_accum;
        }
        false
    }

    /// Validates that a position is within bounds and on a valid character boundary.
    pub fn validate_position(&self, pos: usize) -> Result<(), BufferError> {
        let length = self.len();
        if pos > length {
            return Err(BufferError::OutOfBounds {
                start: pos,
                end: pos,
                length,
            });
        }
        if !self.is_char_boundary(pos) {
            return Err(BufferError::InvalidUtf8Boundary(pos));
        }
        Ok(())
    }

    /// Validates that a range is ordered, within bounds, and on valid character boundaries.
    pub fn validate_range(&self, start: usize, end: usize) -> Result<(), BufferError> {
        if start > end {
            return Err(BufferError::InvalidRange { start, end });
        }
        let length = self.len();
        if end > length {
            return Err(BufferError::OutOfBounds { start, end, length });
        }
        if !self.is_char_boundary(start) {
            return Err(BufferError::InvalidUtf8Boundary(start));
        }
        if !self.is_char_boundary(end) {
            return Err(BufferError::InvalidUtf8Boundary(end));
        }
        Ok(())
    }

    /// Returns the full text of the document.
    pub fn get_text(&self) -> String {
        let mut out = String::with_capacity(self.len());
        for piece in &self.pieces {
            out.push_str(self.piece_str(piece));
        }
        out
    }

    /// Returns the text within `[start, end)`.
    pub fn get_text_range(&self, start: usize, end: usize) -> Result<String, BufferError> {
        self.validate_range(start, end)?;
        if start == end {
            return Ok(String::new());
        }

        let mut result = String::with_capacity(end - start);
        let mut accum = 0;

        for piece in &self.pieces {
            let piece_end = accum + piece.length;
            if piece_end > start && accum < end {
                let overlap_start = start.max(accum) - accum;
                let overlap_end = end.min(piece_end) - accum;
                let slice = self.piece_str(piece);
                result.push_str(&slice[overlap_start..overlap_end]);
            }
            if accum >= end {
                break;
            }
            accum = piece_end;
        }

        Ok(result)
    }

    /// Returns the currently selected text.
    pub fn selected_text(&self) -> Result<String, BufferError> {
        let range = self.selection.range();
        self.get_text_range(range.start.0, range.end.0)
    }

    /// Inserts `text` at byte position `pos`.
    pub fn insert(&mut self, pos: usize, text: &str) -> Result<(), BufferError> {
        if self.read_only {
            return Err(BufferError::ReadOnly);
        }
        self.validate_position(pos)?;
        if text.is_empty() {
            return Ok(());
        }

        let previous_caret = self.selection.caret;
        let previous_anchor = self.selection.anchor;

        let add_start = self.add.len();
        self.add.push_str(text);
        let line_breaks = count_line_breaks(text);
        let new_piece = Piece {
            buffer: BufferKind::Add,
            start: add_start,
            length: text.len(),
            line_breaks,
        };

        let mut accum = 0;
        let mut target_piece_idx = None;
        let mut rel_offset = 0;

        for (idx, piece) in self.pieces.iter().enumerate() {
            let piece_end = accum + piece.length;
            if pos < piece_end {
                target_piece_idx = Some(idx);
                rel_offset = pos - accum;
                break;
            }
            accum = piece_end;
        }

        let (piece_index, old_pieces, new_pieces) = match target_piece_idx {
            None => {
                let idx = self.pieces.len();
                self.pieces.push(new_piece);
                (idx, Vec::new(), vec![new_piece])
            }
            Some(idx) if rel_offset == 0 => {
                self.pieces.insert(idx, new_piece);
                (idx, Vec::new(), vec![new_piece])
            }
            Some(idx) => {
                let p = self.pieces[idx];
                let slice = self.piece_str(&p);
                let left_slice = &slice[..rel_offset];
                let left_breaks = count_line_breaks(left_slice);
                let right_breaks = p.line_breaks - left_breaks;

                let left_piece = Piece {
                    buffer: p.buffer,
                    start: p.start,
                    length: rel_offset,
                    line_breaks: left_breaks,
                };
                let right_piece = Piece {
                    buffer: p.buffer,
                    start: p.start + rel_offset,
                    length: p.length - rel_offset,
                    line_breaks: right_breaks,
                };

                let replacement = vec![left_piece, new_piece, right_piece];
                self.pieces.splice(idx..=idx, replacement.clone());
                (idx, vec![p], replacement)
            }
        };

        // Adjust selection
        let inserted_len = text.len();
        if self.selection.caret.0 >= pos {
            self.selection.caret.0 += inserted_len;
        }
        if self.selection.anchor.0 >= pos {
            self.selection.anchor.0 += inserted_len;
        }

        let delta = Delta {
            position: pos,
            deleted_text: String::new(),
            inserted_text: text.to_string(),
            piece_index,
            old_pieces,
            new_pieces,
            previous_caret,
            previous_anchor,
        };

        self.push_delta(delta);

        let lines_added = line_breaks as isize;
        self.last_mod = Some(TextModification {
            range: TextRange::from_bounds(pos, pos),
            text: text.to_string(),
            lines_added,
            undo: false,
        });

        Ok(())
    }

    /// Appends `text` to the end of the document.
    pub fn append_text(&mut self, text: &str) -> Result<(), BufferError> {
        let len = self.len();
        self.insert(len, text)
    }

    /// Deletes text in the range `[start, end)`.
    pub fn delete(&mut self, start: usize, end: usize) -> Result<(), BufferError> {
        if self.read_only {
            return Err(BufferError::ReadOnly);
        }
        self.validate_range(start, end)?;
        if start == end {
            return Ok(());
        }

        let deleted_text = self.get_text_range(start, end)?;
        let lines_removed = count_line_breaks(&deleted_text);

        let previous_caret = self.selection.caret;
        let previous_anchor = self.selection.anchor;

        let mut accum = 0;
        let mut start_idx = None;
        let mut start_rel = 0;
        let mut end_idx = None;
        let mut end_rel = 0;

        for (idx, piece) in self.pieces.iter().enumerate() {
            let piece_end = accum + piece.length;
            if start_idx.is_none() && start < piece_end {
                start_idx = Some(idx);
                start_rel = start - accum;
            }
            if end_idx.is_none() && end <= piece_end {
                end_idx = Some(idx);
                end_rel = end - accum;
                break;
            }
            accum = piece_end;
        }

        let s_idx = start_idx.unwrap_or(0);
        let e_idx = end_idx.unwrap_or(self.pieces.len().saturating_sub(1));

        let mut new_pieces = Vec::new();
        if start_rel > 0 {
            let p_start = self.pieces[s_idx];
            let slice = self.piece_str(&p_start);
            let kept = &slice[..start_rel];
            let breaks = count_line_breaks(kept);
            new_pieces.push(Piece {
                buffer: p_start.buffer,
                start: p_start.start,
                length: start_rel,
                line_breaks: breaks,
            });
        }

        if end_rel < self.pieces[e_idx].length {
            let p_end = self.pieces[e_idx];
            let slice = self.piece_str(&p_end);
            let kept = &slice[end_rel..];
            let breaks = count_line_breaks(kept);
            new_pieces.push(Piece {
                buffer: p_end.buffer,
                start: p_end.start + end_rel,
                length: p_end.length - end_rel,
                line_breaks: breaks,
            });
        }

        let old_pieces = self.pieces[s_idx..=e_idx].to_vec();
        self.pieces.splice(s_idx..=e_idx, new_pieces.clone());

        // Adjust selection
        let deleted_len = end - start;
        if self.selection.caret.0 >= end {
            self.selection.caret.0 -= deleted_len;
        } else if self.selection.caret.0 > start {
            self.selection.caret.0 = start;
        }

        if self.selection.anchor.0 >= end {
            self.selection.anchor.0 -= deleted_len;
        } else if self.selection.anchor.0 > start {
            self.selection.anchor.0 = start;
        }

        let delta = Delta {
            position: start,
            deleted_text: deleted_text.clone(),
            inserted_text: String::new(),
            piece_index: s_idx,
            old_pieces,
            new_pieces,
            previous_caret,
            previous_anchor,
        };

        self.push_delta(delta);

        let lines_added = -(lines_removed as isize);
        self.last_mod = Some(TextModification {
            range: TextRange::from_bounds(start, end),
            text: String::new(),
            lines_added,
            undo: false,
        });

        Ok(())
    }

    /// Replaces the range `[start, end)` with `text`.
    pub fn replace(&mut self, start: usize, end: usize, text: &str) -> Result<(), BufferError> {
        let token = self.begin_undo_action()?;
        if start < end {
            self.delete(start, end)?;
        }
        if !text.is_empty() {
            self.insert(start, text)?;
        }
        self.end_undo_action(token)?;
        Ok(())
    }

    /// Replaces the active selection with `text` and collapses the caret.
    pub fn replace_selection(&mut self, text: &str) -> Result<(), BufferError> {
        let range = self.selection.range();
        self.replace(range.start.0, range.end.0, text)?;
        let new_pos = TextPosition(range.start.0 + text.len());
        self.selection = Selection::collapsed(new_pos);
        Ok(())
    }

    /// Clears the entire document.
    pub fn clear_all(&mut self) -> Result<(), BufferError> {
        let len = self.len();
        if len > 0 {
            self.delete(0, len)?;
        }
        Ok(())
    }

    /// Replaces the entire document with `text`.
    pub fn set_text(&mut self, text: &str) -> Result<(), BufferError> {
        let token = self.begin_undo_action()?;
        self.clear_all()?;
        self.insert(0, text)?;
        self.end_undo_action(token)?;
        self.selection = Selection::collapsed(TextPosition::ZERO);
        Ok(())
    }

    // === Line Indexing ===

    /// Returns the total line count (always >= 1).
    #[inline]
    pub fn line_count(&self) -> usize {
        1 + self.pieces.iter().map(|p| p.line_breaks).sum::<usize>()
    }

    /// Returns the 0-based byte offset where `line` starts.
    pub fn line_to_byte(&self, line: usize) -> Result<usize, BufferError> {
        let total_lines = self.line_count();
        if line >= total_lines {
            return Err(BufferError::OutOfBounds {
                start: line,
                end: line,
                length: total_lines,
            });
        }
        if line == 0 {
            return Ok(0);
        }

        let mut seen_breaks = 0;
        let mut doc_offset = 0;

        for piece in &self.pieces {
            if seen_breaks + piece.line_breaks < line {
                seen_breaks += piece.line_breaks;
                doc_offset += piece.length;
            } else {
                let needed = line - seen_breaks;
                let slice = self.piece_str(piece);
                let mut breaks_found = 0;
                for (rel_idx, byte) in slice.bytes().enumerate() {
                    if byte == b'\n' {
                        breaks_found += 1;
                        if breaks_found == needed {
                            return Ok(doc_offset + rel_idx + 1);
                        }
                    }
                }
            }
        }

        Ok(self.len())
    }

    /// Returns the 0-based line index containing `byte_offset`.
    pub fn byte_to_line(&self, byte_offset: usize) -> Result<usize, BufferError> {
        let total_len = self.len();
        if byte_offset > total_len {
            return Err(BufferError::OutOfBounds {
                start: byte_offset,
                end: byte_offset,
                length: total_len,
            });
        }
        let mut line = 0;
        let mut doc_offset = 0;

        for piece in &self.pieces {
            if doc_offset + piece.length <= byte_offset {
                line += piece.line_breaks;
                doc_offset += piece.length;
            } else {
                let rel = byte_offset - doc_offset;
                let slice = &self.piece_str(piece)[..rel];
                line += count_line_breaks(slice);
                return Ok(line);
            }
        }

        Ok(line)
    }

    /// Returns the byte range of `line`, including its trailing newline if present.
    pub fn line_range(&self, line: usize) -> Result<TextRange, BufferError> {
        let total_lines = self.line_count();
        if line >= total_lines {
            return Err(BufferError::OutOfBounds {
                start: line,
                end: line,
                length: total_lines,
            });
        }
        let start = self.line_to_byte(line)?;
        let end = if line + 1 < total_lines {
            self.line_to_byte(line + 1)?
        } else {
            self.len()
        };
        Ok(TextRange::from_bounds(start, end))
    }

    /// Returns the text of `line`, including its trailing newline if present.
    pub fn get_line(&self, line: usize) -> Result<String, BufferError> {
        let range = self.line_range(line)?;
        self.get_text_range(range.start.0, range.end.0)
    }

    /// Returns the text of `line` without trailing `\r` or `\n`.
    pub fn get_line_content(&self, line: usize) -> Result<String, BufferError> {
        let mut text = self.get_line(line)?;
        if text.ends_with('\n') {
            text.pop();
            if text.ends_with('\r') {
                text.pop();
            }
        }
        Ok(text)
    }

    /// Converts a document byte position to line and character column coordinates.
    pub fn line_column_from_position(&self, pos: TextPosition) -> Result<LineColumn, BufferError> {
        self.validate_position(pos.0)?;
        let line = self.byte_to_line(pos.0)?;
        let line_start = self.line_to_byte(line)?;
        let byte_offset_in_line = pos.0 - line_start;
        let line_prefix = self.get_text_range(line_start, pos.0)?;
        let column = line_prefix.chars().count();

        Ok(LineColumn {
            line,
            column,
            byte_offset_in_line,
        })
    }

    /// Converts line and character column coordinates to a document byte position.
    pub fn position_from_line_column(
        &self,
        line_col: LineColumn,
    ) -> Result<TextPosition, BufferError> {
        let total_lines = self.line_count();
        if line_col.line >= total_lines {
            return Err(BufferError::OutOfBounds {
                start: line_col.line,
                end: line_col.line,
                length: total_lines,
            });
        }
        let line_start = self.line_to_byte(line_col.line)?;
        let line_text = self.get_line(line_col.line)?;

        let mut byte_offset = 0;
        let mut char_count = 0;
        for ch in line_text.chars() {
            if char_count == line_col.column || ch == '\n' || ch == '\r' {
                break;
            }
            byte_offset += ch.len_utf8();
            char_count += 1;
        }

        Ok(TextPosition(line_start + byte_offset))
    }

    /// Moves the caret to the start of `line` and collapses the selection.
    pub fn goto_line(&mut self, line: usize) -> Result<(), BufferError> {
        let byte_pos = self.line_to_byte(line)?;
        self.set_caret_position(TextPosition(byte_pos))
    }

    /// Moves the caret to `pos` and collapses the selection.
    pub fn goto_position(&mut self, pos: TextPosition) -> Result<(), BufferError> {
        self.set_caret_position(pos)
    }

    /// Expands the selection to cover the entire document.
    pub fn select_all(&mut self) {
        self.selection = Selection {
            anchor: TextPosition::ZERO,
            caret: TextPosition(self.len()),
        };
    }

    /// Collapses the selection to the current caret position.
    pub fn clear_selection(&mut self) {
        self.selection = Selection::collapsed(self.selection.caret);
    }

    // === Undo & Redo History ===

    fn push_delta(&mut self, delta: Delta) {
        self.redo_stack.clear();
        if self.transaction_depth > 0 {
            if let Some(HistoryEntry::Group { deltas, .. }) = self.undo_stack.last_mut() {
                deltas.push(delta);
                return;
            }
        }

        let id = self.next_entry_id;
        self.next_entry_id += 1;
        self.undo_stack.push(HistoryEntry::Single { id, delta });
    }

    /// Begins a grouped undo transaction.
    pub fn begin_undo_action(&mut self) -> Result<UndoTransactionToken, BufferError> {
        self.transaction_depth += 1;
        let token = UndoTransactionToken(self.next_token_id);
        self.next_token_id += 1;

        if self.transaction_depth == 1 {
            let id = self.next_entry_id;
            self.next_entry_id += 1;
            self.undo_stack.push(HistoryEntry::Group {
                id,
                token,
                deltas: Vec::new(),
            });
        }
        Ok(token)
    }

    /// Ends an undo transaction.
    pub fn end_undo_action(&mut self, token: UndoTransactionToken) -> Result<(), BufferError> {
        if self.transaction_depth == 0 {
            return Err(BufferError::UndoTransactionError(0));
        }

        if self.transaction_depth == 1 {
            if let Some(HistoryEntry::Group { token: tok, .. }) = self.undo_stack.last() {
                if *tok != token {
                    return Err(BufferError::UndoTransactionError(self.transaction_depth));
                }
            }
            self.transaction_depth = 0;
            if let Some(HistoryEntry::Group { deltas, .. }) = self.undo_stack.last() {
                if deltas.is_empty() {
                    self.undo_stack.pop();
                }
            }
        } else {
            self.transaction_depth -= 1;
        }
        Ok(())
    }

    /// Returns `true` if an undo operation is available.
    #[inline]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty() && self.transaction_depth == 0
    }

    /// Returns `true` if a redo operation is available.
    #[inline]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty() && self.transaction_depth == 0
    }

    /// Clears the undo and redo history.
    pub fn empty_undo_buffer(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Undoes the most recent edit or transaction.
    pub fn undo(&mut self) -> Result<Option<TextModification>, BufferError> {
        if self.read_only {
            return Err(BufferError::ReadOnly);
        }
        if !self.can_undo() {
            return Ok(None);
        }

        let entry = self.undo_stack.pop().unwrap();
        let mut last_mod = None;

        match &entry {
            HistoryEntry::Single { delta, .. } => {
                last_mod = Some(self.apply_undo_delta(delta));
            }
            HistoryEntry::Group { deltas, .. } => {
                for delta in deltas.iter().rev() {
                    last_mod = Some(self.apply_undo_delta(delta));
                }
            }
        }

        self.redo_stack.push(entry);
        self.last_mod = last_mod.clone();
        Ok(last_mod)
    }

    fn apply_undo_delta(&mut self, delta: &Delta) -> TextModification {
        // Revert pieces
        let replace_len = delta.new_pieces.len();
        self.pieces.splice(
            delta.piece_index..delta.piece_index + replace_len,
            delta.old_pieces.clone(),
        );

        // Restore caret and anchor
        self.selection = Selection {
            anchor: delta.previous_anchor,
            caret: delta.previous_caret,
        };

        if !delta.inserted_text.is_empty() {
            // Undid an insertion -> text was deleted
            let lines_removed = count_line_breaks(&delta.inserted_text);
            TextModification {
                range: TextRange::from_bounds(
                    delta.position,
                    delta.position + delta.inserted_text.len(),
                ),
                text: String::new(),
                lines_added: -(lines_removed as isize),
                undo: true,
            }
        } else {
            // Undid a deletion -> text was restored
            let lines_added = count_line_breaks(&delta.deleted_text) as isize;
            TextModification {
                range: TextRange::from_bounds(delta.position, delta.position),
                text: delta.deleted_text.clone(),
                lines_added,
                undo: true,
            }
        }
    }

    /// Redoes the most recently undone edit or transaction.
    pub fn redo(&mut self) -> Result<Option<TextModification>, BufferError> {
        if self.read_only {
            return Err(BufferError::ReadOnly);
        }
        if !self.can_redo() {
            return Ok(None);
        }

        let entry = self.redo_stack.pop().unwrap();
        let mut last_mod = None;

        match &entry {
            HistoryEntry::Single { delta, .. } => {
                last_mod = Some(self.apply_redo_delta(delta));
            }
            HistoryEntry::Group { deltas, .. } => {
                for delta in deltas.iter() {
                    last_mod = Some(self.apply_redo_delta(delta));
                }
            }
        }

        self.undo_stack.push(entry);
        self.last_mod = last_mod.clone();
        Ok(last_mod)
    }

    fn apply_redo_delta(&mut self, delta: &Delta) -> TextModification {
        // Apply pieces
        let replace_len = delta.old_pieces.len();
        self.pieces.splice(
            delta.piece_index..delta.piece_index + replace_len,
            delta.new_pieces.clone(),
        );

        if !delta.inserted_text.is_empty() {
            let new_pos = TextPosition(delta.position + delta.inserted_text.len());
            self.selection = Selection::collapsed(new_pos);
            let lines_added = count_line_breaks(&delta.inserted_text) as isize;
            TextModification {
                range: TextRange::from_bounds(delta.position, delta.position),
                text: delta.inserted_text.clone(),
                lines_added,
                undo: false,
            }
        } else {
            let new_pos = TextPosition(delta.position);
            self.selection = Selection::collapsed(new_pos);
            let lines_removed = count_line_breaks(&delta.deleted_text);
            TextModification {
                range: TextRange::from_bounds(
                    delta.position,
                    delta.position + delta.deleted_text.len(),
                ),
                text: String::new(),
                lines_added: -(lines_removed as isize),
                undo: false,
            }
        }
    }

    /// Sets the save point to the current state.
    pub fn set_save_point(&mut self) {
        self.saved_entry_id = self.undo_stack.last().map(|e| e.id());
    }

    /// Returns `true` if the buffer has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        let current_id = self.undo_stack.last().map(|e| e.id());
        current_id != self.saved_entry_id
    }

    // === Search & Replace ===

    /// Finds `query` within `[start_pos, end_pos)`.
    pub fn find_text(
        &self,
        query: &str,
        start_pos: usize,
        end_pos: usize,
        match_case: bool,
        backward: bool,
    ) -> Result<Option<TextRange>, BufferError> {
        self.validate_range(start_pos, end_pos)?;
        if query.is_empty() || start_pos >= end_pos {
            return Ok(None);
        }

        let slice = self.get_text_range(start_pos, end_pos)?;
        let match_offset = if match_case {
            if backward {
                slice.rfind(query)
            } else {
                slice.find(query)
            }
        } else {
            let lower_slice = slice.to_lowercase();
            let lower_query = query.to_lowercase();
            if backward {
                lower_slice.rfind(&lower_query)
            } else {
                lower_slice.find(&lower_query)
            }
        };

        if let Some(rel) = match_offset {
            let start = start_pos + rel;
            let end = start + query.len();
            Ok(Some(TextRange::from_bounds(start, end)))
        } else {
            Ok(None)
        }
    }

    /// Replaces the target range with `replacement`.
    pub fn replace_target(
        &mut self,
        target: TextRange,
        replacement: &str,
    ) -> Result<usize, BufferError> {
        self.replace(target.start.0, target.end.0, replacement)?;
        Ok(replacement.len())
    }

    /// Replaces all occurrences of `query` with `replacement` in a single grouped transaction.
    pub fn replace_all(
        &mut self,
        query: &str,
        replacement: &str,
        match_case: bool,
    ) -> Result<usize, BufferError> {
        if query.is_empty() {
            return Ok(0);
        }
        let token = self.begin_undo_action()?;
        let mut count = 0;
        let mut search_start = 0;

        while search_start < self.len() {
            let found = self.find_text(query, search_start, self.len(), match_case, false)?;
            match found {
                Some(range) => {
                    self.replace(range.start.0, range.end.0, replacement)?;
                    search_start = range.start.0 + replacement.len();
                    count += 1;
                }
                None => break,
            }
        }

        self.end_undo_action(token)?;
        Ok(count)
    }
}

#[inline]
fn count_line_breaks(text: &str) -> usize {
    text.bytes().filter(|&b| b == b'\n').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_buffer_initialization() {
        let buf = PieceTableBuffer::new("");
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.get_text(), "");
        assert_eq!(buf.get_line(0).unwrap(), "");
        assert_eq!(buf.line_to_byte(0).unwrap(), 0);
        assert_eq!(buf.byte_to_line(0).unwrap(), 0);
        assert!(!buf.is_dirty());
        assert!(!buf.can_undo());
        assert!(!buf.can_redo());
    }

    #[test]
    fn test_non_empty_initialization() {
        let text = "Line 1\nLine 2\nLine 3";
        let buf = PieceTableBuffer::new(text);
        assert_eq!(buf.len(), text.len());
        assert_eq!(buf.line_count(), 3);
        assert_eq!(buf.get_text(), text);
        assert_eq!(buf.get_line(0).unwrap(), "Line 1\n");
        assert_eq!(buf.get_line(1).unwrap(), "Line 2\n");
        assert_eq!(buf.get_line(2).unwrap(), "Line 3");
        assert_eq!(buf.get_line_content(0).unwrap(), "Line 1");
        assert_eq!(buf.get_line_content(1).unwrap(), "Line 2");
        assert_eq!(buf.get_line_content(2).unwrap(), "Line 3");
    }

    #[test]
    fn test_utf8_boundary_validation() {
        let text = "Hello, 世界! 🦀";
        let buf = PieceTableBuffer::new(text);
        assert_eq!(buf.len(), text.len());

        // Boundary of ASCII
        assert!(buf.is_char_boundary(0));
        assert!(buf.is_char_boundary(5));

        // '世' is 3 bytes (indices 7, 8, 9)
        assert!(buf.is_char_boundary(7));
        assert!(!buf.is_char_boundary(8));
        assert!(!buf.is_char_boundary(9));
        assert!(buf.is_char_boundary(10));

        // '🦀' is 4 bytes
        let crab_start = text.find('🦀').unwrap();
        assert!(buf.is_char_boundary(crab_start));
        assert!(!buf.is_char_boundary(crab_start + 1));
        assert!(!buf.is_char_boundary(crab_start + 2));
        assert!(!buf.is_char_boundary(crab_start + 3));
        assert!(buf.is_char_boundary(crab_start + 4));

        let mut buf_mut = buf.clone();
        // Inserting inside multi-byte character must fail
        assert_eq!(
            buf_mut.insert(8, "x"),
            Err(BufferError::InvalidUtf8Boundary(8))
        );
        assert_eq!(
            buf_mut.delete(7, 8),
            Err(BufferError::InvalidUtf8Boundary(8))
        );
    }

    #[test]
    fn test_insertions_at_boundaries_and_splits() {
        let mut buf = PieceTableBuffer::new("Hello World");
        // Insert at beginning
        buf.insert(0, "Say: ").unwrap();
        assert_eq!(buf.get_text(), "Say: Hello World");

        // Insert at end
        buf.append_text("!").unwrap();
        assert_eq!(buf.get_text(), "Say: Hello World!");

        // Insert in middle (splitting piece)
        let pos = buf.get_text().find("World").unwrap();
        buf.insert(pos, "Brave ").unwrap();
        assert_eq!(buf.get_text(), "Say: Hello Brave World!");
    }

    #[test]
    fn test_deletions_single_and_cross_piece() {
        let mut buf = PieceTableBuffer::new("Hello Brave World!");
        let start = buf.get_text().find("Brave ").unwrap();
        let end = start + "Brave ".len();
        buf.delete(start, end).unwrap();
        assert_eq!(buf.get_text(), "Hello World!");

        // Delete from start
        buf.delete(0, 6).unwrap();
        assert_eq!(buf.get_text(), "World!");

        // Clear all
        buf.clear_all().unwrap();
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.get_text(), "");
    }

    #[test]
    fn test_line_indexing_and_roundtrips() {
        let text = "First\nSecond Line\n\nFourth Line with 🦀";
        let buf = PieceTableBuffer::new(text);
        assert_eq!(buf.line_count(), 4);

        assert_eq!(buf.line_to_byte(0).unwrap(), 0);
        assert_eq!(buf.line_to_byte(1).unwrap(), 6);
        assert_eq!(buf.line_to_byte(2).unwrap(), 18);
        assert_eq!(buf.line_to_byte(3).unwrap(), 19);
        assert!(buf.line_to_byte(4).is_err());

        assert_eq!(buf.byte_to_line(0).unwrap(), 0);
        assert_eq!(buf.byte_to_line(5).unwrap(), 0);
        assert_eq!(buf.byte_to_line(6).unwrap(), 1);
        assert_eq!(buf.byte_to_line(17).unwrap(), 1);
        assert_eq!(buf.byte_to_line(18).unwrap(), 2);
        assert_eq!(buf.byte_to_line(19).unwrap(), 3);

        // Coordinate round-trip test
        for b in [0, 6, 10, 18, 19, 25] {
            let line_col = buf.line_column_from_position(TextPosition(b)).unwrap();
            let pos_back = buf.position_from_line_column(line_col).unwrap();
            assert_eq!(pos_back.0, b, "Roundtrip failed for byte {}", b);
        }
    }

    #[test]
    fn test_undo_redo_single_edits() {
        let mut buf = PieceTableBuffer::new("Initial");
        buf.insert(7, " Text").unwrap();
        assert_eq!(buf.get_text(), "Initial Text");
        assert!(buf.can_undo());

        let undo_mod = buf.undo().unwrap().unwrap();
        assert_eq!(buf.get_text(), "Initial");
        assert!(undo_mod.undo);
        assert!(buf.can_redo());

        let redo_mod = buf.redo().unwrap().unwrap();
        assert_eq!(buf.get_text(), "Initial Text");
        assert!(!redo_mod.undo);
    }

    #[test]
    fn test_grouped_transactions_and_nested() {
        let mut buf = PieceTableBuffer::new("A");
        let token = buf.begin_undo_action().unwrap();
        buf.append_text("B").unwrap();
        buf.append_text("C").unwrap();

        // Nested transaction
        let token2 = buf.begin_undo_action().unwrap();
        buf.append_text("D").unwrap();
        buf.append_text("E").unwrap();
        buf.end_undo_action(token2).unwrap();

        buf.append_text("F").unwrap();
        buf.end_undo_action(token).unwrap();

        assert_eq!(buf.get_text(), "ABCDEF");

        // Single undo reverts all 5 edits within the transaction
        buf.undo().unwrap();
        assert_eq!(buf.get_text(), "A");
        assert!(!buf.can_undo());

        // Redo restores all 5 edits
        buf.redo().unwrap();
        assert_eq!(buf.get_text(), "ABCDEF");
    }

    #[test]
    fn test_redo_truncation_on_new_edit() {
        let mut buf = PieceTableBuffer::new("Base");
        buf.append_text(" 1").unwrap();
        buf.append_text(" 2").unwrap();
        assert_eq!(buf.get_text(), "Base 1 2");

        buf.undo().unwrap();
        assert_eq!(buf.get_text(), "Base 1");
        assert!(buf.can_redo());

        // New edit truncates redo stack
        buf.append_text(" 3").unwrap();
        assert_eq!(buf.get_text(), "Base 1 3");
        assert!(!buf.can_redo());
    }

    #[test]
    fn test_save_point_and_dirty_tracking() {
        let mut buf = PieceTableBuffer::new("Document");
        assert!(!buf.is_dirty());

        buf.append_text(" edited").unwrap();
        assert!(buf.is_dirty());

        buf.set_save_point();
        assert!(!buf.is_dirty());

        buf.append_text(" again").unwrap();
        assert!(buf.is_dirty());

        // Undoing back to save point clears dirty state
        buf.undo().unwrap();
        assert!(!buf.is_dirty());

        // Undoing past save point marks dirty
        buf.undo().unwrap();
        assert!(buf.is_dirty());

        // Redoing back to save point clears dirty state
        buf.redo().unwrap();
        assert!(!buf.is_dirty());
    }

    #[test]
    fn test_selection_and_caret() {
        let mut buf = PieceTableBuffer::new("The quick brown fox");
        buf.set_selection(Selection {
            anchor: TextPosition(4),
            caret: TextPosition(9),
        })
        .unwrap();
        assert_eq!(buf.selected_text().unwrap(), "quick");

        buf.replace_selection("slow").unwrap();
        assert_eq!(buf.get_text(), "The slow brown fox");
        assert_eq!(buf.caret_position(), TextPosition(8));
        assert!(buf.selection().is_collapsed());

        buf.select_all();
        assert_eq!(buf.selected_text().unwrap(), "The slow brown fox");

        buf.clear_selection();
        assert!(buf.selection().is_collapsed());
    }

    #[test]
    fn test_search_and_replace() {
        let mut buf = PieceTableBuffer::new("Foo Bar foo bar FOO");

        // Case-sensitive forward search
        let found = buf.find_text("foo", 0, buf.len(), true, false).unwrap();
        assert_eq!(found, Some(TextRange::from_bounds(8, 11)));

        // Case-sensitive backward search
        let found_back = buf.find_text("FOO", 0, buf.len(), true, true).unwrap();
        assert_eq!(found_back, Some(TextRange::from_bounds(16, 19)));

        // Case-insensitive search
        let count = buf.replace_all("foo", "baz", false).unwrap();
        assert_eq!(count, 3);
        assert_eq!(buf.get_text(), "baz Bar baz bar baz");
    }

    #[test]
    fn test_read_only_mode() {
        let mut buf = PieceTableBuffer::new("Immutable");
        buf.set_read_only(true);
        assert!(buf.is_read_only());

        assert_eq!(buf.insert(0, "X"), Err(BufferError::ReadOnly));
        assert_eq!(buf.delete(0, 1), Err(BufferError::ReadOnly));
        assert_eq!(buf.replace(0, 1, "Y"), Err(BufferError::ReadOnly));
        assert_eq!(buf.clear_all(), Err(BufferError::ReadOnly));
        assert_eq!(buf.undo(), Err(BufferError::ReadOnly));
        assert_eq!(buf.redo(), Err(BufferError::ReadOnly));
        assert_eq!(buf.get_text(), "Immutable");
    }

    #[test]
    fn test_embedded_nul_policy() {
        let mut buf = PieceTableBuffer::new("Hello\0World");
        assert_eq!(buf.len(), 11);
        assert_eq!(buf.line_count(), 1);
        assert_eq!(buf.get_text(), "Hello\0World");

        buf.insert(5, "\0").unwrap();
        assert_eq!(buf.len(), 12);
        assert_eq!(buf.get_text(), "Hello\0\0World");
    }

    #[test]
    fn test_large_chunk_insertion_1mib() {
        let mut buf = PieceTableBuffer::new("");
        // 1 MiB chunk with periodic newlines
        let chunk_line = "0123456789abcdef\n"; // 17 bytes
        let repeat_count = (1024 * 1024) / chunk_line.len();
        let large_string = chunk_line.repeat(repeat_count);

        buf.insert(0, &large_string).unwrap();
        assert_eq!(buf.len(), large_string.len());
        assert_eq!(buf.line_count(), repeat_count + 1);

        // Verify line retrieval at various positions
        assert_eq!(buf.get_line(0).unwrap(), chunk_line);
        assert_eq!(buf.get_line(repeat_count / 2).unwrap(), chunk_line);
        assert_eq!(buf.get_line(repeat_count).unwrap(), "");

        // Undo and redo of 1 MiB chunk
        buf.undo().unwrap();
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.line_count(), 1);

        buf.redo().unwrap();
        assert_eq!(buf.len(), large_string.len());
        assert_eq!(buf.line_count(), repeat_count + 1);
    }

    #[test]
    fn test_crlf_line_endings() {
        let text = "Header\r\nBody line 1\r\nBody line 2\r\nFooter";
        let buf = PieceTableBuffer::new(text);
        assert_eq!(buf.line_count(), 4);
        assert_eq!(buf.get_line_content(0).unwrap(), "Header");
        assert_eq!(buf.get_line_content(1).unwrap(), "Body line 1");
        assert_eq!(buf.get_line_content(2).unwrap(), "Body line 2");
        assert_eq!(buf.get_line_content(3).unwrap(), "Footer");
    }

    #[test]
    fn test_out_of_bounds_and_invalid_ranges() {
        let mut buf = PieceTableBuffer::new("abc");
        assert_eq!(
            buf.get_text_range(5, 10),
            Err(BufferError::OutOfBounds {
                start: 5,
                end: 10,
                length: 3
            })
        );
        assert_eq!(
            buf.get_text_range(2, 1),
            Err(BufferError::InvalidRange { start: 2, end: 1 })
        );
        assert_eq!(
            buf.delete(5, 6),
            Err(BufferError::OutOfBounds {
                start: 5,
                end: 6,
                length: 3
            })
        );
        assert_eq!(
            buf.line_to_byte(5),
            Err(BufferError::OutOfBounds {
                start: 5,
                end: 5,
                length: 1
            })
        );
        assert_eq!(
            buf.byte_to_line(10),
            Err(BufferError::OutOfBounds {
                start: 10,
                end: 10,
                length: 3
            })
        );
    }

    #[test]
    fn test_transaction_errors() {
        let mut buf = PieceTableBuffer::new("abc");
        // Ending a transaction when none started
        assert_eq!(
            buf.end_undo_action(UndoTransactionToken(99)),
            Err(BufferError::UndoTransactionError(0))
        );

        let token1 = buf.begin_undo_action().unwrap();
        // Ending with wrong token
        assert_eq!(
            buf.end_undo_action(UndoTransactionToken(9999)),
            Err(BufferError::UndoTransactionError(1))
        );
        // Correct token ends transaction
        assert!(buf.end_undo_action(token1).is_ok());
    }

    #[test]
    fn test_delete_across_multiple_split_pieces() {
        let mut buf = PieceTableBuffer::new("Piece1");
        buf.append_text("Piece2").unwrap();
        buf.append_text("Piece3").unwrap();
        buf.append_text("Piece4").unwrap();
        buf.append_text("Piece5").unwrap();
        assert_eq!(buf.get_text(), "Piece1Piece2Piece3Piece4Piece5");

        // Delete from inside Piece2 to inside Piece4
        // "Piece1Pi[ece2Piece3Piece]4Piece5"
        let start = "Piece1Pi".len();
        let end = "Piece1Piece2Piece3Piece".len();
        buf.delete(start, end).unwrap();
        assert_eq!(buf.get_text(), "Piece1Pi4Piece5");

        // Undo restores all pieces and text exactly
        buf.undo().unwrap();
        assert_eq!(buf.get_text(), "Piece1Piece2Piece3Piece4Piece5");

        // Redo restores deletion
        buf.redo().unwrap();
        assert_eq!(buf.get_text(), "Piece1Pi4Piece5");
    }

    #[test]
    fn test_text_modification_events() {
        let mut buf = PieceTableBuffer::new("Hello");

        buf.insert(5, " World\nSecond").unwrap();
        let m = buf.last_modification().unwrap();
        assert_eq!(m.range, TextRange::from_bounds(5, 5));
        assert_eq!(m.text, " World\nSecond");
        assert_eq!(m.lines_added, 1);
        assert!(!m.undo);

        buf.delete(0, 5).unwrap();
        let m2 = buf.last_modification().unwrap();
        assert_eq!(m2.range, TextRange::from_bounds(0, 5));
        assert_eq!(m2.lines_added, 0);
        assert!(!m2.undo);

        let undo_mod = buf.undo().unwrap().unwrap();
        assert!(undo_mod.undo);
        assert_eq!(undo_mod.text, "Hello");
    }
}
