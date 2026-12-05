//! Syntax highlighting lexer core and incremental token cache.
//!
//! Normative contract: the `st-003-styledtext-editing-presentation-and-lexing.md` decision record.
//!
//! This module implements a high-performance, memory-safe, pure-Rust syntax lexer
//! for code editors. It provides:
//! - Strongly typed `TokenType` taxonomy (`Keyword`, `Identifier`, `Literal`, `String`,
//!   `Comment`, `Operator`, `Punctuation`, `Whitespace`, `Unknown`).
//! - Comprehensive Rust syntax rule definitions (standard keywords, type identifiers,
//!   line and doc comments, nested block comments, raw and byte strings, numeric literals
//!   with suffixes, compound operators, and punctuation).
//! - Deterministic mapping to `StyleId` and `StyleSpan` presentation primitives.
//! - Multi-line `LexerState` tracking (block comment nesting depth, raw string hashes,
//!   multiline strings).
//! - Incremental line-by-line lexing cache (`IncrementalLexerCache`) with change-propagation
//!   isolation and early-exit state convergence ($p95 \le 100$ ms for 500 lines).
//! - Token stream queries (by line, coordinate, byte offset, type filter, and StyleSpan batches).
//! - Self-contained unit test suite validating recognition, caching, and performance budgets.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

// ============================================================================
// Section 1: Style Identifiers & Spans
// ============================================================================

/// Strongly typed identifier for a syntax or presentation style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StyleId(pub u16);

impl StyleId {
    /// Default document style from which other styles inherit.
    pub const DEFAULT: StyleId = StyleId(0);
    /// Style applied to line numbers in the gutter margin.
    pub const LINE_NUMBER: StyleId = StyleId(1);
    /// Highlight style for matching brace pairs.
    pub const BRACE_LIGHT: StyleId = StyleId(2);
    /// Highlight style for unmatched/bad brace pairs.
    pub const BRACE_BAD: StyleId = StyleId(3);
    /// Style for non-printable control characters.
    pub const CONTROL_CHAR: StyleId = StyleId(4);
    /// Style for indentation guide lines.
    pub const INDENT_GUIDE: StyleId = StyleId(5);
    /// Style for call tip popups.
    pub const CALL_TIP: StyleId = StyleId(6);

    // Predefined Lexer Token Styles (Common across Rust, JSON, Markdown)
    pub const COMMENT: StyleId = StyleId(10);
    pub const COMMENT_LINE: StyleId = StyleId(11);
    pub const COMMENT_DOC: StyleId = StyleId(12);
    pub const NUMBER: StyleId = StyleId(13);
    pub const KEYWORD: StyleId = StyleId(14);
    pub const KEYWORD_TYPE: StyleId = StyleId(15);
    pub const STRING: StyleId = StyleId(16);
    pub const CHARACTER: StyleId = StyleId(17);
    pub const OPERATOR: StyleId = StyleId(18);
    pub const IDENTIFIER: StyleId = StyleId(19);
    pub const PREPROCESSOR: StyleId = StyleId(20);
    pub const REGEX: StyleId = StyleId(21);
    pub const ATTRIBUTE: StyleId = StyleId(22);

    /// Base ID for application-defined custom styles.
    pub const USER_BASE: StyleId = StyleId(32);
}

impl fmt::Display for StyleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StyleId({})", self.0)
    }
}

/// Contiguous range of bytes associated with a specific style ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StyleSpan {
    pub style: StyleId,
    pub start_byte: usize,
    pub length_bytes: usize,
}

impl StyleSpan {
    #[inline]
    pub const fn new(style: StyleId, start_byte: usize, length_bytes: usize) -> Self {
        Self {
            style,
            start_byte,
            length_bytes,
        }
    }

    #[inline]
    pub const fn end_byte(&self) -> usize {
        self.start_byte + self.length_bytes
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.length_bytes == 0
    }
}

/// Strongly typed index for one of four independent keyword banks (0..3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeywordBank(pub u8);

impl KeywordBank {
    /// Primary language keywords (e.g. `fn`, `let`, `match`, `if`, `pub`).
    pub const PRIMARY: KeywordBank = KeywordBank(0);
    /// Secondary keywords or built-in types (e.g. `u32`, `String`, `Option`, `Result`).
    pub const TYPES: KeywordBank = KeywordBank(1);
    /// Documentation keywords or annotations (e.g. `TODO`, `SAFETY`, `PANICS`).
    pub const DOC_KEYWORDS: KeywordBank = KeywordBank(2);
    /// User-defined keywords or macro identifiers.
    pub const USER: KeywordBank = KeywordBank(3);
}

/// Key-value tuning properties passed to the lexer engine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LexerProperties(pub BTreeMap<String, String>);

impl LexerProperties {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|s| s.as_str())
    }

    pub fn is_true(&self, key: &str) -> bool {
        self.get(key)
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    }
}

// ============================================================================
// Section 2: Token Taxonomy & Token Representation
// ============================================================================

/// Semantic category of a syntax token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TokenType {
    #[default]
    Unknown,
    Keyword,
    Identifier,
    Literal,
    String,
    Comment,
    Operator,
    Punctuation,
    Whitespace,
}

impl TokenType {
    /// Returns a human-readable title for the token type.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Keyword => "Keyword",
            Self::Identifier => "Identifier",
            Self::Literal => "Literal",
            Self::String => "String",
            Self::Comment => "Comment",
            Self::Operator => "Operator",
            Self::Punctuation => "Punctuation",
            Self::Whitespace => "Whitespace",
        }
    }

    /// Maps the semantic token type to its canonical styled-text default StyleId.
    pub const fn default_style_id(&self) -> StyleId {
        match self {
            Self::Unknown => StyleId::DEFAULT,
            Self::Keyword => StyleId::KEYWORD,
            Self::Identifier => StyleId::IDENTIFIER,
            Self::Literal => StyleId::NUMBER,
            Self::String => StyleId::STRING,
            Self::Comment => StyleId::COMMENT,
            Self::Operator => StyleId::OPERATOR,
            Self::Punctuation => StyleId::DEFAULT,
            Self::Whitespace => StyleId::DEFAULT,
        }
    }

    #[inline]
    pub const fn is_keyword(&self) -> bool {
        matches!(self, Self::Keyword)
    }

    #[inline]
    pub const fn is_identifier(&self) -> bool {
        matches!(self, Self::Identifier)
    }

    #[inline]
    pub const fn is_literal(&self) -> bool {
        matches!(self, Self::Literal)
    }

    #[inline]
    pub const fn is_string(&self) -> bool {
        matches!(self, Self::String)
    }

    #[inline]
    pub const fn is_comment(&self) -> bool {
        matches!(self, Self::Comment)
    }

    #[inline]
    pub const fn is_operator(&self) -> bool {
        matches!(self, Self::Operator)
    }

    #[inline]
    pub const fn is_punctuation(&self) -> bool {
        matches!(self, Self::Punctuation)
    }

    #[inline]
    pub const fn is_whitespace(&self) -> bool {
        matches!(self, Self::Whitespace)
    }
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// A contiguous slice of text classified with a syntax token type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The high-level token category.
    pub token_type: TokenType,
    /// 0-based byte offset where the token starts (relative to line or document).
    pub start: usize,
    /// 0-based byte offset where the token ends (exclusive).
    pub end: usize,
    /// Optional specific sub-style ID overriding `token_type.default_style_id()`.
    pub style_override: Option<StyleId>,
}

impl Token {
    #[inline]
    pub const fn new(token_type: TokenType, start: usize, end: usize) -> Self {
        Self {
            token_type,
            start,
            end,
            style_override: None,
        }
    }

