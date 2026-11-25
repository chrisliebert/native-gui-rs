//! Backend-agnostic raster paint engine for the paint application (PA-100).
//!
//! Pure Rust: no GUI or backend types. The native shell (`gui_paint`, PA-101)
//! displays [`Rgba8Image`] through a Canvas image resource and feeds pointer
//! input into the stroke API; `mock_paint` drives the same engine headlessly.
//!
//! Design: `docs/prds/prd-paint-app.md` (GH-050…GH-060).
#![allow(dead_code)] // PA-101 (gui_paint) consumes the remaining accessors.

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder};

/// Widest or tallest image the engine accepts.
pub const MAX_DIMENSION: u32 = 16_384;
/// Largest total pixel count the engine accepts (100 MP).
pub const MAX_PIXELS: u64 = 100_000_000;
/// Largest brush diameter.
pub const MAX_BRUSH_SIZE: u32 = 32;
/// Default undo/redo memory budget.
pub const DEFAULT_HISTORY_BYTES: usize = 64 * 1024 * 1024;

/// A single RGBA pixel value.
pub type Rgba = [u8; 4];
/// Color representation matching RGBA pixel channels (PA-103).
pub type Color = Rgba;

/// Opaque white, the default canvas fill.
pub const WHITE: Rgba = [255, 255, 255, 255];
/// Fully transparent (used by the eraser).
pub const TRANSPARENT: Rgba = [0, 0, 0, 0];

/// Errors produced by the paint engine. User-controlled input never panics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaintError {
    /// File system failure.
    Io(String),
    /// Decoding failure (unsupported or malformed image data).
    Decode(String),
    /// Encoding or write failure while saving.
    Encode(String),
    /// Zero width or height.
    InvalidDimensions { width: u32, height: u32 },
    /// Dimensions beyond the engine safety limits.
    TooLarge { width: u32, height: u32 },
    /// Raw buffer length does not match the dimensions.
    BufferSize { expected: usize, actual: usize },
    /// No selection active for operations requiring a selection (e.g. crop).
    NoSelection,
    /// No text insertion session active.
    NoTextInsertion,
}

impl std::fmt::Display for PaintError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PaintError::Io(message) => write!(formatter, "io error: {message}"),
            PaintError::Decode(message) => write!(formatter, "decode error: {message}"),
            PaintError::Encode(message) => write!(formatter, "encode error: {message}"),
            PaintError::InvalidDimensions { width, height } => {
                write!(formatter, "invalid canvas size {width}x{height}")
            }
            PaintError::TooLarge { width, height } => write!(
                formatter,
                "image {width}x{height} exceeds the {MAX_DIMENSION} px / {MAX_PIXELS} pixel limit"
            ),
            PaintError::BufferSize { expected, actual } => write!(
                formatter,
                "pixel buffer has {actual} bytes but {expected} were expected"
            ),
            PaintError::NoSelection => write!(formatter, "no selection active"),
            PaintError::NoTextInsertion => write!(formatter, "no text insertion active"),
        }
    }
}

impl std::error::Error for PaintError {}

/// Row-major RGBA8 pixel buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba8Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Rgba8Image {
    /// Creates a canvas filled with a single color.
    pub fn new_filled(width: u32, height: u32, fill: Rgba) -> Result<Self, PaintError> {
        validate_dimensions(width, height)?;
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..(width as usize * height as usize) {
            pixels.extend_from_slice(&fill);
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Wraps an existing RGBA8 buffer.
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, PaintError> {
        validate_dimensions(width, height)?;
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(PaintError::BufferSize {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Image width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Image height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Raw RGBA8 bytes (row-major).
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Reads a pixel, returning `None` when out of bounds.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        self.index_of(x, y).map(|index| self.pixel_at(index))
    }

    /// Writes a pixel when in bounds; returns whether the value changed.
    pub fn set_pixel(&mut self, x: i32, y: i32, rgba: Rgba) -> bool {
        match self.index_of(x, y) {
            Some(index) => self.set_pixel_at(index, rgba),
            None => false,
        }
    }

    /// Decodes a file after pre-checking its dimensions against the safety
    /// limits, so decode bombs are rejected before a large allocation.
    pub fn open(path: &Path) -> Result<Self, PaintError> {
        let (width, height) =
            image::image_dimensions(path).map_err(|error| PaintError::Decode(error.to_string()))?;
        validate_dimensions(width, height)?;
        let decoded = image::open(path).map_err(|error| PaintError::Decode(error.to_string()))?;
        Self::from_dynamic(decoded)
    }

    /// Decodes encoded image bytes (PNG/JPEG/GIF/BMP/WebP).
    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, PaintError> {
        let decoded = image::load_from_memory(bytes)
            .map_err(|error| PaintError::Decode(error.to_string()))?;
        Self::from_dynamic(decoded)
    }

    /// Writes the image as PNG (alpha preserved).
    ///
    /// The encode goes through a sibling `.tmp` file that is renamed over
    /// `path` once complete, so a failure or panic mid-encode can never
    /// corrupt an existing file (PERSIST-002, B-516).
    pub fn save_png(&self, path: &Path) -> Result<(), PaintError> {
        write_encoded(path, |file| {
            PngEncoder::new(file)
                .write_image(
                    &self.pixels,
                    self.width,
                    self.height,
                    ExtendedColorType::Rgba8,
                )
                .map_err(|error| PaintError::Encode(error.to_string()))
        })
    }

    /// Writes the image as JPEG, compositing transparent pixels onto white
    /// because JPEG has no alpha channel. The write is atomic: the encode
    /// targets a sibling `.tmp` file renamed over `path` once complete
    /// (PERSIST-002, B-516).
    pub fn save_jpeg(&self, path: &Path, quality: u8) -> Result<(), PaintError> {
        let mut rgb = Vec::with_capacity(self.width as usize * self.height as usize * 3);
        for pixel in self.pixels.as_chunks::<4>().0 {
            let alpha = u32::from(pixel[3]);
            for channel in &pixel[..3] {
                let blended = (u32::from(*channel) * alpha + 255 * (255 - alpha)) / 255;
                rgb.push(blended as u8);
            }
        }
        write_encoded(path, |file| {
            JpegEncoder::new_with_quality(file, quality.clamp(1, 100))
                .encode(&rgb, self.width, self.height, ExtendedColorType::Rgb8)
                .map_err(|error| PaintError::Encode(error.to_string()))
        })
    }

    fn from_dynamic(decoded: DynamicImage) -> Result<Self, PaintError> {
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        validate_dimensions(width, height)?;
        Self::from_pixels(width, height, rgba.into_raw())
    }

    fn index_of(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        Some(y as usize * self.width as usize + x as usize)
    }

    fn pixel_at(&self, index: usize) -> Rgba {
        let offset = index * 4;
        [
            self.pixels[offset],
            self.pixels[offset + 1],
            self.pixels[offset + 2],
            self.pixels[offset + 3],
        ]
    }

    fn set_pixel_at(&mut self, index: usize, rgba: Rgba) -> bool {
        let offset = index * 4;
        if self.pixels[offset..offset + 4] == rgba {
            return false;
        }
        self.pixels[offset..offset + 4].copy_from_slice(&rgba);
        true
    }

    /// Replaces the pixel buffer and dimensions of this image (used by canvas crop/resize undo/redo).
    pub fn replace_with(
        &mut self,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Result<(), PaintError> {
        validate_dimensions(width, height)?;
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(PaintError::BufferSize {
                expected,
                actual: pixels.len(),
            });
        }
        self.width = width;
        self.height = height;
        self.pixels = pixels;
        Ok(())
    }

    /// Extracts a sub-rectangle of this image, clamped to canvas bounds.
    pub fn sub_image(&self, rect: SelectionRect) -> Result<Self, PaintError> {
        let Some(clamped) = rect.clamp_to(self.width, self.height) else {
            return Err(PaintError::InvalidDimensions {
                width: 0,
                height: 0,
            });
        };
        validate_dimensions(clamped.width, clamped.height)?;
        let mut pixels = Vec::with_capacity((clamped.width * clamped.height * 4) as usize);
        let stride = self.width as usize;
        for row in 0..clamped.height as usize {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + clamped.width as usize * 4;
            pixels.extend_from_slice(&self.pixels[start..end]);
        }
        Self::from_pixels(clamped.width, clamped.height, pixels)
    }

    /// Blits a raw RGBA8 rectangle onto this image at `(dest_x, dest_y)`.
    pub fn blit_pixels(
        &mut self,
        src_pixels: &[u8],
        src_w: u32,
        src_h: u32,
        dest_x: i32,
        dest_y: i32,
    ) {
        let src_width = src_w as i32;
        let src_height = src_h as i32;
        let dst_width = self.width as i32;
        let dst_height = self.height as i32;

        let start_x = dest_x.max(0);
        let start_y = dest_y.max(0);
        let end_x = (dest_x + src_width).min(dst_width);
        let end_y = (dest_y + src_height).min(dst_height);

        if start_x >= end_x || start_y >= end_y {
            return;
        }

        for y in start_y..end_y {
            let src_row = (y - dest_y) as usize;
            let dst_row = y as usize;
            let src_col = (start_x - dest_x) as usize;
            let copy_width = (end_x - start_x) as usize;

            let src_start = (src_row * src_w as usize + src_col) * 4;
            let src_end = src_start + copy_width * 4;

            let dst_start = (dst_row * self.width as usize + start_x as usize) * 4;
            let dst_end = dst_start + copy_width * 4;

            self.pixels[dst_start..dst_end].copy_from_slice(&src_pixels[src_start..src_end]);
        }
    }

    /// Alpha-blends a source RGBA8 buffer of size `src_w x src_h` at destination `(dest_x, dest_y)`.
    /// Fully transparent source pixels are skipped; opaque pixels overwrite; partial alpha is blended over destination.
    pub fn blend_pixels(
        &mut self,
        src_pixels: &[u8],
        src_w: u32,
        src_h: u32,
        dest_x: i32,
        dest_y: i32,
    ) {
        let src_width = src_w as i32;
        let src_height = src_h as i32;
        let dst_width = self.width as i32;
        let dst_height = self.height as i32;

        let start_x = dest_x.max(0);
        let start_y = dest_y.max(0);
        let end_x = (dest_x + src_width).min(dst_width);
        let end_y = (dest_y + src_height).min(dst_height);

        if start_x >= end_x || start_y >= end_y {
            return;
        }

        for y in start_y..end_y {
            let src_row = (y - dest_y) as usize;
            let dst_row = y as usize;
            for x in start_x..end_x {
                let src_col = (x - dest_x) as usize;
                let src_idx = (src_row * src_w as usize + src_col) * 4;
                let dst_idx = (dst_row * self.width as usize + x as usize) * 4;

                let sa = u32::from(src_pixels[src_idx + 3]);
                if sa == 0 {
                    continue;
                } else if sa == 255 {
                    self.pixels[dst_idx..dst_idx + 4]
                        .copy_from_slice(&src_pixels[src_idx..src_idx + 4]);
                } else {
                    let inv_a = 255 - sa;
                    let da = u32::from(self.pixels[dst_idx + 3]);
                    let alpha_numerator = sa * 255 + da * inv_a;
                    for c in 0..3 {
                        let sc = u32::from(src_pixels[src_idx + c]);
                        let dc = u32::from(self.pixels[dst_idx + c]);
                        self.pixels[dst_idx + c] =
                            ((sc * sa * 255 + dc * da * inv_a) / alpha_numerator) as u8;
                    }
                    self.pixels[dst_idx + 3] = (alpha_numerator / 255) as u8;
                }
            }
        }
    }
}

/// Rectangle of pixels that changed, used for canvas damage invalidation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Rectangular selection area on the canvas (PA-103).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectionRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl SelectionRect {
    /// Creates a selection rectangle with explicit origin and dimensions.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a selection rectangle normalized from two coordinate points
    /// (inclusive of endpoints).
    pub fn from_points(p1: (i32, i32), p2: (i32, i32)) -> Self {
        let left = p1.0.min(p2.0);
        let top = p1.1.min(p2.1);
        let right = p1.0.max(p2.0);
        let bottom = p1.1.max(p2.1);
        Self {
            x: left,
            y: top,
            width: (right - left + 1) as u32,
            height: (bottom - top + 1) as u32,
        }
    }

    /// Rightmost x coordinate (inclusive).
    pub fn right(&self) -> i32 {
        self.x + self.width.saturating_sub(1) as i32
    }

    /// Bottommost y coordinate (inclusive).
    pub fn bottom(&self) -> i32 {
        self.y + self.height.saturating_sub(1) as i32
    }

    /// Area in pixels.
    pub fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// Whether width or height is zero.
    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Returns true if the coordinate is within the selection rectangle.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        if self.is_empty() {
            return false;
        }
        x >= self.x
            && x < self.x + self.width as i32
            && y >= self.y
            && y < self.y + self.height as i32
    }

    /// Clamps the selection rectangle to the canvas boundaries `0..canvas_width` and `0..canvas_height`.
    /// Returns `None` if the intersection has zero area.
    pub fn clamp_to(&self, canvas_width: u32, canvas_height: u32) -> Option<SelectionRect> {
        if self.is_empty() || canvas_width == 0 || canvas_height == 0 {
            return None;
        }
        let left = self.x.max(0);
        let top = self.y.max(0);
        let right = (self.x + self.width as i32).min(canvas_width as i32);
        let bottom = (self.y + self.height as i32).min(canvas_height as i32);

        if left < right && top < bottom {
            Some(SelectionRect {
                x: left,
                y: top,
                width: (right - left) as u32,
                height: (bottom - top) as u32,
            })
        } else {
            None
        }
    }

    /// Converts into a [`DirtyRect`] if the rectangle has non-zero size and non-negative origin.
    pub fn to_dirty_rect(self) -> Option<DirtyRect> {
        if self.is_empty() || self.x < 0 || self.y < 0 {
            None
        } else {
            Some(DirtyRect {
                x: self.x as u32,
                y: self.y as u32,
                width: self.width,
                height: self.height,
            })
        }
    }

    /// Shifts the rectangle origin by `(dx, dy)`.
    pub fn translate(&self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width,
            height: self.height,
        }
    }

    /// Computes the minimal bounding box enclosing both rectangles.
    pub fn union(&self, other: &SelectionRect) -> Self {
        if self.is_empty() {
            return *other;
        }
        if other.is_empty() {
            return *self;
        }
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self {
            x: left,
            y: top,
            width: (right - left + 1) as u32,
            height: (bottom - top + 1) as u32,
        }
    }
}

/// Marquee selection state machine (PA-103).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SelectionState {
    /// No selection active.
    #[default]
    None,
    /// Dragging a marquee to define a new selection rectangle.
    Defining {
        /// Drag origin where mouse-down occurred.
        origin: (i32, i32),
        /// Current mouse pointer coordinate.
        current: (i32, i32),
        /// Computed selection rectangle.
        rect: SelectionRect,
    },
    /// A selection rectangle is established on the canvas.
    Selected { rect: SelectionRect },
    /// A selection has been lifted from the canvas and is floating
    /// (can be translated or transformed before committing).
    Floating {
        /// Original location on the canvas before lifting.
        original_rect: SelectionRect,
        /// Current location of the floating layer.
        current_rect: SelectionRect,
        /// RGBA8 pixel contents of the floating selection.
        pixels: Vec<u8>,
    },
}

impl SelectionState {
    /// Helper to construct a `Defining` state from two points.
    pub fn defining(origin: (i32, i32), current: (i32, i32)) -> Self {
        Self::Defining {
            origin,
            current,
            rect: SelectionRect::from_points(origin, current),
        }
    }

    /// Helper to construct a `Selected` state.
    pub fn selected(rect: SelectionRect) -> Self {
        Self::Selected { rect }
    }

    /// Helper to construct a `Floating` state.
    pub fn floating(
        original_rect: SelectionRect,
        current_rect: SelectionRect,
        pixels: Vec<u8>,
    ) -> Self {
        Self::Floating {
            original_rect,
            current_rect,
            pixels,
        }
    }

    /// Returns the active selection rectangle if any.
    pub fn rect(&self) -> Option<SelectionRect> {
        match self {
            SelectionState::None => None,
            SelectionState::Defining { rect, .. } => Some(*rect),
            SelectionState::Selected { rect } => Some(*rect),
            SelectionState::Floating { current_rect, .. } => Some(*current_rect),
        }
    }

    /// Whether there is an active selection (defining, selected, or floating).
    pub fn is_active(&self) -> bool {
        !matches!(self, SelectionState::None)
    }

    /// Whether a selection is defined or floating.
    pub fn has_selection(&self) -> bool {
        matches!(
            self,
            SelectionState::Selected { .. } | SelectionState::Floating { .. }
        )
    }

    /// Whether the selection is in `Defining` state.
    pub fn is_defining(&self) -> bool {
        matches!(self, SelectionState::Defining { .. })
    }

    /// Whether the selection is in `Selected` state.
    pub fn is_selected(&self) -> bool {
        matches!(self, SelectionState::Selected { .. })
    }

    /// Whether the selection is in `Floating` state.
    pub fn is_floating(&self) -> bool {
        matches!(self, SelectionState::Floating { .. })
    }

    /// Returns borrowed floating pixel bytes if in `Floating` state.
    pub fn floating_pixels(&self) -> Option<&[u8]> {
        match self {
            SelectionState::Floating { pixels, .. } => Some(pixels.as_slice()),
            _ => None,
        }
    }
}

