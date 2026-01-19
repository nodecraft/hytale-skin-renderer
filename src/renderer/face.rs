//! Face-to-triangle decomposition and rendering
//!
//! Handles converting face quads to triangles and managing texture mapping.

use crate::error::Result;
use crate::models::Vector3;
use crate::texture::Texture;
use image::RgbaImage;

use super::config::{RenderConfig, TintConfig};
use super::debug::RenderFace;
use super::rasterizer::render_triangle_tinted;

/// Render a face to the image without tinting (convenience wrapper)
pub(crate) fn render_face_to_image(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    render_face: &RenderFace,
    texture: &Texture,
    shape: Option<&crate::models::Shape>,
) -> Result<()> {
    render_face_to_image_tinted(
        image,
        depth_buffer,
        output_width,
        render_face,
        texture,
        shape,
        None,
        RenderConfig::default(),
    )
}

/// Render a face to the image with optional tinting
///
/// Converts face quads into triangles and calls the rasterizer for each triangle.
/// Handles:
/// - Extracting UV face from shape texture layout
/// - Getting face dimensions from shape size
/// - Decomposing quads into 2 triangles (0-1-2, 0-2-3)
/// - Passing node name to rasterizer for tint selection
///
/// # Arguments
///
/// * `image` - The output image to render into
/// * `depth_buffer` - Per-pixel depth buffer for z-testing
/// * `output_width` - Width of the output image (for buffer indexing)
/// * `render_face` - The face to render
/// * `texture` - The texture to sample from
/// * `shape` - Optional shape for texture layout information
/// * `tint_config` - Optional tint configuration
/// * `config` - Render configuration (filtering, blur, etc.)
pub(crate) fn render_face_to_image_tinted(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    render_face: &RenderFace,
    texture: &Texture,
    shape: Option<&crate::models::Shape>,
    tint_config: Option<&TintConfig>,
    config: RenderConfig,
) -> Result<()> {
    // Get texture face mapping from shape, or use default
    let uv_face = if let Some(s) = shape {
        match render_face.texture_face.as_str() {
            "front" => s.texture_layout.front.as_ref(),
            "back" => s.texture_layout.back.as_ref(),
            "left" => s.texture_layout.left.as_ref(),
            "right" => s.texture_layout.right.as_ref(),
            "top" => s.texture_layout.top.as_ref(),
            "bottom" => s.texture_layout.bottom.as_ref(),
            _ => None,
        }
    } else {
        None
    };

    // Use the UV face from shape, or default if not found
    let uv_face = uv_face.unwrap_or_else(|| &crate::models::UvFace {
        offset: crate::models::UvOffset { x: 0.0, y: 0.0 },
        mirror: crate::models::UvMirror { x: false, y: false },
        angle: crate::models::UvAngle(0),
    });

    let (face_width, face_height) = if let Some(s) = shape {
        let size = s.settings.size.unwrap_or(Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        });
        match render_face.texture_face.as_str() {
            "front" | "back" => (size.x, size.y),
            "left" | "right" => (size.z, size.y),
            "top" | "bottom" => (size.x, size.z),
            _ => (1.0, 1.0),
        }
    } else {
        (1.0, 1.0)
    };

    // Use specific texture if available
    let texture = render_face.texture.as_deref().unwrap_or(texture);

    // Get vertex UVs from face_data
    let vertices = &render_face.screen_vertices;
    let face_uvs: Vec<(f32, f32)> = render_face
        .face_data
        .vertices
        .iter()
        .map(|v| v.uv)
        .collect();

    if vertices.len() == 4 && face_uvs.len() == 4 {
        // Quad: render as two triangles (0-1-2, 0-2-3)
        render_triangle_tinted(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[1], vertices[2]],
            &[face_uvs[0], face_uvs[1], face_uvs[2]],
            texture,
            uv_face,
            face_width,
            face_height,
            render_face.node_name.as_deref(),
            tint_config,
            config,
            render_face.tint_gradient.as_deref(),
        )?;
        render_triangle_tinted(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[2], vertices[3]],
            &[face_uvs[0], face_uvs[2], face_uvs[3]],
            texture,
            uv_face,
            face_width,
            face_height,
            render_face.node_name.as_deref(),
            tint_config,
            config,
            render_face.tint_gradient.as_deref(),
        )?;
    } else if vertices.len() >= 3 && face_uvs.len() >= 3 {
        // Triangle or polygon: render first triangle
        render_triangle_tinted(
            image,
            depth_buffer,
            output_width,
            &[vertices[0], vertices[1], vertices[2]],
            &[face_uvs[0], face_uvs[1], face_uvs[2]],
            texture,
            uv_face,
            face_width,
            face_height,
            render_face.node_name.as_deref(),
            tint_config,
            config,
            render_face.tint_gradient.as_deref(),
        )?;
    }

    Ok(())
}