    #[inline]
    pub const fn with_style(
        token_type: TokenType,
        start: usize,
        end: usize,
        style: StyleId,
    ) -> Self {
        Self {
            token_type,
            start,
            end,
            style_override: Some(style),
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.start >= self.end
    }

    #[inline]
    pub const fn style_id(&self) -> StyleId {
        match self.style_override {
            Some(style) => style,
            None => self.token_type.default_style_id(),
        }
    }

    /// Converts this token to a styled-text `StyleSpan`.
    #[inline]
    pub const fn to_style_span(&self) -> StyleSpan {
        StyleSpan::new(self.style_id(), self.start, self.len())
    }

    /// Converts this token to a styled-text `StyleSpan` adjusted by a base byte offset.
    #[inline]
    pub const fn to_style_span_with_offset(&self, base_offset: usize) -> StyleSpan {
        StyleSpan::new(self.style_id(), base_offset + self.start, self.len())
    }

    /// Checks if a given byte offset lies inside this token's half-open range `[start, end)`.
    #[inline]
    pub const fn contains_offset(&self, offset: usize) -> bool {
        offset >= self.start && offset < self.end
    }

    /// Extracts the text corresponding to this token from the source slice.
    #[inline]
    pub fn slice<'a>(&self, source: &'a str) -> &'a str {
        if self.start <= self.end && self.end <= source.len() {
            &source[self.start..self.end]
        } else {
            ""
        }
    }
}

// ============================================================================
// Section 3: Multi-Line Lexer State
// ============================================================================

/// Lexer state carried over across line boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LexerState {
    /// Standard state: outside of any multiline token.
    #[default]
    Normal,
    /// Inside a multi-line block comment `/* ... */` with nesting depth.
    InBlockComment { depth: u32, is_doc: bool },
    /// Inside a standard multi-line double-quoted string `"..."`.
    InString { is_byte: bool },
    /// Inside a multi-line raw string `r#"..."#` with the specified number of `#` delimiters.
    InRawString { hashes: u8, is_byte: bool },
}

impl LexerState {
    pub const fn is_normal(&self) -> bool {
        matches!(self, Self::Normal)
    }

    pub const fn is_in_comment(&self) -> bool {
        matches!(self, Self::InBlockComment { .. })
    }

    pub const fn is_in_string(&self) -> bool {
        matches!(self, Self::InString { .. } | Self::InRawString { .. })
    }
}

// ============================================================================
// Section 4: Syntax Rule Definition
// ============================================================================

/// Configuration and dictionary rules for a programming language lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxRules {
    /// Language identifier (e.g. "rust", "json").
    pub name: String,
    /// Primary keyword bank (KeywordBank::PRIMARY).
    pub keywords: HashSet<String>,
    /// Types and standard library identifiers (KeywordBank::TYPES).
    pub types: HashSet<String>,
    /// Documentation keywords (KeywordBank::DOC_KEYWORDS).
    pub doc_keywords: HashSet<String>,
    /// Application or user-defined custom keywords (KeywordBank::USER).
    pub user_keywords: HashSet<String>,
    /// Prefix for single-line comments.
    pub line_comment_prefix: &'static str,
    /// Delimiter starting a block comment.
    pub block_comment_start: &'static str,
    /// Delimiter ending a block comment.
    pub block_comment_end: &'static str,
    /// Whether block comments support nesting (like Rust `/* /* ... */ */`).
    pub supports_nested_comments: bool,
    /// Whether language supports raw string literals (`r#"..."#`).
    pub supports_raw_strings: bool,
    /// Whether language supports doc comments (`///` and `//!`).
    pub supports_doc_comments: bool,
}

impl SyntaxRules {
    /// Creates an empty set of syntax rules for a custom language.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            keywords: HashSet::new(),
            types: HashSet::new(),
            doc_keywords: HashSet::new(),
            user_keywords: HashSet::new(),
            line_comment_prefix: "//",
            block_comment_start: "/*",
            block_comment_end: "*/",
            supports_nested_comments: false,
            supports_raw_strings: false,
            supports_doc_comments: false,
        }
    }

    /// Comprehensive, production-grade Rust syntax rules definition.
    pub fn rust() -> Self {
        let mut rules = Self::new("rust");
        rules.supports_nested_comments = true;
        rules.supports_raw_strings = true;
        rules.supports_doc_comments = true;

        // Primary keywords (KeywordBank::PRIMARY)
        const RUST_PRIMARY_KEYWORDS: &[&str] = &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
            "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod",
            "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
            "trait", "true", "type", "unsafe", "use", "where", "while",
            // 2018+ / 2021+ reserved
            "abstract", "become", "box", "do", "final", "macro", "override", "priv", "try",
            "typeof", "unsized", "virtual", "yield",
        ];
        for kw in RUST_PRIMARY_KEYWORDS {
            rules.keywords.insert((*kw).to_string());
        }

        // Built-in types and standard library core types (KeywordBank::TYPES)
        const RUST_BUILTIN_TYPES: &[&str] = &[
            "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
            "f32", "f64", "bool", "char", "str", "String", "Option", "Result", "Some", "None",
            "Ok", "Err", "Vec", "Box", "Rc", "Arc", "Cell", "RefCell", "Duration", "Instant",
            "HashMap", "HashSet", "BTreeMap", "BTreeSet", "Ordering", "Path", "PathBuf",
        ];
        for t in RUST_BUILTIN_TYPES {
            rules.types.insert((*t).to_string());
        }

        // Documentation annotations (KeywordBank::DOC_KEYWORDS)
        const DOC_ANNOTATIONS: &[&str] = &[
            "TODO",
            "FIXME",
            "SAFETY",
            "PANICS",
            "ERRORS",
            "EXAMPLES",
            "NOTE",
            "WARNING",
            "DEPRECATED",
            "HACK",
        ];
        for d in DOC_ANNOTATIONS {
            rules.doc_keywords.insert((*d).to_string());
        }

        rules
    }

    #[inline]
    pub fn is_keyword(&self, word: &str) -> bool {
        self.keywords.contains(word) || self.user_keywords.contains(word)
    }

    #[inline]
    pub fn is_type(&self, word: &str) -> bool {
        self.types.contains(word)
    }

    #[inline]
    pub fn is_doc_keyword(&self, word: &str) -> bool {
        self.doc_keywords.contains(word)
    }

    /// Adds a single keyword to the specified keyword bank.
    pub fn add_keyword(&mut self, bank: KeywordBank, word: impl Into<String>) {
        let w = word.into();
        match bank {
            KeywordBank::PRIMARY => {
                self.keywords.insert(w);
            }
            KeywordBank::TYPES => {
                self.types.insert(w);
            }
            KeywordBank::DOC_KEYWORDS => {
                self.doc_keywords.insert(w);
            }
            KeywordBank::USER => {
                self.user_keywords.insert(w);
            }
            _ => {
                self.user_keywords.insert(w);
            }
        }
    }

    /// Loads whitespace- or newline-delimited keywords into the specified bank (styled-text `set_keywords`).
    pub fn load_keywords(&mut self, bank: KeywordBank, words: &str) {
        for word in words.split_whitespace() {
            if !word.is_empty() {
                self.add_keyword(bank, word);
            }
        }
    }
}

// ============================================================================
// Section 5: Lexer Engine (Line-by-Line Tokenizer)
// ============================================================================

