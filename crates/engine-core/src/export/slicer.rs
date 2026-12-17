use std::future::Future;
use std::io::Cursor;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use glam::{Mat4, Vec4};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::renderer::Renderer;
use crate::scene::Scene;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Jpeg { quality: u8 },
    Png,
}

impl ExportFormat {
    pub fn from_str_with_quality(raw: &str, quality: u8) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "png" => Self::Png,
            _ => Self::Jpeg {
                quality: quality.clamp(1, 100),
            },
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Jpeg { .. } => "jpg",
            ExportFormat::Png => "png",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            ExportFormat::Jpeg { .. } => "image/jpeg",
            ExportFormat::Png => "image/png",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportedSlide {
    pub index: u32,
    pub filename: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Invalid export dimensions: {0}x{1}")]
    InvalidDimensions(u32, u32),
    #[error("GPU buffer map failed: {0}")]
    BufferMap(String),
    #[error("Image encoding failed: {0}")]
    ImageEncode(String),
    #[error("ZIP archive creation failed: {0}")]
    Zip(String),
}

/// Owned GPU readback job for a single slide so async buffer mapping does not
/// hold a borrow on `Renderer` or `Scene` across `.await` points.
pub struct SlideReadbackJob {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    pub index: u32,
    pub filename: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    padded_bytes_per_row: u32,
    is_bgra: bool,
    format: ExportFormat,
}

impl SlideReadbackJob {
    /// Awaits GPU buffer mapping, converts BGRA->RGBA if needed, and encodes JPEG/PNG.
    pub async fn finish(self) -> Result<ExportedSlide, ExportError> {
        map_buffer_read_async(&self.device, &self.buffer).await?;
        let rgba = {
            let mapped = self.buffer.slice(..).get_mapped_range();
            unpad_and_convert_to_rgba(
                &mapped,
                self.width,
                self.height,
                self.padded_bytes_per_row,
                self.is_bgra,
            )
        };
        self.buffer.unmap();

        let bytes = encode_slide_bytes(&rgba, self.width, self.height, self.format)?;
        Ok(ExportedSlide {
            index: self.index,
            filename: self.filename,
            mime_type: self.mime_type,
            bytes,
            width: self.width,
            height: self.height,
        })
    }
}

/// Evaluates a smooth cubic ease-in-out curve for `t` in `[0.0, 1.0]`.
pub fn cubic_ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

/// Computes an orthographic view-projection matrix framing a single slide-sized window
/// whose left world edge starts at `pan_left_x`.
pub fn pan_view_proj_matrix(scene: &Scene, pan_left_x: f32) -> Mat4 {
    let slide_w = scene.slide_width.max(1.0);
    let slide_h = scene.slide_height.max(1.0);
    let center_x = pan_left_x + slide_w * 0.5;
    let center_y = slide_h * 0.5;
    let half_w = slide_w * 0.5;
    let half_h = slide_h * 0.5;

    Mat4::from_cols(
        Vec4::new(1.0 / half_w, 0.0, 0.0, 0.0),
        Vec4::new(0.0, -1.0 / half_h, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 0.5, 0.0),
        Vec4::new(-center_x / half_w, center_y / half_h, 0.5, 1.0),
    )
}

/// Computes an orthographic view-projection matrix framing slide `slide_index`
/// strictly in `[i * slide_width, (i + 1) * slide_width] × [0, slide_height]`.
pub fn slide_view_proj_matrix(scene: &Scene, slide_index: u32) -> Mat4 {
    pan_view_proj_matrix(scene, slide_index as f32 * scene.slide_width.max(1.0))
}

/// Reusable offscreen render target + staging buffer for multi-frame video export.
pub struct OffscreenFrameTarget {
    device: wgpu::Device,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback_buf: wgpu::Buffer,
    pub width: u32,
    pub height: u32,
    padded_bytes_per_row: u32,
    is_bgra: bool,
}

impl OffscreenFrameTarget {
    /// Allocates a single reusable offscreen texture & readback buffer sized to `(width, height)`.
    /// Dimensions are rounded down to even integers to satisfy H.264 / WebCodecs constraints.
    pub fn new(renderer: &Renderer, width: u32, height: u32) -> Result<Self, ExportError> {
        let max_dim = renderer.device.limits().max_texture_dimension_2d.max(256);
        let mut out_w = width.min(max_dim) & !1;
        let mut out_h = height.min(max_dim) & !1;
        if out_w < 2 || out_h < 2 {
            return Err(ExportError::InvalidDimensions(out_w, out_h));
        }
        out_w = out_w.max(2);
        out_h = out_h.max(2);

        let is_bgra = matches!(
            renderer.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );

        let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scrl-video-frame-target"),
            size: wgpu::Extent3d {
                width: out_w,
                height: out_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded_bytes_per_row = out_w * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let buffer_size = (padded_bytes_per_row as u64) * (out_h as u64);

        let readback_buf = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scrl-video-readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Ok(Self {
            device: renderer.device.clone(),
            texture,
            view,
            readback_buf,
            width: out_w,
            height: out_h,
            padded_bytes_per_row,
            is_bgra,
        })
    }

    /// Synchronously renders the scene at eased progress `progress_t` (`0.0..=1.0`)
    /// from `x = 0` to `x = total_width - slide_width` and submits a GPU readback copy.
    pub fn render_pan_frame(&self, renderer: &Renderer, scene: &Scene, progress_t: f32) {
        let max_pan_x = (scene.total_width() - scene.slide_width).max(0.0);
        let pan_left_x = cubic_ease_in_out(progress_t) * max_pan_x;
        let vp = pan_view_proj_matrix(scene, pan_left_x);
        let effective_zoom = self.width as f32 / scene.slide_width.max(1.0);

        renderer.render_to_view(
            &self.view,
            vp,
            effective_zoom,
            scene,
            None,
            &[],
            false,
            true,
        );

        let mut encoder = renderer
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scrl-video-frame-copy"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        renderer.queue.submit(std::iter::once(encoder.finish()));
    }

    /// Awaits GPU buffer mapping and returns tightly packed RGBA8 pixel bytes.
    pub async fn read_rgba_frame(&self) -> Result<Vec<u8>, ExportError> {
        map_buffer_read_async(&self.device, &self.readback_buf).await?;
        let rgba = {
            let mapped = self.readback_buf.slice(..).get_mapped_range();
            unpad_and_convert_to_rgba(
                &mapped,
                self.width,
                self.height,
                self.padded_bytes_per_row,
                self.is_bgra,
            )
        };
        self.readback_buf.unmap();
        Ok(rgba)
    }
}

fn compute_export_dimensions(
    renderer: &Renderer,
    scene: &Scene,
    scale: u32,
) -> Result<(u32, u32), ExportError> {
    let max_dim = renderer.device.limits().max_texture_dimension_2d.max(1080);
    let clamped_scale = scale.clamp(1, 2);
    let mut out_w = (scene.slide_width.round().max(1.0) as u32) * clamped_scale;
    let mut out_h = (scene.slide_height.round().max(1.0) as u32) * clamped_scale;

    if out_w > max_dim || out_h > max_dim {
        let ratio = (max_dim as f32 / out_w.max(out_h) as f32).min(1.0);
        out_w = ((out_w as f32 * ratio).floor() as u32).max(1);
        out_h = ((out_h as f32 * ratio).floor() as u32).max(1);
    }

    if out_w == 0 || out_h == 0 {
        return Err(ExportError::InvalidDimensions(out_w, out_h));
    }
    Ok((out_w, out_h))
}

/// Synchronously renders one slide into an offscreen single-slide render target and
/// submits a texture-to-buffer copy, returning an owned `SlideReadbackJob` for async readback.
pub fn begin_slide_readback(
    renderer: &Renderer,
    scene: &Scene,
    slide_index: u32,
    format: ExportFormat,
    scale: u32,
) -> Result<SlideReadbackJob, ExportError> {
    let (out_w, out_h) = compute_export_dimensions(renderer, scene, scale)?;
    let is_bgra = matches!(
        renderer.format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );

    let offscreen_tex = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scrl-export-slide-target"),
        size: wgpu::Extent3d {
            width: out_w,
            height: out_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let offscreen_view = offscreen_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let unpadded_bytes_per_row = out_w * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
    let buffer_size = (padded_bytes_per_row as u64) * (out_h as u64);

    let readback_buf = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scrl-export-readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let effective_zoom = out_w as f32 / scene.slide_width.max(1.0);
    let vp = slide_view_proj_matrix(scene, slide_index);
    renderer.render_to_view(
        &offscreen_view,
        vp,
        effective_zoom,
        scene,
        None,
        &[],
        false,
        true,
    );

    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("scrl-export-copy"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &offscreen_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback_buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(out_h),
            },
        },
        wgpu::Extent3d {
            width: out_w,
            height: out_h,
            depth_or_array_layers: 1,
        },
    );
    renderer.queue.submit(std::iter::once(encoder.finish()));

