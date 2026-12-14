pub mod input;
pub mod loader;

use engine_core::{
    AspectRatio, Camera2D, NodeContent, NodeId, PhotoAdjustments, Renderer, Scene, Transform2D,
};
use glam::Vec2;
use serde::Serialize;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use input::InputController;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn smoke_check() -> String {
    format!("WASM ready: {}", engine_core::engine_info())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiSnapshot {
    slide_count: u32,
    aspect_ratio: String,
    zoom_percent: u32,
    backend_name: String,
    layer_count: usize,
    has_selection: bool,
}

#[wasm_bindgen]
pub struct CanvasEngine {
    renderer: Renderer,
    scene: Scene,
    camera: Camera2D,
    input: InputController,
    selected: Option<NodeId>,
    dirty_render: bool,
    dirty_ui: bool,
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
                input: InputController::default(),
                selected: None,
                dirty_render: true,
                dirty_ui: true,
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
        self.dirty_render = true;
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
            self.dirty_render = true;
        }

        if self.dirty_render {
            let guides = self.input.active_guide_segments();
            let _ = self
                .renderer
                .render_viewport(&self.scene, &self.camera, self.selected, &guides);
            self.dirty_render = false;
        }

        animating
    }

    /// Uploads a downsampled RGBA proxy texture, places it at the drop point (or viewport center)
    /// or inside a hovered Placeholder frame, and returns its Blake3 content hash.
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

        // If dropped directly on an existing placeholder frame, fill it with cover-cropped image
        if let Some(hit_id) = self.scene.hit_test(world_pos) {
            if let Some(node) = self.scene.get_mut(hit_id) {
                if matches!(node.content, NodeContent::Placeholder { .. }) {
                    let frame_size = node.transform.effective_size();
                    let crop_uv = loader::compute_cover_uv(
                        nat_w as f32,
                        nat_h as f32,
                        frame_size.x,
                        frame_size.y,
                    );
                    node.name = name.to_string();
                    node.content = NodeContent::Image {
                        texture_hash: hash.clone(),
                        natural_width: nat_w,
                        natural_height: nat_h,
                        crop_uv,
                    };
                    self.selected = Some(hit_id);
                    self.dirty_render = true;
                    self.dirty_ui = true;
                    return Ok(hash);
                }
            }
        }

        // Otherwise spawn a new image layer sized proportionally to the slide height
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

        self.selected = Some(id);
        self.dirty_render = true;
        self.dirty_ui = true;
        Ok(hash)
    }

    /// Adds a blank "Drop Photo Here" placeholder frame at the current viewport center.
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
        self.selected = Some(id);
        self.dirty_render = true;
        self.dirty_ui = true;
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
        self.dirty_render |= render_dirty;
        self.dirty_ui |= ui_dirty;
    }

    pub fn on_pointer_move(&mut self, pointer_id: i32, x: f32, y: f32, now_ms: f64) {
        if self.input.on_pointer_move(
            pointer_id,
            Vec2::new(x, y),
            now_ms,
            &mut self.camera,
            &mut self.scene,
        ) {
            self.dirty_render = true;
        }
    }

    pub fn on_pointer_up(&mut self, pointer_id: i32) {
        if self.input.on_pointer_up(pointer_id, &mut self.camera) {
            self.dirty_render = true;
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
            self.dirty_render = true;
            self.dirty_ui = true;
        }
    }

    pub fn on_key_down(&mut self, key: &str) {
        match key {
            " " => self.input.space_held = true,
            "Shift" => self.input.shift_held = true,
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
        self.scene.set_slide_count(count);
        self.dirty_render = true;
        self.dirty_ui = true;
    }

    pub fn set_aspect_ratio(&mut self, ratio_label: &str) {
        if let Some(ratio) = AspectRatio::from_label(ratio_label) {
            self.scene.set_aspect_ratio(ratio);
            self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
            self.dirty_render = true;
            self.dirty_ui = true;
        }
    }

    pub fn fit_canvas(&mut self) {
        self.camera.fit_bounds(self.scene.world_bounds(), 56.0);
        self.dirty_render = true;
        self.dirty_ui = true;
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let center = self.camera.viewport_size * 0.5;
        self.camera.zoom_at(center, factor);
        self.dirty_render = true;
        self.dirty_ui = true;
    }

    /// Returns a UI snapshot object only when discrete UI state changed, else `undefined`.
    pub fn poll_ui_state(&mut self) -> JsValue {
        if !self.dirty_ui {
            return JsValue::UNDEFINED;
        }
        self.dirty_ui = false;
        let snapshot = UiSnapshot {
            slide_count: self.scene.slide_count,
            aspect_ratio: self.scene.aspect_ratio.label().to_string(),
            zoom_percent: (self.camera.zoom * 100.0).round().max(1.0) as u32,
            backend_name: self.renderer.backend_name.clone(),
            layer_count: self.scene.z_order.len(),
            has_selection: self.selected.is_some(),
        };
        serde_wasm_bindgen::to_value(&snapshot).unwrap_or(JsValue::UNDEFINED)
    }
}

#[cfg(target_arch = "wasm32")]
async fn init_surface_and_adapter(
    canvas: HtmlCanvasElement,
) -> Result<(wgpu::Surface<'static>, wgpu::Adapter), JsValue> {
    // Try WebGPU first, then fall back to WebGL2
    for backend in [wgpu::Backends::BROWSER_WEBGPU, wgpu::Backends::GL] {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: backend,
            ..Default::default()
        });
        if let Ok(surface) = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())) {
            if let Ok(adapter) = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                })
                .await
            {
                return Ok((surface, adapter));
            }
        }
    }

    Err(JsValue::from_str(
        "Neither WebGPU nor WebGL2 is available in this browser",
    ))
}
