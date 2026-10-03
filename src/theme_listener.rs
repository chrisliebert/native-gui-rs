//! System theme listener and high-contrast accessibility engine (`CAP-004b`, `CAP-004c`).
//!
//! Provides a portable, backend-agnostic abstraction for observing operating system
//! theme transitions (Light, Dark, HighContrast), high contrast mode sub-schemes,
//! system presets (BlackOnWhite, WhiteOnBlack, Desert, NightSky), theme change hooks,
//! event dispatch with deduplication, and WCAG 2.1 AAA (>= 7.0:1) contrast ratio guarantees.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::convert::TryFrom;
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
    /// Pure white color `#FFFFFF`.
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);
    /// Pure black color `#000000`.
    pub const BLACK: Self = Self::rgb(0x00, 0x00, 0x00);

    /// Creates an RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Creates a color from a 24-bit RGB integer (e.g. `0xFFFAEE`).
    pub const fn hex(val: u32) -> Self {
        Self {
            r: ((val >> 16) & 0xFF) as u8,
            g: ((val >> 8) & 0xFF) as u8,
            b: (val & 0xFF) as u8,
        }
    }

    /// Converts the color to a 24-bit hexadecimal integer `0xRRGGBB`.
    pub const fn to_hex(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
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

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

impl From<(u8, u8, u8)> for Color {
    fn from((r, g, b): (u8, u8, u8)) -> Self {
        Self::rgb(r, g, b)
    }
}

impl From<Color> for (u8, u8, u8) {
    fn from(c: Color) -> Self {
        (c.r, c.g, c.b)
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

/// Presets for system high-contrast accessibility rendering (`CAP-004b`).
///
/// Implements standard system contrast themes ensuring WCAG AAA (>= 7.0:1) contrast ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighContrastPreset {
    /// Black text on white background (Windows High Contrast White / GTK HighContrast).
    BlackOnWhite,
    /// White text on black background (Windows High Contrast Black / GTK HighContrastInverse).
    WhiteOnBlack,
    /// Warm earth tones on light parchment background (Windows 11 Desert contrast theme).
    Desert,
    /// High-luminance celestial tones on deep nocturnal background (Windows 11 Night Sky contrast theme).
    NightSky,
}

impl HighContrastPreset {
    /// All canonical high-contrast presets.
    pub const ALL: [Self; 4] = [
        Self::BlackOnWhite,
        Self::WhiteOnBlack,
        Self::Desert,
        Self::NightSky,
    ];

    /// Returns the stable lowercase identifier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlackOnWhite => "black_on_white",
            Self::WhiteOnBlack => "white_on_black",
            Self::Desert => "desert",
            Self::NightSky => "night_sky",
        }
    }

    /// Returns true if the preset features a dark background.
    pub fn is_dark(self) -> bool {
        match self {
            Self::BlackOnWhite | Self::Desert => false,
            Self::WhiteOnBlack | Self::NightSky => true,
        }
    }

    /// Returns true if the preset features a light background.
    pub fn is_light(self) -> bool {
        !self.is_dark()
    }

    /// Converts this preset into the corresponding [`HighContrastMode`].
    pub fn to_mode(self) -> HighContrastMode {
        match self {
            Self::BlackOnWhite => HighContrastMode::BlackOnWhite,
            Self::WhiteOnBlack => HighContrastMode::WhiteOnBlack,
            Self::Desert => HighContrastMode::Desert,
            Self::NightSky => HighContrastMode::NightSky,
        }
    }

    /// Resolves the [`HighContrastPalette`] for this preset.
    pub fn palette(self) -> HighContrastPalette {
        HighContrastPalette::for_preset(self)
    }
}

impl From<HighContrastPreset> for HighContrastMode {
    fn from(preset: HighContrastPreset) -> Self {
        preset.to_mode()
    }
}

impl TryFrom<HighContrastMode> for HighContrastPreset {
    type Error = ();

    fn try_from(mode: HighContrastMode) -> Result<Self, Self::Error> {
        mode.to_preset().ok_or(())
    }
}

impl fmt::Display for HighContrastPreset {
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
    /// Warm earth tones on light parchment background (Windows 11 Desert contrast theme).
    Desert,
    /// High-luminance celestial tones on deep nocturnal background (Windows 11 Night Sky contrast theme).
    NightSky,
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
            Self::Desert => "desert",
            Self::NightSky => "night_sky",
            Self::HighContrast1 => "high_contrast_1",
            Self::HighContrast2 => "high_contrast_2",
            Self::Custom => "custom",
        }
    }

    /// Returns true if the scheme features a dark/black background.
    pub fn is_dark(self) -> bool {
        match self {
            Self::WhiteOnBlack
            | Self::NightSky
            | Self::HighContrast1
            | Self::HighContrast2
            | Self::Custom => true,
            Self::BlackOnWhite | Self::Desert => false,
        }
    }

    /// Returns true if the scheme features a light/white background.
    pub fn is_light(self) -> bool {
        !self.is_dark()
    }

    /// Converts this mode to a standard [`HighContrastPreset`] if it matches one.
    pub fn to_preset(self) -> Option<HighContrastPreset> {
        match self {
            Self::BlackOnWhite => Some(HighContrastPreset::BlackOnWhite),
            Self::WhiteOnBlack => Some(HighContrastPreset::WhiteOnBlack),
            Self::Desert => Some(HighContrastPreset::Desert),
            Self::NightSky => Some(HighContrastPreset::NightSky),
            _ => None,
        }
    }

    /// Resolves the corresponding [`HighContrastPalette`].
    pub fn palette(self) -> HighContrastPalette {
        HighContrastPalette::for_mode(self)
    }
}

