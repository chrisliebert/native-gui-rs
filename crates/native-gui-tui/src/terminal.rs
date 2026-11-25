//! Interactive ANSI terminal rendering, escape sequence parsing, and event mapping.
//!
//! This module implements interactive terminal capabilities for [`crate::TuiBackend`]:
//! - ANSI 24-bit truecolor grid rendering with differential styling
//! - Alternate screen buffer enter/exit and cursor visibility control
//! - ANSI input escape sequence parser (arrows, function keys, Tab, Shift-Tab, Enter, text)
//! - Focus cycling and input routing for interactive terminal apps (B-1449)

use std::io::Write;
#[cfg(windows)]
use std::sync::atomic::AtomicU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

use crate::grid::CellGrid;
use native_gui_core::Color;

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

/// Tracks whether the terminal is currently configured in raw non-canonical mode
/// with the alternate screen buffer active (B-1480).
static TERMINAL_RAW_ACTIVE: AtomicBool = AtomicBool::new(false);

/// One-time guard ensuring the custom panic hook is installed at most once (B-1480).
static PANIC_HOOK_INSTALLED: Once = Once::new();

#[cfg(unix)]
/// One-time guard ensuring termination signal handlers are installed at most once (B-1480).
static SIGNAL_HANDLERS_INSTALLED: Once = Once::new();

#[cfg(unix)]
/// Tracks whether the initial POSIX termios configuration was captured (B-1484).
static HAS_ORIG_TERMIOS: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
struct TermiosStorage(std::cell::UnsafeCell<[u8; 128]>);
#[cfg(unix)]
// SAFETY: Access to TermiosStorage is synchronized via HAS_ORIG_TERMIOS atomic operations.
unsafe impl Sync for TermiosStorage {}

#[cfg(unix)]
/// Fixed storage for the original POSIX termios structure (B-1484).
/// 128 bytes accommodates all Unix targets (Darwin 68B, Linux 60B, BSD 44B).
static ORIG_TERMIOS: TermiosStorage = TermiosStorage(std::cell::UnsafeCell::new([0; 128]));

#[cfg(unix)]
const TCSANOW: i32 = 0;

#[cfg(windows)]
/// One-time guard ensuring Windows console control handler is registered at most once (B-1480).
static CTRL_HANDLER_INSTALLED: Once = Once::new();

#[cfg(windows)]
static HAS_ORIG_CONSOLE_MODE: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static ORIG_CONSOLE_MODE: AtomicU32 = AtomicU32::new(0);

/// Returns `true` if raw terminal mode and the alternate screen buffer are currently active (B-1480).
pub fn is_raw_terminal_active() -> bool {
    TERMINAL_RAW_ACTIVE.load(Ordering::SeqCst)
}

/// Restores the terminal to canonical mode and exits the alternate screen buffer (B-1480).
///
/// This function is idempotent and safe to call multiple times or from emergency hooks
/// (such as panic hooks, signal handlers, or normal [`TerminalModeGuard`] drop).
pub fn restore_terminal() {
    if TERMINAL_RAW_ACTIVE.swap(false, Ordering::SeqCst) {
        let mut stdout = std::io::stdout();
        let _ = leave_alternate_screen(&mut stdout);
        let _ = stdout.flush();

        #[cfg(windows)]
        {
            if HAS_ORIG_CONSOLE_MODE.swap(false, Ordering::SeqCst) {
                let orig = ORIG_CONSOLE_MODE.load(Ordering::SeqCst);
                const STD_INPUT_HANDLE: u32 = -10i32 as u32;
                // SAFETY: Restoring original console mode on valid handle.
                unsafe {
                    let handle = GetStdHandle(STD_INPUT_HANDLE);
                    SetConsoleMode(handle, orig);
                }
            }
        }

        #[cfg(unix)]
        {
            if HAS_ORIG_TERMIOS.swap(false, Ordering::SeqCst) {
                // SAFETY: Restoring original termios on stdin via tcsetattr (B-1484).
                unsafe {
                    let _ = tcsetattr(0, TCSANOW, ORIG_TERMIOS.0.get() as *const u8);
                }
            }
            set_raw_mode_unix(false);
        }
    }
}