/// Pure tokenizer converting a single line of text into tokens given an entry `LexerState`.
pub struct Lexer<'a> {
    rules: &'a SyntaxRules,
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    state: LexerState,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    pub fn new(rules: &'a SyntaxRules, input: &'a str, initial_state: LexerState) -> Self {
        Self {
            rules,
            input,
            bytes: input.as_bytes(),
            pos: 0,
            state: initial_state,
            tokens: Vec::new(),
        }
    }

    /// Lexes the entire line and returns the resulting token list and ending `LexerState`.
    pub fn tokenize(mut self) -> (Vec<Token>, LexerState) {
        // Handle incoming multi-line state first
        match self.state {
            LexerState::InBlockComment { depth, is_doc } => {
                self.resume_block_comment(depth, is_doc);
            }
            LexerState::InRawString { hashes, is_byte } => {
                self.resume_raw_string(hashes, is_byte);
            }
            LexerState::InString { is_byte } => {
                self.resume_string(is_byte);
            }
            LexerState::Normal => {}
        }

        while self.pos < self.bytes.len() {
            let start = self.pos;
            let b = self.bytes[start];

            // 1. Whitespace
            if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                while self.pos < self.bytes.len()
                    && (self.bytes[self.pos] == b' '
                        || self.bytes[self.pos] == b'\t'
                        || self.bytes[self.pos] == b'\r'
                        || self.bytes[self.pos] == b'\n')
                {
                    self.pos += 1;
                }
                self.tokens
                    .push(Token::new(TokenType::Whitespace, start, self.pos));
                continue;
            }

            // 2. Comments (Line or Block)
            if b == b'/' && self.pos + 1 < self.bytes.len() {
                let next_b = self.bytes[self.pos + 1];
                if next_b == b'/' {
                    // Line comment
                    self.lex_line_comment(start);
                    continue;
                } else if next_b == b'*' {
                    // Block comment
                    self.lex_block_comment(start);
                    continue;
                }
            }

            // 3. Raw Strings: r"...", r#"..."#, br"...", br#"..."#
            if self.rules.supports_raw_strings
                && ((b == b'r' && self.pos + 1 < self.bytes.len())
                    || (b == b'b'
                        && self.pos + 2 < self.bytes.len()
                        && self.bytes[self.pos + 1] == b'r'))
            {
                if let Some(token) = self.try_lex_raw_string() {
                    self.tokens.push(token);
                    continue;
                }
            }

            // 4. Strings: "..." or b"..."
            if b == b'"'
                || (b == b'b'
                    && self.pos + 1 < self.bytes.len()
                    && self.bytes[self.pos + 1] == b'"')
            {
                let is_byte = b == b'b';
                if is_byte {
                    self.pos += 1;
                }
                self.lex_string_literal(start, is_byte);
                continue;
            }

            // 5. Character literals vs Lifetimes: 'c' vs 'a (including b'c')
            if b == b'\''
                || (b == b'b'
                    && self.pos + 1 < self.bytes.len()
                    && self.bytes[self.pos + 1] == b'\'')
            {
                let is_byte = b == b'b';
                let char_start = if is_byte { start + 1 } else { start };
                if let Some(mut token) = self.try_lex_char_or_lifetime(char_start) {
                    if is_byte {
                        token.start = start;
                    }
                    self.tokens.push(token);
                    continue;
                }
            }

            // 6. Numbers: 0x..., 0b..., 0o..., 123.456, 123_u32
            if b.is_ascii_digit() {
                self.lex_number(start);
                continue;
            }

            // 7. Identifiers and Keywords
            if is_ident_start(b) {
                self.lex_ident_or_keyword(start);
                continue;
            }

            // 8. Operators and Punctuation
            self.lex_operator_or_punctuation(start);
        }

        (self.tokens, self.state)
    }

    // --- Sub-tokenizers ---

    fn resume_block_comment(&mut self, mut depth: u32, is_doc: bool) {
        let start = self.pos;
        let style = if is_doc {
            StyleId::COMMENT_DOC
        } else {
            StyleId::COMMENT
        };

        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'/'
                && self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos + 1] == b'*'
                && self.rules.supports_nested_comments
            {
                depth += 1;
                self.pos += 2;
            } else if self.bytes[self.pos] == b'*'
                && self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos + 1] == b'/'
            {
                self.pos += 2;
                depth -= 1;
                if depth == 0 {
                    self.state = LexerState::Normal;
                    self.tokens.push(Token::with_style(
                        TokenType::Comment,
                        start,
                        self.pos,
                        style,
                    ));
                    return;
                }
            } else {
                self.pos += 1;
            }
        }

        // Reached end of line without closing
        self.state = LexerState::InBlockComment { depth, is_doc };
        self.tokens.push(Token::with_style(
            TokenType::Comment,
            start,
            self.pos,
            style,
        ));
    }

    fn resume_raw_string(&mut self, hashes: u8, is_byte: bool) {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'"' {
                // Check if followed by `hashes` '#' characters
                let mut match_hashes = 0;
                let mut check_pos = self.pos + 1;
                while check_pos < self.bytes.len()
                    && self.bytes[check_pos] == b'#'
                    && match_hashes < hashes
                {
                    match_hashes += 1;
                    check_pos += 1;
                }
                if match_hashes == hashes {
                    self.pos = check_pos;
                    self.state = LexerState::Normal;
                    self.tokens
                        .push(Token::new(TokenType::String, start, self.pos));
                    return;
                }
            }
            self.pos += 1;
        }

        // Still in raw string at end of line
        self.state = LexerState::InRawString { hashes, is_byte };
        self.tokens
            .push(Token::new(TokenType::String, start, self.pos));
    }

    fn resume_string(&mut self, is_byte: bool) {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                // Escape sequence
                self.pos += 2;
            } else if b == b'"' {
                self.pos += 1;
                self.state = LexerState::Normal;
                self.tokens
                    .push(Token::new(TokenType::String, start, self.pos));
                return;
            } else {
                self.pos += 1;
            }
        }

        // Reached EOL
        self.state = LexerState::InString { is_byte };
        self.tokens
            .push(Token::new(TokenType::String, start, self.pos));
    }

    fn lex_line_comment(&mut self, start: usize) {
        self.pos += 2; // skip "//"
        let mut is_doc = false;
        if self.rules.supports_doc_comments && self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'/' || b == b'!' {
                is_doc = true;
            }
        }

        // Line comment consumes the rest of the line
        self.pos = self.bytes.len();
        let style = if is_doc {
            StyleId::COMMENT_DOC
        } else {
            StyleId::COMMENT_LINE
        };
        self.tokens.push(Token::with_style(
            TokenType::Comment,
            start,
            self.pos,
            style,
        ));
    }

    fn lex_block_comment(&mut self, start: usize) {
        self.pos += 2; // skip "/*"
        let mut depth = 1;
        let is_doc = self.rules.supports_doc_comments
            && self.pos < self.bytes.len()
            && self.bytes[self.pos] == b'*'
            && (self.pos + 1 == self.bytes.len() || self.bytes[self.pos + 1] != b'*');

        let style = if is_doc {
            StyleId::COMMENT_DOC
        } else {
            StyleId::COMMENT
        };

        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'/'
                && self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos + 1] == b'*'
                && self.rules.supports_nested_comments
            {
                depth += 1;
                self.pos += 2;
            } else if self.bytes[self.pos] == b'*'
                && self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos + 1] == b'/'
            {
                self.pos += 2;
                depth -= 1;
                if depth == 0 {
                    self.tokens.push(Token::with_style(
                        TokenType::Comment,
                        start,
                        self.pos,
                        style,
                    ));
                    return;
                }
            } else {
                self.pos += 1;
            }
        }

        // Unfinished at EOL -> multiline comment
        self.state = LexerState::InBlockComment { depth, is_doc };
        self.tokens.push(Token::with_style(
            TokenType::Comment,
            start,
            self.pos,
            style,
        ));
    }

    fn try_lex_raw_string(&mut self) -> Option<Token> {
        let start = self.pos;
        let mut cur = start;
        let is_byte = if self.bytes[cur] == b'b' {
            cur += 1;
            true
        } else {
            false
        };

        if cur >= self.bytes.len() || self.bytes[cur] != b'r' {
            return None;
        }
        cur += 1;

        // Count '#'
        let mut hashes = 0u8;
        while cur < self.bytes.len() && self.bytes[cur] == b'#' {
            hashes = hashes.saturating_add(1);
            cur += 1;
        }

        if cur >= self.bytes.len() || self.bytes[cur] != b'"' {
            return None;
        }
        cur += 1; // skip opening '"'

        // Scan for matching `"` followed by `hashes` '#'
        while cur < self.bytes.len() {
            if self.bytes[cur] == b'"' {
                let mut match_hashes = 0;
                let mut check_pos = cur + 1;
                while check_pos < self.bytes.len()
                    && self.bytes[check_pos] == b'#'
                    && match_hashes < hashes
                {
                    match_hashes += 1;
                    check_pos += 1;
                }
                if match_hashes == hashes {
                    self.pos = check_pos;
                    return Some(Token::new(TokenType::String, start, self.pos));
                }
            }
            cur += 1;
        }

        // Unclosed raw string on this line -> state transition
        self.pos = cur;
        self.state = LexerState::InRawString { hashes, is_byte };
        Some(Token::new(TokenType::String, start, self.pos))
    }

    fn lex_string_literal(&mut self, start: usize, is_byte: bool) {
        self.pos += 1; // skip opening '"'
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                self.pos += 2; // skip escape pair
            } else if b == b'"' {
                self.pos += 1;
                self.tokens
                    .push(Token::new(TokenType::String, start, self.pos));
                return;
            } else {
                self.pos += 1;
            }
        }

        // Unclosed string at EOL
        self.state = LexerState::InString { is_byte };
        self.tokens
            .push(Token::new(TokenType::String, start, self.pos));
    }

    fn try_lex_char_or_lifetime(&mut self, start: usize) -> Option<Token> {
        let mut cur = start + 1;
        if cur >= self.bytes.len() {
            self.pos = cur;
            return Some(Token::with_style(
                TokenType::Punctuation,
                start,
                cur,
                StyleId::DEFAULT,
            ));
        }

        let first = self.bytes[cur];

        // 1. Escaped character literal: '\n', '\\', '\''
        if first == b'\\' {
            cur += 2;
            while cur < self.bytes.len() && self.bytes[cur] != b'\'' {
                cur += 1;
            }
            if cur < self.bytes.len() && self.bytes[cur] == b'\'' {
                cur += 1;
                self.pos = cur;
                return Some(Token::with_style(
                    TokenType::Literal,
                    start,
                    cur,
                    StyleId::CHARACTER,
                ));
            }
        }

        // 2. Lifetime or Char literal with identifier character
        if is_ident_start(first) {
            let ident_start = cur;
            while cur < self.bytes.len() && is_ident_continue(self.bytes[cur]) {
                cur += 1;
            }
            let ident_len = cur - ident_start;

            // If exactly 1 char and followed by `'`, it's a character literal: 'a'
            if ident_len == 1 && cur < self.bytes.len() && self.bytes[cur] == b'\'' {
                cur += 1;
                self.pos = cur;
                return Some(Token::with_style(
                    TokenType::Literal,
                    start,
                    cur,
                    StyleId::CHARACTER,
                ));
            }

            // Otherwise, it's a lifetime or label: 'a, 'static, '_
            self.pos = cur;
            return Some(Token::with_style(
                TokenType::Identifier,
                start,
                cur,
                StyleId::ATTRIBUTE,
            ));
        }

        // 3. Regular single character literal: '!', '?'
        if cur + 1 < self.bytes.len() && self.bytes[cur + 1] == b'\'' {
            self.pos = cur + 2;
            return Some(Token::with_style(
                TokenType::Literal,
                start,
                self.pos,
                StyleId::CHARACTER,
            ));
        }

        // Standalone apostrophe
        self.pos = start + 1;
        Some(Token::with_style(
            TokenType::Punctuation,
            start,
            self.pos,
            StyleId::DEFAULT,
        ))
    }

    fn lex_number(&mut self, start: usize) {
        let mut cur = start;

        // Base prefix: 0x, 0b, 0o
        if self.bytes[cur] == b'0' && cur + 1 < self.bytes.len() {
            let next = self.bytes[cur + 1];
            if next == b'x' || next == b'X' {
                cur += 2;
                while cur < self.bytes.len()
                    && (self.bytes[cur].is_ascii_hexdigit() || self.bytes[cur] == b'_')
                {
                    cur += 1;
                }
                self.consume_numeric_suffix(&mut cur);
                self.pos = cur;
                self.tokens.push(Token::with_style(
                    TokenType::Literal,
                    start,
                    cur,
                    StyleId::NUMBER,
                ));
                return;
            } else if next == b'b' || next == b'B' {
                cur += 2;
                while cur < self.bytes.len()
                    && (self.bytes[cur] == b'0'
                        || self.bytes[cur] == b'1'
                        || self.bytes[cur] == b'_')
                {
                    cur += 1;
                }
                self.consume_numeric_suffix(&mut cur);
                self.pos = cur;
                self.tokens.push(Token::with_style(
                    TokenType::Literal,
                    start,
                    cur,
                    StyleId::NUMBER,
                ));
                return;
            } else if next == b'o' || next == b'O' {
                cur += 2;
                while cur < self.bytes.len()
                    && ((b'0'..=b'7').contains(&self.bytes[cur]) || self.bytes[cur] == b'_')
                {
                    cur += 1;
                }
                self.consume_numeric_suffix(&mut cur);
                self.pos = cur;
                self.tokens.push(Token::with_style(
                    TokenType::Literal,
                    start,
                    cur,
                    StyleId::NUMBER,
                ));
                return;
            }
        }

        // Standard decimal integer part
        while cur < self.bytes.len()
            && (self.bytes[cur].is_ascii_digit() || self.bytes[cur] == b'_')
        {
            cur += 1;
        }

        // Float fractional part: `.` followed by digit (NOT `..` range operator)
        if cur + 1 < self.bytes.len()
            && self.bytes[cur] == b'.'
            && self.bytes[cur + 1].is_ascii_digit()
        {
            cur += 2;
            while cur < self.bytes.len()
                && (self.bytes[cur].is_ascii_digit() || self.bytes[cur] == b'_')
            {
                cur += 1;
            }
        }

        // Exponent part: e or E
        if cur < self.bytes.len() && (self.bytes[cur] == b'e' || self.bytes[cur] == b'E') {
            cur += 1;
            if cur < self.bytes.len() && (self.bytes[cur] == b'+' || self.bytes[cur] == b'-') {
                cur += 1;
            }
            while cur < self.bytes.len()
                && (self.bytes[cur].is_ascii_digit() || self.bytes[cur] == b'_')
            {
                cur += 1;
            }
        }

        self.consume_numeric_suffix(&mut cur);
        self.pos = cur;
        self.tokens.push(Token::with_style(
            TokenType::Literal,
            start,
            cur,
            StyleId::NUMBER,
        ));
    }

    fn consume_numeric_suffix(&self, cur: &mut usize) {
        let suffix_start = *cur;
        while *cur < self.bytes.len() && is_ident_continue(self.bytes[*cur]) {
            *cur += 1;
        }
        // If not a valid Rust numeric suffix (u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f32, f64),
        // we still accept it as part of the number token for error-resilient highlighting.
        let _ = suffix_start;
    }

    fn lex_ident_or_keyword(&mut self, start: usize) {
        while self.pos < self.bytes.len() && is_ident_continue(self.bytes[self.pos]) {
            self.pos += 1;
        }

        let word = &self.input[start..self.pos];

        if word == "true" || word == "false" {
            self.tokens.push(Token::with_style(
                TokenType::Literal,
                start,
                self.pos,
                StyleId::NUMBER,
            ));
        } else if self.rules.is_keyword(word) {
            self.tokens.push(Token::with_style(
                TokenType::Keyword,
                start,
                self.pos,
                StyleId::KEYWORD,
            ));
        } else if self.rules.is_type(word) {
            self.tokens.push(Token::with_style(
                TokenType::Keyword,
                start,
                self.pos,
                StyleId::KEYWORD_TYPE,
            ));
        } else {
            self.tokens.push(Token::with_style(
                TokenType::Identifier,
                start,
                self.pos,
                StyleId::IDENTIFIER,
            ));
        }
    }

    fn lex_operator_or_punctuation(&mut self, start: usize) {
        let remaining = &self.input[start..];

        // 3-char operators
        const OP3: &[&str] = &["<<=", ">>=", "..="];
        for op in OP3 {
            if remaining.starts_with(op) {
                self.pos += op.len();
                self.tokens.push(Token::with_style(
                    TokenType::Operator,
                    start,
                    self.pos,
                    StyleId::OPERATOR,
                ));
                return;
            }
        }

        // 2-char operators & punctuation
        const OP2: &[&str] = &[
            "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=",
            "|=", "^=", "->", "=>", "..", "::",
        ];
        for op in OP2 {
            if remaining.starts_with(op) {
                self.pos += op.len();
                let token_type = if *op == "::" {
                    TokenType::Punctuation
                } else {
                    TokenType::Operator
                };
                let style = if *op == "::" {
                    StyleId::DEFAULT
                } else {
                    StyleId::OPERATOR
                };
                self.tokens
                    .push(Token::with_style(token_type, start, self.pos, style));
                return;
            }
        }

        // 1-char operators
        let b = self.bytes[start];
        const OP1: &[u8] = b"+-*/%&|^!=<>?";
        if OP1.contains(&b) {
            self.pos += 1;
            self.tokens.push(Token::with_style(
                TokenType::Operator,
                start,
                self.pos,
                StyleId::OPERATOR,
            ));
            return;
        }

        // 1-char punctuation: (), {}, [], ;, ,, ., :, @, #, $
        self.pos += 1;
        let style = if b == b'#' {
            StyleId::ATTRIBUTE
        } else {
            StyleId::DEFAULT
        };
        self.tokens.push(Token::with_style(
            TokenType::Punctuation,
            start,
            self.pos,
            style,
        ));
    }
}

