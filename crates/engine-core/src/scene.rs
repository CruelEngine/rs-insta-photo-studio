use glam::Vec2;
use serde::{Deserialize, Serialize};
use slotmap::{new_key_type, SlotMap};

use crate::transform::{Aabb, Transform2D};

new_key_type! {
    /// Stable arena key for a layer node in the scene graph.
    pub struct NodeId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AspectRatio {
    Portrait4x5,
    Square1x1,
    Story9x16,
}

impl AspectRatio {
    pub fn dimensions(self) -> (f32, f32) {
        match self {
            AspectRatio::Portrait4x5 => (1080.0, 1350.0),
            AspectRatio::Square1x1 => (1080.0, 1080.0),
            AspectRatio::Story9x16 => (1080.0, 1920.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AspectRatio::Portrait4x5 => "4:5",
            AspectRatio::Square1x1 => "1:1",
            AspectRatio::Story9x16 => "9:16",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "4:5" | "portrait" | "portrait_4x5" => Some(Self::Portrait4x5),
            "1:1" | "square" | "square_1x1" => Some(Self::Square1x1),
            "9:16" | "story" | "story_9x16" => Some(Self::Story9x16),
            _ => None,
        }
    }
}

/// Non-destructive color & appearance adjustments evaluated per layer in the shader.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhotoAdjustments {
    /// Exposure stops EV offset in `[-1.0, 1.0]`.
    pub exposure: f32,
    /// Contrast offset in `[-0.5, 0.5]` (0 = neutral).
    pub contrast: f32,
    /// Saturation offset in `[-1.0, 1.0]` (0 = neutral).
    pub saturation: f32,
    /// Color temperature shift in `[-1.0, 1.0]` (negative = cool, positive = warm).
    pub warmth: f32,
    /// Edge darkening vignette intensity in `[0.0, 1.0]`.
    pub vignette: f32,
    /// Procedural film grain intensity in `[0.0, 1.0]`.
    pub grain: f32,
    /// Corner radius in logical world pixels.
    pub border_radius: f32,
    /// Node opacity in `[0.0, 1.0]`.
    pub opacity: f32,
}

impl Default for PhotoAdjustments {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            warmth: 0.0,
            vignette: 0.0,
            grain: 0.0,
            border_radius: 0.0,
            opacity: 1.0,
        }
    }
}

