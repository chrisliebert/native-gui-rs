//! Backend-free compile prototype for the frozen Canvas API (B-120 / DRAW-002).
//!
//! This file deliberately owns **no public crate API**: it fixes the vocabulary
//! from `docs/design/canvas-api-rfc.md` in compilable code so the implementation rows
//! (B-121–B-131) can adopt it without a parallel design. The prototype uses
//! owned `f32` geometry, validates synchronously at record time, and keeps
//! resources (`ImageId`, `TextLayoutId`) as opaque ids owned by `Ui` later.
//!
//! Run `cargo test --example canvas_api_prototype` for the validation
//! semantics; `cargo run --example canvas_api_prototype` records a demo scene.

#![allow(dead_code)]

use std::fmt;

/// Portable scalar type (RFC §4: owned `f32` geometry).
pub type Scalar = f32;

/// Straight-alpha RGBA color (portable tier).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {
    pub const WHITE: Self = Self::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// A point in Canvas DIPs (top-left origin).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Point {
    pub x: Scalar,
    pub y: Scalar,
}

impl Point {
    pub const fn new(x: Scalar, y: Scalar) -> Self {
        Self { x, y }
    }
}

/// A logical size in Canvas DIPs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size {
    pub width: Scalar,
    pub height: Scalar,
}

impl Size {
    pub const fn new(width: Scalar, height: Scalar) -> Self {
        Self { width, height }
    }

    fn is_finite(&self) -> bool {
        self.width.is_finite() && self.height.is_finite()
    }
}

/// An axis-aligned rectangle in Canvas DIPs.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: Scalar,
    pub y: Scalar,
    pub width: Scalar,
    pub height: Scalar,
}

impl Rect {
    pub const fn new(x: Scalar, y: Scalar, width: Scalar, height: Scalar) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// An affine transform (column-major linear part plus translation).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Affine {
    pub a: Scalar,
    pub b: Scalar,
    pub c: Scalar,
    pub d: Scalar,
    pub e: Scalar,
    pub f: Scalar,
}

impl Affine {
    pub const IDENTITY: Self = Self::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);

    pub const fn new(a: Scalar, b: Scalar, c: Scalar, d: Scalar, e: Scalar, f: Scalar) -> Self {
        Self { a, b, c, d, e, f }
    }

    pub const fn translate(x: Scalar, y: Scalar) -> Self {
        Self::new(1.0, 0.0, 0.0, 1.0, x, y)
    }

    fn is_finite(&self) -> bool {
        self.a.is_finite()
            && self.b.is_finite()
            && self.c.is_finite()
            && self.d.is_finite()
            && self.e.is_finite()
            && self.f.is_finite()
    }
}

/// Path segments (RFC §4); fill/stroke commands lower to these.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathSegment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo { ctrl: Point, to: Point },
    CubicTo { c1: Point, c2: Point, to: Point },
    Close,
}

/// A path is a segment list; empty paths are rejected at record time.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Path {
    pub segments: Vec<PathSegment>,
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(mut self, point: Point) -> Self {
        self.segments.push(PathSegment::MoveTo(point));
        self
    }

    pub fn line_to(mut self, point: Point) -> Self {
        self.segments.push(PathSegment::LineTo(point));
        self
    }

    fn is_valid(&self) -> bool {
        !self.segments.is_empty()
            && self.segments.iter().all(|segment| match segment {
                PathSegment::MoveTo(point) | PathSegment::LineTo(point) => {
                    point.x.is_finite() && point.y.is_finite()
                }
                PathSegment::QuadTo { ctrl, to } => {
                    ctrl.x.is_finite() && ctrl.y.is_finite() && to.x.is_finite() && to.y.is_finite()
                }
                PathSegment::CubicTo { c1, c2, to } => {
                    c1.x.is_finite()
                        && c1.y.is_finite()
                        && c2.x.is_finite()
                        && c2.y.is_finite()
                        && to.x.is_finite()
                        && to.y.is_finite()
                }
                PathSegment::Close => true,
            })
    }
}

/// Fill rule for paths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

/// Image sampling mode (portable tier).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageSampling {
    Nearest,
    Linear,
}

/// Opaque image-resource handle; `Ui::load_canvas_image` mints these later.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ImageId(pub u64);

/// Opaque text-layout handle; the layout engine mints these later.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextLayoutId(pub u64);

