//! System theme listener and high-contrast accessibility engine (`CAP-004b`, `CAP-004c`).
//!
//! Provides a portable, backend-agnostic abstraction for observing operating system
//! theme transitions (Light, Dark, HighContrast), high contrast mode sub-schemes,
//! event dispatch with deduplication, and WCAG contrast ratio guarantees.

use std::collections::VecDeque;
use std::fmt;

/// Standard light or dark theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    /// Light appearance.
    Light,
    /// Dark appearance.
    Dark,
}

impl ThemeMode {
    /// Returns the stable lowercase identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Portable RGB color representation for theme tokens and contrast verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    /// Creates an RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Relative luminance according to WCAG 2.1 (sRGB formula).
    pub fn relative_luminance(self) -> f32 {
        let channel_lum = |c: u8| -> f32 {
            let s = c as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };

        0.2126 * channel_lum(self.r) + 0.7152 * channel_lum(self.g) + 0.0722 * channel_lum(self.b)
    }

    /// Computes the WCAG 2.1 contrast ratio against another color (range 1.0..21.0).
    pub fn contrast_ratio(self, other: Self) -> f32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (lighter + 0.05) / (darker + 0.05)
    }

    /// Returns true if the contrast ratio between foreground and background meets WCAG AA (>= 4.5:1).
    pub fn meets_wcag_aa(self, background: Self) -> bool {
        self.contrast_ratio(background) >= 4.5
    }

    /// Returns true if the contrast ratio between foreground and background meets WCAG AAA (>= 7.0:1).
    pub fn meets_wcag_aaa(self, background: Self) -> bool {
        self.contrast_ratio(background) >= 7.0
    }
}

/// Ambient operating system theme appearance preference (`CAP-004b`, `CAP-004c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemTheme {
    /// Standard light system appearance.
    Light,
    /// Standard dark system appearance.
    Dark,
    /// High-contrast accessibility mode.
    HighContrast,
}

impl SystemTheme {
    /// Returns the stable lowercase identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::HighContrast => "high_contrast",
        }
    }

    /// Returns true if the detected appearance is dark.
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// Returns true if the detected appearance is light.
    pub fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    /// Returns true if the system is in high contrast mode.
    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrast)
    }

    /// Maps the system theme to the closest standard [`ThemeMode`].
    pub fn to_theme_mode(self) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
            Self::HighContrast => ThemeMode::Dark,
        }
    }
}

impl From<ThemeMode> for SystemTheme {
    fn from(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::Light,
            ThemeMode::Dark => Self::Dark,
        }
    }
}

