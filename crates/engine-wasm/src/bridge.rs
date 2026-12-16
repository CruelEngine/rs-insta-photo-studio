use engine_core::{
    format_hex_color, Camera2D, HistoryStack, NodeContent, NodeId, PhotoAdjustments, Scene,
};
use serde::Serialize;
use slotmap::{Key, KeyData};

pub fn node_id_to_string(id: NodeId) -> String {
    id.data().as_ffi().to_string()
}

pub fn parse_node_id(raw: &str) -> Option<NodeId> {
    raw.parse::<u64>()
        .ok()
        .map(|bits| NodeId::from(KeyData::from_ffi(bits)))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DirtyFlags {
    pub render: bool,
    pub ui: bool,
}

impl DirtyFlags {
    pub fn mark_all(&mut self) {
        self.render = true;
        self.ui = true;
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerSummary {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub visible: bool,
    pub locked: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentsSnapshot {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub vignette: f32,
    pub grain: f32,
    pub border_radius: f32,
    pub opacity: f32,
}

impl From<PhotoAdjustments> for AdjustmentsSnapshot {
    fn from(adj: PhotoAdjustments) -> Self {
        Self {
            exposure: adj.exposure,
            contrast: adj.contrast,
            saturation: adj.saturation,
            warmth: adj.warmth,
            vignette: adj.vignette,
            grain: adj.grain,
            border_radius: adj.border_radius,
            opacity: adj.opacity,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiSnapshot {
    pub slide_count: u32,
    pub aspect_ratio: String,
    pub zoom_percent: u32,
    pub backend_name: String,
    pub background_color: String,
    pub layer_count: usize,
    pub has_selection: bool,
    pub selected_id: Option<String>,
    pub selected_name: Option<String>,
    pub selected_adjustments: Option<AdjustmentsSnapshot>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub layers: Vec<LayerSummary>,
}

pub fn build_ui_snapshot(
    scene: &Scene,
    camera: &Camera2D,
    history: &HistoryStack,
    selected: Option<NodeId>,
    backend_name: &str,
) -> UiSnapshot {
    // Emit layers top-most first so the layer drawer matches visual stacking order
    let layers = scene
        .z_order
        .iter()
        .rev()
        .filter_map(|&id| {
            let node = scene.nodes.get(id)?;
            let kind = match node.content {
                NodeContent::Image { .. } => "image",
                NodeContent::Placeholder { .. } => "placeholder",
                NodeContent::SolidRect { .. } => "shape",
                NodeContent::Text { .. } => "text",
            };
            Some(LayerSummary {
                id: node_id_to_string(id),
                name: node.name.clone(),
                kind: kind.to_string(),
                visible: node.visible,
                locked: node.locked,
            })
        })
        .collect();

    let selected_node = selected.and_then(|id| scene.nodes.get(id));

    UiSnapshot {
        slide_count: scene.slide_count,
        aspect_ratio: scene.aspect_ratio.label().to_string(),
        zoom_percent: (camera.zoom * 100.0).round().max(1.0) as u32,
        backend_name: backend_name.to_string(),
        background_color: format_hex_color(scene.background_color),
        layer_count: scene.z_order.len(),
        has_selection: selected_node.is_some(),
        selected_id: selected_node.map(|n| node_id_to_string(n.id)),
        selected_name: selected_node.map(|n| n.name.clone()),
        selected_adjustments: selected_node.map(|n| AdjustmentsSnapshot::from(n.adjustments)),
        can_undo: history.can_undo(),
        can_redo: history.can_redo(),
        layers,
    }
}
