//! Viewer canvas interactive bridge for the photo gallery (PG-117, B-619, B-245).
//!
//! Connects the pure layout zoom/pan coordinate engine to pointer wheel zoom,
//! drag pan gestures, 1:1 and fit toggles, keyboard shortcuts, typed canvas image
//! resource lifecycles, and damage region invalidation per
//! <https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/pg-117-viewer-zoom-pan-contract.md>.
//!
//! Keeping this interactive bridge backend-agnostic makes the entire viewer gesture
//! and state machine testable headlessly without native window dependencies.

#![allow(dead_code)]
#![allow(unused_imports)]

#[cfg(not(test_standalone))]
use super::layout::{
    apply_pan_delta, clamp_pan, clamp_zoom_scale, damage_rect_to_screen,
    filter_mode_for_scale, forward_transform, inverse_transform, pan_for_focal_zoom,
    reset_actual_size as layout_reset_actual_size, validate_zoom_pan_capabilities,
    zoom_in_scale, zoom_out_scale, zoom_to_fit as layout_zoom_to_fit, CanvasCapabilities,
    CanvasFilterMode, ViewerZoomPan, DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, ZOOM_100_PERCENT,
    ZOOM_LADDER, ZOOM_PERCENTAGES,
};

#[cfg(test_standalone)]
#[path = "layout.rs"]
mod layout;

#[allow(unused_imports)]
#[cfg(test_standalone)]
use layout::{
    apply_pan_delta, clamp_pan, clamp_zoom_scale, damage_rect_to_screen,
    filter_mode_for_scale, forward_transform, inverse_transform, pan_for_focal_zoom,
    reset_actual_size as layout_reset_actual_size, validate_zoom_pan_capabilities,
    zoom_in_scale, zoom_out_scale, zoom_to_fit as layout_zoom_to_fit, CanvasCapabilities,
    CanvasFilterMode, ViewerZoomPan, DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, ZOOM_100_PERCENT,
    ZOOM_LADDER, ZOOM_PERCENTAGES,
};

/// Maximum GPU texture dimension (16384 x 16384, PG-117 section 5.4).
pub const MAX_TEXTURE_DIMENSION: u32 = 16384;

/// Memory ceiling for uncompressed RGBA texture cache (256 MB, PG-117 section 9.2).
pub const MAX_TEXTURE_MEMORY_BYTES: usize = 256 * 1024 * 1024;

/// Default step distance in pixels for keyboard arrow panning.
pub const DEFAULT_PAN_STEP: f64 = 50.0;

/// Viewer interaction errors conforming to PG-117 contracts.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewerError {
    /// Capability fallback error returned when backend lacks affine transforms (PG117-014).
    UnsupportedCapability(&'static str),
    /// Dimension cap exceeded (> 16384x16384, PG-117 section 5.4).
    DimensionLimitExceeded { width: u32, height: u32, max: u32 },
    /// Texture memory allocation exceeded 256 MB ceiling (PG-117 section 9.2).
    MemoryCeilingExceeded { bytes: usize, max: usize },
    /// Viewport dimensions are zero or invalid.
    InvalidViewport { width: f64, height: f64 },
    /// No photo is currently loaded in the viewer.
    NoActiveImage,
}

impl std::fmt::Display for ViewerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedCapability(cap) => write!(f, "unsupported canvas capability: {cap}"),
            Self::DimensionLimitExceeded { width, height, max } => {
                write!(f, "image dimensions ({width}x{height}) exceed maximum cap {max}")
            }
            Self::MemoryCeilingExceeded { bytes, max } => {
                write!(f, "texture allocation ({bytes} bytes) exceeds ceiling {max} bytes")
            }
            Self::InvalidViewport { width, height } => {
                write!(f, "invalid viewport dimensions ({width}x{height})")
            }
            Self::NoActiveImage => write!(f, "no active image loaded in viewer"),
        }
    }
}

impl std::error::Error for ViewerError {}

/// Pointer button identifier for canvas interactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PointerButton {
    #[default]
    Primary,
    Secondary,
    Middle,
}

/// Keyboard modifier keys active during a pointer or key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyModifiers {
    pub const fn none() -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }

    pub const fn ctrl() -> Self {
        Self {
            ctrl: true,
            shift: false,
            alt: false,
            meta: false,
        }
    }

    pub const fn shift() -> Self {
        Self {
            ctrl: false,
            shift: true,
            alt: false,
            meta: false,
        }
    }

    pub const fn is_command(&self) -> bool {
        self.ctrl || self.meta
    }
}

/// Discrete viewer key actions mapped from keyboard shortcuts (PG-117 section 3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerKeyAction {
    /// Zoom in (`Ctrl + +` / `+` / `=`)
    ZoomIn,
    /// Zoom out (`Ctrl + -` / `-`)
    ZoomOut,
    /// Reset to Actual Size 100% 1:1 (`Ctrl + 0`)
    ActualSize,
    /// Zoom to Fit (`F` / `Ctrl + Shift + 0`)
    ZoomToFit,
    /// Pan left (Left arrow)
    PanLeft,
    /// Pan right (Right arrow)
    PanRight,
    /// Pan up (Up arrow)
    PanUp,
    /// Pan down (Down arrow)
    PanDown,
    /// Toggle Fit / 1:1 (`Space`)
    ToggleFit,
    /// Escape key (cancels drag or exits fullscreen/slideshow)
    Escape,
    /// Step to next photo (`PageDown` / `n`)
    NextPhoto,
    /// Step to previous photo (`PageUp` / `p`)
    PrevPhoto,
}