impl fmt::Display for HighContrastMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Resolved semantic color palette for high-contrast accessibility rendering (`CAP-004b`).
///
/// Guarantees WCAG 2.1 AAA contrast ratios (>= 7.0:1) for primary text, button text,
/// and highlighted text elements across all standard presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighContrastPalette {
    /// Window and canvas background fill.
    pub background: Color,
    /// Grouped container and panel surface fill.
    pub surface: Color,
    /// Primary high-contrast readable text.
    pub text: Color,
    /// Secondary high-contrast readable text.
    pub text_muted: Color,
    /// Primary interactive accent and focus indicator.
    pub accent: Color,
    /// Explicit high-visibility border outline.
    pub border: Color,
    /// High-contrast warning severity indicator.
    pub warning: Color,
    /// High-contrast error severity indicator.
    pub error: Color,
    /// Push button surface face.
    pub button_face: Color,
    /// Push button foreground label text.
    pub button_text: Color,
    /// Selected item / active row highlight fill.
    pub highlight: Color,
    /// Foreground text on selected item / active row highlight.
    pub highlight_text: Color,
    /// Disabled control text cue.
    pub disabled_text: Color,
}

impl Default for HighContrastPalette {
    fn default() -> Self {
        Self::white_on_black()
    }
}

impl HighContrastPalette {
    /// Built-in BlackOnWhite preset (Windows High Contrast White / GTK HighContrast).
    ///
    /// Background is pure white (`#FFFFFF`) with pure black text (`#000000`),
    /// achieving a 21.0:1 WCAG AAA contrast ratio.
    pub fn black_on_white() -> Self {
        Self {
            background: Color::rgb(0xFF, 0xFF, 0xFF),
            surface: Color::rgb(0xFF, 0xFF, 0xFF),
            text: Color::rgb(0x00, 0x00, 0x00),
            text_muted: Color::rgb(0x00, 0x00, 0x64), // Dark Navy (17.7:1)
            accent: Color::rgb(0x00, 0x00, 0x8C),     // Deep Blue (15.2:1)
            border: Color::rgb(0x00, 0x00, 0x00),     // Solid black outline (21.0:1)
            warning: Color::rgb(0x6E, 0x30, 0x00),    // Dark Amber (10.1:1)
            error: Color::rgb(0x90, 0x00, 0x00),      // Dark Red (9.6:1)
            button_face: Color::rgb(0xFF, 0xFF, 0xFF),
            button_text: Color::rgb(0x00, 0x00, 0x00), // (21.0:1)
            highlight: Color::rgb(0x00, 0x1A, 0x66),   // Deep Navy highlight
            highlight_text: Color::rgb(0xFF, 0xFF, 0xFF), // (15.7:1)
            disabled_text: Color::rgb(0x55, 0x55, 0x55), // Mid Gray (7.5:1)
        }
    }

    /// Built-in WhiteOnBlack preset (Windows High Contrast Black / GTK HighContrastInverse).
    ///
    /// Background is pure black (`#000000`) with pure white text (`#FFFFFF`),
    /// achieving a 21.0:1 WCAG AAA contrast ratio.
    pub fn white_on_black() -> Self {
        Self {
            background: Color::rgb(0x00, 0x00, 0x00),
            surface: Color::rgb(0x00, 0x00, 0x00),
            text: Color::rgb(0xFF, 0xFF, 0xFF),
            text_muted: Color::rgb(0x00, 0xFF, 0xFF), // Bright Cyan (16.8:1)
            accent: Color::rgb(0x1A, 0xEB, 0xFF),     // Electric Cyan (14.4:1)
            border: Color::rgb(0xFF, 0xFF, 0xFF),     // Solid white outline (21.0:1)
            warning: Color::rgb(0xFF, 0xFF, 0x00),    // Bright Yellow (19.6:1)
            error: Color::rgb(0xFF, 0x66, 0x66),      // Bright Coral Red (7.3:1)
            button_face: Color::rgb(0x00, 0x00, 0x00),
            button_text: Color::rgb(0xFF, 0xFF, 0xFF), // (21.0:1)
            highlight: Color::rgb(0x00, 0x28, 0x8C),   // Deep Royal Blue
            highlight_text: Color::rgb(0xFF, 0xFF, 0xFF), // (12.5:1)
            disabled_text: Color::rgb(0x00, 0xCC, 0x00), // High-visibility Green (9.6:1)
        }
    }

