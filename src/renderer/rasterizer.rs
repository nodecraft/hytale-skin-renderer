//! Core triangle rasterization with depth buffer and texture sampling
//!
//! Provides per-pixel triangle rendering with:
//! - Depth testing via z-buffer
//! - UV interpolation using barycentric coordinates
//! - Texture sampling with optional bilinear filtering
//! - Complex tinting logic for body parts

use crate::error::Result;
use crate::texture::{
    apply_tint, sample_face_texture, sample_face_texture_bilinear, sample_face_texture_tinted,
    sample_face_texture_tinted_bilinear, transform_uv_coords, Texture, TintGradient,
};
use image::RgbaImage;

use super::config::{RenderConfig, TintConfig};
use super::math::barycentric_coords;

/// Render a triangle without tinting (convenience wrapper)
pub(crate) fn render_triangle(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    vertices: &[(f32, f32, f32)],
    uvs: &[(f32, f32)],
    texture: &Texture,
    uv_face: &crate::models::UvFace,
    face_width: f32,
    face_height: f32,
) -> Result<()> {
    render_triangle_tinted(
        image,
        depth_buffer,
        output_width,
        vertices,
        uvs,
        texture,
        uv_face,
        face_width,
        face_height,
        None,
        None,
        RenderConfig::default(),
        None,
    )
}

