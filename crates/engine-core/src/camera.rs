use glam::{Mat4, Vec2, Vec4};

use crate::transform::Aabb;

/// 2D orthographic camera operating in logical world pixels (with +Y pointing downward).
#[derive(Debug, Clone)]
pub struct Camera2D {
    /// World-space coordinate at the center of the viewport.
    pub pan: Vec2,
    /// CSS pixels per world pixel.
    pub zoom: f32,
    /// Viewport dimensions in CSS logical pixels.
    pub viewport_size: Vec2,
    /// Device pixel ratio (`window.devicePixelRatio`).
    pub dpr: f32,
    /// Pan velocity in world pixels/sec for smooth inertia.
    pub velocity: Vec2,
    pub min_zoom: f32,
    pub max_zoom: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self {
            pan: Vec2::new(1620.0, 675.0),
            zoom: 0.35,
            viewport_size: Vec2::new(1280.0, 800.0),
            dpr: 1.0,
            velocity: Vec2::ZERO,
            min_zoom: 0.05,
            max_zoom: 8.0,
        }
    }
}

impl Camera2D {
    pub fn new(viewport_width: f32, viewport_height: f32, dpr: f32) -> Self {
        Self {
            viewport_size: Vec2::new(viewport_width.max(1.0), viewport_height.max(1.0)),
            dpr: dpr.max(1.0),
            ..Default::default()
        }
    }

    pub fn set_viewport(&mut self, width: f32, height: f32, dpr: f32) {
        self.viewport_size = Vec2::new(width.max(1.0), height.max(1.0));
        self.dpr = dpr.max(1.0);
    }

    /// Physical surface dimensions in device pixels.
    pub fn surface_size(&self) -> (u32, u32) {
        (
            (self.viewport_size.x * self.dpr).round().max(1.0) as u32,
            (self.viewport_size.y * self.dpr).round().max(1.0) as u32,
        )
    }

    /// Converts a CSS screen-space coordinate (origin top-left) to world space.
    pub fn screen_to_world(&self, screen: Vec2) -> Vec2 {
        (screen - self.viewport_size * 0.5) / self.zoom + self.pan
    }

    /// Converts a world-space coordinate to CSS screen space (origin top-left).
    pub fn world_to_screen(&self, world: Vec2) -> Vec2 {
        (world - self.pan) * self.zoom + self.viewport_size * 0.5
    }

    /// Pans the camera by a CSS screen-space delta (moving the view opposite to cursor drag).
    pub fn pan_by_screen_delta(&mut self, screen_delta: Vec2) {
        self.pan -= screen_delta / self.zoom;
    }

    /// Zooms the camera by `factor` while keeping the world point under `screen_pos` fixed.
    pub fn zoom_at(&mut self, screen_pos: Vec2, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor_world = self.screen_to_world(screen_pos);
        self.zoom = (self.zoom * factor).clamp(self.min_zoom, self.max_zoom);
        self.pan = anchor_world - (screen_pos - self.viewport_size * 0.5) / self.zoom;
    }

    /// Fits an axis-aligned world bounding box inside the viewport with screen-space padding.
    pub fn fit_bounds(&mut self, bounds: Aabb, padding_px: f32) {
        let avail_w = (self.viewport_size.x - padding_px * 2.0).max(64.0);
        let avail_h = (self.viewport_size.y - padding_px * 2.0).max(64.0);
        let size = bounds.size().max(Vec2::splat(1.0));
        let zoom_x = avail_w / size.x;
        let zoom_y = avail_h / size.y;
        self.zoom = zoom_x.min(zoom_y).clamp(self.min_zoom, self.max_zoom);
        self.pan = bounds.center();
        self.velocity = Vec2::ZERO;
    }

