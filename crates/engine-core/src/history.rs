use crate::scene::{AspectRatio, NodeId, PhotoAdjustments, Scene, SceneNode};
use crate::transform::Transform2D;

/// Reversible editing commands for the Undo/Redo stack.
#[derive(Debug, Clone)]
pub enum Command {
    TransformNode {
        id: NodeId,
        before: Transform2D,
        after: Transform2D,
    },
    UpdateAdjustments {
        id: NodeId,
        before: PhotoAdjustments,
        after: PhotoAdjustments,
    },
    ReplaceNode {
        id: NodeId,
        before: SceneNode,
        after: SceneNode,
    },
    AddNode {
        id: NodeId,
        snapshot: Option<(SceneNode, usize)>,
    },
    RemoveNode {
        id: NodeId,
        snapshot: Option<(SceneNode, usize)>,
    },
    ReorderNode {
        id: NodeId,
        old_index: usize,
        new_index: usize,
    },
    SetBackgroundColor {
        before: [f32; 4],
        after: [f32; 4],
    },
    SetSlideCount {
        before: u32,
        after: u32,
    },
    SetAspectRatio {
        before: AspectRatio,
        after: AspectRatio,
    },
}

#[derive(Debug)]
pub struct HistoryStack {
    undo_stack: Vec<Command>,
    redo_stack: Vec<Command>,
    max_depth: usize,
}

impl Default for HistoryStack {
    fn default() -> Self {
        Self::new(100)
    }
}

impl HistoryStack {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(10),
        }
    }

    pub fn push(&mut self, cmd: Command) {
        self.redo_stack.clear();
        self.undo_stack.push(cmd);
        if self.undo_stack.len() > self.max_depth {
            self.undo_stack.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self, scene: &mut Scene) -> Option<NodeId> {
        let mut cmd = self.undo_stack.pop()?;
        let (affected, remapped) = apply_inverse(&mut cmd, scene);
        if let Some((old_id, new_id)) = remapped {
            self.remap_id(old_id, new_id);
        }
        self.redo_stack.push(cmd);
        affected
    }

    pub fn redo(&mut self, scene: &mut Scene) -> Option<NodeId> {
        let mut cmd = self.redo_stack.pop()?;
        let (affected, remapped) = apply_forward(&mut cmd, scene);
        if let Some((old_id, new_id)) = remapped {
            self.remap_id(old_id, new_id);
        }
        self.undo_stack.push(cmd);
        affected
    }

    fn remap_id(&mut self, old_id: NodeId, new_id: NodeId) {
        if old_id == new_id {
            return;
        }
        for c in self.undo_stack.iter_mut().chain(self.redo_stack.iter_mut()) {
            c.replace_node_id(old_id, new_id);
        }
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

impl Command {
    fn replace_node_id(&mut self, old_id: NodeId, new_id: NodeId) {
        match self {
            Command::TransformNode { id, .. }
            | Command::UpdateAdjustments { id, .. }
            | Command::AddNode { id, .. }
            | Command::RemoveNode { id, .. }
            | Command::ReorderNode { id, .. } => {
                if *id == old_id {
                    *id = new_id;
                }
            }
            Command::ReplaceNode { id, before, after } => {
                if *id == old_id {
                    *id = new_id;
                    before.id = new_id;
                    after.id = new_id;
                }
            }
            Command::SetBackgroundColor { .. }
            | Command::SetSlideCount { .. }
            | Command::SetAspectRatio { .. } => {}
        }
    }
}

fn apply_inverse(cmd: &mut Command, scene: &mut Scene) -> (Option<NodeId>, Option<(NodeId, NodeId)>) {
    match cmd {
        Command::TransformNode { id, before, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                node.transform = *before;
            }
            (Some(*id), None)
        }
        Command::UpdateAdjustments { id, before, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                node.adjustments = *before;
            }
            (Some(*id), None)
        }
        Command::ReplaceNode { id, before, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                *node = before.clone();
                node.id = *id;
            }
            (Some(*id), None)
        }
        Command::AddNode { id, snapshot } => {
            *snapshot = scene.remove_node(*id);
            (None, None)
        }
        Command::RemoveNode { id, snapshot } => {
            if let Some((node, idx)) = snapshot.take() {
                let old_id = *id;
                let new_id = scene.insert_existing_node(node, idx);
                *id = new_id;
                (Some(new_id), Some((old_id, new_id)))
            } else {
                (None, None)
            }
        }
        Command::ReorderNode { id, old_index, .. } => {
            scene.set_z_index(*id, *old_index);
            (Some(*id), None)
        }
        Command::SetBackgroundColor { before, .. } => {
            scene.background_color = *before;
            (None, None)
        }
        Command::SetSlideCount { before, .. } => {
            scene.set_slide_count(*before);
            (None, None)
        }
        Command::SetAspectRatio { before, .. } => {
            scene.set_aspect_ratio(*before);
            (None, None)
        }
    }
}

