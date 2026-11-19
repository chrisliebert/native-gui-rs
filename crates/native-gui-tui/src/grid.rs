//! Headless cell-grid frame buffer and RGBA snapshot conversion.

use native_gui_core::Color;

use crate::cjk_glyphs::{cjk_glyph, CJK_GLYPH_WIDTH};
use crate::font::{glyph, GLYPH_HEIGHT, GLYPH_WIDTH};

/// Width of one character cell in snapshot pixels.
pub const CELL_WIDTH_PX: u32 = 8;
/// Height of one character cell in snapshot pixels.
pub const CELL_HEIGHT_PX: u32 = 16;

/// Visual style of a single cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellStyle {
    /// Foreground (glyph) color.
    pub fg: Color,
    /// Background color.
    pub bg: Color,
    /// Draw the glyph with a brighter foreground.
    pub bold: bool,
    /// Draw a line along the bottom of the cell.
    pub underline: bool,
}

impl CellStyle {
    /// Default light-on-dark terminal style.
    pub const DEFAULT: Self = Self {
        fg: Color::rgb(0xd8, 0xd8, 0xd8),
        bg: Color::rgb(0x10, 0x12, 0x16),
        bold: false,
        underline: false,
    };

    /// Creates a style from explicit foreground and background colors.
    pub const fn new(fg: Color, bg: Color) -> Self {
        Self {
            fg,
            bg,
            bold: false,
            underline: false,
        }
    }

    /// Returns this style with a different foreground color.
    pub const fn with_fg(mut self, fg: Color) -> Self {
        self.fg = fg;
        self
    }

    /// Returns this style with bold enabled or disabled.
    pub const fn with_bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Returns this style with an underline enabled or disabled.
    pub const fn with_underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }
}

impl Default for CellStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One styled character cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Character stored in the cell.
    pub ch: char,
    /// Cell colors and attributes.
    pub style: CellStyle,
}

impl Cell {
    /// Creates a cell with `ch` and `style`.
    pub const fn new(ch: char, style: CellStyle) -> Self {
        Self { ch, style }
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self::new(' ', CellStyle::DEFAULT)
    }
}

/// A rows x columns grid of styled cells.
///
/// The grid is owned by [`crate::TuiBackend`] and is the only render target:
/// no terminal escape sequences are emitted and no TTY is required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellGrid {
    rows: usize,
    cols: usize,
    cells: Vec<Cell>,
}

