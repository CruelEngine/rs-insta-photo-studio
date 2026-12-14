use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Axis-aligned bounding box in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    pub fn from_min_max(min: Vec2, max: Vec2) -> Self {
        Self { min, max }
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }
}

/// Interactive transform handle identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandleKind {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    Rotate,
}

impl HandleKind {
    pub const ALL_RESIZE: [HandleKind; 8] = [
        HandleKind::TopLeft,
        HandleKind::Top,
        HandleKind::TopRight,
        HandleKind::Right,
        HandleKind::BottomRight,
        HandleKind::Bottom,
        HandleKind::BottomLeft,
        HandleKind::Left,
    ];

    /// Normalized local anchor in `[-0.5, 0.5]` box space.
    pub fn local_anchor(self) -> Vec2 {
        match self {
            HandleKind::TopLeft => Vec2::new(-0.5, -0.5),
            HandleKind::Top => Vec2::new(0.0, -0.5),
            HandleKind::TopRight => Vec2::new(0.5, -0.5),
            HandleKind::Right => Vec2::new(0.5, 0.0),
            HandleKind::BottomRight => Vec2::new(0.5, 0.5),
            HandleKind::Bottom => Vec2::new(0.0, 0.5),
            HandleKind::BottomLeft => Vec2::new(-0.5, 0.5),
            HandleKind::Left => Vec2::new(-0.5, 0.0),
            HandleKind::Rotate => Vec2::new(0.0, -0.5),
        }
    }

    pub fn is_corner(self) -> bool {
        matches!(
            self,
            HandleKind::TopLeft
                | HandleKind::TopRight
                | HandleKind::BottomRight
                | HandleKind::BottomLeft
        )
    }
}

/// 2D transform with center position, base dimensions, scale, and rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    /// Center position in world coordinates.
    pub position: Vec2,
    /// Unscaled size in world pixels.
    pub size: Vec2,
    /// Non-uniform scale factor.
    pub scale: Vec2,
    /// Clockwise rotation in radians (since +Y points down).
    pub rotation_rad: f32,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            size: Vec2::splat(400.0),
            scale: Vec2::ONE,
            rotation_rad: 0.0,
        }
    }
}

impl Transform2D {
    pub fn effective_size(&self) -> Vec2 {
        (self.size * self.scale).abs()
    }

    /// World-space 4x4 model matrix transforming a unit quad centered at `(0,0)` in `[-0.5, 0.5]`.
    pub fn model_matrix(&self) -> Mat4 {
        let s = self.size * self.scale;
        Mat4::from_translation(Vec3::new(self.position.x, self.position.y, 0.0))
            * Mat4::from_rotation_z(self.rotation_rad)
            * Mat4::from_scale(Vec3::new(s.x, s.y, 1.0))
    }

    /// Transforms a local normalized point `[-0.5, 0.5]` into world space.
    pub fn local_to_world(&self, local_norm: Vec2) -> Vec2 {
        let scaled = local_norm * (self.size * self.scale);
        let (sin, cos) = self.rotation_rad.sin_cos();
        let rotated = Vec2::new(
            scaled.x * cos - scaled.y * sin,
            scaled.x * sin + scaled.y * cos,
        );
        self.position + rotated
    }

    /// Transforms a world-space point into unrotated local pixel space centered at `position`.
    pub fn world_to_local_px(&self, world: Vec2) -> Vec2 {
        let d = world - self.position;
        let (sin, cos) = self.rotation_rad.sin_cos();
        Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos)
    }

    /// Oriented Bounding Box (OBB) point containment check in world space.
    pub fn contains_point(&self, world: Vec2) -> bool {
        let local = self.world_to_local_px(world);
        let half = self.effective_size() * 0.5;
        local.x.abs() <= half.x && local.y.abs() <= half.y
    }

    /// Four world-space corners in `[TL, TR, BR, BL]` order.
    pub fn world_corners(&self) -> [Vec2; 4] {
        [
            self.local_to_world(Vec2::new(-0.5, -0.5)),
            self.local_to_world(Vec2::new(0.5, -0.5)),
            self.local_to_world(Vec2::new(0.5, 0.5)),
            self.local_to_world(Vec2::new(-0.5, 0.5)),
        ]
    }

    /// Axis-aligned bounding box enclosing the rotated OBB.
    pub fn world_aabb(&self) -> Aabb {
        let corners = self.world_corners();
        let mut min = corners[0];
        let mut max = corners[0];
        for c in corners.iter().skip(1) {
            min = min.min(*c);
            max = max.max(*c);
        }
        Aabb::from_min_max(min, max)
    }

    /// World position of a given transform handle (rotate handle sits `offset_world` above top edge).
    pub fn handle_world_pos(&self, handle: HandleKind, rotate_offset_world: f32) -> Vec2 {
        if handle == HandleKind::Rotate {
            let top_center = self.local_to_world(Vec2::new(0.0, -0.5));
            let (sin, cos) = self.rotation_rad.sin_cos();
            let up_dir = Vec2::new(sin, -cos);
            top_center + up_dir * rotate_offset_world
        } else {
            self.local_to_world(handle.local_anchor())
        }
    }

    /// Hit-tests transform handles within `hit_radius_px` screen pixels at `camera_zoom`.
    pub fn hit_test_handle(
        &self,
        world_pos: Vec2,
        camera_zoom: f32,
        hit_radius_px: f32,
    ) -> Option<HandleKind> {
        let radius_world = hit_radius_px / camera_zoom.max(0.01);
        let r2 = radius_world * radius_world;
        let rotate_offset = 28.0 / camera_zoom.max(0.01);

        let rot_pos = self.handle_world_pos(HandleKind::Rotate, rotate_offset);
        if rot_pos.distance_squared(world_pos) <= r2 {
            return Some(HandleKind::Rotate);
        }
        for handle in HandleKind::ALL_RESIZE {
            let p = self.handle_world_pos(handle, rotate_offset);
            if p.distance_squared(world_pos) <= r2 {
                return Some(handle);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_4;

    #[test]
    fn obb_hit_test_rotated() {
        let t = Transform2D {
            position: Vec2::new(500.0, 500.0),
            size: Vec2::new(200.0, 100.0),
            scale: Vec2::ONE,
            rotation_rad: FRAC_PI_4,
        };
        assert!(t.contains_point(Vec2::new(500.0, 500.0)));
        let dir = Vec2::new(FRAC_PI_4.cos(), FRAC_PI_4.sin());
        assert!(t.contains_point(t.position + dir * 90.0));
        let ortho = Vec2::new(-FRAC_PI_4.sin(), FRAC_PI_4.cos());
        assert!(!t.contains_point(t.position + ortho * 60.0));
        assert!(!t.contains_point(Vec2::new(595.0, 405.0)));
    }

    #[test]
    fn handle_hit_testing() {
        let t = Transform2D {
            position: Vec2::new(100.0, 100.0),
            size: Vec2::new(200.0, 200.0),
            scale: Vec2::ONE,
            rotation_rad: 0.0,
        };
        assert_eq!(
            t.hit_test_handle(Vec2::new(202.0, 202.0), 1.0, 10.0),
            Some(HandleKind::BottomRight)
        );
        assert_eq!(
            t.hit_test_handle(Vec2::new(100.0, -28.0), 1.0, 10.0),
            Some(HandleKind::Rotate)
        );
    }
}