/// Installs a process-level panic hook that ensures the alternate screen buffer
/// is dismissed and raw terminal mode restored before unwinding or aborting (B-1480).
pub fn install_panic_hook() {
    PANIC_HOOK_INSTALLED.call_once(|| {
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore_terminal();
            prev_hook(info);
        }));
    });
}

#[cfg(unix)]
extern "C" {
    fn write(fd: i32, buf: *const std::ffi::c_void, count: usize) -> isize;
    fn signal(signum: i32, handler: Option<extern "C" fn(i32)>) -> usize;
    fn raise(sig: i32) -> i32;
    fn tcgetattr(fd: i32, termios_p: *mut u8) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const u8) -> i32;
}

#[cfg(unix)]
const SIGHUP: i32 = 1;
#[cfg(unix)]
const SIGINT: i32 = 2;
#[cfg(unix)]
const SIGQUIT: i32 = 3;
#[cfg(unix)]
const SIGTERM: i32 = 15;

#[cfg(unix)]
extern "C" fn emergency_signal_handler(sig: i32) {
    if TERMINAL_RAW_ACTIVE.swap(false, Ordering::SeqCst) {
        const EMERGENCY_LEAVE: &[u8] = b"\x1b[?25h\x1b[?1049l\x1b[0m\n";
        // SAFETY: write(2) to stdout (fd 1) is async-signal-safe under POSIX.1-2008.
        unsafe {
            let _ = write(1, EMERGENCY_LEAVE.as_ptr().cast(), EMERGENCY_LEAVE.len());
        }
        // SAFETY: tcsetattr(3) on stdin (fd 0) is async-signal-safe under POSIX.1-2008 §2.4.3.
        // We restore original terminal mode without spawning processes or allocating memory (B-1484).
        if HAS_ORIG_TERMIOS.swap(false, Ordering::SeqCst) {
            unsafe {
                let _ = tcsetattr(0, TCSANOW, ORIG_TERMIOS.0.get() as *const u8);
            }
        }
    }
    // Restore default signal handler and re-raise to exit with correct exit code.
    // SAFETY: signal(sig, None) resets disposition to SIG_DFL (NULL pointer in C).
    // raise(sig) sends the signal to the current process.
    unsafe {
        signal(sig, None);
        raise(sig);
    }
}

/// Installs emergency signal handlers for process termination signals (B-1480).
#[cfg(unix)]
pub fn install_signal_handlers() {
    SIGNAL_HANDLERS_INSTALLED.call_once(|| {
        for &sig in &[SIGHUP, SIGINT, SIGQUIT, SIGTERM] {
            // SAFETY: Registering emergency signal handler for standard termination signals.
            unsafe {
                signal(sig, Some(emergency_signal_handler));
            }
        }
    });
}

#[cfg(windows)]
extern "system" {
    fn GetStdHandle(nStdHandle: u32) -> isize;
    fn GetConsoleMode(hConsoleHandle: isize, lpMode: *mut u32) -> i32;
    fn SetConsoleMode(hConsoleHandle: isize, dwMode: u32) -> i32;
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}

#[cfg(windows)]
unsafe extern "system" fn emergency_ctrl_handler(_ctrl_type: u32) -> i32 {
    restore_terminal();
    0 // Return FALSE so the default handler terminates the process
}

/// Installs emergency console control handler for Windows (B-1480).
#[cfg(windows)]
pub fn install_signal_handlers() {
    CTRL_HANDLER_INSTALLED.call_once(|| {
        // SAFETY: SetConsoleCtrlHandler registers our emergency handler.
        unsafe {
            SetConsoleCtrlHandler(Some(emergency_ctrl_handler), 1);
        }
    });
}