    /// Built-in Desert preset (Windows 11 Desert contrast theme).
    ///
    /// Background is warm floral sand parchment (`#FFFAF0`) with dark umber text (`#201205`),
    /// achieving a 17.5:1 WCAG AAA contrast ratio.
    pub fn desert() -> Self {
        Self {
            background: Color::rgb(0xFF, 0xFA, 0xF0),
            surface: Color::rgb(0xFF, 0xFA, 0xF0),
            text: Color::rgb(0x20, 0x12, 0x05),        // Dark Umber (17.5:1)
            text_muted: Color::rgb(0x4A, 0x1E, 0x00),  // Deep Terracotta (13.7:1)
            accent: Color::rgb(0x00, 0x48, 0x55),      // Desert Oasis Teal (9.8:1)
            border: Color::rgb(0x40, 0x20, 0x08),      // Deep Umber border (14.1:1)
            warning: Color::rgb(0x75, 0x33, 0x00),     // Dark Amber (9.0:1)
            error: Color::rgb(0x8B, 0x00, 0x00),       // Deep Crimson (9.6:1)
            button_face: Color::rgb(0xFF, 0xFA, 0xF0),
            button_text: Color::rgb(0x20, 0x12, 0x05), // (17.5:1)
            highlight: Color::rgb(0x00, 0x3E, 0x4C),   // Deep Oasis Teal highlight
            highlight_text: Color::rgb(0xFF, 0xFA, 0xF0), // (11.2:1)
            disabled_text: Color::rgb(0x55, 0x44, 0x33), // Desert Sand Gray (8.9:1)
        }
    }

    /// Built-in NightSky preset (Windows 11 Night Sky contrast theme).
    ///
    /// Background is pure nocturnal black (`#000000`) with celestial white text (`#FFFFFF`)
    /// and starlight azure highlights, achieving a 21.0:1 WCAG AAA contrast ratio.
    pub fn night_sky() -> Self {
        Self {
            background: Color::rgb(0x00, 0x00, 0x00),
            surface: Color::rgb(0x00, 0x00, 0x00),
            text: Color::rgb(0xFF, 0xFF, 0xFF),
            text_muted: Color::rgb(0x99, 0xCC, 0xFF), // Starlight Light Blue (12.4:1)
            accent: Color::rgb(0x80, 0xDF, 0xFF),     // Celestial Azure (13.9:1)
            border: Color::rgb(0xB0, 0xC4, 0xDE),     // Light Steel Blue border (11.8:1)
            warning: Color::rgb(0xFF, 0xE0, 0x66),    // Stellar Gold (16.1:1)
            error: Color::rgb(0xFF, 0x6B, 0x6B),      // Nebula Coral (7.6:1)
            button_face: Color::rgb(0x00, 0x00, 0x00),
            button_text: Color::rgb(0xFF, 0xFF, 0xFF), // (21.0:1)
            highlight: Color::rgb(0x1E, 0x3F, 0x7A),   // Deep Twilight Blue
            highlight_text: Color::rgb(0xFF, 0xFF, 0xFF), // (10.3:1)
            disabled_text: Color::rgb(0x66, 0xAA, 0xDD), // Soft Celestial Blue (8.4:1)
        }
    }

    /// Resolves high contrast semantic colors for a preset.
    pub fn for_preset(preset: HighContrastPreset) -> Self {
        match preset {
            HighContrastPreset::BlackOnWhite => Self::black_on_white(),
            HighContrastPreset::WhiteOnBlack => Self::white_on_black(),
            HighContrastPreset::Desert => Self::desert(),
            HighContrastPreset::NightSky => Self::night_sky(),
        }
    }

    /// Resolves high contrast semantic colors for a specific mode.
    pub fn for_mode(mode: HighContrastMode) -> Self {
        match mode {
            HighContrastMode::BlackOnWhite => Self::black_on_white(),
            HighContrastMode::WhiteOnBlack => Self::white_on_black(),
            HighContrastMode::Desert => Self::desert(),
            HighContrastMode::NightSky => Self::night_sky(),
            HighContrastMode::HighContrast1 => Self {
                background: Color::rgb(0x00, 0x00, 0x00),
                surface: Color::rgb(0x00, 0x00, 0x00),
                text: Color::rgb(0xFF, 0xFF, 0x00),       // Yellow text (19.6:1)
                text_muted: Color::rgb(0x00, 0xFF, 0x00), // Green (15.3:1)
                accent: Color::rgb(0x00, 0xFF, 0xFF),     // Cyan (16.8:1)
                border: Color::rgb(0xFF, 0xFF, 0x00),
                warning: Color::rgb(0xFF, 0xA5, 0x00),    // Orange (10.7:1)
                error: Color::rgb(0xFF, 0x45, 0x00),      // Orange-red (7.3:1)
                button_face: Color::rgb(0x00, 0x00, 0x00),
                button_text: Color::rgb(0xFF, 0xFF, 0x00), // (19.6:1)
                highlight: Color::rgb(0x00, 0x40, 0x40),
                highlight_text: Color::rgb(0xFF, 0xFF, 0x00), // (12.2:1)
                disabled_text: Color::rgb(0x00, 0xCC, 0x00),
            },
            HighContrastMode::HighContrast2 => Self {
                background: Color::rgb(0x00, 0x00, 0x00),
                surface: Color::rgb(0x00, 0x00, 0x00),
                text: Color::rgb(0x00, 0xFF, 0x00),       // Green text (15.3:1)
                text_muted: Color::rgb(0x00, 0xFF, 0xFF), // Cyan (16.8:1)
                accent: Color::rgb(0xFF, 0xFF, 0x00),     // Yellow (19.6:1)
                border: Color::rgb(0x00, 0xFF, 0x00),
                warning: Color::rgb(0xFF, 0xA5, 0x00),
                error: Color::rgb(0xFF, 0x45, 0x00),
                button_face: Color::rgb(0x00, 0x00, 0x00),
                button_text: Color::rgb(0x00, 0xFF, 0x00), // (15.3:1)
                highlight: Color::rgb(0x00, 0x44, 0x22),
                highlight_text: Color::rgb(0x00, 0xFF, 0x00), // (9.8:1)
                disabled_text: Color::rgb(0x00, 0xAA, 0x00),
            },
            HighContrastMode::Custom => Self {
                background: Color::rgb(0x10, 0x10, 0x10),
                surface: Color::rgb(0x10, 0x10, 0x10),
                text: Color::rgb(0xFF, 0xFF, 0xFF),       // (19.0:1)
                text_muted: Color::rgb(0x80, 0xFF, 0xFF),
                accent: Color::rgb(0xFF, 0xFF, 0x00),
                border: Color::rgb(0xFF, 0xFF, 0xFF),
                warning: Color::rgb(0xFF, 0xCC, 0x00),
                error: Color::rgb(0xFF, 0x55, 0x55),
                button_face: Color::rgb(0x10, 0x10, 0x10),
                button_text: Color::rgb(0xFF, 0xFF, 0xFF),
                highlight: Color::rgb(0x20, 0x40, 0x80),
                highlight_text: Color::rgb(0xFF, 0xFF, 0xFF),
                disabled_text: Color::rgb(0x88, 0x88, 0x88),
            },
        }
    }

