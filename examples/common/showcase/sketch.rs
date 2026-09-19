//! Retained sketch-surface model for the showcase Canvas page.
//!
//! A tiny RGBA raster with a bounded undo/redo history. Pointer events from
//! the shell are converted into strokes; the surface is handed to the shared
//! `Canvas` widget through `Ui::set_canvas_surface`. Pure Rust, so the Mock
//! walkthrough drives exactly the same model.

use native_gui_rs::{CanvasSurface, Rgba};

/// Surface width in pixels.
pub const WIDTH: u32 = 420;
/// Surface height in pixels.
pub const HEIGHT: u32 = 240;
/// Newest undo frames kept.
const HISTORY_LIMIT: usize = 12;
/// Stroke radius in pixels.
const BRUSH_RADIUS: i32 = 2;

/// One retained surface plus its undo/redo stacks.
pub struct Sketch {
    pixels: Vec<u8>,
    history: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

impl Default for Sketch {
    fn default() -> Self {
        Self::new()
    }
}

impl Sketch {
    /// Creates a white surface.
    pub fn new() -> Self {
        Self {
            pixels: vec![0xff; (WIDTH * HEIGHT * 4) as usize],
            history: Vec::new(),
            redo: Vec::new(),
        }
    }

    fn snapshot(&mut self) {
        self.history.push(self.pixels.clone());
        while self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.redo.clear();
    }

    /// Draws a stroke from `(x0, y0)` to `(x1, y1)` (canvas coordinates).
    pub fn stroke(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgba) {
        self.snapshot();
        let (mut x0, mut y0) = (x0.round() as i32, y0.round() as i32);
        let (x1, y1) = (x1.round() as i32, y1.round() as i32);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.stamp(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn stamp(&mut self, x: i32, y: i32, color: Rgba) {
        for dy in -BRUSH_RADIUS..=BRUSH_RADIUS {
            for dx in -BRUSH_RADIUS..=BRUSH_RADIUS {
                let px = x + dx;
                let py = y + dy;
                if px < 0 || py < 0 || px >= WIDTH as i32 || py >= HEIGHT as i32 {
                    continue;
                }
                let offset = ((py as u32 * WIDTH + px as u32) * 4) as usize;
                self.pixels[offset] = color.r;
                self.pixels[offset + 1] = color.g;
                self.pixels[offset + 2] = color.b;
                self.pixels[offset + 3] = color.a;
            }
        }
    }

    /// Undoes the newest frame; returns whether anything changed.
    pub fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(previous) => {
                let current = std::mem::replace(&mut self.pixels, previous);
                self.redo.push(current);
                true
            }
            None => false,
        }
    }

    /// Re-applies the newest undone frame.
    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                let current = std::mem::replace(&mut self.pixels, next);
                self.history.push(current);
                true
            }
            None => false,
        }
    }

    /// Resets to a white surface (undoable).
    pub fn clear(&mut self) {
        self.snapshot();
        self.pixels.fill(0xff);
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Pixels that differ from the white background (assertion helper).
    pub fn inked_pixels(&self) -> usize {
        let (chunks, _rest) = self.pixels.as_chunks::<4>();
        chunks
            .iter()
            .filter(|px| **px != [0xff, 0xff, 0xff, 0xff])
            .count()
    }

    /// Snapshot for `Ui::set_canvas_surface`.
    pub fn surface(&self) -> CanvasSurface {
        CanvasSurface::from_rgba(WIDTH, HEIGHT, self.pixels.clone())
            .expect("sketch buffer dimensions are valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Rgba = Rgba::rgb(0x10, 0x20, 0x30);

    #[test]
    fn strokes_ink_the_surface_and_round_trip_through_history() {
        let mut sketch = Sketch::new();
        assert_eq!(sketch.inked_pixels(), 0);
        assert!(!sketch.can_undo());

        sketch.stroke(10.0, 10.0, 60.0, 10.0, INK);
        let inked = sketch.inked_pixels();
        assert!(inked > 0, "stroke must ink pixels");
        assert!(sketch.can_undo());
        assert!(!sketch.can_redo());

        assert!(sketch.undo());
        assert_eq!(sketch.inked_pixels(), 0);
        assert!(sketch.can_redo());

        assert!(sketch.redo());
        assert_eq!(sketch.inked_pixels(), inked);
    }

    #[test]
    fn history_is_bounded_and_clear_is_undoable() {
        let mut sketch = Sketch::new();
        for step in 0..(HISTORY_LIMIT + 5) {
            let y = (step as f32) % (HEIGHT as f32);
            sketch.stroke(0.0, y, 40.0, y, INK);
        }
        assert_eq!(sketch.history.len(), HISTORY_LIMIT);
        sketch.clear();
        assert_eq!(sketch.inked_pixels(), 0);
        assert!(sketch.undo(), "clear must be undoable");
        assert!(sketch.inked_pixels() > 0);
    }

    #[test]
    fn strokes_clip_to_the_surface() {
        let mut sketch = Sketch::new();
        sketch.stroke(-50.0, -50.0, 5.0, 5.0, INK);
        sketch.stroke(WIDTH as f32 + 50.0, 0.0, WIDTH as f32 - 5.0, 40.0, INK);
        // No panic and the in-surface segment is inked.
        assert!(sketch.inked_pixels() > 0);
        let surface = sketch.surface();
        assert_eq!(surface.width(), WIDTH);
        assert_eq!(surface.height(), HEIGHT);
    }
}