/// Maps raw key names and modifiers to discrete [`ViewerKeyAction`]s.
pub fn map_key_to_action(key_name: &str, modifiers: KeyModifiers) -> Option<ViewerKeyAction> {
    match key_name {
        "+" | "=" | "KeyPadAdd" | "Add" => Some(ViewerKeyAction::ZoomIn),
        "-" | "_" | "KeyPadSubtract" | "Subtract" => Some(ViewerKeyAction::ZoomOut),
        "0" if modifiers.is_command() && modifiers.shift => Some(ViewerKeyAction::ZoomToFit),
        "0" if modifiers.is_command() => Some(ViewerKeyAction::ActualSize),
        "f" | "F" if !modifiers.is_command() => Some(ViewerKeyAction::ZoomToFit),
        "ArrowLeft" | "Left" if modifiers.is_command() || modifiers.alt => {
            Some(ViewerKeyAction::PanLeft)
        }
        "ArrowRight" | "Right" if modifiers.is_command() || modifiers.alt => {
            Some(ViewerKeyAction::PanRight)
        }
        "ArrowUp" | "Up" => Some(ViewerKeyAction::PanUp),
        "ArrowDown" | "Down" => Some(ViewerKeyAction::PanDown),
        "ArrowLeft" | "Left" => Some(ViewerKeyAction::PanLeft),
        "ArrowRight" | "Right" => Some(ViewerKeyAction::PanRight),
        " " | "Space" => Some(ViewerKeyAction::ToggleFit),
        "Escape" => Some(ViewerKeyAction::Escape),
        "PageDown" | "n" | "N" => Some(ViewerKeyAction::NextPhoto),
        "PageUp" | "p" | "P" => Some(ViewerKeyAction::PrevPhoto),
        _ => None,
    }
}

/// Interactive pointer drag gesture state machine (PG-117 section 4.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GestureState {
    /// No pointer gesture active.
    Idle,
    /// Active drag pan gesture tracking starting and current coordinates.
    Dragging {
        start_x: f64,
        start_y: f64,
        base_pan_x: f64,
        base_pan_y: f64,
        current_x: f64,
        current_y: f64,
    },
}

impl Default for GestureState {
    fn default() -> Self {
        Self::Idle
    }
}

impl GestureState {
    pub fn is_dragging(&self) -> bool {
        matches!(self, Self::Dragging { .. })
    }

    pub fn drag_delta(&self) -> Option<(f64, f64)> {
        match self {
            Self::Dragging {
                start_x,
                start_y,
                current_x,
                current_y,
                ..
            } => Some((current_x - start_x, current_y - start_y)),
            Self::Idle => None,
        }
    }
}

/// Active viewer display presentation mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewerDisplayMode {
    /// Fit-to-window mode (preserves aspect ratio, centered).
    Fit,
    /// 100% natural 1:1 pixel scaling.
    ActualSize,
    /// Arbitrary discrete scale from ladder (e.g. 200%, 50%).
    CustomZoom(f64),
    /// Headless or non-accelerated fallback to fit-only (PG-117 section 7).
    FallbackFitOnly,
}

impl Default for ViewerDisplayMode {
    fn default() -> Self {
        Self::Fit
    }
}

/// Screen damage invalidation region (PG-117 section 6).
#[derive(Debug, Clone, PartialEq)]
pub enum ViewerDamage {
    /// No visual repaint needed.
    None,
    /// Entire canvas viewport invalidated.
    FullViewport,
    /// Partial sub-rectangle in screen pixel coordinates `[x1, y1, x2, y2]`.
    Partial { x1: f64, y1: f64, x2: f64, y2: f64 },
}

impl ViewerDamage {
    pub fn is_damaged(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn bounds(&self, viewport_w: f64, viewport_h: f64) -> Option<(f64, f64, f64, f64)> {
        match self {
            Self::None => None,
            Self::FullViewport => Some((0.0, 0.0, viewport_w, viewport_h)),
            Self::Partial { x1, y1, x2, y2 } => Some((*x1, *y1, *x2, *y2)),
        }
    }
}

/// Retained typed image resource handle registered with canvas backend (PG-117 section 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageResourceHandle {
    pub resource_id: u64,
    pub width: u32,
    pub height: u32,
    pub allocated_bytes: usize,
}

impl ImageResourceHandle {
    pub fn new(resource_id: u64, width: u32, height: u32, bpp: usize) -> Result<Self, ViewerError> {
        if width > MAX_TEXTURE_DIMENSION || height > MAX_TEXTURE_DIMENSION {
            return Err(ViewerError::DimensionLimitExceeded {
                width,
                height,
                max: MAX_TEXTURE_DIMENSION,
            });
        }
        let allocated_bytes = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(bpp.max(1));
        if allocated_bytes > MAX_TEXTURE_MEMORY_BYTES {
            return Err(ViewerError::MemoryCeilingExceeded {
                bytes: allocated_bytes,
                max: MAX_TEXTURE_MEMORY_BYTES,
            });
        }
        Ok(Self {
            resource_id,
            width,
            height,
            allocated_bytes,
        })
    }
}