impl CellGrid {
    /// Creates a blank grid of `rows` x `cols` cells.
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            cells: vec![Cell::default(); rows.saturating_mul(cols)],
        }
    }

    /// Number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Immutable view of the cell storage, row-major.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// Returns the cell at `(row, col)` when it is in bounds.
    pub fn cell(&self, row: usize, col: usize) -> Option<&Cell> {
        (row < self.rows && col < self.cols).then(|| &self.cells[row * self.cols + col])
    }

    /// Writes one character when `(row, col)` is in bounds.
    pub fn put(&mut self, row: usize, col: usize, ch: char, style: CellStyle) {
        if row < self.rows && col < self.cols {
            self.cells[row * self.cols + col] = Cell::new(ch, style);
        }
    }

    /// Writes `text` from `(row, col)` left to right, clipping at the right
    /// edge. Returns the number of characters written.
    pub fn put_str(&mut self, row: usize, col: usize, text: &str, style: CellStyle) -> usize {
        if row >= self.rows || col >= self.cols {
            return 0;
        }
        let mut written = 0;
        for (offset, ch) in text.chars().enumerate() {
            let target = col + offset;
            if target >= self.cols {
                break;
            }
            self.put(row, target, ch, style);
            written += 1;
        }
        written
    }

    /// Fills a rectangle with spaces using `style` as the background.
    ///
    /// Coordinates are clipped to the grid. The rectangle's characters are
    /// replaced with spaces, so callers fill before drawing text.
    pub fn fill(&mut self, row: usize, col: usize, width: usize, height: usize, style: CellStyle) {
        for y in row..row.saturating_add(height).min(self.rows) {
            for x in col..col.saturating_add(width).min(self.cols) {
                self.cells[y * self.cols + x] = Cell::new(' ', style);
            }
        }
    }

    /// Returns one row as a string with trailing blanks trimmed.
    pub fn row_text(&self, row: usize) -> String {
        if row >= self.rows {
            return String::new();
        }
        let start = row * self.cols;
        self.cells[start..start + self.cols]
            .iter()
            .map(|cell| cell.ch)
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    /// Returns every row joined with newlines, trimming trailing blanks.
    pub fn text(&self) -> String {
        (0..self.rows)
            .map(|row| self.row_text(row))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Converts the cell grid into top-down RGBA bytes.
    ///
    /// Returns `(pixel_width, pixel_height, bytes)`. The alpha channel is
    /// always 255; a grid with no cells returns a zero-sized buffer.
    pub fn to_rgba(&self) -> (u32, u32, Vec<u8>) {
        let width = self.cols as u32 * CELL_WIDTH_PX;
        let height = self.rows as u32 * CELL_HEIGHT_PX;
        if width == 0 || height == 0 {
            return (width, height, Vec::new());
        }
        let mut bytes = vec![0u8; width as usize * height as usize * 4];

        for row in 0..self.rows {
            for col in 0..self.cols {
                let cell = &self.cells[row * self.cols + col];
                let origin_x = col as u32 * CELL_WIDTH_PX;
                let origin_y = row as u32 * CELL_HEIGHT_PX;

                fill_rect(
                    &mut bytes,
                    width,
                    origin_x,
                    origin_y,
                    CELL_WIDTH_PX,
                    CELL_HEIGHT_PX,
                    cell.style.bg,
                );

                let fg = if cell.style.bold {
                    Color::rgb(
                        cell.style.fg.r.saturating_add(48),
                        cell.style.fg.g.saturating_add(48),
                        cell.style.fg.b.saturating_add(48),
                    )
                } else {
                    cell.style.fg
                };
                // CJK and kana use the generated one-cell table (B-1557);
                // everything else uses the 5x7 font.
                if let Some(rows) = cjk_glyph(cell.ch) {
                    for (gy, row_bits) in rows.iter().enumerate() {
                        for gx in 0..CJK_GLYPH_WIDTH {
                            if row_bits & (1 << (CJK_GLYPH_WIDTH - 1 - gx)) != 0 {
                                set_pixel(
                                    &mut bytes,
                                    width,
                                    origin_x + gx as u32,
                                    origin_y + gy as u32 + 2,
                                    fg,
                                );
                            }
                        }
                    }
                }
                let bits = if cjk_glyph(cell.ch).is_some() {
                    [0; GLYPH_HEIGHT]
                } else {
                    glyph(cell.ch)
                };
                for (gy, row_bits) in bits.iter().enumerate() {
                    for gx in 0..GLYPH_WIDTH {
                        if row_bits & (1 << (GLYPH_WIDTH - 1 - gx)) != 0 {
                            set_pixel(
                                &mut bytes,
                                width,
                                origin_x + gx as u32 + 1,
                                origin_y + gy as u32 + 4,
                                fg,
                            );
                        }
                    }
                }
                if cell.style.underline {
                    let y = origin_y + GLYPH_HEIGHT as u32 + 5;
                    for x in 0..CELL_WIDTH_PX {
                        set_pixel(&mut bytes, width, origin_x + x, y, fg);
                    }
                }
            }
        }

        (width, height, bytes)
    }
}

fn set_pixel(bytes: &mut [u8], width: u32, x: u32, y: u32, color: Color) {
    let index = (y as usize * width as usize + x as usize) * 4;
    if let Some(pixel) = bytes.get_mut(index..index + 4) {
        pixel[0] = color.r;
        pixel[1] = color.g;
        pixel[2] = color.b;
        pixel[3] = 0xff;
    }
}

fn fill_rect(
    bytes: &mut [u8],
    width: u32,
    x: u32,
    y: u32,
    rect_width: u32,
    rect_height: u32,
    color: Color,
) {
    for dy in 0..rect_height {
        for dx in 0..rect_width {
            set_pixel(bytes, width, x + dx, y + dy, color);
        }
    }
}