fn apply_forward(cmd: &mut Command, scene: &mut Scene) -> (Option<NodeId>, Option<(NodeId, NodeId)>) {
    match cmd {
        Command::TransformNode { id, after, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                node.transform = *after;
            }
            (Some(*id), None)
        }
        Command::UpdateAdjustments { id, after, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                node.adjustments = *after;
            }
            (Some(*id), None)
        }
        Command::ReplaceNode { id, after, .. } => {
            if let Some(node) = scene.get_mut(*id) {
                *node = after.clone();
                node.id = *id;
            }
            (Some(*id), None)
        }
        Command::AddNode { id, snapshot } => {
            if let Some((node, idx)) = snapshot.take() {
                let old_id = *id;
                let new_id = scene.insert_existing_node(node, idx);
                *id = new_id;
                (Some(new_id), Some((old_id, new_id)))
            } else {
                (None, None)
            }
        }
        Command::RemoveNode { id, snapshot } => {
            *snapshot = scene.remove_node(*id);
            (None, None)
        }
        Command::ReorderNode { id, new_index, .. } => {
            scene.set_z_index(*id, *new_index);
            (Some(*id), None)
        }
        Command::SetBackgroundColor { after, .. } => {
            scene.background_color = *after;
            (None, None)
        }
        Command::SetSlideCount { after, .. } => {
            scene.set_slide_count(*after);
            (None, None)
        }
        Command::SetAspectRatio { after, .. } => {
            scene.set_aspect_ratio(*after);
            (None, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::NodeContent;
    use glam::Vec2;

    #[test]
    fn undo_redo_transform() {
        let mut scene = Scene::default();
        let t0 = Transform2D {
            position: Vec2::new(100.0, 200.0),
            ..Default::default()
        };
        let mut t1 = t0;
        t1.position = Vec2::new(400.0, 500.0);

        let id = scene.add_node(
            "Box",
            t1,
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );

        let mut history = HistoryStack::new(100);
        history.push(Command::TransformNode {
            id,
            before: t0,
            after: t1,
        });

        assert!(history.can_undo());
        assert!(!history.can_redo());

        history.undo(&mut scene);
        assert_eq!(scene.get(id).unwrap().transform.position, t0.position);
        assert!(history.can_redo());

        history.redo(&mut scene);
        assert_eq!(scene.get(id).unwrap().transform.position, t1.position);
    }

    #[test]
    fn undo_add_then_redo_remaps_pending_commands() {
        let mut scene = Scene::default();
        let t0 = Transform2D {
            position: Vec2::new(100.0, 100.0),
            ..Default::default()
        };
        let mut t1 = t0;
        t1.position = Vec2::new(300.0, 300.0);

        let id = scene.add_node(
            "Box",
            t0,
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );

        let mut history = HistoryStack::new(100);
        history.push(Command::AddNode { id, snapshot: None });
        scene.get_mut(id).unwrap().transform = t1;
        history.push(Command::TransformNode {
            id,
            before: t0,
            after: t1,
        });

        // Undo transform, then undo add
        history.undo(&mut scene);
        history.undo(&mut scene);
        assert!(scene.z_order.is_empty());

        // Redo add (gets a new SlotMap key), then redo transform (must follow new key)
        let restored = history.redo(&mut scene).unwrap();
        history.redo(&mut scene);
        assert_eq!(scene.get(restored).unwrap().transform.position, t1.position);
    }
}