    /// Identifies the preset this palette matches, if any.
    pub fn preset(&self) -> Option<HighContrastPreset> {
        if *self == Self::black_on_white() {
            Some(HighContrastPreset::BlackOnWhite)
        } else if *self == Self::white_on_black() {
            Some(HighContrastPreset::WhiteOnBlack)
        } else if *self == Self::desert() {
            Some(HighContrastPreset::Desert)
        } else if *self == Self::night_sky() {
            Some(HighContrastPreset::NightSky)
        } else {
            None
        }
    }

    /// Computes the primary text contrast ratio against the background.
    pub fn text_contrast_ratio(&self) -> f32 {
        self.text.contrast_ratio(self.background)
    }

    /// Computes the button label text contrast ratio against the button face.
    pub fn button_contrast_ratio(&self) -> f32 {
        self.button_text.contrast_ratio(self.button_face)
    }

    /// Computes the highlight text contrast ratio against the highlight background.
    pub fn highlight_contrast_ratio(&self) -> f32 {
        self.highlight_text.contrast_ratio(self.highlight)
    }

    /// Computes the secondary muted text contrast ratio against the background.
    pub fn text_muted_contrast_ratio(&self) -> f32 {
        self.text_muted.contrast_ratio(self.background)
    }

    /// Computes the disabled text contrast ratio against the background.
    pub fn disabled_text_contrast_ratio(&self) -> f32 {
        self.disabled_text.contrast_ratio(self.background)
    }

    /// Returns true if primary text meets WCAG AA (>= 4.5:1).
    pub fn meets_wcag_aa(&self) -> bool {
        self.text.meets_wcag_aa(self.background)
    }

    /// Returns true if primary text meets WCAG AAA (>= 7.0:1).
    pub fn meets_wcag_aaa(&self) -> bool {
        self.text.meets_wcag_aaa(self.background)
    }

    /// Returns true if all core readable typography elements (primary text,
    /// button text, and selected highlight text) meet WCAG AAA (>= 7.0:1).
    pub fn all_meet_wcag_aaa(&self) -> bool {
        self.text.meets_wcag_aaa(self.background)
            && self.button_text.meets_wcag_aaa(self.button_face)
            && self.highlight_text.meets_wcag_aaa(self.highlight)
    }

    /// Generates a structured contrast verification report.
    pub fn contrast_report(&self) -> ContrastReport {
        let text_ratio = self.text_contrast_ratio();
        let text_muted_ratio = self.text_muted_contrast_ratio();
        let button_ratio = self.button_contrast_ratio();
        let highlight_ratio = self.highlight_contrast_ratio();
        let meets_aaa = self.all_meet_wcag_aaa();
        let meets_aa = self.meets_wcag_aa()
            && self.button_text.meets_wcag_aa(self.button_face)
            && self.highlight_text.meets_wcag_aa(self.highlight);

        ContrastReport {
            text_ratio,
            text_muted_ratio,
            button_ratio,
            highlight_ratio,
            meets_aaa,
            meets_aa,
        }
    }
}

/// Structured contrast ratio report for high-contrast accessibility verification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastReport {
    /// Contrast ratio for primary text against window background.
    pub text_ratio: f32,
    /// Contrast ratio for muted secondary text against window background.
    pub text_muted_ratio: f32,
    /// Contrast ratio for button text against button face.
    pub button_ratio: f32,
    /// Contrast ratio for highlight text against highlight selection fill.
    pub highlight_ratio: f32,
    /// Whether all primary typography elements satisfy WCAG AAA (>= 7.0:1).
    pub meets_aaa: bool,
    /// Whether all primary typography elements satisfy WCAG AA (>= 4.5:1).
    pub meets_aa: bool,
}

/// Unique identifier for a registered system theme change hook (`CAP-004b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThemeHookId(pub usize);