/// Typography attributes for floating text insertion (PA-103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextTypography {
    /// Font size in pixels / points (e.g. 12, 14, 16, 24, 32).
    pub font_size: u32,
    /// Font family name (e.g. "sans-serif", "monospace", "Arial").
    pub font_family: String,
    /// Whether bold weight is enabled.
    pub bold: bool,
    /// Whether italic slant is enabled.
    pub italic: bool,
    /// Foreground text color.
    pub color: Color,
}

impl Default for TextTypography {
    fn default() -> Self {
        Self {
            font_size: 16,
            font_family: "sans-serif".to_string(),
            bold: false,
            italic: false,
            color: [0, 0, 0, 255],
        }
    }
}

impl TextTypography {
    /// Creates a new typography configuration.
    pub fn new(
        font_size: u32,
        font_family: impl Into<String>,
        bold: bool,
        italic: bool,
        color: Color,
    ) -> Self {
        Self {
            font_size: font_size.max(4),
            font_family: font_family.into(),
            bold,
            italic,
            color,
        }
    }

    /// Sets font size.
    pub fn with_size(mut self, size: u32) -> Self {
        self.font_size = size.max(4);
        self
    }

    /// Sets font family.
    pub fn with_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = family.into();
        self
    }

    /// Sets bold weight flag.
    pub fn with_bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Sets italic slant flag.
    pub fn with_italic(mut self, italic: bool) -> Self {
        self.italic = italic;
        self
    }

    /// Sets foreground color.
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Checks if this typography requests a monospace font.
    pub fn is_monospace(&self) -> bool {
        let lower = self.font_family.to_lowercase();
        lower.contains("mono") || lower.contains("consol") || lower.contains("courier")
    }

    /// Line height in pixels for this typography.
    pub fn line_height(&self) -> u32 {
        (self.font_size as f32 * 1.25).ceil().max(6.0) as u32
    }

    /// Character advance width in pixels for a given character.
    pub fn char_advance(&self, c: char) -> u32 {
        let scale = (self.font_size as f32 / 8.0).max(0.5);
        if self.is_monospace() {
            let base = (8.0 * scale).round().max(2.0) as u32;
            if self.bold {
                base + (scale * 0.25).ceil().max(1.0) as u32
            } else {
                base
            }
        } else {
            let factor = match c {
                ' ' | '.' | ',' | ':' | ';' | '\'' | '`' | '!' | '|' | 'i' | 'l' | 'I' | '1' => {
                    0.45
                }
                'j' | 'r' | 't' | 'f' | '(' | ')' | '[' | ']' | '{' | '}' => 0.55,
                'm' | 'w' | 'M' | 'W' | '@' | '%' | '&' => 1.0,
                'A'..='Z' => 0.8,
                _ => 0.65,
            };
            let mut adv = (8.0 * factor * scale).round().max(2.0) as u32;
            if self.bold {
                adv += (scale * 0.25).ceil().max(1.0) as u32;
            }
            adv
        }
    }
}

