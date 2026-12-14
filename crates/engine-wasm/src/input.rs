use std::collections::BTreeMap;

use engine_core::{
    Camera2D, GuideSegment, HandleKind, NodeId, Scene, SnapEngine, SnapGuide, Transform2D,
};
use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum DragModeState {
    #[default]
    None,
    PanCanvas,
    MoveNode {
        id: NodeId,
        grab_offset_world: Vec2,
        initial_transform: Transform2D,
    },
    ResizeNode {
        id: NodeId,
        handle: HandleKind,
        initial_transform: Transform2D,
        anchor_world: Vec2,
    },
    RotateNode {
        id: NodeId,
        start_pointer_angle: f32,
        initial_transform: Transform2D,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct TransformCommit {
    pub id: NodeId,
    pub before: Transform2D,
    pub after: Transform2D,
}

/// Normalizes mouse, wheel, and multi-touch pointer events into camera & node gestures.
#[derive(Debug, Default)]
pub struct InputController {
    pub pointers: BTreeMap<i32, Vec2>,
    pub drag_mode: DragModeState,
    pub space_held: bool,
    pub shift_held: bool,
    pub snapper: SnapEngine,
    pub active_guides: Vec<SnapGuide>,
    pub last_pan_delta: Vec2,
    pub last_move_dt_secs: f32,
    pub last_event_ms: f64,
}

impl InputController {
    pub fn active_guide_segments(&self) -> Vec<GuideSegment> {
        self.active_guides
            .iter()
            .map(|g| g.to_guide_segment())
            .collect()
    }

    pub fn cursor_for_point(
        &self,
        screen_pos: Vec2,
        camera: &Camera2D,
        scene: &Scene,
        selected: Option<NodeId>,
    ) -> &'static str {
        if self.space_held || matches!(self.drag_mode, DragModeState::PanCanvas) {
            return "grabbing";
        }
        let world_pos = camera.screen_to_world(screen_pos);
        if let Some(sel_id) = selected {
            if let Some(node) = scene.nodes.get(sel_id) {
                if !node.locked && node.visible {
                    if let Some(handle) =
                        node.transform.hit_test_handle(world_pos, camera.zoom, 12.0)
                    {
                        return match handle {
                            HandleKind::Rotate => "crosshair",
                            HandleKind::TopLeft | HandleKind::BottomRight => "nwse-resize",
                            HandleKind::TopRight | HandleKind::BottomLeft => "nesw-resize",
                            HandleKind::Left | HandleKind::Right => "ew-resize",
                            HandleKind::Top | HandleKind::Bottom => "ns-resize",
                        };
                    }
                }
            }
        }
        if scene.hit_test(world_pos).is_some() {
            return "move";
        }
        "grab"
    }

    /// Returns `(dirty_render, dirty_ui)`.
    pub fn on_pointer_down(
        &mut self,
        pointer_id: i32,
        screen_pos: Vec2,
        button: i16,
        now_ms: f64,
        camera: &mut Camera2D,
        scene: &Scene,
        selected: &mut Option<NodeId>,
    ) -> (bool, bool) {
        self.pointers.insert(pointer_id, screen_pos);
        camera.velocity = Vec2::ZERO;
        self.last_pan_delta = Vec2::ZERO;
        self.last_event_ms = now_ms;
        self.active_guides.clear();

        if self.pointers.len() >= 2 {
            self.drag_mode = DragModeState::PanCanvas;
            return (true, false);
        }

        if button == 1 || self.space_held {
            self.drag_mode = DragModeState::PanCanvas;
            return (false, false);
        }

        let world_pos = camera.screen_to_world(screen_pos);

        if let Some(sel_id) = *selected {
            if let Some(node) = scene.nodes.get(sel_id) {
                if !node.locked && node.visible {
                    if let Some(handle) =
                        node.transform.hit_test_handle(world_pos, camera.zoom, 12.0)
                    {
                        if handle == HandleKind::Rotate {
                            let angle = (world_pos.y - node.transform.position.y)
                                .atan2(world_pos.x - node.transform.position.x);
                            self.drag_mode = DragModeState::RotateNode {
                                id: sel_id,
                                start_pointer_angle: angle,
                                initial_transform: node.transform,
                            };
                        } else {
                            let anchor_world =
                                node.transform.local_to_world(-handle.local_anchor());
                            self.drag_mode = DragModeState::ResizeNode {
                                id: sel_id,
                                handle,
                                initial_transform: node.transform,
                                anchor_world,
                            };
                        }
                        return (true, false);
                    }
                }
            }
        }

        if let Some(hit_id) = scene.hit_test(world_pos) {
            let changed = *selected != Some(hit_id);
            *selected = Some(hit_id);
            let initial_transform = scene
                .nodes
                .get(hit_id)
                .map(|n| n.transform)
                .unwrap_or_default();
            self.drag_mode = DragModeState::MoveNode {
                id: hit_id,
                grab_offset_world: world_pos - initial_transform.position,
                initial_transform,
            };
            return (true, changed);
        }

        let changed = selected.is_some();
        *selected = None;
        self.drag_mode = DragModeState::PanCanvas;
        (changed, changed)
    }

    pub fn on_pointer_move(
        &mut self,
        pointer_id: i32,
        screen_pos: Vec2,
        now_ms: f64,
        camera: &mut Camera2D,
        scene: &mut Scene,
    ) -> bool {
        let Some(&prev_pos) = self.pointers.get(&pointer_id) else {
            return false;
        };

        let dt = ((now_ms - self.last_event_ms) / 1000.0).max(0.001) as f32;
        self.last_event_ms = now_ms;
        self.last_move_dt_secs = dt;

        if self.pointers.len() >= 2 {
            let ids: Vec<i32> = self.pointers.keys().copied().take(2).collect();
            let old_a = self.pointers[&ids[0]];
            let old_b = self.pointers[&ids[1]];
            self.pointers.insert(pointer_id, screen_pos);
            let new_a = self.pointers[&ids[0]];
            let new_b = self.pointers[&ids[1]];

            let old_mid = (old_a + old_b) * 0.5;
            let new_mid = (new_a + new_b) * 0.5;
            camera.pan_by_screen_delta(new_mid - old_mid);

            let old_dist = old_a.distance(old_b).max(1.0);
            let new_dist = new_a.distance(new_b).max(1.0);
            let factor = (new_dist / old_dist).clamp(0.5, 2.0);
            camera.zoom_at(new_mid, factor);
            return true;
        }

        self.pointers.insert(pointer_id, screen_pos);
        let delta = screen_pos - prev_pos;
        let world_pos = camera.screen_to_world(screen_pos);

        match self.drag_mode {
            DragModeState::PanCanvas => {
                camera.pan_by_screen_delta(delta);
                self.last_pan_delta = delta;
                true
            }
            DragModeState::MoveNode {
                id,
                grab_offset_world,
                ..
            } => {
                let Some(current_t) = scene.get(id).map(|n| n.transform) else {
                    return false;
                };
                let proposed_pos = world_pos - grab_offset_world;
                if self.shift_held {
                    self.active_guides.clear();
                    if let Some(node) = scene.get_mut(id) {
                        node.transform.position = proposed_pos;
                    }
                } else {
                    let (snapped_pos, guides) =
                        self.snapper
                            .snap_move(id, proposed_pos, &current_t, scene, camera.zoom);
                    self.active_guides = guides;
                    if let Some(node) = scene.get_mut(id) {
                        node.transform.position = snapped_pos;
                    }
                }
                true
            }
            DragModeState::ResizeNode {
                id,
                handle,
                initial_transform,
                anchor_world,
            } => {
                self.active_guides.clear();
                let initial_size = initial_transform.effective_size().max(Vec2::splat(24.0));
                let d = world_pos - anchor_world;
                let (sin, cos) = initial_transform.rotation_rad.sin_cos();
                let local_d = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);

                let anchor_norm = handle.local_anchor();
                let opp_norm = -anchor_norm;

                let mut new_w = initial_size.x;
                let mut new_h = initial_size.y;
                if anchor_norm.x.abs() > 0.1 {
                    new_w = (local_d.x * anchor_norm.x.signum()).max(24.0);
                }
                if anchor_norm.y.abs() > 0.1 {
                    new_h = (local_d.y * anchor_norm.y.signum()).max(24.0);
                }

                if handle.is_corner() && !self.shift_held {
                    let min_scale = 24.0 / initial_size.x.min(initial_size.y);
                    let scale = (new_w / initial_size.x)
                        .max(new_h / initial_size.y)
                        .max(min_scale);
                    new_w = initial_size.x * scale;
                    new_h = initial_size.y * scale;
                }

                let local_center_offset = -opp_norm * Vec2::new(new_w, new_h);
                let world_center_offset = Vec2::new(
                    local_center_offset.x * cos - local_center_offset.y * sin,
                    local_center_offset.x * sin + local_center_offset.y * cos,
                );

                if let Some(node) = scene.get_mut(id) {
                    node.transform.position = anchor_world + world_center_offset;
                    node.transform.size = Vec2::new(new_w, new_h);
                    node.transform.scale = Vec2::ONE;
                }
                true
            }
            DragModeState::RotateNode {
                id,
                start_pointer_angle,
                initial_transform,
            } => {
                self.active_guides.clear();
                let Some(node) = scene.get_mut(id) else {
                    return false;
                };
                let cur_angle = (world_pos.y - node.transform.position.y)
                    .atan2(world_pos.x - node.transform.position.x);
                let mut rot = initial_transform.rotation_rad + (cur_angle - start_pointer_angle);

                if self.shift_held {
                    let step = 15.0_f32.to_radians();
                    rot = (rot / step).round() * step;
                } else {
                    let cardinal = 90.0_f32.to_radians();
                    let nearest = (rot / cardinal).round() * cardinal;
                    if (rot - nearest).abs() < 3.0_f32.to_radians() {
                        rot = nearest;
                    }
                }
                node.transform.rotation_rad = rot;
                true
            }
            DragModeState::None => false,
        }
    }

    /// Returns `(needs_render, optional_completed_transform_for_history)`.
    pub fn on_pointer_up(
        &mut self,
        pointer_id: i32,
        camera: &mut Camera2D,
        scene: &Scene,
    ) -> (bool, Option<TransformCommit>) {
        self.pointers.remove(&pointer_id);

        if self.pointers.is_empty() {
            let had_guides = !self.active_guides.is_empty();
            self.active_guides.clear();

            let commit = match self.drag_mode {
                DragModeState::MoveNode {
                    id,
                    initial_transform,
                    ..
                }
                | DragModeState::ResizeNode {
                    id,
                    initial_transform,
                    ..
                }
                | DragModeState::RotateNode {
                    id,
                    initial_transform,
                    ..
                } => scene.get(id).and_then(|node| {
                    if node.transform != initial_transform {
                        Some(TransformCommit {
                            id,
                            before: initial_transform,
                            after: node.transform,
                        })
                    } else {
                        None
                    }
                }),
                DragModeState::PanCanvas => {
                    if self.last_pan_delta.length_squared() > 2.0 {
                        let dt = self.last_move_dt_secs.clamp(0.008, 0.05);
                        let world_vel = -(self.last_pan_delta / camera.zoom) / dt;
                        camera.velocity = world_vel.clamp_length_max(4000.0);
                    }
                    None
                }
                DragModeState::None => None,
            };

            self.drag_mode = DragModeState::None;
            self.last_pan_delta = Vec2::ZERO;
            let animating = had_guides || camera.velocity.length_squared() > 1.0;
            return (animating, commit);
        }

        (false, None)
    }

    pub fn on_pointer_cancel(&mut self, pointer_id: i32) {
        self.pointers.remove(&pointer_id);
        if self.pointers.is_empty() {
            self.active_guides.clear();
            self.drag_mode = DragModeState::None;
            self.last_pan_delta = Vec2::ZERO;
        }
    }

    pub fn on_wheel(
        &mut self,
        cursor: Vec2,
        delta_x: f32,
        delta_y: f32,
        ctrl_key: bool,
        camera: &mut Camera2D,
    ) -> bool {
        camera.velocity = Vec2::ZERO;
        if ctrl_key || delta_x.abs() < 0.5 {
            let clamped = delta_y.clamp(-120.0, 120.0);
            let factor = (-clamped * 0.0025).exp();
            camera.zoom_at(cursor, factor);
        } else {
            camera.pan_by_screen_delta(Vec2::new(-delta_x, -delta_y));
        }
        true
    }
}
