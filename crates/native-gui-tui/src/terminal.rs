//! Interactive ANSI terminal rendering, escape sequence parsing, and event mapping.
//!
//! This module implements interactive terminal capabilities for [`crate::TuiBackend`]:
//! - ANSI 24-bit truecolor grid rendering with differential styling
//! - Alternate screen buffer enter/exit and cursor visibility control
//! - ANSI input escape sequence parser (arrows, function keys, Tab, Shift-Tab, Enter, text)
//! - Focus cycling and input routing for interactive terminal apps (B-1449)

use std::io::Write;
use native_gui_core::Color;
use crate::grid::CellGrid;

/// One logical key or input event parsed from terminal input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalKey {
    /// A printable unicode character.
    Char(char),
    /// Up arrow key.
    Up,
    /// Down arrow key.
    Down,
    /// Left arrow key.
    Left,
    /// Right arrow key.
    Right,
    /// Home key.
    Home,
    /// End key.
    End,
    /// Page Up key.
    PageUp,
    /// Page Down key.
    PageDown,
    /// Tab key (forward focus navigation).
    Tab,
    /// BackTab / Shift-Tab key (backward focus navigation).
    BackTab,
    /// Enter / Return key (activate/submit).
    Enter,
    /// Backspace key.
    Backspace,
    /// Delete key.
    Delete,
    /// Escape key.
    Escape,
    /// Control-modified character (e.g. Ctrl-C, Ctrl-D).
    Ctrl(char),
    /// Terminal window resize signal or query report (rows, cols).
    Resize(usize, usize),
    /// Unrecognized sequence.
    Unknown(Vec<u8>),
}

/// Parses at most one [`TerminalKey`] from `bytes`.
///
/// Returns `Some((key, bytes_consumed))` when a complete key sequence was
/// matched, or `None` if `bytes` is empty or holds an incomplete escape sequence.
pub fn parse_ansi_sequence(bytes: &[u8]) -> Option<(TerminalKey, usize)> {
    if bytes.is_empty() {
        return None;
    }

    match bytes[0] {
        // Control keys
        b'\t' => Some((TerminalKey::Tab, 1)),
        b'\r' | b'\n' => Some((TerminalKey::Enter, 1)),
        b'\x7f' | b'\x08' => Some((TerminalKey::Backspace, 1)),
        b'\x03' => Some((TerminalKey::Ctrl('c'), 1)),
        b'\x04' => Some((TerminalKey::Ctrl('d'), 1)),
        b'\x11' => Some((TerminalKey::Ctrl('q'), 1)),
        // Escape sequence
        0x1b => {
            if bytes.len() == 1 {
                // Lone escape character
                return Some((TerminalKey::Escape, 1));
            }
            match bytes[1] {
                b'[' => {
                    // CSI sequence: \x1b[ ...
                    if bytes.len() < 3 {
                        return None; // Need more bytes
                    }
                    match bytes[2] {
                        b'A' => Some((TerminalKey::Up, 3)),
                        b'B' => Some((TerminalKey::Down, 3)),
                        b'C' => Some((TerminalKey::Right, 3)),
                        b'D' => Some((TerminalKey::Left, 3)),
                        b'H' => Some((TerminalKey::Home, 3)),
                        b'F' => Some((TerminalKey::End, 3)),
                        b'Z' => Some((TerminalKey::BackTab, 3)),
                        b'1'..=b'8' => {
                            if bytes.len() < 4 {
                                return None;
                            }
                            if bytes[3] == b'~' {
                                let key = match bytes[2] {
                                    b'1' => TerminalKey::Home,
                                    b'2' => TerminalKey::Unknown(bytes[..4].to_vec()),
                                    b'3' => TerminalKey::Delete,
                                    b'4' => TerminalKey::End,
                                    b'5' => TerminalKey::PageUp,
                                    b'6' => TerminalKey::PageDown,
                                    b'7' => TerminalKey::Home,
                                    b'8' => TerminalKey::End,
                                    _ => TerminalKey::Unknown(bytes[..4].to_vec()),
                                };
                                Some((key, 4))
                            } else if bytes.len() >= 5 && bytes[4] == b'~' {
                                Some((TerminalKey::Unknown(bytes[..5].to_vec()), 5))
                            } else {
                                Some((TerminalKey::Unknown(bytes[..3].to_vec()), 3))
                            }
                        }
                        _ => Some((TerminalKey::Unknown(bytes[..3].to_vec()), 3)),
                    }
                }
                b'O' => {
                    // SS3 sequence: \x1bO ...
                    if bytes.len() < 3 {
                        return None;
                    }
                    match bytes[2] {
                        b'A' => Some((TerminalKey::Up, 3)),
                        b'B' => Some((TerminalKey::Down, 3)),
                        b'C' => Some((TerminalKey::Right, 3)),
                        b'D' => Some((TerminalKey::Left, 3)),
                        b'H' => Some((TerminalKey::Home, 3)),
                        b'F' => Some((TerminalKey::End, 3)),
                        _ => Some((TerminalKey::Unknown(bytes[..3].to_vec()), 3)),
                    }
                }
                _ => Some((TerminalKey::Escape, 1)),
            }
        }
        // ASCII printable
        32..=126 => Some((TerminalKey::Char(bytes[0] as char), 1)),
        // Other control codes
        0..=31 => {
            let ctrl_ch = (bytes[0] + b'a' - 1) as char;
            Some((TerminalKey::Ctrl(ctrl_ch), 1))
        }
        // UTF-8 lead byte
        _ => {
            if let Ok(s) = std::str::from_utf8(bytes) {
                if let Some(ch) = s.chars().next() {
                    return Some((TerminalKey::Char(ch), ch.len_utf8()));
                }
            }
            // Incomplete or invalid utf8
            if bytes.len() >= 4 {
                Some((TerminalKey::Unknown(vec![bytes[0]]), 1))
            } else {
                None
            }
        }
    }
}

