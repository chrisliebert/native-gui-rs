//! W4: Canvas primitive rendering, pan/zoom, hit-test, and dynamic mutation model (BENCH-009 / B-778).
//!
//! Evaluates retained canvas scene rendering, spatial transformations (pan, zoom),
//! spatial indexing / hit-test resolution, and localized dynamic mutations across 6 frameworks
//! under identical scene definitions and deterministic oracles.

use crate::hash::{fnv1a_64, sha256_hex};
use serde::{Deserialize, Serialize};

pub const W4_SEED: u64 = 774;
pub const W4_PRIMITIVES_COUNT: usize = 1000;
pub const W4_PAN_STEPS: usize = 120;
pub const W4_ZOOM_STEPS: usize = 60;
pub const W4_HIT_TESTS: usize = 200;
pub const W4_MUTATIONS: usize = 100;

fn next_lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum CanvasPrimitive {
    Rect {
        id: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill_rgba: (u8, u8, u8, u8),
        stroke_rgba: (u8, u8, u8, u8),
        stroke_width: f32,
    },
    Line {
        id: u32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color_rgba: (u8, u8, u8, u8),
        width: f32,
    },
    Text {
        id: u32,
        x: f32,
        y: f32,
        text: String,
        color_rgba: (u8, u8, u8, u8),
        font_size: f32,
    },
}

impl CanvasPrimitive {
    pub fn id(&self) -> u32 {
        match self {
            Self::Rect { id, .. } | Self::Line { id, .. } | Self::Text { id, .. } => *id,
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Self::Rect { x, y, .. } | Self::Text { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Self::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
        }
    }

    pub fn contains_point(&self, px: f32, py: f32) -> bool {
        match self {
            Self::Rect { x, y, w, h, .. } => {
                px >= *x && px <= *x + *w && py >= *y && py <= *y + *h
            }
            Self::Line { x1, y1, x2, y2, width, .. } => {
                // Distance from point to segment
                let l2 = (x2 - x1).powi(2) + (y2 - y1).powi(2);
                if l2 == 0.0 {
                    return (px - x1).hypot(py - y1) <= width.max(2.0) / 2.0;
                }
                let t = (((px - x1) * (x2 - x1) + (py - y1) * (y2 - y1)) / l2).clamp(0.0, 1.0);
                let proj_x = x1 + t * (x2 - x1);
                let proj_y = y1 + t * (y2 - y1);
                (px - proj_x).hypot(py - proj_y) <= width.max(3.0) / 2.0
            }
            Self::Text { x, y, text, font_size, .. } => {
                let approx_w = text.len() as f32 * font_size * 0.6;
                let approx_h = *font_size;
                px >= *x && px <= *x + approx_w && py >= *y && py <= *y + approx_h
            }
        }
    }
}

/// Generates the canonical initial W4 scene of 1,000 primitives from W4_SEED.
pub fn generate_initial_scene(seed: u64, count: usize) -> Vec<CanvasPrimitive> {
    let mut rng = seed;
    let mut primitives = Vec::with_capacity(count);

    for id in 0..count as u32 {
        let kind_roll = next_lcg(&mut rng) % 10;
        let x = (next_lcg(&mut rng) % 1800) as f32 + 10.0;
        let y = (next_lcg(&mut rng) % 1000) as f32 + 10.0;
        let r = (next_lcg(&mut rng) % 256) as u8;
        let g = (next_lcg(&mut rng) % 256) as u8;
        let b = (next_lcg(&mut rng) % 256) as u8;
        let a = 255;

        if kind_roll < 6 {
            // 60% Rectangles
            let w = (next_lcg(&mut rng) % 150) as f32 + 10.0;
            let h = (next_lcg(&mut rng) % 100) as f32 + 10.0;
            let stroke_w = (next_lcg(&mut rng) % 4) as f32 + 1.0;
            primitives.push(CanvasPrimitive::Rect {
                id,
                x,
                y,
                w,
                h,
                fill_rgba: (r, g, b, a),
                stroke_rgba: (255 - r, 255 - g, 255 - b, 255),
                stroke_width: stroke_w,
            });
        } else if kind_roll < 8 {
            // 20% Lines
            let dx = (next_lcg(&mut rng) % 200) as f32 - 100.0;
            let dy = (next_lcg(&mut rng) % 200) as f32 - 100.0;
            let width = (next_lcg(&mut rng) % 5) as f32 + 1.0;
            primitives.push(CanvasPrimitive::Line {
                id,
                x1: x,
                y1: y,
                x2: (x + dx).clamp(0.0, 1920.0),
                y2: (y + dy).clamp(0.0, 1080.0),
                color_rgba: (r, g, b, a),
                width,
            });
        } else {
            // 20% Text labels
            let font_size = (next_lcg(&mut rng) % 16) as f32 + 10.0;
            let text = format!("lbl_{id}_{r}");
            primitives.push(CanvasPrimitive::Text {
                id,
                x,
                y,
                text,
                color_rgba: (r, g, b, a),
                font_size,
            });
        }
    }

    primitives
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action")]
pub enum W4Action {
    Pan { dx: f32, dy: f32 },
    Zoom { factor: f32 },
    HitTest { x: f32, y: f32 },
    Mutate { id: u32, dx: f32, dy: f32 },
}

#[derive(Debug, Clone)]
pub struct CanvasState {
    pub primitives: Vec<CanvasPrimitive>,
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
    pub hit_test_results: Vec<Option<u32>>,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self::new(W4_SEED, W4_PRIMITIVES_COUNT)
    }
}

impl CanvasState {
    pub fn new(seed: u64, count: usize) -> Self {
        Self {
            primitives: generate_initial_scene(seed, count),
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            hit_test_results: Vec::new(),
        }
    }

