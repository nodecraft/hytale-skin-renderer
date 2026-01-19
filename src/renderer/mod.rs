//! 3D-to-2D rendering pipeline with depth sorting
//!
//! This module provides a complete rendering pipeline for converting 3D geometry
//! into 2D images with proper depth handling, texture mapping, and tinting support.

mod config;
mod debug;
mod face;
mod math;
mod postprocess;
mod rasterizer;

// Re-export public API
pub use config::{RenderConfig, TintConfig};

use crate::camera::Camera;
use crate::error::Result;
use crate::geometry::Face;
use crate::models::Vector3;
use crate::texture::Texture;
use image::RgbaImage;
use std::sync::Arc;

use debug::{render_face_to_image_debug, RenderFace};
use face::render_face_to_image_tinted;
use postprocess::apply_blur;

/// Render a scene to a 2D image
///
/// Accepts faces with optional shape information for texture layout.
/// If shape is None, default UV coordinates are used.
pub fn render_scene(
    faces: &[(Face, glam::Mat4, Option<crate::models::Shape>)],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
) -> Result<RgbaImage> {
    render_scene_with_shape_debug(faces, texture, camera, output_width, output_height, false)
}

/// Render a scene to a 2D image with tinting applied
///
/// Accepts faces with shape information, node names for tint mapping,
/// and a tint configuration.
pub fn render_scene_tinted(
    faces: &[(
        Face,
        glam::Mat4,
        Option<crate::models::Shape>,
        Option<String>,
        Option<Arc<Texture>>,
        Option<Arc<crate::texture::TintGradient>>,
    )],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
    tint_config: &TintConfig,
) -> Result<RgbaImage> {
    render_scene_tinted_with_config(
        faces,
        texture,
        camera,
        output_width,
        output_height,
        tint_config,
        RenderConfig::default(),
    )
}

/// Render a scene to a 2D image with tinting and configurable filtering
pub fn render_scene_tinted_with_config(
    faces: &[(
        Face,
        glam::Mat4,
        Option<crate::models::Shape>,
        Option<String>,
        Option<Arc<Texture>>,
        Option<Arc<crate::texture::TintGradient>>,
    )],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
    tint_config: &TintConfig,
    config: RenderConfig,
) -> Result<RgbaImage> {
    let mut image = render_scene_internal(
        faces,
        texture,
        camera,
        output_width,
        output_height,
        false,
        Some(tint_config),
        config,
    )?;

    // Apply post-processing blur if requested
    if config.blur_amount > 0.0 {
        apply_blur(&mut image, config.blur_amount);
    }

    Ok(image)
}

/// Render a scene to a 2D image with optional shape for texture layout (deprecated - use render_scene with per-face shapes)
#[deprecated(note = "Use render_scene with per-face shape information instead")]
pub fn render_scene_with_shape(
    faces: &[(Face, glam::Mat4)],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
    shape: Option<&crate::models::Shape>,
) -> Result<RgbaImage> {
    // Convert old API to new API
    let faces_with_shapes: Vec<(Face, glam::Mat4, Option<crate::models::Shape>)> = faces
        .iter()
        .map(|(face, transform)| (face.clone(), *transform, shape.cloned()))
        .collect();
    render_scene_with_shape_debug(
        &faces_with_shapes,
        texture,
        camera,
        output_width,
        output_height,
        false,
    )
}

/// Render a scene to a 2D image with optional shape and debug mode
/// Debug mode colors faces by direction: front=red, back=green, left=blue, right=yellow, top=cyan, bottom=magenta
pub fn render_scene_with_shape_debug(
    faces: &[(Face, glam::Mat4, Option<crate::models::Shape>)],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
    debug_mode: bool,
) -> Result<RgbaImage> {
    // Convert to the new format with optional node name
    let faces_with_names: Vec<(
        Face,
        glam::Mat4,
        Option<crate::models::Shape>,
        Option<String>,
        Option<Arc<Texture>>,
        Option<Arc<crate::texture::TintGradient>>,
    )> = faces
        .iter()
        .map(|(face, transform, shape)| (face.clone(), *transform, shape.clone(), None, None, None))
        .collect();
    render_scene_internal(
        &faces_with_names,
        texture,
        camera,
        output_width,
        output_height,
        debug_mode,
        None,
        RenderConfig::default(),
    )
}

/// Internal render function supporting both tinted and non-tinted rendering
///
/// Uses a per-pixel depth buffer (z-buffer) for accurate depth testing.
/// Faces can be rendered in any order - the z-buffer ensures correct visibility.
fn render_scene_internal(
    faces: &[(
        Face,
        glam::Mat4,
        Option<crate::models::Shape>,
        Option<String>,
        Option<Arc<Texture>>,
        Option<Arc<crate::texture::TintGradient>>,
    )],
    texture: &Texture,
    camera: &Camera,
    output_width: u32,
    output_height: u32,
    debug_mode: bool,
    tint_config: Option<&TintConfig>,
    config: RenderConfig,
) -> Result<RgbaImage> {
    let mut image = RgbaImage::new(output_width, output_height);

    // Create depth buffer initialized to maximum depth (far plane)
    // Using a 1D vector with 2D indexing for better cache performance
    let mut depth_buffer = vec![f32::MAX; (output_width * output_height) as usize];

    // Project all faces to screen space
    let mut render_faces: Vec<RenderFace> = Vec::new();

    // Track unique shapes to assign part indices for debug coloring
    let mut shape_to_index: std::collections::HashMap<usize, usize> =
        std::collections::HashMap::new();
    let mut next_part_index = 0usize;

    for (face, _transform, shape, node_name, specific_texture, specific_tint) in faces {
        // Determine part index based on shape pointer (each unique shape = different body part)
        let part_index = if let Some(ref s) = shape {
            let shape_ptr = s as *const _ as usize;
            *shape_to_index.entry(shape_ptr).or_insert_with(|| {
                let idx = next_part_index;
                next_part_index += 1;
                idx
            })
        } else {
            0
        };
        let mut screen_vertices = Vec::new();
        let mut all_visible = true;

        for vertex in &face.vertices {
            let world_pos = Vector3 {
                x: vertex.position.x,
                y: vertex.position.y,
                z: vertex.position.z,
            };

            if let Some((x, y, _clip_depth)) =
                camera.project_point(world_pos, output_width, output_height)
            {
                // Use view-space depth for more accurate sorting (avoids precision issues with clip-space)
                let view_depth = camera.calculate_depth(world_pos);
                screen_vertices.push((x, y, view_depth));
            } else {
                all_visible = false;
                break;
            }
        }

        if all_visible && screen_vertices.len() == face.vertices.len() {
            render_faces.push(RenderFace {
                screen_vertices,
                texture_face: face.texture_face.clone(),
                face_data: face.clone(),
                shape: shape.clone(),
                part_index,
                node_name: node_name.clone(),
                texture: specific_texture.clone(),
                tint_gradient: specific_tint.clone(),
            });
        }
    }

    // No face sorting needed - z-buffer handles depth ordering
    // Faces can be rendered in any order for correct results
    // The per-pixel depth buffer ensures accurate visibility regardless of render order

    // Render each face
    for render_face in &render_faces {
        if debug_mode {
            render_face_to_image_debug(&mut image, &mut depth_buffer, output_width, render_face)?;
        } else {
            render_face_to_image_tinted(
                &mut image,
                &mut depth_buffer,
                output_width,
                render_face,
                texture,
                render_face.shape.as_ref(),
                tint_config,
                config,
            )?;
        }
    }

    Ok(image)
}
