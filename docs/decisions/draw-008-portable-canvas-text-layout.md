# DRAW-008 Contract: Portable Canvas Text Layout

- **Backlog row:** B-126 (DRAW-008), lane L4 (draw-design-b) of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the lane scope. No API named here exists in `src/` yet unless section 2 says it does.
- **Sources read:**
  - `docs/spikes/architecture-drawing-api-wxwidgets-migration-spike.md` (Treat text as layout, Phase 2).
  - `docs/design/canvas-api-rfc.md` (Section 6: Command vocabulary; Section 8: Text as resources/layout; Section 10: Capability tiers).
  - `docs/quality/test-plan.md` (Canvas drawing conformance, text measurement, and rendering).
  - `docs/backlog.md` (B-126, B-119, B-120, B-122, B-124, B-093, B-518).
  - `crates/native-gui-core/src/pickers.rs` (NPC-002 / B-093 portable `FontDescriptor`, `FontWeight`, `PickerError`).
  - `apps/native-gui-examples/examples/canvas_api_prototype.rs` (DRAW-002 prototype vocabulary: `CanvasScene`, `CanvasRecorder`, `Rect`, `Point`, `Size`, `Rgba8`).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`.

---

## 1. Problem Statement & Scope

In desktop GUI applications (such as CAD viewports, node graph editors, chart renderers, document previewers, and custom controls), drawing text with exact metrics, multi-line wrapping, proper font fallback, and international language support is vital. When porting from `wxWidgets`, developers migrate from `wxDC::DrawText`, `wxDC::GetTextExtent`, `wxGraphicsContext::DrawText`, and `wxGraphicsContext::GetTextExtent`.

The initial prototype cut of `WidgetKind::Canvas` in `native-gui` exposed a naive string primitive:
```rust
CanvasPrimitive::Text {
    pos: Point,
    text: String,
    color: Color,
    size: u8,
}
```

### Why the Legacy Approach Failed

1. **Undefined Layout Anchor:** `pos: Point` was interpreted differently by each backend: GTK Cairo treated it as the baseline origin, Win32 GDI treated it as the top-left of the character cell, and Cocoa treated it as the bottom-left baseline.
2. **Missing Font Selection & Fallback:** Specifying only `size: u8` without a font family or fallback meant backends fell back to arbitrary system fonts (Cairo default serif vs Windows MS Shell Dlg vs Mac Helvetica).
3. **No Measurement API:** Applications could not measure text before drawing. Building text boxes, labels with background pills, or aligned columns was impossible.
4. **No Multi-Line Wrapping or Alignment:** The primitive lacked wrapping bounds, word breaking, line spacing, and horizontal text alignment (left, center, right, justify).
5. **Internationalization Failure:** The legacy primitive ignored Unicode complex text shaping (ligatures, Arabic cursive joining, Indic consonant conjuncts, Hebrew diacritics), bidirectional text reordering (BiDi), and multi-colored emoji.

### Core Principles & Architectural Decisions

- **Text is Layout, Not a String Primitive:** Drawing text requires a structured `TextLayout` containing font attributes, layout constraints (width, wrap mode, alignment), and locale/direction inputs.
- **Top-Left Layout Origin:** The layout origin $(x, y)$ is strictly defined as the **top-left corner of the layout's bounding box** in 96-DPI logical DIPs. Baseline offset is exposed as a metric ($y_{\text{baseline}} = y_{\text{top}} + \text{ascent}$).
- **Measurement and Drawing Consistency Invariant:** `Ui::measure_text` and `CanvasRecorder::draw_text` must execute the exact same shaping and layout pipeline. The measured bounding box is guaranteed to encompass all rendered glyphs and their antialiased edges.
- **Native Shaping Engines:** Render text using platform-native shaping infrastructure (Pango on Linux, DirectWrite on Windows, Core Text on macOS) to ensure native text rendering quality, system font matching, and full BiDi/shaping compliance.
- **Semantic Parity Over Pixel Identicality:** Different OS font engines render glyphs with subtle differences in hinting, kerning, and subpixel antialiasing. Parity is enforced at the semantic level (matching line counts, bounded word wraps, alignment, within-tolerance metrics), while deterministic pixel tests use a bundled test font in headless reference tests.

---

## 2. Source Audit — Baseline & Current Code State

| Component / Area | Exists Today | Where | Status / Gap |
|---|---|---|---|
| **Legacy Text Primitive** | `CanvasPrimitive::Text { pos, text, color, size }` | `crates/native-gui-core/src/widgets.rs` | Integer size; no family; no layout constraints; baseline ambiguity |
| **Legacy Win32 Rendering** | Uses `TextOutW` with GDI font | `crates/native-gui-win32/src/lib.rs` | No antialiasing; no wrapping; no Unicode complex shaping; no DirectWrite |
| **Legacy GTK4 Rendering** | Uses Cairo `cairo_show_text` | `crates/native-gui-gtk/src/lib.rs` | Uses toy text API; no PangoLayout; ignores font fallback |
| **Legacy Cocoa Rendering** | `NSString::drawAtPoint` in `NativeGuiCanvasView` | `crates/native-gui-cocoa/src/lib.rs` | Basic AppKit string drawing; no Core Text framesetting |
| **Shared Font Descriptor** | `FontDescriptor`, `FontWeight`, `FontEffects` | `crates/native-gui-core/src/pickers.rs` | Landed in B-093 (NPC-002); validates family and size; **shared base** |
| **TextMeasure Trait** | Planned in B-518 | `docs/backlog.md` | Open item for cross-backend text measurement |
| **Mock Text Tracking** | Inspects `last_canvas_scene` primitives | `crates/native-gui-mock/src/lib.rs` | No text measurement oracle or layout inspection |

---

## 3. Contract Vocabulary & Public API

### Font Representation

`DRAW-008` adopts and extends the shared `FontDescriptor` established in `crates/native-gui-core/src/pickers.rs` (B-093):

```rust
pub use crate::pickers::{FontDescriptor, FontWeight};