/// One recorded command.
#[derive(Clone, PartialEq, Debug)]
pub enum CanvasCommand {
    Clear {
        color: Rgba8,
    },
    FillRect {
        rect: Rect,
        color: Rgba8,
    },
    StrokeRect {
        rect: Rect,
        width: Scalar,
        color: Rgba8,
    },
    FillEllipse {
        rect: Rect,
        color: Rgba8,
    },
    StrokeEllipse {
        rect: Rect,
        width: Scalar,
        color: Rgba8,
    },
    FillPath {
        path: Path,
        rule: FillRule,
        color: Rgba8,
    },
    StrokePath {
        path: Path,
        width: Scalar,
        color: Rgba8,
    },
    DrawImage {
        image: ImageId,
        source: Rect,
        dest: Rect,
        sampling: ImageSampling,
        opacity: Scalar,
    },
    DrawText {
        layout: TextLayoutId,
        origin: Point,
    },
    Transform {
        transform: Affine,
    },
    ClipRect {
        rect: Rect,
    },
    Save,
    Restore,
}

/// Record-time validation failures (RFC §5). The implementation rows map these
/// onto `GuiError` variants; they never reach a renderer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CanvasError {
    /// Geometry or transforms contain NaN/infinities.
    NonFiniteGeometry,
    /// A width/height was negative.
    NegativeExtent,
    /// Opacity outside `0.0..=1.0`.
    InvalidOpacity,
    /// `restore` without a matching `save`.
    RestoreWithoutSave,
    /// `save` nesting exceeded the documented limit.
    SaveDepthExceeded,
    /// Leftover `save` depth when recording finished.
    UnbalancedSave,
    /// The command limit was exceeded.
    CommandLimitExceeded,
    /// A path or layout reference was empty/invalid.
    EmptyPath,
}

impl fmt::Display for CanvasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            CanvasError::NonFiniteGeometry => "canvas geometry must be finite",
            CanvasError::NegativeExtent => "canvas extents must not be negative",
            CanvasError::InvalidOpacity => "opacity must be within 0.0..=1.0",
            CanvasError::RestoreWithoutSave => "restore without a matching save",
            CanvasError::SaveDepthExceeded => "canvas save depth exceeded",
            CanvasError::UnbalancedSave => "canvas scene has an unbalanced save",
            CanvasError::CommandLimitExceeded => "canvas command limit exceeded",
            CanvasError::EmptyPath => "canvas paths must contain at least one segment",
        };
        write!(f, "{message}")
    }
}

impl std::error::Error for CanvasError {}

/// Maximum `save` nesting per scene.
pub const MAX_SAVE_DEPTH: u32 = 16;
/// Maximum commands per scene.
pub const MAX_COMMANDS: usize = 100_000;

/// An immutable display list plus its logical design surface.
#[derive(Clone, PartialEq, Debug)]
pub struct CanvasScene {
    pub content_size: Size,
    pub commands: Vec<CanvasCommand>,
}

impl CanvasScene {
    /// Records a scene; body errors and validation errors are returned
    /// synchronously (RFC §5).
    pub fn record(
        content_size: Size,
        body: impl FnOnce(&mut CanvasRecorder) -> Result<(), CanvasError>,
    ) -> Result<Self, CanvasError> {
        if !content_size.is_finite() {
            return Err(CanvasError::NonFiniteGeometry);
        }
        let mut recorder = CanvasRecorder {
            content_size,
            commands: Vec::new(),
            save_depth: 0,
        };
        body(&mut recorder)?;
        if recorder.save_depth != 0 {
            return Err(CanvasError::UnbalancedSave);
        }
        Ok(Self {
            content_size,
            commands: recorder.commands,
        })
    }
}

/// Immediate-feeling recorder; owns no native context.
pub struct CanvasRecorder {
    content_size: Size,
    commands: Vec<CanvasCommand>,
    save_depth: u32,
}

impl CanvasRecorder {
    pub fn content_size(&self) -> Size {
        self.content_size
    }

    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    /// Opaque background as the first (or any) command.
    pub fn clear(&mut self, color: Rgba8) -> Result<(), CanvasError> {
        self.push(CanvasCommand::Clear { color })
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Rgba8) -> Result<(), CanvasError> {
        check_rect(&rect)?;
        self.push(CanvasCommand::FillRect { rect, color })
    }

    pub fn stroke_rect(
        &mut self,
        rect: Rect,
        width: Scalar,
        color: Rgba8,
    ) -> Result<(), CanvasError> {
        check_rect(&rect)?;
        check_width(width)?;
        self.push(CanvasCommand::StrokeRect { rect, width, color })
    }

    pub fn fill_ellipse(&mut self, rect: Rect, color: Rgba8) -> Result<(), CanvasError> {
        check_rect(&rect)?;
        self.push(CanvasCommand::FillEllipse { rect, color })
    }