#[cfg(not(any(unix, windows)))]
pub fn install_signal_handlers() {}

/// RAII guard that leaves alternate screen and restores console mode on drop (B-1474).
pub struct TerminalModeGuard {
    #[cfg(windows)]
    _orig_mode: Option<u32>,
}

#[cfg(unix)]
fn set_raw_mode_unix(enable: bool) {
    let flag = if enable { "raw" } else { "-raw" };
    let echo = if enable { "-echo" } else { "echo" };
    let _ = std::process::Command::new("stty")
        .args([flag, echo])
        .status();
}

/// Enters raw mode and the alternate screen, returning a guard that restores
/// the original state when dropped (B-1474).
///
/// Also installs process-level emergency panic hooks and signal handlers to ensure
/// the alternate screen buffer is dismissed and echo restored even on abnormal termination (B-1480).
pub fn enter_raw_terminal() -> std::io::Result<TerminalModeGuard> {
    install_panic_hook();
    install_signal_handlers();

    let mut stdout = std::io::stdout();
    enter_alternate_screen(&mut stdout)?;
    stdout.flush()?;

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
            ORIG_CONSOLE_MODE.store(orig_mode, Ordering::SeqCst);
            HAS_ORIG_CONSOLE_MODE.store(true, Ordering::SeqCst);
            let raw_mode = (orig_mode | ENABLE_VIRTUAL_TERMINAL_INPUT)
                & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT);
            // SAFETY: Setting console mode on valid handle.
            unsafe { SetConsoleMode(handle, raw_mode) };
            TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
            return Ok(TerminalModeGuard {
                _orig_mode: Some(orig_mode),
            });
        }
        TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
        Ok(TerminalModeGuard { _orig_mode: None })
    }

    #[cfg(unix)]
    {
        // SAFETY: Calling POSIX tcgetattr on stdin (fd 0) with a 128-byte aligned buffer (B-1484).
        unsafe {
            if tcgetattr(0, ORIG_TERMIOS.0.get() as *mut u8) == 0 {
                HAS_ORIG_TERMIOS.store(true, Ordering::SeqCst);
            }
        }
        set_raw_mode_unix(true);
        TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
        Ok(TerminalModeGuard {})
    }

    #[cfg(not(any(windows, unix)))]
    {
        TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
        Ok(TerminalModeGuard {})
    }
}