/// Interactive bridge connecting canvas events, pointer gestures, and layout zoom/pan engine.
///
/// Implements full normative PG-117 contract conformance:
/// - PG117-001..004: Forward and inverse affine matrix transformation.
/// - PG117-005..007: Discrete zoom ladder steps, backward stepping, and bounds clamping.
/// - PG117-008: Cursor focal point invariance across scale changes.
/// - PG117-009: Pointer drag delta accumulation and drag-pan physics.
/// - PG117-010..011: Viewport boundary clamping for oversized images and centering for undersized images.
/// - PG117-012..013: Reset to Actual Size and Zoom to Fit.
/// - PG117-014: Fallback refusal on non-transform-capable backends.
/// - PG117-015: Resource lifecycle eviction on photo swap and zero-leak cleanup on close.
#[derive(Debug, Clone)]
pub struct ViewerInteractionBridge {
    pub zoom_pan: ViewerZoomPan,
    pub viewport_width: f64,
    pub viewport_height: f64,
    pub image_width: f64,
    pub image_height: f64,
    pub display_mode: ViewerDisplayMode,
    pub gesture_state: GestureState,
    pub capabilities: CanvasCapabilities,
    pub active_resource: Option<ImageResourceHandle>,
    pub dirty: bool,
    pub last_damage: ViewerDamage,
    pub pan_step_distance: f64,
    pub status_message: String,
}

impl ViewerInteractionBridge {
    /// Creates a new viewer interaction bridge with negotiated backend capabilities.
    pub fn new(capabilities: CanvasCapabilities) -> Self {
        let display_mode = if capabilities.supports_zoom_pan() {
            ViewerDisplayMode::Fit
        } else {
            ViewerDisplayMode::FallbackFitOnly
        };
        let mut bridge = Self {
            zoom_pan: ViewerZoomPan::identity(),
            viewport_width: 800.0,
            viewport_height: 600.0,
            image_width: 0.0,
            image_height: 0.0,
            display_mode,
            gesture_state: GestureState::Idle,
            capabilities,
            active_resource: None,
            dirty: false,
            last_damage: ViewerDamage::None,
            pan_step_distance: DEFAULT_PAN_STEP,
            status_message: String::new(),
        };
        bridge.update_status_message();
        bridge
    }

    /// Builder method configuring initial viewport dimensions.
    pub fn with_viewport(mut self, width: f64, height: f64) -> Self {
        self.set_viewport_size(width, height);
        self
    }

    /// Updates canvas viewport dimensions and adjusts boundary clamping.
    pub fn set_viewport_size(&mut self, width: f64, height: f64) -> ViewerDamage {
        if width > 0.0 && height > 0.0 {
            self.viewport_width = width;
            self.viewport_height = height;
            if self.has_image() {
                match self.display_mode {
                    ViewerDisplayMode::Fit | ViewerDisplayMode::FallbackFitOnly => {
                        self.zoom_pan.zoom_to_fit(
                            (self.viewport_width, self.viewport_height),
                            (self.image_width, self.image_height),
                        );
                    }
                    _ => {
                        self.zoom_pan.clamp(
                            (self.viewport_width, self.viewport_height),
                            (self.image_width, self.image_height),
                        );
                    }
                }
            }
            self.dirty = true;
            self.last_damage = ViewerDamage::FullViewport;
            self.update_status_message();
            ViewerDamage::FullViewport
        } else {
            ViewerDamage::None
        }
    }

    /// Registers a new photo image resource, evicting any previous resource (PG117-015).
    ///
    /// Returns `Ok(Some(old_resource_id))` when an existing texture must be released
    /// by the canvas backend, ensuring zero VRAM accumulation.
    pub fn load_image_resource(
        &mut self,
        resource_id: u64,
        width: u32,
        height: u32,
        bytes_per_pixel: usize,
    ) -> Result<Option<u64>, ViewerError> {
        let handle = ImageResourceHandle::new(resource_id, width, height, bytes_per_pixel)?;

        let old_id = self.active_resource.as_ref().map(|r| r.resource_id);

        self.image_width = width as f64;
        self.image_height = height as f64;
        self.active_resource = Some(handle);
        self.gesture_state = GestureState::Idle;

        // Reset transform state to identity on photo swap (PG117-015)
        self.zoom_pan.reset();

        // Apply initial fit if in fit or fallback mode
        if self.display_mode == ViewerDisplayMode::Fit
            || self.display_mode == ViewerDisplayMode::FallbackFitOnly
        {
            self.zoom_pan.zoom_to_fit(
                (self.viewport_width, self.viewport_height),
                (self.image_width, self.image_height),
            );
        }

        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();

        Ok(old_id)
    }

    /// Closes the viewer pane, resetting transform and unregistering active resources (PG117-015).
    ///
    /// Returns `Some(resource_id)` if an active resource needs backend release.
    pub fn close(&mut self) -> Option<u64> {
        let old_id = self.active_resource.take().map(|r| r.resource_id);
        self.image_width = 0.0;
        self.image_height = 0.0;
        self.zoom_pan.reset();
        self.gesture_state = GestureState::Idle;
        self.dirty = false;
        self.last_damage = ViewerDamage::None;
        self.update_status_message();
        old_id
    }

    /// Handles pointer down event. Initiates drag gesture when primary button is pressed.
    pub fn handle_pointer_down(&mut self, x: f64, y: f64, button: PointerButton) -> ViewerDamage {
        if button == PointerButton::Primary
            && self.has_image()
            && self.capabilities.supports_zoom_pan()
        {
            self.gesture_state = GestureState::Dragging {
                start_x: x,
                start_y: y,
                base_pan_x: self.zoom_pan.pan_x,
                base_pan_y: self.zoom_pan.pan_y,
                current_x: x,
                current_y: y,
            };
        }
        ViewerDamage::None
    }