impl fmt::Display for ThemeHookId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ThemeHookId({})", self.0)
    }
}

/// Dynamic closure signature for system theme change notification hooks.
pub type ThemeChangeHook = Box<dyn FnMut(&ThemeChangeEvent) + Send + Sync + 'static>;

/// Registry and dispatcher for system theme change notification hooks (`CAP-004b`).
#[derive(Default)]
pub struct ThemeHookRegistry {
    hooks: Vec<(ThemeHookId, ThemeChangeHook)>,
    next_id: usize,
}

impl ThemeHookRegistry {
    /// Creates a new empty hook registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a theme change hook and returns its assigned [`ThemeHookId`].
    pub fn register<F>(&mut self, hook: F) -> ThemeHookId
    where
        F: FnMut(&ThemeChangeEvent) + Send + Sync + 'static,
    {
        self.register_boxed(Box::new(hook))
    }

    /// Registers a boxed theme change hook and returns its assigned [`ThemeHookId`].
    pub fn register_boxed(&mut self, hook: ThemeChangeHook) -> ThemeHookId {
        let id = ThemeHookId(self.next_id);
        self.next_id += 1;
        self.hooks.push((id, hook));
        id
    }

    /// Unregisters a hook by ID. Returns true if the hook was found and removed.
    pub fn unregister(&mut self, id: ThemeHookId) -> bool {
        if let Some(pos) = self.hooks.iter().position(|(h_id, _)| *h_id == id) {
            let _ = self.hooks.remove(pos);
            true
        } else {
            false
        }
    }

    /// Dispatches a theme change event to all registered hooks.
    pub fn dispatch(&mut self, event: &ThemeChangeEvent) {
        for (_, hook) in &mut self.hooks {
            hook(event);
        }
    }

    /// Returns the number of registered hooks.
    pub fn len(&self) -> usize {
        self.hooks.len()
    }

    /// Returns true if no hooks are registered.
    pub fn is_empty(&self) -> bool {
        self.hooks.is_empty()
    }

    /// Removes all registered hooks.
    pub fn clear(&mut self) {
        self.hooks.clear();
    }
}

