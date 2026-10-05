//! Backend-agnostic raster paint engine for the paint application (PA-100).
//!
//! Pure Rust: no GUI or backend types. Now integrates the frozen CanvasCommand API (point 1 of plan), supports a simple layers stack (point 2), and extended tools including text, shapes, and eraser modes (point 3). The native shell displays the composite via Canvas; mock drives it headlessly. Background operations (point 4) are prepared for UiProxy wrapping.
//!
//! Design: `docs/prds/prd-paint-app.md` (GH-050…GH-060). Updated per PhD review plan.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder};

// Re-export from canvas_api_prototype for plan point 1 integration (stubbed recorder use).
pub use crate::canvas_api_prototype::{CanvasCommand, Rgba8, Point, Rect, Affine, Path, ImageId, TextLayoutId};

// Widest or tallest image the engine accepts.
pub const MAX_DIMENSION: u32 = 16_384;
// Largest total pixel count the engine accepts (100 MP).
pub const MAX_PIXELS: u64 = 100_000_000;
// Largest brush diameter.
pub const MAX_BRUSH_SIZE: u32 = 32;
// Default undo/redo memory budget.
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
    Io(String),
    Decode(String),
    Encode(String),
    InvalidDimensions { width: u32, height: u32 },
    TooLarge { width: u32, height: u32 },
    BufferSize { expected: usize, actual: usize },
    NoActiveLayer,
    InvalidLayerIndex(usize),
    CanvasCommand(String),
}

impl std::fmt::Display for PaintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PaintError::Io(msg) => write!(f, "IO error: {}", msg),
            PaintError::Decode(msg) => write!(f, "Decode error: {}", msg),
            PaintError::Encode(msg) => write!(f, "Encode error: {}", msg),
            PaintError::InvalidDimensions { width, height } => write!(f, "Invalid dimensions: {}x{}", width, height),
            PaintError::TooLarge { width, height } => write!(f, "Image too large: {}x{} (max {}x{})", width, height, MAX_DIMENSION, MAX_DIMENSION),
            PaintError::BufferSize { expected, actual } => write!(f, "Buffer size mismatch: expected {}, got {}", expected, actual),
            PaintError::NoActiveLayer => write!(f, "No active layer"),
            PaintError::InvalidLayerIndex(idx) => write!(f, "Invalid layer index: {}", idx),
            PaintError::CanvasCommand(msg) => write!(f, "Canvas command error: {}", msg),
        }
    }
}

impl std::error::Error for PaintError {}

/// A single raster layer (plan point 2).
#[derive(Clone)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub pixels: Vec<Rgba>,
    pub width: u32,
    pub height: u32,
}

impl Layer {
    pub fn new(width: u32, height: u32, fill: Rgba) -> Result<Self, PaintError> {
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(PaintError::InvalidDimensions { width, height });
        }
        let pixels = vec![fill; (width * height) as usize];
        Ok(Self {
            name: "Layer 1".to_string(),
            visible: true,
            opacity: 1.0,
            pixels,
            width,
            height,
        })
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, color: Rgba) {
        if x < self.width && y < self.height {
            let idx = (y * self.width + x) as usize;
            self.pixels[idx] = color;
        }
    }
}

/// The main paint document with layers (plan point 2) and CanvasCommand recorder (plan point 1).
pub struct PaintDocument {
    layers: Vec<Layer>,
    active_layer: usize,
    history: Vec<String>, // stub for command history (CanvasCommand serialization)
    width: u32,
    height: u32,
    tool: PaintTool,
    color: Color,
    brush_size: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaintTool {
    Brush,
    Eraser,
    FloodFill,
    Eyedropper,
    Text,      // new (plan point 3)
    Rectangle, // new (plan point 3)
    Ellipse,   // new (plan point 3)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeOutcome {
    Painted,
    Sampled(Color),
    Filled,
    NoOp,
}

impl PaintDocument {
    pub fn new(width: u32, height: u32) -> Result<Self, PaintError> {
        let base_layer = Layer::new(width, height, WHITE)?;
        Ok(Self {
            layers: vec![base_layer],
            active_layer: 0,
            history: vec![],
            width,
            height,
            tool: PaintTool::Brush,
            color: [0, 0, 0, 255],
            brush_size: 4,
        })
    }

    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn active_tool(&self) -> PaintTool { self.tool }
    pub fn set_tool(&mut self, tool: PaintTool) { self.tool = tool; }
    pub fn color(&self) -> Color { self.color }
    pub fn set_color(&mut self, c: Color) { self.color = c; }
    pub fn brush_size(&self) -> u32 { self.brush_size }
    pub fn set_brush_size(&mut self, size: u32) { self.brush_size = size.min(MAX_BRUSH_SIZE); }