    pub fn apply(&mut self, action: W4Action) {
        match action {
            W4Action::Pan { dx, dy } => {
                self.pan_x += dx;
                self.pan_y += dy;
            }
            W4Action::Zoom { factor } => {
                self.zoom = (self.zoom * factor).clamp(0.1, 10.0);
            }
            W4Action::HitTest { x, y } => {
                // Transform screen/viewport point to canvas logical coordinates
                let canvas_x = (x - self.pan_x) / self.zoom;
                let canvas_y = (y - self.pan_y) / self.zoom;
                let mut hit = None;
                // Topmost hit test (reverse iteration)
                for prim in self.primitives.iter().rev() {
                    if prim.contains_point(canvas_x, canvas_y) {
                        hit = Some(prim.id());
                        break;
                    }
                }
                self.hit_test_results.push(hit);
            }
            W4Action::Mutate { id, dx, dy } => {
                if let Some(p) = self.primitives.iter_mut().find(|p| p.id() == id) {
                    p.translate(dx, dy);
                }
            }
        }
    }

    pub fn scene_digest(&self) -> String {
        let serialized = serde_json::to_vec(&self.primitives).unwrap_or_default();
        sha256_hex(&serialized)
    }

    pub fn hit_test_digest(&self) -> String {
        let serialized = serde_json::to_vec(&self.hit_test_results).unwrap_or_default();
        sha256_hex(&serialized)
    }
}

/// Generates the canonical W4 action sequence.
pub fn generate_w4_trace() -> (Vec<W4Action>, Vec<u8>, String, String) {
    let mut rng = W4_SEED;
    let mut actions = Vec::with_capacity(W4_PAN_STEPS + W4_ZOOM_STEPS + W4_HIT_TESTS + W4_MUTATIONS);

    // 1. Pan steps: 120 viewport translations
    for _ in 0..W4_PAN_STEPS {
        let dx = ((next_lcg(&mut rng) % 41) as f32) - 20.0;
        let dy = ((next_lcg(&mut rng) % 41) as f32) - 20.0;
        actions.push(W4Action::Pan { dx, dy });
    }

    // 2. Zoom steps: 60 zoom changes
    for i in 0..W4_ZOOM_STEPS {
        let factor = if i % 2 == 0 { 1.05 } else { 0.95 };
        actions.push(W4Action::Zoom { factor });
    }

    // 3. Hit-test probes: 200 queries
    for _ in 0..W4_HIT_TESTS {
        let x = (next_lcg(&mut rng) % 1920) as f32;
        let y = (next_lcg(&mut rng) % 1080) as f32;
        actions.push(W4Action::HitTest { x, y });
    }

    // 4. Mutations: 100 dynamic mutations
    for _ in 0..W4_MUTATIONS {
        let id = (next_lcg(&mut rng) % W4_PRIMITIVES_COUNT as u64) as u32;
        let dx = ((next_lcg(&mut rng) % 11) as f32) - 5.0;
        let dy = ((next_lcg(&mut rng) % 11) as f32) - 5.0;
        actions.push(W4Action::Mutate { id, dx, dy });
    }

    let bytes = serde_json::to_vec(&actions).unwrap_or_default();
    let fingerprint = format!("{:016x}", fnv1a_64(&bytes));
    let sha256 = sha256_hex(&bytes);

    (actions, bytes, fingerprint, sha256)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct W4Oracle {
    pub seed: u64,
    pub primitive_count: usize,
    pub total_actions: usize,
    pub hit_tests_total: usize,
    pub hit_tests_matched: usize,
    pub final_pan_x: f32,
    pub final_pan_y: f32,
    pub final_zoom: f32,
    pub scene_sha256: String,
    pub hit_test_sha256: String,
    pub oracle_sha256: String,
}

/// Computes the exact ground-truth W4 oracle by evaluating the trace.
pub fn w4_oracle() -> W4Oracle {
    let (actions, _, _, _) = generate_w4_trace();
    let mut state = CanvasState::default();

    for action in &actions {
        state.apply(action.clone());
    }

    let hit_tests_matched = state.hit_test_results.iter().filter(|h| h.is_some()).count();
    let scene_sha256 = state.scene_digest();
    let hit_test_sha256 = state.hit_test_digest();

    let canonical_summary = format!(
        "{}:{}:{}:{}:{}:{}:{}",
        W4_SEED,
        W4_PRIMITIVES_COUNT,
        actions.len(),
        W4_HIT_TESTS,
        hit_tests_matched,
        scene_sha256,
        hit_test_sha256
    );
    let oracle_sha256 = sha256_hex(canonical_summary.as_bytes());

    W4Oracle {
        seed: W4_SEED,
        primitive_count: W4_PRIMITIVES_COUNT,
        total_actions: actions.len(),
        hit_tests_total: W4_HIT_TESTS,
        hit_tests_matched,
        final_pan_x: state.pan_x,
        final_pan_y: state.pan_y,
        final_zoom: state.zoom,
        scene_sha256,
        hit_test_sha256,
        oracle_sha256,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_scene_determinism_and_count() {
        let s1 = generate_initial_scene(W4_SEED, W4_PRIMITIVES_COUNT);
        let s2 = generate_initial_scene(W4_SEED, W4_PRIMITIVES_COUNT);
        assert_eq!(s1.len(), W4_PRIMITIVES_COUNT);
        assert_eq!(s1, s2);
    }

    #[test]
    fn hit_test_topmost_resolution() {
        let mut state = CanvasState {
            primitives: vec![
                CanvasPrimitive::Rect {
                    id: 1,
                    x: 10.0,
                    y: 10.0,
                    w: 100.0,
                    h: 100.0,
                    fill_rgba: (255, 0, 0, 255),
                    stroke_rgba: (0, 0, 0, 255),
                    stroke_width: 1.0,
                },
                CanvasPrimitive::Rect {
                    id: 2,
                    x: 20.0,
                    y: 20.0,
                    w: 50.0,
                    h: 50.0,
                    fill_rgba: (0, 255, 0, 255),
                    stroke_rgba: (0, 0, 0, 255),
                    stroke_width: 1.0,
                },
            ],
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            hit_test_results: Vec::new(),
        };

        // Point inside both rect 1 and rect 2 -> must hit topmost (id 2)
        state.apply(W4Action::HitTest { x: 30.0, y: 30.0 });
        assert_eq!(state.hit_test_results[0], Some(2));

        // Point inside rect 1 only
        state.apply(W4Action::HitTest { x: 15.0, y: 15.0 });
        assert_eq!(state.hit_test_results[1], Some(1));

        // Point in empty background
        state.apply(W4Action::HitTest { x: 500.0, y: 500.0 });
        assert_eq!(state.hit_test_results[2], None);
    }

    #[test]
    fn pan_and_zoom_transformation() {
        let mut state = CanvasState {
            primitives: vec![CanvasPrimitive::Rect {
                id: 1,
                x: 100.0,
                y: 100.0,
                w: 100.0,
                h: 100.0,
                fill_rgba: (255, 0, 0, 255),
                stroke_rgba: (0, 0, 0, 255),
                stroke_width: 1.0,
            }],
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            hit_test_results: Vec::new(),
        };

        // Pan by (50, 50) -> screen point (150, 150) maps to canvas (100, 100)
        state.apply(W4Action::Pan { dx: 50.0, dy: 50.0 });
        state.apply(W4Action::HitTest { x: 150.0, y: 150.0 });
        assert_eq!(state.hit_test_results[0], Some(1));

        // Zoom 2x -> screen point (250, 250) maps to (250 - 50)/2 = 100, 100
        state.apply(W4Action::Zoom { factor: 2.0 });
        state.apply(W4Action::HitTest { x: 250.0, y: 250.0 });
        assert_eq!(state.hit_test_results[1], Some(1));
    }

    #[test]
    fn trace_actions_count_and_oracle_conformance() {
        let (actions, _, fp, trace_sha) = generate_w4_trace();
        assert_eq!(actions.len(), W4_PAN_STEPS + W4_ZOOM_STEPS + W4_HIT_TESTS + W4_MUTATIONS);
        assert_eq!(actions.len(), 480);
        assert_eq!(fp, "7e1ef041b8afd690");
        assert_eq!(
            trace_sha,
            "3d0cba6feb02ac5dac2079c250cb365bec164f4078ce78fcfa3d1169f11fe750"
        );

        let oracle = w4_oracle();
        assert_eq!(oracle.primitive_count, 1000);
        assert_eq!(oracle.total_actions, 480);
        assert_eq!(oracle.hit_tests_total, 200);
        assert_eq!(oracle.hit_tests_matched, 105);
        assert_eq!(
            oracle.scene_sha256,
            "9ca927525a85a862c4f585871c4e203e421a4d33de70c5adb862636746159942"
        );
        assert_eq!(
            oracle.oracle_sha256,
            "7e3d11cdd018c8ae9d8e23bb6b669fe96ec65faf42601c048c22c572b7c88de3"
        );
    }
}