/// Slant style for a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
    Oblique,
}

/// Font stretch / width proportion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontStretch {
    UltraCondensed,
    Condensed,
    SemiCondensed,
    #[default]
    Normal,
    SemiExpanded,
    Expanded,
    UltraExpanded,
}

/// Extended font specification for Canvas layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasFont {
    /// Primary font family name, followed by optional fallback families.
    pub families: Vec<String>,
    /// Size in device-independent points (1 pt = 1.333 DIPs at 96 DPI).
    pub size_pt: f32,
    /// Weight classification.
    pub weight: FontWeight,
    /// Font slant.
    pub style: FontStyle,
    /// Font stretch.
    pub stretch: FontStretch,
}

impl CanvasFont {
    /// Creates a new font specification with a primary family and size.
    pub fn new(family: impl Into<String>, size_pt: f32) -> Self {
        Self {
            families: vec![family.into()],
            size_pt,
            weight: FontWeight::Regular,
            style: FontStyle::Normal,
            stretch: FontStretch::Normal,
        }
    }

    /// Adds a fallback font family name.
    pub fn with_fallback(mut self, fallback_family: impl Into<String>) -> Self {
        self.families.push(fallback_family.into());
        self
    }
}
```

### Layout Specification

```rust
/// Horizontal alignment of text lines within the layout width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Start,   // Left in LTR, Right in RTL
    Center,  // Horizontally centered
    End,     // Right in LTR, Left in RTL
    Justify, // Fully justified line margins
}

/// Wrapping behavior when text exceeds the layout maximum width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextWrap {
    #[default]
    None,       // Text overflows without wrapping
    Word,       // Wraps at whitespace word boundaries
    Char,       // Wraps at character boundaries
    WordOrChar, // Wraps at words, or breaks long unbroken tokens across characters
}