/// Render a triangle with depth buffer, texture sampling, and optional tinting
///
/// This is the core rasterization function that handles:
/// - Per-pixel depth testing
/// - Barycentric UV interpolation
/// - Complex tinting logic:
///   - Pelvis uses solid underwear color
///   - Thigh blending (top 6 pixels match underwear)
///   - Standard single-tint for other nodes
/// - Bilinear filtering support
/// - Transparency handling
///
/// # Arguments
///
/// * `image` - The output image to render into
/// * `depth_buffer` - Per-pixel depth buffer for z-testing
/// * `output_width` - Width of the output image (for buffer indexing)
/// * `vertices` - Triangle vertices in screen space (x, y, depth)
/// * `uvs` - Texture coordinates for each vertex
/// * `texture` - The texture to sample from
/// * `uv_face` - UV face mapping information (offset, mirror, rotation)
/// * `face_width` - Width of the face in texture space
/// * `face_height` - Height of the face in texture space
/// * `node_name` - Optional node name for tint selection
/// * `tint_config` - Optional tint configuration
/// * `config` - Render configuration (filtering, blur, etc.)
/// * `specific_tint` - Optional specific tint gradient (overrides node-based selection)
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_triangle_tinted(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    output_width: u32,
    vertices: &[(f32, f32, f32)],
    uvs: &[(f32, f32)],
    texture: &Texture,
    uv_face: &crate::models::UvFace,
    face_width: f32,
    face_height: f32,
    node_name: Option<&str>,
    tint_config: Option<&TintConfig>,
    config: RenderConfig,
    specific_tint: Option<&TintGradient>,
) -> Result<()> {
    if vertices.len() != 3 || uvs.len() != 3 {
        return Ok(());
    }

    let (x0, y0, z0) = vertices[0];
    let (x1, y1, z1) = vertices[1];
    let (x2, y2, z2) = vertices[2];

    // Get UVs for each vertex
    let (uv0_u, uv0_v) = uvs[0];
    let (uv1_u, uv1_v) = uvs[1];
    let (uv2_u, uv2_v) = uvs[2];

    // Find bounding box
    let min_x = x0.min(x1).min(x2).max(0.0) as u32;
    let max_x = x0.max(x1).max(x2).min(image.width() as f32) as u32;
    let min_y = y0.min(y1).min(y2).max(0.0) as u32;
    let max_y = y0.max(y1).max(y2).min(image.height() as f32) as u32;

    // Rasterize triangle
    for y in min_y..=max_y.min(image.height() - 1) {
        for x in min_x..=max_x.min(image.width() - 1) {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // Barycentric coordinates
            let (bary_u, bary_v, bary_w) = barycentric_coords(px, py, x0, y0, x1, y1, x2, y2);

            if bary_u >= 0.0 && bary_v >= 0.0 && bary_w >= 0.0 {
                // Interpolate depth using barycentric coordinates
                // Note: barycentric_coords returns (u, v, w) where u is for vertex 2, v is for vertex 1, w is for vertex 0
                let depth = bary_w * z0 + bary_v * z1 + bary_u * z2;

                // Depth test: only render if closer than existing depth
                let buffer_index = (y * output_width + x) as usize;
                if depth < depth_buffer[buffer_index] {
                    // Inside triangle - interpolate UV coordinates using barycentric coords
                    // So the weights are: vertex0 = w, vertex1 = v, vertex2 = u
                    let tex_u = bary_w * uv0_u + bary_v * uv1_u + bary_u * uv2_u;
                    let tex_v = bary_w * uv0_v + bary_v * uv1_v + bary_u * uv2_v;

                    // Sample texture with proper face size, optionally applying tint
                    // Use bilinear filtering if configured for smoother appearance
                    let pixel = if let Some(tint) = specific_tint {
                        // Use specific tint gradient if provided
                        if config.bilinear_filtering {
                            sample_face_texture_tinted_bilinear(
                                texture,
                                uv_face,
                                face_width,
                                face_height,
                                tex_u,
                                tex_v,
                                tint,
                            )
                        } else {
                            sample_face_texture_tinted(
                                texture,
                                uv_face,
                                face_width,
                                face_height,
                                tex_u,
                                tex_v,
                                tint,
                            )
                        }
                    } else if let Some(tc) = tint_config {
                        // Check if we have a node name to determine tint
                        if let Some(name) = node_name {
                            if name == "Pelvis" {
                                // Pelvis always uses underwear tint (no dual-tinting)
                                if let Some(underwear_gradient) = &tc.underwear {
                                    // Sample texture and apply underwear tint
                                    let raw_pixel = if config.bilinear_filtering {
                                        sample_face_texture_bilinear(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    } else {
                                        sample_face_texture(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    };
                                    apply_tint(raw_pixel, underwear_gradient)
                                } else {
                                    // Fall back to standard sampling if no underwear
                                    if config.bilinear_filtering {
                                        sample_face_texture_bilinear(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    } else {
                                        sample_face_texture(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    }
                                }
                            } else if (name == "R-Thigh" || name == "L-Thigh")
                                && tc.underwear.is_some()
                            {
                                // Thigh blending: Tint top pixels to match underwear for seamless transition

                                // Calculate absolute texture coordinates to check vertical position
                                let (_, abs_v) = transform_uv_coords(
                                    uv_face,
                                    face_width,
                                    face_height,
                                    tex_u,
                                    tex_v,
                                );

                                // Top of thigh side faces start at V=77. Blend top 6 pixels.
                                let is_top = abs_v >= 77.0 && abs_v < 83.0;

                                let selected_tint = if is_top {
                                    tc.underwear.as_ref()
                                } else {
                                    Some(&tc.skin)
                                };

                                // Calculate raw pixel:
                                // If blending thigh top, sample from Pelvis underwear texture region to get fabric noise
                                // Otherwise sample from thigh location (which is flat skin)
                                let raw_pixel = if is_top && config.bilinear_filtering {
                                    // Use bilinear sampling from Pelvis region
                                    // Map thigh X (tex_u) to Pelvis X (start 24) using modulo to wrap
                                    // Map thigh Y (abs_v) to Pelvis Y (start 115) relative to top edge (77)
                                    let pelvis_u_abs = 24.0 + (tex_u % 24.0);
                                    let pelvis_v_abs = 115.0 + (abs_v - 77.0);

                                    let (w, h) = texture.dimensions();
                                    texture.sample_uv_bilinear(
                                        pelvis_u_abs / w as f32,
                                        pelvis_v_abs / h as f32,
                                    )
                                } else if is_top {
                                    // Use nearest sampling from Pelvis region
                                    let pelvis_u_abs = 24.0 + (tex_u % 24.0);
                                    let pelvis_v_abs = 115.0 + (abs_v - 77.0);

                                    let (w, h) = texture.dimensions();
                                    texture
                                        .sample_uv(pelvis_u_abs / w as f32, pelvis_v_abs / h as f32)
                                } else if config.bilinear_filtering {
                                    sample_face_texture_bilinear(
                                        texture,
                                        uv_face,
                                        face_width,
                                        face_height,
                                        tex_u,
                                        tex_v,
                                    )
                                } else {
                                    sample_face_texture(
                                        texture,
                                        uv_face,
                                        face_width,
                                        face_height,
                                        tex_u,
                                        tex_v,
                                    )
                                };

                                // Apply tint directly (no darkening needed as we use the dark underwear texture)
                                if let Some(selected_gradient) = selected_tint {
                                    apply_tint(raw_pixel, selected_gradient)
                                } else {
                                    raw_pixel
                                }
                            } else {
                                // Standard single tint for other nodes (or Pelvis if threshold is 0)
                                // get_tint_for_node returns None for parts that shouldn't be tinted (e.g., eye backgrounds)
                                if let Some(gradient) = tc.get_tint_for_node(name) {
                                    if config.bilinear_filtering {
                                        sample_face_texture_tinted_bilinear(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                            gradient,
                                        )
                                    } else {
                                        sample_face_texture_tinted(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                            gradient,
                                        )
                                    }
                                } else {
                                    // No tint for this node - sample without tinting
                                    if config.bilinear_filtering {
                                        sample_face_texture_bilinear(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    } else {
                                        sample_face_texture(
                                            texture,
                                            uv_face,
                                            face_width,
                                            face_height,
                                            tex_u,
                                            tex_v,
                                        )
                                    }
                                }
                            }
                        } else {
                            // Tint config exists but no node name -> standard sampling
                            if config.bilinear_filtering {
                                sample_face_texture_bilinear(
                                    texture,
                                    uv_face,
                                    face_width,
                                    face_height,
                                    tex_u,
                                    tex_v,
                                )
                            } else {
                                sample_face_texture(
                                    texture,
                                    uv_face,
                                    face_width,
                                    face_height,
                                    tex_u,
                                    tex_v,
                                )
                            }
                        }
                    } else {
                        // No tint config -> standard sampling
                        if config.bilinear_filtering {
                            sample_face_texture_bilinear(
                                texture,
                                uv_face,
                                face_width,
                                face_height,
                                tex_u,
                                tex_v,
                            )
                        } else {
                            sample_face_texture(
                                texture,
                                uv_face,
                                face_width,
                                face_height,
                                tex_u,
                                tex_v,
                            )
                        }
                    };

                    // Apply transparency and update depth buffer
                    if pixel[3] > 0 {
                        depth_buffer[buffer_index] = depth;
                        image.put_pixel(x, y, pixel);
                    }
                }
            }
        }
    }

    Ok(())
}