impl fmt::Display for SystemTheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Specific high contrast accessibility theme scheme (`CAP-004b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighContrastMode {
    /// White text on black background (Windows High Contrast Black / GTK HighContrastInverse).
    WhiteOnBlack,
    /// Black text on white background (Windows High Contrast White / GTK HighContrast).
    BlackOnWhite,
    /// Specialized high contrast scheme #1 (yellow text on black).
    HighContrast1,
    /// Specialized high contrast scheme #2 (green text on black).
    HighContrast2,
    /// Custom or user-configured high contrast palette.
    Custom,
}

impl HighContrastMode {
    /// Returns the stable identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WhiteOnBlack => "white_on_black",
            Self::BlackOnWhite => "black_on_white",
            Self::HighContrast1 => "high_contrast_1",
            Self::HighContrast2 => "high_contrast_2",
            Self::Custom => "custom",
        }
    }

    /// Returns true if the scheme features a dark/black background.
    pub fn is_dark(self) -> bool {
        match self {
            Self::WhiteOnBlack | Self::HighContrast1 | Self::HighContrast2 => true,
            Self::BlackOnWhite => false,
            Self::Custom => true,
        }
    }

    /// Returns true if the scheme features a light/white background.
    pub fn is_light(self) -> bool {
        !self.is_dark()
    }
}

impl fmt::Display for HighContrastMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Resolved semantic color palette for high-contrast accessibility rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighContrastPalette {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub border: Color,
    pub warning: Color,
    pub error: Color,
}

impl HighContrastPalette {
    /// Resolves high contrast semantic colors for a specific mode.
    pub fn for_mode(mode: HighContrastMode) -> Self {
        match mode {
            HighContrastMode::WhiteOnBlack => Self {
                background: Color::rgb(0x00, 0x00, 0x00),
                surface: Color::rgb(0x00, 0x00, 0x00),
                text: Color::rgb(0xFF, 0xFF, 0xFF),
                text_muted: Color::rgb(0x00, 0xFF, 0xFF), // Cyan
                accent: Color::rgb(0x1A, 0xEB, 0xFF),     // Bright cyan
                border: Color::rgb(0xFF, 0xFF, 0xFF),
                warning: Color::rgb(0xFF, 0xFF, 0x00),    // Yellow
                error: Color::rgb(0xFF, 0x33, 0x33),      // Red
            },
            HighContrastMode::BlackOnWhite => Self {
                background: Color::rgb(0xFF, 0xFF, 0xFF),
                surface: Color::rgb(0xFF, 0xFF, 0xFF),
                text: Color::rgb(0x00, 0x00, 0x00),
                text_muted: Color::rgb(0x00, 0x00, 0x80), // Navy
                accent: Color::rgb(0x00, 0x00, 0xCC),     // Dark Blue
                border: Color::rgb(0x00, 0x00, 0x00),
                warning: Color::rgb(0x80, 0x40, 0x00),    // Dark Amber
                error: Color::rgb(0xB0, 0x00, 0x00),      // Dark Red
            },
            HighContrastMode::HighContrast1 => Self {
                background: Color::rgb(0x00, 0x00, 0x00),
                surface: Color::rgb(0x00, 0x00, 0x00),
                text: Color::rgb(0xFF, 0xFF, 0x00),       // Yellow text
                text_muted: Color::rgb(0x00, 0xFF, 0x00), // Green
                accent: Color::rgb(0x00, 0xFF, 0xFF),     // Cyan
                border: Color::rgb(0xFF, 0xFF, 0x00),
                warning: Color::rgb(0xFF, 0xA5, 0x00),    // Orange
                error: Color::rgb(0xFF, 0x45, 0x00),      // Orange-red
            },
            HighContrastMode::HighContrast2 => Self {
                background: Color::rgb(0x00, 0x00, 0x00),
                surface: Color::rgb(0x00, 0x00, 0x00),
                text: Color::rgb(0x00, 0xFF, 0x00),       // Green text
                text_muted: Color::rgb(0x00, 0xFF, 0xFF), // Cyan
                accent: Color::rgb(0xFF, 0xFF, 0x00),     // Yellow
                border: Color::rgb(0x00, 0xFF, 0x00),
                warning: Color::rgb(0xFF, 0xA5, 0x00),
                error: Color::rgb(0xFF, 0x45, 0x00),
            },
            HighContrastMode::Custom => Self {
                background: Color::rgb(0x10, 0x10, 0x10),
                surface: Color::rgb(0x10, 0x10, 0x10),
                text: Color::rgb(0xFF, 0xFF, 0xFF),
                text_muted: Color::rgb(0x80, 0xFF, 0xFF),
                accent: Color::rgb(0xFF, 0xFF, 0x00),
                border: Color::rgb(0xFF, 0xFF, 0xFF),
                warning: Color::rgb(0xFF, 0xCC, 0x00),
                error: Color::rgb(0xFF, 0x55, 0x55),
            },
        }
    }
}

/// An event notifying that the operating system theme has transitioned (`CAP-004b`, `CAP-004c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeChangeEvent {
    /// The newly transitioned system theme.
    pub theme: SystemTheme,
    /// The previous system theme, if known.
    pub previous_theme: Option<SystemTheme>,
    /// High contrast mode details when high contrast is active.
    pub high_contrast_mode: Option<HighContrastMode>,
}

impl ThemeChangeEvent {
    /// Creates a new theme change event.
    pub fn new(theme: SystemTheme) -> Self {
        let high_contrast_mode = if theme == SystemTheme::HighContrast {
            Some(HighContrastMode::Custom)
        } else {
            None
        };
        Self {
            theme,
            previous_theme: None,
            high_contrast_mode,
        }
    }

    /// Sets the previous theme.
    pub fn with_previous(mut self, prev: SystemTheme) -> Self {
        self.previous_theme = Some(prev);
        self
    }

    /// Sets high contrast mode details.
    pub fn with_high_contrast(mut self, hc: HighContrastMode) -> Self {
        self.theme = SystemTheme::HighContrast;
        self.high_contrast_mode = Some(hc);
        self
    }

    /// Returns the current / new system theme.
    pub fn theme(&self) -> SystemTheme {
        self.theme
    }

    /// Returns the previous system theme.
    pub fn previous(&self) -> Option<SystemTheme> {
        self.previous_theme
    }

    /// Returns the previous system theme.
    pub fn previous_theme(&self) -> Option<SystemTheme> {
        self.previous_theme
    }

    /// Returns high contrast mode details if active.
    pub fn high_contrast_mode(&self) -> Option<HighContrastMode> {
        self.high_contrast_mode
    }

    /// Returns true if the transitioned theme is high contrast.
    pub fn is_high_contrast(&self) -> bool {
        self.theme == SystemTheme::HighContrast || self.high_contrast_mode.is_some()
    }

    /// Returns true if the transitioned appearance is dark.
    pub fn is_dark(&self) -> bool {
        match self.theme {
            SystemTheme::Dark => true,
            SystemTheme::Light => false,
            SystemTheme::HighContrast => self.high_contrast_mode.map_or(true, |hc| hc.is_dark()),
        }
    }

    /// Returns true if the transitioned appearance is light.
    pub fn is_light(&self) -> bool {
        !self.is_dark()
    }
}

impl fmt::Display for ThemeChangeEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.theme, self.high_contrast_mode) {
            (SystemTheme::HighContrast, Some(hc)) => {
                write!(f, "ThemeChanged(HighContrast: {})", hc)
            }
            (t, _) => write!(f, "ThemeChanged({})", t),
        }
    }
}