/// Base writing direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextDirection {
    #[default]
    Auto,         // Inferred from first strong directional character (Unicode BiDi)
    LeftToRight,  // LTR (Latin, Cyrillic, Greek, etc.)
    RightToLeft,  // RTL (Arabic, Hebrew, etc.)
}

/// Constraints and styling rules for laying out a block of text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextLayoutSpec {
    /// Font to use for layout and shaping.
    pub font: CanvasFont,
    /// Maximum width in logical DIPs before wrapping occurs (`None` = unbounded).
    pub max_width: Option<f32>,
    /// Maximum height in logical DIPs before text is truncated (`None` = unbounded).
    pub max_height: Option<f32>,
    /// Line wrapping rule.
    pub wrap: TextWrap,
    /// Horizontal text alignment.
    pub align: TextAlign,
    /// Multiplier for line spacing (`1.0` = normal single spacing).
    pub line_spacing: f32,
    /// Base writing direction.
    pub direction: TextDirection,
    /// BCP 47 language tag (e.g. "en-US", "ja-JP", "ar-EG") for locale-sensitive shaping.
    pub locale: Option<String>,
}

impl Default for TextLayoutSpec {
    fn default() -> Self {
        Self {
            font: CanvasFont::new("sans-serif", 12.0),
            max_width: None,
            max_height: None,
            wrap: TextWrap::None,
            align: TextAlign::Start,
            line_spacing: 1.0,
            direction: TextDirection::Auto,
            locale: None,
        }
    }
}
```

### Metrics Representation

```rust
/// Geometric metrics for a laid-out text block.
#[derive(Debug, Clone, PartialEq)]
pub struct TextMetrics {
    /// Overall bounding size of the laid-out text in logical DIPs.
    pub size: Size,
    /// Distance from the top of the layout to the baseline of the first line.
    pub first_baseline: f32,
    /// Distance from the top of the layout to the baseline of the last line.
    pub last_baseline: f32,
    /// Total number of formatted lines.
    pub line_count: usize,
    /// Per-line detailed layout metrics.
    pub lines: Vec<LineMetrics>,
}

/// Metrics for an individual formatted text line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineMetrics {
    /// Line index (0-based).
    pub line_index: usize,
    /// Bounds of this line relative to the layout origin $(0, 0)$.
    pub bounds: Rect,
    /// Distance from the top of this line's bounds to its baseline.
    pub baseline: f32,
    /// Ascender height in logical DIPs.
    pub ascent: f32,
    /// Descender height in logical DIPs.
    pub descent: f32,
    /// Line gap / leading in logical DIPs.
    pub leading: f32,
    /// Byte range in the original UTF-8 string `start..end`.
    pub text_range: std::ops::Range<usize>,
}
```

### Public `Ui` and `CanvasRecorder` Methods

```rust
impl<B: Backend> Ui<B> {
    /// Measures text layout dimensions and line metrics without drawing.
    ///
    /// Executes the platform shaping and layout engine synchronously.
    pub fn measure_text(
        &self,
        text: &str,
        spec: &TextLayoutSpec,
    ) -> GuiResult<TextMetrics>;
}

impl CanvasRecorder {
    /// Draws a formatted text block with its top-left corner at `origin`.
    ///
    /// - `origin`: Position in logical DIPs where the top-left of the text bounding box is placed.
    /// - `text`: UTF-8 text string to shape and render.
    /// - `spec`: Font and layout configuration.
    /// - `color`: Text fill color.
    pub fn draw_text(
        &mut self,
        origin: Point,
        text: &str,
        spec: &TextLayoutSpec,
        color: Rgba,
    ) -> GuiResult<()>;
}
```

---

## 4. Native Shaping Engine Integration

Text rendering is implemented by native platform layout engines to ensure correct font hinting, system fallback, and complex script shaping:

```mermaid
flowchart TD
    App[Application / Ui::measure_text / CanvasRecorder::draw_text] --> EngineRouter{Platform Engine}
    EngineRouter -->|Windows| DW[DirectWrite + Direct2D]
    EngineRouter -->|Linux| Pango[Pango + Cairo]
    EngineRouter -->|macOS| CT[Core Text + Core Graphics]
    EngineRouter -->|Headless Tests| Mock[Mock Deterministic Layout Oracle]

    DW -->|IDWriteTextLayout| WinOut[Glyph Runs / DrawTextLayout]
    Pango -->|PangoLayout| GtkOut[pango_cairo_show_layout]
    CT -->|CTFramesetter / CTLine| MacOut[CTLineDraw]
    Mock -->|Monospace / Bounded Fixture| MockOut[Deterministic TextMetrics]