    /// Handles pointer move event. Accumulates drag delta and clamps to viewport bounds (PG117-009).
    pub fn handle_pointer_move(&mut self, x: f64, y: f64) -> ViewerDamage {
        if let GestureState::Dragging {
            start_x,
            start_y,
            base_pan_x,
            base_pan_y,
            ref mut current_x,
            ref mut current_y,
        } = self.gesture_state
        {
            *current_x = x;
            *current_y = y;

            let delta = (x - start_x, y - start_y);
            let unconstrained = apply_pan_delta((base_pan_x, base_pan_y), delta);
            let clamped = clamp_pan(
                unconstrained,
                (self.viewport_width, self.viewport_height),
                (self.image_width, self.image_height),
                self.zoom_pan.scale,
            );

            self.zoom_pan.pan_x = clamped.0;
            self.zoom_pan.pan_y = clamped.1;

            self.dirty = true;
            self.last_damage = ViewerDamage::FullViewport;
            ViewerDamage::FullViewport
        } else {
            ViewerDamage::None
        }
    }

    /// Handles pointer up event. Completes active drag gesture.
    pub fn handle_pointer_up(&mut self, x: f64, y: f64, button: PointerButton) -> ViewerDamage {
        if button == PointerButton::Primary && self.gesture_state.is_dragging() {
            let _ = self.handle_pointer_move(x, y);
            self.gesture_state = GestureState::Idle;
            self.update_status_message();
            self.dirty = true;
            self.last_damage = ViewerDamage::FullViewport;
            ViewerDamage::FullViewport
        } else {
            ViewerDamage::None
        }
    }

