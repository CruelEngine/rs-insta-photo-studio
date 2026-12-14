use std::collections::BTreeMap;

use engine_core::{Camera2D, NodeId, Scene};
use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    None,
    PanCanvas,
    MoveNode(NodeId),
}

/// Normalizes mouse, wheel, and multi-touch pointer events into camera & node gestures.
#[derive(Debug, Default)]
pub struct InputController {
    pub pointers: BTreeMap<i32, Vec2>,
    pub drag_mode: DragModeState,
    pub space_held: bool,
    pub last_pan_delta: Vec2,
    pub last_move_dt_secs: f32,
    pub last_event_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DragModeState {
    #[default]
    None,
    PanCanvas,
    MoveNode(NodeId),
}

impl InputController {
    /// Returns `(dirty_render, dirty_ui, selected_node)`.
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

        // Two or more active fingers always switch to pinch-zoom + pan gesture
        if self.pointers.len() >= 2 {
            self.drag_mode = DragModeState::PanCanvas;
            return (true, false);
        }

        // Middle click (button 1) or Spacebar held forces canvas pan
        if button == 1 || self.space_held {
            self.drag_mode = DragModeState::PanCanvas;
            return (false, false);
        }

        let world_pos = camera.screen_to_world(screen_pos);
        if let Some(hit_id) = scene.hit_test(world_pos) {
            let changed = *selected != Some(hit_id);
            *selected = Some(hit_id);
            self.drag_mode = DragModeState::MoveNode(hit_id);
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
            // Snapshot two primary touch points before updating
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

        match self.drag_mode {
            DragModeState::PanCanvas => {
                camera.pan_by_screen_delta(delta);
                self.last_pan_delta = delta;
                true
            }
            DragModeState::MoveNode(id) => {
                let world_delta = delta / camera.zoom;
                if let Some(node) = scene.get_mut(id) {
                    node.transform.position += world_delta;
                    true
                } else {
                    false
                }
            }
            DragModeState::None => false,
        }
    }

    pub fn on_pointer_up(&mut self, pointer_id: i32, camera: &mut Camera2D) -> bool {
        self.pointers.remove(&pointer_id);

        if self.pointers.is_empty() {
            if self.drag_mode == DragModeState::PanCanvas && self.last_pan_delta.length_squared() > 2.0 {
                let dt = self.last_move_dt_secs.clamp(0.008, 0.05);
                let world_vel = -(self.last_pan_delta / camera.zoom) / dt;
                camera.velocity = world_vel.clamp_length_max(4000.0);
            }
            self.drag_mode = DragModeState::None;
            self.last_pan_delta = Vec2::ZERO;
            return camera.velocity.length_squared() > 1.0;
        }

        false
    }

    pub fn on_pointer_cancel(&mut self, pointer_id: i32) {
        self.pointers.remove(&pointer_id);
        if self.pointers.is_empty() {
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
            // Cursor-centered zoom (pinch-to-zoom on trackpad sends ctrl_key=true)
            let clamped = delta_y.clamp(-120.0, 120.0);
            let factor = (-clamped * 0.0025).exp();
            camera.zoom_at(cursor, factor);
        } else {
            // Two-finger trackpad scroll pans smoothly
            camera.pan_by_screen_delta(Vec2::new(-delta_x, -delta_y));
        }
        true
    }
}