    Ok(SlideReadbackJob {
        device: renderer.device.clone(),
        buffer: readback_buf,
        index: slide_index,
        filename: format!("{:02}.{}", slide_index + 1, format.extension()),
        mime_type: format.mime_type().to_string(),
        width: out_w,
        height: out_h,
        padded_bytes_per_row,
        is_bgra,
        format,
    })
}

/// Sequentially renders each slide into a single-slide offscreen `wgpu::Texture`
/// and encodes it to JPEG or PNG without exceeding mobile/browser VRAM limits.
pub async fn slice_scene_to_slides(
    renderer: &Renderer,
    scene: &Scene,
    format: ExportFormat,
    scale: u32,
) -> Result<Vec<ExportedSlide>, ExportError> {
    let mut slides = Vec::with_capacity(scene.slide_count as usize);
    for idx in 0..scene.slide_count {
        let job = begin_slide_readback(renderer, scene, idx, format, scale)?;
        slides.push(job.finish().await?);
    }
    Ok(slides)
}

async fn map_buffer_read_async(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
) -> Result<(), ExportError> {
    struct MapFuture<'a> {
        device: &'a wgpu::Device,
        state: Arc<Mutex<(Option<Result<(), wgpu::BufferAsyncError>>, Option<Waker>)>>,
    }

