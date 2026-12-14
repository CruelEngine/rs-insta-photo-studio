pub mod pipeline;
pub mod texture;

use glam::{Mat4, Vec2};
use wgpu::util::DeviceExt;

use crate::camera::Camera2D;
use crate::scene::{NodeContent, NodeId, Scene};
use crate::transform::HandleKind;
use pipeline::{CameraUniform, OverlayInstance, Pipelines, QuadInstance};
use texture::TextureCache;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideSegment {
    pub start: Vec2,
    pub end: Vec2,
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("No compatible GPU adapter found")]
    NoAdapter,
    #[error("Failed to request GPU device: {0}")]
    DeviceRequest(#[from] wgpu::RequestDeviceError),
    #[error("Surface error: {0}")]
    Surface(#[from] wgpu::SurfaceError),
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: Option<wgpu::Surface<'static>>,
    pub surface_config: Option<wgpu::SurfaceConfiguration>,
    pub format: wgpu::TextureFormat,
    pub backend_name: String,
    pub pipelines: Pipelines,
    pub textures: TextureCache,
}

impl Renderer {
    pub async fn from_surface_and_adapter(
        surface: wgpu::Surface<'static>,
        adapter: wgpu::Adapter,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let info = adapter.get_info();
        let backend_name = format!("{:?}", info.backend);

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("scrl-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits()),
                    memory_hints: Default::default(),
                },
                None,
            )
            .await?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let textures = TextureCache::new(&device, &queue);
        let pipelines = Pipelines::new(&device, format, textures.bind_group_layout());

        Ok(Self {
            device,
            queue,
            surface: Some(surface),
            surface_config: Some(config),
            format,
            backend_name,
            pipelines,
            textures,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if let (Some(surface), Some(config)) = (&self.surface, &mut self.surface_config) {
            let w = width.max(1);
            let h = height.max(1);
            if config.width != w || config.height != h {
                config.width = w;
                config.height = h;
                surface.configure(&self.device, config);
            }
        }
    }

    pub fn upload_rgba(&mut self, rgba: &[u8], width: u32, height: u32) -> String {
        self.textures
            .upload_rgba(&self.device, &self.queue, rgba, width, height)
    }

    pub fn render_viewport(
        &mut self,
        scene: &Scene,
        camera: &Camera2D,
        selected: Option<NodeId>,
        guides: &[GuideSegment],
    ) -> Result<(), RenderError> {
        let surface = match &self.surface {
            Some(s) => s,
            None => return Ok(()),
        };
        let frame = match surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                if let Some(cfg) = &self.surface_config {
                    surface.configure(&self.device, cfg);
                }
                return Ok(());
            }
            Err(e) => return Err(RenderError::Surface(e)),
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.render_to_view(
            &view,
            camera.view_proj_matrix(),
            camera.zoom,
            scene,
            selected,
            guides,
            true,
            true,
        );

        frame.present();
        Ok(())
    }

    /// Renders the scene into any target `TextureView` (live surface or offscreen export target).
    #[allow(clippy::too_many_arguments)]
    pub fn render_to_view(
        &self,
        view: &wgpu::TextureView,
        view_proj: Mat4,
        zoom: f32,
        scene: &Scene,
        selected: Option<NodeId>,
        guides: &[GuideSegment],
        draw_editor_overlays: bool,
        render_text_nodes_with_raster: bool,
    ) {
        self.queue.write_buffer(
            &self.pipelines.camera_buffer,
            0,
            bytemuck::bytes_of(&CameraUniform {
                view_proj: view_proj.to_cols_array_2d(),
            }),
        );

        let mut backdrop_instances: Vec<OverlayInstance> = Vec::new();
        let total_w = scene.total_width();
        let total_h = scene.slide_height;
        let artboard_center = Vec2::new(total_w * 0.5, total_h * 0.5);

        if draw_editor_overlays {
            let shadow_offset = 14.0 / zoom.max(0.05);
            backdrop_instances.push(OverlayInstance::rect(
                artboard_center + Vec2::splat(shadow_offset),
                Vec2::new(total_w, total_h),
                0.0,
                [0.0, 0.0, 0.0, 0.35],
            ));
        }

        backdrop_instances.push(OverlayInstance::rect(
            artboard_center,
            Vec2::new(total_w, total_h),
            0.0,
            scene.background_color,
        ));

        struct DrawBatch<'a> {
            bind_group: &'a wgpu::BindGroup,
            instances: Vec<QuadInstance>,
        }
        let mut batches: Vec<DrawBatch<'_>> = Vec::new();
        let white_tex = self.textures.fallback_white();

        for &id in &scene.z_order {
            let Some(node) = scene.nodes.get(id) else {
                continue;
            };
            if !node.visible {
                continue;
            }
            let model = node.transform.model_matrix().to_cols_array_2d();
            let eff_size = node.transform.effective_size();
            let adj_a = [
                node.adjustments.exposure,
                node.adjustments.contrast,
                node.adjustments.saturation,
                node.adjustments.warmth,
            ];
            let adj_b = [
                node.adjustments.vignette,
                node.adjustments.grain,
                node.adjustments.border_radius,
                node.adjustments.opacity,
            ];

            let (tex_hash, uv_rect, color_tint, use_tex, is_placeholder) = match &node.content {
                NodeContent::Image {
                    texture_hash,
                    crop_uv,
                    ..
                } => (Some(texture_hash.as_str()), *crop_uv, [1.0; 4], 1.0, 0.0),
                NodeContent::Placeholder { fill_color, .. } => {
                    if !draw_editor_overlays {
                        continue;
                    }
                    (None, [0.0, 0.0, 1.0, 1.0], *fill_color, 0.0, 1.0)
                }
                NodeContent::SolidRect { color } => (None, [0.0, 0.0, 1.0, 1.0], *color, 0.0, 0.0),
                NodeContent::Text { raster_hash, .. } => {
                    if draw_editor_overlays || !render_text_nodes_with_raster {
                        continue;
                    }
                    match raster_hash.as_deref() {
                        Some(h) => (Some(h), [0.0, 0.0, 1.0, 1.0], [1.0; 4], 1.0, 0.0),
                        None => continue,
                    }
                }
            };

            let cached = tex_hash
                .and_then(|h| self.textures.get(h))
                .unwrap_or(white_tex);

            let inst = QuadInstance {
                model,
                uv_rect,
                color_tint,
                adj_a,
                adj_b,
                meta: [eff_size.x, eff_size.y, use_tex, is_placeholder],
            };

            if let Some(last) = batches.last_mut() {
                if std::ptr::eq(last.bind_group, &cached.bind_group) {
                    last.instances.push(inst);
                    continue;
                }
            }
            batches.push(DrawBatch {
                bind_group: &cached.bind_group,
                instances: vec![inst],
            });
        }

        let mut fg_instances: Vec<OverlayInstance> = Vec::new();
        if draw_editor_overlays {
            let px = 1.0 / zoom.max(0.02);

            let border_color = [0.45, 0.48, 0.56, 0.55];
            fg_instances.push(OverlayInstance::line(
                Vec2::new(0.0, 0.0),
                Vec2::new(total_w, 0.0),
                px,
                border_color,
            ));
            fg_instances.push(OverlayInstance::line(
                Vec2::new(0.0, total_h),
                Vec2::new(total_w, total_h),
                px,
                border_color,
            ));
            fg_instances.push(OverlayInstance::line(
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, total_h),
                px,
                border_color,
            ));
            fg_instances.push(OverlayInstance::line(
                Vec2::new(total_w, 0.0),
                Vec2::new(total_w, total_h),
                px,
                border_color,
            ));

            let seam_color = [0.22, 0.52, 0.96, 0.65];
            for i in 1..scene.slide_count {
                let x = i as f32 * scene.slide_width;
                fg_instances.push(OverlayInstance::dashed_rect(
                    Vec2::new(x, total_h * 0.5),
                    Vec2::new(1.5 * px, total_h),
                    0.0,
                    seam_color,
                    (total_h * zoom / 18.0).max(4.0),
                ));
            }

            let guide_color = [0.96, 0.25, 0.55, 0.95];
            for g in guides {
                fg_instances.push(OverlayInstance::line(
                    g.start,
                    g.end,
                    1.5 * px,
                    guide_color,
                ));
            }

            if let Some(sel_id) = selected {
                if let Some(node) = scene.nodes.get(sel_id) {
                    let accent = [0.22, 0.52, 0.98, 1.0];
                    let corners = node.transform.world_corners();
                    for i in 0..4 {
                        fg_instances.push(OverlayInstance::line(
                            corners[i],
                            corners[(i + 1) % 4],
                            2.0 * px,
                            accent,
                        ));
                    }

                    let rotate_offset = 28.0 * px;
                    let top_mid = node.transform.local_to_world(Vec2::new(0.0, -0.5));
                    let rot_pos = node
                        .transform
                        .handle_world_pos(HandleKind::Rotate, rotate_offset);
                    fg_instances.push(OverlayInstance::line(top_mid, rot_pos, 1.5 * px, accent));

                    let handle_size = 10.0 * px;
                    let inner_size = 7.0 * px;
                    for h in HandleKind::ALL_RESIZE {
                        let p = node.transform.handle_world_pos(h, rotate_offset);
                        fg_instances.push(OverlayInstance::rect(
                            p,
                            Vec2::splat(handle_size),
                            node.transform.rotation_rad,
                            accent,
                        ));
                        fg_instances.push(OverlayInstance::rect(
                            p,
                            Vec2::splat(inner_size),
                            node.transform.rotation_rad,
                            [1.0, 1.0, 1.0, 1.0],
                        ));
                    }

                    fg_instances.push(OverlayInstance::circle(rot_pos, 12.0 * px, accent));
                    fg_instances.push(OverlayInstance::circle(
                        rot_pos,
                        8.0 * px,
                        [1.0, 1.0, 1.0, 1.0],
                    ));
                }
            }
        }

        let backdrop_buf = (!backdrop_instances.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("backdrop-instances"),
                    contents: bytemuck::cast_slice(&backdrop_instances),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });

        let batch_buffers: Vec<(&wgpu::BindGroup, wgpu::Buffer, u32)> = batches
            .into_iter()
            .map(|b| {
                let count = b.instances.len() as u32;
                let buf = self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("quad-instances"),
                        contents: bytemuck::cast_slice(&b.instances),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (b.bind_group, buf, count)
            })
            .collect();

        let fg_buf = (!fg_instances.is_empty()).then(|| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("fg-overlay-instances"),
                    contents: bytemuck::cast_slice(&fg_instances),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });

        let clear_color = if draw_editor_overlays {
            wgpu::Color {
                r: 0.045,
                g: 0.048,
                b: 0.058,
                a: 1.0,
            }
        } else {
            wgpu::Color {
                r: scene.background_color[0] as f64,
                g: scene.background_color[1] as f64,
                b: scene.background_color[2] as f64,
                a: 1.0,
            }
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scrl-render-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scrl-main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_index_buffer(self.pipelines.index_buffer.slice(..), wgpu::IndexFormat::Uint16);

            if let Some(buf) = &backdrop_buf {
                pass.set_pipeline(&self.pipelines.overlay_pipeline);
                pass.set_bind_group(0, &self.pipelines.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.pipelines.overlay_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, buf.slice(..));
                pass.draw_indexed(0..6, 0, 0..backdrop_instances.len() as u32);
            }

            if !batch_buffers.is_empty() {
                pass.set_pipeline(&self.pipelines.quad_pipeline);
                pass.set_bind_group(0, &self.pipelines.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.pipelines.quad_vertex_buffer.slice(..));
                for (bg, buf, count) in &batch_buffers {
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_vertex_buffer(1, buf.slice(..));
                    pass.draw_indexed(0..6, 0, 0..*count);
                }
            }

            if let Some(buf) = &fg_buf {
                pass.set_pipeline(&self.pipelines.overlay_pipeline);
                pass.set_bind_group(0, &self.pipelines.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.pipelines.overlay_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, buf.slice(..));
                pass.draw_indexed(0..6, 0, 0..fg_instances.len() as u32);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
    }
}