/// Trait contract for system theme observation and notification (`CAP-004b`).
pub trait ThemeListener: Send + Sync {
    /// Returns the current detected system theme.
    fn current_theme(&self) -> SystemTheme;

    /// Returns the specific high contrast mode if active.
    fn high_contrast_mode(&self) -> Option<HighContrastMode> {
        None
    }

    /// Returns true if the system is currently in a high contrast accessibility mode.
    fn is_high_contrast(&self) -> bool {
        self.current_theme() == SystemTheme::HighContrast || self.high_contrast_mode().is_some()
    }

    /// Polls for the next pending theme change event.
    fn poll_event(&mut self) -> Option<ThemeChangeEvent>;

    /// Drains all pending theme change events into a vector.
    fn drain_events(&mut self) -> Vec<ThemeChangeEvent> {
        let mut events = Vec::new();
        while let Some(event) = self.poll_event() {
            events.push(event);
        }
        events
    }

    /// Hook invoked when a theme change event occurs or is processed.
    fn on_theme_change(&mut self, _event: ThemeChangeEvent) {}
}

/// Deterministic mock reference implementation of [`ThemeListener`] for testing and CI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockThemeListener {
    current_theme: SystemTheme,
    high_contrast_mode: Option<HighContrastMode>,
    event_queue: VecDeque<ThemeChangeEvent>,
    history: Vec<ThemeChangeEvent>,
    deduplication: bool,
}

impl Default for MockThemeListener {
    fn default() -> Self {
        Self::new(SystemTheme::Light)
    }
}

impl MockThemeListener {
    /// Creates a new mock theme listener initialized with a given theme.
    pub fn new(initial_theme: SystemTheme) -> Self {
        let hc = if initial_theme == SystemTheme::HighContrast {
            Some(HighContrastMode::Custom)
        } else {
            None
        };
        Self {
            current_theme: initial_theme,
            high_contrast_mode: hc,
            event_queue: VecDeque::new(),
            history: Vec::new(),
            deduplication: true,
        }
    }

    /// Convenience constructor for standard light theme.
    pub fn light() -> Self {
        Self::new(SystemTheme::Light)
    }

    /// Convenience constructor for standard dark theme.
    pub fn dark() -> Self {
        Self::new(SystemTheme::Dark)
    }

    /// Convenience constructor for high contrast mode.
    pub fn high_contrast(mode: HighContrastMode) -> Self {
        let mut listener = Self::new(SystemTheme::HighContrast);
        listener.high_contrast_mode = Some(mode);
        listener
    }

    /// Enables or disables duplicate event suppression.
    pub fn set_deduplication(&mut self, enabled: bool) {
        self.deduplication = enabled;
    }

    /// Returns whether duplicate suppression is enabled.
    pub fn deduplication(&self) -> bool {
        self.deduplication
    }