    impl Future for MapFuture<'_> {
        type Output = Result<(), ExportError>;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            {
                let mut guard = self.state.lock().unwrap();
                if let Some(res) = guard.0.take() {
                    return Poll::Ready(
                        res.map_err(|e| ExportError::BufferMap(e.to_string())),
                    );
                }
                guard.1 = Some(cx.waker().clone());
            }

            #[cfg(not(target_arch = "wasm32"))]
            let _ = self.device.poll(wgpu::PollType::Wait);
            #[cfg(target_arch = "wasm32")]
            let _ = self.device.poll(wgpu::PollType::Poll);

            let mut guard = self.state.lock().unwrap();
            if let Some(res) = guard.0.take() {
                Poll::Ready(res.map_err(|e| ExportError::BufferMap(e.to_string())))
            } else {
                Poll::Pending
            }
        }
    }

    let state: Arc<Mutex<(Option<Result<(), wgpu::BufferAsyncError>>, Option<Waker>)>> =
        Arc::new(Mutex::new((None, None)));
    let state_cb = Arc::clone(&state);
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
        let mut guard = state_cb.lock().unwrap();
        guard.0 = Some(res);
        if let Some(waker) = guard.1.take() {
            waker.wake();
        }
    });

    MapFuture { device, state }.await
}

pub fn unpad_and_convert_to_rgba(
    mapped: &[u8],
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
    is_bgra: bool,
) -> Vec<u8> {
    let row_bytes = (width * 4) as usize;
    let stride = padded_bytes_per_row as usize;
    let mut out = vec![0u8; row_bytes * height as usize];

    for y in 0..height as usize {
        let src_start = y * stride;
        let dst_start = y * row_bytes;
        let src_row = &mapped[src_start..src_start + row_bytes];
        let dst_row = &mut out[dst_start..dst_start + row_bytes];
        dst_row.copy_from_slice(src_row);
        if is_bgra {
            for px in dst_row.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
        }
    }
    out
}

pub fn encode_slide_bytes(
    rgba: &[u8],
    width: u32,
    height: u32,
    format: ExportFormat,
) -> Result<Vec<u8>, ExportError> {
    let mut out = Vec::new();
    match format {
        ExportFormat::Jpeg { quality } => {
            let mut rgb = Vec::with_capacity((width * height * 3) as usize);
            for px in rgba.chunks_exact(4) {
                rgb.extend_from_slice(&px[0..3]);
            }
            let encoder = JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
            encoder
                .write_image(&rgb, width, height, ColorType::Rgb8.into())
                .map_err(|e| ExportError::ImageEncode(e.to_string()))?;
        }
        ExportFormat::Png => {
            let encoder = PngEncoder::new(&mut out);
            encoder
                .write_image(rgba, width, height, ColorType::Rgba8.into())
                .map_err(|e| ExportError::ImageEncode(e.to_string()))?;
        }
    }
    Ok(out)
}

