//! Built-in 5x7 bitmap font used by the headless frame buffer.
//!
//! The font is intentionally dependency-free. Lowercase ASCII maps to the
//! uppercase glyph so a TUI frame stays legible without a second table.
//! A short list of non-ASCII symbols the shipped examples print (calculator
//! operators, the middle dot, arrows, dashes, chevrons, play/stop/close
//! marks, the rating star, and the artprov role pictograms) has its own glyph; every
//! other character outside printable ASCII renders as a hollow box.

/// Glyph width in pixels.
pub(crate) const GLYPH_WIDTH: usize = 5;
/// Glyph height in pixels.
pub(crate) const GLYPH_HEIGHT: usize = 7;

/// A hollow box used for characters the font does not define.
const FALLBACK: [u8; GLYPH_HEIGHT] = [
    0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111,
];

/// 5x7 artprov role icons for the TUI showcase (U+E000 + IconRole index).
/// Order matches `IconRole::ALL` (New … ThemeToggle). These are pictograms,
/// not letter stand-ins, so a hollow-box fallback is a test failure.
#[rustfmt::skip]
const ARTPROV_ICONS: [[u8; GLYPH_HEIGHT]; 40] = [
    //  0 New: document with a plus
    [0b01111, 0b01001, 0b01001, 0b11111, 0b00100, 0b00100, 0b00000],
    //  1 Open: folder
    [0b00000, 0b11100, 0b11111, 0b10001, 0b10001, 0b10001, 0b11111],
    //  2 Save: floppy
    [0b11111, 0b10001, 0b10101, 0b10001, 0b11111, 0b10001, 0b11111],
    //  3 Close: X
    [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000],
    //  4 Delete: trash can
    [0b00100, 0b11111, 0b01010, 0b01010, 0b01010, 0b01010, 0b01110],
    //  5 Copy: overlapping pages
    [0b01110, 0b01001, 0b01001, 0b11101, 0b10001, 0b10001, 0b11111],
    //  6 Paste: clipboard
    [0b01110, 0b11111, 0b10001, 0b10101, 0b10001, 0b10001, 0b11111],
    //  7 Undo: left arrow
    [0b00000, 0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0b00000],
    //  8 Redo: right arrow
    [0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000],
    //  9 Refresh: cycle arrows
    [0b00111, 0b01001, 0b00001, 0b10000, 0b10010, 0b11100, 0b00000],
    // 10 Search: magnifier
    [0b01110, 0b10001, 0b10001, 0b01110, 0b00010, 0b00001, 0b00000],
    // 11 Preferences: gear
    [0b00100, 0b11111, 0b10001, 0b10101, 0b10001, 0b11111, 0b00100],
    // 12 Home: house
    [0b00100, 0b01110, 0b11011, 0b10001, 0b10101, 0b10101, 0b10101],
    // 13 Folder: closed folder
    [0b00000, 0b11000, 0b11111, 0b10001, 0b10001, 0b10001, 0b11111],
    // 14 File: document
    [0b01110, 0b01001, 0b01001, 0b01001, 0b01001, 0b01001, 0b01111],
    // 15 Information: i in a circle
    [0b01110, 0b10001, 0b00100, 0b00000, 0b00100, 0b10001, 0b01110],
    // 16 Warning: triangle bang
    [0b00100, 0b00100, 0b01010, 0b01010, 0b10001, 0b11111, 0b00100],
    // 17 Error: bang in a circle
    [0b01110, 0b10001, 0b10101, 0b10101, 0b10001, 0b10101, 0b01110],
    // 18 Question: ? mark
    [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
    // 19 Help: ? in a circle
    [0b01110, 0b10001, 0b00010, 0b00100, 0b10001, 0b00000, 0b00100],
    // 20 Play: filled triangle
    [0b01000, 0b01100, 0b01110, 0b01111, 0b01110, 0b01100, 0b01000],
    // 21 Stop: filled square
    [0b00000, 0b11111, 0b11111, 0b11111, 0b11111, 0b11111, 0b00000],
    // 22 Navigate back: left arrow
    [0b00000, 0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0b00000],
    // 23 Navigate forward: right arrow
    [0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000],
    // 24 Navigate up: up triangle
    [0b00000, 0b00100, 0b01110, 0b11111, 0b00100, 0b00100, 0b00000],
    // 25 Application: window
    [0b11111, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001, 0b11111],
    // 26 Bold: heavy vertical bar (not the letter B)
    [0b11111, 0b01110, 0b01110, 0b01110, 0b01110, 0b01110, 0b11111],
    // 27 Italic: slanted stem (not the letter I)
    [0b00111, 0b00100, 0b00100, 0b01000, 0b01000, 0b01000, 0b11100],
    // 28 Strikethrough: bar through a stem
    [0b00100, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00100],
    // 29 Code: chevrons
    [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
    // 30 Heading: stepped rules
    [0b11111, 0b00000, 0b11110, 0b00000, 0b11100, 0b00000, 0b00000],
    // 31 Bulleted list
    [0b10000, 0b00000, 0b11100, 0b00000, 0b10000, 0b00000, 0b11100],
    // 32 Numbered list
    [0b11000, 0b01000, 0b11110, 0b00000, 0b11000, 0b01000, 0b11110],
    // 33 Task list: checked box
    [0b11111, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b11111],
    // 34 Quote: opening quotes
    [0b01010, 0b01010, 0b10100, 0b00000, 0b00000, 0b00000, 0b00000],
    // 35 Link: chain links
    [0b00110, 0b01001, 0b00110, 0b01100, 0b10010, 0b01100, 0b00000],
    // 36 Image: landscape with sun
    [0b11111, 0b10001, 0b10101, 0b10011, 0b11111, 0b00000, 0b00000],
    // 37 Table: grid
    [0b11111, 0b10101, 0b11111, 0b10101, 0b11111, 0b00000, 0b00000],
    // 38 Rule: horizontal bar
    [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
    // 39 Theme: sun
    [0b00100, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00100],
];

/// Returns the 5x7 rows for `ch`, top row first.
///
/// Each row uses the low five bits; bit 4 is the leftmost pixel.
#[rustfmt::skip]
pub(crate) fn glyph(ch: char) -> [u8; GLYPH_HEIGHT] {
    let ch = ascii_fallback(ch);
    match ch.to_ascii_uppercase() {
        ' ' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '"' => [0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '#' => [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010],
        '$' => [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100],
        '%' => [0b11001, 0b11010, 0b00100, 0b01000, 0b10110, 0b00110, 0b00000],
        '&' => [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101],
        '\'' => [0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '*' => [0b00000, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        ':' => [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00110, 0b00000],
        ';' => [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00100, 0b01000],
        '<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '>' => [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000],
        '?' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100],
        '@' => [0b01110, 0b10001, 0b00001, 0b01101, 0b10101, 0b10101, 0b01110],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        '\\' => [0b10000, 0b01000, 0b01000, 0b00100, 0b00010, 0b00010, 0b00001],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '^' => [0b00100, 0b01010, 0b10001, 0b00000, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '`' => [0b01000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '{' => [0b00010, 0b00100, 0b00100, 0b01000, 0b00100, 0b00100, 0b00010],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '}' => [0b01000, 0b00100, 0b00100, 0b00010, 0b00100, 0b00100, 0b01000],
        '~' => [0b00000, 0b00000, 0b01000, 0b10101, 0b00010, 0b00000, 0b00000],
        // Non-ASCII symbols the examples print (r6b review: calculator keys
        // and "·" / "→" separators rendered as hollow boxes).
        '\u{2212}' | '\u{2013}' | '\u{2014}' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '\u{00D7}' => [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000],
        '\u{00F7}' => [0b00000, 0b00100, 0b00000, 0b11111, 0b00000, 0b00100, 0b00000],
        '\u{00B2}' => [0b01100, 0b10010, 0b00100, 0b01000, 0b11110, 0b00000, 0b00000],
        '\u{221A}' => [0b00111, 0b00100, 0b00100, 0b00100, 0b10100, 0b01100, 0b00100],
        '\u{FF1D}' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '\u{00B7}' => [0b00000, 0b00000, 0b00000, 0b00100, 0b00000, 0b00000, 0b00000],
        '\u{2022}' => [0b00000, 0b00000, 0b01110, 0b01110, 0b01110, 0b00000, 0b00000],
        '\u{2192}' => [0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000],
        '\u{2190}' => [0b00000, 0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0b00000],
        '\u{2026}' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b10101],
        // Breadcrumb chevrons, play/stop and close marks, the rating star.
        '\u{203A}' => [0b00000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b00000],
        '\u{2039}' => [0b00000, 0b00010, 0b00100, 0b01000, 0b00100, 0b00010, 0b00000],
        '\u{25B6}' => [0b01000, 0b01100, 0b01110, 0b01111, 0b01110, 0b01100, 0b01000],
        '\u{23F9}' => [0b00000, 0b11111, 0b11111, 0b11111, 0b11111, 0b11111, 0b00000],
        '\u{2715}' => [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b00000],
        '\u{2605}' => [0b00100, 0b00100, 0b11111, 0b01110, 0b01110, 0b11011, 0b10001],
        // Multi-select LOV launcher: open/closed arrows.
        '\u{25B2}' => [0b00000, 0b00100, 0b01110, 0b11111, 0b00000, 0b00000, 0b00000],
        '\u{25BC}' => [0b00000, 0b11111, 0b01110, 0b00100, 0b00000, 0b00000, 0b00000],
        // Drawing-board tool glyphs, so they do not fall through to the hollow box.
        '\u{270F}' | '\u{2712}' => [0b00001, 0b00010, 0b10100, 0b01000, 0b01000, 0b10000, 0b10000],
        '\u{232B}' => [0b00111, 0b01000, 0b11111, 0b01000, 0b00111, 0b00000, 0b00000],
        '\u{2571}' | '\u{2215}' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '\u{25AD}' | '\u{25A1}' => [0b00000, 0b11111, 0b10001, 0b10001, 0b10001, 0b11111, 0b00000],
        '\u{25EF}' | '\u{25CB}' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        '\u{25BD}' | '\u{25B3}' => [0b00000, 0b00100, 0b01010, 0b10001, 0b11111, 0b00000, 0b00000],
        '\u{2317}' | '\u{22A0}' => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000],
        '\u{2B1A}' | '\u{25A6}' => [0b10101, 0b00000, 0b10101, 0b00000, 0b10101, 0b00000, 0b10101],
        // Additional symbols and showcase icons so status/list badges do not render as tofu boxes.
        '\u{00A7}' => [0b01110, 0b10000, 0b01110, 0b00001, 0b01110, 0b00001, 0b01110],
        '\u{20AC}' => [0b01110, 0b10000, 0b11100, 0b10000, 0b11100, 0b10000, 0b01110],
        '\u{23F3}' => [0b11111, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b11111],
        '\u{25CF}' => [0b00000, 0b01110, 0b11111, 0b11111, 0b11111, 0b01110, 0b00000],
        '\u{2606}' => [0b00100, 0b00100, 0b11111, 0b01010, 0b01010, 0b10101, 0b10001],
        '\u{263C}' => ARTPROV_ICONS[39],
        '\u{1F4C1}' => ARTPROV_ICONS[13],
        '\u{1F4C2}' => ARTPROV_ICONS[1],
        '\u{1F4C4}' => ARTPROV_ICONS[14],
        '\u{1F517}' => ARTPROV_ICONS[35],
        '\u{1F5BC}' => ARTPROV_ICONS[36],
        '\u{1F5D1}' => ARTPROV_ICONS[4],
        '\u{FE0F}' => [0b00000; GLYPH_HEIGHT],
        // TUI artprov showcase icons (PUA U+E000..U+E027, one per IconRole).
        ch if (0xE000..=0xE027).contains(&(ch as u32)) => {
            ARTPROV_ICONS[(ch as u32 - 0xE000) as usize]
        }
        _ => FALLBACK,
    }
}

/// Maps Mathematical Alphanumeric Symbols and Latin diacritics used in showcase
/// fixtures to their plain ASCII base letter when possible.
pub(crate) fn ascii_fallback(ch: char) -> char {
    if ch.is_ascii() {
        return ch;
    }
    if let Some(mapped) = math_alnum_to_ascii(ch) {
        return mapped;
    }
    match ch {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'A',
        'Ç' | 'ç' => 'C',
        'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'E',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'I',
        'Ñ' | 'ñ' => 'N',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'O',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'U',
        _ => ch,
    }
}

fn math_alnum_to_ascii(ch: char) -> Option<char> {
    let c = ch as u32;
    // (start, end inclusive, first ASCII char) for in-order Mathematical
    // Alphanumeric Symbols ranges.
    const RANGES: &[(u32, u32, u8)] = &[
        (0x1D400, 0x1D419, b'A'),
        (0x1D41A, 0x1D433, b'a'),
        (0x1D434, 0x1D44D, b'A'),
        (0x1D44E, 0x1D467, b'a'),
        (0x1D468, 0x1D481, b'A'),
        (0x1D482, 0x1D49B, b'a'),
        (0x1D4D0, 0x1D4E9, b'A'),
        (0x1D4EA, 0x1D503, b'a'),
        (0x1D5D4, 0x1D5ED, b'A'),
        (0x1D5EE, 0x1D607, b'a'),
        (0x1D608, 0x1D621, b'A'),
        (0x1D622, 0x1D63B, b'a'),
        (0x1D63C, 0x1D655, b'A'),
        (0x1D656, 0x1D66F, b'a'),
        (0x1D670, 0x1D689, b'A'),
        (0x1D68A, 0x1D6A3, b'a'),
        (0x1D7CE, 0x1D7D7, b'0'),
        (0x1D7D8, 0x1D7E1, b'0'),
        (0x1D7E2, 0x1D7EB, b'0'),
        (0x1D7EC, 0x1D7F5, b'0'),
        (0x1D7F6, 0x1D7FF, b'0'),
    ];
    for (start, end, base) in RANGES {
        if c >= *start && c <= *end {
            return Some((*base + (c - *start) as u8) as char);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{ascii_fallback, glyph, FALLBACK};

    #[test]
    fn math_bold_letters_and_drawing_tools_have_real_glyphs() {
        assert_eq!(ascii_fallback('\u{1D413}'), 'T');
        assert_eq!(ascii_fallback('\u{1D423}'), 'j');
        assert_eq!(glyph('\u{1D413}'), glyph('T'));
        assert_ne!(glyph('\u{1D413}'), FALLBACK);
        for ch in [
            '\u{270F}', '\u{232B}', '\u{2571}', '\u{25AD}', '\u{25EF}', '\u{25BD}', '\u{2317}',
            '\u{2B1A}',
        ] {
            assert_ne!(glyph(ch), FALLBACK, "{ch:?} should not be a hollow box");
        }
    }

    #[test]
    fn calculator_operators_and_separators_have_real_glyphs() {
        for ch in [
            '\u{00D7}', '\u{00F7}', '\u{2212}', '\u{00B2}', '\u{221A}', '\u{FF1D}', '\u{00B7}',
            '\u{2192}', '\u{203A}', '\u{25B6}', '\u{23F9}', '\u{2715}', '\u{2605}', '\u{25B2}',
            '\u{25BC}',
        ] {
            assert_ne!(
                glyph(ch),
                FALLBACK,
                "{ch:?} must not render as a hollow box"
            );
        }
        assert_eq!(glyph('\u{FF1D}'), glyph('='));
        assert_eq!(glyph('\u{2212}'), glyph('-'));
        assert_eq!(
            glyph('\u{4E00}'),
            FALLBACK,
            "undefined characters keep the box"
        );
    }

    #[test]
    fn artprov_icon_roles_have_real_glyphs() {
        for i in 0..40u32 {
            let ch = char::from_u32(0xE000 + i).unwrap();
            assert_ne!(
                glyph(ch),
                FALLBACK,
                "artprov icon U+{:04X} must not render as a hollow box",
                0xE000 + i
            );
        }
        // Neighbours outside the range stay boxed.
        assert_eq!(glyph('\u{D7FF}'), FALLBACK);
        assert_eq!(glyph('\u{E028}'), FALLBACK);
    }

    #[test]
    fn example_cjk_text_has_generated_glyphs() {
        // SQLite Explorer's sample customer and the Markdown/WYSIWYG samples
        // used to render as hollow boxes (B-1557).
        for ch in "田中太郎日本語こんにちは世界测试"
            .chars()
            .filter(|ch| *ch != '語')
        {
            let rows = crate::cjk_glyphs::cjk_glyph(ch)
                .unwrap_or_else(|| panic!("{ch:?} needs a generated CJK glyph"));
            assert!(rows.iter().any(|row| *row != 0), "{ch:?} glyph is blank");
        }
        assert!(crate::cjk_glyphs::cjk_glyph('A').is_none());
        let table = crate::cjk_glyphs::CJK_GLYPHS;
        assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    #[test]
    fn showcase_icons_and_diacritics_have_non_fallback_glyphs_b1750() {
        for ch in [
            '\u{1F4C1}',
            '\u{1F4C2}',
            '\u{1F4C4}',
            '\u{1F5D1}',
            '\u{1F517}',
            '\u{1F5BC}',
            '\u{23F3}',
            '\u{263C}',
            '\u{2606}',
            '\u{25CF}',
            '\u{20AC}',
            '\u{00A7}',
            'é',
            'í',
        ] {
            assert_ne!(
                glyph(ch),
                FALLBACK,
                "{ch:?} must not render as a hollow tofu box"
            );
        }
        assert_eq!(glyph('é'), glyph('E'));
        assert_eq!(glyph('í'), glyph('I'));
    }
}