    pub fn stroke_ellipse(
        &mut self,
        rect: Rect,
        width: Scalar,
        color: Rgba8,
    ) -> Result<(), CanvasError> {
        check_rect(&rect)?;
        check_width(width)?;
        self.push(CanvasCommand::StrokeEllipse { rect, width, color })
    }

    pub fn fill_path(
        &mut self,
        path: &Path,
        rule: FillRule,
        color: Rgba8,
    ) -> Result<(), CanvasError> {
        if !path.is_valid() {
            return Err(CanvasError::EmptyPath);
        }
        self.push(CanvasCommand::FillPath {
            path: path.clone(),
            rule,
            color,
        })
    }

    pub fn stroke_path(
        &mut self,
        path: &Path,
        width: Scalar,
        color: Rgba8,
    ) -> Result<(), CanvasError> {
        if !path.is_valid() {
            return Err(CanvasError::EmptyPath);
        }
        check_width(width)?;
        self.push(CanvasCommand::StrokePath {
            path: path.clone(),
            width,
            color,
        })
    }

    pub fn draw_image(
        &mut self,
        image: ImageId,
        source: Rect,
        dest: Rect,
        sampling: ImageSampling,
        opacity: Scalar,
    ) -> Result<(), CanvasError> {
        check_rect(&source)?;
        check_rect(&dest)?;
        if !(0.0..=1.0).contains(&opacity) {
            return Err(CanvasError::InvalidOpacity);
        }
        self.push(CanvasCommand::DrawImage {
            image,
            source,
            dest,
            sampling,
            opacity,
        })
    }

    pub fn draw_text(&mut self, layout: TextLayoutId, origin: Point) -> Result<(), CanvasError> {
        if !origin.x.is_finite() || !origin.y.is_finite() {
            return Err(CanvasError::NonFiniteGeometry);
        }
        self.push(CanvasCommand::DrawText { layout, origin })
    }

    pub fn transform(&mut self, transform: Affine) -> Result<(), CanvasError> {
        if !transform.is_finite() {
            return Err(CanvasError::NonFiniteGeometry);
        }
        self.push(CanvasCommand::Transform { transform })
    }

    pub fn clip_rect(&mut self, rect: Rect) -> Result<(), CanvasError> {
        check_rect(&rect)?;
        self.push(CanvasCommand::ClipRect { rect })
    }

    /// Low-level save for generated code; prefer [`Self::with_save`].
    pub fn save(&mut self) -> Result<(), CanvasError> {
        if self.save_depth >= MAX_SAVE_DEPTH {
            return Err(CanvasError::SaveDepthExceeded);
        }
        self.save_depth += 1;
        self.push(CanvasCommand::Save)
    }

    /// Low-level restore for generated code; errors when unbalanced.
    pub fn restore(&mut self) -> Result<(), CanvasError> {
        if self.save_depth == 0 {
            return Err(CanvasError::RestoreWithoutSave);
        }
        self.save_depth -= 1;
        self.push(CanvasCommand::Restore)
    }

    /// Statically balanced save/restore: the body runs inside the saved state
    /// and the state is restored even when the body fails.
    pub fn with_save<R>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<R, CanvasError>,
    ) -> Result<R, CanvasError> {
        self.save()?;
        let result = body(self);
        let restore = self.restore();
        match (result, restore) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
        }
    }

    fn push(&mut self, command: CanvasCommand) -> Result<(), CanvasError> {
        if self.commands.len() >= MAX_COMMANDS {
            return Err(CanvasError::CommandLimitExceeded);
        }
        self.commands.push(command);
        Ok(())
    }
}

fn check_rect(rect: &Rect) -> Result<(), CanvasError> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
    {
        return Err(CanvasError::NonFiniteGeometry);
    }
    if rect.width < 0.0 || rect.height < 0.0 {
        return Err(CanvasError::NegativeExtent);
    }
    Ok(())
}

fn check_width(width: Scalar) -> Result<(), CanvasError> {
    if !width.is_finite() {
        return Err(CanvasError::NonFiniteGeometry);
    }
    if width <= 0.0 {
        return Err(CanvasError::NegativeExtent);
    }
    Ok(())
}