/// Packages exported slides (`01.jpg`, `02.jpg`, ...) into an in-memory `.zip` archive.
pub fn build_zip_archive(slides: &[ExportedSlide]) -> Result<Vec<u8>, ExportError> {
    use std::io::Write;

    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for slide in slides {
        writer
            .start_file(&slide.filename, options)
            .map_err(|e| ExportError::Zip(e.to_string()))?;
        writer
            .write_all(&slide.bytes)
            .map_err(|e| ExportError::Zip(e.to_string()))?;
    }

    let cursor = writer
        .finish()
        .map_err(|e| ExportError::Zip(e.to_string()))?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn slide_projection_maps_slide_edges_to_ndc() {
        let mut scene = Scene::default();
        scene.set_slide_count(3);
        let vp = slide_view_proj_matrix(&scene, 1);

        let tl = vp * Vec4::new(1080.0, 0.0, 0.0, 1.0);
        let br = vp * Vec4::new(2160.0, 1350.0, 0.0, 1.0);
        assert_relative_eq!(tl.x, -1.0, epsilon = 1e-4);
        assert_relative_eq!(tl.y, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br.x, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br.y, -1.0, epsilon = 1e-4);
    }

    #[test]
    fn unpad_and_bgra_swizzle_works() {
        let mut mapped = vec![0u8; 256];
        mapped[0..8].copy_from_slice(&[10, 20, 30, 255, 40, 50, 60, 255]);
        let rgba = unpad_and_convert_to_rgba(&mapped, 2, 1, 256, true);
        assert_eq!(rgba, vec![30, 20, 10, 255, 60, 50, 40, 255]);
    }

    #[test]
    fn encode_jpeg_png_and_zip_roundtrip() {
        let rgba = vec![
            200, 120, 80, 255, 200, 120, 80, 255, 200, 120, 80, 255, 200, 120, 80, 255,
        ];
        let jpg = encode_slide_bytes(&rgba, 2, 2, ExportFormat::Jpeg { quality: 92 }).unwrap();
        assert_eq!(&jpg[0..2], &[0xFF, 0xD8]);

        let png = encode_slide_bytes(&rgba, 2, 2, ExportFormat::Png).unwrap();
        assert_eq!(&png[0..4], &[0x89, b'P', b'N', b'G']);

        let slides = vec![
            ExportedSlide {
                index: 0,
                filename: "01.jpg".into(),
                mime_type: "image/jpeg".into(),
                bytes: jpg,
                width: 2,
                height: 2,
            },
            ExportedSlide {
                index: 1,
                filename: "02.png".into(),
                mime_type: "image/png".into(),
                bytes: png,
                width: 2,
                height: 2,
            },
        ];
        let archive = build_zip_archive(&slides).unwrap();
        assert_eq!(&archive[0..4], &[0x50, 0x4B, 0x03, 0x04]);
    }

    #[test]
    fn cubic_ease_and_pan_projection_endpoints() {
        assert_relative_eq!(cubic_ease_in_out(0.0), 0.0, epsilon = 1e-6);
        assert_relative_eq!(cubic_ease_in_out(0.5), 0.5, epsilon = 1e-6);
        assert_relative_eq!(cubic_ease_in_out(1.0), 1.0, epsilon = 1e-6);
        assert!(cubic_ease_in_out(0.25) < 0.25);
        assert!(cubic_ease_in_out(0.75) > 0.75);

        let mut scene = Scene::default();
        scene.set_slide_count(3); // total_width = 3240, max_pan_x = 2160
        let max_pan_x = scene.total_width() - scene.slide_width;
        let vp_end = pan_view_proj_matrix(&scene, max_pan_x);
        let tl = vp_end * Vec4::new(2160.0, 0.0, 0.0, 1.0);
        let br = vp_end * Vec4::new(3240.0, 1350.0, 0.0, 1.0);
        assert_relative_eq!(tl.x, -1.0, epsilon = 1e-4);
        assert_relative_eq!(tl.y, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br.x, 1.0, epsilon = 1e-4);
        assert_relative_eq!(br.y, -1.0, epsilon = 1e-4);
    }
}
