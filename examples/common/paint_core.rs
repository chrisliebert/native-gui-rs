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
        Self { x, y, width, height }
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
    pub fn to_dirty_rect(&self) -> Option<DirtyRect> {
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
    Selected {
        rect: SelectionRect,
    },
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
        }
    }

    /// Every tool, in toolbar order.
    pub fn all() -> [PaintTool; 8] {
        [
            PaintTool::Pencil,
            PaintTool::Eraser,
            PaintTool::Line,
            PaintTool::Rectangle,
            PaintTool::Ellipse,
            PaintTool::FloodFill,
            PaintTool::Eyedropper,
            PaintTool::Select,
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

/// One undoable canvas dimension and full-buffer change patch (e.g. crop or canvas resize).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DimensionPatch {
    pub before_width: u32,
    pub before_height: u32,
    pub before_pixels: Vec<u8>,
    pub after_width: u32,
    pub after_height: u32,
    pub after_pixels: Vec<u8>,
}

impl DimensionPatch {
    fn bytes(&self) -> usize {
        self.before_pixels.len() + self.after_pixels.len()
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
}

impl HistoryPatch {
    fn bytes(&self) -> usize {
        match self {
            HistoryPatch::Pixel(p) => p.bytes(),
            HistoryPatch::Dimension(d) => d.bytes(),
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

    fn undo(&mut self, image: &mut Rgba8Image) -> Option<DirtyRect> {
        let patch = self.undo.pop()?;
        self.bytes -= patch.bytes();
        let rect = match &patch {
            HistoryPatch::Pixel(p) => {
                write_rect(
                    image,
                    p.x,
                    p.y,
                    p.width,
                    p.height,
                    &p.before,
                );
                p.rect()
            }
            HistoryPatch::Dimension(d) => {
                let _ = image.replace_with(d.before_width, d.before_height, d.before_pixels.clone());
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

    fn redo(&mut self, image: &mut Rgba8Image) -> Option<DirtyRect> {
        let patch = self.redo.pop()?;
        self.bytes -= patch.bytes();
        let rect = match &patch {
            HistoryPatch::Pixel(p) => {
                write_rect(
                    image,
                    p.x,
                    p.y,
                    p.width,
                    p.height,
                    &p.after,
                );
                p.rect()
            }
            HistoryPatch::Dimension(d) => {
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
        })
    }

    /// Opens an image file as a document.
    pub fn open(path: &Path) -> Result<Self, PaintError> {
        let image = Rgba8Image::open(path)?;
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
        })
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

    /// Path the document was opened from or last saved to.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether there are unsaved changes.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    /// Reads a pixel for tests and inspectors.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        self.image.pixel(x, y)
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
        self.image.save_png(path)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    /// Saves as JPEG (alpha flattened onto white).
    pub fn save_jpeg(&mut self, path: &Path, quality: u8) -> Result<(), PaintError> {
        self.image.save_jpeg(path, quality)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    /// Begins a stroke or performs a one-shot tool operation.
    pub fn begin_stroke(&mut self, x: i32, y: i32) -> StrokeOutcome {
        if self.tool != PaintTool::Select && self.selection.is_floating() {
            let _ = self.commit_floating_selection();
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
        let (min_x, min_y, max_x, max_y) = stroke.bounds()?;
        let image = &mut self.image;
        for (index, original) in stroke.before.drain() {
            image.set_pixel_at(index, original);
        }
        Some(clamp_rect(image, min_x, min_y, max_x, max_y))
    }

    /// Undoes the most recent operation.
    pub fn undo(&mut self) -> Option<DirtyRect> {
        let rect = self.history.undo(&mut self.image);
        if rect.is_some() {
            self.dirty = true;
        }
        rect
    }

    /// Redoes the most recently undone operation.
    pub fn redo(&mut self) -> Option<DirtyRect> {
        let rect = self.history.redo(&mut self.image);
        if rect.is_some() {
            self.dirty = true;
        }
        rect
    }

    /// Clears the canvas to white as one undoable operation; `None` when the
    /// canvas is already white.
    pub fn clear(&mut self) -> Option<DirtyRect> {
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
            SelectionState::Selected { rect } => {
                if rect.contains(x, y) {
                    let _ = self.lift_selection();
                } else {
                    self.selection = SelectionState::defining((x, y), (x, y));
                }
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
        match self.selection {
            SelectionState::Defining { rect, .. } => {
                self.selection = SelectionState::None;
                rect.to_dirty_rect()
            }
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
                self.selection = SelectionState::None;
                original_rect.to_dirty_rect()
            }
            SelectionState::Selected { rect } => {
                self.selection = SelectionState::None;
                rect.to_dirty_rect()
            }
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

        self.image.replace_with(new_width, new_height, after_pixels.clone())?;

        self.history.push_dimension(DimensionPatch {
            before_width,
            before_height,
            before_pixels,
            after_width: new_width,
            after_height: new_height,
            after_pixels,
        });

        self.selection = SelectionState::None;
        self.dirty = true;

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
        std::env::temp_dir().join(format!("ngrs_paint_core_{nanos}_{name}"))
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
        assert!(!temporary.exists(), "no temp file survives a successful save");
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
}
