pub mod bridge;
pub mod input;
pub mod loader;

use std::collections::HashMap;

use engine_core::{
    begin_slide_readback, build_zip_archive, parse_hex_color, AspectRatio, Camera2D, Command,
    ExportFormat, ExportedSlide, HistoryStack, NodeContent, NodeId, OffscreenFrameTarget,
    PhotoAdjustments, Renderer, Scene, SceneNode, SlideReadbackJob, Transform2D,
};
use glam::Vec2;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use bridge::{
    build_overlay_sync, build_ui_snapshot, node_id_to_string, parse_node_id, DirtyFlags,
};
use input::InputController;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn smoke_check() -> String {
    format!("WASM ready: {}", engine_core::engine_info())
}

#[wasm_bindgen]
pub struct CanvasEngine {
    renderer: Renderer,
    scene: Scene,
    camera: Camera2D,
    history: HistoryStack,
    input: InputController,
    selected: Option<NodeId>,
    pending_adjustments: Option<(NodeId, PhotoAdjustments)>,
    pending_background: Option<[f32; 4]>,
    pending_node_replace: Option<(NodeId, SceneNode)>,
    export_overrides: HashMap<String, String>,
    dirty: DirtyFlags,
    overlay_dirty: bool,
    last_frame_ms: f64,
}