```

### 1. Windows (Win32 / DirectWrite & Direct2D)
- **Engine:** `IDWriteFactory` creates `IDWriteTextFormat` with requested font family fallback and size.
- **Layout Construction:** Creates an `IDWriteTextLayout` with `max_width` and `max_height`.
- **Wrapping & Alignment:** Maps `TextWrap` to `DWRITE_WORD_WRAPPING` (`WRAP` or `NO_WRAP`). Maps `TextAlign` to `DWRITE_TEXT_ALIGNMENT` (`LEADING`, `CENTER`, `TRAILING`, `JUSTIFIED`).
- **Measurement:** Calls `IDWriteTextLayout::GetMetrics(&mut metrics)` and `GetLineMetrics`.
- **Drawing:** `ID2D1RenderTarget::DrawTextLayout(origin_d2d, text_layout, solid_brush, D2D1_DRAW_TEXT_OPTIONS_NONE)`.

### 2. Linux (GTK4 / Pango & Cairo)
- **Engine:** `PangoLayout` associated with the widget's `PangoContext`.
- **Font Description:** `pango_font_description_new()` setting family, weight, style, and size.
- **Wrapping & Alignment:** `pango_layout_set_width(layout, (max_width * PANGO_SCALE) as i32)`. `pango_layout_set_wrap(layout, PANGO_WRAP_WORD_CHAR)`. `pango_layout_set_alignment(layout, alignment)`.
- **Measurement:** `pango_layout_get_pixel_extents(layout, &mut ink_rect, &mut logical_rect)`. Line metrics queried via `pango_layout_get_lines()`.
- **Drawing:** `pango_cairo_show_layout(cr, layout)`.

### 3. macOS (Cocoa / Core Text & Core Graphics)
- **Engine:** `CTFramesetter` and `CTTypesetter` backed by `CFAttributedString`.
- **Font Descriptor:** `CTFontDescriptorCreateWithAttributes` with `kCTFontFamilyNameAttribute`, traits dictionary (weight, italic), and point size.
- **Wrapping & Alignment:** Paragraph style with `CTParagraphStyleSetting` (`kCTParagraphStyleSpecifierAlignment`, `kCTParagraphStyleSpecifierLineBreakMode`).
- **Measurement:** `CTFramesetterSuggestFrameSizeWithConstraints` calculates bounding size. Line metrics obtained via `CTLineGetTypographicBounds`.
- **Drawing:** Coordinate flip handling in `drawRect:`: Core Text coordinates originate from bottom-left; the backend flips the coordinate system to preserve the top-left layout origin contract.

---

## 5. Measurement & Drawing Consistency Guarantee

A common defect in GUI frameworks is discrepancy between the text measurement function and the rendering pipeline (caused by differing DPI transforms, rounding, or separate font rasterizer instances).

> ### The DRAW-008 Consistency Invariant
> Let $T$ be any valid UTF-8 string, $S$ be a `TextLayoutSpec`, and $O$ be an origin Point $(x, y)$.
> 1. The bounding rectangle $B$ computed by `Ui::measure_text(T, S)` must have `size.width` and `size.height` matching the spatial bounds of the glyph runs drawn by `CanvasRecorder::draw_text(O, T, S, color)`.
> 2. Every rasterized non-zero alpha pixel produced by `draw_text` at origin $O$ must fall within the inclusive bounding rectangle:
>    $$[x - \epsilon, \, y - \epsilon, \, x + B.\text{width} + \epsilon, \, y + B.\text{height} + \epsilon]$$
>    where $\epsilon \le 1.0\text{ DIP}$ to accommodate fractional subpixel antialiasing fringes.

---

## 6. Unicode Complex Shaping, BiDi, and Emoji

Desktop applications must handle diverse linguistic scripts without visual corruption:

```
Latin LTR:           Hello, world!
Arabic RTL Joining:  مرحبا بالعالم (proper cursive ligatures, shaped right-to-left)
Hebrew BiDi:         שלום (World) עולם
Combining Marks:     e + \u{0301} = é (single positioned glyph cell)
Color Emoji:         🚀 ✨ 🦀 (drawn in full native multi-colored glyph format)
```

### Shaping Rules
1. **Bidirectional Text (UAX #9):** When `TextDirection::Auto` is specified, the layout engine applies the Unicode Bidirectional Algorithm. Weak and neutral characters (punctuation, parentheses, numbers) resolve directionality based on surrounding text.
2. **Complex Script Ligatures:** HarfBuzz (via Pango on Linux), DirectWrite (Windows), and Core Text (macOS) automatically apply standard typography features: `liga` (standard ligatures), `clig` (contextual ligatures), and `ccmp` (glyph composition/decomposition).
3. **Combining Marks:** Combining diacritical marks (e.g. accents, umlauts, vowel marks) are positioned above or below base characters using font mark-to-base (`mkmk`, `mark`) tables.
4. **Color Emoji Support:** Color fonts (COLR/CPAL on Direct2D, CBDT/CFF2 on FreeType/Cairo, Apple Color Emoji on macOS) render natively. If color emoji capability is unavailable on a legacy backend, single-color fallback glyphs are rendered without error.

---

## 7. Layout Origins & Coordinate System

### Top-Left vs Baseline Contract

Traditional graphic contexts (such as Cairo and Core Graphics) draw text with an origin at the baseline of the first character. This causes severe positioning bugs for developers who assume $(x, y)$ is the bounding box origin.

In Native GUI:
- `draw_text(Point::new(x, y), ...)` specifies that the **top-left corner of the first line's bounding box** is positioned at $(x, y)$.
- To align text by baseline (e.g. aligning a custom label with a native text input), applications query metrics:
  ```rust
  let metrics = ui.measure_text(text, &spec)?;
  let baseline_y = target_baseline - metrics.first_baseline;
  draw.draw_text(Point::new(x, baseline_y), text, &spec, color)?;
  ```

```
(x, y) +--------------------------------------+ <-- Top edge of layout
       |  Ascender height                     |
       |  ----------------------------------  | <-- Baseline (first_baseline)
       |  Descender height                    |
       +--------------------------------------+ <-- Bottom edge of line