#[inline]
fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Convenience function to tokenize a single line with given rules and state.
#[inline]
pub fn lex_line(
    rules: &SyntaxRules,
    line: &str,
    initial_state: LexerState,
) -> (Vec<Token>, LexerState) {
    Lexer::new(rules, line, initial_state).tokenize()
}

// ============================================================================
// Section 6: Incremental Line-by-Line Lexing Cache
// ============================================================================

/// Cached result of lexing a single line of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineLexResult {
    /// Token list for this line (offsets are relative to the start of this line).
    pub tokens: Vec<Token>,
    /// State at the beginning of this line.
    pub start_state: LexerState,
    /// State at the end of this line.
    pub end_state: LexerState,
    /// Whether this cached result is dirty and requires re-lexing.
    pub dirty: bool,
}

impl LineLexResult {
    pub fn new(tokens: Vec<Token>, start_state: LexerState, end_state: LexerState) -> Self {
        Self {
            tokens,
            start_state,
            end_state,
            dirty: false,
        }
    }

    pub fn dirty_placeholder(start_state: LexerState) -> Self {
        Self {
            tokens: Vec::new(),
            start_state,
            end_state: start_state,
            dirty: true,
        }
    }
}

/// High-performance incremental lexing cache.
///
/// Stores line-by-line token streams and lexer states. On buffer mutations:
/// - Re-lexes only modified lines.
/// - If a line's `end_state` is unchanged, invalidation stops immediately ($O(1)$).
/// - If a line's `end_state` changed (e.g. typing `/*`), invalidation propagates
///   line-by-line until states converge.
#[derive(Debug, Clone)]
pub struct IncrementalLexerCache {
    rules: SyntaxRules,
    lines: Vec<LineLexResult>,
    stats_cache_hits: usize,
    stats_lines_lexed: usize,
}