impl Drop for TerminalModeGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::CellStyle;
    use native_gui_core::Color;

    #[test]
    fn parse_single_keys() {
        assert_eq!(parse_ansi_sequence(b"a"), Some((TerminalKey::Char('a'), 1)));
        assert_eq!(parse_ansi_sequence(b"\t"), Some((TerminalKey::Tab, 1)));
        assert_eq!(parse_ansi_sequence(b"\r"), Some((TerminalKey::Enter, 1)));
        assert_eq!(parse_ansi_sequence(b"\n"), Some((TerminalKey::Enter, 1)));
        assert_eq!(
            parse_ansi_sequence(b"\x7f"),
            Some((TerminalKey::Backspace, 1))
        );
        assert_eq!(
            parse_ansi_sequence(b"\x03"),
            Some((TerminalKey::Ctrl('c'), 1))
        );
        assert_eq!(parse_ansi_sequence(b"\x1b"), Some((TerminalKey::Escape, 1)));
    }

    #[test]
    fn parse_csi_sequences() {
        assert_eq!(parse_ansi_sequence(b"\x1b[A"), Some((TerminalKey::Up, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[B"), Some((TerminalKey::Down, 3)));
        assert_eq!(
            parse_ansi_sequence(b"\x1b[C"),
            Some((TerminalKey::Right, 3))
        );
        assert_eq!(parse_ansi_sequence(b"\x1b[D"), Some((TerminalKey::Left, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[H"), Some((TerminalKey::Home, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1b[F"), Some((TerminalKey::End, 3)));
        assert_eq!(
            parse_ansi_sequence(b"\x1b[Z"),
            Some((TerminalKey::BackTab, 3))
        );
        assert_eq!(
            parse_ansi_sequence(b"\x1b[3~"),
            Some((TerminalKey::Delete, 4))
        );
        assert_eq!(
            parse_ansi_sequence(b"\x1b[5~"),
            Some((TerminalKey::PageUp, 4))
        );
        assert_eq!(
            parse_ansi_sequence(b"\x1b[6~"),
            Some((TerminalKey::PageDown, 4))
        );
    }

    #[test]
    fn parse_ss3_sequences() {
        assert_eq!(parse_ansi_sequence(b"\x1bOA"), Some((TerminalKey::Up, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOB"), Some((TerminalKey::Down, 3)));
        assert_eq!(
            parse_ansi_sequence(b"\x1bOC"),
            Some((TerminalKey::Right, 3))
        );
        assert_eq!(parse_ansi_sequence(b"\x1bOD"), Some((TerminalKey::Left, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOH"), Some((TerminalKey::Home, 3)));
        assert_eq!(parse_ansi_sequence(b"\x1bOF"), Some((TerminalKey::End, 3)));
    }

    #[test]
    fn parse_utf8_char() {
        let input = "🦀".as_bytes();
        assert_eq!(
            parse_ansi_sequence(input),
            Some((TerminalKey::Char('🦀'), 4))
        );
    }

    #[test]
    fn render_ansi_output() {
        let mut grid = CellGrid::new(2, 4);
        grid.put(
            0,
            0,
            'O',
            CellStyle::new(Color::rgb(255, 0, 0), Color::rgb(0, 0, 0)).with_bold(true),
        );
        grid.put(
            0,
            1,
            'K',
            CellStyle::new(Color::rgb(255, 0, 0), Color::rgb(0, 0, 0)).with_bold(true),
        );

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

    #[test]
    fn test_b1480_terminal_active_lifecycle_and_idempotent_restore() {
        // Ensure starting state is inactive or cleanly restored
        restore_terminal();
        assert!(!is_raw_terminal_active());

        // Idempotent restore when inactive does nothing
        restore_terminal();
        assert!(!is_raw_terminal_active());

        // Simulate active state
        TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
        assert!(is_raw_terminal_active());

        // restore_terminal flips it back to false
        restore_terminal();
        assert!(!is_raw_terminal_active());

        // Second restore is idempotent
        restore_terminal();
        assert!(!is_raw_terminal_active());
    }

    #[test]
    fn test_b1480_panic_hook_cleanup() {
        install_panic_hook();

        // Simulate terminal active before a panic
        TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);
        assert!(is_raw_terminal_active());

        // Catch an unwinding panic to verify the hook executes before unwinding
        let result = std::panic::catch_unwind(|| {
            // Panic inside raw terminal execution
            panic!("b1480 simulated emergency panic in raw terminal");
        });
        assert!(result.is_err());

        // The panic hook should have fired and called restore_terminal()
        assert!(!is_raw_terminal_active());
    }

    #[test]
    fn test_b1480_install_signal_handlers() {
        // Verifies signal handlers install idempotently without error
        install_signal_handlers();
        install_signal_handlers();
    }

    #[test]
    fn test_b1484_async_signal_safe_termios_restoration() {
        #[cfg(unix)]
        {
            // Simulate that termios was captured at raw mode entry
            HAS_ORIG_TERMIOS.store(true, Ordering::SeqCst);
            TERMINAL_RAW_ACTIVE.store(true, Ordering::SeqCst);

            // restore_terminal safely flushes and resets HAS_ORIG_TERMIOS via tcsetattr
            restore_terminal();
            assert!(!is_raw_terminal_active());
            assert!(!HAS_ORIG_TERMIOS.load(Ordering::SeqCst));

            // Second call is idempotent
            restore_terminal();
            assert!(!is_raw_terminal_active());
        }
    }
}