```

---

## 8. Deterministic Mock Test Oracle & Conformance Scenarios

### Headless Mock Layout Engine

To enable deterministic L1/L2 testing in headless CI environments without OS font stacks, `MockBackend` incorporates a predictable layout oracle:

- Uses fixed character-cell metrics for known font families:
  $$\text{char\_width} = \text{size\_pt} \times 0.6, \quad \text{line\_height} = \text{size\_pt} \times 1.25, \quad \text{ascent} = \text{size\_pt} \times 0.95$$
- Implements deterministic Unicode line-break algorithms (UAX #14) for whitespace wrapping.
- Records layout calls, metrics queries, and text parameters in `MockCanvasTextState`.

### Conformance Test Suite

| Test ID | Name | Scenario & Verification Assertion |
|---|---|---|
| **TXT-001** | `measure_empty_string` | Measuring `""` returns `size: Size::zero()`, `line_count: 0`, and empty line list. |
| **TXT-002** | `single_line_bounds` | Single line without wrapping returns non-zero width, height, and matching single line metrics. |
| **TXT-003** | `max_width_word_wrapping` | String `"Alpha Beta Gamma"` with `max_width` wrapping after each word yields `line_count: 3`. |
| **TXT-004** | `text_alignments` | Verifies `Start`, `Center`, `End`, and `Justify` produce predictable line offsets within `max_width`. |
| **TXT-005** | `multiline_line_spacing` | Increasing `line_spacing` from `1.0` to `2.0` doubles the vertical distance between consecutive baselines. |
| **TXT-006** | `measurement_drawing_invariance` | Asserts that `measure_text` followed by `draw_text` produces bounds strictly enclosing all output. |
| **TXT-007** | `unicode_combining_character_count` | String `"e\u{0301}"` (é) is treated as a single cluster and does not advance by two full character widths. |
| **TXT-008** | `bidirectional_reordering` | Mixed Hebrew/English string orders runs according to Unicode BiDi rules; does not panic. |
| **TXT-009** | `font_fallback_chain` | Missing glyph in primary family falls back to secondary family in `families` chain. |
| **TXT-010** | `text_clipping_to_max_height` | `max_height` constraint truncates or hides overflow lines exceeding vertical limit. |
| **TXT-011** | `deterministic_mock_oracle` | Mock engine reproduces byte-identical metrics across runs on Windows, Linux, and macOS. |

---

## 9. Performance Gates & Caching Policy

Text layout and font shaping involve heavy CPU processing (font file parsing, HarfBuzz shaping, glyph cache lookups). Strict performance constraints apply:

1. **Backend Layout Caching:**
   - Backends must cache constructed native layout objects (`IDWriteTextLayout`, `PangoLayout`, `CTFramesetter`) when replaying retained scenes.
   - Replaying a retained `CanvasScene` during expose/refresh events must incur **0 font allocations** and **0 text re-shapings**.
2. **Font Descriptor Interning:**
   - Font family strings and font descriptions are interned or cached in the backend to avoid repetitive OS font enumeration.
3. **Calibrated Performance Budget:**
   - Shaping and measuring 100 paragraphs of text (50 words each) must complete in $\le 5.0\text{ ms}$ on standard desktop CPU.
   - Drawing 1,000 distinct text labels in a single Canvas scene must execute in $\le 16.6\text{ ms}$ (sustained 60 Hz).

---

## 10. Capability Gating, Deprecation & Non-Goals

### Capability Identifiers

- `"canvas_text_layout"` — Base support for multi-line wrapped text layout and measurement.
- `"canvas_text_bidi"` — Support for bidirectional Unicode text reordering.
- `"canvas_text_color_emoji"` — Support for multi-colored emoji glyph rendering.

### Migration & Deprecation of Legacy `CanvasPrimitive::Text`

1. **Deprecation Phase:** Mark `CanvasPrimitive::Text { pos, text, color, size }` as deprecated with a compiler warning pointing to `CanvasRecorder::draw_text`.
2. **Compatibility Lowering:** The backend lowering layer translates legacy `Text` primitives to a default `TextLayoutSpec` with `font: CanvasFont::new("sans-serif", size as f32)`, `wrap: TextWrap::None`, and converts the baseline coordinate to top-left bounds.
3. **Removal:** Remove `CanvasPrimitive::Text` completely in the next major API break.

### Explicit Non-Goals

- **No Rich Text / HTML Markup Parser in Canvas:** `TextLayoutSpec` applies uniform styling to the text block. Inline bold/italic markup spans belong in higher-level rich text widgets (such as `StyledText` B-077 or Markdown previewers), not in the low-level 2D Canvas layout primitive.
- **No Text Editing / Caret Management:** Canvas text layout is for rendering and measurement. Caret blinking, text selection, and IME input composition belong in `TextInput`, `TextArea`, or `StyledText`.
- **No Arbitrary Glyph Vector Outline Extraction:** Access to raw bezier curves of individual glyphs is not part of the portable Canvas tier (deferred to non-portable extensions DRAW-012).