impl IncrementalLexerCache {
    /// Creates an incremental cache with custom syntax rules.
    pub fn new(rules: SyntaxRules) -> Self {
        Self {
            rules,
            lines: Vec::new(),
            stats_cache_hits: 0,
            stats_lines_lexed: 0,
        }
    }

    /// Creates an incremental cache initialized with standard Rust syntax rules.
    pub fn with_rust() -> Self {
        Self::new(SyntaxRules::rust())
    }

    #[inline]
    pub fn rules(&self) -> &SyntaxRules {
        &self.rules
    }

    #[inline]
    pub fn rules_mut(&mut self) -> &mut SyntaxRules {
        &mut self.rules
    }

    #[inline]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    #[inline]
    pub fn cache_hits(&self) -> usize {
        self.stats_cache_hits
    }

    #[inline]
    pub fn lines_lexed(&self) -> usize {
        self.stats_lines_lexed
    }

    /// Resets and populates the cache from a complete document string.
    pub fn set_document(&mut self, text: &str) {
        self.lines.clear();
        let mut current_state = LexerState::Normal;

        for line in text.split('\n') {
            // Trim trailing '\r' if CRLF
            let clean_line = line.strip_suffix('\r').unwrap_or(line);
            let (tokens, next_state) = lex_line(&self.rules, clean_line, current_state);
            self.lines
                .push(LineLexResult::new(tokens, current_state, next_state));
            current_state = next_state;
            self.stats_lines_lexed += 1;
        }

        // If text was completely empty, ensure at least one empty line
        if self.lines.is_empty() {
            self.lines.push(LineLexResult::new(
                Vec::new(),
                LexerState::Normal,
                LexerState::Normal,
            ));
        }
    }

    /// Marks a single line dirty.
    pub fn invalidate_line(&mut self, line_idx: usize) {
        if line_idx < self.lines.len() {
            self.lines[line_idx].dirty = true;
        }
    }

    /// Marks a range of lines dirty `[start_line, end_line]`.
    pub fn invalidate_line_range(&mut self, start_line: usize, end_line: usize) {
        let max = end_line.min(self.lines.len().saturating_sub(1));
        if start_line <= max {
            for line in &mut self.lines[start_line..=max] {
                line.dirty = true;
            }
        }
    }

    /// Notifies the cache that new lines were inserted at `at_line`.
    pub fn notify_insert_lines(&mut self, at_line: usize, count: usize) {
        if count == 0 {
            return;
        }
        let inherited_state = if at_line > 0 && at_line <= self.lines.len() {
            self.lines[at_line - 1].end_state
        } else {
            LexerState::Normal
        };

        let placeholders = (0..count).map(|_| LineLexResult::dirty_placeholder(inherited_state));
        if at_line < self.lines.len() {
            self.lines.splice(at_line..at_line, placeholders);
            // Invalidate the line right after insertion as its start_state may change
            if at_line + count < self.lines.len() {
                self.lines[at_line + count].dirty = true;
            }
        } else {
            self.lines.extend(placeholders);
        }
    }

    /// Notifies the cache that lines were deleted starting at `at_line`.
    pub fn notify_delete_lines(&mut self, at_line: usize, count: usize) {
        if count == 0 || at_line >= self.lines.len() {
            return;
        }
        let end = (at_line + count).min(self.lines.len());
        self.lines.drain(at_line..end);

        // Ensure at least one line remains
        if self.lines.is_empty() {
            self.lines
                .push(LineLexResult::dirty_placeholder(LexerState::Normal));
        } else if at_line < self.lines.len() {
            self.lines[at_line].dirty = true;
        }
    }

