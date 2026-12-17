pub mod camera;
pub mod export;
pub mod history;
pub mod renderer;
pub mod scene;
pub mod snapping;
pub mod transform;

pub use camera::Camera2D;
pub use export::{
    begin_slide_readback, build_zip_archive, cubic_ease_in_out, pan_view_proj_matrix,
    slice_scene_to_slides, ExportError, ExportFormat, ExportedSlide, OffscreenFrameTarget,
    SlideReadbackJob,
};
pub use history::{Command, HistoryStack};
pub use renderer::{GuideSegment, RenderError, Renderer};
pub use scene::{
    format_hex_color, parse_hex_color, AspectRatio, NodeContent, NodeId, PhotoAdjustments, Scene,
    SceneNode, TemplateDocument,
};
pub use snapping::{SnapEngine, SnapGuide, SnapOrientation};
pub use transform::{Aabb, HandleKind, Transform2D};

/// Returns basic engine metadata for smoke-testing the core + WASM bridge.
pub fn engine_info() -> &'static str {
    "scrl-engine-core v0.1.0"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_info_is_non_empty() {
        assert!(engine_info().contains("scrl-engine-core"));
    }
}