impl fmt::Debug for ThemeHookRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThemeHookRegistry")
            .field("hook_count", &self.hooks.len())
            .field("next_id", &self.next_id)
            .finish()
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

    /// Sets high contrast preset details.
    pub fn with_preset(mut self, preset: HighContrastPreset) -> Self {
        self.theme = SystemTheme::HighContrast;
        self.high_contrast_mode = Some(preset.to_mode());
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

    /// Returns the high contrast preset if this event represents a standard preset.
    pub fn preset(&self) -> Option<HighContrastPreset> {
        self.high_contrast_mode.and_then(|m| m.to_preset())
    }

    /// Resolves the corresponding high contrast palette if in high-contrast mode.
    pub fn palette(&self) -> Option<HighContrastPalette> {
        self.high_contrast_mode.map(HighContrastPalette::for_mode)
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

    /// Returns the active high-contrast preset if active and standard.
    fn high_contrast_preset(&self) -> Option<HighContrastPreset> {
        self.high_contrast_mode().and_then(|m| m.to_preset())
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

    /// Hook invoked before transitioning to a new system theme.
    /// Returning `false` vetoes the transition.
    fn before_theme_change(&mut self, _event: &ThemeChangeEvent) -> bool {
        true
    }

    /// Hook invoked when high contrast mode transitions.
    fn on_high_contrast_change(&mut self, _mode: Option<HighContrastMode>) {}

    /// Registers a theme change callback hook.
    fn register_hook(
        &mut self,
        _hook: Box<dyn FnMut(&ThemeChangeEvent) + Send + Sync>,
    ) -> Option<ThemeHookId> {
        None
    }

    /// Unregisters a previously registered theme change hook by ID.
    fn unregister_hook(&mut self, _id: ThemeHookId) -> bool {
        false
    }
}

/// Deterministic mock reference implementation of [`ThemeListener`] for testing and CI.
pub struct MockThemeListener {
    current_theme: SystemTheme,
    high_contrast_mode: Option<HighContrastMode>,
    event_queue: VecDeque<ThemeChangeEvent>,
    history: Vec<ThemeChangeEvent>,
    deduplication: bool,
    hooks: ThemeHookRegistry,
}

impl Default for MockThemeListener {
    fn default() -> Self {
        Self::new(SystemTheme::Light)
    }
}

impl Clone for MockThemeListener {
    fn clone(&self) -> Self {
        Self {
            current_theme: self.current_theme,
            high_contrast_mode: self.high_contrast_mode,
            event_queue: self.event_queue.clone(),
            history: self.history.clone(),
            deduplication: self.deduplication,
            hooks: ThemeHookRegistry::new(),
        }
    }
}

impl PartialEq for MockThemeListener {
    fn eq(&self, other: &Self) -> bool {
        self.current_theme == other.current_theme
            && self.high_contrast_mode == other.high_contrast_mode
            && self.event_queue == other.event_queue
            && self.history == other.history
            && self.deduplication == other.deduplication
    }
}

impl Eq for MockThemeListener {}

impl fmt::Debug for MockThemeListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockThemeListener")
            .field("current_theme", &self.current_theme)
            .field("high_contrast_mode", &self.high_contrast_mode)
            .field("event_queue", &self.event_queue)
            .field("history", &self.history)
            .field("deduplication", &self.deduplication)
            .field("hook_count", &self.hooks.len())
            .finish()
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
            hooks: ThemeHookRegistry::new(),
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

    /// Convenience constructor for a high contrast preset.
    pub fn high_contrast_preset(preset: HighContrastPreset) -> Self {
        Self::high_contrast(preset.to_mode())
    }

    /// Convenience constructor for BlackOnWhite preset.
    pub fn black_on_white() -> Self {
        Self::high_contrast_preset(HighContrastPreset::BlackOnWhite)
    }

    /// Convenience constructor for WhiteOnBlack preset.
    pub fn white_on_black() -> Self {
        Self::high_contrast_preset(HighContrastPreset::WhiteOnBlack)
    }

    /// Convenience constructor for Desert preset.
    pub fn desert() -> Self {
        Self::high_contrast_preset(HighContrastPreset::Desert)
    }

    /// Convenience constructor for NightSky preset.
    pub fn night_sky() -> Self {
        Self::high_contrast_preset(HighContrastPreset::NightSky)
    }

    /// Registers a theme change hook on this mock listener.
    pub fn register_hook<F>(&mut self, hook: F) -> ThemeHookId
    where
        F: FnMut(&ThemeChangeEvent) + Send + Sync + 'static,
    {
        self.hooks.register(hook)
    }

    /// Unregisters a theme change hook by ID.
    pub fn unregister_hook(&mut self, id: ThemeHookId) -> bool {
        self.hooks.unregister(id)
    }

    /// Returns the number of registered theme change hooks.
    pub fn hook_count(&self) -> usize {
        self.hooks.len()
    }

    /// Removes all registered theme change hooks.
    pub fn clear_hooks(&mut self) {
        self.hooks.clear();
    }

    /// Returns the active high-contrast preset if in high-contrast mode with a known preset.
    pub fn preset(&self) -> Option<HighContrastPreset> {
        self.high_contrast_mode.and_then(|m| m.to_preset())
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
        let hc = if theme == SystemTheme::HighContrast {
            self.high_contrast_mode.or(Some(HighContrastMode::Custom))
        } else {
            None
        };

        let event = ThemeChangeEvent {
            theme,
            previous_theme: Some(prev),
            high_contrast_mode: hc,
        };

        if !self.before_theme_change(&event) {
            return false;
        }

        self.current_theme = theme;
        self.high_contrast_mode = hc;
        self.event_queue.push_back(event);
        self.history.push(event);
        self.hooks.dispatch(&event);
        self.on_high_contrast_change(self.high_contrast_mode);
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
        let event = ThemeChangeEvent {
            theme: SystemTheme::HighContrast,
            previous_theme: Some(prev),
            high_contrast_mode: Some(mode),
        };

        if !self.before_theme_change(&event) {
            return false;
        }

        self.current_theme = SystemTheme::HighContrast;
        self.high_contrast_mode = Some(mode);

        self.event_queue.push_back(event);
        self.history.push(event);
        self.hooks.dispatch(&event);
        self.on_high_contrast_change(Some(mode));
        true
    }

    /// Sets high contrast mode using a standard preset.
    pub fn set_preset(&mut self, preset: HighContrastPreset) -> bool {
        self.set_high_contrast(preset.to_mode())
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
        self.hooks.dispatch(&event);
    }

    fn register_hook(
        &mut self,
        hook: Box<dyn FnMut(&ThemeChangeEvent) + Send + Sync>,
    ) -> Option<ThemeHookId> {
        Some(self.hooks.register_boxed(hook))
    }

    fn unregister_hook(&mut self, id: ThemeHookId) -> bool {
        self.hooks.unregister(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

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
        let desert = HighContrastMode::Desert;
        let night_sky = HighContrastMode::NightSky;
        let hc1 = HighContrastMode::HighContrast1;
        let hc2 = HighContrastMode::HighContrast2;
        let custom = HighContrastMode::Custom;

        assert!(wob.is_dark());
        assert!(!wob.is_light());
        assert_eq!(wob.as_str(), "white_on_black");

        assert!(!bow.is_dark());
        assert!(bow.is_light());
        assert_eq!(bow.as_str(), "black_on_white");

        assert!(!desert.is_dark());
        assert!(desert.is_light());
        assert_eq!(desert.as_str(), "desert");

        assert!(night_sky.is_dark());
        assert!(!night_sky.is_light());
        assert_eq!(night_sky.as_str(), "night_sky");

        assert!(hc1.is_dark());
        assert_eq!(hc1.as_str(), "high_contrast_1");

        assert!(hc2.is_dark());
        assert_eq!(hc2.as_str(), "high_contrast_2");

        assert!(custom.is_dark());
        assert_eq!(custom.as_str(), "custom");
    }

    #[test]
    fn high_contrast_presets_enumeration_and_predicates() {
        assert_eq!(HighContrastPreset::ALL.len(), 4);
        assert_eq!(HighContrastPreset::BlackOnWhite.as_str(), "black_on_white");
        assert_eq!(HighContrastPreset::WhiteOnBlack.as_str(), "white_on_black");
        assert_eq!(HighContrastPreset::Desert.as_str(), "desert");
        assert_eq!(HighContrastPreset::NightSky.as_str(), "night_sky");

        assert!(HighContrastPreset::BlackOnWhite.is_light());
        assert!(!HighContrastPreset::BlackOnWhite.is_dark());
        assert!(HighContrastPreset::Desert.is_light());
        assert!(!HighContrastPreset::Desert.is_dark());

        assert!(HighContrastPreset::WhiteOnBlack.is_dark());
        assert!(!HighContrastPreset::WhiteOnBlack.is_light());
        assert!(HighContrastPreset::NightSky.is_dark());
        assert!(!HighContrastPreset::NightSky.is_light());

        for preset in HighContrastPreset::ALL {
            let mode = preset.to_mode();
            assert_eq!(mode.to_preset(), Some(preset));
            assert_eq!(HighContrastPreset::try_from(mode), Ok(preset));
            assert_eq!(format!("{}", preset), preset.as_str());
        }

        assert_eq!(HighContrastMode::HighContrast1.to_preset(), None);
        assert_eq!(HighContrastMode::Custom.to_preset(), None);
    }

    #[test]
    fn high_contrast_palette_presets_wcag_aaa_guarantee() {
        for preset in HighContrastPreset::ALL {
            let palette = HighContrastPalette::for_preset(preset);
            assert_eq!(palette.preset(), Some(preset));

            let report = palette.contrast_report();
            assert!(
                report.meets_aaa,
                "Preset {:?} failed WCAG AAA: text={:.2}, btn={:.2}, hl={:.2}",
                preset, report.text_ratio, report.button_ratio, report.highlight_ratio
            );
            assert!(report.meets_aa);

            assert!(
                report.text_ratio >= 7.0,
                "Preset {:?} text ratio {} < 7.0",
                preset,
                report.text_ratio
            );
            assert!(
                report.button_ratio >= 7.0,
                "Preset {:?} button ratio {} < 7.0",
                preset,
                report.button_ratio
            );
            assert!(
                report.highlight_ratio >= 7.0,
                "Preset {:?} highlight ratio {} < 7.0",
                preset,
                report.highlight_ratio
            );

            assert!(palette.meets_wcag_aaa());
            assert!(palette.all_meet_wcag_aaa());
            assert!(palette.meets_wcag_aa());
        }
    }

    #[test]
    fn high_contrast_palette_named_constructors() {
        let bow = HighContrastPalette::black_on_white();
        assert_eq!(bow.preset(), Some(HighContrastPreset::BlackOnWhite));
        assert!(bow.text_contrast_ratio() >= 7.0);

        let wob = HighContrastPalette::white_on_black();
        assert_eq!(wob.preset(), Some(HighContrastPreset::WhiteOnBlack));
        assert!(wob.text_contrast_ratio() >= 7.0);

        let desert = HighContrastPalette::desert();
        assert_eq!(desert.preset(), Some(HighContrastPreset::Desert));
        assert!(desert.text_contrast_ratio() >= 7.0);

        let night_sky = HighContrastPalette::night_sky();
        assert_eq!(night_sky.preset(), Some(HighContrastPreset::NightSky));
        assert!(night_sky.text_contrast_ratio() >= 7.0);

        assert_eq!(HighContrastPalette::default(), wob);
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
        assert_eq!(event.preset(), None);
        assert_eq!(event.palette(), None);

        let hc_event = ThemeChangeEvent::new(SystemTheme::Light)
            .with_high_contrast(HighContrastMode::WhiteOnBlack);

        assert_eq!(hc_event.theme(), SystemTheme::HighContrast);
        assert_eq!(hc_event.high_contrast_mode(), Some(HighContrastMode::WhiteOnBlack));
        assert_eq!(hc_event.preset(), Some(HighContrastPreset::WhiteOnBlack));
        assert!(hc_event.palette().is_some());
        assert!(hc_event.is_high_contrast());
        assert!(hc_event.is_dark());
        assert!(!hc_event.is_light());
        assert_eq!(format!("{}", hc_event), "ThemeChanged(HighContrast: white_on_black)");

        let preset_event = ThemeChangeEvent::new(SystemTheme::Light)
            .with_preset(HighContrastPreset::Desert);
        assert_eq!(preset_event.preset(), Some(HighContrastPreset::Desert));
        assert!(preset_event.is_light());
        assert!(!preset_event.is_dark());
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
    fn mock_theme_listener_preset_constructors_and_transitions() {
        let desert_listener = MockThemeListener::desert();
        assert_eq!(desert_listener.current_theme(), SystemTheme::HighContrast);
        assert_eq!(desert_listener.preset(), Some(HighContrastPreset::Desert));
        assert_eq!(desert_listener.high_contrast_mode(), Some(HighContrastMode::Desert));

        let night_sky_listener = MockThemeListener::night_sky();
        assert_eq!(night_sky_listener.preset(), Some(HighContrastPreset::NightSky));

        let bow_listener = MockThemeListener::black_on_white();
        assert_eq!(bow_listener.preset(), Some(HighContrastPreset::BlackOnWhite));

        let wob_listener = MockThemeListener::white_on_black();
        assert_eq!(wob_listener.preset(), Some(HighContrastPreset::WhiteOnBlack));

        let mut listener = MockThemeListener::light();
        assert!(listener.set_preset(HighContrastPreset::Desert));
        assert_eq!(listener.preset(), Some(HighContrastPreset::Desert));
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
            HighContrastMode::Desert,
            HighContrastMode::NightSky,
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
            assert!(palette.meets_wcag_aaa());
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
    fn theme_hook_registry_register_dispatch_unregister() {
        let mut registry = ThemeHookRegistry::new();
        assert_eq!(registry.len(), 0);
        assert!(registry.is_empty());

        let count1 = Arc::new(AtomicUsize::new(0));
        let c1 = count1.clone();
        let id1 = registry.register(move |_ev| {
            c1.fetch_add(1, Ordering::SeqCst);
        });

        let count2 = Arc::new(AtomicUsize::new(0));
        let c2 = count2.clone();
        let id2 = registry.register(move |_ev| {
            c2.fetch_add(2, Ordering::SeqCst);
        });

        assert_eq!(registry.len(), 2);
        assert!(!registry.is_empty());

        let event = ThemeChangeEvent::new(SystemTheme::Dark);
        registry.dispatch(&event);

        assert_eq!(count1.load(Ordering::SeqCst), 1);
        assert_eq!(count2.load(Ordering::SeqCst), 2);

        // Unregister id1
        assert!(registry.unregister(id1));
        assert!(!registry.unregister(id1));
        assert_eq!(registry.len(), 1);

        registry.dispatch(&event);
        assert_eq!(count1.load(Ordering::SeqCst), 1); // unchanged
        assert_eq!(count2.load(Ordering::SeqCst), 4); // incremented by 2

        // Unregister id2
        assert!(registry.unregister(id2));
        assert_eq!(registry.len(), 0);
        assert!(registry.is_empty());

        registry.clear();
        assert_eq!(registry.len(), 0);
        assert!(registry.is_empty());
    }

    #[test]
    fn mock_theme_listener_theme_change_hooks() {
        let mut listener = MockThemeListener::light();
        let hook_invocations = Arc::new(AtomicUsize::new(0));
        let last_theme = Arc::new(std::sync::Mutex::new(None));

        let hi = hook_invocations.clone();
        let lt = last_theme.clone();
        let hook_id = listener.register_hook(move |ev| {
            hi.fetch_add(1, Ordering::SeqCst);
            let mut guard = lt.lock().unwrap();
            *guard = Some(ev.theme);
        });

        assert_eq!(listener.hook_count(), 1);

        // Transition 1: Light -> Dark
        listener.set_theme(SystemTheme::Dark);
        assert_eq!(hook_invocations.load(Ordering::SeqCst), 1);
        assert_eq!(*last_theme.lock().unwrap(), Some(SystemTheme::Dark));

        // Transition 2 (deduplicated): Dark -> Dark should NOT fire hook
        listener.set_theme(SystemTheme::Dark);
        assert_eq!(hook_invocations.load(Ordering::SeqCst), 1);

        // Transition 3: High Contrast Preset Desert
        listener.set_preset(HighContrastPreset::Desert);
        assert_eq!(hook_invocations.load(Ordering::SeqCst), 2);
        assert_eq!(*last_theme.lock().unwrap(), Some(SystemTheme::HighContrast));

        // Unregister hook
        assert!(listener.unregister_hook(hook_id));
        assert_eq!(listener.hook_count(), 0);

        listener.set_theme(SystemTheme::Light);
        assert_eq!(hook_invocations.load(Ordering::SeqCst), 2); // unchanged
    }

    #[test]
    fn mock_theme_listener_trait_dispatch() {
        let mut mock = MockThemeListener::dark();
        let trait_obj: &mut dyn ThemeListener = &mut mock;

        assert_eq!(trait_obj.current_theme(), SystemTheme::Dark);
        assert!(!trait_obj.is_high_contrast());
        assert_eq!(trait_obj.high_contrast_mode(), None);
        assert_eq!(trait_obj.high_contrast_preset(), None);
        assert_eq!(trait_obj.poll_event(), None);

        let hook_called = Arc::new(AtomicUsize::new(0));
        let hc = hook_called.clone();
        let hook_id = trait_obj.register_hook(Box::new(move |_ev| {
            hc.fetch_add(1, Ordering::SeqCst);
        }));
        assert!(hook_id.is_some());

        let ev = ThemeChangeEvent::new(SystemTheme::Light);
        trait_obj.on_theme_change(ev);
        assert_eq!(hook_called.load(Ordering::SeqCst), 1);

        assert!(trait_obj.unregister_hook(hook_id.unwrap()));
    }

    #[test]
    fn color_helpers_and_hex() {
        let c = Color::hex(0xFFFAEE);
        assert_eq!(c.r, 0xFF);
        assert_eq!(c.g, 0xFA);
        assert_eq!(c.b, 0xEE);
        assert_eq!(c.to_hex(), 0xFFFAEE);
        assert_eq!(format!("{}", c), "#FFFAEE");

        let tuple: (u8, u8, u8) = c.into();
        assert_eq!(tuple, (0xFF, 0xFA, 0xEE));
        assert_eq!(Color::from((0xFF, 0xFA, 0xEE)), c);
        assert_eq!(Color::WHITE, Color::rgb(255, 255, 255));
        assert_eq!(Color::BLACK, Color::rgb(0, 0, 0));
    }
}