    /// Re-lexes a single line and propagates state changes downward if end_state diverges.
    ///
    /// Returns the number of lines re-lexed in this cascade pass.
    pub fn update_line_with_provider<F, S>(&mut self, line_idx: usize, mut get_line: F) -> usize
    where
        F: FnMut(usize) -> Option<S>,
        S: AsRef<str>,
    {
        if line_idx >= self.lines.len() {
            return 0;
        }

        let mut lines_processed = 0;
        let mut cur_idx = line_idx;

        while cur_idx < self.lines.len() {
            let start_state = if cur_idx == 0 {
                LexerState::Normal
            } else {
                self.lines[cur_idx - 1].end_state
            };

            let raw_text = match get_line(cur_idx) {
                Some(text) => text,
                None => break,
            };
            let text_ref = raw_text.as_ref();
            let line_text = text_ref.strip_suffix('\r').unwrap_or(text_ref);

            let old_end_state = self.lines[cur_idx].end_state;
            let old_dirty = self.lines[cur_idx].dirty;
            let (tokens, new_end_state) = lex_line(&self.rules, line_text, start_state);

            self.lines[cur_idx] = LineLexResult::new(tokens, start_state, new_end_state);
            lines_processed += 1;
            self.stats_lines_lexed += 1;

            // Early exit check: if end state is identical and the next line is not dirty, stop!
            if new_end_state == old_end_state && !old_dirty {
                break;
            }

            cur_idx += 1;
            // If next line exists and end states match and next line is not dirty, we can stop
            if cur_idx < self.lines.len()
                && self.lines[cur_idx].start_state == new_end_state
                && !self.lines[cur_idx].dirty
            {
                break;
            }
        }

        lines_processed
    }

    /// Ensures that all lines in the visible viewport `[start_line, end_line]` are clean.
    pub fn ensure_viewport_lexed<F, S>(
        &mut self,
        start_line: usize,
        end_line: usize,
        mut get_line: F,
    ) -> usize
    where
        F: FnMut(usize) -> Option<S>,
        S: AsRef<str>,
    {
        let end = end_line.min(self.lines.len().saturating_sub(1));
        let mut count = 0;

        for idx in start_line..=end {
            if idx < self.lines.len() && self.lines[idx].dirty {
                count += self.update_line_with_provider(idx, &mut get_line);
            } else {
                self.stats_cache_hits += 1;
            }
        }

        count
    }

    /// Queries tokens for a line (returns cached tokens or None if out of bounds).
    #[inline]
    pub fn line_tokens(&self, line_idx: usize) -> Option<&[Token]> {
        self.lines.get(line_idx).map(|l| l.tokens.as_slice())
    }

    /// Checks if a line is currently marked dirty.
    #[inline]
    pub fn is_line_dirty(&self, line_idx: usize) -> bool {
        self.lines.get(line_idx).map(|l| l.dirty).unwrap_or(false)
    }

    /// Returns the start state of a given line.
    #[inline]
    pub fn line_start_state(&self, line_idx: usize) -> Option<LexerState> {
        self.lines.get(line_idx).map(|l| l.start_state)
    }

    /// Returns the end state of a given line.
    #[inline]
    pub fn line_end_state(&self, line_idx: usize) -> Option<LexerState> {
        self.lines.get(line_idx).map(|l| l.end_state)
    }

    /// Returns the total number of dirty lines in the cache.
    pub fn dirty_count(&self) -> usize {
        self.lines.iter().filter(|l| l.dirty).count()
    }

    /// Clears all lines and stats.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.stats_cache_hits = 0;
        self.stats_lines_lexed = 0;
    }
}

// ============================================================================
// Section 7: Token Stream Queries & Presentation Helpers
// ============================================================================

/// Query utility functions for token streams and presentation spans.
pub struct TokenStream;

impl TokenStream {
    /// Finds the token at a specific byte offset within a line's token stream.
    pub fn find_token_at_offset(tokens: &[Token], offset: usize) -> Option<&Token> {
        tokens.iter().find(|t| t.contains_offset(offset))
    }

    /// Returns the styled-text `StyleId` active at a given byte offset within a line.
    pub fn style_at_offset(tokens: &[Token], offset: usize) -> StyleId {
        Self::find_token_at_offset(tokens, offset)
            .map(|t| t.style_id())
            .unwrap_or(StyleId::DEFAULT)
    }

    /// Generates styled-text `StyleSpan` entries for an entire line.
    pub fn line_style_spans(tokens: &[Token], line_start_byte: usize) -> Vec<StyleSpan> {
        tokens
            .iter()
            .filter(|t| !t.is_empty())
            .map(|t| t.to_style_span_with_offset(line_start_byte))
            .collect()
    }

    /// Generates styled-text `StyleSpan` entries for a byte sub-range `[range_start, range_end)`.
    pub fn spans_for_byte_range(
        tokens: &[Token],
        line_start_byte: usize,
        range_start: usize,
        range_end: usize,
    ) -> Vec<StyleSpan> {
        let mut spans = Vec::new();
        for t in tokens {
            let abs_start = line_start_byte + t.start;
            let abs_end = line_start_byte + t.end;

            let clamped_start = abs_start.max(range_start);
            let clamped_end = abs_end.min(range_end);

            if clamped_start < clamped_end {
                spans.push(StyleSpan::new(
                    t.style_id(),
                    clamped_start,
                    clamped_end - clamped_start,
                ));
            }
        }
        spans
    }

    /// Filters tokens matching a specific `TokenType`.
    pub fn filter_by_type(tokens: &[Token], token_type: TokenType) -> impl Iterator<Item = &Token> {
        tokens.iter().filter(move |t| t.token_type == token_type)
    }
}