fn main() {
    // Records the RFC's illustration so `cargo run` shows the shape in action.
    let scene = CanvasScene::record(Size::new(640.0, 480.0), |draw| {
        draw.clear(Rgba8::WHITE)?;
        draw.fill_rect(
            Rect::new(16.0, 16.0, 120.0, 40.0),
            Rgba8::rgb(225, 239, 255),
        )?;
        draw.stroke_rect(
            Rect::new(16.0, 16.0, 120.0, 40.0),
            2.0,
            Rgba8::rgb(28, 105, 190),
        )?;
        draw.with_save(|draw| {
            draw.transform(Affine::translate(160.0, 24.0))?;
            draw.clip_rect(Rect::new(0.0, 0.0, 300.0, 80.0))?;
            draw.draw_text(TextLayoutId(1), Point::new(0.0, 0.0))
        })?;
        Ok(())
    })
    .expect("prototype scene records");

    println!(
        "canvas_api_prototype: recorded {} commands for a {}x{} content size",
        scene.commands.len(),
        scene.content_size.width,
        scene.content_size.height
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_captures_commands_and_content_size() {
        let scene = CanvasScene::record(Size::new(320.0, 200.0), |draw| {
            draw.clear(Rgba8::WHITE)?;
            draw.fill_rect(Rect::new(0.0, 0.0, 10.0, 10.0), Rgba8::rgb(1, 2, 3))
        })
        .expect("scene records");

        assert_eq!(scene.content_size, Size::new(320.0, 200.0));
        assert_eq!(
            scene.commands,
            vec![
                CanvasCommand::Clear {
                    color: Rgba8::WHITE
                },
                CanvasCommand::FillRect {
                    rect: Rect::new(0.0, 0.0, 10.0, 10.0),
                    color: Rgba8::rgb(1, 2, 3),
                },
            ]
        );
    }

    #[test]
    fn non_finite_geometry_fails_at_record_time() {
        let error = CanvasScene::record(Size::new(100.0, 100.0), |draw| {
            draw.fill_rect(Rect::new(0.0, 0.0, f32::NAN, 10.0), Rgba8::WHITE)
        })
        .expect_err("NaN width must be rejected");
        assert_eq!(error, CanvasError::NonFiniteGeometry);

        let error = CanvasScene::record(Size::new(100.0, 100.0), |draw| {
            draw.fill_rect(Rect::new(0.0, 0.0, -4.0, 10.0), Rgba8::WHITE)
        })
        .expect_err("negative width must be rejected");
        assert_eq!(error, CanvasError::NegativeExtent);
    }

    #[test]
    fn unbalanced_low_level_save_fails_at_finish() {
        let error = CanvasScene::record(Size::new(100.0, 100.0), |draw| {
            draw.save()?;
            Ok(())
        })
        .expect_err("leftover save depth must be rejected");
        assert_eq!(error, CanvasError::UnbalancedSave);

        let error = CanvasScene::record(Size::new(100.0, 100.0), |draw| draw.restore())
            .expect_err("restore without save must be rejected");
        assert_eq!(error, CanvasError::RestoreWithoutSave);
    }

    #[test]
    fn with_save_balances_even_when_the_body_errors() {
        let error = CanvasScene::record(Size::new(100.0, 100.0), |draw| {
            draw.with_save(|draw| {
                draw.fill_rect(Rect::new(0.0, 0.0, f32::INFINITY, 1.0), Rgba8::WHITE)
            })?;
            Ok(())
        })
        .expect_err("body error propagates");
        assert_eq!(error, CanvasError::NonFiniteGeometry);

        let scene = CanvasScene::record(Size::new(100.0, 100.0), |draw| {
            draw.with_save(|draw| draw.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Rgba8::WHITE))?;
            Ok(())
        })
        .expect("balanced record succeeds");
        assert_eq!(
            scene.commands,
            vec![
                CanvasCommand::Save,
                CanvasCommand::FillRect {
                    rect: Rect::new(0.0, 0.0, 1.0, 1.0),
                    color: Rgba8::WHITE,
                },
                CanvasCommand::Restore,
            ]
        );
    }

    #[test]
    fn opacity_and_paths_are_validated() {
        let error = CanvasScene::record(Size::new(10.0, 10.0), |draw| {
            draw.draw_image(
                ImageId(1),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                Rect::new(0.0, 0.0, 1.0, 1.0),
                ImageSampling::Linear,
                1.5,
            )
        })
        .expect_err("opacity above 1.0 must be rejected");
        assert_eq!(error, CanvasError::InvalidOpacity);

        let error = CanvasScene::record(Size::new(10.0, 10.0), |draw| {
            draw.fill_path(&Path::new(), FillRule::NonZero, Rgba8::WHITE)
        })
        .expect_err("empty paths must be rejected");
        assert_eq!(error, CanvasError::EmptyPath);
    }

    #[test]
    fn save_depth_limit_is_enforced() {
        let error = CanvasScene::record(Size::new(10.0, 10.0), |draw| {
            for _ in 0..=MAX_SAVE_DEPTH {
                draw.save()?;
            }
            Ok(())
        })
        .expect_err("save depth limit must be enforced");
        assert_eq!(error, CanvasError::SaveDepthExceeded);
    }
}
