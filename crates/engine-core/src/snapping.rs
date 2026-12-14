use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::renderer::GuideSegment;
use crate::scene::{NodeId, Scene};
use crate::transform::Transform2D;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapGuide {
    pub orientation: SnapOrientation,
    /// X position (for Vertical guide) or Y position (for Horizontal guide) in world space.
    pub position: f32,
    pub span_start: f32,
    pub span_end: f32,
}

impl SnapGuide {
    pub fn to_guide_segment(self) -> GuideSegment {
        match self.orientation {
            SnapOrientation::Vertical => GuideSegment {
                start: Vec2::new(self.position, self.span_start),
                end: Vec2::new(self.position, self.span_end),
            },
            SnapOrientation::Horizontal => GuideSegment {
                start: Vec2::new(self.span_start, self.position),
                end: Vec2::new(self.span_end, self.position),
            },
        }
    }
}

/// Magnetic alignment engine snapping moving nodes to slide bounds, centers, and sibling edges.
#[derive(Debug)]
pub struct SnapEngine {
    pub screen_threshold_px: f32,
    pub enabled: bool,
}

impl Default for SnapEngine {
    fn default() -> Self {
        Self {
            screen_threshold_px: 6.0,
            enabled: true,
        }
    }
}

impl SnapEngine {
    pub fn snap_move(
        &self,
        moving_id: NodeId,
        proposed_pos: Vec2,
        moving_transform: &Transform2D,
        scene: &Scene,
        camera_zoom: f32,
    ) -> (Vec2, Vec<SnapGuide>) {
        if !self.enabled {
            return (proposed_pos, Vec::new());
        }

        let threshold = self.screen_threshold_px / camera_zoom.max(0.01);
        let mut test_t = *moving_transform;
        test_t.position = proposed_pos;
        let aabb = test_t.world_aabb();
        let half = aabb.size() * 0.5;

        let mut x_targets: Vec<(f32, f32, f32)> = Vec::new();
        let mut y_targets: Vec<(f32, f32, f32)> = Vec::new();

        // Slide boundaries & centers
        for i in 0..=scene.slide_count {
            let edge_x = i as f32 * scene.slide_width;
            x_targets.push((edge_x, 0.0, scene.slide_height));
            if i < scene.slide_count {
                x_targets.push((edge_x + scene.slide_width * 0.5, 0.0, scene.slide_height));
            }
        }
        let total_w = scene.total_width();
        y_targets.push((0.0, 0.0, total_w));
        y_targets.push((scene.slide_height * 0.5, 0.0, total_w));
        y_targets.push((scene.slide_height, 0.0, total_w));

        // Sibling object edges & centers
        for (id, node) in &scene.nodes {
            if id == moving_id || !node.visible {
                continue;
            }
            let ob = node.transform.world_aabb();
            let oc = ob.center();
            let min_y = ob.min.y.min(aabb.min.y);
            let max_y = ob.max.y.max(aabb.max.y);
            x_targets.push((ob.min.x, min_y, max_y));
            x_targets.push((oc.x, min_y, max_y));
            x_targets.push((ob.max.x, min_y, max_y));

            let min_x = ob.min.x.min(aabb.min.x);
            let max_x = ob.max.x.max(aabb.max.x);
            y_targets.push((ob.min.y, min_x, max_x));
            y_targets.push((oc.y, min_x, max_x));
            y_targets.push((ob.max.y, min_x, max_x));
        }

        let mut best_dx: Option<(f32, f32, f32)> = None; // (abs_err, signed_delta, target_x)
        let moving_x_points = [proposed_pos.x - half.x, proposed_pos.x, proposed_pos.x + half.x];
        for (tx, _, _) in &x_targets {
            for &mx in &moving_x_points {
                let err = (tx - mx).abs();
                if err <= threshold && best_dx.map_or(true, |(b_err, ..)| err < b_err) {
                    best_dx = Some((err, tx - mx, *tx));
                }
            }
        }

        let mut best_dy: Option<(f32, f32, f32)> = None;
        let moving_y_points = [proposed_pos.y - half.y, proposed_pos.y, proposed_pos.y + half.y];
        for (ty, _, _) in &y_targets {
            for &my in &moving_y_points {
                let err = (ty - my).abs();
                if err <= threshold && best_dy.map_or(true, |(b_err, ..)| err < b_err) {
                    best_dy = Some((err, ty - my, *ty));
                }
            }
        }

        let mut snapped = proposed_pos;
        let mut guides = Vec::new();

        if let Some((_, dx, tx)) = best_dx {
            snapped.x += dx;
            let mut min_y = aabb.min.y;
            let mut max_y = aabb.max.y;
            for (cand_x, s0, s1) in &x_targets {
                if (cand_x - tx).abs() < 0.5 {
                    min_y = min_y.min(*s0);
                    max_y = max_y.max(*s1);
                }
            }
            guides.push(SnapGuide {
                orientation: SnapOrientation::Vertical,
                position: tx,
                span_start: min_y,
                span_end: max_y,
            });
        }

        if let Some((_, dy, ty)) = best_dy {
            snapped.y += dy;
            let mut min_x = aabb.min.x;
            let mut max_x = aabb.max.x;
            for (cand_y, s0, s1) in &y_targets {
                if (cand_y - ty).abs() < 0.5 {
                    min_x = min_x.min(*s0);
                    max_x = max_x.max(*s1);
                }
            }
            guides.push(SnapGuide {
                orientation: SnapOrientation::Horizontal,
                position: ty,
                span_start: min_x,
                span_end: max_x,
            });
        }

        (snapped, guides)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{NodeContent, PhotoAdjustments};

    #[test]
    fn snaps_to_slide_seam_and_vertical_center() {
        let mut scene = Scene::default();
        let t = Transform2D {
            position: Vec2::new(900.0, 675.0),
            size: Vec2::new(354.0, 400.0),
            ..Default::default()
        };
        let id = scene.add_node(
            "Photo",
            t,
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );
        // Right edge is at 900 + 177 = 1077 (3px from slide seam 1080)
        let snapper = SnapEngine::default();
        let (snapped, guides) = snapper.snap_move(id, t.position, &t, &scene, 1.0);
        assert!((snapped.x - 903.0).abs() < 1e-3);
        assert_eq!(guides.len(), 2);
    }

    #[test]
    fn snaps_to_sibling_edge() {
        let mut scene = Scene::default();
        let _sibling = scene.add_node(
            "Sibling",
            Transform2D {
                position: Vec2::new(400.0, 400.0),
                size: Vec2::new(200.0, 200.0),
                ..Default::default()
            },
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );
        // Sibling right edge is at x=500. Moving left edge at x=504 -> snaps left edge to 500
        let moving_t = Transform2D {
            position: Vec2::new(604.0, 800.0),
            size: Vec2::new(200.0, 200.0),
            ..Default::default()
        };
        let moving_id = scene.add_node(
            "Moving",
            moving_t,
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );
        let snapper = SnapEngine::default();
        let (snapped, _) = snapper.snap_move(moving_id, moving_t.position, &moving_t, &scene, 1.0);
        assert!((snapped.x - 600.0).abs() < 1e-3);
    }
}
