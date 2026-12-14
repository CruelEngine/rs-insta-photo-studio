pub mod input;

use engine_core::{AspectRatio, Camera2D, NodeId, Renderer, Scene};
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
            let _ = self
                .renderer
                .render_viewport(&self.scene, &self.camera, self.selected, &[]);
            self.dirty_render = false;
        }

        animating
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
        if key == " " {
            self.input.space_held = true;
        }
    }

    pub fn on_key_up(&mut self, key: &str) {
        if key == " " {
            self.input.space_held = false;
        }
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