#[wasm_bindgen]
impl CanvasEngine {
    /// Initializes WebGPU (with WebGL2 fallback) on the target `<canvas>` element.
    pub async fn create(
        canvas: HtmlCanvasElement,
        width: f32,
        height: f32,
        dpr: f32,
    ) -> Result<CanvasEngine, JsValue> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (canvas, width, height, dpr);
            return Err(JsValue::from_str(
                "CanvasEngine::create is only supported on wasm32 targets",
            ));
        }

        #[cfg(target_arch = "wasm32")]
        {
            let mut camera = Camera2D::new(width, height, dpr);
            let (surf_w, surf_h) = camera.surface_size();

            let (surface, adapter) = init_surface_and_adapter(canvas).await?;
            let renderer = Renderer::from_surface_and_adapter(surface, adapter, surf_w, surf_h)
                .await
                .map_err(|e| JsValue::from_str(&e.to_string()))?;

            let scene = Scene::default();
            camera.fit_bounds(scene.world_bounds(), 56.0);

            Ok(Self {
                renderer,
                scene,
                camera,
                history: HistoryStack::new(100),
                input: InputController::default(),
                selected: None,
                pending_adjustments: None,
                pending_background: None,
                pending_node_replace: None,
                export_overrides: HashMap::new(),
                dirty: DirtyFlags {
                    render: true,
                    ui: true,
                },
                overlay_dirty: true,
                last_frame_ms: 0.0,
            })
        }
    }

    pub fn backend_name(&self) -> String {
        self.renderer.backend_name.clone()
    }

    pub fn resize(&mut self, width: f32, height: f32, dpr: f32) {
        self.camera.set_viewport(width, height, dpr);
        let (surf_w, surf_h) = self.camera.surface_size();
        self.renderer.resize(surf_w, surf_h);
        self.dirty.render = true;
    }

    /// Advances inertia and renders a frame when needed. Returns `true` if animating.
    pub fn render(&mut self, now_ms: f64) -> bool {
        let dt_secs = if self.last_frame_ms > 0.0 {
            ((now_ms - self.last_frame_ms) / 1000.0) as f32
        } else {
            0.016
        };
        self.last_frame_ms = now_ms;

        let animating = self.camera.tick(dt_secs);
        if animating {
            self.dirty.render = true;
        }

        if self.dirty.render {
            let guides = self.input.active_guide_segments();
            let _ =
                self.renderer
                    .render_viewport(&self.scene, &self.camera, self.selected, &guides);
            self.dirty.render = false;
            self.overlay_dirty = true;
        }

        animating
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_image_rgba(
        &mut self,
        name: &str,
        rgba: &[u8],
        proxy_width: u32,
        proxy_height: u32,
        natural_width: u32,
        natural_height: u32,
        drop_screen_x: Option<f32>,
        drop_screen_y: Option<f32>,
    ) -> Result<String, JsValue> {
        let (hash, uploaded_w, uploaded_h) =
            loader::prepare_and_upload_rgba(&mut self.renderer, rgba, proxy_width, proxy_height)
                .map_err(|e| JsValue::from_str(&e))?;

        let nat_w = natural_width.max(uploaded_w).max(1);
        let nat_h = natural_height.max(uploaded_h).max(1);

        let world_pos = match (drop_screen_x, drop_screen_y) {
            (Some(x), Some(y)) => self.camera.screen_to_world(Vec2::new(x, y)),
            _ => self.camera.pan,
        };

        if let Some(hit_id) = self.scene.hit_test(world_pos) {
            if let Some(before_node) = self.scene.get(hit_id).cloned() {
                if matches!(before_node.content, NodeContent::Placeholder { .. }) {
                    let frame_size = before_node.transform.effective_size();
                    let crop_uv = loader::compute_cover_uv(
                        nat_w as f32,
                        nat_h as f32,
                        frame_size.x,
                        frame_size.y,
                    );
                    if let Some(node) = self.scene.get_mut(hit_id) {
                        node.name = name.to_string();
                        node.content = NodeContent::Image {
                            texture_hash: hash.clone(),
                            natural_width: nat_w,
                            natural_height: nat_h,
                            crop_uv,
                        };
                        let after_node = node.clone();
                        self.history.push(Command::ReplaceNode {
                            id: hit_id,
                            before: before_node,
                            after: after_node,
                        });
                    }
                    self.selected = Some(hit_id);
                    self.dirty.mark_all();
                    return Ok(hash);
                }
            }
        }

        let target_h = (self.scene.slide_height * 0.55).clamp(240.0, 960.0);
        let aspect = nat_w as f32 / nat_h as f32;
        let (w, h) = if aspect >= 1.0 {
            let max_w = self.scene.slide_width * 0.85;
            let calc_h = max_w / aspect;
            if calc_h <= target_h {
                (max_w, calc_h)
            } else {
                (target_h * aspect, target_h)
            }
        } else {
            (target_h * aspect, target_h)
        };

        let id = self.scene.add_node(
            name,
            Transform2D {
                position: world_pos,
                size: Vec2::new(w, h),
                scale: Vec2::ONE,
                rotation_rad: 0.0,
            },
            PhotoAdjustments::default(),
            NodeContent::Image {
                texture_hash: hash.clone(),
                natural_width: nat_w,
                natural_height: nat_h,
                crop_uv: [0.0, 0.0, 1.0, 1.0],
            },
        );
        self.history.push(Command::AddNode { id, snapshot: None });

        self.selected = Some(id);
        self.dirty.mark_all();
        Ok(hash)
    }

    pub fn add_placeholder_frame(&mut self) {
        let id = self.scene.add_node(
            "Photo Frame",
            Transform2D {
                position: self.camera.pan,
                size: Vec2::new(620.0, 820.0),
                scale: Vec2::ONE,
                rotation_rad: 0.0,
            },
            PhotoAdjustments::default(),
            NodeContent::Placeholder {
                label: "Drop Photo Here".into(),
                fill_color: [0.85, 0.83, 0.79, 1.0],
            },
        );
        self.history.push(Command::AddNode { id, snapshot: None });
        self.selected = Some(id);
        self.dirty.mark_all();
    }

    pub fn add_text_layer(
        &mut self,
        content: &str,
        font_family: &str,
        font_size: f32,
        color_hex: &str,
    ) -> String {
        let clean_content = if content.trim().is_empty() {
            "Headline"
        } else {
            content
        };
        let size = font_size.clamp(12.0, 260.0);
        let box_w = (self.scene.slide_width * 0.72).max(320.0);
        let box_h = (size * 2.6).clamp(96.0, self.scene.slide_height * 0.6);
        let id = self.scene.add_node(
            Self::derive_text_layer_name(clean_content),
            Transform2D {
                position: self.camera.pan,
                size: Vec2::new(box_w, box_h),
                scale: Vec2::ONE,
                rotation_rad: 0.0,
            },
            PhotoAdjustments::default(),
            NodeContent::Text {
                content: clean_content.to_string(),
                font_family: font_family.to_string(),
                font_size: size,
                color: parse_hex_color(color_hex),
                raster_hash: None,
            },
        );
        self.history.push(Command::AddNode { id, snapshot: None });
        self.selected = Some(id);
        self.dirty.mark_all();
        node_id_to_string(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_text_properties(
        &mut self,
        id_str: &str,
        content: &str,
        font_family: &str,
        font_size: f32,
        color_hex: &str,
        commit: bool,
    ) {
        let Some(id) = parse_node_id(id_str) else {
            return;
        };
        let Some(before_snapshot) = self.scene.get(id).cloned() else {
            return;
        };
        if !matches!(before_snapshot.content, NodeContent::Text { .. }) {
            return;
        }

        if !self
            .pending_node_replace
            .as_ref()
            .is_some_and(|(pending_id, _)| *pending_id == id)
        {
            self.pending_node_replace = Some((id, before_snapshot));
        }

        if let Some(node) = self.scene.get_mut(id) {
            node.name = Self::derive_text_layer_name(content);
            node.content = NodeContent::Text {
                content: content.to_string(),
                font_family: font_family.to_string(),
                font_size: font_size.clamp(12.0, 260.0),
                color: parse_hex_color(color_hex),
                raster_hash: None,
            };
        }
        self.dirty.mark_all();

        if commit {
            self.commit_text_edit();
        }
    }

    pub fn commit_text_edit(&mut self) {
        if let Some((id, before)) = self.pending_node_replace.take() {
            if let Some(after) = self.scene.get(id).cloned() {
                if before != after {
                    self.history.push(Command::ReplaceNode { id, before, after });
                    self.dirty.ui = true;
                }
            }
        }
    }

    pub fn text_node_at_screen(&self, x: f32, y: f32) -> Option<String> {
        let world_pos = self.camera.screen_to_world(Vec2::new(x, y));
        let id = self.scene.hit_test(world_pos)?;
        let node = self.scene.get(id)?;
        if matches!(node.content, NodeContent::Text { .. }) {
            Some(node_id_to_string(id))
        } else {
            None
        }
    }

    pub fn set_text_raster_rgba(
        &mut self,
        id_str: &str,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<String, JsValue> {
        let id = parse_node_id(id_str).ok_or_else(|| JsValue::from_str("Invalid node ID"))?;
        let hash = self.renderer.upload_rgba(rgba, width.max(1), height.max(1));
        if let Some(node) = self.scene.get_mut(id) {
            if let NodeContent::Text { raster_hash, .. } = &mut node.content {
                *raster_hash = Some(hash.clone());
            }
        }
        Ok(hash)
    }

    fn derive_text_layer_name(content: &str) -> String {
        let first_line = content.lines().next().unwrap_or("").trim();
        if first_line.is_empty() {
            return "Text".to_string();
        }
        let truncated: String = first_line.chars().take(24).collect();
        if first_line.chars().count() > 24 {
            format!("{truncated}…")
        } else {
            truncated
        }
    }

    pub fn undo(&mut self) {
        self.pending_adjustments = None;
        self.pending_background = None;
        self.pending_node_replace = None;
        if self.history.can_undo() {
            self.selected = self.history.undo(&mut self.scene);
            self.dirty.mark_all();
        }
    }

    pub fn redo(&mut self) {
        self.pending_adjustments = None;
        self.pending_background = None;
        self.pending_node_replace = None;
        if self.history.can_redo() {
            self.selected = self.history.redo(&mut self.scene);
            self.dirty.mark_all();
        }
    }

    pub fn select_layer(&mut self, id_str: Option<String>) {
        self.pending_adjustments = None;
        self.pending_node_replace = None;
        self.selected = id_str.and_then(|s| parse_node_id(&s));
        self.dirty.mark_all();
    }

    pub fn delete_layer(&mut self, id_str: &str) {
        if let Some(id) = parse_node_id(id_str) {
            if self.pending_adjustments.is_some_and(|(pid, _)| pid == id) {
                self.pending_adjustments = None;
            }
            if self.pending_node_replace.as_ref().is_some_and(|(pid, _)| *pid == id) {
                self.pending_node_replace = None;
            }
            if let Some(snapshot) = self.scene.remove_node(id) {
                self.history.push(Command::RemoveNode {
                    id,
                    snapshot: Some(snapshot),
                });
                if self.selected == Some(id) {
                    self.selected = None;
                }
                self.dirty.mark_all();
            }
        }
    }

    pub fn delete_selected(&mut self) {
        self.pending_adjustments = None;
        self.pending_node_replace = None;
        if let Some(id) = self.selected.take() {
            if let Some(snapshot) = self.scene.remove_node(id) {
                self.history.push(Command::RemoveNode {
                    id,
                    snapshot: Some(snapshot),
                });
                self.dirty.mark_all();
            }
        }
    }

    pub fn bring_forward(&mut self, id_str: &str) {
        if let Some(id) = parse_node_id(id_str) {
            if let Some((old_index, new_index)) = self.scene.move_z_by(id, 1) {
                self.history.push(Command::ReorderNode {
                    id,
                    old_index,
                    new_index,
                });
                self.dirty.mark_all();
            }
        }
    }

    pub fn send_backward(&mut self, id_str: &str) {
        if let Some(id) = parse_node_id(id_str) {
            if let Some((old_index, new_index)) = self.scene.move_z_by(id, -1) {
                self.history.push(Command::ReorderNode {
                    id,
                    old_index,
                    new_index,
                });
                self.dirty.mark_all();
            }
        }
    }

    pub fn toggle_layer_visible(&mut self, id_str: &str) {
        if let Some(id) = parse_node_id(id_str) {
            if let Some(node) = self.scene.get_mut(id) {
                node.visible = !node.visible;
                if !node.visible && self.selected == Some(id) {
                    self.selected = None;
                }
                self.dirty.mark_all();
            }
        }
    }

    pub fn toggle_layer_locked(&mut self, id_str: &str) {
        if let Some(id) = parse_node_id(id_str) {
            if let Some(node) = self.scene.get_mut(id) {
                node.locked = !node.locked;
                self.dirty.mark_all();
            }
        }
    }

    pub fn on_pointer_down(&mut self, pointer_id: i32, x: f32, y: f32, button: i16, now_ms: f64) {
        let (render_dirty, ui_dirty) = self.input.on_pointer_down(
            pointer_id,
            Vec2::new(x, y),
            button,
            now_ms,
            &mut self.camera,
            &self.scene,
            &mut self.selected,
        );
        self.dirty.render |= render_dirty;
        self.dirty.ui |= ui_dirty;
    }

    pub fn on_pointer_move(&mut self, pointer_id: i32, x: f32, y: f32, now_ms: f64) {
        if self.input.on_pointer_move(
            pointer_id,
            Vec2::new(x, y),
            now_ms,
            &mut self.camera,
            &mut self.scene,
        ) {
            self.dirty.render = true;
        }
    }

    pub fn on_pointer_up(&mut self, pointer_id: i32) {
        let (needs_render, commit) =
            self.input
                .on_pointer_up(pointer_id, &mut self.camera, &self.scene);
        if needs_render {
            self.dirty.render = true;
        }
        if let Some(c) = commit {
            self.history.push(Command::TransformNode {
                id: c.id,
                before: c.before,
                after: c.after,
            });
            self.dirty.ui = true;
        }
    }

    pub fn on_pointer_cancel(&mut self, pointer_id: i32) {
        self.input.on_pointer_cancel(pointer_id);
    }

    pub fn on_wheel(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32, ctrl_key: bool) {
        if self
            .input
            .on_wheel(Vec2::new(x, y), delta_x, delta_y, ctrl_key, &mut self.camera)
        {
            self.dirty.mark_all();
        }
    }

    pub fn on_key_down(&mut self, key: &str) {
        match key {
            " " => self.input.space_held = true,
            "Shift" => self.input.shift_held = true,
            "Escape" => {
                if self.selected.take().is_some() {
                    self.dirty.mark_all();
                }
            }
            "Delete" | "Backspace" => self.delete_selected(),
            _ => {}
        }
    }

    pub fn on_key_up(&mut self, key: &str) {
        match key {
            " " => self.input.space_held = false,
            "Shift" => self.input.shift_held = false,
            _ => {}
        }
    }

    pub fn cursor_for_point(&self, x: f32, y: f32) -> String {
        self.input
            .cursor_for_point(Vec2::new(x, y), &self.camera, &self.scene, self.selected)
            .to_string()
    }

    pub fn set_slide_count(&mut self, count: u32) {
        let before = self.scene.slide_count;
        self.scene.set_slide_count(count);
        let after = self.scene.slide_count;
        if before != after {
            self.history.push(Command::SetSlideCount { before, after });
            self.dirty.mark_all();
        }
    }

    pub fn set_aspect_ratio(&mut self, ratio_label: &str) {
        if let Some(ratio) = AspectRatio::from_label(ratio_label) {
            let before = self.scene.aspect_ratio;
            if before != ratio {
                self.scene.set_aspect_ratio(ratio);
                self.history.push(Command::SetAspectRatio {
                    before,
                    after: ratio,
                });
                self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
                self.dirty.mark_all();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_selected_adjustments(
        &mut self,
        exposure: f32,
        contrast: f32,
        saturation: f32,
        warmth: f32,
        vignette: f32,
        grain: f32,
        border_radius: f32,
        opacity: f32,
        commit: bool,
    ) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(node) = self.scene.get_mut(id) else {
            return;
        };

        if !self
            .pending_adjustments
            .is_some_and(|(pending_id, _)| pending_id == id)
        {
            self.pending_adjustments = Some((id, node.adjustments));
        }

        node.adjustments = PhotoAdjustments {
            exposure,
            contrast,
            saturation,
            warmth,
            vignette,
            grain,
            border_radius,
            opacity,
        }
        .clamped();
        self.dirty.mark_all();

        if commit {
            self.commit_selected_adjustments();
        }
    }

    pub fn commit_selected_adjustments(&mut self) {
        if let Some((id, before)) = self.pending_adjustments.take() {
            if let Some(node) = self.scene.get(id) {
                let after = node.adjustments;
                if before != after {
                    self.history.push(Command::UpdateAdjustments {
                        id,
                        before,
                        after,
                    });
                    self.dirty.ui = true;
                }
            }
        }
    }

    pub fn reset_selected_adjustments(&mut self) {
        let d = PhotoAdjustments::default();
        self.set_selected_adjustments(
            d.exposure,
            d.contrast,
            d.saturation,
            d.warmth,
            d.vignette,
            d.grain,
            d.border_radius,
            d.opacity,
            true,
        );
    }

    pub fn set_background_color(&mut self, hex: &str, commit: bool) {
        let after = parse_hex_color(hex);
        if self.pending_background.is_none() {
            self.pending_background = Some(self.scene.background_color);
        }
        self.scene.background_color = after;
        self.dirty.mark_all();

        if commit {
            self.commit_background_color();
        }
    }

    pub fn commit_background_color(&mut self) {
        if let Some(before) = self.pending_background.take() {
            let after = self.scene.background_color;
            if before != after {
                self.history
                    .push(Command::SetBackgroundColor { before, after });
                self.dirty.ui = true;
            }
        }
    }

    pub fn fit_canvas(&mut self) {
        self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
        self.dirty.mark_all();
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let center = self.camera.viewport_size * 0.5;
        self.camera.zoom_at(center, factor);
        self.dirty.mark_all();
    }

    pub fn load_template_json(&mut self, json: &str) -> Result<(), JsValue> {
        self.pending_adjustments = None;
        self.pending_background = None;
        self.pending_node_replace = None;
        self.selected = None;
        self.history.clear();

        self.scene
            .load_template_json(json)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
        self.dirty.mark_all();
        Ok(())
    }

    pub fn export_project_json(&self) -> Result<String, JsValue> {
        self.scene
            .export_project_json()
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn import_project_json(&mut self, json: &str) -> Result<(), JsValue> {
        self.pending_adjustments = None;
        self.pending_background = None;
        self.pending_node_replace = None;
        self.selected = None;
        self.history.clear();

        self.scene
            .import_project_json(json)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
        self.dirty.mark_all();
        Ok(())
    }

    pub fn referenced_texture_hashes(&self) -> JsValue {
        let hashes = self.scene.referenced_textures();
        serde_wasm_bindgen::to_value(&hashes).unwrap_or(JsValue::UNDEFINED)
    }

    pub fn restore_texture_rgba(
        &mut self,
        rgba: &[u8],
        proxy_width: u32,
        proxy_height: u32,
    ) -> Result<String, JsValue> {
        let (hash, _, _) =
            loader::prepare_and_upload_rgba(&mut self.renderer, rgba, proxy_width, proxy_height)
                .map_err(|e| JsValue::from_str(&e))?;
        self.dirty.render = true;
        Ok(hash)
    }

    pub fn max_texture_dimension(&self) -> u32 {
        self.renderer.device.limits().max_texture_dimension_2d
    }

    pub fn upload_export_override_rgba(
        &mut self,
        proxy_hash: &str,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<(), JsValue> {
        if width == 0 || height == 0 {
            return Err(JsValue::from_str("Invalid export override dimensions"));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| JsValue::from_str("Export override dimensions overflow"))?;
        if rgba.len() != expected {
            return Err(JsValue::from_str("Export override RGBA length mismatch"));
        }
        let full_hash = self.renderer.upload_rgba(rgba, width, height);
        self.export_overrides
            .insert(proxy_hash.to_string(), full_hash);
        Ok(())
    }

    pub fn clear_export_overrides(&mut self) {
        self.export_overrides.clear();
        for node in self.scene.nodes.values_mut() {
            if let NodeContent::Text { raster_hash, .. } = &mut node.content {
                *raster_hash = None;
            }
        }
        let active = self.scene.referenced_textures();
        self.renderer.textures.evict_unused(&active);
    }

    fn build_export_scene(&self) -> Scene {
        let mut export_scene = self.scene.clone();
        if !self.export_overrides.is_empty() {
            for node in export_scene.nodes.values_mut() {
                if let NodeContent::Image { texture_hash, .. } = &mut node.content {
                    if let Some(full_hash) = self.export_overrides.get(texture_hash) {
                        *texture_hash = full_hash.clone();
                    }
                }
            }
        }
        export_scene
    }

    pub fn render_slide_for_export(
        &self,
        slide_index: u32,
        format: &str,
        scale: u32,
        quality: u8,
    ) -> Result<SlideExportHandle, JsValue> {
        if slide_index >= self.scene.slide_count {
            return Err(JsValue::from_str("Slide index out of bounds"));
        }
        let export_scene = self.build_export_scene();
        let fmt = ExportFormat::from_str_with_quality(format, quality);
        let job = begin_slide_readback(&self.renderer, &export_scene, slide_index, fmt, scale)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(SlideExportHandle { job: Some(job) })
    }

    /// Creates a reusable offscreen target + scene snapshot for multi-frame MP4 reel export.
    pub fn create_video_export_session(
        &self,
        width: u32,
        height: u32,
    ) -> Result<VideoExportSession, JsValue> {
        let export_scene = self.build_export_scene();
        let target = OffscreenFrameTarget::new(&self.renderer, width, height)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(VideoExportSession {
            target,
            scene: export_scene,
        })
    }

    /// Synchronously renders one eased panorama frame into `session` without holding a borrow across `.await`.
    pub fn render_video_pan_frame(&self, session: &VideoExportSession, progress_t: f32) {
        session
            .target
            .render_pan_frame(&self.renderer, &session.scene, progress_t);
    }

    /// Returns a UI snapshot object only when discrete UI state changed, else `undefined`.
    pub fn poll_ui_state(&mut self) -> JsValue {
        if !self.dirty.ui {
            return JsValue::UNDEFINED;
        }
        self.dirty.ui = false;
        let snapshot = build_ui_snapshot(
            &self.scene,
            &self.camera,
            &self.history,
            self.selected,
            &self.renderer.backend_name,
        );
        serde_wasm_bindgen::to_value(&snapshot).unwrap_or(JsValue::UNDEFINED)
    }

    /// Returns lightweight camera + text node transforms when the canvas rendered a new frame.
    pub fn poll_overlay_transforms(&mut self) -> JsValue {
        if !self.overlay_dirty {
            return JsValue::UNDEFINED;
        }
        self.overlay_dirty = false;
        let sync = build_overlay_sync(&self.scene, &self.camera);
        serde_wasm_bindgen::to_value(&sync).unwrap_or(JsValue::UNDEFINED)
    }
}

#[wasm_bindgen]
pub struct SlideExportHandle {
    job: Option<SlideReadbackJob>,
}

#[wasm_bindgen]
impl SlideExportHandle {
    pub async fn finish(mut self) -> Result<EncodedSlideResult, JsValue> {
        let job = self
            .job
            .take()
            .ok_or_else(|| JsValue::from_str("Slide export handle already consumed"))?;
        let slide = job
            .finish()
            .await
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        Ok(EncodedSlideResult { slide })
    }
}

#[wasm_bindgen]
pub struct EncodedSlideResult {
    slide: ExportedSlide,
}

#[wasm_bindgen]
impl EncodedSlideResult {
    pub fn filename(&self) -> String {
        self.slide.filename.clone()
    }

    pub fn mime_type(&self) -> String {
        self.slide.mime_type.clone()
    }

    pub fn width(&self) -> u32 {
        self.slide.width
    }

    pub fn height(&self) -> u32 {
        self.slide.height
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.slide.bytes.clone()
    }
}

#[wasm_bindgen]
pub struct VideoExportSession {
    target: OffscreenFrameTarget,
    scene: Scene,
}

#[wasm_bindgen]
impl VideoExportSession {
    pub fn width(&self) -> u32 {
        self.target.width
    }

    pub fn height(&self) -> u32 {
        self.target.height
    }

    pub async fn read_rgba_frame(&self) -> Result<Vec<u8>, JsValue> {
        self.target
            .read_rgba_frame()
            .await
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

#[wasm_bindgen]
pub struct ExportZipBuilder {
    slides: Vec<ExportedSlide>,
}

#[wasm_bindgen]
impl ExportZipBuilder {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { slides: Vec::new() }
    }

    pub fn add_slide(&mut self, result: &EncodedSlideResult) {
        self.slides.push(result.slide.clone());
    }

    pub fn finish(self) -> Result<Vec<u8>, JsValue> {
        build_zip_archive(&self.slides).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

impl Default for ExportZipBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
async fn init_surface_and_adapter(
    canvas: HtmlCanvasElement,
) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), JsValue> {
    let mut errors: Vec<String> = Vec::new();

    // Probe WebGPU adapter BEFORE calling create_surface(canvas), because calling
    // canvas.getContext("webgpu") permanently prevents falling back to WebGL2 on the same <canvas>.
    let webgpu_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU,
        ..Default::default()
    });
    match webgpu_instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .await
    {
        Ok(_) => match webgpu_instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())) {
            Ok(surface) => {
                match webgpu_instance
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        compatible_surface: Some(&surface),
                        force_fallback_adapter: false,
                    })
                    .await
                {
                    Ok(adapter) => return Ok((surface, adapter)),
                    Err(e) => errors.push(format!("WebGPU adapter (surface): {e}")),
                }
            }
            Err(e) => errors.push(format!("WebGPU surface: {e}")),
        },
        Err(e) => errors.push(format!("WebGPU probe: {e}")),
    }

    // Fallback to WebGL2 (trying hardware first, then software fallback adapter).
    let gl_instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        ..Default::default()
    });
    match gl_instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)) {
        Ok(surface) => {
            for fallback in [false, true] {
                match gl_instance
                    .request_adapter(&wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::HighPerformance,
                        compatible_surface: Some(&surface),
                        force_fallback_adapter: fallback,
                    })
                    .await
                {
                    Ok(adapter) => return Ok((surface, adapter)),
                    Err(e) => errors.push(format!("WebGL2 adapter (fallback={fallback}): {e}")),
                }
            }
        }
        Err(e) => errors.push(format!("WebGL2 surface: {e}")),
    }

    Err(JsValue::from_str(&format!(
        "Neither WebGPU nor WebGL2 is available ({})",
        errors.join("; ")
    )))
}