    /// Advances pan inertia. Returns `true` if the camera is still moving.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if self.velocity.length_squared() < 1.0 {
            self.velocity = Vec2::ZERO;
            return false;
        }
        let dt = dt_secs.clamp(0.0, 0.05);
        self.pan += self.velocity * dt;
        let decay = (-10.0 * dt).exp();
        self.velocity *= decay;
        if self.velocity.length_squared() < 1.0 {
            self.velocity = Vec2::ZERO;
            false
        } else {
            true
        }
    }

    /// Orthographic view-projection matrix mapping world coordinates into wgpu NDC (`[-1, 1]` XY, `[0, 1]` Z).
    pub fn view_proj_matrix(&self) -> Mat4 {
        let half_w = ((self.viewport_size.x * 0.5) / self.zoom).max(1e-4);
        let half_h = ((self.viewport_size.y * 0.5) / self.zoom).max(1e-4);
        Mat4::from_cols(
            Vec4::new(1.0 / half_w, 0.0, 0.0, 0.0),
            Vec4::new(0.0, -1.0 / half_h, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.5, 0.0),
            Vec4::new(-self.pan.x / half_w, self.pan.y / half_h, 0.5, 1.0),
        )
    }

    /// Returns `(scale, translate_x, translate_y)` for syncing a DOM overlay container
    /// via `transform: translate(tx px, ty px) scale(scale)` with `transform-origin: 0 0`.
    pub fn css_overlay_transform(&self) -> (f32, f32, f32) {
        let tx = self.viewport_size.x * 0.5 - self.pan.x * self.zoom;
        let ty = self.viewport_size.y * 0.5 - self.pan.y * self.zoom;
        (self.zoom, tx, ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn screen_world_roundtrip() {
        let cam = Camera2D {
            pan: Vec2::new(540.0, 675.0),
            zoom: 0.5,
            viewport_size: Vec2::new(1000.0, 800.0),
            dpr: 2.0,
            ..Default::default()
        };
        let screen = Vec2::new(312.0, 487.0);
        let world = cam.screen_to_world(screen);
        let back = cam.world_to_screen(world);
        assert_relative_eq!(back.x, screen.x, epsilon = 1e-4);
        assert_relative_eq!(back.y, screen.y, epsilon = 1e-4);
    }

    #[test]
    fn zoom_at_keeps_cursor_anchor_fixed() {
        let mut cam = Camera2D::new(1200.0, 800.0, 1.0);
        let cursor = Vec2::new(820.0, 290.0);
        let world_before = cam.screen_to_world(cursor);
        cam.zoom_at(cursor, 1.8);
        let world_after = cam.screen_to_world(cursor);
        assert_relative_eq!(world_before.x, world_after.x, epsilon = 1e-3);
        assert_relative_eq!(world_before.y, world_after.y, epsilon = 1e-3);
    }

    #[test]
    fn fit_bounds_centers_content() {
        let mut cam = Camera2D::new(1000.0, 500.0, 1.0);
        let bounds = Aabb::from_min_max(Vec2::ZERO, Vec2::new(3240.0, 1350.0));
        cam.fit_bounds(bounds, 50.0);
        assert_relative_eq!(cam.pan.x, 1620.0, epsilon = 1e-3);
        assert_relative_eq!(cam.pan.y, 675.0, epsilon = 1e-3);
        assert_relative_eq!(cam.zoom, 900.0 / 3240.0, epsilon = 1e-4);
    }

    #[test]
    fn inertia_decays_to_rest() {
        let mut cam = Camera2D::default();
        cam.velocity = Vec2::new(500.0, 0.0);
        let mut ticks = 0;
        while cam.tick(0.016) && ticks < 200 {
            ticks += 1;
        }
        assert!(ticks > 0 && ticks < 200);
        assert_eq!(cam.velocity, Vec2::ZERO);
    }

    #[test]
    fn view_proj_maps_corners_to_ndc() {
        let cam = Camera2D::new(1000.0, 800.0, 1.0);
        let vp = cam.view_proj_matrix();
        let tl_world = cam.screen_to_world(Vec2::ZERO);
        let br_world = cam.screen_to_world(Vec2::new(1000.0, 800.0));
        let tl_ndc = vp * Vec4::new(tl_world.x, tl_world.y, 0.0, 1.0);
        let br_ndc = vp * Vec4::new(br_world.x, br_world.y, 0.0, 1.0);
        assert_relative_eq!(tl_ndc.x, -1.0, epsilon = 1e-4);
        assert_relative_eq!(tl_ndc.y, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br_ndc.x, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br_ndc.y, -1.0, epsilon = 1e-4);
    }
}