/// Enters the terminal alternate screen buffer, hides the cursor, clears the screen,
/// and moves the cursor to (1, 1).
pub fn enter_alternate_screen(w: &mut dyn Write) -> std::io::Result<()> {
    // \x1b[?1049h: alternate screen
    // \x1b[?25l: hide cursor
    // \x1b[2J: clear screen
    // \x1b[H: cursor home
    write!(w, "\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H")?;
    w.flush()
}

/// Restores the main terminal screen buffer and makes the cursor visible.
pub fn leave_alternate_screen(w: &mut dyn Write) -> std::io::Result<()> {
    // \x1b[?25h: show cursor
    // \x1b[?1049l: restore main screen
    // \x1b[0m: reset attributes
    write!(w, "\x1b[?25h\x1b[?1049l\x1b[0m")?;
    w.flush()
}

/// Formats a 24-bit truecolor foreground escape sequence.
#[inline]
fn fmt_fg_escape(fg: Color) -> String {
    format!("\x1b[38;2;{};{};{}m", fg.r, fg.g, fg.b)
}

/// Formats a 24-bit truecolor background escape sequence.
#[inline]
fn fmt_bg_escape(bg: Color) -> String {
    format!("\x1b[48;2;{};{};{}m", bg.r, bg.g, bg.b)
}