    /// Changes the current theme. If deduplication is active and the theme matches,
    /// returns false without queuing a redundant event.
    pub fn set_theme(&mut self, theme: SystemTheme) -> bool {
        if self.deduplication && self.current_theme == theme && self.high_contrast_mode.is_none() {
            return false;
        }

        let prev = self.current_theme;
        self.current_theme = theme;
        self.high_contrast_mode = if theme == SystemTheme::HighContrast {
            self.high_contrast_mode.or(Some(HighContrastMode::Custom))
        } else {
            None
        };

        let event = ThemeChangeEvent {
            theme,
            previous_theme: Some(prev),
            high_contrast_mode: self.high_contrast_mode,
        };

        self.event_queue.push_back(event);
        self.history.push(event);
        true
    }

    /// Sets high contrast mode, transitioning current theme to `HighContrast`.
    pub fn set_high_contrast(&mut self, mode: HighContrastMode) -> bool {
        if self.deduplication
            && self.current_theme == SystemTheme::HighContrast
            && self.high_contrast_mode == Some(mode)
        {
            return false;
        }

        let prev = self.current_theme;
        self.current_theme = SystemTheme::HighContrast;
        self.high_contrast_mode = Some(mode);

        let event = ThemeChangeEvent {
            theme: SystemTheme::HighContrast,
            previous_theme: Some(prev),
            high_contrast_mode: Some(mode),
        };

        self.event_queue.push_back(event);
        self.history.push(event);
        true
    }

    /// Exits high contrast mode and restores standard light or dark theme.
    pub fn clear_high_contrast(&mut self, fallback_theme: SystemTheme) -> bool {
        let target = if fallback_theme == SystemTheme::HighContrast {
            SystemTheme::Light
        } else {
            fallback_theme
        };
        self.set_theme(target)
    }

    /// Simulates an OS theme change notification with optional high contrast scheme.
    pub fn simulate_system_change(
        &mut self,
        theme: SystemTheme,
        hc: Option<HighContrastMode>,
    ) -> bool {
        if let Some(mode) = hc {
            self.set_high_contrast(mode)
        } else {
            self.set_theme(theme)
        }
    }

    /// Directly enqueues an event into the pending queue.
    pub fn push_event(&mut self, event: ThemeChangeEvent) {
        self.event_queue.push_back(event);
    }

    /// Returns the number of events pending in the queue.
    pub fn event_count(&self) -> usize {
        self.event_queue.len()
    }

    /// Returns true if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.event_queue.is_empty()
    }

    /// Returns the history of all dispatched events.
    pub fn history(&self) -> &[ThemeChangeEvent] {
        &self.history
    }

    /// Clears all pending events in the queue.
    pub fn clear_events(&mut self) {
        self.event_queue.clear();
    }

    /// Clears the event dispatch history.
    pub fn clear_history(&mut self) {
        self.history.clear();
    }
}

impl ThemeListener for MockThemeListener {
    fn current_theme(&self) -> SystemTheme {
        self.current_theme
    }

    fn high_contrast_mode(&self) -> Option<HighContrastMode> {
        self.high_contrast_mode
    }

    fn is_high_contrast(&self) -> bool {
        self.current_theme == SystemTheme::HighContrast || self.high_contrast_mode.is_some()
    }

    fn poll_event(&mut self) -> Option<ThemeChangeEvent> {
        self.event_queue.pop_front()
    }