    /// Handles pointer scroll wheel zooming around cursor focal point (PG-117 section 3.2, PG117-008).
    pub fn handle_wheel(
        &mut self,
        cursor_x: f64,
        cursor_y: f64,
        delta_y: f64,
    ) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        if delta_y > 0.0 {
            self.zoom_in_around((cursor_x, cursor_y))
        } else if delta_y < 0.0 {
            self.zoom_out_around((cursor_x, cursor_y))
        } else {
            Ok(ViewerDamage::None)
        }
    }

    /// Handles double-click gesture: toggles between Zoom to Fit and Actual Size 100%.
    pub fn handle_double_click(&mut self, x: f64, y: f64) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        if (self.zoom_pan.scale - ZOOM_100_PERCENT).abs() < 1e-4 {
            Ok(self.zoom_to_fit())
        } else {
            self.set_zoom_scale(ZOOM_100_PERCENT, Some((x, y)))
        }
    }

    /// Handles high-level discrete keyboard navigation and zoom commands.
    pub fn handle_key_action(&mut self, action: ViewerKeyAction) -> Result<ViewerDamage, ViewerError> {
        match action {
            ViewerKeyAction::ZoomIn => self.zoom_in(),
            ViewerKeyAction::ZoomOut => self.zoom_out(),
            ViewerKeyAction::ActualSize => self.reset_actual_size(),
            ViewerKeyAction::ZoomToFit => Ok(self.zoom_to_fit()),
            ViewerKeyAction::PanLeft => self.pan_by(self.pan_step_distance, 0.0),
            ViewerKeyAction::PanRight => self.pan_by(-self.pan_step_distance, 0.0),
            ViewerKeyAction::PanUp => self.pan_by(0.0, self.pan_step_distance),
            ViewerKeyAction::PanDown => self.pan_by(0.0, -self.pan_step_distance),
            ViewerKeyAction::ToggleFit => self.toggle_fit_mode(),
            ViewerKeyAction::Escape => {
                if self.gesture_state.is_dragging() {
                    self.gesture_state = GestureState::Idle;
                    self.zoom_pan.clamp(
                        (self.viewport_width, self.viewport_height),
                        (self.image_width, self.image_height),
                    );
                    self.dirty = true;
                    Ok(ViewerDamage::FullViewport)
                } else {
                    Ok(ViewerDamage::None)
                }
            }
            ViewerKeyAction::NextPhoto | ViewerKeyAction::PrevPhoto => Ok(ViewerDamage::None),
        }
    }

    /// Steps zoom in to next discrete ladder step centered in viewport (PG117-005).
    pub fn zoom_in(&mut self) -> Result<ViewerDamage, ViewerError> {
        let center = (self.viewport_width / 2.0, self.viewport_height / 2.0);
        self.zoom_in_around(center)
    }

    /// Steps zoom out to previous discrete ladder step centered in viewport (PG117-006).
    pub fn zoom_out(&mut self) -> Result<ViewerDamage, ViewerError> {
        let center = (self.viewport_width / 2.0, self.viewport_height / 2.0);
        self.zoom_out_around(center)
    }

    /// Steps zoom in to next discrete ladder step around focal point (PG117-005, PG117-008).
    pub fn zoom_in_around(&mut self, cursor: (f64, f64)) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        self.zoom_pan.zoom_in_around(
            cursor,
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.display_mode = ViewerDisplayMode::CustomZoom(self.zoom_pan.scale);
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        Ok(ViewerDamage::FullViewport)
    }

    /// Steps zoom out to previous discrete ladder step around focal point (PG117-006, PG117-008).
    pub fn zoom_out_around(&mut self, cursor: (f64, f64)) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        self.zoom_pan.zoom_out_around(
            cursor,
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.display_mode = ViewerDisplayMode::CustomZoom(self.zoom_pan.scale);
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        Ok(ViewerDamage::FullViewport)
    }

    /// Sets an explicit scale factor around focal point, clamped to [MIN_ZOOM, MAX_ZOOM].
    pub fn set_zoom_scale(
        &mut self,
        scale: f64,
        cursor: Option<(f64, f64)>,
    ) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        let focal_point = cursor.unwrap_or((self.viewport_width / 2.0, self.viewport_height / 2.0));
        self.zoom_pan.set_scale_around(
            scale,
            focal_point,
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.display_mode = if (self.zoom_pan.scale - ZOOM_100_PERCENT).abs() < 1e-4 {
            ViewerDisplayMode::ActualSize
        } else {
            ViewerDisplayMode::CustomZoom(self.zoom_pan.scale)
        };
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        Ok(ViewerDamage::FullViewport)
    }

    /// Resets scale to 1.00 (Actual Size 1:1) and clamps to boundary (PG117-012).
    pub fn reset_actual_size(&mut self) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        self.zoom_pan.reset_actual_size(
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.display_mode = ViewerDisplayMode::ActualSize;
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        Ok(ViewerDamage::FullViewport)
    }

    /// Computes zoom-to-fit scale and centers image in viewport (PG117-013).
    pub fn zoom_to_fit(&mut self) -> ViewerDamage {
        self.zoom_pan.zoom_to_fit(
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.display_mode = if self.capabilities.supports_zoom_pan() {
            ViewerDisplayMode::Fit
        } else {
            ViewerDisplayMode::FallbackFitOnly
        };
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        ViewerDamage::FullViewport
    }

    /// Toggles between Fit and 1:1 Actual Size.
    pub fn toggle_fit_mode(&mut self) -> Result<ViewerDamage, ViewerError> {
        if self.display_mode == ViewerDisplayMode::FallbackFitOnly {
            return Err(ViewerError::UnsupportedCapability("canvas_affine_transforms"));
        }
        match self.display_mode {
            ViewerDisplayMode::Fit => self.reset_actual_size(),
            _ => Ok(self.zoom_to_fit()),
        }
    }

    /// Pans by relative pixel delta `(dx, dy)` and clamps pan boundaries.
    pub fn pan_by(&mut self, dx: f64, dy: f64) -> Result<ViewerDamage, ViewerError> {
        self.ensure_interactive()?;
        self.zoom_pan.drag_pan(
            (dx, dy),
            (self.viewport_width, self.viewport_height),
            (self.image_width, self.image_height),
        );
        self.dirty = true;
        self.last_damage = ViewerDamage::FullViewport;
        self.update_status_message();
        Ok(ViewerDamage::FullViewport)
    }

    /// Projects document damage coordinates `[u1, v1, u2, v2]` into screen damage (PG-117 section 6.2).
    pub fn damage_for_sub_image_update(
        &self,
        u1: f64,
        v1: f64,
        u2: f64,
        v2: f64,
    ) -> Option<(f64, f64, f64, f64)> {
        damage_rect_to_screen(
            (u1, v1, u2, v2),
            self.zoom_pan.scale,
            self.zoom_pan.pan(),
            (self.viewport_width, self.viewport_height),
        )
    }

    /// Returns the 2D affine 6-tuple `[scale, 0, 0, scale, pan_x, pan_y]` (PG117-014).
    pub fn canvas_transform_matrix_2x3(&self) -> Result<[f64; 6], ViewerError> {
        validate_zoom_pan_capabilities(self.capabilities)
            .map_err(ViewerError::UnsupportedCapability)?;
        Ok(self.zoom_pan.matrix_2x3())
    }

    /// Returns the 3x3 affine transformation matrix (PG-117 section 2.2, PG117-014).
    pub fn canvas_transform_matrix_3x3(&self) -> Result<[[f64; 3]; 3], ViewerError> {
        validate_zoom_pan_capabilities(self.capabilities)
            .map_err(ViewerError::UnsupportedCapability)?;
        Ok(self.zoom_pan.matrix_3x3())
    }

    /// Recommended filter mode for current scale factor (PG-117 section 3.1).
    pub fn filter_mode(&self) -> CanvasFilterMode {
        filter_mode_for_scale(self.zoom_pan.scale)
    }

    /// Status line string formatted for the viewer shell (PG-117 section 7.1).
    pub fn status_line(&self) -> &str {
        &self.status_message
    }

    /// Converts screen viewport coordinates `(x_s, y_s)` to image document coordinates `(u, v)`.
    pub fn screen_to_image(&self, screen_x: f64, screen_y: f64) -> (f64, f64) {
        self.zoom_pan.inverse((screen_x, screen_y))
    }

    /// Converts image document coordinates `(u, v)` to screen viewport coordinates `(x_s, y_s)`.
    pub fn image_to_screen(&self, u: f64, v: f64) -> (f64, f64) {
        self.zoom_pan.forward((u, v))
    }

    /// Returns whether the viewer is actively in a drag-pan gesture.
    pub fn is_panning(&self) -> bool {
        self.gesture_state.is_dragging()
    }

    /// Returns whether the viewer is degraded to fit-only fallback mode.
    pub fn is_fallback(&self) -> bool {
        !self.capabilities.supports_zoom_pan()
    }

    /// Current scale factor.
    pub fn scale(&self) -> f64 {
        self.zoom_pan.scale
    }

    /// Current pan offsets `(pan_x, pan_y)`.
    pub fn pan(&self) -> (f64, f64) {
        self.zoom_pan.pan()
    }

    /// Returns whether a photo is currently loaded.
    pub fn has_image(&self) -> bool {
        self.image_width > 0.0 && self.image_height > 0.0
    }

    fn ensure_interactive(&self) -> Result<(), ViewerError> {
        validate_zoom_pan_capabilities(self.capabilities)
            .map_err(ViewerError::UnsupportedCapability)?;
        if !self.has_image() {
            return Err(ViewerError::NoActiveImage);
        }
        Ok(())
    }

    fn update_status_message(&mut self) {
        if !self.capabilities.supports_zoom_pan() {
            self.status_message = "Fit (Fallback)".to_string();
            return;
        }
        if !self.has_image() {
            self.status_message = "No Image".to_string();
            return;
        }
        let percentage = (self.zoom_pan.scale * 100.0).round() as i64;
        self.status_message = match self.display_mode {
            ViewerDisplayMode::Fit => format!("Fit: {percentage}%"),
            ViewerDisplayMode::ActualSize => "Zoom: 100% (Pan enabled)".to_string(),
            ViewerDisplayMode::CustomZoom(_) => format!("Zoom: {percentage}% (Pan enabled)"),
            ViewerDisplayMode::FallbackFitOnly => "Fit (Fallback)".to_string(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_bridge() -> ViewerInteractionBridge {
        let mut bridge = ViewerInteractionBridge::new(CanvasCapabilities::FULL);
        bridge.set_viewport_size(800.0, 600.0);
        let _ = bridge
            .load_image_resource(101, 1000, 750, 4)
            .expect("load test image");
        bridge
    }

    #[test]
    fn pg117_001_identity_transform() {
        // PG117-001 (Identity Transform at 100%): At 100% zoom with zero pan,
        // image coordinate (100, 100) maps exactly to screen coordinate (100, 100).
        let mut bridge = test_bridge();
        bridge.zoom_pan = ViewerZoomPan::new(1.0, (0.0, 0.0));
        let screen = bridge.image_to_screen(100.0, 100.0);
        assert_eq!(screen, (100.0, 100.0));
    }

    #[test]
    fn pg117_002_scaling_math_200() {
        // PG117-002 (Scaling Math 200%): At 200% zoom (z = 2.0) with zero pan,
        // image coordinate (50, 40) maps to screen coordinate (100, 80).
        let mut bridge = test_bridge();
        bridge.zoom_pan = ViewerZoomPan::new(2.0, (0.0, 0.0));
        let screen = bridge.image_to_screen(50.0, 40.0);
        assert_eq!(screen, (100.0, 80.0));
    }

    #[test]
    fn pg117_003_translation_math() {
        // PG117-003 (Translation Math): At z = 1.0 with pan = (20, -10),
        // image coordinate (0, 0) maps to (20, -10).
        let mut bridge = test_bridge();
        bridge.zoom_pan = ViewerZoomPan::new(1.0, (20.0, -10.0));
        let screen = bridge.image_to_screen(0.0, 0.0);
        assert_eq!(screen, (20.0, -10.0));
    }

    #[test]
    fn pg117_004_inverse_coordinate_transform() {
        // PG117-004 (Inverse Coordinate Transform): For any valid scale z in [0.25, 8.00]
        // and pan (pan_x, pan_y), M^{-1}(M(u, v)) == (u, v) within floating-point epsilon < 10^{-6}.
        let mut bridge = test_bridge();
        let scales = [0.25, 0.50, 1.00, 2.00, 4.00, 8.00];
        let test_points = [(0.0, 0.0), (12.5, 34.2), (500.0, 375.0), (1000.0, 750.0)];

        for &z in &scales {
            bridge.zoom_pan.scale = z;
            bridge.zoom_pan.pan_x = -150.0;
            bridge.zoom_pan.pan_y = -80.0;
            for &pt in &test_points {
                let screen = bridge.image_to_screen(pt.0, pt.1);
                let inverted = bridge.screen_to_image(screen.0, screen.1);
                assert!((inverted.0 - pt.0).abs() < 1e-6);
                assert!((inverted.1 - pt.1).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn pg117_005_discrete_zoom_ladder_forward() {
        // PG117-005 (Discrete Zoom Ladder Forward): Triggering zoom in from 100%
        // selects exactly 150%, then 200%, up to 800% max.
        let mut bridge = test_bridge();
        bridge.reset_actual_size().expect("reset to 100%");
        assert_eq!(bridge.scale(), 1.00);

        let forward_steps = [1.50, 2.00, 3.00, 4.00, 6.00, 8.00];
        for expected in forward_steps {
            bridge.zoom_in().expect("zoom in step");
            assert_eq!(bridge.scale(), expected);
        }
    }

    #[test]
    fn pg117_006_discrete_zoom_ladder_backward() {
        // PG117-006 (Discrete Zoom Ladder Backward): Triggering zoom out from 100%
        // selects exactly 66.7%, 50%, 33.3%, down to 25% min.
        let mut bridge = test_bridge();
        bridge.reset_actual_size().expect("reset to 100%");
        assert_eq!(bridge.scale(), 1.00);

        let backward_steps = [0.6667, 0.50, 0.3333, 0.25];
        for expected in backward_steps {
            bridge.zoom_out().expect("zoom out step");
            assert_eq!(bridge.scale(), expected);
        }
    }

    #[test]
    fn pg117_007_zoom_clamping_limits() {
        // PG117-007 (Zoom Clamping Limits): Repeated zoom in requests at 800%
        // remain clamped at 800%; repeated zoom out requests at 25% remain clamped at 25%.
        let mut bridge = test_bridge();
        bridge.set_zoom_scale(8.00, None).expect("set to 800%");
        assert_eq!(bridge.scale(), 8.00);
        bridge.zoom_in().expect("zoom in at max");
        assert_eq!(bridge.scale(), 8.00);

        bridge.set_zoom_scale(0.25, None).expect("set to 25%");
        assert_eq!(bridge.scale(), 0.25);
        bridge.zoom_out().expect("zoom out at min");
        assert_eq!(bridge.scale(), 0.25);
    }

    #[test]
    fn pg117_008_focal_point_invariance() {
        // PG117-008 (Focal Point Invariance): Zooming from 100% to 200% around
        // cursor (300, 200) preserves the underlying image pixel directly beneath (300, 200).
        let mut bridge = test_bridge();
        bridge.reset_actual_size().expect("reset to 100%");

        let cursor = (300.0, 200.0);
        let pixel_before = bridge.screen_to_image(cursor.0, cursor.1);

        bridge.zoom_in_around(cursor).expect("zoom in around cursor"); // 100% -> 150%
        bridge.zoom_in_around(cursor).expect("zoom in around cursor"); // 150% -> 200%
        assert_eq!(bridge.scale(), 2.00);

        let pixel_after = bridge.screen_to_image(cursor.0, cursor.1);
        assert!((pixel_after.0 - pixel_before.0).abs() < 1e-6);
        assert!((pixel_after.1 - pixel_before.1).abs() < 1e-6);
    }

    #[test]
    fn pg117_009_pointer_drag_pan_delta() {
        // PG117-009 (Pointer Drag Pan Delta): Dragging pointer by (+45, -30) pixels
        // updates pan_x and pan_y by exactly +45 and -30 before clamping.
        let mut bridge = test_bridge();
        // Scale to 200% so image is 2000 x 1500, viewport 800 x 600
        bridge.set_zoom_scale(2.0, None).expect("scale to 200%");
        bridge.zoom_pan.pan_x = -500.0;
        bridge.zoom_pan.pan_y = -400.0;

        bridge.handle_pointer_down(200.0, 200.0, PointerButton::Primary);
        assert!(bridge.is_panning());

        bridge.handle_pointer_move(245.0, 170.0); // delta: (+45, -30)
        assert_eq!(bridge.pan(), (-455.0, -430.0));

        bridge.handle_pointer_up(245.0, 170.0, PointerButton::Primary);
        assert!(!bridge.is_panning());
    }

    #[test]
    fn pg117_010_boundary_clamping_large_image() {
        // PG117-010 (Boundary Clamping Large Image): For an image scaled larger than
        // the viewport, pan_x cannot exceed 0 (left boundary) and cannot decrease
        // below W_view - W_scaled (right boundary).
        let mut bridge = test_bridge();
        // Image: 1000x750, Viewport: 800x600, Scale: 1.0
        // W_view - W_scaled = 800 - 1000 = -200
        // H_view - H_scaled = 600 - 750 = -150
        bridge.reset_actual_size().expect("100% scale");

        // Pan too far right
        bridge.zoom_pan.pan_x = 50.0;
        bridge.zoom_pan.clamp(
            (bridge.viewport_width, bridge.viewport_height),
            (bridge.image_width, bridge.image_height),
        );
        assert_eq!(bridge.zoom_pan.pan_x, 0.0);

        // Pan too far left
        bridge.zoom_pan.pan_x = -500.0;
        bridge.zoom_pan.clamp(
            (bridge.viewport_width, bridge.viewport_height),
            (bridge.image_width, bridge.image_height),
        );
        assert_eq!(bridge.zoom_pan.pan_x, -200.0);
    }

    #[test]
    fn pg117_011_centering_small_image() {
        // PG117-011 (Centering Small Image): For an image scaled smaller than
        // the viewport, pan offsets are locked to (W_view - W_scaled)/2 and (H_view - H_scaled)/2.
        let mut bridge = test_bridge();
        let _ = bridge
            .load_image_resource(102, 400, 300, 4)
            .expect("load smaller image");
        bridge.reset_actual_size().expect("100% scale");
        // W_view = 800, W_scaled = 400 => pan_x = (800 - 400)/2 = 200
        // H_view = 600, H_scaled = 300 => pan_y = (600 - 300)/2 = 150
        assert_eq!(bridge.pan(), (200.0, 150.0));
    }

    #[test]
    fn pg117_012_reset_to_actual_size() {
        // PG117-012 (Reset to Actual Size): Triggering Actual Size (Ctrl + 0)
        // sets z = 1.00 and re-evaluates boundary clamping.
        let mut bridge = test_bridge();
        bridge.set_zoom_scale(4.0, None).expect("zoom in");
        assert_eq!(bridge.scale(), 4.0);

        bridge.handle_key_action(ViewerKeyAction::ActualSize).expect("key reset");
        assert_eq!(bridge.scale(), 1.00);
        assert_eq!(bridge.display_mode, ViewerDisplayMode::ActualSize);
    }

    #[test]
    fn pg117_013_reset_to_fit() {
        // PG117-013 (Reset to Fit): Triggering Zoom to Fit computes
        // z_fit = min(W_view/W_img, H_view/H_img) and centers the image.
        let mut bridge = test_bridge();
        // Viewport: 800x600, Image: 1000x750 => z_fit = min(800/1000, 600/750) = min(0.8, 0.8) = 0.80
        bridge.zoom_to_fit();
        assert!((bridge.scale() - 0.80).abs() < 1e-4);
        assert_eq!(bridge.display_mode, ViewerDisplayMode::Fit);
    }

    #[test]
    fn pg117_014_capability_fallback_refusal() {
        // PG117-014 (Capability Fallback Refusal): Calling set_canvas_transform
        // on a backend reporting affine_transforms == false returns GuiError::UnsupportedCapability.
        let fallback_caps = CanvasCapabilities {
            affine_transforms: false,
            image_resources: true,
            subpixel_blit: false,
        };
        let mut bridge = ViewerInteractionBridge::new(fallback_caps);
        bridge.set_viewport_size(800.0, 600.0);
        let _ = bridge.load_image_resource(200, 800, 600, 4).expect("load");

        assert_eq!(
            bridge.set_zoom_scale(2.0, None),
            Err(ViewerError::UnsupportedCapability("canvas_affine_transforms"))
        );
        assert_eq!(
            bridge.handle_wheel(100.0, 100.0, 1.0),
            Err(ViewerError::UnsupportedCapability("canvas_affine_transforms"))
        );
        assert_eq!(
            bridge.canvas_transform_matrix_2x3(),
            Err(ViewerError::UnsupportedCapability("canvas_affine_transforms"))
        );
        assert_eq!(bridge.status_line(), "Fit (Fallback)");
    }

    #[test]
    fn pg117_015_resource_lifecycle_cleanup() {
        // PG117-015 (Resource Lifecycle Cleanup): Swapping the viewed photo
        // calls release_image_resource on the previous resource ID and zeroes
        // out the previous transform.
        let mut bridge = test_bridge();
        bridge.set_zoom_scale(3.0, None).expect("scale");
        assert_ne!(bridge.zoom_pan, ViewerZoomPan::identity());

        // Swap to photo 102: evicts photo 101 and resets transform
        let evicted = bridge
            .load_image_resource(102, 1200, 800, 4)
            .expect("swap photo");
        assert_eq!(evicted, Some(101));

        // Close viewer: unregisters photo 102 and resets state
        let closed_id = bridge.close();
        assert_eq!(closed_id, Some(102));
        assert_eq!(bridge.zoom_pan, ViewerZoomPan::identity());
        assert_eq!(bridge.active_resource, None);
    }

    #[test]
    fn wheel_zoom_steps_through_ladder_with_cursor_invariance() {
        let mut bridge = test_bridge();
        bridge.reset_actual_size().expect("reset 100%");
        let cursor = (400.0, 300.0);
        let pt_before = bridge.screen_to_image(cursor.0, cursor.1);

        bridge.handle_wheel(cursor.0, cursor.1, 1.0).expect("scroll up");
        assert_eq!(bridge.scale(), 1.50);
        let pt_after = bridge.screen_to_image(cursor.0, cursor.1);
        assert!((pt_before.0 - pt_after.0).abs() < 1e-6);
        assert!((pt_before.1 - pt_after.1).abs() < 1e-6);

        bridge.handle_wheel(cursor.0, cursor.1, -1.0).expect("scroll down");
        assert_eq!(bridge.scale(), 1.00);
    }

    #[test]
    fn double_click_toggles_fit_and_actual_size() {
        let mut bridge = test_bridge();
        bridge.zoom_to_fit();
        assert_ne!(bridge.scale(), 1.00);

        bridge.handle_double_click(400.0, 300.0).expect("double click into 100%");
        assert_eq!(bridge.scale(), 1.00);

        bridge.handle_double_click(400.0, 300.0).expect("double click back to fit");
        assert_eq!(bridge.display_mode, ViewerDisplayMode::Fit);
    }

    #[test]
    fn keyboard_shortcut_mapping() {
        assert_eq!(
            map_key_to_action("+", KeyModifiers::none()),
            Some(ViewerKeyAction::ZoomIn)
        );
        assert_eq!(
            map_key_to_action("-", KeyModifiers::none()),
            Some(ViewerKeyAction::ZoomOut)
        );
        assert_eq!(
            map_key_to_action("0", KeyModifiers::ctrl()),
            Some(ViewerKeyAction::ActualSize)
        );
        let mut ctrl_shift = KeyModifiers::ctrl();
        ctrl_shift.shift = true;
        assert_eq!(
            map_key_to_action("0", ctrl_shift),
            Some(ViewerKeyAction::ZoomToFit)
        );
        assert_eq!(
            map_key_to_action("f", KeyModifiers::none()),
            Some(ViewerKeyAction::ZoomToFit)
        );
        assert_eq!(
            map_key_to_action("ArrowLeft", KeyModifiers::none()),
            Some(ViewerKeyAction::PanLeft)
        );
        assert_eq!(
            map_key_to_action("Space", KeyModifiers::none()),
            Some(ViewerKeyAction::ToggleFit)
        );
    }

    #[test]
    fn dimension_and_memory_ceiling_enforcement() {
        let mut bridge = test_bridge();
        let over_dimension = bridge.load_image_resource(999, 16385, 100, 4);
        assert!(matches!(
            over_dimension,
            Err(ViewerError::DimensionLimitExceeded { .. })
        ));

        // 9000 x 9000 x 4 = 324,000,000 bytes > 256 MB (268,435,456)
        let over_memory = bridge.load_image_resource(998, 9000, 9000, 4);
        assert!(matches!(
            over_memory,
            Err(ViewerError::MemoryCeilingExceeded { .. })
        ));
    }

    #[test]
    fn partial_sub_image_update_damage() {
        let mut bridge = test_bridge();
        bridge.reset_actual_size().expect("100%");
        bridge.zoom_pan.pan_x = 50.0;
        bridge.zoom_pan.pan_y = 20.0;

        let damage = bridge.damage_for_sub_image_update(10.0, 10.0, 60.0, 70.0);
        assert_eq!(damage, Some((60.0, 30.0, 110.0, 90.0)));
    }
}