/// Renders `grid` to `w` using ANSI escape sequences with truecolor RGB colors.
///
/// Differential styling minimizes emitted ANSI escape bytes by only changing
/// colors, bold, or underline states when the adjacent cell requires it.
pub fn render_grid_ansi(grid: &CellGrid, w: &mut dyn Write) -> std::io::Result<()> {
    // Reposition cursor to top-left
    write!(w, "\x1b[H")?;

    let mut current_fg: Option<Color> = None;
    let mut current_bg: Option<Color> = None;
    let mut current_bold = false;
    let mut current_underline = false;

    for row in 0..grid.rows() {
        for col in 0..grid.cols() {
            let cell = grid.cell(row, col).copied().unwrap_or_default();
            let style = cell.style;

            // Foreground change
            if current_fg != Some(style.fg) {
                write!(w, "{}", fmt_fg_escape(style.fg))?;
                current_fg = Some(style.fg);
            }

            // Background change
            if current_bg != Some(style.bg) {
                write!(w, "{}", fmt_bg_escape(style.bg))?;
                current_bg = Some(style.bg);
            }

            // Bold change
            if current_bold != style.bold {
                if style.bold {
                    write!(w, "\x1b[1m")?;
                } else {
                    write!(w, "\x1b[22m")?;
                }
                current_bold = style.bold;
            }

            // Underline change
            if current_underline != style.underline {
                if style.underline {
                    write!(w, "\x1b[4m")?;
                } else {
                    write!(w, "\x1b[24m")?;
                }
                current_underline = style.underline;
            }

            write!(w, "{}", cell.ch)?;
        }

        // Reset styling at the end of each row and advance line
        write!(w, "\x1b[0m\r\n")?;
        current_fg = None;
        current_bg = None;
        current_bold = false;
        current_underline = false;
    }

    w.flush()
}

/// RAII guard that leaves alternate screen and restores console mode on drop (B-1474).
pub struct TerminalModeGuard {
    #[cfg(windows)]
    orig_mode: Option<u32>,
}

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(nStdHandle: u32) -> isize;
    fn GetConsoleMode(hConsoleHandle: isize, lpMode: *mut u32) -> i32;
    fn SetConsoleMode(hConsoleHandle: isize, dwMode: u32) -> i32;
}

#[cfg(unix)]
fn set_raw_mode_unix(enable: bool) {
    let flag = if enable { "raw" } else { "-raw" };
    let echo = if enable { "-echo" } else { "echo" };
    let _ = std::process::Command::new("stty").args([flag, echo]).status();
}

/// Enters raw mode and the alternate screen, returning a guard that restores
/// the original state when dropped (B-1474).
pub fn enter_raw_terminal() -> std::io::Result<TerminalModeGuard> {
    let mut stdout = std::io::stdout();
    enter_alternate_screen(&mut stdout)?;

    #[cfg(windows)]
    {
        const STD_INPUT_HANDLE: u32 = -10i32 as u32;
        const ENABLE_LINE_INPUT: u32 = 0x0002;
        const ENABLE_ECHO_INPUT: u32 = 0x0004;
        const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

        // SAFETY: Calling GetStdHandle with valid Win32 constant.
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let mut orig_mode = 0u32;
        // SAFETY: Passing valid handle and pointer to orig_mode.
        if unsafe { GetConsoleMode(handle, &mut orig_mode) } != 0 {
            let raw_mode = (orig_mode | ENABLE_VIRTUAL_TERMINAL_INPUT)
                & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT);
            // SAFETY: Setting console mode on valid handle.
            unsafe { SetConsoleMode(handle, raw_mode) };
            return Ok(TerminalModeGuard {
                orig_mode: Some(orig_mode),
            });
        }
        Ok(TerminalModeGuard { orig_mode: None })
    }

    #[cfg(unix)]
    {
        set_raw_mode_unix(true);
        Ok(TerminalModeGuard {})
    }

    #[cfg(not(any(windows, unix)))]
    {
        Ok(TerminalModeGuard {})
    }
}