/// Compact 8x8 bitmap font covering ASCII 32 (' ') through 126 ('~').
const FONT_8X8: [[u8; 8]; 95] = [
    // 32 ' '
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    // 33 '!'
    [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
    // 34 '"'
    [0x66, 0x66, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00],
    // 35 '#'
    [0x6C, 0x6C, 0xFE, 0x6C, 0xFE, 0x6C, 0x6C, 0x00],
    // 36 '$'
    [0x18, 0x7E, 0xD8, 0x7C, 0x1B, 0x7E, 0x18, 0x00],
    // 37 '%'
    [0x63, 0x66, 0x0C, 0x18, 0x30, 0x66, 0xC3, 0x00],
    // 38 '&'
    [0x38, 0x6C, 0x38, 0x76, 0xDC, 0xCC, 0x76, 0x00],
    // 39 '\''
    [0x18, 0x18, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00],
    // 40 '('
    [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
    // 41 ')'
    [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
    // 42 '*'
    [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00],
    // 43 '+'
    [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
    // 44 ','
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30],
    // 45 '-'
    [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
    // 46 '.'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
    // 47 '/'
    [0x03, 0x06, 0x0C, 0x18, 0x30, 0x60, 0xC0, 0x00],
    // 48 '0'
    [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00],
    // 49 '1'
    [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
    // 50 '2'
    [0x3C, 0x66, 0x06, 0x0C, 0x18, 0x30, 0x7E, 0x00],
    // 51 '3'
    [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00],
    // 52 '4'
    [0x0C, 0x1C, 0x3C, 0x6C, 0xFE, 0x0C, 0x0C, 0x00],
    // 53 '5'
    [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00],
    // 54 '6'
    [0x1C, 0x30, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00],
    // 55 '7'
    [0x7E, 0x66, 0x06, 0x0C, 0x18, 0x18, 0x18, 0x00],
    // 56 '8'
    [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00],
    // 57 '9'
    [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00],
    // 58 ':'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
    // 59 ';'
    [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x30, 0x00],
    // 60 '<'
    [0x06, 0x0C, 0x18, 0x30, 0x18, 0x0C, 0x06, 0x00],
    // 61 '='
    [0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
    // 62 '>'
    [0x60, 0x30, 0x18, 0x0C, 0x18, 0x30, 0x60, 0x00],
    // 63 '?'
    [0x3C, 0x66, 0x0C, 0x18, 0x18, 0x00, 0x18, 0x00],
    // 64 '@'
    [0x3C, 0x66, 0x6E, 0x6E, 0x60, 0x62, 0x3C, 0x00],
    // 65 'A'
    [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00],
    // 66 'B'
    [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
    // 67 'C'
    [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
    // 68 'D'
    [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
    // 69 'E'
    [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x7E, 0x00],
    // 70 'F'
    [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x60, 0x00],
    // 71 'G'
    [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3A, 0x00],
    // 72 'H'
    [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
    // 73 'I'
    [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
    // 74 'J'
    [0x06, 0x06, 0x06, 0x06, 0x06, 0x66, 0x3C, 0x00],
    // 75 'K'
    [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
    // 76 'L'
    [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
    // 77 'M'
    [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
    // 78 'N'
    [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
    // 79 'O'
    [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
    // 80 'P'
    [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
    // 81 'Q'
    [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
    // 82 'R'
    [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
    // 83 'S'
    [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
    // 84 'T'
    [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
    // 85 'U'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
    // 86 'V'
    [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
    // 87 'W'
    [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
    // 88 'X'
    [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
    // 89 'Y'
    [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
    // 90 'Z'
    [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
    // 91 '['
    [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00],
    // 92 '\\'
    [0xC0, 0x60, 0x30, 0x18, 0x0C, 0x06, 0x03, 0x00],
    // 93 ']'
    [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00],
    // 94 '^'
    [0x18, 0x3C, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00],
    // 95 '_'
    [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF],
    // 96 '`'
    [0x30, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00],
    // 97 'a'
    [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00],
    // 98 'b'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00],
    // 99 'c'
    [0x00, 0x00, 0x3C, 0x66, 0x60, 0x66, 0x3C, 0x00],
    // 100 'd'
    [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00],
    // 101 'e'
    [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00],
    // 102 'f'
    [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00],
    // 103 'g'
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C],
    // 104 'h'
    [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
    // 105 'i'
    [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00],
    // 106 'j'
    [0x06, 0x00, 0x0E, 0x06, 0x06, 0x66, 0x3C, 0x00],
    // 107 'k'
    [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00],
    // 108 'l'
    [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
    // 109 'm'
    [0x00, 0x00, 0x76, 0x7F, 0x6B, 0x6B, 0x6B, 0x00],
    // 110 'n'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
    // 111 'o'
    [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00],
    // 112 'p'
    [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60],
    // 113 'q'
    [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06],
    // 114 'r'
    [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00],
    // 115 's'
    [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00],
    // 116 't'
    [0x30, 0x30, 0x7C, 0x30, 0x30, 0x34, 0x18, 0x00],
    // 117 'u'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00],
    // 118 'v'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
    // 119 'w'
    [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
    // 120 'x'
    [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00],
    // 121 'y'
    [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C],
    // 122 'z'
    [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00],
    // 123 '{'
    [0x0E, 0x18, 0x18, 0x70, 0x18, 0x18, 0x0E, 0x00],
    // 124 '|'
    [0x18, 0x18, 0x18, 0x00, 0x18, 0x18, 0x18, 0x00],
    // 125 '}'
    [0x70, 0x18, 0x18, 0x0E, 0x18, 0x18, 0x70, 0x00],
    // 126 '~'
    [0x76, 0xDC, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
];

/// Returns the 8x8 bitmap for a character, or a fallback box for unsupported codes.
fn font_8x8_glyph(c: char) -> [u8; 8] {
    let index = (c as u32).wrapping_sub(32);
    if (index as usize) < FONT_8X8.len() {
        FONT_8X8[index as usize]
    } else {
        [0xFF, 0x81, 0x81, 0x81, 0x81, 0x81, 0x81, 0xFF]
    }
}

/// Measures the bounding box `(width, height)` in pixels for text rendered with `typography`.
pub fn measure_text_bounds(text: &str, typography: &TextTypography) -> (u32, u32) {
    let line_height = typography.line_height();
    let italic_overhang = if typography.italic {
        (line_height as f32 * 0.25).ceil() as u32
    } else {
        0
    };

    let mut max_width: u32 = 0;
    let mut line_count: u32 = 0;

    for line in text.split('\n') {
        let line_clean = line.strip_suffix('\r').unwrap_or(line);
        let mut line_w: u32 = 0;
        for c in line_clean.chars() {
            line_w += typography.char_advance(c);
        }
        line_w += italic_overhang;
        max_width = max_width.max(line_w);
        line_count += 1;
    }

    if line_count == 0 {
        line_count = 1;
    }

    // Minimum width of 4 px for caret visibility when text is empty
    let width = max_width.max(4);
    let height = line_count * line_height;
    (width, height)
}

/// Computes the pixel coordinates `(x, y, cursor_height)` of the cursor caret
/// relative to the top-left of the text insertion box.
pub fn cursor_pixel_position(
    text: &str,
    cursor: usize,
    typography: &TextTypography,
) -> (i32, i32, u32) {
    let line_height = typography.line_height();
    let clamped_cursor = cursor.min(text.len());

    let mut current_line: u32 = 0;
    let mut current_x: u32 = 0;
    let mut byte_idx: usize = 0;

    for c in text.chars() {
        if byte_idx >= clamped_cursor {
            break;
        }
        if c == '\n' {
            current_line += 1;
            current_x = 0;
        } else if c != '\r' {
            current_x += typography.char_advance(c);
        }
        byte_idx += c.len_utf8();
    }

    (
        current_x as i32,
        (current_line * line_height) as i32,
        line_height,
    )
}

/// Rasterizes multi-line text into a raw RGBA8 pixel buffer of size `width x height x 4`.
///
/// Glyph ink is rendered with `typography.color`; non-ink background pixels remain
/// fully transparent `[0, 0, 0, 0]`.
pub fn rasterize_text(text: &str, typography: &TextTypography) -> (u32, u32, Vec<u8>) {
    let (width, height) = measure_text_bounds(text, typography);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let line_height = typography.line_height();
    let scale = (typography.font_size as f32 / 8.0).max(0.5);
    let scale_pixels = scale.ceil().max(1.0) as u32;

    let mut line_idx: u32 = 0;
    for line in text.split('\n') {
        let line_clean = line.strip_suffix('\r').unwrap_or(line);
        let line_top = line_idx * line_height;
        let mut pen_x: u32 = 0;

        for c in line_clean.chars() {
            let glyph = font_8x8_glyph(c);
            let advance = typography.char_advance(c);

            for (gy, &row_bits) in glyph.iter().enumerate() {
                if row_bits == 0 {
                    continue;
                }
                for gx in 0..8 {
                    if (row_bits & (0x80 >> gx)) != 0 {
                        for sy in 0..scale_pixels {
                            let py = line_top + (gy as f32 * scale).round() as u32 + sy;
                            if py >= height {
                                continue;
                            }
                            let slant = if typography.italic {
                                (((line_height.saturating_sub(py.saturating_sub(line_top))) as f32)
                                    * 0.25)
                                    .round() as i32
                            } else {
                                0
                            };

                            for sx in 0..scale_pixels {
                                let base_px = pen_x as i32
                                    + (gx as f32 * scale).round() as i32
                                    + sx as i32
                                    + slant;
                                if base_px >= 0 && (base_px as u32) < width {
                                    let idx =
                                        ((py as usize * width as usize) + base_px as usize) * 4;
                                    pixels[idx..idx + 4].copy_from_slice(&typography.color);
                                }
                                if typography.bold {
                                    let bold_px = base_px + 1;
                                    if bold_px >= 0 && (bold_px as u32) < width {
                                        let idx =
                                            ((py as usize * width as usize) + bold_px as usize) * 4;
                                        pixels[idx..idx + 4].copy_from_slice(&typography.color);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            pen_x += advance;
        }
        line_idx += 1;
    }

    (width, height, pixels)
}

/// Floating text insertion layer state machine (PA-103).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInsertionState {
    /// No text insertion session is active.
    Inactive,
    /// An active floating text insertion session receiving keyboard input.
    Active {
        /// Top-left canvas coordinates `(origin_x, origin_y)`.
        origin: (i32, i32),
        /// UTF-8 text buffer currently being edited.
        buffer: String,
        /// Cursor byte index within `buffer` (always at a char boundary).
        cursor: usize,
        /// Typography styling attributes.
        typography: TextTypography,
        /// Measured bounding rectangle on the canvas enclosing the text.
        bounding_box: SelectionRect,
    },
    /// The text insertion was rasterized and committed to the canvas.
    Committed {
        /// Destination canvas rectangle where the text was blitted.
        rect: SelectionRect,
        /// The committed text string.
        text: String,
        /// Typography used during rasterization.
        typography: TextTypography,
    },
}

impl TextInsertionState {
    /// Helper to construct an `Active` text insertion state at `origin`.
    pub fn active(origin: (i32, i32), typography: TextTypography) -> Self {
        let (w, h) = measure_text_bounds("", &typography);
        let bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
        Self::Active {
            origin,
            buffer: String::new(),
            cursor: 0,
            typography,
            bounding_box,
        }
    }

    /// Whether text insertion is inactive.
    pub fn is_inactive(&self) -> bool {
        matches!(self, Self::Inactive)
    }

    /// Whether a text insertion session is currently active.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Active { .. })
    }

    /// Whether the text insertion is in the committed state.
    pub fn is_committed(&self) -> bool {
        matches!(self, Self::Committed { .. })
    }

    /// Current text buffer if active or committed.
    pub fn buffer(&self) -> Option<&str> {
        match self {
            Self::Active { buffer, .. } => Some(buffer.as_str()),
            Self::Committed { text, .. } => Some(text.as_str()),
            Self::Inactive => None,
        }
    }

    /// Cursor byte offset within the buffer if active.
    pub fn cursor(&self) -> Option<usize> {
        match self {
            Self::Active { cursor, .. } => Some(*cursor),
            _ => None,
        }
    }

    /// Canvas origin `(x, y)` if active.
    pub fn origin(&self) -> Option<(i32, i32)> {
        match self {
            Self::Active { origin, .. } => Some(*origin),
            _ => None,
        }
    }

    /// Active typography attributes if active or committed.
    pub fn typography(&self) -> Option<&TextTypography> {
        match self {
            Self::Active { typography, .. } => Some(typography),
            Self::Committed { typography, .. } => Some(typography),
            Self::Inactive => None,
        }
    }

    /// Bounding rectangle enclosing the text if active or committed.
    pub fn bounding_box(&self) -> Option<SelectionRect> {
        match self {
            Self::Active { bounding_box, .. } => Some(*bounding_box),
            Self::Committed { rect, .. } => Some(*rect),
            Self::Inactive => None,
        }
    }

    /// Computes the caret position on canvas coordinates `(caret_x, caret_y, caret_height)` if active.
    pub fn caret_position(&self) -> Option<(i32, i32, u32)> {
        match self {
            Self::Active {
                origin,
                buffer,
                cursor,
                typography,
                ..
            } => {
                let (rel_x, rel_y, h) = cursor_pixel_position(buffer, *cursor, typography);
                Some((origin.0 + rel_x, origin.1 + rel_y, h))
            }
            _ => None,
        }
    }
}

/// Drawing tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaintTool {
    Pencil,
    Eraser,
    Line,
    Rectangle,
    Ellipse,
    FloodFill,
    Eyedropper,
    Select,
    Text,
}

impl PaintTool {
    /// Human-readable tool name for toolbars and status lines.
    pub fn label(self) -> &'static str {
        match self {
            PaintTool::Pencil => "Pencil",
            PaintTool::Eraser => "Eraser",
            PaintTool::Line => "Line",
            PaintTool::Rectangle => "Rectangle",
            PaintTool::Ellipse => "Ellipse",
            PaintTool::FloodFill => "Fill",
            PaintTool::Eyedropper => "Picker",
            PaintTool::Select => "Select",
            PaintTool::Text => "Text",
        }
    }

    /// Unicode icon for toolbar buttons — a single glyph that renders
    /// distinctly in native toolkits without requiring an image asset.
    pub fn icon(self) -> &'static str {
        match self {
            PaintTool::Pencil => "\u{270F}",
            PaintTool::Eraser => "\u{232B}",
            PaintTool::Line => "\u{2571}",
            PaintTool::Rectangle => "\u{25AD}",
            PaintTool::Ellipse => "\u{25EF}",
            PaintTool::FloodFill => "\u{25BD}",
            PaintTool::Eyedropper => "\u{2697}",
            PaintTool::Select => "\u{2B1A}",
            PaintTool::Text => "\u{1D413}",
        }
    }

    /// Every tool, in toolbar order.
    pub fn all() -> [PaintTool; 9] {
        [
            PaintTool::Pencil,
            PaintTool::Eraser,
            PaintTool::Line,
            PaintTool::Rectangle,
            PaintTool::Ellipse,
            PaintTool::FloodFill,
            PaintTool::Eyedropper,
            PaintTool::Select,
            PaintTool::Text,
        ]
    }
}

/// Result of [`PaintDocument::begin_stroke`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeOutcome {
    /// A shape or freehand stroke is in progress.
    Started,
    /// The operation (flood fill) committed immediately.
    Committed,
    /// The eyedropper sampled a color.
    Picked(Rgba),
    /// A stroke is already in progress; the call was ignored.
    Busy,
    /// Nothing changed (for example, filling with the color already present).
    NoOp,
}

/// A stroke in progress, capturing original pixels on first touch so both
/// previews and undo patches are exact without full-canvas snapshots.
#[derive(Debug)]
struct Stroke {
    tool: PaintTool,
    start: (i32, i32),
    last: (i32, i32),
    before: HashMap<usize, Rgba>,
    preview: Vec<usize>,
    min: (i32, i32),
    max: (i32, i32),
    touched: bool,
}

impl Stroke {
    fn new(tool: PaintTool, start: (i32, i32)) -> Self {
        Self {
            tool,
            start,
            last: start,
            before: HashMap::new(),
            preview: Vec::new(),
            min: start,
            max: start,
            touched: false,
        }
    }

    fn note(&mut self, x: i32, y: i32) {
        if !self.touched {
            self.min = (x, y);
            self.max = (x, y);
            self.touched = true;
        } else {
            self.min = (self.min.0.min(x), self.min.1.min(y));
            self.max = (self.max.0.max(x), self.max.1.max(y));
        }
    }

    fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        if self.touched {
            Some((self.min.0, self.min.1, self.max.0, self.max.1))
        } else {
            None
        }
    }
}

///// One undoable pixel region modification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelPatch {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

impl PixelPatch {
    fn bytes(&self) -> usize {
        self.before.len() + self.after.len()
    }

    fn rect(&self) -> DirtyRect {
        DirtyRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}

fn rasterize_oriented(text: &str, typography: &TextTypography, turns: u8) -> (u32, u32, Vec<u8>) {
    let (w, h, p) = rasterize_text(text, typography);
    if turns.is_multiple_of(4) || w == 0 || h == 0 {
        return (w, h, p);
    }
    let raw = image::RgbaImage::from_raw(w, h, p).unwrap();
    let rotated = match turns % 4 {
        1 => image::imageops::rotate90(&raw),
        2 => image::imageops::rotate180(&raw),
        _ => image::imageops::rotate270(&raw),
    };
    (rotated.width(), rotated.height(), rotated.into_raw())
}

/// Editable source retained independently of the raster canvas. Image files flatten it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextObject {
    pub quarter_turns: u8,
    pub origin: (i32, i32),
    pub text: String,
    pub typography: TextTypography,
}
impl TextObject {
    pub fn bounds(&self) -> SelectionRect {
        let (mut w, mut h) = measure_text_bounds(&self.text, &self.typography);
        if self.quarter_turns % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        SelectionRect::new(self.origin.0, self.origin.1, w.max(1), h.max(1))
    }
}

/// One undoable canvas dimension and full-buffer change patch (e.g. crop or canvas resize).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DimensionPatch {
    pub before_text: Vec<TextObject>,
    pub after_text: Vec<TextObject>,
    pub before_width: u32,
    pub before_height: u32,
    pub before_pixels: Vec<u8>,
    pub after_width: u32,
    pub after_height: u32,
    pub after_pixels: Vec<u8>,
}

impl DimensionPatch {
    fn bytes(&self) -> usize {
        self.before_pixels.len()
            + self.after_pixels.len()
            + self
                .before_text
                .iter()
                .chain(&self.after_text)
                .map(|t| t.text.len() + t.typography.font_family.len() + 64)
                .sum::<usize>()
    }

    fn rect(&self) -> DirtyRect {
        DirtyRect {
            x: 0,
            y: 0,
            width: self.after_width.max(self.before_width),
            height: self.after_height.max(self.before_height),
        }
    }
}

/// One undoable operation on document raster data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryPatch {
    /// In-place pixel region modification.
    Pixel(PixelPatch),
    /// Dimension change with full buffer transition (e.g. crop).
    Dimension(DimensionPatch),
    /// Source-only changes avoid copying a potentially large raster canvas.
    Text {
        before: Vec<TextObject>,
        after: Vec<TextObject>,
        rect: DirtyRect,
    },
}

impl HistoryPatch {
    fn bytes(&self) -> usize {
        match self {
            HistoryPatch::Pixel(p) => p.bytes(),
            HistoryPatch::Dimension(d) => d.bytes(),
            HistoryPatch::Text { before, after, .. } => before
                .iter()
                .chain(after)
                .map(|t| t.text.len() + t.typography.font_family.len() + 64)
                .sum(),
        }
    }
}

/// Byte-capped undo/redo stack of pixel and dimension patches.
#[derive(Debug)]
struct History {
    undo: Vec<HistoryPatch>,
    redo: Vec<HistoryPatch>,
    bytes: usize,
    cap: usize,
}

impl History {
    fn new(cap: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            bytes: 0,
            cap,
        }
    }

    fn push_pixel(&mut self, patch: PixelPatch) {
        self.bytes += patch.bytes();
        self.redo.clear();
        self.undo.push(HistoryPatch::Pixel(patch));
        self.evict();
    }

    fn push_dimension(&mut self, patch: DimensionPatch) {
        self.bytes += patch.bytes();
        self.redo.clear();
        self.undo.push(HistoryPatch::Dimension(patch));
        self.evict();
    }

    fn evict(&mut self) {
        while self.bytes > self.cap && self.undo.len() > 1 {
            let removed = self.undo.remove(0);
            self.bytes -= removed.bytes();
        }
    }

    fn undo(&mut self, image: &mut Rgba8Image, texts: &mut Vec<TextObject>) -> Option<DirtyRect> {
        let patch = self.undo.pop()?;
        self.bytes -= patch.bytes();
        let rect = match &patch {
            HistoryPatch::Text { before, rect, .. } => {
                *texts = before.clone();
                *rect
            }
            HistoryPatch::Pixel(p) => {
                write_rect(image, p.x, p.y, p.width, p.height, &p.before);
                p.rect()
            }
            HistoryPatch::Dimension(d) => {
                *texts = d.before_text.clone();
                let _ =
                    image.replace_with(d.before_width, d.before_height, d.before_pixels.clone());
                DirtyRect {
                    x: 0,
                    y: 0,
                    width: d.before_width,
                    height: d.before_height,
                }
            }
        };
        self.redo.push(patch);
        Some(rect)
    }

    fn redo(&mut self, image: &mut Rgba8Image, texts: &mut Vec<TextObject>) -> Option<DirtyRect> {
        let patch = self.redo.pop()?;
        self.bytes += patch.bytes();
        let rect = match &patch {
            HistoryPatch::Text { after, rect, .. } => {
                *texts = after.clone();
                *rect
            }
            HistoryPatch::Pixel(p) => {
                write_rect(image, p.x, p.y, p.width, p.height, &p.after);
                p.rect()
            }
            HistoryPatch::Dimension(d) => {
                *texts = d.after_text.clone();
                let _ = image.replace_with(d.after_width, d.after_height, d.after_pixels.clone());
                DirtyRect {
                    x: 0,
                    y: 0,
                    width: d.after_width,
                    height: d.after_height,
                }
            }
        };
        self.undo.push(patch);
        Some(rect)
    }
}

/// Canvas viewport state managing the visible region of the document and internal panning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanvasViewport {
    /// Left offset of the viewport in document pixels.
    pub offset_x: i32,
    /// Top offset of the viewport in document pixels.
    pub offset_y: i32,
    /// Viewport width in pixels.
    pub width: u32,
    /// Viewport height in pixels.
    pub height: u32,
}

impl CanvasViewport {
    /// Creates a viewport matching the canvas dimensions at the origin.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            offset_x: 0,
            offset_y: 0,
            width,
            height,
        }
    }

    /// Pans the viewport by `(dx, dy)` pixels, clamped within document bounds.
    pub fn pan(&mut self, dx: i32, dy: i32, doc_width: u32, doc_height: u32) {
        let max_x = (doc_width as i32 - self.width as i32).max(0);
        let max_y = (doc_height as i32 - self.height as i32).max(0);
        self.offset_x = (self.offset_x + dx).clamp(0, max_x);
        self.offset_y = (self.offset_y + dy).clamp(0, max_y);
    }

    /// Resets viewport pan offset back to origin.
    pub fn reset_offset(&mut self) {
        self.offset_x = 0;
        self.offset_y = 0;
    }

    /// Converts viewport-relative screen coordinates to document coordinates.
    pub fn to_doc_coords(self, screen_x: i32, screen_y: i32) -> (i32, i32) {
        (screen_x + self.offset_x, screen_y + self.offset_y)
    }

    /// Clamps coordinates to valid document pixel coordinates.
    pub fn clamp_coords(&self, x: i32, y: i32, doc_width: u32, doc_height: u32) -> (i32, i32) {
        (
            x.clamp(0, (doc_width as i32).saturating_sub(1)),
            y.clamp(0, (doc_height as i32).saturating_sub(1)),
        )
    }
}

/// Raster painting document with tools, history, and file I/O.
#[derive(Debug)]
pub struct PaintDocument {
    image: Rgba8Image,
    tool: PaintTool,
    primary: Rgba,
    brush_size: u32,
    shape_filled: bool,
    stroke: Option<Stroke>,
    history: History,
    dirty: bool,
    path: Option<PathBuf>,
    selection: SelectionState,
    text_insertion: TextInsertionState,
    texts: Vec<TextObject>,
    selected_text: Option<usize>,
    editing_text: Option<usize>,
    pub current_typography: TextTypography,
    text_drag_before: Option<Vec<TextObject>>,
    viewport: CanvasViewport,
}

impl PaintDocument {
    /// Creates a white canvas with the default history budget.
    pub fn new(width: u32, height: u32) -> Result<Self, PaintError> {
        Self::with_history_capacity(width, height, DEFAULT_HISTORY_BYTES)
    }

    /// Creates a white canvas with a specific history byte cap (tests).
    pub fn with_history_capacity(
        width: u32,
        height: u32,
        history_bytes: usize,
    ) -> Result<Self, PaintError> {
        Ok(Self {
            image: Rgba8Image::new_filled(width, height, WHITE)?,
            tool: PaintTool::Pencil,
            primary: [0, 0, 0, 255],
            brush_size: 1,
            shape_filled: false,
            stroke: None,
            history: History::new(history_bytes),
            dirty: false,
            path: None,
            selection: SelectionState::None,
            text_insertion: TextInsertionState::Inactive,
            texts: Vec::new(),
            selected_text: None,
            editing_text: None,
            current_typography: TextTypography::default(),
            text_drag_before: None,
            viewport: CanvasViewport::new(width, height),
        })
    }

    /// Opens an image file as a document.
    pub fn open(path: &Path) -> Result<Self, PaintError> {
        let image = Rgba8Image::open(path)?;
        let (width, height) = (image.width(), image.height());
        Ok(Self {
            image,
            tool: PaintTool::Pencil,
            primary: [0, 0, 0, 255],
            brush_size: 1,
            shape_filled: false,
            stroke: None,
            history: History::new(DEFAULT_HISTORY_BYTES),
            dirty: false,
            path: Some(path.to_path_buf()),
            selection: SelectionState::None,
            text_insertion: TextInsertionState::Inactive,
            texts: Vec::new(),
            selected_text: None,
            editing_text: None,
            current_typography: TextTypography::default(),
            text_drag_before: None,
            viewport: CanvasViewport::new(width, height),
        })
    }

    /// Creates a transparent canvas; the default white constructor is retained.
    pub fn new_transparent(width: u32, height: u32) -> Result<Self, PaintError> {
        let mut doc = Self::new(width, height)?;
        doc.image = Rgba8Image::new_filled(width, height, TRANSPARENT)?;
        Ok(doc)
    }
    /// Clears pixels and live objects to transparency as one undoable operation.
    pub fn clear_transparent(&mut self) -> Result<(), PaintError> {
        self.text_insertion = TextInsertionState::Inactive;
        self.editing_text = None;
        self.selected_text = None;
        let before = std::mem::take(&mut self.texts);
        let image = Rgba8Image::new_filled(self.width(), self.height(), TRANSPARENT)?;
        self.replace_undoable(image, before);
        Ok(())
    }
    pub fn text_objects(&self) -> &[TextObject] {
        &self.texts
    }
    pub fn selected_text(&self) -> Option<&TextObject> {
        self.selected_text.and_then(|i| self.texts.get(i))
    }
    pub fn select_text_at(&mut self, x: i32, y: i32) -> bool {
        self.selected_text = self.texts.iter().rposition(|t| t.bounds().contains(x, y));
        if self.selected_text.is_some() {
            if self.selection.is_floating() {
                let _ = self.commit_floating_selection();
            }
            self.selection = SelectionState::None;
        }
        self.selected_text.is_some()
    }
    fn record_text_change(&mut self, before: Vec<TextObject>) {
        let patch = HistoryPatch::Text {
            before,
            after: self.texts.clone(),
            rect: DirtyRect {
                x: 0,
                y: 0,
                width: self.width(),
                height: self.height(),
            },
        };
        self.history.bytes += patch.bytes();
        self.history.redo.clear();
        self.history.undo.push(patch);
        self.history.evict();
        self.dirty = true;
    }
    pub fn move_selected_text(&mut self, dx: i32, dy: i32) -> bool {
        let Some(i) = self.selected_text else {
            return false;
        };
        if dx == 0 && dy == 0 {
            return false;
        }
        let before = self.texts.clone();
        self.texts[i].origin.0 += dx;
        self.texts[i].origin.1 += dy;
        self.record_text_change(before);
        true
    }
    pub fn begin_text_drag(&mut self) {
        self.text_drag_before = Some(self.texts.clone());
    }
    pub fn preview_text_drag(&mut self, dx: i32, dy: i32) {
        if let Some(i) = self.selected_text {
            self.texts[i].origin.0 += dx;
            self.texts[i].origin.1 += dy;
        }
    }
    pub fn finish_text_drag(&mut self) {
        if let Some(before) = self.text_drag_before.take() {
            if before != self.texts {
                self.record_text_change(before);
            }
        }
    }
    pub fn delete_selected_text(&mut self) -> bool {
        let Some(i) = self.selected_text.take() else {
            return false;
        };
        let before = self.texts.clone();
        self.texts.remove(i);
        self.record_text_change(before);
        true
    }
    pub fn edit_selected_text(&mut self) -> bool {
        let Some(i) = self.selected_text else {
            return false;
        };
        let t = self.texts[i].clone();
        let _ = self.begin_text_insertion(t.origin.0, t.origin.1, t.typography);
        self.insert_text_str(&t.text);
        self.editing_text = Some(i);
        true
    }
    /// Typography for the active editor, selected source object, or next insertion.
    pub fn current_text_typography(&self) -> &TextTypography {
        if self.text_insertion.is_active() {
            return self.text_insertion.typography().unwrap();
        }
        self.selected_text()
            .map(|t| &t.typography)
            .unwrap_or(&self.current_typography)
    }
    pub fn text_edit_bounds(&self) -> Option<SelectionRect> {
        if !self.text_insertion.is_active() {
            return None;
        }
        let mut rect = self.text_insertion.bounding_box()?;
        if self
            .editing_text
            .and_then(|i| self.texts.get(i))
            .is_some_and(|t| t.quarter_turns % 2 == 1)
        {
            std::mem::swap(&mut rect.width, &mut rect.height);
        }
        Some(rect)
    }
    pub fn apply_font(&mut self, font: &native_gui::FontDescriptor) {
        let mut typo = self.current_text_typography().clone();
        typo.font_family = font.family.clone();
        typo.font_size = (font.size_pt.round() as u32).clamp(1, 256);
        typo.bold = matches!(
            font.weight,
            native_gui::FontWeight::Bold | native_gui::FontWeight::Semibold
        );
        typo.italic = font.italic;
        self.current_typography = typo.clone();
        if self.text_insertion.is_active() {
            self.set_text_typography(typo);
        } else if let Some(i) = self.selected_text {
            let before = self.texts.clone();
            self.texts[i].typography = typo;
            self.record_text_change(before);
        }
    }
    /// Composites for display and image export; editable source is never flattened in-session.
    pub fn composited_image(&self) -> Rgba8Image {
        let mut image = self.image.clone();
        if let SelectionState::Floating {
            current_rect,
            pixels,
            ..
        } = &self.selection
        {
            // Match commit's replacement blit (not source-over, which changes alpha).
            image.blit_pixels(
                pixels,
                current_rect.width,
                current_rect.height,
                current_rect.x,
                current_rect.y,
            );
        }
        for (i, t) in self.texts.iter().enumerate() {
            if self.editing_text == Some(i) {
                continue;
            }
            let (w, h, p) = rasterize_oriented(&t.text, &t.typography, t.quarter_turns);
            image.blend_pixels(&p, w, h, t.origin.0, t.origin.1);
        }
        if let TextInsertionState::Active {
            origin,
            buffer,
            typography,
            ..
        } = &self.text_insertion
        {
            let orientation = self
                .editing_text
                .and_then(|i| self.texts.get(i))
                .map(|t| t.quarter_turns)
                .unwrap_or(0);
            let (w, h, p) = rasterize_oriented(buffer, typography, orientation);
            image.blend_pixels(&p, w, h, origin.0, origin.1);
        }
        image
    }
    /// Writes a flattened copy without changing the current path or dirty flag.
    /// PNG/JPEG do not recover text objects on reopening.
    pub fn export(&self, path: &Path) -> Result<(), PaintError> {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase()
            .as_str()
        {
            "jpg" | "jpeg" => self.composited_image().save_jpeg(path, 90),
            "png" => self.composited_image().save_png(path),
            "gif" | "bmp" | "webp" => {
                let image = self.composited_image();
                let raw =
                    image::RgbaImage::from_raw(image.width(), image.height(), image.pixels.clone())
                        .unwrap();
                raw.save(path)
                    .map_err(|e| PaintError::Encode(e.to_string()))
            }
            _ => Err(PaintError::Encode(
                "Use .png, .jpg, .gif, .bmp or .webp".into(),
            )),
        }
    }
    fn replace_undoable(&mut self, image: Rgba8Image, before_text: Vec<TextObject>) {
        self.history.push_dimension(DimensionPatch {
            before_text,
            after_text: self.texts.clone(),
            before_width: self.width(),
            before_height: self.height(),
            before_pixels: self.image.pixels.clone(),
            after_width: image.width(),
            after_height: image.height(),
            after_pixels: image.pixels.clone(),
        });
        self.image = image;
        self.selection = SelectionState::None;
        self.dirty = true;
        self.viewport = CanvasViewport::new(self.image.width(), self.image.height());
    }
    /// Scales pixels and live text origins. Both dimensions are capped at 8192.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), PaintError> {
        if width == 0 || height == 0 {
            return Err(PaintError::InvalidDimensions { width, height });
        }
        if width > 8192 || height > 8192 {
            return Err(PaintError::TooLarge { width, height });
        }
        self.commit_text_insertion()?;
        if self.selection.is_floating() {
            self.commit_floating_selection()?;
        }
        let raw =
            image::RgbaImage::from_raw(self.width(), self.height(), self.image.pixels.clone())
                .unwrap();
        let scaled =
            image::imageops::resize(&raw, width, height, image::imageops::FilterType::Triangle);
        let before = self.texts.clone();
        let (old_w, old_h) = (self.width(), self.height());
        for t in &mut self.texts {
            t.origin.0 = (t.origin.0 as f64 * width as f64 / old_w as f64).round() as i32;
            t.origin.1 = (t.origin.1 as f64 * height as f64 / old_h as f64).round() as i32;
        }
        self.replace_undoable(
            Rgba8Image::from_pixels(width, height, scaled.into_raw())?,
            before,
        );
        Ok(())
    }
    /// Rotates the active pixel selection, or the canvas; quarter turns clockwise.
    /// Live text rotates with the canvas while retaining its editable source.
    pub fn rotate(&mut self, turns: u8) -> Result<(), PaintError> {
        self.commit_text_insertion()?;
        if self.selection.is_floating() {
            self.commit_floating_selection()?;
        }
        let rect = self.selection.rect();
        let src = if let Some(r) = rect {
            self.image.sub_image(r)?
        } else {
            self.image.clone()
        };
        let raw =
            image::RgbaImage::from_raw(src.width(), src.height(), src.pixels.clone()).unwrap();
        let rotated = match turns % 4 {
            1 => image::imageops::rotate90(&raw),
            2 => image::imageops::rotate180(&raw),
            3 => image::imageops::rotate270(&raw),
            _ => return Ok(()),
        };
        let out = Rgba8Image::from_pixels(rotated.width(), rotated.height(), rotated.into_raw())?;
        let before = self.texts.clone();
        if let Some(r) = rect {
            let mut image = self.image.clone();
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    image.set_pixel(x, y, TRANSPARENT);
                }
            }
            image.blit_pixels(out.pixels(), out.width(), out.height(), r.x, r.y);
            self.replace_undoable(image, before);
        } else {
            let (w, h) = (self.width() as i32, self.height() as i32);
            for t in &mut self.texts {
                let (x, y) = t.origin;
                let b = t.bounds();
                t.origin = match turns % 4 {
                    1 => (h - y - b.height as i32, x),
                    2 => (w - x - b.width as i32, h - y - b.height as i32),
                    _ => (y, w - x - b.width as i32),
                };
                t.quarter_turns = (t.quarter_turns + turns) % 4;
            }
            self.replace_undoable(out, before);
        }
        Ok(())
    }
    /// Stamps pixels at the selection origin, or (0,0), preserving the document path.
    pub fn import_image(&mut self, source: &Rgba8Image) -> Result<(), PaintError> {
        self.commit_text_insertion()?;
        if self.selection.is_floating() {
            self.commit_floating_selection()?;
        }
        let (x, y) = self.selection.rect().map(|r| (r.x, r.y)).unwrap_or((0, 0));
        let mut image = self.image.clone();
        image.blend_pixels(source.pixels(), source.width(), source.height(), x, y);
        self.replace_undoable(image, self.texts.clone());
        Ok(())
    }

    /// Image width in pixels.
    pub fn width(&self) -> u32 {
        self.image.width()
    }

    /// Image height in pixels.
    pub fn height(&self) -> u32 {
        self.image.height()
    }

    /// Read-only access to the pixel buffer (display path).
    pub fn image(&self) -> &Rgba8Image {
        &self.image
    }

    /// Active canvas viewport tracking the visible region and pan offset.
    pub fn viewport(&self) -> CanvasViewport {
        self.viewport
    }

    /// Sets the canvas viewport directly.
    pub fn set_viewport(&mut self, viewport: CanvasViewport) {
        self.viewport = viewport;
    }

    /// Pans the canvas viewport internally by `(dx, dy)` pixels.
    pub fn pan_viewport(&mut self, dx: i32, dy: i32) {
        self.viewport
            .pan(dx, dy, self.image.width(), self.image.height());
    }

    /// Resets the canvas viewport offset to `(0, 0)`.
    pub fn reset_viewport(&mut self) {
        self.viewport = CanvasViewport::new(self.image.width(), self.image.height());
    }

    /// Path the document was opened from or last saved to.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether there are unsaved changes.
    pub fn dirty(&self) -> bool {
        self.dirty
            || (self.text_insertion.is_active()
                && self.text_insertion.buffer().is_some_and(|s| !s.is_empty()))
    }

    /// Reads a pixel for tests and inspectors.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        if self.texts.is_empty() {
            return self.image.pixel(x, y);
        }
        self.composited_image().pixel(x, y)
    }

    /// Active tool.
    pub fn tool(&self) -> PaintTool {
        self.tool
    }

    /// Selects the active tool (cancels nothing; call [`Self::cancel_stroke`]
    /// first when a drag is in progress).
    pub fn set_tool(&mut self, tool: PaintTool) {
        self.tool = tool;
    }

    /// Current primary color.
    pub fn primary(&self) -> Rgba {
        self.primary
    }

    /// Sets the primary color.
    pub fn set_primary(&mut self, color: Rgba) {
        self.primary = color;
    }

    /// Brush diameter in pixels.
    pub fn brush_size(&self) -> u32 {
        self.brush_size
    }

    /// Sets the brush diameter, clamped to `1..=MAX_BRUSH_SIZE`.
    pub fn set_brush_size(&mut self, size: u32) {
        self.brush_size = size.clamp(1, MAX_BRUSH_SIZE);
    }

    /// Whether shape tools draw filled shapes.
    pub fn shape_filled(&self) -> bool {
        self.shape_filled
    }

    /// Toggles filled shapes.
    pub fn set_shape_filled(&mut self, filled: bool) {
        self.shape_filled = filled;
    }

    /// Whether a stroke is in progress.
    pub fn stroke_active(&self) -> bool {
        self.stroke.is_some()
    }

    /// Number of undo steps currently available.
    pub fn undo_depth(&self) -> usize {
        self.history.undo.len()
    }

    /// Number of redo steps currently available.
    pub fn redo_depth(&self) -> usize {
        self.history.redo.len()
    }

    /// Bytes currently held by undo/redo patches.
    pub fn history_bytes(&self) -> usize {
        self.history.bytes
    }

    /// Whether undo can run.
    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    /// Whether redo can run.
    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// Saves as PNG, marking the document clean and remembering the path.
    pub fn save_png(&mut self, path: &Path) -> Result<(), PaintError> {
        self.commit_text_insertion()?;
        if self.selection.is_floating() {
            self.commit_floating_selection()?;
        }
        self.composited_image().save_png(path)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    /// Saves as JPEG (alpha flattened onto white).
    pub fn save_jpeg(&mut self, path: &Path, quality: u8) -> Result<(), PaintError> {
        self.commit_text_insertion()?;
        if self.selection.is_floating() {
            self.commit_floating_selection()?;
        }
        self.composited_image().save_jpeg(path, quality)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    /// Begins a stroke or performs a one-shot tool operation.
    pub fn begin_stroke(&mut self, x: i32, y: i32) -> StrokeOutcome {
        if self.tool != PaintTool::Select && self.selection.is_floating() {
            let _ = self.commit_floating_selection();
        }
        if self.tool != PaintTool::Text && self.text_insertion.is_active() {
            let _ = self.commit_text_insertion();
        }
        if self.stroke.is_some() {
            return StrokeOutcome::Busy;
        }
        match self.tool {
            PaintTool::Eyedropper => match self.image.pixel(x, y) {
                Some(sampled) => {
                    self.primary = sampled;
                    StrokeOutcome::Picked(sampled)
                }
                None => StrokeOutcome::NoOp,
            },
            PaintTool::FloodFill => {
                if self.apply_flood_fill(x, y) {
                    StrokeOutcome::Committed
                } else {
                    StrokeOutcome::NoOp
                }
            }
            PaintTool::Select => {
                self.begin_selection(x, y);
                self.stroke = Some(Stroke::new(PaintTool::Select, (x, y)));
                StrokeOutcome::Started
            }
            PaintTool::Text => {
                if let TextInsertionState::Active { bounding_box, .. } = self.text_insertion {
                    if bounding_box.contains(x, y) {
                        self.stroke = Some(Stroke::new(PaintTool::Text, (x, y)));
                        return StrokeOutcome::Started;
                    }
                }
                let _ = self.commit_text_insertion();
                let typo = self.current_typography.clone().with_color(self.primary);
                let _ = self.begin_text_insertion(x, y, typo);
                self.stroke = Some(Stroke::new(PaintTool::Text, (x, y)));
                StrokeOutcome::Started
            }
            tool => {
                let mut stroke = Stroke::new(tool, (x, y));
                match tool {
                    PaintTool::Pencil => {
                        stamp(
                            &mut self.image,
                            &mut stroke,
                            x,
                            y,
                            self.brush_size,
                            self.primary,
                            false,
                        );
                    }
                    PaintTool::Eraser => {
                        stamp(
                            &mut self.image,
                            &mut stroke,
                            x,
                            y,
                            self.brush_size,
                            TRANSPARENT,
                            false,
                        );
                    }
                    _ => {}
                }
                self.stroke = Some(stroke);
                StrokeOutcome::Started
            }
        }
    }

    /// Extends the active stroke; returns whether pixels changed.
    pub fn stroke_to(&mut self, x: i32, y: i32) -> bool {
        let Some(stroke) = self.stroke.as_mut() else {
            return false;
        };
        let size = self.brush_size;
        let primary = self.primary;
        let filled = self.shape_filled;
        let image = &mut self.image;
        let changed = match stroke.tool {
            PaintTool::Pencil => {
                let mut changed = false;
                let (last_x, last_y) = stroke.last;
                for (px, py) in line_points((last_x, last_y), (x, y)) {
                    changed |= stamp(image, stroke, px, py, size, primary, false);
                }
                changed
            }
            PaintTool::Eraser => {
                let mut changed = false;
                let (last_x, last_y) = stroke.last;
                for (px, py) in line_points((last_x, last_y), (x, y)) {
                    changed |= stamp(image, stroke, px, py, size, TRANSPARENT, false);
                }
                changed
            }
            PaintTool::Line => {
                restore_preview(image, stroke);
                let start = stroke.start;
                draw_line(image, stroke, start, (x, y), size, primary)
            }
            PaintTool::Rectangle => {
                restore_preview(image, stroke);
                let start = stroke.start;
                draw_rectangle(image, stroke, start, (x, y), size, primary, filled)
            }
            PaintTool::Ellipse => {
                restore_preview(image, stroke);
                let start = stroke.start;
                draw_ellipse(image, stroke, start, (x, y), size, primary, filled)
            }
            PaintTool::Select => {
                self.update_selection(x, y);
                true
            }
            PaintTool::Text => false,
            PaintTool::FloodFill | PaintTool::Eyedropper => false,
        };
        if let Some(stroke) = self.stroke.as_mut() {
            stroke.last = (x, y);
        }
        changed
    }

    /// Commits the active stroke into history.
    pub fn end_stroke(&mut self) -> Option<DirtyRect> {
        let stroke = self.stroke.take()?;
        if stroke.tool == PaintTool::Select {
            let rect = self.end_selection()?;
            return rect.to_dirty_rect();
        }
        if stroke.tool == PaintTool::Text {
            return self
                .text_insertion
                .bounding_box()
                .and_then(|r| r.to_dirty_rect());
        }
        let rect = self.commit(stroke)?;
        self.dirty = true;
        Some(rect)
    }

    /// Aborts the active stroke, restoring the original pixels.
    pub fn cancel_stroke(&mut self) -> Option<DirtyRect> {
        let mut stroke = self.stroke.take()?;
        if stroke.tool == PaintTool::Select {
            return self.cancel_selection();
        }
        if stroke.tool == PaintTool::Text {
            return self.cancel_text_insertion();
        }
        let (min_x, min_y, max_x, max_y) = stroke.bounds()?;
        let image = &mut self.image;
        for (index, original) in stroke.before.drain() {
            image.set_pixel_at(index, original);
        }
        Some(clamp_rect(image, min_x, min_y, max_x, max_y))
    }

    /// Undoes the most recent operation.
    pub fn undo(&mut self) -> Option<DirtyRect> {
        self.selected_text = None;
        self.editing_text = None;
        self.text_insertion = TextInsertionState::Inactive;
        let rect = self.history.undo(&mut self.image, &mut self.texts);
        if rect.is_some() {
            self.dirty = true;
            self.viewport = CanvasViewport::new(self.image.width(), self.image.height());
        }
        rect
    }

    /// Redoes the most recently undone operation.
    pub fn redo(&mut self) -> Option<DirtyRect> {
        self.selected_text = None;
        self.editing_text = None;
        self.text_insertion = TextInsertionState::Inactive;
        let rect = self.history.redo(&mut self.image, &mut self.texts);
        if rect.is_some() {
            self.dirty = true;
            self.viewport = CanvasViewport::new(self.image.width(), self.image.height());
        }
        rect
    }

    /// Clears the canvas to white as one undoable operation; `None` when the
    /// canvas is already white.
    pub fn clear(&mut self) -> Option<DirtyRect> {
        if !self.texts.is_empty() || self.text_insertion.is_active() {
            self.text_insertion = TextInsertionState::Inactive;
            self.editing_text = None;
            self.selected_text = None;
            let before = std::mem::take(&mut self.texts);
            let image = Rgba8Image::new_filled(self.width(), self.height(), WHITE).ok()?;
            self.replace_undoable(image, before);
            return Some(DirtyRect {
                x: 0,
                y: 0,
                width: self.width(),
                height: self.height(),
            });
        }

        if self
            .image
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| *px == WHITE)
        {
            return None;
        }
        let before = self.image.pixels().to_vec();
        let width = self.image.width();
        let height = self.image.height();
        let pixels = width as usize * height as usize;
        let mut after = Vec::with_capacity(before.len());
        for _ in 0..pixels {
            after.extend_from_slice(&WHITE);
        }
        for index in 0..pixels {
            self.image.set_pixel_at(index, WHITE);
        }
        self.history.push_pixel(PixelPatch {
            x: 0,
            y: 0,
            width,
            height,
            before,
            after,
        });
        self.dirty = true;
        Some(DirtyRect {
            x: 0,
            y: 0,
            width,
            height,
        })
    }

    /// Active selection state.
    pub fn selection(&self) -> &SelectionState {
        &self.selection
    }

    /// Sets the selection state directly.
    pub fn set_selection(&mut self, state: SelectionState) {
        self.selection = state;
    }

    /// Selects an explicit rectangle on the canvas.
    pub fn select_rect(&mut self, rect: SelectionRect) {
        if let Some(clamped) = rect.clamp_to(self.image.width(), self.image.height()) {
            self.selection = SelectionState::Selected { rect: clamped };
        } else {
            self.selection = SelectionState::None;
        }
    }

    /// Begins marquee selection definition or interaction at `(x, y)`.
    pub fn begin_selection(&mut self, x: i32, y: i32) {
        match self.selection {
            SelectionState::Floating { current_rect, .. } => {
                if !current_rect.contains(x, y) {
                    let _ = self.commit_floating_selection();
                    self.selection = SelectionState::defining((x, y), (x, y));
                }
            }
            SelectionState::Selected { rect } if rect.contains(x, y) => {
                let _ = self.lift_selection();
            }
            SelectionState::Selected { .. } => {
                self.selection = SelectionState::defining((x, y), (x, y));
            }
            _ => {
                self.selection = SelectionState::defining((x, y), (x, y));
            }
        }
    }

    /// Updates the selection definition during pointer drag to `(x, y)`.
    pub fn update_selection(&mut self, x: i32, y: i32) {
        match self.selection {
            SelectionState::Defining { origin, .. } => {
                self.selection = SelectionState::defining(origin, (x, y));
            }
            SelectionState::Floating {
                ref mut current_rect,
                ..
            } => {
                current_rect.x = x - current_rect.width as i32 / 2;
                current_rect.y = y - current_rect.height as i32 / 2;
            }
            _ => {}
        }
    }

    /// Finalizes the marquee selection definition.
    pub fn end_selection(&mut self) -> Option<SelectionRect> {
        match self.selection {
            SelectionState::Defining { rect, .. } => {
                if let Some(clamped) = rect.clamp_to(self.image.width(), self.image.height()) {
                    self.selection = SelectionState::Selected { rect: clamped };
                    Some(clamped)
                } else {
                    self.selection = SelectionState::None;
                    None
                }
            }
            SelectionState::Selected { rect } => Some(rect),
            SelectionState::Floating { current_rect, .. } => Some(current_rect),
            SelectionState::None => None,
        }
    }

    /// Clears any active selection, committing floating pixels if present.
    pub fn deselect(&mut self) -> Option<DirtyRect> {
        if self.selection.is_floating() {
            let rect = self.commit_floating_selection().ok().flatten();
            self.selection = SelectionState::None;
            rect
        } else if self.selection.is_active() {
            let rect = self.selection.rect().and_then(|r| r.to_dirty_rect());
            self.selection = SelectionState::None;
            rect
        } else {
            None
        }
    }

    /// Lifts the currently selected rectangle into [`SelectionState::Floating`],
    /// erasing the original area to white on the canvas and capturing an undoable
    /// pixel patch for the erased canvas region.
    pub fn lift_selection(&mut self) -> Result<Option<DirtyRect>, PaintError> {
        let rect = match self.selection {
            SelectionState::Selected { rect } => rect,
            SelectionState::Floating { .. } => return Ok(None),
            _ => return Err(PaintError::NoSelection),
        };

        let Some(clamped) = rect.clamp_to(self.image.width(), self.image.height()) else {
            return Err(PaintError::InvalidDimensions {
                width: 0,
                height: 0,
            });
        };

        let stride = self.image.width() as usize;
        let w = clamped.width as usize;
        let h = clamped.height as usize;
        let mut pixels = Vec::with_capacity(w * h * 4);
        let mut white_after = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            white_after.extend_from_slice(&WHITE);
        }

        for row in 0..h {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + w * 4;
            pixels.extend_from_slice(&self.image.pixels[start..end]);
        }

        // Erase region on canvas to white
        for row in 0..h {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + w * 4;
            self.image.pixels[start..end].fill(255);
        }

        self.history.push_pixel(PixelPatch {
            x: clamped.x as u32,
            y: clamped.y as u32,
            width: clamped.width,
            height: clamped.height,
            before: pixels.clone(),
            after: white_after,
        });

        self.selection = SelectionState::Floating {
            original_rect: clamped,
            current_rect: clamped,
            pixels,
        };
        self.dirty = true;

        Ok(clamped.to_dirty_rect())
    }

    /// Commits floating selection pixels back onto the canvas at its current location,
    /// pushing an undoable [`PixelPatch`] to history.
    pub fn commit_floating_selection(&mut self) -> Result<Option<DirtyRect>, PaintError> {
        let (current_rect, pixels) = match &self.selection {
            SelectionState::Floating {
                current_rect,
                pixels,
                ..
            } => (*current_rect, pixels.clone()),
            _ => return Ok(None),
        };

        let Some(clamped) = current_rect.clamp_to(self.image.width(), self.image.height()) else {
            // Entirely outside canvas, dismiss floating
            self.selection = SelectionState::None;
            return Ok(None);
        };

        let w = clamped.width as usize;
        let h = clamped.height as usize;
        let stride = self.image.width() as usize;

        // Capture 'before' pixels
        let mut before = Vec::with_capacity(w * h * 4);
        for row in 0..h {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + w * 4;
            before.extend_from_slice(&self.image.pixels[start..end]);
        }

        // Blit floating pixels into the image
        self.image.blit_pixels(
            &pixels,
            current_rect.width,
            current_rect.height,
            current_rect.x,
            current_rect.y,
        );

        // Capture 'after' pixels
        let mut after = Vec::with_capacity(w * h * 4);
        for row in 0..h {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + w * 4;
            after.extend_from_slice(&self.image.pixels[start..end]);
        }

        self.history.push_pixel(PixelPatch {
            x: clamped.x as u32,
            y: clamped.y as u32,
            width: clamped.width,
            height: clamped.height,
            before,
            after,
        });

        self.selection = SelectionState::Selected { rect: current_rect };
        self.dirty = true;

        Ok(clamped.to_dirty_rect())
    }

    /// Moves the floating selection by `(dx, dy)`. Returns true if floating.
    pub fn move_floating_selection(&mut self, dx: i32, dy: i32) -> bool {
        if let SelectionState::Floating {
            ref mut current_rect,
            ..
        } = self.selection
        {
            *current_rect = current_rect.translate(dx, dy);
            true
        } else {
            false
        }
    }

    /// Deletes the contents of the active selection (fills with white on canvas).
    pub fn delete_selection(&mut self) -> Result<Option<DirtyRect>, PaintError> {
        match self.selection {
            SelectionState::Floating { .. } => {
                // Floating selection was already lifted and canvas erased, just discard
                self.selection = SelectionState::None;
                Ok(None)
            }
            SelectionState::Selected { rect } => {
                let Some(clamped) = rect.clamp_to(self.image.width(), self.image.height()) else {
                    return Ok(None);
                };
                let w = clamped.width as usize;
                let h = clamped.height as usize;
                let stride = self.image.width() as usize;

                let mut before = Vec::with_capacity(w * h * 4);
                let mut after = Vec::with_capacity(w * h * 4);
                for _ in 0..w * h {
                    after.extend_from_slice(&WHITE);
                }

                for row in 0..h {
                    let y = clamped.y as usize + row;
                    let start = (y * stride + clamped.x as usize) * 4;
                    let end = start + w * 4;
                    before.extend_from_slice(&self.image.pixels[start..end]);
                    self.image.pixels[start..end].fill(255);
                }

                self.history.push_pixel(PixelPatch {
                    x: clamped.x as u32,
                    y: clamped.y as u32,
                    width: clamped.width,
                    height: clamped.height,
                    before,
                    after,
                });
                self.dirty = true;
                Ok(clamped.to_dirty_rect())
            }
            _ => Err(PaintError::NoSelection),
        }
    }

    /// Cancels any in-progress marquee definition or resets selection.
    pub fn cancel_selection(&mut self) -> Option<DirtyRect> {
        let prev = std::mem::replace(&mut self.selection, SelectionState::None);
        match prev {
            SelectionState::Defining { rect, .. } => rect.to_dirty_rect(),
            SelectionState::Floating {
                original_rect,
                pixels,
                ..
            } => {
                // Restore floating pixels back to original location
                self.image.blit_pixels(
                    &pixels,
                    original_rect.width,
                    original_rect.height,
                    original_rect.x,
                    original_rect.y,
                );
                // Pop the lift undo patch from history
                let _ = self.history.undo.pop();
                original_rect.to_dirty_rect()
            }
            SelectionState::Selected { rect } => rect.to_dirty_rect(),
            SelectionState::None => None,
        }
    }

    /// Crops the canvas to the specified selection rectangle.
    ///
    /// The canvas dimensions change to match `rect` (clamped to the existing
    /// canvas bounds), and an undoable [`DimensionPatch`] is pushed into history.
    /// Any active selection state is reset to [`SelectionState::None`].
    pub fn crop_to_rect(&mut self, rect: SelectionRect) -> Result<DirtyRect, PaintError> {
        if self.selection.is_floating() {
            let _ = self.commit_floating_selection();
        }
        if self.text_insertion.is_active() {
            let _ = self.commit_text_insertion();
        }

        let Some(clamped) = rect.clamp_to(self.image.width(), self.image.height()) else {
            return Err(PaintError::InvalidDimensions {
                width: 0,
                height: 0,
            });
        };
        validate_dimensions(clamped.width, clamped.height)?;

        let before_width = self.image.width();
        let before_height = self.image.height();
        let before_pixels = self.image.pixels().to_vec();

        let new_width = clamped.width;
        let new_height = clamped.height;

        let mut after_pixels = Vec::with_capacity((new_width * new_height * 4) as usize);
        let stride = before_width as usize;
        for row in 0..new_height as usize {
            let y = clamped.y as usize + row;
            let start = (y * stride + clamped.x as usize) * 4;
            let end = start + new_width as usize * 4;
            after_pixels.extend_from_slice(&before_pixels[start..end]);
        }

        self.image
            .replace_with(new_width, new_height, after_pixels.clone())?;

        let before_text = self.texts.clone();
        for text in &mut self.texts {
            text.origin.0 -= clamped.x;
            text.origin.1 -= clamped.y;
        }
        self.history.push_dimension(DimensionPatch {
            before_text,
            after_text: self.texts.clone(),
            before_width,
            before_height,
            before_pixels,
            after_width: new_width,
            after_height: new_height,
            after_pixels,
        });

        self.selection = SelectionState::None;
        self.dirty = true;
        self.viewport = CanvasViewport::new(new_width, new_height);

        Ok(DirtyRect {
            x: 0,
            y: 0,
            width: new_width,
            height: new_height,
        })
    }

    /// Crops the canvas to the active selection. Returns `Err(PaintError::NoSelection)`
    /// when no selection rectangle is established.
    pub fn crop(&mut self) -> Result<DirtyRect, PaintError> {
        let rect = self.selection.rect().ok_or(PaintError::NoSelection)?;
        self.crop_to_rect(rect)
    }

    // =========================================================================
    // Floating Text Insertion (PA-103, B-617)
    // =========================================================================

    /// Accesses the active or committed text insertion state.
    pub fn text_insertion(&self) -> &TextInsertionState {
        &self.text_insertion
    }

    /// Mutably accesses the text insertion state.
    pub fn text_insertion_mut(&mut self) -> &mut TextInsertionState {
        &mut self.text_insertion
    }

    /// Begins a floating text insertion session at `(origin_x, origin_y)`.
    ///
    /// If another text insertion or floating selection was active, it is committed
    /// to the canvas first, returning any damage rectangle.
    pub fn begin_text_insertion(
        &mut self,
        origin_x: i32,
        origin_y: i32,
        typography: TextTypography,
    ) -> Result<Option<DirtyRect>, PaintError> {
        if self.selection.is_floating() {
            let _ = self.commit_floating_selection();
        }
        let prev_damage = if self.text_insertion.is_active() {
            self.commit_text_insertion()?
        } else {
            None
        };

        self.text_insertion = TextInsertionState::active((origin_x, origin_y), typography);
        Ok(prev_damage)
    }

    /// Inserts a single Unicode character at the current cursor position.
    ///
    /// Returns true if text insertion was active and updated.
    pub fn insert_text_char(&mut self, c: char) -> bool {
        if let TextInsertionState::Active {
            ref mut buffer,
            ref mut cursor,
            ref typography,
            ref mut bounding_box,
            origin,
        } = self.text_insertion
        {
            let byte_pos = (*cursor).min(buffer.len());
            buffer.insert(byte_pos, c);
            *cursor = byte_pos + c.len_utf8();
            let (w, h) = measure_text_bounds(buffer, typography);
            *bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
            true
        } else {
            false
        }
    }

    /// Inserts a string slice at the current cursor position.
    ///
    /// Returns true if text insertion was active and updated.
    pub fn insert_text_str(&mut self, text: &str) -> bool {
        if let TextInsertionState::Active {
            ref mut buffer,
            ref mut cursor,
            ref typography,
            ref mut bounding_box,
            origin,
        } = self.text_insertion
        {
            let byte_pos = (*cursor).min(buffer.len());
            buffer.insert_str(byte_pos, text);
            *cursor = byte_pos + text.len();
            let (w, h) = measure_text_bounds(buffer, typography);
            *bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
            true
        } else {
            false
        }
    }

    /// Deletes the character immediately preceding the cursor (Backspace).
    pub fn delete_text_backspace(&mut self) -> bool {
        if let TextInsertionState::Active {
            ref mut buffer,
            ref mut cursor,
            ref typography,
            ref mut bounding_box,
            origin,
        } = self.text_insertion
        {
            if *cursor > 0 {
                let prev_idx = buffer[..*cursor]
                    .char_indices()
                    .last()
                    .map(|(idx, _)| idx)
                    .unwrap_or(0);
                buffer.remove(prev_idx);
                *cursor = prev_idx;
                let (w, h) = measure_text_bounds(buffer, typography);
                *bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Deletes the character immediately following the cursor (Delete).
    pub fn delete_text_delete(&mut self) -> bool {
        if let TextInsertionState::Active {
            ref mut buffer,
            cursor,
            ref typography,
            ref mut bounding_box,
            origin,
        } = self.text_insertion
        {
            if cursor < buffer.len() {
                buffer.remove(cursor);
                let (w, h) = measure_text_bounds(buffer, typography);
                *bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Moves the text cursor by `delta` characters (negative for backward, positive for forward).
    pub fn move_text_cursor(&mut self, delta: i32) -> bool {
        if let TextInsertionState::Active {
            ref buffer,
            ref mut cursor,
            ..
        } = self.text_insertion
        {
            if delta < 0 {
                let mut new_pos = *cursor;
                for _ in 0..(-delta) {
                    if let Some(prev) = buffer[..new_pos].char_indices().last().map(|(i, _)| i) {
                        new_pos = prev;
                    } else {
                        break;
                    }
                }
                let changed = new_pos != *cursor;
                *cursor = new_pos;
                changed
            } else if delta > 0 {
                let mut new_pos = *cursor;
                for _ in 0..delta {
                    if let Some(next_char) = buffer[new_pos..].chars().next() {
                        new_pos += next_char.len_utf8();
                    } else {
                        break;
                    }
                }
                let changed = new_pos != *cursor;
                *cursor = new_pos;
                changed
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Sets the byte offset of the cursor, clamped to a valid UTF-8 boundary within the buffer.
    pub fn set_text_cursor(&mut self, byte_offset: usize) -> bool {
        if let TextInsertionState::Active {
            ref buffer,
            ref mut cursor,
            ..
        } = self.text_insertion
        {
            let clamped = byte_offset.min(buffer.len());
            let valid = if buffer.is_char_boundary(clamped) {
                clamped
            } else {
                (0..=clamped)
                    .rev()
                    .find(|&i| buffer.is_char_boundary(i))
                    .unwrap_or(0)
            };
            let changed = *cursor != valid;
            *cursor = valid;
            changed
        } else {
            false
        }
    }

    /// Updates active typography attributes and recalculates bounding box.
    pub fn set_text_typography(&mut self, new_typography: TextTypography) -> bool {
        if let TextInsertionState::Active {
            ref buffer,
            ref mut typography,
            ref mut bounding_box,
            origin,
            ..
        } = self.text_insertion
        {
            *typography = new_typography;
            let (w, h) = measure_text_bounds(buffer, typography);
            *bounding_box = SelectionRect::new(origin.0, origin.1, w, h);
            true
        } else {
            false
        }
    }

    /// Translates the floating text insertion box by `(dx, dy)`.
    pub fn move_text_insertion(&mut self, dx: i32, dy: i32) -> bool {
        if let TextInsertionState::Active {
            ref mut origin,
            ref mut bounding_box,
            ..
        } = self.text_insertion
        {
            origin.0 += dx;
            origin.1 += dy;
            *bounding_box = bounding_box.translate(dx, dy);
            true
        } else {
            false
        }
    }

    /// Commits editable source as a live object. Rasterization is display/export only.
    pub fn commit_text_insertion(&mut self) -> Result<Option<DirtyRect>, PaintError> {
        let (origin, buffer, typography, _bounding_box) =
            match std::mem::replace(&mut self.text_insertion, TextInsertionState::Inactive) {
                TextInsertionState::Active {
                    origin,
                    buffer,
                    typography,
                    bounding_box,
                    ..
                } => (origin, buffer, typography, bounding_box),
                _ => return Ok(None),
            };

        if buffer.trim().is_empty() {
            if self.editing_text.take().is_some() {
                self.delete_selected_text();
            }
            return Ok(None);
        }

        let object = TextObject {
            quarter_turns: self
                .editing_text
                .and_then(|i| self.texts.get(i))
                .map(|t| t.quarter_turns)
                .unwrap_or(0),
            origin,
            text: buffer.clone(),
            typography: typography.clone(),
        };
        let dest_rect = object.bounds();
        let before = self.texts.clone();
        if let Some(index) = self.editing_text.take() {
            self.texts[index] = object;
            self.selected_text = Some(index);
        } else {
            self.texts.push(object);
            self.selected_text = Some(self.texts.len() - 1);
        }
        self.record_text_change(before);
        self.text_insertion = TextInsertionState::Committed {
            rect: dest_rect,
            text: buffer,
            typography,
        };
        Ok(dest_rect.to_dirty_rect())
    }

    /// Cancels any active text insertion session without mutating the canvas pixels.
    pub fn cancel_text_insertion(&mut self) -> Option<DirtyRect> {
        self.editing_text = None;
        match std::mem::replace(&mut self.text_insertion, TextInsertionState::Inactive) {
            TextInsertionState::Active { bounding_box, .. } => bounding_box.to_dirty_rect(),
            _ => None,
        }
    }

    fn apply_flood_fill(&mut self, x: i32, y: i32) -> bool {
        let Some(target) = self.image.pixel(x, y) else {
            return false;
        };
        if target == self.primary {
            return false;
        }
        let width = self.image.width as i32;
        let height = self.image.height as i32;
        let mut visited = vec![false; (width * height) as usize];
        let mut stack = vec![(x, y)];
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (x, y, x, y);
        while let Some((seed_x, seed_y)) = stack.pop() {
            let seed_index = (seed_y * width + seed_x) as usize;
            if visited[seed_index] {
                continue;
            }
            let mut left = seed_x;
            while left >= 0
                && !visited[(seed_y * width + left) as usize]
                && self.image.pixel(left, seed_y) == Some(target)
            {
                left -= 1;
            }
            left += 1;
            let mut right = seed_x;
            while right < width
                && !visited[(seed_y * width + right) as usize]
                && self.image.pixel(right, seed_y) == Some(target)
            {
                right += 1;
            }
            right -= 1;
            for scan_x in left..=right {
                visited[(seed_y * width + scan_x) as usize] = true;
                min_x = min_x.min(scan_x);
                max_x = max_x.max(scan_x);
                min_y = min_y.min(seed_y);
                max_y = max_y.max(seed_y);
            }
            for next_y in [seed_y - 1, seed_y + 1] {
                if next_y < 0 || next_y >= height {
                    continue;
                }
                let mut scan_x = left;
                while scan_x <= right {
                    let index = (next_y * width + scan_x) as usize;
                    if !visited[index] && self.image.pixel(scan_x, next_y) == Some(target) {
                        stack.push((scan_x, next_y));
                        while scan_x <= right
                            && !visited[(next_y * width + scan_x) as usize]
                            && self.image.pixel(scan_x, next_y) == Some(target)
                        {
                            scan_x += 1;
                        }
                    } else {
                        scan_x += 1;
                    }
                }
            }
        }
        // Every visited pixel matches `target`, so the patch is dense over the
        // filled bounding box: filled pixels change target -> primary, and the
        // remaining pixels in the box are unchanged.
        let rect_x = min_x as u32;
        let rect_y = min_y as u32;
        let rect_width = (max_x - min_x + 1) as u32;
        let rect_height = (max_y - min_y + 1) as u32;
        let color = self.primary;
        let mut before = Vec::with_capacity((rect_width * rect_height) as usize * 4);
        let mut after = Vec::with_capacity(before.capacity());
        for row in 0..rect_height {
            let py = rect_y as i32 + row as i32;
            for column in 0..rect_width {
                let px = rect_x as i32 + column as i32;
                let index = (py * width + px) as usize;
                if visited[index] {
                    before.extend_from_slice(&target);
                    after.extend_from_slice(&color);
                } else {
                    let value = self.image.pixel_at(index);
                    before.extend_from_slice(&value);
                    after.extend_from_slice(&value);
                }
            }
        }
        self.history.push_pixel(PixelPatch {
            x: rect_x,
            y: rect_y,
            width: rect_width,
            height: rect_height,
            before,
            after,
        });
        for (index, filled) in visited.iter().enumerate() {
            if *filled {
                self.image.set_pixel_at(index, color);
            }
        }
        self.dirty = true;
        true
    }

    fn commit(&mut self, stroke: Stroke) -> Option<DirtyRect> {
        let (min_x, min_y, max_x, max_y) = stroke.bounds()?;
        if stroke.before.is_empty() {
            return None;
        }
        let rect = clamp_rect(&self.image, min_x, min_y, max_x, max_y);
        let width = rect.width as usize;
        let height = rect.height as usize;
        let mut before = Vec::with_capacity(width * height * 4);
        let mut after = Vec::with_capacity(width * height * 4);
        for row in 0..height {
            let y = rect.y as usize + row;
            for column in 0..width {
                let x = rect.x as usize + column;
                let index = y * self.image.width as usize + x;
                let original = stroke
                    .before
                    .get(&index)
                    .copied()
                    .unwrap_or_else(|| self.image.pixel_at(index));
                before.extend_from_slice(&original);
                after.extend_from_slice(&self.image.pixel_at(index));
            }
        }
        self.history.push_pixel(PixelPatch {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            before,
            after,
        });
        Some(rect)
    }
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), PaintError> {
    if width == 0 || height == 0 {
        return Err(PaintError::InvalidDimensions { width, height });
    }
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err(PaintError::TooLarge { width, height });
    }
    Ok(())
}

fn io_error(error: std::io::Error) -> PaintError {
    PaintError::Io(error.to_string())
}

/// Sibling temp path used for atomic commits: `<file name>.tmp`, so the
/// rename that publishes the file stays in the same directory
/// (PERSIST-002, B-516).
fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Runs an encoder against a sibling `.tmp` file and renames it over `path`
/// only once the encode succeeded, so a failure or panic mid-encode can
/// never corrupt an existing file (PERSIST-002, B-516). The temp file is
/// cleaned up on every failure path.
fn write_encoded(
    path: &Path,
    encode: impl FnOnce(File) -> Result<(), PaintError>,
) -> Result<(), PaintError> {
    let temporary = temp_sibling(path);
    let file = File::create(&temporary).map_err(io_error)?;
    if let Err(error) = encode(file) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    match fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temporary);
            Err(io_error(error))
        }
    }
}

fn clamp_rect(image: &Rgba8Image, min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> DirtyRect {
    let x = min_x.max(0).min(image.width as i32 - 1) as u32;
    let y = min_y.max(0).min(image.height as i32 - 1) as u32;
    let right = max_x.max(0).min(image.width as i32 - 1) as u32;
    let bottom = max_y.max(0).min(image.height as i32 - 1) as u32;
    DirtyRect {
        x,
        y,
        width: right.saturating_sub(x) + 1,
        height: bottom.saturating_sub(y) + 1,
    }
}

fn write_rect(image: &mut Rgba8Image, x: u32, y: u32, width: u32, height: u32, data: &[u8]) {
    let stride = image.width as usize;
    for row in 0..height as usize {
        let source = row * width as usize * 4;
        let destination = ((y as usize + row) * stride + x as usize) * 4;
        let length = width as usize * 4;
        image.pixels[destination..destination + length]
            .copy_from_slice(&data[source..source + length]);
    }
}

/// Writes a pixel if it changed, capturing the original for history/preview.
fn put_pixel(
    image: &mut Rgba8Image,
    stroke: &mut Stroke,
    x: i32,
    y: i32,
    rgba: Rgba,
    track_preview: bool,
) -> bool {
    let Some(index) = image.index_of(x, y) else {
        return false;
    };
    let current = image.pixel_at(index);
    if current == rgba {
        return false;
    }
    stroke.before.entry(index).or_insert(current);
    image.set_pixel_at(index, rgba);
    stroke.note(x, y);
    if track_preview {
        stroke.preview.push(index);
    }
    true
}

/// Integer disc offsets for a brush diameter (odd sizes are centered).
fn brush_offsets(size: u32) -> Vec<(i32, i32)> {
    let diameter = size.clamp(1, MAX_BRUSH_SIZE) as i32;
    let extent = diameter - 1;
    let mut offsets = Vec::new();
    for step_y in 0..diameter {
        for step_x in 0..diameter {
            let doubled_x = 2 * step_x - extent;
            let doubled_y = 2 * step_y - extent;
            if doubled_x * doubled_x + doubled_y * doubled_y <= extent * extent {
                offsets.push((step_x - extent / 2, step_y - extent / 2));
            }
        }
    }
    offsets
}

fn stamp(
    image: &mut Rgba8Image,
    stroke: &mut Stroke,
    center_x: i32,
    center_y: i32,
    size: u32,
    color: Rgba,
    track_preview: bool,
) -> bool {
    let mut changed = false;
    for (offset_x, offset_y) in brush_offsets(size) {
        changed |= put_pixel(
            image,
            stroke,
            center_x + offset_x,
            center_y + offset_y,
            color,
            track_preview,
        );
    }
    changed
}

fn restore_preview(image: &mut Rgba8Image, stroke: &mut Stroke) -> bool {
    let mut changed = false;
    for index in stroke.preview.drain(..) {
        if let Some(original) = stroke.before.get(&index).copied() {
            changed |= image.set_pixel_at(index, original);
        }
    }
    changed
}

fn line_points(from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
    let (mut x, mut y) = from;
    let (target_x, target_y) = to;
    let delta_x = (target_x - x).abs();
    let delta_y = -(target_y - y).abs();
    let step_x = if x < target_x { 1 } else { -1 };
    let step_y = if y < target_y { 1 } else { -1 };
    let mut error = delta_x + delta_y;
    let mut points = Vec::with_capacity((delta_x.max(-delta_y) + 1) as usize);
    loop {
        points.push((x, y));
        if x == target_x && y == target_y {
            break;
        }
        let doubled = 2 * error;
        if doubled >= delta_y {
            error += delta_y;
            x += step_x;
        }
        if doubled <= delta_x {
            error += delta_x;
            y += step_y;
        }
    }
    points
}

fn draw_line(
    image: &mut Rgba8Image,
    stroke: &mut Stroke,
    from: (i32, i32),
    to: (i32, i32),
    size: u32,
    color: Rgba,
) -> bool {
    let mut changed = false;
    for (x, y) in line_points(from, to) {
        changed |= stamp(image, stroke, x, y, size, color, true);
    }
    changed
}

fn draw_rectangle(
    image: &mut Rgba8Image,
    stroke: &mut Stroke,
    from: (i32, i32),
    to: (i32, i32),
    size: u32,
    color: Rgba,
    filled: bool,
) -> bool {
    let left = from.0.min(to.0);
    let right = from.0.max(to.0);
    let top = from.1.min(to.1);
    let bottom = from.1.max(to.1);
    let mut changed = false;
    if filled {
        for y in top..=bottom {
            for x in left..=right {
                changed |= put_pixel(image, stroke, x, y, color, true);
            }
        }
    } else {
        for x in left..=right {
            changed |= stamp(image, stroke, x, top, size, color, true);
            changed |= stamp(image, stroke, x, bottom, size, color, true);
        }
        for y in top..=bottom {
            changed |= stamp(image, stroke, left, y, size, color, true);
            changed |= stamp(image, stroke, right, y, size, color, true);
        }
    }
    changed
}

fn draw_ellipse(
    image: &mut Rgba8Image,
    stroke: &mut Stroke,
    from: (i32, i32),
    to: (i32, i32),
    size: u32,
    color: Rgba,
    filled: bool,
) -> bool {
    let left = from.0.min(to.0);
    let right = from.0.max(to.0);
    let top = from.1.min(to.1);
    let bottom = from.1.max(to.1);
    let doubled_radius_x = (right - left) as i64;
    let doubled_radius_y = (bottom - top) as i64;
    if doubled_radius_x == 0 || doubled_radius_y == 0 {
        return draw_line(image, stroke, (left, top), (right, bottom), size, color);
    }
    let center_x = left + right;
    let center_y = top + bottom;
    let mut changed = false;
    let inside = |x: i32, y: i32| -> bool {
        let doubled_x = (2 * x - center_x) as i64;
        let doubled_y = (2 * y - center_y) as i64;
        doubled_x * doubled_x * doubled_radius_y * doubled_radius_y
            + doubled_y * doubled_y * doubled_radius_x * doubled_radius_x
            <= doubled_radius_x * doubled_radius_x * doubled_radius_y * doubled_radius_y
    };
    for y in top..=bottom {
        for x in left..=right {
            if !inside(x, y) {
                continue;
            }
            if filled {
                changed |= put_pixel(image, stroke, x, y, color, true);
            } else {
                let boundary = !inside(x - 1, y)
                    || !inside(x + 1, y)
                    || !inside(x, y - 1)
                    || !inside(x, y + 1);
                if boundary {
                    changed |= stamp(image, stroke, x, y, size, color, true);
                }
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("native_gui_drawing_board_core_{nanos}_{name}"))
    }

    fn red() -> Rgba {
        [220, 30, 30, 255]
    }

    #[test]
    fn new_document_is_white_and_clean() {
        let doc = PaintDocument::new(32, 24).expect("new document");
        assert_eq!(doc.pixel(0, 0), Some(WHITE));
        assert_eq!(doc.pixel(31, 23), Some(WHITE));
        assert!(!doc.dirty());
        assert!(!doc.can_undo());
        assert_eq!(doc.width(), 32);
        assert_eq!(doc.height(), 24);
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        assert!(matches!(
            PaintDocument::new(0, 10),
            Err(PaintError::InvalidDimensions { .. })
        ));
        assert!(matches!(
            PaintDocument::new(MAX_DIMENSION + 1, 1),
            Err(PaintError::TooLarge { .. })
        ));
    }

    #[test]
    fn raw_buffer_size_is_validated() {
        assert!(matches!(
            Rgba8Image::from_pixels(2, 2, vec![0; 15]),
            Err(PaintError::BufferSize {
                expected: 16,
                actual: 15
            })
        ));
    }

    #[test]
    fn pencil_draws_a_connected_segment() {
        let mut doc = PaintDocument::new(32, 16).expect("doc");
        doc.set_primary(red());
        assert_eq!(doc.begin_stroke(2, 5), StrokeOutcome::Started);
        assert!(doc.stroke_to(12, 5));
        let rect = doc.end_stroke().expect("commit");
        assert_eq!(
            rect,
            DirtyRect {
                x: 2,
                y: 5,
                width: 11,
                height: 1
            }
        );
        for x in 2..=12 {
            assert_eq!(doc.pixel(x, 5), Some(red()), "pixel {x} painted");
        }
        assert!(doc.dirty());
        assert_eq!(doc.undo_depth(), 1);
    }

    #[test]
    fn diagonal_segment_has_no_gaps() {
        let mut doc = PaintDocument::new(32, 32).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(3, 4);
        doc.stroke_to(13, 14);
        doc.end_stroke().expect("commit");
        let painted: Vec<(i32, i32)> = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y)))
            .filter(|(x, y)| doc.pixel(*x, *y) == Some(red()))
            .collect();
        assert!(painted.len() >= 11, "at least one pixel per step");
        for window in painted.windows(2) {
            let (x0, y0) = window[0];
            let (x1, y1) = window[1];
            assert!(
                (x1 - x0).abs() <= 1 && (y1 - y0).abs() <= 1,
                "consecutive painted pixels must touch: {window:?}"
            );
        }
    }

    #[test]
    fn brush_size_widens_the_stroke_as_a_disc() {
        let mut doc = PaintDocument::new(32, 32).expect("doc");
        doc.set_primary(red());
        doc.set_brush_size(3);
        doc.begin_stroke(16, 16);
        doc.end_stroke().expect("commit");
        for (x, y) in [(16, 16), (15, 16), (17, 16), (16, 15), (16, 17)] {
            assert_eq!(doc.pixel(x, y), Some(red()), "disc includes ({x},{y})");
        }
        assert_eq!(doc.pixel(15, 15), Some(WHITE), "disc excludes corners");
    }

    #[test]
    fn eraser_writes_transparency() {
        let mut doc = PaintDocument::new(32, 32).expect("doc");
        doc.set_primary(red());
        doc.set_brush_size(5);
        doc.begin_stroke(16, 16);
        doc.end_stroke();
        doc.set_tool(PaintTool::Eraser);
        doc.set_brush_size(3);
        doc.begin_stroke(16, 16);
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(16, 16), Some(TRANSPARENT));
        assert_eq!(doc.pixel(16, 16).map(|px| px[3]), Some(0));
    }

    #[test]
    fn line_preview_equals_the_committed_shape() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Line);
        doc.begin_stroke(4, 4);
        doc.stroke_to(30, 20);
        let preview: Vec<(i32, i32)> = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|(x, y)| doc.pixel(*x, *y) == Some(red()))
            .collect();
        assert!(preview.len() > 20, "preview drew the line");
        doc.end_stroke().expect("commit");
        let committed: Vec<(i32, i32)> = (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|(x, y)| doc.pixel(*x, *y) == Some(red()))
            .collect();
        assert_eq!(preview, committed, "commit must match the preview exactly");
    }

    #[test]
    fn moving_a_shape_restores_the_previous_preview() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Rectangle);
        doc.begin_stroke(5, 5);
        doc.stroke_to(30, 30);
        assert_eq!(doc.pixel(30, 5), Some(red()), "first preview corner");
        doc.stroke_to(20, 20);
        assert_eq!(
            doc.pixel(30, 5),
            Some(WHITE),
            "old preview pixels are restored"
        );
        assert_eq!(doc.pixel(20, 5), Some(red()), "new preview corner");
    }

    #[test]
    fn rectangle_outline_keeps_the_center_hollow() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Rectangle);
        doc.begin_stroke(10, 10);
        doc.stroke_to(25, 22);
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(10, 15), Some(red()));
        assert_eq!(doc.pixel(25, 20), Some(red()));
        assert_eq!(doc.pixel(17, 16), Some(WHITE));
    }

    #[test]
    fn filled_rectangle_covers_the_interior() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Rectangle);
        doc.set_shape_filled(true);
        doc.begin_stroke(10, 10);
        doc.stroke_to(20, 18);
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(15, 14), Some(red()));
    }

    #[test]
    fn ellipse_touches_its_extremes_and_stays_hollow() {
        let mut doc = PaintDocument::new(50, 50).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Ellipse);
        doc.begin_stroke(10, 12);
        doc.stroke_to(40, 30);
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(25, 12), Some(red()), "top extreme");
        assert_eq!(doc.pixel(25, 30), Some(red()), "bottom extreme");
        assert_eq!(doc.pixel(10, 21), Some(red()), "left extreme");
        assert_eq!(doc.pixel(40, 21), Some(red()), "right extreme");
        assert_eq!(doc.pixel(25, 21), Some(WHITE), "center hollow");
    }

    #[test]
    fn escape_cancels_a_shape_preview_without_history() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Rectangle);
        doc.begin_stroke(5, 5);
        doc.stroke_to(25, 25);
        let rect = doc.cancel_stroke().expect("cancel");
        assert!(rect.width > 0);
        assert_eq!(doc.pixel(5, 5), Some(WHITE));
        assert!(!doc.dirty());
        assert_eq!(doc.undo_depth(), 0);
    }

    #[test]
    fn flood_fill_respects_enclosed_boundaries() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.set_primary([0, 0, 0, 255]);
        doc.set_tool(PaintTool::Rectangle);
        doc.begin_stroke(8, 8);
        doc.stroke_to(30, 30);
        doc.end_stroke().expect("border");
        doc.set_tool(PaintTool::FloodFill);
        doc.set_primary([40, 90, 220, 255]);
        assert_eq!(doc.begin_stroke(20, 20), StrokeOutcome::Committed);
        assert_eq!(doc.pixel(20, 20), Some([40, 90, 220, 255]));
        assert_eq!(doc.pixel(35, 35), Some(WHITE), "outside the barrier");
        assert_eq!(doc.pixel(5, 5), Some(WHITE), "other side of the barrier");
    }

    #[test]
    fn flood_fill_noop_when_the_region_already_matches() {
        let mut doc = PaintDocument::new(20, 20).expect("doc");
        doc.set_primary(WHITE);
        doc.set_tool(PaintTool::FloodFill);
        let undo_before = doc.undo_depth();
        assert_eq!(doc.begin_stroke(10, 10), StrokeOutcome::NoOp);
        assert_eq!(doc.undo_depth(), undo_before);
        assert!(!doc.dirty());
    }

    #[test]
    fn flood_fill_handles_a_large_region_without_recursion() {
        let mut doc = PaintDocument::new(2000, 2000).expect("doc");
        doc.set_primary([10, 10, 10, 255]);
        doc.set_tool(PaintTool::FloodFill);
        assert_eq!(doc.begin_stroke(1000, 1000), StrokeOutcome::Committed);
        assert_eq!(doc.pixel(0, 0), Some([10, 10, 10, 255]));
        assert_eq!(doc.pixel(1999, 1999), Some([10, 10, 10, 255]));
    }

    #[test]
    fn eyedropper_samples_and_does_not_modify() {
        let mut doc = PaintDocument::new(20, 20).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(5, 5);
        doc.end_stroke();
        doc.set_tool(PaintTool::Eyedropper);
        doc.set_primary([1, 2, 3, 255]);
        assert_eq!(doc.begin_stroke(5, 5), StrokeOutcome::Picked(red()));
        assert_eq!(doc.primary(), red());
        assert_eq!(doc.undo_depth(), 1, "no history entry for picking");
        assert_eq!(doc.pixel(5, 5), Some(red()));
    }

    #[test]
    fn undo_restores_and_redo_reapplies_exact_pixels() {
        let mut doc = PaintDocument::new(30, 30).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(10, 10);
        doc.stroke_to(20, 10);
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(15, 10), Some(red()));
        let undo_rect = doc.undo().expect("undo");
        assert_eq!(undo_rect.width, 11);
        assert_eq!(doc.pixel(15, 10), Some(WHITE));
        assert!(doc.can_redo());
        doc.redo().expect("redo");
        assert_eq!(doc.pixel(15, 10), Some(red()));
    }

    #[test]
    fn a_new_edit_clears_the_redo_stack() {
        let mut doc = PaintDocument::new(30, 30).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(5, 5);
        doc.end_stroke();
        doc.undo().expect("undo");
        assert!(doc.can_redo());
        doc.begin_stroke(15, 15);
        doc.end_stroke();
        assert!(!doc.can_redo());
    }

    #[test]
    fn history_eviction_respects_the_byte_cap() {
        let mut doc = PaintDocument::with_history_capacity(64, 64, 1).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(10, 10);
        doc.end_stroke().expect("first stroke");
        doc.begin_stroke(20, 20);
        doc.end_stroke().expect("second stroke");
        assert_eq!(doc.undo_depth(), 1, "oldest patch evicted");
        doc.undo().expect("second stroke is undoable");
        assert_eq!(doc.pixel(20, 20), Some(WHITE));
        assert_eq!(doc.pixel(10, 10), Some(red()), "first stroke survived");
        assert!(!doc.can_undo(), "first stroke was evicted from history");
    }

    #[test]
    fn clear_is_one_undoable_operation_and_noop_on_white() {
        let mut doc = PaintDocument::new(24, 24).expect("doc");
        assert!(doc.clear().is_none(), "white canvas needs no clear");
        doc.set_primary(red());
        doc.set_brush_size(6);
        doc.begin_stroke(12, 12);
        doc.end_stroke();
        let rect = doc.clear().expect("clear");
        assert_eq!(rect.width, 24);
        assert_eq!(doc.pixel(12, 12), Some(WHITE));
        doc.undo().expect("undo clear");
        assert_eq!(doc.pixel(12, 12), Some(red()));
    }

    #[test]
    fn strokes_clip_at_canvas_edges_without_panicking() {
        let mut doc = PaintDocument::new(16, 16).expect("doc");
        doc.set_primary(red());
        assert_eq!(doc.begin_stroke(-50, -50), StrokeOutcome::Started);
        assert!(doc.stroke_to(8, 8));
        doc.end_stroke().expect("commit");
        assert_eq!(doc.pixel(8, 8), Some(red()));
        let rect = doc.cancel_stroke();
        assert!(rect.is_none(), "no stroke left to cancel");
    }

    #[test]
    fn stroke_calls_outside_a_session_are_ignored() {
        let mut doc = PaintDocument::new(16, 16).expect("doc");
        assert!(!doc.stroke_to(5, 5));
        assert!(doc.end_stroke().is_none());
        doc.begin_stroke(5, 5);
        assert_eq!(doc.begin_stroke(6, 6), StrokeOutcome::Busy);
        doc.cancel_stroke();
    }

    #[test]
    fn png_round_trip_preserves_alpha_and_dirty_flags() {
        let path = temp_path("roundtrip.png");
        let mut doc = PaintDocument::new(24, 24).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(5, 5);
        doc.end_stroke();
        doc.set_tool(PaintTool::Eraser);
        doc.begin_stroke(10, 10);
        doc.end_stroke();
        assert!(doc.dirty());
        doc.save_png(&path).expect("save");
        assert!(!doc.dirty());

        let reopened = PaintDocument::open(&path).expect("reopen");
        assert_eq!(reopened.pixel(5, 5), Some(red()));
        assert_eq!(reopened.pixel(10, 10), Some(TRANSPARENT));
        assert!(!reopened.dirty());
        assert_eq!(reopened.path(), Some(path.as_path()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jpeg_export_flattens_transparency_onto_white() {
        let path = temp_path("flatten.jpg");
        let mut doc = PaintDocument::new(32, 32).expect("doc");
        doc.set_primary(red());
        doc.set_brush_size(20);
        doc.begin_stroke(16, 16);
        doc.end_stroke();
        doc.set_tool(PaintTool::Eraser);
        doc.begin_stroke(0, 0);
        doc.end_stroke();
        doc.save_jpeg(&path, 90).expect("save jpeg");

        let reopened = Rgba8Image::open(&path).expect("reopen jpeg");
        let corner = reopened.pixel(1, 1).expect("pixel");
        assert_eq!(corner[3], 255, "jpeg has no alpha");
        assert!(
            corner[..3].iter().all(|channel| *channel >= 200),
            "transparent pixels become white, got {corner:?}"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// PERSIST-002 (B-516): a failed encode/write must leave the pre-existing
    /// file intact and keep the document dirty and on its old target.
    #[test]
    fn failed_save_preserves_the_existing_file_and_dirty_state() {
        let path = temp_path("atomic.png");
        let mut doc = PaintDocument::new(16, 16).expect("doc");
        doc.set_primary(red());
        doc.save_png(&path).expect("initial save");
        assert!(!doc.dirty());

        doc.begin_stroke(3, 3);
        doc.end_stroke();
        assert!(doc.dirty());

        // Block the atomic temp slot with a directory so the encode fails
        // before the rename could touch the target.
        let temporary = temp_sibling(&path);
        std::fs::create_dir(&temporary).unwrap();
        assert!(doc.save_png(&path).is_err());
        assert!(doc.dirty(), "a failed save must stay dirty");
        assert_eq!(doc.path(), Some(path.as_path()));

        // The target still decodes to the original blank canvas.
        let reopened = PaintDocument::open(&path).expect("target intact");
        assert_eq!(reopened.pixel(3, 3), Some(WHITE));

        std::fs::remove_dir(&temporary).unwrap();
        doc.save_png(&path).expect("second save succeeds");
        assert!(!doc.dirty());
        assert!(
            !temporary.exists(),
            "no temp file survives a successful save"
        );
        let reopened = PaintDocument::open(&path).expect("reopen edited");
        assert_eq!(reopened.pixel(3, 3), Some(red()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn malformed_input_returns_typed_errors() {
        assert!(matches!(
            Rgba8Image::decode_bytes(b"definitely not an image"),
            Err(PaintError::Decode(_))
        ));
        let missing = temp_path("missing.png");
        assert!(PaintDocument::open(&missing).is_err());
    }

    #[test]
    fn edited_file_reopens_with_the_edits_persisted() {
        let fixture = temp_path("fixture.png");
        let edited = temp_path("edited.png");
        let base = Rgba8Image::new_filled(40, 30, [200, 220, 255, 255]).expect("fixture image");
        base.save_png(&fixture).expect("write fixture");

        let mut doc = PaintDocument::open(&fixture).expect("open fixture");
        assert_eq!(doc.pixel(0, 0), Some([200, 220, 255, 255]));
        doc.set_primary(red());
        doc.set_tool(PaintTool::Line);
        doc.begin_stroke(5, 5);
        doc.stroke_to(30, 20);
        doc.end_stroke().expect("draw line");
        doc.save_png(&edited).expect("save edited");

        let reopened = PaintDocument::open(&edited).expect("reopen edited");
        assert_eq!(reopened.pixel(30, 20), Some(red()), "edit persisted");
        assert_eq!(
            reopened.pixel(39, 0),
            Some([200, 220, 255, 255]),
            "background preserved"
        );
        let _ = std::fs::remove_file(&fixture);
        let _ = std::fs::remove_file(&edited);
    }

    #[test]
    fn selection_rect_constructors_and_properties() {
        let r1 = SelectionRect::new(5, 10, 20, 30);
        assert_eq!(r1.x, 5);
        assert_eq!(r1.y, 10);
        assert_eq!(r1.width, 20);
        assert_eq!(r1.height, 30);
        assert_eq!(r1.right(), 24);
        assert_eq!(r1.bottom(), 39);
        assert_eq!(r1.area(), 600);
        assert!(!r1.is_empty());
        assert!(r1.contains(5, 10));
        assert!(r1.contains(24, 39));
        assert!(!r1.contains(25, 39));
        assert!(!r1.contains(5, 40));
        assert!(!r1.contains(4, 10));
        assert!(!r1.contains(5, 9));

        // Normalized from inverted drag points
        let r2 = SelectionRect::from_points((25, 40), (5, 10));
        assert_eq!(r2.x, 5);
        assert_eq!(r2.y, 10);
        assert_eq!(r2.width, 21);
        assert_eq!(r2.height, 31);

        // Single pixel selection
        let r3 = SelectionRect::from_points((7, 7), (7, 7));
        assert_eq!(r3.x, 7);
        assert_eq!(r3.y, 7);
        assert_eq!(r3.width, 1);
        assert_eq!(r3.height, 1);
        assert_eq!(r3.area(), 1);

        // Translation
        let r4 = r1.translate(10, -5);
        assert_eq!(r4, SelectionRect::new(15, 5, 20, 30));
    }

    #[test]
    fn selection_rect_clamping() {
        // Entirely within canvas
        let r1 = SelectionRect::new(10, 10, 20, 20);
        assert_eq!(
            r1.clamp_to(50, 50),
            Some(SelectionRect::new(10, 10, 20, 20))
        );

        // Negative coordinates (top-left outside)
        let r2 = SelectionRect::new(-5, -10, 20, 30);
        assert_eq!(r2.clamp_to(50, 50), Some(SelectionRect::new(0, 0, 15, 20)));

        // Exceeding bottom-right
        let r3 = SelectionRect::new(40, 40, 30, 30);
        assert_eq!(
            r3.clamp_to(50, 50),
            Some(SelectionRect::new(40, 40, 10, 10))
        );

        // Spanning across entire canvas and beyond
        let r4 = SelectionRect::new(-10, -10, 100, 100);
        assert_eq!(r4.clamp_to(50, 50), Some(SelectionRect::new(0, 0, 50, 50)));

        // Completely outside canvas (right)
        let r5 = SelectionRect::new(60, 10, 20, 20);
        assert_eq!(r5.clamp_to(50, 50), None);

        // Completely outside canvas (top)
        let r6 = SelectionRect::new(10, -50, 20, 20);
        assert_eq!(r6.clamp_to(50, 50), None);
    }

    #[test]
    fn selection_state_machine_transitions() {
        let mut doc = PaintDocument::new(60, 60).expect("doc");
        assert_eq!(*doc.selection(), SelectionState::None);
        assert!(!doc.selection().is_active());
        assert!(!doc.selection().has_selection());

        // Begin defining
        doc.begin_selection(10, 15);
        assert!(matches!(doc.selection(), SelectionState::Defining { .. }));
        assert!(doc.selection().is_active());
        assert!(doc.selection().is_defining());
        assert_eq!(
            doc.selection().rect(),
            Some(SelectionRect::new(10, 15, 1, 1))
        );

        // Update defining
        doc.update_selection(30, 35);
        assert_eq!(
            doc.selection().rect(),
            Some(SelectionRect::new(10, 15, 21, 21))
        );

        // End selection -> Selected
        let selected_rect = doc.end_selection().expect("selected rect");
        assert_eq!(selected_rect, SelectionRect::new(10, 15, 21, 21));
        assert!(doc.selection().is_selected());
        assert!(doc.selection().has_selection());

        // Deselect -> None
        doc.deselect();
        assert_eq!(*doc.selection(), SelectionState::None);
    }

    #[test]
    fn canvas_crop_to_selection_updates_dimensions_and_pixels() {
        let mut doc = PaintDocument::new(50, 40).expect("doc");
        doc.set_primary(red());
        doc.set_tool(PaintTool::Rectangle);
        doc.set_shape_filled(true);
        doc.begin_stroke(10, 10);
        doc.stroke_to(29, 24);
        doc.end_stroke().expect("draw red rect");

        assert_eq!(doc.pixel(15, 15), Some(red()));
        assert_eq!(doc.pixel(5, 5), Some(WHITE));

        // Select a 20x15 sub-rectangle inside the red area
        doc.select_rect(SelectionRect::new(10, 10, 20, 15));
        assert!(doc.selection().is_selected());

        // Crop canvas to selection
        let dirty = doc.crop().expect("crop");
        assert_eq!(dirty.width, 20);
        assert_eq!(dirty.height, 15);
        assert_eq!(doc.width(), 20);
        assert_eq!(doc.height(), 15);
        assert_eq!(*doc.selection(), SelectionState::None);
        assert!(doc.dirty());

        // All pixels inside the cropped region should be red
        for y in 0..15 {
            for x in 0..20 {
                assert_eq!(doc.pixel(x, y), Some(red()), "pixel ({x}, {y}) is red");
            }
        }
    }

    #[test]
    fn canvas_crop_undo_and_redo() {
        let mut doc = PaintDocument::new(60, 40).expect("doc");
        doc.set_primary(red());
        doc.begin_stroke(5, 5);
        doc.stroke_to(15, 5);
        doc.end_stroke();

        let initial_undo = doc.undo_depth();

        // Crop to 30x20
        let crop_rect = SelectionRect::new(0, 0, 30, 20);
        doc.select_rect(crop_rect);
        doc.crop().expect("crop");

        assert_eq!(doc.width(), 30);
        assert_eq!(doc.height(), 20);
        assert_eq!(doc.undo_depth(), initial_undo + 1);
        assert!(doc.can_undo());

        // Undo crop -> restores 60x40
        let undo_dirty = doc.undo().expect("undo crop");
        assert_eq!(undo_dirty.width, 60);
        assert_eq!(undo_dirty.height, 40);
        assert_eq!(doc.width(), 60);
        assert_eq!(doc.height(), 40);
        assert_eq!(doc.pixel(10, 5), Some(red()));
        assert_eq!(doc.pixel(55, 35), Some(WHITE));
        assert!(doc.can_redo());

        // Redo crop -> 30x20 again
        let redo_dirty = doc.redo().expect("redo crop");
        assert_eq!(redo_dirty.width, 30);
        assert_eq!(redo_dirty.height, 20);
        assert_eq!(doc.width(), 30);
        assert_eq!(doc.height(), 20);
        assert_eq!(doc.pixel(10, 5), Some(red()));
    }

    #[test]
    fn canvas_crop_error_handling() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        // No selection active
        assert_eq!(doc.crop(), Err(PaintError::NoSelection));

        // Invalid / out-of-bounds rect
        let out_of_bounds = SelectionRect::new(100, 100, 20, 20);
        assert!(matches!(
            doc.crop_to_rect(out_of_bounds),
            Err(PaintError::InvalidDimensions { .. })
        ));

        // Zero-size rect
        let zero_size = SelectionRect::new(5, 5, 0, 0);
        assert!(matches!(
            doc.crop_to_rect(zero_size),
            Err(PaintError::InvalidDimensions { .. })
        ));
    }

    #[test]
    fn floating_selection_lift_move_and_commit() {
        let mut doc = PaintDocument::new(50, 50).expect("doc");
        doc.set_primary(red());
        doc.set_brush_size(1);
        // Paint a 4x4 red square at (10, 10)
        for y in 10..14 {
            for x in 10..14 {
                doc.image.set_pixel(x, y, red());
            }
        }
        assert_eq!(doc.pixel(10, 10), Some(red()));

        // Select the 4x4 square
        doc.select_rect(SelectionRect::new(10, 10, 4, 4));

        // Lift into floating state
        let lift_dirty = doc.lift_selection().expect("lift").expect("lift rect");
        assert_eq!(lift_dirty.width, 4);
        assert!(doc.selection().is_floating());
        // Canvas under lifted region is erased to white
        assert_eq!(doc.pixel(10, 10), Some(WHITE));
        assert_eq!(doc.pixel(13, 13), Some(WHITE));

        // Move floating layer by +20, +15 -> now at (30, 25)
        assert!(doc.move_floating_selection(20, 15));
        assert_eq!(
            doc.selection().rect(),
            Some(SelectionRect::new(30, 25, 4, 4))
        );

        // Commit floating layer to canvas
        let commit_dirty = doc
            .commit_floating_selection()
            .expect("commit")
            .expect("commit rect");
        assert_eq!(commit_dirty.x, 30);
        assert_eq!(commit_dirty.y, 25);
        assert_eq!(commit_dirty.width, 4);
        assert_eq!(commit_dirty.height, 4);

        // Verify destination has the red square
        for y in 25..29 {
            for x in 30..34 {
                assert_eq!(doc.pixel(x, y), Some(red()), "moved pixel ({x}, {y})");
            }
        }
        // Verify source is still white
        assert_eq!(doc.pixel(10, 10), Some(WHITE));

        // Undo commit
        doc.undo().expect("undo commit");
        assert_eq!(doc.pixel(30, 25), Some(WHITE));

        // Undo lift -> restores original red square at (10, 10)
        doc.undo().expect("undo lift");
        assert_eq!(doc.pixel(10, 10), Some(red()));
    }

    #[test]
    fn floating_selection_cancel_restores_original_canvas() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        doc.image.set_pixel(10, 10, red());
        let undo_before = doc.undo_depth();

        doc.select_rect(SelectionRect::new(10, 10, 1, 1));
        doc.lift_selection().expect("lift");
        assert_eq!(doc.pixel(10, 10), Some(WHITE));

        doc.move_floating_selection(5, 5);
        doc.cancel_selection();

        assert_eq!(doc.pixel(10, 10), Some(red()), "original pixel restored");
        assert_eq!(*doc.selection(), SelectionState::None);
        assert_eq!(doc.undo_depth(), undo_before, "lift patch popped on cancel");
    }

    #[test]
    fn delete_selection_clears_region_to_white() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        for y in 5..15 {
            for x in 5..15 {
                doc.image.set_pixel(x, y, red());
            }
        }
        assert_eq!(doc.pixel(8, 8), Some(red()));

        doc.select_rect(SelectionRect::new(5, 5, 10, 10));
        let dirty = doc.delete_selection().expect("delete").expect("dirty");
        assert_eq!(dirty.width, 10);
        assert_eq!(dirty.height, 10);
        assert_eq!(doc.pixel(8, 8), Some(WHITE));

        // Undo delete restores red
        doc.undo().expect("undo delete");
        assert_eq!(doc.pixel(8, 8), Some(red()));
    }

    #[test]
    fn crop_commits_floating_selection_before_cropping() {
        let mut doc = PaintDocument::new(60, 60).expect("doc");
        doc.image.set_pixel(10, 10, red());

        doc.select_rect(SelectionRect::new(10, 10, 1, 1));
        doc.lift_selection().expect("lift");
        doc.move_floating_selection(15, 15); // moves to (25, 25)

        // Crop to 40x40 area including (25, 25)
        doc.crop_to_rect(SelectionRect::new(0, 0, 40, 40))
            .expect("crop");
        assert_eq!(doc.width(), 40);
        assert_eq!(doc.height(), 40);
        assert_eq!(
            doc.pixel(25, 25),
            Some(red()),
            "floating pixel baked before crop"
        );
    }

    #[test]
    fn select_tool_integrated_into_stroke_workflow() {
        let mut doc = PaintDocument::new(50, 50).expect("doc");
        doc.set_tool(PaintTool::Select);
        assert_eq!(doc.tool().label(), "Select");
        assert!(PaintTool::all().contains(&PaintTool::Select));

        assert_eq!(doc.begin_stroke(10, 10), StrokeOutcome::Started);
        assert!(doc.stroke_to(30, 25));
        let dirty = doc.end_stroke().expect("commit selection");
        assert_eq!(dirty.x, 10);
        assert_eq!(dirty.y, 10);
        assert_eq!(dirty.width, 21);
        assert_eq!(dirty.height, 16);

        assert_eq!(
            doc.selection().rect(),
            Some(SelectionRect::new(10, 10, 21, 16))
        );
        assert!(doc.selection().is_selected());
    }

    #[test]
    fn history_eviction_with_dimension_patch() {
        // Set small history budget (500 bytes)
        let mut doc = PaintDocument::with_history_capacity(20, 20, 500).expect("doc");
        // Each 20x20 image is 1600 bytes, so one crop dimension patch is ~3200 bytes
        doc.select_rect(SelectionRect::new(0, 0, 10, 10));
        doc.crop().expect("first crop");
        assert_eq!(doc.width(), 10);
        assert_eq!(doc.undo_depth(), 1);

        doc.select_rect(SelectionRect::new(0, 0, 5, 5));
        doc.crop().expect("second crop");
        assert_eq!(doc.width(), 5);
        // Oldest patch evicted due to budget
        assert_eq!(doc.undo_depth(), 1);
        doc.undo().expect("undo second crop");
        assert_eq!(doc.width(), 10);
    }

    #[test]
    fn text_insertion_lifecycle_and_character_editing() {
        let mut doc = PaintDocument::new(80, 60).expect("doc");
        assert!(doc.text_insertion().is_inactive());

        // 1. Begin text insertion session at (10, 15)
        let typo = TextTypography::default().with_size(16);
        let prev = doc.begin_text_insertion(10, 15, typo).expect("begin");
        assert_eq!(prev, None);
        assert!(doc.text_insertion().is_active());
        assert_eq!(doc.text_insertion().origin(), Some((10, 15)));
        assert_eq!(doc.text_insertion().buffer(), Some(""));
        assert_eq!(doc.text_insertion().cursor(), Some(0));

        // 2. Insert chars "Hello"
        for c in "Hello".chars() {
            assert!(doc.insert_text_char(c));
        }
        assert_eq!(doc.text_insertion().buffer(), Some("Hello"));
        assert_eq!(doc.text_insertion().cursor(), Some(5));

        // 3. Insert str ", World!"
        assert!(doc.insert_text_str(", World!"));
        assert_eq!(doc.text_insertion().buffer(), Some("Hello, World!"));
        assert_eq!(doc.text_insertion().cursor(), Some(13));

        // 4. Backspace deletes '!'
        assert!(doc.delete_text_backspace());
        assert_eq!(doc.text_insertion().buffer(), Some("Hello, World"));
        assert_eq!(doc.text_insertion().cursor(), Some(12));

        // 5. Cursor navigation: move backward 6 characters to comma
        assert!(doc.move_text_cursor(-6));
        assert_eq!(doc.text_insertion().cursor(), Some(6));

        // 6. Delete character at cursor (the space after comma)
        assert!(doc.delete_text_delete());
        assert_eq!(doc.text_insertion().buffer(), Some("Hello,World"));
        assert_eq!(doc.text_insertion().cursor(), Some(6));

        // 7. Insert space back
        assert!(doc.insert_text_char(' '));
        assert_eq!(doc.text_insertion().buffer(), Some("Hello, World"));
        assert_eq!(doc.text_insertion().cursor(), Some(7));

        // 8. Caret canvas position
        let caret = doc.text_insertion().caret_position();
        assert!(caret.is_some());
        let (cx, cy, ch) = caret.unwrap();
        assert!(cx > 10, "caret x advanced past origin");
        assert_eq!(cy, 15, "caret y matches origin");
        assert_eq!(ch, 20, "caret height matches line height (16 * 1.25)");
    }

    #[test]
    fn text_insertion_typography_and_bounds_measurement() {
        let typo = TextTypography::new(16, "sans-serif", true, true, red());
        assert_eq!(typo.font_size, 16);
        assert!(typo.bold);
        assert!(typo.italic);
        assert_eq!(typo.color, red());

        // Single line bounds
        let (w1, h1) = measure_text_bounds("Test", &typo);
        assert!(w1 > 0);
        assert_eq!(h1, typo.line_height());

        // Multiline bounds
        let (w2, h2) = measure_text_bounds("Test\nLonger line here\nThird", &typo);
        assert!(w2 > w1);
        assert_eq!(h2, typo.line_height() * 3);

        // Rasterization returns expected buffer size
        let (rw, rh, pixels) = rasterize_text("Hi", &typo);
        assert_eq!(pixels.len(), (rw * rh * 4) as usize);

        // Monospace check
        let mono = TextTypography::default().with_family("Consolas");
        assert!(mono.is_monospace());
    }

    #[test]
    fn text_insertion_commit_blends_into_canvas_with_undo() {
        let mut doc = PaintDocument::new(60, 40).expect("doc");
        let initial_undo = doc.undo_depth();

        // Begin text insertion and type "Hi"
        let typo = TextTypography::default().with_color(red()).with_size(16);
        doc.begin_text_insertion(5, 5, typo).expect("begin");
        doc.insert_text_str("Hi");

        // Commit text insertion to canvas
        let dirty = doc.commit_text_insertion().expect("commit").expect("dirty");
        assert_eq!(dirty.x, 5);
        assert_eq!(dirty.y, 5);
        assert!(dirty.width > 0);
        assert!(dirty.height > 0);
        assert!(doc.dirty());
        assert_eq!(doc.undo_depth(), initial_undo + 1);
        assert!(doc.text_insertion().is_committed());

        // At least one pixel inside the damage region must have been painted red
        let mut found_red = false;
        for y in dirty.y..(dirty.y + dirty.height) {
            for x in dirty.x..(dirty.x + dirty.width) {
                if doc.pixel(x as i32, y as i32) == Some(red()) {
                    found_red = true;
                    break;
                }
            }
            if found_red {
                break;
            }
        }
        assert!(found_red, "text rasterization painted red glyph ink");

        // Undo commit restores white canvas
        doc.undo().expect("undo text commit");
        for y in dirty.y..(dirty.y + dirty.height) {
            for x in dirty.x..(dirty.x + dirty.width) {
                assert_eq!(doc.pixel(x as i32, y as i32), Some(WHITE));
            }
        }

        // Redo re-blends text
        doc.redo().expect("redo text commit");
        let mut found_red_again = false;
        for y in dirty.y..(dirty.y + dirty.height) {
            for x in dirty.x..(dirty.x + dirty.width) {
                if doc.pixel(x as i32, y as i32) == Some(red()) {
                    found_red_again = true;
                    break;
                }
            }
        }
        assert!(found_red_again, "redo restored text pixels");
    }

    #[test]
    fn text_insertion_cancel_restores_state_without_canvas_mutation() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        let undo_before = doc.undo_depth();

        let typo = TextTypography::default().with_color(red());
        doc.begin_text_insertion(10, 10, typo).expect("begin");
        doc.insert_text_str("CancelMe");
        assert!(doc.text_insertion().is_active());

        // Cancel
        let dirty = doc.cancel_text_insertion();
        assert!(dirty.is_some());
        assert!(doc.text_insertion().is_inactive());
        assert_eq!(doc.undo_depth(), undo_before);
        assert_eq!(doc.pixel(10, 10), Some(WHITE));
    }

    #[test]
    fn text_insertion_empty_or_whitespace_commits_as_noop() {
        let mut doc = PaintDocument::new(40, 40).expect("doc");
        let undo_before = doc.undo_depth();

        let typo = TextTypography::default();
        doc.begin_text_insertion(5, 5, typo).expect("begin");
        doc.insert_text_str("   \n \t ");

        let outcome = doc.commit_text_insertion().expect("commit");
        assert_eq!(outcome, None, "whitespace only commits as no-op");
        assert_eq!(doc.undo_depth(), undo_before);
        assert!(doc.text_insertion().is_inactive());
    }

    #[test]
    fn text_insertion_move_translates_origin_and_bounding_box() {
        let mut doc = PaintDocument::new(60, 60).expect("doc");
        let typo = TextTypography::default().with_size(16);
        doc.begin_text_insertion(10, 10, typo).expect("begin");
        doc.insert_text_str("Move");

        let bbox_before = doc.text_insertion().bounding_box().unwrap();
        assert_eq!(bbox_before.x, 10);
        assert_eq!(bbox_before.y, 10);

        // Move by +15, +20
        assert!(doc.move_text_insertion(15, 20));
        assert_eq!(doc.text_insertion().origin(), Some((25, 30)));
        let bbox_after = doc.text_insertion().bounding_box().unwrap();
        assert_eq!(bbox_after.x, 25);
        assert_eq!(bbox_after.y, 30);
        assert_eq!(bbox_after.width, bbox_before.width);
        assert_eq!(bbox_after.height, bbox_before.height);
    }

    #[test]
    fn text_tool_integrated_into_stroke_workflow() {
        let mut doc = PaintDocument::new(50, 50).expect("doc");
        doc.set_tool(PaintTool::Text);
        assert_eq!(doc.tool().label(), "Text");
        assert!(PaintTool::all().contains(&PaintTool::Text));

        // Click on canvas with Text tool starts text insertion
        assert_eq!(doc.begin_stroke(12, 18), StrokeOutcome::Started);
        assert!(doc.text_insertion().is_active());
        assert_eq!(doc.text_insertion().origin(), Some((12, 18)));

        // Typing updates text insertion
        doc.insert_text_str("Typed");
        assert_eq!(doc.text_insertion().buffer(), Some("Typed"));

        // end_stroke returns damage rect
        let dirty = doc.end_stroke();
        assert!(dirty.is_some());
    }
}

#[cfg(test)]
mod floating_composite_regression {
    use super::*;
    #[test]
    fn composite_matches_commit_without_mutation() {
        let mut doc = PaintDocument::new_transparent(4, 4).unwrap();
        doc.selection = SelectionState::Floating {
            original_rect: SelectionRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
            current_rect: SelectionRect {
                x: 2,
                y: 1,
                width: 1,
                height: 1,
            },
            pixels: vec![12, 34, 56, 78],
        };
        let composite = doc.composited_image();
        assert_eq!(composite.pixel(2, 1), Some([12, 34, 56, 78]));
        assert_eq!(doc.image.pixel(2, 1), Some([0, 0, 0, 0]));
        assert!(matches!(doc.selection, SelectionState::Floating { .. }));
        doc.commit_floating_selection().unwrap();
        assert_eq!(doc.image.pixels, composite.pixels);
    }
    #[test]
    fn lifted_moved_selection_is_exported_without_committing() {
        let mut doc = PaintDocument::new(4, 4).unwrap();
        doc.image.blit_pixels(&[12, 34, 56, 78], 1, 1, 0, 0);
        doc.set_selection(SelectionState::Selected {
            rect: SelectionRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
        });
        doc.lift_selection().unwrap();
        doc.move_floating_selection(2, 1);
        let pixels = doc.image.pixels.clone();
        let history = doc.undo_depth();
        let dirty = doc.dirty();
        let path_before = doc.path().map(Path::to_path_buf);
        let path = std::env::temp_dir().join(format!("floating-export-{}.png", std::process::id()));
        doc.export(&path).unwrap();
        let exported = PaintDocument::open(&path).unwrap();
        assert_eq!(exported.image.pixel(2, 1), Some([12, 34, 56, 78]));
        assert_eq!(exported.image.pixel(0, 0), Some(WHITE));
        assert_eq!(doc.image.pixels, pixels);
        assert_eq!(doc.undo_depth(), history);
        assert_eq!(doc.dirty(), dirty);
        assert_eq!(doc.path().map(Path::to_path_buf), path_before);
        assert!(doc.selection.is_floating());
        std::fs::remove_file(path).unwrap();
    }
}