impl PhotoAdjustments {
    /// Clamps every adjustment parameter to its supported shader range.
    pub fn clamped(self) -> Self {
        Self {
            exposure: self.exposure.clamp(-1.0, 1.0),
            contrast: self.contrast.clamp(-0.5, 0.5),
            saturation: self.saturation.clamp(-1.0, 1.0),
            warmth: self.warmth.clamp(-1.0, 1.0),
            vignette: self.vignette.clamp(0.0, 1.0),
            grain: self.grain.clamp(0.0, 1.0),
            border_radius: self.border_radius.clamp(0.0, 1000.0),
            opacity: self.opacity.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeContent {
    Image {
        /// Content hash identifying the deduplicated GPU texture.
        texture_hash: String,
        natural_width: u32,
        natural_height: u32,
        /// UV crop rectangle `[u_min, v_min, u_max, v_max]`.
        crop_uv: [f32; 4],
    },
    Placeholder {
        label: String,
        fill_color: [f32; 4],
    },
    SolidRect {
        color: [f32; 4],
    },
    Text {
        content: String,
        font_family: String,
        font_size: f32,
        color: [f32; 4],
        /// Optional rasterized texture hash populated during export.
        raster_hash: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneNode {
    pub id: NodeId,
    pub name: String,
    pub transform: Transform2D,
    pub locked: bool,
    pub visible: bool,
    pub adjustments: PhotoAdjustments,
    pub content: NodeContent,
}

/// Infinite panoramic canvas containing virtual slide frames and layered nodes.
#[derive(Debug, Clone)]
pub struct Scene {
    pub nodes: SlotMap<NodeId, SceneNode>,
    /// Back-to-front draw order.
    pub z_order: Vec<NodeId>,
    pub aspect_ratio: AspectRatio,
    pub slide_count: u32,
    pub slide_width: f32,
    pub slide_height: f32,
    pub background_color: [f32; 4],
}

impl Default for Scene {
    fn default() -> Self {
        let ratio = AspectRatio::Portrait4x5;
        let (slide_width, slide_height) = ratio.dimensions();
        Self {
            nodes: SlotMap::with_key(),
            z_order: Vec::new(),
            aspect_ratio: ratio,
            slide_count: 3,
            slide_width,
            slide_height,
            background_color: [0.96, 0.945, 0.92, 1.0],
        }
    }
}

impl Scene {
    pub fn total_width(&self) -> f32 {
        self.slide_width * self.slide_count.max(1) as f32
    }

    pub fn world_bounds(&self) -> Aabb {
        Aabb::from_min_max(Vec2::ZERO, Vec2::new(self.total_width(), self.slide_height))
    }

    pub fn set_slide_count(&mut self, count: u32) {
        self.slide_count = count.clamp(1, 20);
    }

    pub fn set_aspect_ratio(&mut self, ratio: AspectRatio) {
        self.aspect_ratio = ratio;
        let (w, h) = ratio.dimensions();
        self.slide_width = w;
        self.slide_height = h;
    }

    pub fn add_node(
        &mut self,
        name: impl Into<String>,
        transform: Transform2D,
        adjustments: PhotoAdjustments,
        content: NodeContent,
    ) -> NodeId {
        let name = name.into();
        let id = self.nodes.insert_with_key(|id| SceneNode {
            id,
            name,
            transform,
            locked: false,
            visible: true,
            adjustments,
            content,
        });
        self.z_order.push(id);
        id
    }

    pub fn insert_existing_node(&mut self, mut node: SceneNode, z_index: usize) -> NodeId {
        let id = self.nodes.insert_with_key(|id| {
            node.id = id;
            node
        });
        let idx = z_index.min(self.z_order.len());
        self.z_order.insert(idx, id);
        id
    }

    pub fn remove_node(&mut self, id: NodeId) -> Option<(SceneNode, usize)> {
        let idx = self.z_order.iter().position(|&nid| nid == id)?;
        self.z_order.remove(idx);
        self.nodes.remove(id).map(|node| (node, idx))
    }

    pub fn get(&self, id: NodeId) -> Option<&SceneNode> {
        self.nodes.get(id)
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut SceneNode> {
        self.nodes.get_mut(id)
    }

    pub fn z_index_of(&self, id: NodeId) -> Option<usize> {
        self.z_order.iter().position(|&nid| nid == id)
    }

    pub fn move_z_by(&mut self, id: NodeId, delta: isize) -> Option<(usize, usize)> {
        let old_idx = self.z_index_of(id)?;
        let len = self.z_order.len();
        if len <= 1 {
            return None;
        }
        let new_idx = (old_idx as isize + delta).clamp(0, (len - 1) as isize) as usize;
        if new_idx == old_idx {
            return None;
        }
        let item = self.z_order.remove(old_idx);
        self.z_order.insert(new_idx, item);
        Some((old_idx, new_idx))
    }

    pub fn set_z_index(&mut self, id: NodeId, target_idx: usize) -> Option<(usize, usize)> {
        let old_idx = self.z_index_of(id)?;
        let new_idx = target_idx.min(self.z_order.len().saturating_sub(1));
        if new_idx == old_idx {
            return None;
        }
        let item = self.z_order.remove(old_idx);
        self.z_order.insert(new_idx, item);
        Some((old_idx, new_idx))
    }

    /// Top-most unlocked, visible node containing `world_pos` via OBB test.
    pub fn hit_test(&self, world_pos: Vec2) -> Option<NodeId> {
        for &id in self.z_order.iter().rev() {
            if let Some(node) = self.nodes.get(id) {
                if node.visible && !node.locked && node.transform.contains_point(world_pos) {
                    return Some(id);
                }
            }
        }
        None
    }

    /// Collects all unique texture hashes currently referenced by nodes.
    pub fn referenced_textures(&self) -> Vec<String> {
        let mut hashes = Vec::new();
        for node in self.nodes.values() {
            match &node.content {
                NodeContent::Image { texture_hash, .. } => {
                    if !hashes.contains(texture_hash) {
                        hashes.push(texture_hash.clone());
                    }
                }
                NodeContent::Text {
                    raster_hash: Some(h),
                    ..
                } => {
                    if !hashes.contains(h) {
                        hashes.push(h.clone());
                    }
                }
                _ => {}
            }
        }
        hashes
    }

    /// Returns the 0-based active slide index for a world X coordinate.
    pub fn slide_index_at(&self, world_x: f32) -> u32 {
        if self.slide_width <= 0.0 {
            return 0;
        }
        let idx = (world_x / self.slide_width).floor() as i32;
        idx.clamp(0, self.slide_count.saturating_sub(1) as i32) as u32
    }
}

/// Serializable template / project schema matching Section 6 of `plan.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDocument {
    pub template_id: String,
    pub name: String,
    pub aspect_ratio: String,
    pub slide_width: f32,
    pub slide_height: f32,
    pub slide_count: u32,
    pub background: TemplateBackground,
    pub layers: Vec<TemplateLayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateBackground {
    #[serde(rename = "type")]
    pub kind: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateLayer {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: Option<String>,
    pub x: f32,
    pub y: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default)]
    pub z_index: usize,
    #[serde(default)]
    pub border_radius: f32,
    pub content: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub color: Option<String>,
}

pub fn parse_hex_color(hex: &str) -> [f32; 4] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        }
    } else if clean.len() == 8 {
        if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
            u8::from_str_radix(&clean[6..8], 16),
        ) {
            return [
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a as f32 / 255.0,
            ];
        }
    }
    [1.0, 1.0, 1.0, 1.0]
}

pub fn format_hex_color(rgba: [f32; 4]) -> String {
    let r = (rgba[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgba[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgba[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSnapshot {
    pub version: u32,
    pub aspect_ratio: AspectRatio,
    pub slide_count: u32,
    pub slide_width: f32,
    pub slide_height: f32,
    pub background_color: [f32; 4],
    pub nodes: Vec<SavedSceneNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSceneNode {
    pub name: String,
    pub transform: Transform2D,
    pub locked: bool,
    pub visible: bool,
    pub adjustments: PhotoAdjustments,
    pub content: NodeContent,
}

impl Scene {
    /// Serializes the full scene (preserving z-order, transforms, and adjustments) for IndexedDB autosave.
    pub fn export_project_json(&self) -> Result<String, serde_json::Error> {
        let nodes = self
            .z_order
            .iter()
            .filter_map(|&id| {
                let node = self.nodes.get(id)?;
                let mut content = node.content.clone();
                if let NodeContent::Text { raster_hash, .. } = &mut content {
                    *raster_hash = None;
                }
                Some(SavedSceneNode {
                    name: node.name.clone(),
                    transform: node.transform,
                    locked: node.locked,
                    visible: node.visible,
                    adjustments: node.adjustments,
                    content,
                })
            })
            .collect();

        let snapshot = ProjectSnapshot {
            version: 1,
            aspect_ratio: self.aspect_ratio,
            slide_count: self.slide_count,
            slide_width: self.slide_width,
            slide_height: self.slide_height,
            background_color: self.background_color,
            nodes,
        };
        serde_json::to_string(&snapshot)
    }

    /// Restores the scene from a serialized `ProjectSnapshot` JSON string.
    pub fn import_project_json(&mut self, json: &str) -> Result<(), serde_json::Error> {
        let snapshot: ProjectSnapshot = serde_json::from_str(json)?;
        self.nodes.clear();
        self.z_order.clear();
        self.set_aspect_ratio(snapshot.aspect_ratio);
        if snapshot.slide_width >= 100.0 && snapshot.slide_height >= 100.0 {
            self.slide_width = snapshot.slide_width;
            self.slide_height = snapshot.slide_height;
        }
        self.set_slide_count(snapshot.slide_count);
        self.background_color = snapshot.background_color;

        for saved in snapshot.nodes {
            let id = self.add_node(
                saved.name,
                saved.transform,
                saved.adjustments.clamped(),
                saved.content,
            );
            if let Some(node) = self.nodes.get_mut(id) {
                node.locked = saved.locked;
                node.visible = saved.visible;
            }
        }
        Ok(())
    }

    pub fn load_template_json(&mut self, json: &str) -> Result<(), serde_json::Error> {
        let doc: TemplateDocument = serde_json::from_str(json)?;
        self.nodes.clear();
        self.z_order.clear();
        if let Some(ratio) = AspectRatio::from_label(&doc.aspect_ratio) {
            self.set_aspect_ratio(ratio);
        } else {
            self.slide_width = doc.slide_width.max(100.0);
            self.slide_height = doc.slide_height.max(100.0);
        }
        self.set_slide_count(doc.slide_count);
        self.background_color = parse_hex_color(&doc.background.color);

        let mut layers = doc.layers;
        layers.sort_by_key(|l| l.z_index);

        for layer in layers {
            let w = layer.width.unwrap_or(520.0).max(20.0);
            let h = layer.height.unwrap_or(120.0).max(20.0);
            let transform = Transform2D {
                position: Vec2::new(layer.x + w * 0.5, layer.y + h * 0.5),
                size: Vec2::new(w, h),
                scale: Vec2::ONE,
                rotation_rad: layer.rotation_deg.to_radians(),
            };
            let adjustments = PhotoAdjustments {
                border_radius: layer.border_radius,
                ..Default::default()
            };
            match layer.kind.as_str() {
                "placeholder_frame" => {
                    let name = layer.name.unwrap_or_else(|| "Photo Frame".into());
                    self.add_node(
                        name,
                        transform,
                        adjustments,
                        NodeContent::Placeholder {
                            label: "Drop Photo Here".into(),
                            fill_color: parse_hex_color(
                                layer.color.as_deref().unwrap_or("#D9D5CC"),
                            ),
                        },
                    );
                }
                "solid_rect" => {
                    let name = layer.name.unwrap_or_else(|| "Shape".into());
                    self.add_node(
                        name,
                        transform,
                        adjustments,
                        NodeContent::SolidRect {
                            color: parse_hex_color(layer.color.as_deref().unwrap_or("#1F1F1F")),
                        },
                    );
                }
                "text" => {
                    let content = layer.content.unwrap_or_else(|| "Headline".into());
                    let name = layer.name.unwrap_or_else(|| content.clone());
                    self.add_node(
                        name,
                        transform,
                        adjustments,
                        NodeContent::Text {
                            content,
                            font_family: layer
                                .font_family
                                .unwrap_or_else(|| "Playfair Display".into()),
                            font_size: layer.font_size.unwrap_or(54.0),
                            color: parse_hex_color(layer.color.as_deref().unwrap_or("#1A1A1A")),
                            raster_hash: None,
                        },
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn z_order_and_hit_test_respects_topmost_node() {
        let mut scene = Scene::default();
        let back = scene.add_node(
            "Back",
            Transform2D {
                position: Vec2::new(500.0, 500.0),
                size: Vec2::new(300.0, 300.0),
                ..Default::default()
            },
            PhotoAdjustments::default(),
            NodeContent::SolidRect {
                color: [1.0, 0.0, 0.0, 1.0],
            },
        );
        let front = scene.add_node(
            "Front",
            Transform2D {
                position: Vec2::new(550.0, 550.0),
                size: Vec2::new(200.0, 200.0),
                ..Default::default()
            },
            PhotoAdjustments::default(),
            NodeContent::SolidRect {
                color: [0.0, 1.0, 0.0, 1.0],
            },
        );

        assert_eq!(scene.hit_test(Vec2::new(550.0, 550.0)), Some(front));
        scene.move_z_by(front, -1);
        assert_eq!(scene.hit_test(Vec2::new(550.0, 550.0)), Some(back));
    }

    #[test]
    fn hidden_or_locked_nodes_are_skipped_by_hit_test() {
        let mut scene = Scene::default();
        let id = scene.add_node(
            "Layer",
            Transform2D {
                position: Vec2::new(300.0, 300.0),
                size: Vec2::new(200.0, 200.0),
                ..Default::default()
            },
            PhotoAdjustments::default(),
            NodeContent::SolidRect { color: [1.0; 4] },
        );
        assert_eq!(scene.hit_test(Vec2::new(300.0, 300.0)), Some(id));

        scene.get_mut(id).unwrap().locked = true;
        assert_eq!(scene.hit_test(Vec2::new(300.0, 300.0)), None);

        scene.get_mut(id).unwrap().locked = false;
        scene.get_mut(id).unwrap().visible = false;
        assert_eq!(scene.hit_test(Vec2::new(300.0, 300.0)), None);
    }

    #[test]
    fn template_json_loads_layers() {
        let json = r##"{
          "templateId": "editorial-film-01",
          "name": "Analog Film Strip",
          "aspectRatio": "4:5",
          "slideWidth": 1080,
          "slideHeight": 1350,
          "slideCount": 4,
          "background": { "type": "solid", "color": "#F4F1EA" },
          "layers": [
            {
              "id": "layer-1",
              "type": "placeholder_frame",
              "x": 740,
              "y": 180,
              "width": 680,
              "height": 920,
              "rotationDeg": -3.5,
              "zIndex": 1,
              "borderRadius": 0
            },
            {
              "id": "layer-2",
              "type": "text",
              "content": "SUMMER ARCHIVE '26",
              "fontFamily": "Playfair Display",
              "fontSize": 54,
              "color": "#1A1A1A",
              "x": 120,
              "y": 240,
              "rotationDeg": 0,
              "zIndex": 2
            }
          ]
        }"##;

        let mut scene = Scene::default();
        scene.load_template_json(json).unwrap();
        assert_eq!(scene.slide_count, 4);
        assert_eq!(scene.z_order.len(), 2);
        assert_eq!(scene.slide_index_at(1500.0), 1);
    }

    #[test]
    fn photo_adjustments_clamp_and_hex_roundtrip() {
        let clamped = PhotoAdjustments {
            exposure: 3.0,
            contrast: -2.0,
            saturation: 1.5,
            warmth: -1.5,
            vignette: 2.0,
            grain: -0.2,
            border_radius: -10.0,
            opacity: 1.4,
        }
        .clamped();
        assert_eq!(clamped.exposure, 1.0);
        assert_eq!(clamped.contrast, -0.5);
        assert_eq!(clamped.saturation, 1.0);
        assert_eq!(clamped.warmth, -1.0);
        assert_eq!(clamped.vignette, 1.0);
        assert_eq!(clamped.grain, 0.0);
        assert_eq!(clamped.border_radius, 0.0);
        assert_eq!(clamped.opacity, 1.0);

        let rgba = parse_hex_color("#1A2B3C");
        assert_eq!(format_hex_color(rgba), "#1A2B3C");
    }

    #[test]
    fn project_json_roundtrip_preserves_order_and_adjustments() {
        let mut scene = Scene::default();
        scene.set_slide_count(5);
        scene.set_aspect_ratio(AspectRatio::Square1x1);
        scene.background_color = parse_hex_color("#18181B");

        let adj = PhotoAdjustments {
            exposure: 0.25,
            contrast: 0.15,
            saturation: -0.2,
            warmth: 0.3,
            vignette: 0.4,
            grain: 0.1,
            border_radius: 24.0,
            opacity: 0.9,
        };
        let id1 = scene.add_node(
            "Photo 1",
            Transform2D {
                position: Vec2::new(600.0, 540.0),
                size: Vec2::new(800.0, 800.0),
                scale: Vec2::ONE,
                rotation_rad: 0.1,
            },
            adj,
            NodeContent::Image {
                texture_hash: "abc123".into(),
                natural_width: 2000,
                natural_height: 2000,
                crop_uv: [0.0, 0.0, 1.0, 1.0],
            },
        );
        scene.get_mut(id1).unwrap().locked = true;

        scene.add_node(
            "Title",
            Transform2D {
                position: Vec2::new(1400.0, 300.0),
                size: Vec2::new(600.0, 160.0),
                ..Default::default()
            },
            PhotoAdjustments::default(),
            NodeContent::Text {
                content: "HELLO".into(),
                font_family: "Playfair Display".into(),
                font_size: 64.0,
                color: [1.0, 1.0, 1.0, 1.0],
                raster_hash: Some("stale".into()),
            },
        );

        let json = scene.export_project_json().unwrap();
        let mut restored = Scene::default();
        restored.import_project_json(&json).unwrap();

        assert_eq!(restored.slide_count, 5);
        assert_eq!(restored.aspect_ratio, AspectRatio::Square1x1);
        assert_eq!(restored.z_order.len(), 2);
        let first = restored.get(restored.z_order[0]).unwrap();
        assert_eq!(first.name, "Photo 1");
        assert!(first.locked);
        assert_eq!(first.adjustments, adj);
        let second = restored.get(restored.z_order[1]).unwrap();
        assert!(matches!(
            &second.content,
            NodeContent::Text { raster_hash: None, .. }
        ));
    }
}