impl Drop for TerminalModeGuard {
    fn drop(&mut self) {
        let mut stdout = std::io::stdout();
        let _ = leave_alternate_screen(&mut stdout);

        #[cfg(windows)]
        if let Some(mode) = self.orig_mode {
            const STD_INPUT_HANDLE: u32 = -10i32 as u32;
            // SAFETY: Calling GetStdHandle with valid Win32 constant.
            let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
            // SAFETY: Restoring original console mode on valid handle.
            unsafe { SetConsoleMode(handle, mode) };
        }

        #[cfg(unix)]
        set_raw_mode_unix(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_core::Color;
    use crate::grid::CellStyle;

    #[test]
    fn parse_single_keys() {
        assert_eq!(parse_ansi_sequence(b"a"), Some((TerminalKey::Char('a'), 1)));
        assert_eq!(parse_ansi_sequence(b"\t"), Some((TerminalKey::Tab, 1)));
        assert_eq!(parse_ansi_sequence(b"\r"), Some((TerminalKey::Enter, 1)));
        assert_eq!(parse_ansi_sequence(b"\n"), Some((TerminalKey::Enter, 1)));
        assert_eq!(parse_ansi_sequence(b"\x7f"), Some((TerminalKey::Backspace, 1)));
        assert_eq!(parse_ansi_sequence(b"\x03"), Some((TerminalKey::Ctrl('c'), 1)));
        assert_eq!(parse_ansi_sequence(b"\x1b"), Some((TerminalKey::Escape, 1)));
    }

    #[test]
    fn parse_csi_sequences() {
        assert_eq!(parse_ansi_sequence(b"\x1b[A"), Some((TerminalKey::Up, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[B"), Some((TerminalKey::Down, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[C"), Some((TerminalKey::Right, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[D"), Some((TerminalKey::Left, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[H"), Some((TerminalKey::Home, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[F"), Some((TerminalKey::End, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[Z"), Some((TerminalKey::BackTab, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[3~"), Some((TerminalKey::Delete, 4)));
        assert_eq!(parse_ansi_sequence(b"\x1b[5~"), Some((TerminalKey::PageUp, 4)));
        assert_eq!(parse_ansi_sequence(b"\x1b[6~"), Some((TerminalKey::PageDown, 4)));
    }

    #[test]
    fn parse_ss3_sequences() {
        assert_eq!(parse_ansi_sequence(b"\x1bOA"), Some((TerminalKey::Up, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOB"), Some((TerminalKey::Down, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOC"), Some((TerminalKey::Right, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOD"), Some((TerminalKey::Left, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOH"), Some((TerminalKey::Home, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOF"), Some((TerminalKey::End, 3)));
    }

    #[test]
    fn parse_utf8_char() {
        let input = "🦀".as_bytes();
        assert_eq!(parse_ansi_sequence(input), Some((TerminalKey::Char('🦀'), 4)));
    }

    #[test]
    fn render_ansi_output() {
        let mut grid = CellGrid::new(2, 4);
        grid.put(0, 0, 'O', CellStyle::new(Color::rgb(255, 0, 0), Color::rgb(0, 0, 0)).with_bold(true));
        grid.put(0, 1, 'K', CellStyle::new(Color::rgb(255, 0, 0), Color::rgb(0, 0, 0)).with_bold(true));

        let mut buf = Vec::new();
        render_grid_ansi(&grid, &mut buf).expect("render");
        let rendered = String::from_utf8(buf).expect("utf8");

        assert!(rendered.starts_with("\x1b[H"));
        assert!(rendered.contains("\x1b[38;2;255;0;0m"));
        assert!(rendered.contains("\x1b[1m"));
        assert!(rendered.contains("OK"));
        assert!(rendered.contains("\x1b[0m\r\n"));
    }

    #[test]
    fn screen_buffer_helpers() {
        let mut enter_buf = Vec::new();
        enter_alternate_screen(&mut enter_buf).expect("enter");
        let enter_str = String::from_utf8(enter_buf).expect("utf8");
        assert!(enter_str.contains("\x1b[?1049h"));
        assert!(enter_str.contains("\x1b[?25l"));

        let mut leave_buf = Vec::new();
        leave_alternate_screen(&mut leave_buf).expect("leave");
        let leave_str = String::from_utf8(leave_buf).expect("utf8");
        assert!(leave_str.contains("\x1b[?1049l"));
        assert!(leave_str.contains("\x1b[?25h"));
    }
}