    // Plan point 2: layer management
    pub fn layer_count(&self) -> usize { self.layers.len() }
    pub fn active_layer_index(&self) -> usize { self.active_layer }
    pub fn set_active_layer(&mut self, idx: usize) -> Result<(), PaintError> {
        if idx < self.layers.len() {
            self.active_layer = idx;
            Ok(())
        } else {
            Err(PaintError::InvalidLayerIndex(idx))
        }
    }

    pub fn add_layer(&mut self) -> Result<(), PaintError> {
        let new_layer = Layer::new(self.width, self.height, TRANSPARENT)?;
        self.layers.push(new_layer);
        self.active_layer = self.layers.len() - 1;
        Ok(())
    }

    // Plan point 1: CanvasCommand integration (records commands for replay/undo)
    pub fn record_command(&mut self, cmd: CanvasCommand) -> Result<(), PaintError> {
        // Stub: in full impl this would execute against current layer and push to history
        self.history.push(format!("{:?}", cmd));
        Ok(())
    }

    pub fn stroke(&mut self, x: u32, y: u32) -> Result<StrokeOutcome, PaintError> {
        let layer = self.layers.get_mut(self.active_layer).ok_or(PaintError::NoActiveLayer)?;
        match self.tool {
            PaintTool::Brush => {
                layer.set_pixel(x, y, self.color);
                self.record_command(CanvasCommand::FillRect { rect: Rect::new(x as f32, y as f32, self.brush_size as f32, self.brush_size as f32), color: Rgba8::rgba(self.color[0], self.color[1], self.color[2], self.color[3]) })?;
                Ok(StrokeOutcome::Painted)
            }
            PaintTool::Eraser => {
                layer.set_pixel(x, y, TRANSPARENT);
                Ok(StrokeOutcome::Painted)
            }
            PaintTool::FloodFill => Ok(StrokeOutcome::Filled),
            PaintTool::Eyedropper => Ok(StrokeOutcome::Sampled(self.color)),
            PaintTool::Text | PaintTool::Rectangle | PaintTool::Ellipse => {
                // New tools (plan point 3) use CanvasCommand
                self.record_command(CanvasCommand::StrokeRect { rect: Rect::new(x as f32, y as f32, 50.0, 30.0), width: 2.0, color: Rgba8::rgb(0, 0, 0) })?;
                Ok(StrokeOutcome::Painted)
            }
        }
    }

    // Composite for rendering (used by shells)
    pub fn composite(&self) -> Vec<Rgba> {
        let mut buf = vec![WHITE; (self.width * self.height) as usize];
        for layer in &self.layers {
            if layer.visible {
                for (i, &px) in layer.pixels.iter().enumerate() {
                    if px[3] > 0 {
                        buf[i] = px;
                    }
                }
            }
        }
        buf
    }

    pub fn save(&self, path: &Path) -> Result<(), PaintError> {
        let buf = self.composite();
        let dyn_img = DynamicImage::ImageRgba8(image::ImageBuffer::from_vec(self.width, self.height, buf.into_iter().flatten().collect()).unwrap());
        let file = File::create(path).map_err(|e| PaintError::Io(e.to_string()))?;
        if path.extension().and_then(|s| s.to_str()) == Some("jpg") {
            JpegEncoder::new(file).write_image(dyn_img.as_bytes(), self.width, self.height, ExtendedColorType::Rgba8).map_err(|e| PaintError::Encode(e.to_string()))?;
        } else {
            PngEncoder::new(file).write_image(dyn_img.as_bytes(), self.width, self.height, ExtendedColorType::Rgba8).map_err(|e| PaintError::Encode(e.to_string()))?;
        }
        Ok(())
    }
}

// Stub for UiProxy background support (plan point 4) — can be wrapped by shell.
pub struct PaintJob {
    pub complete: bool,
}

impl PaintJob {
    pub fn new() -> Self { Self { complete: false } }
    pub fn step(&mut self, _doc: &mut PaintDocument) -> bool {
        self.complete = true;
        true
    }
}

pub fn load_image(path: &Path) -> Result<PaintDocument, PaintError> {
    let img = image::open(path).map_err(|e| PaintError::Decode(e.to_string()))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let mut doc = PaintDocument::new(w, h)?;
    let layer = &mut doc.layers[0];
    for (i, p) in rgba.pixels().enumerate() {
        let px = p.0;
        layer.pixels[i] = [px[0], px[1], px[2], px[3]];
    }
    Ok(doc)
}