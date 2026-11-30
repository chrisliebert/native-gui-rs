//! Backend-agnostic piecewise line buffer and code editor core (backlog B-610).
//!
//! Pure-Rust document buffer (`buffer`) per <https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/st-002-styledtext-document-core.md>.
//! Implements a piece table with piecewise line indexing, UTF-8 boundary validation,
//! caret/selection management, undo/redo delta transactions, and save-point tracking.

pub mod buffer;
pub mod syntax;

pub use buffer::{
    BufferError, BufferKind, LineColumn, Piece, PieceTableBuffer, Selection, TextModification,
    TextPosition, TextRange, UndoTransactionToken,
};
pub use syntax::{
    IncrementalLexerCache, KeywordBank, Lexer, LexerProperties, LexerState, LineLexResult,
    StyleId, StyleSpan, SyntaxRules, Token, TokenStream, TokenType,
};