    fn on_theme_change(&mut self, event: ThemeChangeEvent) {
        self.history.push(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_theme_predicates_and_identifiers() {
        let light = SystemTheme::Light;
        let dark = SystemTheme::Dark;
        let hc = SystemTheme::HighContrast;

        assert!(light.is_light());
        assert!(!light.is_dark());
        assert!(!light.is_high_contrast());
        assert_eq!(light.as_str(), "light");
        assert_eq!(format!("{}", light), "light");

        assert!(!dark.is_light());
        assert!(dark.is_dark());
        assert!(!dark.is_high_contrast());
        assert_eq!(dark.as_str(), "dark");
        assert_eq!(format!("{}", dark), "dark");

        assert!(!hc.is_light());
        assert!(!hc.is_dark());
        assert!(hc.is_high_contrast());
        assert_eq!(hc.as_str(), "high_contrast");
        assert_eq!(format!("{}", hc), "high_contrast");
    }

    #[test]
    fn high_contrast_mode_predicates_and_luminance() {
        let wob = HighContrastMode::WhiteOnBlack;
        let bow = HighContrastMode::BlackOnWhite;
        let hc1 = HighContrastMode::HighContrast1;
        let hc2 = HighContrastMode::HighContrast2;
        let custom = HighContrastMode::Custom;

        assert!(wob.is_dark());
        assert!(!wob.is_light());
        assert_eq!(wob.as_str(), "white_on_black");

        assert!(!bow.is_dark());
        assert!(bow.is_light());
        assert_eq!(bow.as_str(), "black_on_white");

        assert!(hc1.is_dark());
        assert_eq!(hc1.as_str(), "high_contrast_1");

        assert!(hc2.is_dark());
        assert_eq!(hc2.as_str(), "high_contrast_2");

        assert!(custom.is_dark());
        assert_eq!(custom.as_str(), "custom");
    }

    #[test]
    fn theme_change_event_builder_and_accessors() {
        let event = ThemeChangeEvent::new(SystemTheme::Dark)
            .with_previous(SystemTheme::Light);

        assert_eq!(event.theme(), SystemTheme::Dark);
        assert_eq!(event.previous(), Some(SystemTheme::Light));
        assert_eq!(event.previous_theme(), Some(SystemTheme::Light));
        assert!(!event.is_high_contrast());
        assert!(event.is_dark());
        assert!(!event.is_light());

        let hc_event = ThemeChangeEvent::new(SystemTheme::Light)
            .with_high_contrast(HighContrastMode::WhiteOnBlack);

        assert_eq!(hc_event.theme(), SystemTheme::HighContrast);
        assert_eq!(hc_event.high_contrast_mode(), Some(HighContrastMode::WhiteOnBlack));
        assert!(hc_event.is_high_contrast());
        assert!(hc_event.is_dark());
        assert!(!hc_event.is_light());
        assert_eq!(format!("{}", hc_event), "ThemeChanged(HighContrast: white_on_black)");
    }

    #[test]
    fn mock_theme_listener_initial_state() {
        let default_listener = MockThemeListener::default();
        assert_eq!(default_listener.current_theme(), SystemTheme::Light);
        assert_eq!(default_listener.high_contrast_mode(), None);
        assert!(!default_listener.is_high_contrast());
        assert_eq!(default_listener.event_count(), 0);
        assert!(!default_listener.has_events());

        let dark_listener = MockThemeListener::dark();
        assert_eq!(dark_listener.current_theme(), SystemTheme::Dark);
        assert_eq!(dark_listener.high_contrast_mode(), None);

        let hc_listener = MockThemeListener::high_contrast(HighContrastMode::BlackOnWhite);
        assert_eq!(hc_listener.current_theme(), SystemTheme::HighContrast);
        assert_eq!(hc_listener.high_contrast_mode(), Some(HighContrastMode::BlackOnWhite));
        assert!(hc_listener.is_high_contrast());
    }

    #[test]
    fn mock_theme_listener_set_theme_and_deduplication() {
        let mut listener = MockThemeListener::light();

        // First transition: Light -> Dark emits event.
        let changed = listener.set_theme(SystemTheme::Dark);
        assert!(changed);
        assert_eq!(listener.current_theme(), SystemTheme::Dark);
        assert_eq!(listener.event_count(), 1);

        let event = listener.poll_event().unwrap();
        assert_eq!(event.theme, SystemTheme::Dark);
        assert_eq!(event.previous_theme, Some(SystemTheme::Light));

        // Redundant transition: Dark -> Dark is suppressed by deduplication.
        let duplicate = listener.set_theme(SystemTheme::Dark);
        assert!(!duplicate);
        assert_eq!(listener.event_count(), 0);

        // Disable deduplication and verify duplicate is queued.
        listener.set_deduplication(false);
        let forced = listener.set_theme(SystemTheme::Dark);
        assert!(forced);
        assert_eq!(listener.event_count(), 1);
    }

    #[test]
    fn mock_theme_listener_high_contrast_transitions() {
        let mut listener = MockThemeListener::light();

        // Transition to high contrast.
        let changed = listener.set_high_contrast(HighContrastMode::WhiteOnBlack);
        assert!(changed);
        assert_eq!(listener.current_theme(), SystemTheme::HighContrast);
        assert_eq!(listener.high_contrast_mode(), Some(HighContrastMode::WhiteOnBlack));
        assert!(listener.is_high_contrast());

        let event = listener.poll_event().unwrap();
        assert_eq!(event.theme, SystemTheme::HighContrast);
        assert_eq!(event.high_contrast_mode, Some(HighContrastMode::WhiteOnBlack));

        // Re-entering same high contrast mode is deduplicated.
        assert!(!listener.set_high_contrast(HighContrastMode::WhiteOnBlack));

        // Switching high contrast schemes emits an event.
        assert!(listener.set_high_contrast(HighContrastMode::HighContrast1));
        assert_eq!(listener.high_contrast_mode(), Some(HighContrastMode::HighContrast1));

        // Clearing high contrast restores light theme.
        assert!(listener.clear_high_contrast(SystemTheme::Light));
        assert_eq!(listener.current_theme(), SystemTheme::Light);
        assert_eq!(listener.high_contrast_mode(), None);
        assert!(!listener.is_high_contrast());
    }

    #[test]
    fn mock_theme_listener_drain_events() {
        let mut listener = MockThemeListener::light();
        listener.set_theme(SystemTheme::Dark);
        listener.set_theme(SystemTheme::Light);
        listener.set_high_contrast(HighContrastMode::WhiteOnBlack);

        assert_eq!(listener.event_count(), 3);
        let drained = listener.drain_events();
        assert_eq!(drained.len(), 3);
        assert_eq!(listener.event_count(), 0);
        assert!(!listener.has_events());

        assert_eq!(drained[0].theme, SystemTheme::Dark);
        assert_eq!(drained[1].theme, SystemTheme::Light);
        assert_eq!(drained[2].theme, SystemTheme::HighContrast);
    }

    #[test]
    fn mock_theme_listener_history_tracking() {
        let mut listener = MockThemeListener::light();
        listener.set_theme(SystemTheme::Dark);
        listener.set_high_contrast(HighContrastMode::BlackOnWhite);

        assert_eq!(listener.history().len(), 2);
        assert_eq!(listener.history()[0].theme, SystemTheme::Dark);
        assert_eq!(listener.history()[1].theme, SystemTheme::HighContrast);

        listener.clear_history();
        assert_eq!(listener.history().len(), 0);
        // Event queue remains untouched when clearing history.
        assert_eq!(listener.event_count(), 2);
    }

    #[test]
    fn wcag_contrast_ratio_black_and_white() {
        let black = Color::rgb(0, 0, 0);
        let white = Color::rgb(255, 255, 255);

        let ratio = black.contrast_ratio(white);
        assert!((ratio - 21.0).abs() < 0.01);
        assert!(black.meets_wcag_aa(white));
        assert!(black.meets_wcag_aaa(white));
        assert!(white.meets_wcag_aa(black));
        assert!(white.meets_wcag_aaa(black));
    }

    #[test]
    fn wcag_contrast_ratio_aa_and_aaa_compliance() {
        for mode in [
            HighContrastMode::WhiteOnBlack,
            HighContrastMode::BlackOnWhite,
            HighContrastMode::HighContrast1,
            HighContrastMode::HighContrast2,
        ] {
            let palette = HighContrastPalette::for_mode(mode);
            let text_ratio = palette.text.contrast_ratio(palette.background);
            assert!(
                text_ratio >= 7.0,
                "Mode {:?} text contrast ratio {} failed WCAG AAA threshold 7.0",
                mode,
                text_ratio
            );
        }
    }

    #[test]
    fn system_theme_conversion_to_theme_mode() {
        assert_eq!(SystemTheme::Light.to_theme_mode(), ThemeMode::Light);
        assert_eq!(SystemTheme::Dark.to_theme_mode(), ThemeMode::Dark);
        assert_eq!(SystemTheme::HighContrast.to_theme_mode(), ThemeMode::Dark);

        assert_eq!(SystemTheme::from(ThemeMode::Light), SystemTheme::Light);
        assert_eq!(SystemTheme::from(ThemeMode::Dark), SystemTheme::Dark);
    }

    #[test]
    fn mock_theme_listener_trait_dispatch() {
        let mut mock = MockThemeListener::dark();
        let trait_obj: &mut dyn ThemeListener = &mut mock;

        assert_eq!(trait_obj.current_theme(), SystemTheme::Dark);
        assert!(!trait_obj.is_high_contrast());
        assert_eq!(trait_obj.high_contrast_mode(), None);
        assert_eq!(trait_obj.poll_event(), None);

        let ev = ThemeChangeEvent::new(SystemTheme::Light);
        trait_obj.on_theme_change(ev);
        assert_eq!(trait_obj.current_theme(), SystemTheme::Dark);
    }
}