// ============================================================================
// Section 8: Self-Contained Conformance Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn test_token_type_predicates_and_styles() {
        assert!(TokenType::Keyword.is_keyword());
        assert!(TokenType::Identifier.is_identifier());
        assert!(TokenType::Literal.is_literal());
        assert!(TokenType::String.is_string());
        assert!(TokenType::Comment.is_comment());
        assert!(TokenType::Operator.is_operator());
        assert!(TokenType::Punctuation.is_punctuation());
        assert!(TokenType::Whitespace.is_whitespace());

        assert_eq!(TokenType::Keyword.default_style_id(), StyleId::KEYWORD);
        assert_eq!(TokenType::Comment.default_style_id(), StyleId::COMMENT);
        assert_eq!(TokenType::String.default_style_id(), StyleId::STRING);
        assert_eq!(TokenType::Literal.default_style_id(), StyleId::NUMBER);
        assert_eq!(
            TokenType::Identifier.default_style_id(),
            StyleId::IDENTIFIER
        );
        assert_eq!(TokenType::Operator.default_style_id(), StyleId::OPERATOR);
    }

    #[test]
    fn test_rust_keyword_and_type_recognition() {
        let rules = SyntaxRules::rust();

        let line = "pub fn calculate_sum(value: u32, flag: bool) -> Option<u64> {";
        let (tokens, state) = lex_line(&rules, line, LexerState::Normal);
        assert_eq!(state, LexerState::Normal);

        let keywords: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Keyword && t.style_id() == StyleId::KEYWORD)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(keywords, vec!["pub", "fn"]);

        let types: Vec<&str> = tokens
            .iter()
            .filter(|t| t.style_id() == StyleId::KEYWORD_TYPE)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(types, vec!["u32", "bool", "Option", "u64"]);
    }

    #[test]
    fn test_boolean_and_numeric_literals() {
        let rules = SyntaxRules::rust();

        let line = "let x = 42; let hex = 0xFF; let bin = 0b1010; let f = 3.14159; let b = true;";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        let literals: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Literal)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(literals, vec!["42", "0xFF", "0b1010", "3.14159", "true"]);
    }

    #[test]
    fn test_number_range_vs_float_disambiguation() {
        let rules = SyntaxRules::rust();

        // `0..10` has integer literal `0`, operator `..`, and integer literal `10`
        let line = "for i in 0..10 {";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        let op = tokens
            .iter()
            .find(|t| t.token_type == TokenType::Operator)
            .unwrap();
        assert_eq!(op.slice(line), "..");

        let numbers: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Literal)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(numbers, vec!["0", "10"]);
    }

    #[test]
    fn test_line_and_doc_comments() {
        let rules = SyntaxRules::rust();

        let line1 = "// Normal comment";
        let (t1, _) = lex_line(&rules, line1, LexerState::Normal);
        assert_eq!(t1.len(), 1);
        assert_eq!(t1[0].token_type, TokenType::Comment);
        assert_eq!(t1[0].style_id(), StyleId::COMMENT_LINE);

        let line2 = "/// Doc comment for item";
        let (t2, _) = lex_line(&rules, line2, LexerState::Normal);
        assert_eq!(t2.len(), 1);
        assert_eq!(t2[0].token_type, TokenType::Comment);
        assert_eq!(t2[0].style_id(), StyleId::COMMENT_DOC);

        let line3 = "//! Module-level doc comment";
        let (t3, _) = lex_line(&rules, line3, LexerState::Normal);
        assert_eq!(t3.len(), 1);
        assert_eq!(t3[0].token_type, TokenType::Comment);
        assert_eq!(t3[0].style_id(), StyleId::COMMENT_DOC);
    }

    #[test]
    fn test_nested_block_comments() {
        let rules = SyntaxRules::rust();

        // Single line nested comment
        let line = "let a = /* outer /* inner */ outer */ 100;";
        let (tokens, state) = lex_line(&rules, line, LexerState::Normal);
        assert_eq!(state, LexerState::Normal);

        let comment = tokens
            .iter()
            .find(|t| t.token_type == TokenType::Comment)
            .unwrap();
        assert_eq!(comment.slice(line), "/* outer /* inner */ outer */");
    }

    #[test]
    fn test_multiline_block_comments_across_lines() {
        let rules = SyntaxRules::rust();

        let line1 = "let a = /* start of comment";
        let (t1, s1) = lex_line(&rules, line1, LexerState::Normal);
        assert_eq!(
            s1,
            LexerState::InBlockComment {
                depth: 1,
                is_doc: false
            }
        );
        assert_eq!(t1.last().unwrap().token_type, TokenType::Comment);

        let line2 = "   still inside comment /* nested */";
        let (t2, s2) = lex_line(&rules, line2, s1);
        assert_eq!(
            s2,
            LexerState::InBlockComment {
                depth: 1,
                is_doc: false
            }
        );
        assert_eq!(t2.len(), 1);
        assert_eq!(t2[0].token_type, TokenType::Comment);

        let line3 = "   end of comment */ let b = 200;";
        let (t3, s3) = lex_line(&rules, line3, s2);
        assert_eq!(s3, LexerState::Normal);
        assert_eq!(t3[0].token_type, TokenType::Comment);
        assert_eq!(t3[0].slice(line3), "   end of comment */");
    }

    #[test]
    fn test_string_literals_with_escapes() {
        let rules = SyntaxRules::rust();

        let line = r#"let s = "Hello \"World\" \n \t";"#;
        let (tokens, state) = lex_line(&rules, line, LexerState::Normal);
        assert_eq!(state, LexerState::Normal);

        let str_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::String)
            .unwrap();
        assert_eq!(str_tok.slice(line), r#""Hello \"World\" \n \t""#);
    }

    #[test]
    fn test_raw_strings_and_multiline_raw_strings() {
        let rules = SyntaxRules::rust();

        // Single-line raw string with hashes
        let line = r##"let raw = r#"raw "quotes" and \backslashes"#;"##;
        let (tokens, state) = lex_line(&rules, line, LexerState::Normal);
        assert_eq!(state, LexerState::Normal);

        let raw_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::String)
            .unwrap();
        assert_eq!(
            raw_tok.slice(line),
            r##"r#"raw "quotes" and \backslashes"#"##
        );

        // Multi-line raw string
        let r_line1 = r##"let multiline = r##"line 1"##;
        let (t1, s1) = lex_line(&rules, r_line1, LexerState::Normal);
        assert_eq!(
            s1,
            LexerState::InRawString {
                hashes: 2,
                is_byte: false
            }
        );
        assert_eq!(t1.last().unwrap().token_type, TokenType::String);

        let r_line2 = r##"line 2 has "quote" and single #"##;
        let (t2, s2) = lex_line(&rules, r_line2, s1);
        assert_eq!(
            s2,
            LexerState::InRawString {
                hashes: 2,
                is_byte: false
            }
        );
        assert_eq!(t2[0].token_type, TokenType::String);

        let r_line3 = "closing here\"##;";
        let (t3, s3) = lex_line(&rules, r_line3, s2);
        assert_eq!(s3, LexerState::Normal);
        assert_eq!(t3[0].token_type, TokenType::String);
        assert_eq!(t3[0].slice(r_line3), "closing here\"##");
    }

    #[test]
    fn test_char_literal_vs_lifetime_distinction() {
        let rules = SyntaxRules::rust();

        let line = "fn test<'a>(ch: char) -> &'a str { let c = 'z'; let esc = '\\n';";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        // Lifetimes: `'a`
        let lifetimes: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Identifier && t.style_id() == StyleId::ATTRIBUTE)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(lifetimes, vec!["'a", "'a"]);

        // Character literals: `'z'`, `'\n'`
        let chars: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Literal && t.style_id() == StyleId::CHARACTER)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(chars, vec!["'z'", r"'\n'"]);
    }

    #[test]
    fn test_operators_and_punctuation_recognition() {
        let rules = SyntaxRules::rust();

        let line = "a += b * (c - d) / e <<= 2 == 4 && x != y -> bool;";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        let ops: Vec<&str> = tokens
            .iter()
            .filter(|t| t.token_type == TokenType::Operator)
            .map(|t| t.slice(line))
            .collect();
        assert_eq!(
            ops,
            vec!["+=", "*", "-", "/", "<<=", "==", "&&", "!=", "->"]
        );
    }

    #[test]
    fn test_incremental_cache_single_line_edit_convergence() {
        let mut cache = IncrementalLexerCache::with_rust();

        let source = [
            "fn compute() {",
            "    let mut x = 10;",
            "    let y = 20;",
            "    println!(\"{}\", x + y);",
            "}",
        ];
        let joined = source.join("\n");
        cache.set_document(&joined);
        assert_eq!(cache.line_count(), 5);
        assert_eq!(cache.dirty_count(), 0);

        // Edit line 1 ("    let mut x = 10;") to "    let mut x = 500_u32;"
        cache.invalidate_line(1);
        assert!(cache.is_line_dirty(1));
        assert!(!cache.is_line_dirty(2));

        let updated_source = [
            "fn compute() {",
            "    let mut x = 500_u32;",
            "    let y = 20;",
            "    println!(\"{}\", x + y);",
            "}",
        ];

        // Updating line 1 should re-lex only line 1 and stop because end_state is unchanged
        let relexed = cache.update_line_with_provider(1, |idx| updated_source.get(idx).copied());
        assert_eq!(relexed, 1);
        assert!(!cache.is_line_dirty(1));
        assert!(!cache.is_line_dirty(2));

        let l1_tokens = cache.line_tokens(1).unwrap();
        let number_tok = l1_tokens
            .iter()
            .find(|t| t.token_type == TokenType::Literal)
            .unwrap();
        assert_eq!(number_tok.slice(updated_source[1]), "500_u32");
    }

    #[test]
    fn test_incremental_cache_multiline_comment_toggle_propagation() {
        let mut cache = IncrementalLexerCache::with_rust();

        let source = [
            "fn example() {",
            "    let a = 1;",
            "    let b = 2;",
            "    let c = 3;",
            "}",
        ];
        cache.set_document(&source.join("\n"));
        assert_eq!(cache.dirty_count(), 0);

        // User inserts `/*` on line 1, turning lines 2 and 3 into comments
        let modified = [
            "fn example() {",
            "    /* let a = 1;",
            "    let b = 2;",
            "    let c = 3; */",
            "}",
        ];
        cache.invalidate_line_range(1, 3);

        let relexed = cache.update_line_with_provider(1, |idx| modified.get(idx).copied());
        // Should cascade through line 1, 2, and 3 until line 3 closes comment with `*/`
        assert_eq!(relexed, 3);
        assert_eq!(cache.line_end_state(3), Some(LexerState::Normal));
        assert!(!cache.is_line_dirty(4)); // Line 4 should remain clean

        // Verify line 2 is now lexed as comment
        let l2_tokens = cache.line_tokens(2).unwrap();
        assert_eq!(l2_tokens.len(), 1);
        assert_eq!(l2_tokens[0].token_type, TokenType::Comment);
    }

    #[test]
    fn test_incremental_cache_line_insertion_and_deletion() {
        let mut cache = IncrementalLexerCache::with_rust();
        cache.set_document("line 0\nline 1\nline 2");
        assert_eq!(cache.line_count(), 3);

        cache.notify_insert_lines(1, 2);
        assert_eq!(cache.line_count(), 5);
        assert!(cache.is_line_dirty(1));
        assert!(cache.is_line_dirty(2));

        cache.notify_delete_lines(1, 2);
        assert_eq!(cache.line_count(), 3);
    }

    #[test]
    fn test_token_stream_style_spans_and_queries() {
        let rules = SyntaxRules::rust();
        let line = "let count: usize = 100;";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        // Query style at offset
        let kw_style = TokenStream::style_at_offset(&tokens, 1); // inside "let"
        assert_eq!(kw_style, StyleId::KEYWORD);

        let type_style = TokenStream::style_at_offset(&tokens, 12); // inside "usize"
        assert_eq!(type_style, StyleId::KEYWORD_TYPE);

        let num_style = TokenStream::style_at_offset(&tokens, 20); // inside "100"
        assert_eq!(num_style, StyleId::NUMBER);

        // Convert to StyleSpans
        let spans = TokenStream::line_style_spans(&tokens, 1000);
        assert!(!spans.is_empty());
        assert_eq!(spans[0].start_byte, 1000); // base offset applied
    }

    #[test]
    fn test_custom_keyword_bank_loading() {
        let mut rules = SyntaxRules::rust();
        rules.load_keywords(KeywordBank::USER, "my_macro custom_keyword SPECIAL_CONST");

        assert!(rules.is_keyword("my_macro"));
        assert!(rules.is_keyword("custom_keyword"));
        assert!(rules.is_keyword("SPECIAL_CONST"));
    }

    #[test]
    fn test_performance_budget_500_lines_under_100ms() {
        let rules = SyntaxRules::rust();
        let template_line =
            "    let mut sum: u64 = calculate_value(index * 2, true, \"benchmark\");\n";
        let mut document = String::with_capacity(template_line.len() * 500);
        for i in 0..500 {
            document.push_str(&format!(
                "    let mut sum_{i}: u64 = calculate_value(index * 2, true, \"benchmark_{i}\");\n"
            ));
        }

        let start = Instant::now();
        let mut cache = IncrementalLexerCache::new(rules);
        cache.set_document(&document);
        let elapsed = start.elapsed();

        assert_eq!(cache.line_count(), 501); // 500 lines + trailing newline
                                             // Tight 100 ms cap locally; CI uses the shared duration multiplier.
        let limit = native_gui::test_budget::duration_budget(Duration::from_millis(100));
        assert!(
            elapsed <= limit,
            "Lexing 500 lines took {elapsed:?}, exceeding the {limit:?} budget"
        );
    }

    #[test]
    fn test_utf8_multibyte_string_and_comment() {
        let rules = SyntaxRules::rust();
        let line = r#"let greeting = "こんにちは世界 🦀"; // Комментарий на русском"#;
        let (tokens, state) = lex_line(&rules, line, LexerState::Normal);
        assert_eq!(state, LexerState::Normal);

        let str_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::String)
            .unwrap();
        assert_eq!(str_tok.slice(line), r#""こんにちは世界 🦀""#);

        let comment_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::Comment)
            .unwrap();
        assert_eq!(comment_tok.slice(line), "// Комментарий на русском");
    }

    #[test]
    fn test_attribute_syntax() {
        let rules = SyntaxRules::rust();
        let line = "#[derive(Debug, Clone)]";
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        let hash_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::Punctuation && t.style_id() == StyleId::ATTRIBUTE)
            .unwrap();
        assert_eq!(hash_tok.slice(line), "#");
    }

    #[test]
    fn test_byte_strings_and_byte_literals() {
        let rules = SyntaxRules::rust();
        let line = r#"let b_str = b"hello\0"; let b_char = b'x';"#;
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        let str_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::String)
            .unwrap();
        assert_eq!(str_tok.slice(line), r#"b"hello\0""#);

        let char_tok = tokens
            .iter()
            .find(|t| t.token_type == TokenType::Literal)
            .unwrap();
        assert_eq!(char_tok.slice(line), "b'x'");
    }

    #[test]
    fn test_lexer_properties_tuning() {
        let mut props = LexerProperties::new();
        props.set("lexer.rust.fold.comments", "1");
        props.set("lexer.rust.syntax.level", "2021");

        assert_eq!(props.get("lexer.rust.fold.comments"), Some("1"));
        assert!(props.is_true("lexer.rust.fold.comments"));
        assert_eq!(props.get("lexer.rust.syntax.level"), Some("2021"));
        assert!(!props.is_true("lexer.rust.syntax.level"));
        assert_eq!(props.get("non_existent"), None);
    }

    #[test]
    fn test_empty_document_and_blank_lines() {
        let mut cache = IncrementalLexerCache::with_rust();
        cache.set_document("");
        assert_eq!(cache.line_count(), 1);
        assert_eq!(cache.dirty_count(), 0);

        cache.set_document("\n\n\n");
        assert_eq!(cache.line_count(), 4);
    }

    #[test]
    fn test_ensure_viewport_lexed_and_cache_hits() {
        let mut cache = IncrementalLexerCache::with_rust();
        let doc = "let a = 1;\nlet b = 2;\nlet c = 3;\nlet d = 4;\nlet e = 5;";
        cache.set_document(doc);

        cache.invalidate_line(2);
        assert!(cache.is_line_dirty(2));

        let lines = [
            "let a = 1;",
            "let b = 2;",
            "let c = 300;",
            "let d = 4;",
            "let e = 5;",
        ];
        let relexed = cache.ensure_viewport_lexed(0, 3, |idx| lines.get(idx).copied());
        assert_eq!(relexed, 1); // only line 2 relexed
        assert!(!cache.is_line_dirty(2));
        assert!(cache.cache_hits() > 0);
    }

    #[test]
    fn test_spans_for_byte_range_clamping() {
        let rules = SyntaxRules::rust();
        let line = "let abc = 123;"; // "let " [0..4], "abc " [4..8], "= " [8..10], "123;" [10..14]
        let (tokens, _) = lex_line(&rules, line, LexerState::Normal);

        // Sub-range [2, 6) intersects "let" (offset 2..3) and "abc" (offset 4..6)
        let spans = TokenStream::spans_for_byte_range(&tokens, 0, 2, 6);
        assert!(!spans.is_empty());
        assert_eq!(spans[0].start_byte, 2);
        assert_eq!(spans[0].length_bytes, 1); // 't' from "let"
    }
}
