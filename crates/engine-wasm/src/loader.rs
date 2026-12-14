use engine_core::Renderer;

/// Maximum pixel dimension allowed for viewport proxy textures to protect browser/mobile VRAM.
pub const MAX_PROXY_EDGE: u32 = 2048;

/// Validates RGBA dimensions, downsamples if either edge exceeds `MAX_PROXY_EDGE`,
/// uploads to the GPU `TextureCache` (deduplicated by Blake3 hash), and returns
/// `(texture_hash, uploaded_width, uploaded_height)`.
pub fn prepare_and_upload_rgba(
    renderer: &mut Renderer,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<(String, u32, u32), String> {
    if width == 0 || height == 0 {
        return Err("Image dimensions must be non-zero".into());
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Image dimensions overflow buffer size".to_string())?;
    if rgba.len() != expected_len {
        return Err(format!(
            "RGBA byte length mismatch: expected {}, got {}",
            expected_len,
            rgba.len()
        ));
    }

    let max_dim = width.max(height);
    if max_dim <= MAX_PROXY_EDGE {
        let hash = renderer.upload_rgba(rgba, width, height);
        return Ok((hash, width, height));
    }

    let scale = MAX_PROXY_EDGE as f32 / max_dim as f32;
    let dst_w = ((width as f32 * scale).round() as u32).max(1);
    let dst_h = ((height as f32 * scale).round() as u32).max(1);
    let downsampled = downsample_bilinear(rgba, width, height, dst_w, dst_h);
    let hash = renderer.upload_rgba(&downsampled, dst_w, dst_h);
    Ok((hash, dst_w, dst_h))
}

/// Computes cover-mode `[u_min, v_min, u_max, v_max]` crop coordinates so an image
/// fills a frame without distortion.
pub fn compute_cover_uv(img_w: f32, img_h: f32, frame_w: f32, frame_h: f32) -> [f32; 4] {
    let img_ar = (img_w / img_h.max(1.0)).max(0.01);
    let frame_ar = (frame_w / frame_h.max(1.0)).max(0.01);

    if img_ar > frame_ar {
        let u_span = frame_ar / img_ar;
        let u_min = (1.0 - u_span) * 0.5;
        [u_min, 0.0, u_min + u_span, 1.0]
    } else {
        let v_span = img_ar / frame_ar;
        let v_min = (1.0 - v_span) * 0.5;
        [0.0, v_min, 1.0, v_min + v_span]
    }
}

fn downsample_bilinear(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
    let x_ratio = src_w as f32 / dst_w as f32;
    let y_ratio = src_h as f32 / dst_h as f32;

    for dy in 0..dst_h {
        let sy = ((dy as f32 + 0.5) * y_ratio - 0.5).clamp(0.0, (src_h - 1) as f32);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(src_h - 1);
        let fy = sy - y0 as f32;

        for dx in 0..dst_w {
            let sx = ((dx as f32 + 0.5) * x_ratio - 0.5).clamp(0.0, (src_w - 1) as f32);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(src_w - 1);
            let fx = sx - x0 as f32;

            let i00 = ((y0 * src_w + x0) * 4) as usize;
            let i10 = ((y0 * src_w + x1) * 4) as usize;
            let i01 = ((y1 * src_w + x0) * 4) as usize;
            let i11 = ((y1 * src_w + x1) * 4) as usize;
            let dst_i = ((dy * dst_w + dx) * 4) as usize;

            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - fx) + src[i10 + c] as f32 * fx;
                let bot = src[i01 + c] as f32 * (1.0 - fx) + src[i11 + c] as f32 * fx;
                out[dst_i + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_uv_crops_wider_image_horizontally() {
        let uv = compute_cover_uv(2000.0, 1000.0, 1000.0, 1000.0);
        assert!((uv[0] - 0.25).abs() < 1e-4);
        assert!((uv[2] - 0.75).abs() < 1e-4);
        assert_eq!(uv[1], 0.0);
        assert_eq!(uv[3], 1.0);
    }

    #[test]
    fn downsample_preserves_target_dimensions() {
        let src = vec![255u8; 4 * 4 * 4];
        let dst = downsample_bilinear(&src, 4, 4, 2, 2);
        assert_eq!(dst.len(), 2 * 2 * 4);
        assert!(dst.iter().all(|&b| b == 255));
    }
}
